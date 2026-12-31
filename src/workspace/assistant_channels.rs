//! Telegram runs only on explicit request for a local, enabled channel.
//! Network calls and the cursor file belong on the background executor.
use super::{AssistantId, Context, PaneId, Window, Workspace};
use crate::assistants::{Fault, channels::{self, Admission, ChannelConfig, ChannelKind, ReplyPolicy},
    inbox::{BODY_LIMIT, Inbox, Status}, store::Store};
use serde_json::{Value, json};

fn unavailable() -> Fault {
    Fault::Text(tr!("Check the server name, command or URL. Use variable names only.").into())
}

fn active(store: &Store, id: &AssistantId) -> Result<Vec<ChannelConfig>, Fault> {
    let people = store.inspect();
    let one = people.get(id).filter(|one| one.is_active() && one.host.is_empty()).ok_or_else(unavailable)?;
    channels::read(one)
}

fn current(store: &Store, id: &AssistantId, channel: &ChannelConfig) -> Result<(), Fault> {
    if !channel.enabled || channel.kind != ChannelKind::Telegram || crate::assistant_availability::paused(id.as_str())
        || !active(store, id)?.contains(channel) { return Err(unavailable()) }
    Ok(())
}

#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
enum Method { GetUpdates, SendMessage }

trait Telegram {
    fn post(&mut self, method: Method, body: Value) -> Result<Value, Fault>;
}

#[cfg(not(test))]
struct Https<'a>(&'a ChannelConfig);

#[cfg(not(test))]
impl Telegram for Https<'_> {
    fn post(&mut self, method: Method, body: Value) -> Result<Value, Fault> {
        use std::{io::{Read, Write}, process::Stdio};
        let name = self.0.token_env_var.as_deref().ok_or_else(unavailable)?;
        let token = std::env::var(name).map_err(|_| unavailable())?;
        let (bot, key) = token.split_once(':').ok_or_else(unavailable)?;
        if bot.is_empty() || bot.len() > 20 || !bot.bytes().all(|b| b.is_ascii_digit())
            || !(20..=128).contains(&key.len()) || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        { return Err(unavailable()) }
        // Keep both the URL and the body off the command line. No redirects,
        // inherited curl configuration, error bodies or debug output.
        #[cfg(target_os = "macos")]
        let mut command = crate::os_exec::download_https();
        #[cfg(not(target_os = "macos"))]
        let mut command = {
            #[cfg(windows)]
            let program = crate::speech::providers::packs::runtime::system_tool("curl.exe");
            #[cfg(not(windows))]
            let program = "/usr/bin/curl";
            let mut command = crate::os_exec::command(program);
            command.args(["-q", "--silent", "--globoff", "--proto", "=https", "--user-agent", "Cursio"])
                .env_clear();
            #[cfg(windows)]
            command.env("SystemRoot", std::env::var("SystemRoot").unwrap_or_default());
            command
        };
        let data = serde_json::to_string(&body.to_string()).map_err(|_| unavailable())?;
        let method = json!(method);
        let method = method.as_str().ok_or_else(unavailable)?;
        let input = format!("url = \"https://api.telegram.org/bot{token}/{method}\"\ndata = {data}\n");
        let mut child = command.env_remove(name)
            .args(["--fail", "--max-time", "20", "--header", "Content-Type: application/json", "--config", "-"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| unavailable())?;
        let mut bytes = Vec::new();
        const LIMIT: u64 = 2 * 1024 * 1024;
        let ok = child.stdin.take().is_some_and(|mut pipe| pipe.write_all(input.as_bytes()).is_ok())
            && child.stdout.take().is_some_and(|pipe| pipe.take(LIMIT + 1).read_to_end(&mut bytes).is_ok())
            && bytes.len() <= LIMIT as usize;
        if !ok { let _ = child.kill(); }
        let status = child.wait().map_err(|_| unavailable())?;
        if !ok || !status.success() { return Err(unavailable()) }
        serde_json::from_slice(&bytes).map_err(|_| unavailable())
    }
}

fn telegram_poll_once(client: &mut impl Telegram, channel: &ChannelConfig, inbox: &Inbox, offset: i64,
    still_enabled: impl FnOnce() -> Result<(), Fault>) -> Result<(i64, usize), Fault>
{
    channel.validate()?;
    if !channel.enabled || channel.kind != ChannelKind::Telegram || offset < 0 { return Err(unavailable()) }
    let response = client.post(Method::GetUpdates, json!({"offset": offset, "limit": 50, "timeout": 0, "allowed_updates": ["message"]}))?;
    still_enabled()?;
    let updates = response["result"].as_array().filter(|_| response["ok"] == true).ok_or_else(unavailable)?;
    let mut next = offset;
    let mut count = 0;
    for update in updates {
        let n = update["update_id"].as_i64().ok_or_else(unavailable)?;
        if n < offset { continue }
        next = next.max(n.checked_add(1).ok_or_else(unavailable)?);
        let message = &update["message"];
        // Anonymous group posts and automated senders cannot speak for a user.
        if message.get("sender_chat").is_some() || message["from"]["is_bot"] == true { continue }
        let (Some(sender), Some(chat), Some(text)) = (message["from"]["id"].as_i64(),
            message["chat"]["id"].as_i64(), message["text"].as_str()) else { continue };
        if inbox.enqueue(channel, &n.to_string(), &sender.to_string(), &chat.to_string(), text)?.is_some() { count += 1; }
    }
    Ok((next, count))
}

fn telegram_send_reply(client: &mut impl Telegram, channel: &ChannelConfig, inbox: &Inbox, id: &str,
    text: &str, approved: bool) -> Result<(), Fault>
{
    channel.validate()?;
    if !channel.enabled || channel.kind != ChannelKind::Telegram || text.trim().is_empty()
        || text.len() > BODY_LIMIT || channels::scrub(text) != text { return Err(unavailable()) }
    let item = inbox.read()?.into_iter().find(|m| m.id == id && m.channel_id == channel.id && m.kind == channel.kind
        && matches!(m.status, Status::Pending | Status::Routed)).ok_or_else(unavailable)?;
    match channel.who_can_ask.admit(&item.sender, &item.chat_id) {
        Admission::Allowed(ReplyPolicy::Auto) => {}
        Admission::Allowed(ReplyPolicy::Ask) if approved => {}
        _ => return Err(unavailable()),
    }
    let chat = item.chat_id.parse::<i64>().map_err(|_| unavailable())?;
    let response = client.post(Method::SendMessage, json!({"chat_id": chat, "text": text}))?;
    if response["ok"] != true || response["result"]["chat"]["id"].as_i64() != Some(chat) { return Err(unavailable()) }
    inbox.mark_replied(id, text)
}

// A second window must not send the same pending reply while the first
// request is in flight. The inbox has its own, much shorter write lock.
#[cfg(not(test))]
fn channel_turn(store: &Store, id: &AssistantId, channel: &ChannelConfig)
    -> Result<(crate::install::Held, std::path::PathBuf), Fault>
{
    let key = crate::sha256::hex(format!("{}\0{}", id.as_str(), channel.id).as_bytes());
    let dir = crate::config::data_dir().join("bot-telegram").join(key);
    crate::atomic_file::private_folder(&dir).map_err(|e| Fault::Disk(crate::io_words::why(&e)))?;
    let path = dir.join("offset");
    let turn = crate::install::hold(&path);
    if turn.gave_up() { return Err(unavailable()) }
    current(store, id, channel)?;
    Ok((turn, path))
}

#[cfg(not(test))]
pub(in crate::workspace) fn poll(store: &Store, id: &AssistantId, channel: &ChannelConfig) -> Result<usize, Fault> {
    use crate::atomic_file;
    let (_turn, path) = channel_turn(store, id, channel)?;
    let (bytes, version) = crate::assistants::soul::read(&path, 24).map_err(|e| Fault::Disk(crate::io_words::why(&e)))?;
    let offset = if version.is_some() { serde_json::from_slice(&bytes).map_err(|_| unavailable())? } else { 0 };
    let (next, count) = telegram_poll_once(&mut Https(channel), channel, &Inbox::here(id), offset,
        || current(store, id, channel))?;
    if next != offset {
        atomic_file::write(&path, next.to_string().as_bytes(), atomic_file::PRIVATE)
            .map_err(|e| Fault::Disk(crate::io_words::why(&e)))?;
    }
    Ok(count)
}

#[cfg(not(test))]
pub(in crate::workspace) fn send_reply(store: &Store, id: &AssistantId, channel: &ChannelConfig,
    message: &str, text: &str, approved: bool) -> Result<(), Fault>
{
    let (_turn, _) = channel_turn(store, id, channel)?;
    telegram_send_reply(&mut Https(channel), channel, &Inbox::here(id), message, text, approved)
}

impl Workspace {
    pub(in crate::workspace) fn bot_channels(&self, id: &AssistantId) -> Result<Vec<ChannelConfig>, Fault> {
        if self.machine.is_some() { return Err(unavailable()) }
        active(&self.assistants.store, id)
    }

    pub(in crate::workspace) fn bot_inbox_pending_count(&self, id: &AssistantId) -> Result<usize, Fault> {
        self.bot_channels(id)?;
        Inbox::here(id).pending_count()
    }

    pub(in crate::workspace) fn bot_inbox_dismiss(&self, id: &AssistantId, message: &str) -> Result<(), Fault> {
        self.bot_channels(id)?;
        Inbox::here(id).dismiss(message)
    }

    /// Only fill an empty composer in this bot's bound Thread. Nothing is sent.
    pub(in crate::workspace) fn bot_inbox_route_to_thread(&mut self, id: &AssistantId, message: &str, pane: PaneId,
        window: &mut Window, cx: &mut Context<Self>) -> Result<(), Fault>
    {
        let missing = || Fault::Text(tr!("Open the assistant’s Thread again").into());
        let snapshot = self.assistants.store.inspect();
        let tie = self.tie_of_pane(pane, &snapshot, cx).filter(|tie| &tie.assistant == id && tie.host.is_empty()
            && self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane)).ok_or_else(missing)?;
        let binding = tie.binding.ok_or_else(missing)?;
        crate::assistant_availability::check(id.as_str()).map_err(Fault::Text)?;
        let inbox = Inbox::here(id);
        let item = inbox.read()?.into_iter().find(|m| m.id == message && m.status == Status::Pending).ok_or_else(missing)?;
        if !self.bot_channels(id)?.iter().any(|c| c.enabled && c.id == item.channel_id && c.kind == item.kind
            && c.who_can_ask.admit(&item.sender, &item.chat_id) != Admission::Denied) { return Err(missing()) }
        let chat = self.panes.get(&pane).and_then(|p| p.chat.clone()).ok_or_else(missing)?;
        if chat.read(cx).has_draft(cx) || !chat.read(cx).draft(cx).is_empty() || chat.read(cx).editing_draft(cx).is_some() {
            return Err(Fault::Text(tr!("Save your draft first.").into()));
        }
        inbox.mark_routed(message, binding.as_str())?;
        self.space_conversation(pane, id, cx);
        self.focus_pane(pane, window, cx);
        chat.update(cx, |view, cx| view.add_text(&item.text, window, cx));
        cx.notify();
        Ok(())
    }

    #[cfg(not(test))]
    pub(super) fn check_telegram(&mut self, id: AssistantId, cx: &mut Context<Self>) {
        let store = self.assistants.store.clone();
        let Ok(rows) = self.bot_channels(&id) else { return };
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move {
                rows.iter().filter(|c| c.enabled && c.kind == ChannelKind::Telegram)
                    .try_fold(0, |count, channel| poll(&store, &id, channel).map(|n| n + count))
            }).await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(count) => this.say_here(format!("{} · {count}", tr!("Messages")), false, cx),
                Err(why) => this.say_here(why.to_string(), true, cx),
            });
        }).detach();
    }
}

#[cfg(test)]
mod telegram_tests {
    use super::*;
    use crate::assistants::channels::WhoCanAsk;

    struct Fake(Vec<Value>, Vec<Value>);
    impl Telegram for Fake {
        fn post(&mut self, method: Method, body: Value) -> Result<Value, Fault> {
            self.0.push(json!([method, body]));
            Ok(self.1.remove(0))
        }
    }

    fn channel() -> ChannelConfig {
        ChannelConfig { id: "local".into(), label: "Office".into(), kind: ChannelKind::Telegram, enabled: true,
            token_env_var: Some("BOT_TOKEN".into()), endpoint_url: None, who_can_ask: WhoCanAsk {
                allow_senders: vec!["7".into()], allow_chats: vec!["-8".into()], ..Default::default()
            } }
    }

    fn inbox() -> Inbox {
        Inbox::at(&crate::testkit::scratch::fresh("telegram"), &AssistantId::fresh(|_| false).unwrap())
    }

    #[test]
    fn poll_advances_past_denials_and_reply_requires_consent() {
        let inbox = inbox();
        let channel = channel();
        let batch = json!({"ok":true,"result":[
            {"update_id":1,"message":{"from":{"id":7},"chat":{"id":-8},"text":"Question"}},
            {"update_id":2,"message":{"from":{"id":9},"chat":{"id":-8},"text":"Unknown sender"}},
            {"update_id":3,"message":{"from":{"id":7},"chat":{"id":8},"text":"Unknown chat"}},
            {"update_id":4,"message":{"from":{"id":7,"is_bot":true},"chat":{"id":-8},"text":"Bot"}},
            {"update_id":5,"edited_message":{}}
        ]});
        let mut fake = Fake(vec![], vec![batch.clone(), batch, json!({"ok":false}), json!({"ok":true,"result":{"chat":{"id":-8}}})]);
        assert_eq!(telegram_poll_once(&mut fake, &channel, &inbox, 1, || Ok(())).unwrap(), (6, 1));
        assert_eq!(telegram_poll_once(&mut fake, &channel, &inbox, 1, || Ok(())).unwrap(), (6, 0));
        let id = inbox.read().unwrap().remove(0).id;
        assert!(telegram_send_reply(&mut fake, &channel, &inbox, &id, "Answer", false).is_err());
        assert!(telegram_send_reply(&mut fake, &channel, &inbox, &id, "token=abc", true).is_err());
        assert_eq!(fake.0.len(), 2);
        assert!(telegram_send_reply(&mut fake, &channel, &inbox, &id, "Answer", true).is_err());
        assert_eq!(inbox.pending_count().unwrap(), 1);
        telegram_send_reply(&mut fake, &channel, &inbox, &id, "Answer", true).unwrap();
        assert_eq!(fake.0[3], json!(["sendMessage", {"chat_id":-8, "text":"Answer"}]));
        assert_eq!(inbox.read().unwrap()[0].status, Status::Replied);
        assert!(telegram_send_reply(&mut fake, &channel, &inbox, &id, "Again", true).is_err());
    }

    #[test]
    fn automatic_replies_still_require_the_current_sender_and_chat() {
        let mut fake = Fake(vec![], vec![json!({"ok":true,"result":{"chat":{"id":-8}}})]);
        let inbox = inbox();
        let mut channel = channel();
        let id = inbox.enqueue(&channel, "2", "7", "-8", "question").unwrap().unwrap();
        channel.who_can_ask.reply_policy = ReplyPolicy::Auto;
        channel.who_can_ask.allow_senders.clear();
        assert!(telegram_send_reply(&mut fake, &channel, &inbox, &id, "reply", true).is_err());
        assert!(fake.0.is_empty());
        channel.who_can_ask.allow_senders.push("7".into());
        telegram_send_reply(&mut fake, &channel, &inbox, &id, "reply", false).unwrap();
        assert_eq!(inbox.read().unwrap()[0].reply_text.as_deref(), Some("reply"));
    }

    #[test]
    fn disabled_or_revoked_while_polling_does_not_deliver() {
        let mut fake = Fake(vec![], vec![json!({"ok":true,"result":[
            {"update_id":1,"message":{"from":{"id":7},"chat":{"id":-8},"text":"hi"}}
        ]})]);
        let inbox = inbox();
        let mut channel = channel();
        channel.enabled = false;
        assert!(telegram_poll_once(&mut fake, &channel, &inbox, 0, || Ok(())).is_err());
        assert!(fake.0.is_empty());
        channel.enabled = true;
        assert!(telegram_poll_once(&mut fake, &channel, &inbox, 0, || Err(unavailable())).is_err());
        assert_eq!(inbox.pending_count().unwrap(), 0);
    }
}

//! Channel I/O runs only on explicit request for a local, enabled channel.
//! Network calls and the cursor file belong on the background executor.
use super::{AssistantId, Context, PaneId, Window, Workspace};
use crate::assistants::{Fault, channels::{self, Admission, ChannelConfig, ChannelKind, ReplyPolicy},
    inbox::{BODY_LIMIT, Inbox, Status}, store::Store};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn unavailable() -> Fault {
    Fault::Text(tr!("Check the server name, command or URL. Use variable names only.").into())
}

fn active(store: &Store, id: &AssistantId) -> Result<Vec<ChannelConfig>, Fault> {
    let people = store.inspect();
    let one = people.get(id).filter(|one| one.is_active() && one.host.is_empty()).ok_or_else(unavailable)?;
    channels::read(one)
}

fn current(store: &Store, id: &AssistantId, channel: &ChannelConfig) -> Result<(), Fault> {
    if !channel.enabled || crate::assistant_availability::paused(id.as_str())
        || !active(store, id)?.contains(channel) { return Err(unavailable()) }
    Ok(())
}

/// Paths are relative to the channel's fixed API base. None means GET.
trait Http {
    fn request(&mut self, path: &str, body: Option<Value>) -> Result<Value, Fault>;
}

struct Https<'a>(&'a ChannelConfig);

fn credential(channel: &ChannelConfig) -> Result<String, Fault> {
    let name = channel.token_env_var.as_deref().ok_or_else(unavailable)?;
    std::env::var(name).ok().filter(|s| !s.is_empty() && s.len() <= 512
        && s.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\'))).ok_or_else(unavailable)
}

// No caller-supplied host, token or body may become an argument to curl.
fn curl_input(channel: &ChannelConfig, token: &str, path: &str, body: Option<Value>) -> Result<String, Fault> {
    let base = channel.kind.endpoint().or(channel.endpoint_url.as_deref()).ok_or_else(unavailable)?;
    let mut input = match channel.kind {
        ChannelKind::Telegram => {
            let (bot, key) = token.split_once(':').ok_or_else(unavailable)?;
            if bot.is_empty() || bot.len() > 20 || !bot.bytes().all(|b| b.is_ascii_digit())
                || !(20..=128).contains(&key.len()) || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            { return Err(unavailable()) }
            format!("url = \"{base}/bot{token}{path}\"\n")
        }
        // The shared secret authenticates inbound calls only.
        ChannelKind::Webhook => format!("url = \"{base}\"\n"),
        kind => {
            let header = match kind {
                ChannelKind::Discord => format!("header = \"Authorization: Bot {token}\"\n"),
                ChannelKind::Linear => format!("header = \"Authorization: {token}\"\n"),
                _ => format!("header = \"Authorization: Bearer {token}\"\n"),
            };
            format!("{header}url = \"{base}{path}\"\n")
        }
    };
    if let Some(body) = body {
        let data = serde_json::to_string(&body.to_string()).map_err(|_| unavailable())?;
        input.push_str(&format!("data = {data}\n"));
    }
    Ok(input)
}

impl Http for Https<'_> {
    #[cfg(test)]
    fn request(&mut self, _: &str, _: Option<Value>) -> Result<Value, Fault> { Err(unavailable()) }

    #[cfg(not(test))]
    fn request(&mut self, path: &str, body: Option<Value>) -> Result<Value, Fault> {
        use std::{io::{Read, Write}, process::Stdio};
        let token = if self.0.kind == ChannelKind::Webhook { String::new() } else { credential(self.0)? };
        let input = curl_input(self.0, &token, path, body)?;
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
        if self.0.kind == ChannelKind::Webhook && self.0.endpoint_url.as_deref().is_some_and(|s| s.starts_with("http://")) {
            command.args(["--proto", "=http", "--noproxy", "*"]);
        }
        let mut child = command.env_remove(self.0.token_env_var.as_deref().ok_or_else(unavailable)?)
            .args(["--fail", "--max-time", "20", "--header", "Content-Type: application/json",
                "--write-out", "%{http_code}", "--config", "-"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| unavailable())?;
        let mut bytes = Vec::new();
        const LIMIT: u64 = 2 * 1024 * 1024;
        let ok = child.stdin.take().is_some_and(|mut pipe| pipe.write_all(input.as_bytes()).is_ok())
            && child.stdout.take().is_some_and(|pipe| pipe.take(LIMIT + 1).read_to_end(&mut bytes).is_ok())
            && bytes.len() <= LIMIT as usize;
        if !ok { let _ = child.kill(); }
        let status = child.wait().map_err(|_| unavailable())?;
        if !ok || !status.success() { return Err(unavailable()) }
        let (payload, code) = bytes.split_at(bytes.len().saturating_sub(3));
        if code.len() != 3 || code[0] != b'2' { return Err(unavailable()) }
        if self.0.kind == ChannelKind::Webhook { return Ok(Value::Null) }
        serde_json::from_slice(payload).map_err(|_| unavailable())
    }
}

fn telegram_poll_once(client: &mut impl Http, channel: &ChannelConfig, inbox: &Inbox, offset: i64,
    still_enabled: impl FnOnce() -> Result<(), Fault>) -> Result<(i64, usize), Fault>
{
    channel.validate()?;
    if !channel.enabled || channel.kind != ChannelKind::Telegram || offset < 0 { return Err(unavailable()) }
    let response = client.request("/getUpdates", Some(json!({"offset": offset, "limit": 50, "timeout": 0, "allowed_updates": ["message"]})))?;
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

fn reply_once(client: &mut impl Http, channel: &ChannelConfig, inbox: &Inbox, id: &str,
    text: &str, approved: bool) -> Result<(), Fault>
{
    channel.validate()?;
    if !channel.enabled || text.trim().is_empty()
        || text.len() > BODY_LIMIT || channels::scrub(text) != text { return Err(unavailable()) }
    let item = inbox.read()?.into_iter().find(|m| m.id == id && m.channel_id == channel.id && m.kind == channel.kind
        && matches!(m.status, Status::Pending | Status::Routed)).ok_or_else(unavailable)?;
    match channel.who_can_ask.admit(&item.sender, &item.chat_id) {
        Admission::Allowed(ReplyPolicy::Auto) => {}
        Admission::Allowed(ReplyPolicy::Ask) if approved => {}
        _ => return Err(unavailable()),
    }
    let chat = item.chat_id.as_str();
    let ok = match channel.kind {
        ChannelKind::Telegram => {
            let chat = chat.parse::<i64>().map_err(|_| unavailable())?;
            let response = client.request("/sendMessage", Some(json!({"chat_id":chat, "text":text})))?;
            response["ok"] == true && response["result"]["chat"]["id"].as_i64() == Some(chat)
        }
        ChannelKind::Slack => {
            let response = client.request("/chat.postMessage", Some(json!({"channel":chat, "text":text})))?;
            response["ok"] == true && response["channel"] == chat
        }
        ChannelKind::Discord => {
            let path = discord_path(chat)?;
            let response = client.request(&path, Some(json!({"content":text, "allowed_mentions":{"parse":[]}})))?;
            response["channel_id"] == chat && response["id"].as_str().is_some()
        }
        ChannelKind::GitHub => {
            let parts = item.external_id.splitn(5, ':').collect::<Vec<_>>();
            let [owner, repo, number, thread, _] = parts.as_slice() else { return Err(unavailable()) };
            if *thread != chat || !repo_part(owner) || !repo_part(repo) || !digits(number) { return Err(unavailable()) }
            let path = format!("/repos/{owner}/{repo}/issues/{number}/comments");
            client.request(&path, Some(json!({"body":text})))?["id"].is_u64()
        }
        ChannelKind::Linear => {
            let mutation = "mutation Reply($issue: String!, $body: String!) {
                commentCreate(input: {issueId: $issue, body: $body}) { success }
            }
";
            let response = client.request("", Some(json!({"query":mutation, "variables":{"issue":chat, "body":text}})))?;
            response.get("errors").is_none() && response.pointer("/data/commentCreate/success") == Some(&Value::Bool(true))
        }
        ChannelKind::Webhook => {
            client.request("", Some(json!({"external_id":item.external_id, "chat_id":chat, "sender":item.sender, "text":text})))?;
            true
        }
    };
    if !ok { return Err(unavailable()) }
    inbox.mark_replied(id, text)
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit())
}

fn discord_path(chat: &str) -> Result<String, Fault> {
    if !digits(chat) { return Err(unavailable()) }
    Ok(format!("/channels/{chat}/messages"))
}

fn slack_time(value: &str) -> Option<(u64, u32)> {
    let (seconds, fraction) = value.split_once('.')?;
    if !digits(seconds) || fraction.len() != 6 || !digits(fraction) { return None }
    Some((seconds.parse().ok()?, fraction.parse().ok()?))
}

fn newer(kind: ChannelKind, value: &str, old: &str) -> Result<bool, Fault> {
    let valid = |time: &str| crate::limits::rfc3339(time).is_some() && time.ends_with('Z')
        && time.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'-' | b':' | b'T' | b'Z' | b'.'));
    match kind {
        ChannelKind::Slack if slack_time(value).is_some() => Ok(slack_time(value) > slack_time(old)),
        ChannelKind::Discord if digits(value) => Ok(value.parse::<u64>().map_err(|_| unavailable())?
            > old.parse::<u64>().unwrap_or_default()),
        ChannelKind::GitHub | ChannelKind::Linear if valid(value) => Ok(value > old),
        _ => Err(unavailable()),
    }
}

type Cursors = BTreeMap<String, String>;

fn poll_chat(client: &mut impl Http, channel: &ChannelConfig, inbox: &Inbox, chat: &str, cursor: &mut String,
    current: &impl Fn() -> Result<(), Fault>) -> Result<usize, Fault>
{
    let slack = channel.kind == ChannelKind::Slack;
    if !cursor.is_empty() { newer(channel.kind, cursor, "")?; }
    let old = cursor.clone();
    let mut count = 0;
    let mut latest = String::new();
    for _ in 0..10 {
        let mut params = vec!["limit=100".to_owned()];
        let resource = if slack {
            if !chat.bytes().all(|b| b.is_ascii_alphanumeric()) { return Err(unavailable()) }
            params.push(format!("channel={chat}"));
            if !old.is_empty() { params.push(format!("oldest={old}")); }
            if !latest.is_empty() { params.push(format!("latest={latest}")); }
            "/conversations.history".to_owned()
        } else {
            if !old.is_empty() { params.push(format!("after={old}")); }
            discord_path(chat)?
        };
        let path = format!("{resource}?{}", params.join("&"));
        let response = client.request(&path, None)?;
        current()?;
        let rows = if slack {
            if response["ok"] != true { return Err(unavailable()) }
            response["messages"].as_array()
        } else { response.as_array() }.ok_or_else(unavailable)?;
        for row in rows.iter().rev() {
            let id = row[if slack { "ts" } else { "id" }].as_str().ok_or_else(unavailable)?;
            if !newer(channel.kind, id, &old)? { continue }
            if newer(channel.kind, id, cursor)? { *cursor = id.to_owned(); }
            let (sender, text) = if slack {
                if !row["bot_id"].is_null() || !row["bot_profile"].is_null() || !row["subtype"].is_null()
                    || row["channel"].as_str().is_some_and(|id| id != chat) { continue }
                (&row["user"], &row["text"])
            } else {
                if row["author"]["bot"] == true || !row["webhook_id"].is_null()
                    || row["channel_id"].as_str().is_some_and(|id| id != chat) { continue }
                (&row["author"]["id"], &row["content"])
            };
            if let (Some(from), Some(text)) = (sender.as_str(), text.as_str())
                && inbox.enqueue(channel, &format!("{chat}:{id}"), from, chat, text)?.is_some() { count += 1; }
        }
        // Slack returns the newest page first. Do not advance past a gap.
        if !slack || response["has_more"] != true || old.is_empty() { return Ok(count) }
        latest = rows.last().and_then(|row| row["ts"].as_str()).filter(|s| slack_time(s).is_some())
            .ok_or_else(unavailable)?.to_owned();
    }
    Err(Fault::TooBig)
}

fn repo_part(part: &str) -> bool {
    !matches!(part, "" | "." | "..") && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

// A GitHub notification thread is the allow-listed chat. Rebuild comment
// routes from checked components, never follow an arbitrary notification URL.
fn github_message(client: &mut impl Http, channel: &ChannelConfig, inbox: &Inbox, row: &Value, stamp: &str,
    current: &impl Fn() -> Result<(), Fault>) -> Result<bool, Fault>
{
    let subject = &row["subject"];
    if !matches!(subject["type"].as_str(), Some("Issue" | "PullRequest")) { return Ok(false) }
    let Some(thread) = row["id"].as_str().filter(|s| digits(s)) else { return Ok(false) };
    if !channel.who_can_ask.allow_chats.iter().any(|id| id == thread) { return Ok(false) }
    let Some(title) = subject["title"].as_str() else { return Ok(false) };
    let Some(path) = subject["url"].as_str().and_then(|s| s.strip_prefix("https://api.github.com/repos/")) else {
        return Ok(false);
    };
    let parts: Vec<_> = path.split('/').collect();
    let [owner, repo, "issues" | "pulls", number] = parts.as_slice() else { return Ok(false) };
    if !repo_part(owner) || !repo_part(repo) || !digits(number) { return Ok(false) }
    let detail;
    let actor = if row["sender"].is_object() { &row["sender"] } else {
        let base = format!("/repos/{owner}/{repo}/");
        let target = match subject["latest_comment_url"].as_str() {
            None => format!("/repos/{path}"),
            Some(url) => {
                let Some(tail) = url.strip_prefix(&format!("https://api.github.com{base}")) else { return Ok(false) };
                let parts: Vec<_> = tail.split('/').collect();
                match parts.as_slice() {
                    ["issues" | "pulls", "comments", n] if digits(n) => format!("{base}{tail}"),
                    _ if url == subject["url"] => format!("/repos/{path}"),
                    _ => return Ok(false),
                }
            }
        };
        detail = client.request(&target, None)?;
        current()?;
        &detail["user"]
    };
    let Some(login) = actor["login"].as_str() else { return Ok(false) };
    if actor["type"] == "Bot" || login.ends_with("[bot]") { return Ok(false) }
    let external = format!("{owner}:{repo}:{number}:{thread}:{stamp}");
    Ok(inbox.enqueue(channel, &external, login, thread, title)?.is_some())
}

const LINEAR_QUERY: &str = "query Inbox($filter: NotificationFilter, $after: String) {
    viewer { id }
    notifications(first: 50, orderBy: updatedAt, filter: $filter, after: $after) {
        pageInfo { hasNextPage endCursor }
        nodes { id updatedAt ... on IssueNotification {
            category actor { id } botActor { name } issue { id title } comment { body }
        } }
    }
}
";

fn linear_message(channel: &ChannelConfig, inbox: &Inbox, row: &Value, viewer: &Value, stamp: &str) -> Result<bool, Fault> {
    if !matches!(row["category"].as_str(), Some("assignments" | "mentions" | "commentsAndReplies"))
        || row.get("botActor").is_some_and(|actor| !actor.is_null()) || row["actor"]["id"] == *viewer { return Ok(false) }
    let (Some(id), Some(sender), Some(chat), Some(title)) = (row["id"].as_str(), row["actor"]["id"].as_str(),
        row["issue"]["id"].as_str(), row["issue"]["title"].as_str()) else { return Ok(false) };
    let text = row["comment"]["body"].as_str().map_or_else(|| title.to_owned(), |body| format!("{title}\n{body}"));
    Ok(inbox.enqueue(channel, &format!("{id}:{stamp}"), sender, chat, &text)?.is_some())
}

fn poll_notifications(client: &mut impl Http, channel: &ChannelConfig, inbox: &Inbox, cursor: &mut String,
    current: &impl Fn() -> Result<(), Fault>) -> Result<usize, Fault>
{
    let github = channel.kind == ChannelKind::GitHub;
    if !cursor.is_empty() { newer(channel.kind, cursor, "")?; }
    let old = cursor.clone();
    let mut after = Value::Null;
    let mut count = 0;
    for page in 1..=10 {
        let response = if github {
            let path = if old.is_empty() { format!("/notifications?per_page=50&page={page}") }
                else { format!("/notifications?per_page=50&page={page}&since={old}") };
            client.request(&path, None)?
        } else {
            let mut filter = serde_json::Map::new();
            if !old.is_empty() { filter.insert("updatedAt".into(), json!({"gte":old})); }
            client.request("", Some(json!({"query":LINEAR_QUERY,"variables":{"filter":filter,"after":after}})))?
        };
        current()?;
        let data = &response["data"];
        let rows = if github { response.as_array() } else {
            if response.get("errors").is_some() { return Err(unavailable()) }
            data["notifications"]["nodes"].as_array()
        }.ok_or_else(unavailable)?;
        for row in rows.iter().rev() {
            let stamp = if github { row.get("updated_at") } else { row.get("updatedAt") }
                .and_then(Value::as_str).ok_or_else(unavailable)?;
            if !newer(channel.kind, stamp, &old)? && stamp != old { continue }
            if newer(channel.kind, stamp, cursor)? { *cursor = stamp.to_owned(); }
            let accepted = if github { github_message(client, channel, inbox, row, stamp, current)? }
                else { linear_message(channel, inbox, row, &data["viewer"]["id"], stamp)? };
            count += usize::from(accepted);
        }
        if old.is_empty() { return Ok(count) }
        if github {
            if rows.len() < 50 { return Ok(count) }
        } else {
            let info = data.pointer("/notifications/pageInfo").ok_or_else(unavailable)?;
            if info.get("hasNextPage").and_then(Value::as_bool) != Some(true) { return Ok(count) }
            after = info.get("endCursor").ok_or_else(unavailable)?.clone();
            if !after.is_string() { return Err(unavailable()) }
        }
    }
    Err(Fault::TooBig)
}

fn passive() -> Fault {
    Fault::Text(format!("{:?} · {} · {}", ChannelKind::Webhook, tr!("Check now"), tr!("Unavailable here")))
}

fn poll_once(client: &mut impl Http, channel: &ChannelConfig, inbox: &Inbox, cursors: &mut Cursors,
    current: impl Fn() -> Result<(), Fault>) -> Result<usize, Fault>
{
    channel.validate()?;
    if !channel.enabled { return Err(unavailable()) }
    match channel.kind {
        ChannelKind::Webhook => Err(passive()),
        ChannelKind::Telegram => {
            let slot = cursors.entry(String::new()).or_insert_with(|| "0".into());
            let (next, count) = telegram_poll_once(client, channel, inbox, slot.parse().map_err(|_| unavailable())?, current)?;
            *slot = next.to_string();
            Ok(count)
        }
        ChannelKind::Slack | ChannelKind::Discord => {
            let mut count = 0;
            cursors.retain(|chat, _| channel.who_can_ask.allow_chats.contains(chat));
            for chat in &channel.who_can_ask.allow_chats {
                count += poll_chat(client, channel, inbox, chat, cursors.entry(chat.clone()).or_default(), &current)?;
            }
            Ok(count)
        }
        ChannelKind::GitHub | ChannelKind::Linear => {
            poll_notifications(client, channel, inbox, cursors.entry(String::new()).or_default(), &current)
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct WebhookMessage {
    external_id: String,
    sender: String,
    chat_id: String,
    text: String,
}

fn authenticated(expected: &str, supplied: &str) -> bool {
    use sha2::{Digest, Sha256};
    if expected.is_empty() || supplied.len() > 512 { return false }
    let a = Sha256::digest(expected.as_bytes());
    let b = Sha256::digest(supplied.as_bytes());
    let mut diff = 0u8;
    for (&left, &right) in a.iter().zip(b.iter()) {
        diff |= std::hint::black_box(left ^ right);
    }
    diff == 0
}

fn webhook(channel: &ChannelConfig, inbox: &Inbox, header: &str, body: &[u8],
    secret: impl FnOnce(&ChannelConfig) -> Result<String, Fault>) -> Result<Option<String>, Fault>
{
    channel.validate()?;
    if channel.kind != ChannelKind::Webhook || !channel.enabled || body.len() > 2 * BODY_LIMIT { return Err(unavailable()) }
    let secret = secret(channel)?;
    if !authenticated(&secret, header) { return Err(unavailable()) }
    let mut message: WebhookMessage = serde_json::from_slice(body).map_err(|_| unavailable())?;
    if message.text.len() > BODY_LIMIT || message.text.trim().is_empty()
        || [&message.external_id, &message.sender, &message.chat_id].iter().any(|id| id.contains(&secret)) {
        return Err(unavailable());
    }
    message.text = message.text.replace(&secret, crate::report::GONE);
    // enqueue applies the same default-deny policy, scrubbing and replay check.
    inbox.enqueue(channel, &message.external_id, &message.sender, &message.chat_id, &message.text)
}

pub(in crate::workspace) fn verify_and_enqueue_webhook(channel: &ChannelConfig, inbox: &Inbox,
    secret_header: &str, body_bytes: &[u8]) -> Result<Option<String>, Fault>
{
    webhook(channel, inbox, secret_header, body_bytes, credential)
}

// A second window must not send the same pending reply while the first
// request is in flight. The inbox has its own, much shorter write lock.
fn channel_turn(store: &Store, id: &AssistantId, channel: &ChannelConfig)
    -> Result<(crate::install::Held, std::path::PathBuf), Fault>
{
    let key = crate::sha256::hex(format!("{}\0{}", id.as_str(), channel.id).as_bytes());
    let dir = crate::config::data_dir().join("bot-telegram").join(key);
    crate::atomic_file::private_folder(&dir).map_err(|e| Fault::Disk(crate::io_words::why(&e)))?;
    let path = dir.join(match channel.kind {
        ChannelKind::Telegram => "offset", ChannelKind::Slack => "slack", ChannelKind::Discord => "discord",
        ChannelKind::GitHub => "github", ChannelKind::Linear => "linear", ChannelKind::Webhook => "webhook",
    });
    let turn = crate::install::hold(&path);
    if turn.gave_up() { return Err(unavailable()) }
    current(store, id, channel)?;
    Ok((turn, path))
}

pub(in crate::workspace) fn poll(store: &Store, id: &AssistantId, channel: &ChannelConfig) -> Result<usize, Fault> {
    poll_channel(store, id, channel)
}

pub(in crate::workspace) fn poll_channel(store: &Store, id: &AssistantId, channel: &ChannelConfig) -> Result<usize, Fault> {
    use crate::atomic_file;
    if channel.kind == ChannelKind::Webhook { return Err(passive()) }
    let (_turn, path) = channel_turn(store, id, channel)?;
    let (bytes, version) = crate::assistants::soul::read(&path, 65536).map_err(|e| Fault::Disk(crate::io_words::why(&e)))?;
    let mut cursors = Cursors::new();
    if version.is_some() {
        if channel.kind == ChannelKind::Telegram {
            let offset: i64 = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
            cursors.insert(String::new(), offset.to_string());
        } else {
            cursors = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
        }
    }
    let count = poll_once(&mut Https(channel), channel, &Inbox::here(id), &mut cursors, || current(store, id, channel))?;
    let next = if channel.kind == ChannelKind::Telegram { cursors[""].as_bytes().to_vec() }
        else { serde_json::to_vec(&cursors).map_err(|_| unavailable())? };
    if next != bytes {
        atomic_file::write(&path, &next, atomic_file::PRIVATE).map_err(|e| Fault::Disk(crate::io_words::why(&e)))?;
    }
    Ok(count)
}

pub(in crate::workspace) fn send_reply(store: &Store, id: &AssistantId, channel: &ChannelConfig,
    message: &str, text: &str, approved: bool) -> Result<(), Fault>
{
    send_channel_reply(store, id, channel, message, text, approved)
}

pub(in crate::workspace) fn send_channel_reply(store: &Store, id: &AssistantId, channel: &ChannelConfig,
    message: &str, text: &str, approved: bool) -> Result<(), Fault>
{
    let (_turn, _) = channel_turn(store, id, channel)?;
    reply_once(&mut Https(channel), channel, &Inbox::here(id), message, text, approved)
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
    impl Http for Fake {
        fn request(&mut self, method: &str, body: Option<Value>) -> Result<Value, Fault> {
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
        assert!(reply_once(&mut fake, &channel, &inbox, &id, "Answer", false).is_err());
        assert!(reply_once(&mut fake, &channel, &inbox, &id, "token=abc", true).is_err());
        assert_eq!(fake.0.len(), 2);
        assert!(reply_once(&mut fake, &channel, &inbox, &id, "Answer", true).is_err());
        assert_eq!(inbox.pending_count().unwrap(), 1);
        reply_once(&mut fake, &channel, &inbox, &id, "Answer", true).unwrap();
        assert_eq!(fake.0[3], json!(["/sendMessage", {"chat_id":-8, "text":"Answer"}]));
        assert_eq!(inbox.read().unwrap()[0].status, Status::Replied);
        assert!(reply_once(&mut fake, &channel, &inbox, &id, "Again", true).is_err());
    }

    #[test]
    fn automatic_replies_still_require_the_current_sender_and_chat() {
        let mut fake = Fake(vec![], vec![json!({"ok":true,"result":{"chat":{"id":-8}}})]);
        let inbox = inbox();
        let mut channel = channel();
        let id = inbox.enqueue(&channel, "2", "7", "-8", "question").unwrap().unwrap();
        channel.who_can_ask.reply_policy = ReplyPolicy::Auto;
        channel.who_can_ask.allow_senders.clear();
        assert!(reply_once(&mut fake, &channel, &inbox, &id, "reply", true).is_err());
        assert!(fake.0.is_empty());
        channel.who_can_ask.allow_senders.push("7".into());
        reply_once(&mut fake, &channel, &inbox, &id, "reply", false).unwrap();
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

    fn configured(kind: ChannelKind) -> ChannelConfig {
        let mut config = channel();
        config.kind = kind;
        config.who_can_ask.allow_chats = vec!["80".into()];
        if kind == ChannelKind::Webhook { config.endpoint_url = Some("https://example.test/receive".into()); }
        config
    }

    #[test]
    fn chat_watermarks_are_per_room_and_advance_over_bots_and_denials() {
        for kind in [ChannelKind::Slack, ChannelKind::Discord] {
            let mut config = configured(kind);
            config.who_can_ask.allow_chats.push("81".into());
            let inbox = inbox();
            let slack = kind == ChannelKind::Slack;
            let response = if slack {
                json!({"ok":true,"messages":[
                    {"ts":"10.000001","user":"7","text":"bot","bot_id":"abc"},
                    {"ts":"9.000003","user":"7","text":"echo","subtype":"bot_message"},
                    {"ts":"9.000002","user":"8","text":"unknown"},
                    {"ts":"9.000001","user":"7","text":"token=canary"}
                ]})
            } else {
                json!([
                    {"id":"100","author":{"id":"7","bot":true},"content":"echo"},
                    {"id":"99","author":{"id":"7"},"content":"echo","webhook_id":"12"},
                    {"id":"98","author":{"id":"8"},"content":"unknown"},
                    {"id":"97","author":{"id":"7"},"content":"token=canary"}
                ])
            };
            let mut fake = Fake(vec![], vec![response; 4]);
            let mut cursors = Cursors::new();
            for n in [2, 0] {
                assert_eq!(poll_once(&mut fake, &config, &inbox, &mut cursors, || Ok(())).unwrap(), n);
            }
            assert_eq!(cursors.len(), 2);
            assert_eq!(cursors["80"], if slack { "10.000001" } else { "100" });
            assert!(fake.0[2][0].as_str().unwrap().contains(if slack { "oldest=10.000001" } else { "after=100" }));
            let rows = inbox.read().unwrap();
            assert_eq!(rows.len(), 2);
            assert_ne!(rows[0].external_id, rows[1].external_id);
            assert!(rows.iter().all(|m| m.sender == "7" && !m.text.contains("canary")));
        }
    }

    #[test]
    fn github_checks_author_and_never_follows_a_foreign_link() {
        let config = configured(ChannelKind::GitHub);
        let inbox = inbox();
        let event = |kind, url, sender| json!({"id":"80","updated_at":"2026-04-04T10:00:00Z",
            "subject":{"type":kind,"title":"Review","url":"https://api.github.com/repos/a/b/pulls/42",
                "latest_comment_url":url}, "sender":sender});
        let batch = json!([
            event("PullRequest", "https://api.github.com/repos/a/b/issues/comments/100", Value::Null),
            event("Issue", "https://other.invalid/repos/a/b/issues/comments/100", Value::Null),
            event("Issue", "", json!({"login":"7","type":"Bot"})),
            event("Issue", "", json!({"login":"unknown","type":"User"})),
            event("Release", "", json!({"login":"7"}))
        ]);
        let mut fake = Fake(vec![], vec![batch, json!({"user":{"login":"7","type":"User"}}), json!([]), json!({"id":12})]);
        let mut cursors = Cursors::new();
        assert_eq!(poll_once(&mut fake, &config, &inbox, &mut cursors, || Ok(())).unwrap(), 1);
        assert_eq!(fake.0[1][0], "/repos/a/b/issues/comments/100");
        assert_eq!(poll_once(&mut fake, &config, &inbox, &mut cursors, || Ok(())).unwrap(), 0);
        assert!(fake.0[2][0].as_str().unwrap().contains("since=2026-04-04T10:00:00Z"));
        let item = inbox.read().unwrap().remove(0);
        assert_eq!(item.text, "Review");
        reply_once(&mut fake, &config, &inbox, &item.id, "Answer", true).unwrap();
        assert_eq!(fake.0[3], json!(["/repos/a/b/issues/42/comments",{"body":"Answer"}]));
    }

    #[test]
    fn linear_admits_issue_and_comment_notifications_without_self_echoes() {
        let config = configured(ChannelKind::Linear);
        let inbox = inbox();
        let event = |id, category, sender, bot| json!({"id":id,"category":category,"updatedAt":"2026-04-04T10:00:00.000Z",
            "issue":{"id":"80","title":"Issue"},"comment":{"body":"token=canary"},"actor":{"id":sender},"botActor":bot});
        let batch = json!({"data":{"viewer":{"id":"9"},"notifications":{"pageInfo":{"hasNextPage":false},"nodes":[
            event("a","mentions","7",Value::Null), event("b","assignments","7",Value::Null),
            event("c","commentsAndReplies","7",Value::Null), event("d","mentions","9",Value::Null),
            event("e","mentions","7",json!({"name":"bot"})), event("f","mentions","12",Value::Null)
        ]}}});
        let mut fake = Fake(vec![], vec![batch.clone(), batch, json!({"errors":[{}]})]);
        let mut cursors = Cursors::new();
        for n in [3, 0] {
            assert_eq!(poll_once(&mut fake, &config, &inbox, &mut cursors, || Ok(())).unwrap(), n);
        }
        assert_eq!(fake.0[1][1]["variables"]["filter"]["updatedAt"]["gte"], "2026-04-04T10:00:00.000Z");
        assert!(inbox.read().unwrap().iter().all(|m| !m.text.contains("canary")));
        assert!(poll_once(&mut fake, &config, &inbox, &mut cursors, || Ok(())).is_err());
    }

    #[test]
    fn webhook_verifies_the_whole_header_before_parsing_and_never_accepts_local_state() {
        let config = configured(ChannelKind::Webhook);
        let inbox = inbox();
        let mut fake = Fake(vec![], vec![]);
        assert!(poll_once(&mut fake, &config, &inbox, &mut Cursors::new(), || Ok(())).is_err());
        let body = br#"{"external_id":"a","sender":"7","chat_id":"80","text":"fake-shared token=canary"}"#;
        let send = |header: &str, body: &[u8]| webhook(&config, &inbox, header, body, |_| Ok("fake-shared".into()));
        for header in ["", "fake-share", "fake-shared ", "Fake-shared", "fake-shareD"] {
            assert!(send(header, body).is_err());
        }
        assert!(send("fake-shared", &vec![b' '; 2 * BODY_LIMIT + 1]).is_err());
        assert!(send("fake-shared", br#"{"external_id":"a","sender":"7","chat_id":"80","text":"hi","status":"Replied"}"#).is_err());
        assert!(send("fake-shared", br#"{"external_id":"a","sender":"8","chat_id":"80","text":"hi"}"#).unwrap().is_none());
        assert_eq!(inbox.pending_count().unwrap(), 0);
        assert!(send("fake-shared", body).unwrap().is_some());
        assert!(send("fake-shared", body).unwrap().is_none());
        let item = inbox.read().unwrap().remove(0);
        assert!(!item.text.contains("canary") && !item.text.contains("fake-shared"));
    }

    #[test]
    fn every_adapter_checks_current_admission_and_consent_before_sending() {
        for (kind, response) in [
            (ChannelKind::Telegram, json!({"ok":true,"result":{"chat":{"id":80}}})),
            (ChannelKind::Slack, json!({"ok":true,"channel":"80"})),
            (ChannelKind::Discord, json!({"channel_id":"80","id":"101"})),
            (ChannelKind::GitHub, json!({"id":1})),
            (ChannelKind::Linear, json!({"data":{"commentCreate":{"success":true}}})),
            (ChannelKind::Webhook, Value::Null),
        ] {
            let mut config = configured(kind);
            let inbox = inbox();
            let mut fake = Fake(vec![], vec![response.clone(), response]);
            for (index, policy) in [ReplyPolicy::Ask, ReplyPolicy::Auto].into_iter().enumerate() {
                let key = format!("owner:repo:42:80:{index}");
                let id = inbox.enqueue(&config, &key, "7", "80", "question").unwrap().unwrap();
                config.who_can_ask.reply_policy = policy;
                config.who_can_ask.allow_senders.clear();
                assert!(reply_once(&mut fake, &config, &inbox, &id, "answer", true).is_err());
                config.who_can_ask.allow_senders.push("7".into());
                config.who_can_ask.default_deny = false;
                assert!(reply_once(&mut fake, &config, &inbox, &id, "answer", true).is_err());
                config.who_can_ask.default_deny = true;
                if policy == ReplyPolicy::Ask {
                    assert!(reply_once(&mut fake, &config, &inbox, &id, "answer", false).is_err());
                }
                assert!(reply_once(&mut fake, &config, &inbox, &id, "token=canary", true).is_err());
                assert_eq!(fake.0.len(), index);
                reply_once(&mut fake, &config, &inbox, &id, "answer", policy == ReplyPolicy::Ask).unwrap();
                assert!(reply_once(&mut fake, &config, &inbox, &id, "again", true).is_err());
                assert_eq!(inbox.pending_count().unwrap(), 0);
            }
            assert_eq!(fake.0.len(), 2);
        }
    }

    #[test]
    fn curl_config_keeps_tokens_in_one_header_and_escapes_payloads() {
        for (kind, scheme) in [(ChannelKind::Slack, "Bearer "), (ChannelKind::Discord, "Bot "),
            (ChannelKind::GitHub, "Bearer "), (ChannelKind::Linear, "")] {
            let input = curl_input(&configured(kind), "fake-value", "", Some(json!({"text":"test\"\nurl = fake"}))).unwrap();
            assert_eq!(input.lines().count(), 3);
            assert_eq!(input.lines().next().unwrap(), format!("header = \"Authorization: {scheme}fake-value\""));
            assert_eq!(input.matches("fake-value").count(), 1);
        }
    }
}

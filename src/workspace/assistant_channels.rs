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

    fn prepare_reply<'a>(&'a mut self, path: &'a str, body: Value)
        -> Result<impl FnOnce() -> Result<Value, Fault> + 'a, Fault>
    {
        Ok(move || self.request(path, Some(body)))
    }
}

struct Https<'a>(&'a ChannelConfig);

// Build the complete request before claiming a reply. Never give curl a
// credential in argv or let an inbound secret become callback data.
fn curl_input(channel: &ChannelConfig, lookup: impl Fn(&str) -> Option<String>, path: &str, body: Option<Value>)
    -> Result<String, Fault>
{
    channel.validate()?;
    let credential = |name: &str| lookup(name).filter(|s| channels::valid_channel_token(s)).ok_or_else(unavailable);
    let token = credential(channel.token_env_var.as_deref().ok_or_else(unavailable)?)?;
    let base = channel.kind.endpoint().or_else(|| channel.callback().map(|(url, _)| url)).ok_or_else(unavailable)?;
    let mut input = match channel.kind {
        ChannelKind::Telegram => {
            let (bot, key) = token.split_once(':').ok_or_else(unavailable)?;
            if bot.is_empty() || bot.len() > 20 || !bot.bytes().all(|b| b.is_ascii_digit())
                || !(20..=128).contains(&key.len()) || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            { return Err(unavailable()) }
            format!("url = \"{base}/bot{token}{path}\"\n")
        }
        ChannelKind::Webhook => {
            let (_, variable) = channel.callback().ok_or_else(unavailable)?;
            let payload = body.as_ref().and_then(Value::as_object).ok_or_else(unavailable)?;
            if !path.is_empty() || payload.values().any(|value| value.as_str().is_none_or(|s| s.contains(&token))) {
                return Err(unavailable());
            }
            let mut input = format!("url = \"{base}\"\n");
            if let Some(name) = variable {
                let bearer = credential(name)?;
                if !bearer.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b)) {
                    return Err(unavailable());
                }
                input.push_str(&format!("header = \"Authorization: Bearer {bearer}\"\n"));
            }
            input
        }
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
    if channel.kind == ChannelKind::Webhook && input.contains(&token) { return Err(unavailable()) }
    Ok(input)
}

impl Http for Https<'_> {
    fn request(&mut self, path: &str, body: Option<Value>) -> Result<Value, Fault> {
        self.send(curl_input(self.0, |name| std::env::var(name).ok(), path, body)?)
    }

    fn prepare_reply<'a>(&'a mut self, path: &'a str, body: Value)
        -> Result<impl FnOnce() -> Result<Value, Fault> + 'a, Fault>
    {
        let input = curl_input(self.0, |name| std::env::var(name).ok(), path, Some(body))?;
        Ok(move || self.send(input))
    }
}

impl Https<'_> {
    #[cfg(test)]
    fn send(&self, _: String) -> Result<Value, Fault> { Err(unavailable()) }

    #[cfg(not(test))]
    fn send(&self, input: String) -> Result<Value, Fault> {
        use std::{io::{Read, Write}, process::Stdio};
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
        if let Some((url, bearer)) = self.0.callback() {
            command.env_remove(channels::WEBHOOK_HEADER_ENV);
            if let Some(name) = bearer { command.env_remove(name); }
            if url.starts_with("http://") { command.args(["--proto", "=http", "--noproxy", "*"]); }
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
    count: &mut usize, still_enabled: impl FnOnce() -> Result<(), Fault>) -> Result<i64, Fault>
{
    channel.validate()?;
    if !channel.enabled || channel.kind != ChannelKind::Telegram || offset < 0 { return Err(unavailable()) }
    let response = client.request("/getUpdates", Some(json!({"offset": offset, "limit": 50, "timeout": 0, "allowed_updates": ["message"]})))?;
    still_enabled()?;
    let updates = response["result"].as_array().filter(|_| response["ok"] == true).ok_or_else(unavailable)?;
    let mut next = offset;
    for update in updates {
        let n = update["update_id"].as_i64().ok_or_else(unavailable)?;
        if n < offset { continue }
        next = next.max(n.checked_add(1).ok_or_else(unavailable)?);
        let message = &update["message"];
        // Anonymous group posts and automated senders cannot speak for a user.
        if message.get("sender_chat").is_some() || message["from"]["is_bot"] == true { continue }
        let (Some(sender), Some(chat), Some(text)) = (message["from"]["id"].as_i64(),
            message["chat"]["id"].as_i64(), message["text"].as_str()) else { continue };
        if inbox.enqueue(channel, &n.to_string(), &sender.to_string(), &chat.to_string(), text)?.is_some() { *count += 1; }
    }
    Ok(next)
}

fn reply_once(client: &mut impl Http, channel: &ChannelConfig, inbox: &Inbox, id: &str,
    text: &str, approved: bool) -> Result<(), Fault>
{
    if !super::can_reply(channel) || text.trim().is_empty()
        || text.len() > BODY_LIMIT || channels::scrub(text) != text { return Err(unavailable()) }
    let item = inbox.read()?.into_iter().find(|m| m.id == id && m.channel_id == channel.id && m.kind == channel.kind
        && matches!(m.status, Status::Pending | Status::Routed)).ok_or_else(unavailable)?;
    match channel.who_can_ask.admit(&item.sender, &item.chat_id) {
        Admission::Allowed(ReplyPolicy::Auto) => {}
        Admission::Allowed(ReplyPolicy::Ask) if approved => {}
        _ => return Err(unavailable()),
    }
    let chat = item.chat_id.as_str();
    let (path, payload) = match channel.kind {
        ChannelKind::Telegram => {
            let chat = chat.parse::<i64>().map_err(|_| unavailable())?;
            ("/sendMessage".into(), json!({"chat_id":chat, "text":text}))
        }
        ChannelKind::Slack => ("/chat.postMessage".into(), json!({"channel":chat, "text":text})),
        ChannelKind::Discord => (discord_path(chat)?, json!({"content":text, "allowed_mentions":{"parse":[]}})),
        ChannelKind::GitHub => {
            let parts = item.external_id.splitn(5, ':').collect::<Vec<_>>();
            let [owner, repo, number, thread, _] = parts.as_slice() else { return Err(unavailable()) };
            if *thread != chat || !repo_part(owner) || !repo_part(repo) || !digits(number) { return Err(unavailable()) }
            (format!("/repos/{owner}/{repo}/issues/{number}/comments"), json!({"body":text}))
        }
        ChannelKind::Linear => {
            let mutation = "mutation Reply($issue: String!, $body: String!) {
                commentCreate(input: {issueId: $issue, body: $body}) { success comment { id } }
            }
";
            (String::new(), json!({"query":mutation, "variables":{"issue":chat, "body":text}}))
        }
        ChannelKind::Webhook => (String::new(),
            json!({"external_id":item.external_id, "chat_id":chat, "sender":item.sender, "text":text})),
    };
    let uncertain = || Fault::Text(tr_f!("Delivery to {}{on} unconfirmed: {why}", channel.label,
        on = "", why = tr!("Needs attention")));
    let send = client.prepare_reply(&path, payload)?;
    let claim = inbox.claim_reply(&item, text)?;
    let response = send().map_err(|_| uncertain())?;
    // Only an explicit refusal can release a claim. A transport error, an
    // unexpected response or a lost local receipt leaves it in place.
    let refused = match channel.kind {
        ChannelKind::Telegram => matches!(response["error_code"].as_u64(), Some(400 | 401 | 403 | 404 | 429)),
        ChannelKind::Slack => matches!(response["error"].as_str(), Some("invalid_auth" | "not_authed" | "channel_not_found"
            | "not_in_channel" | "missing_scope" | "is_archived" | "msg_too_long" | "ratelimited")),
        _ => false,
    };
    if refused && response["ok"] == false && response["result"].is_null() && response["ts"].is_null() {
        inbox.rejected(claim)?;
        return Err(unavailable());
    }
    let (ok, receipt) = match channel.kind {
        ChannelKind::Telegram => (response["ok"] == true && response["result"]["chat"]["id"].as_i64() == chat.parse::<i64>().ok(),
            response["result"]["message_id"].as_i64().map(|n| n.to_string())),
        ChannelKind::Slack => (response["ok"] == true && response["channel"] == chat,
            response["ts"].as_str().map(str::to_owned)),
        ChannelKind::Discord => (response["channel_id"] == chat && response["id"].as_str().is_some(),
            response["id"].as_str().map(str::to_owned)),
        ChannelKind::GitHub => (response["id"].is_u64(), response["id"].as_u64().map(|n| n.to_string())),
        ChannelKind::Linear => (response.get("errors").is_none()
            && response.pointer("/data/commentCreate/success") == Some(&Value::Bool(true)),
            response.pointer("/data/commentCreate/comment/id").and_then(Value::as_str).map(str::to_owned)),
        ChannelKind::Webhook => (true, None),
    };
    if !ok { return Err(uncertain()) }
    inbox.mark_replied(claim, receipt).map_err(|_| uncertain())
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
    count: &mut usize, current: &impl Fn() -> Result<(), Fault>) -> Result<(), Fault>
{
    let slack = channel.kind == ChannelKind::Slack;
    if !cursor.is_empty() { newer(channel.kind, cursor, "")?; }
    let old = cursor.clone();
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
                && inbox.enqueue(channel, &format!("{chat}:{id}"), from, chat, text)?.is_some() { *count += 1; }
        }
        // Slack returns the newest page first. Do not advance past a gap.
        if !slack || response["has_more"] != true || old.is_empty() { return Ok(()) }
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
    count: &mut usize, current: &impl Fn() -> Result<(), Fault>) -> Result<(), Fault>
{
    let github = channel.kind == ChannelKind::GitHub;
    if !cursor.is_empty() { newer(channel.kind, cursor, "")?; }
    let old = cursor.clone();
    let mut after = Value::Null;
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
            *count += usize::from(accepted);
        }
        if old.is_empty() { return Ok(()) }
        if github {
            if rows.len() < 50 { return Ok(()) }
        } else {
            let info = data.pointer("/notifications/pageInfo").ok_or_else(unavailable)?;
            if info.get("hasNextPage").and_then(Value::as_bool) != Some(true) { return Ok(()) }
            after = info.get("endCursor").ok_or_else(unavailable)?.clone();
            if !after.is_string() { return Err(unavailable()) }
        }
    }
    Err(Fault::TooBig)
}

fn passive() -> Fault {
    Fault::Text(format!("{:?} · {} · {}", ChannelKind::Webhook, tr!("Check now"), tr!("Unavailable here")))
}

// A count records committed inbox writes, even on a later failure. Only a
// complete stream can publish its high-water mark to the next poll.
fn poll_once(client: &mut impl Http, channel: &ChannelConfig, inbox: &Inbox, cursors: &mut Cursors,
    count: &mut usize, current: impl Fn() -> Result<(), Fault>) -> Result<(), Fault>
{
    channel.validate()?;
    if !channel.enabled { return Err(unavailable()) }
    match channel.kind {
        ChannelKind::Webhook => return Err(passive()),
        ChannelKind::Telegram => {
            let offset = cursors.get("").map_or("0", String::as_str).parse().map_err(|_| unavailable())?;
            let next = telegram_poll_once(client, channel, inbox, offset, count, current)?;
            cursors.insert(String::new(), next.to_string());
        }
        ChannelKind::Slack | ChannelKind::Discord => {
            cursors.retain(|chat, _| channel.who_can_ask.allow_chats.contains(chat));
            for chat in &channel.who_can_ask.allow_chats {
                let mut next = cursors.get(chat).cloned().unwrap_or_default();
                poll_chat(client, channel, inbox, chat, &mut next, count, &current)?;
                cursors.insert(chat.clone(), next);
            }
        }
        ChannelKind::GitHub | ChannelKind::Linear => {
            let mut next = cursors.get("").cloned().unwrap_or_default();
            poll_notifications(client, channel, inbox, &mut next, count, &current)?;
            cursors.insert(String::new(), next);
        }
    }
    Ok(())
}

// A second window must not send the same pending reply while the first
// request is in flight. The inbox has its own, much shorter write lock.
fn channel_turn(store: &Store, id: &AssistantId, channel: &ChannelConfig)
    -> Result<(crate::install::Held, std::path::PathBuf), Fault>
{
    let path = cursor_path(&crate::config::data_dir(), id, channel);
    crate::atomic_file::private_folder(path.parent().ok_or_else(unavailable)?)
        .map_err(|e| Fault::Disk(crate::io_words::why(&e)))?;
    let turn = crate::install::hold(&path);
    if turn.gave_up() { return Err(unavailable()) }
    current(store, id, channel)?;
    Ok((turn, path))
}

fn cursor_path(data: &std::path::Path, id: &AssistantId, channel: &ChannelConfig) -> std::path::PathBuf {
    let key = crate::sha256::hex(format!("{}\0{}", id.as_str(), channel.id).as_bytes());
    data.join("bot-telegram").join(key).join(match channel.kind {
        ChannelKind::Telegram => "offset", ChannelKind::Slack => "slack", ChannelKind::Discord => "discord",
        ChannelKind::GitHub => "github", ChannelKind::Linear => "linear", ChannelKind::Webhook => "webhook",
    })
}

fn poll_channel(store: &Store, id: &AssistantId, channel: &ChannelConfig, count: &mut usize) -> Result<(), Fault> {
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
    let previous = cursors.clone();
    let result = poll_once(&mut Https(channel), channel, &Inbox::here(id), &mut cursors, count, || current(store, id, channel));
    if cursors == previous { return result }
    let next = if channel.kind == ChannelKind::Telegram { cursors[""].as_bytes().to_vec() }
        else { serde_json::to_vec(&cursors).map_err(|_| unavailable())? };
    atomic_file::write(&path, &next, atomic_file::PRIVATE).map_err(|e| Fault::Disk(crate::io_words::why(&e)))?;
    result
}

pub(in crate::workspace) struct PollOutcome {
    pub(in crate::workspace) channel_id: String,
    pub(in crate::workspace) label: String,
    pub(in crate::workspace) admitted: usize,
    pub(in crate::workspace) error: Option<Fault>,
}

pub(in crate::workspace) struct PollReport {
    pub(in crate::workspace) outcomes: Vec<PollOutcome>,
    pub(in crate::workspace) total: usize,
}

impl PollReport {
    pub(in crate::workspace) fn notice(&self) -> Result<String, String> {
        if self.outcomes.is_empty() { return Err(tr!("Unavailable here").into()) }
        let mut lines = vec![format!("{} · {}", tr!("Messages"), self.total)];
        let mut failed = false;
        for outcome in &self.outcomes {
            let mut line = format!("{} · {}", outcome.label, outcome.admitted);
            if let Some(why) = &outcome.error {
                failed = true;
                match why {
                    Fault::Full { most, .. } => line.push_str(&format!(" · {} · {} ({most})", tr!("Bot Inbox"), tr!("Full"))),
                    _ => line.push_str(&format!(" · {why}")),
                }
            }
            lines.push(line);
        }
        let words = lines.join("\n");
        if failed { Err(words) } else { Ok(words) }
    }
}

fn collect_polls(rows: &[ChannelConfig], mut poll: impl FnMut(&ChannelConfig, &mut usize) -> Result<(), Fault>) -> PollReport {
    let mut report = PollReport { outcomes: Vec::new(), total: 0 };
    for channel in rows.iter().filter(|row| super::can_poll(row)) {
        let mut admitted = 0;
        let error = poll(channel, &mut admitted).err();
        report.total += admitted;
        report.outcomes.push(PollOutcome { channel_id: channel.id.clone(), label: channel.label.clone(), admitted, error });
    }
    report
}

pub(in crate::workspace) fn poll_channels(store: &Store, id: &AssistantId, rows: &[ChannelConfig]) -> PollReport {
    collect_polls(rows, |channel, count| poll_channel(store, id, channel, count))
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
        if self.machine.is_some() || !self.assistants_seen().snapshot.get(id)
            .is_some_and(|one| one.is_active() && one.host.is_empty()) { return Err(unavailable()) }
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
        inbox.route_with(message, binding.as_str(), |current| {
            if current != &item { return Err(missing()) }
            self.space_conversation(pane, id, cx);
            self.focus_pane(pane, window, cx);
            chat.update(cx, |view, cx| view.add_text(&item.text, window, cx));
            cx.notify();
            if chat.read(cx).draft(cx) != item.text { return Err(missing()) }
            Ok(())
        })
    }

    #[cfg(not(test))]
    pub(super) fn check_telegram(&mut self, id: AssistantId, cx: &mut Context<Self>) {
        let store = self.assistants.store.clone();
        let Ok(rows) = self.bot_channels(&id) else { return };
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move {
                let telegram = rows.into_iter().filter(|c| c.kind == ChannelKind::Telegram).collect::<Vec<_>>();
                poll_channels(&store, &id, &telegram).notice()
            }).await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(words) => this.say_here(words, false, cx),
                Err(why) => this.say_here(why.to_string(), true, cx),
            });
        }).detach();
    }
}

#[cfg(test)]
mod telegram_tests {
    use super::*;
    use crate::assistants::channels::{ChannelEndpoint, WhoCanAsk};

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

    fn check(client: &mut impl Http, channel: &ChannelConfig, inbox: &Inbox, cursors: &mut Cursors) -> Result<usize, Fault> {
        let mut count = 0;
        poll_once(client, channel, inbox, cursors, &mut count, || Ok(()))?;
        Ok(count)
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
        let mut fake = Fake(vec![], vec![batch.clone(), batch, json!({"ok":false,"error_code":403}), json!({"ok":true,"result":{"chat":{"id":-8}}})]);
        for expected in [1, 0] {
            let mut cursors = Cursors::from([(String::new(), "1".into())]);
            assert_eq!(check(&mut fake, &channel, &inbox, &mut cursors).unwrap(), expected);
            assert_eq!(cursors[""], "6");
        }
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
    fn ambiguous_delivery_blocks_retries_and_conflicting_actions_across_windows() {
        struct Timeout {
            other: Inbox,
            row: crate::assistants::inbox::InboundMessage,
            sends: usize,
        }
        impl Http for Timeout {
            fn request(&mut self, _: &str, _: Option<Value>) -> Result<Value, Fault> {
                self.sends += 1;
                // The durable claim must already exist when the provider sees the request.
                assert!(self.other.dismiss(&self.row.id).is_err());
                assert!(self.other.mark_routed(&self.row.id, "thread").is_err());
                assert!(self.other.claim_reply(&self.row, "again").is_err());
                Err(unavailable())
            }
        }
        let data = crate::testkit::scratch::fresh("ambiguous-reply");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let inbox = Inbox::at(&data, &owner);
        let channel = channel();
        let id = inbox.enqueue(&channel, "7", "7", "-8", "hi").unwrap().unwrap();
        let mut client = Timeout { other: Inbox::at(&data, &owner), row: inbox.read().unwrap().remove(0), sends: 0 };
        assert!(reply_once(&mut client, &channel, &inbox, &id, "hello", true).is_err());
        let reopened = Inbox::at(&data, &owner);
        assert!(reply_once(&mut client, &channel, &reopened, &id, "different text", true).is_err());
        assert_eq!(client.sends, 1);
        assert!(reopened.dismiss(&id).is_err());
    }

    #[test]
    fn an_unexpected_success_response_is_not_a_definite_refusal() {
        let inbox = inbox();
        let channel = channel();
        let id = inbox.enqueue(&channel, "4", "7", "-8", "hi").unwrap().unwrap();
        let mut fake = Fake(vec![], vec![json!({"ok":true,"result":{"chat":{"id":80}}})]);
        for _ in 0..2 { assert!(reply_once(&mut fake, &channel, &inbox, &id, "reply", true).is_err()); }
        assert_eq!(fake.0.len(), 1);
        assert!(inbox.dismiss(&id).is_err());
    }

    #[test]
    fn capacity_stops_before_acknowledgement_and_retry_counts_only_new_work() {
        use crate::assistants::inbox::CAPACITY;
        let inbox = inbox();
        let channel = channel();
        for n in 1..CAPACITY { inbox.enqueue(&channel, &n.to_string(), "7", "-8", "hi").unwrap().unwrap(); }
        let rows = inbox.read().unwrap();
        inbox.mark_routed(&rows[0].id, "thread").unwrap();
        let batch = json!({"ok":true,"result":[
            {"update_id":200,"message":{"from":{"id":7},"chat":{"id":-8},"text":"last available"}},
            {"update_id":201,"message":{"from":{"id":7},"chat":{"id":-8},"text":"next"}}
        ]});
        let mut fake = Fake(vec![], vec![batch; 3]);
        let mut cursors = Cursors::from([(String::new(), "200".into())]);
        for admitted in [1, 0] {
            let mut count = 0;
            let result = poll_once(&mut fake, &channel, &inbox, &mut cursors, &mut count, || Ok(()));
            assert!(matches!(result, Err(Fault::Full { .. })));
            assert_eq!(count, admitted);
            assert_eq!(cursors[""], "200");
            let saved = inbox.read().unwrap();
            assert_eq!(saved.len(), CAPACITY);
            assert_eq!(saved[0].status, Status::Routed);
            assert_eq!(saved.last().unwrap().external_id, "200");
        }
        inbox.dismiss(&rows[1].id).unwrap();
        assert_eq!(check(&mut fake, &channel, &inbox, &mut cursors).unwrap(), 1);
        assert_eq!(cursors[""], "202");
        assert_eq!(inbox.read().unwrap().last().unwrap().external_id, "201");
    }

    #[test]
    fn changed_account_has_its_own_cursor_and_cannot_answer_old_messages() {
        let data = crate::testkit::scratch::fresh("channel-binding");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let inbox = Inbox::at(&data, &owner);
        let old = channel();
        let mut new = old.clone();
        new.label = "Renamed".into();
        new.who_can_ask.reply_policy = ReplyPolicy::Auto;
        new.rotate_if_changed(&old).unwrap();
        assert_eq!(new.id, old.id);
        new.token_env_var = Some("OTHER_BOT_TOKEN".into());
        new.rotate_if_changed(&old).unwrap();
        assert_ne!(cursor_path(&data, &owner, &new), cursor_path(&data, &owner, &old));
        let a = inbox.enqueue(&old, "1", "7", "-8", "first").unwrap().unwrap();
        let b = inbox.enqueue(&new, "1", "7", "-8", "second").unwrap().unwrap();
        assert_ne!(a, b);
        let mut fake = Fake(vec![], vec![json!({"ok":true,"result":{"chat":{"id":-8},"message_id":19}})]);
        assert!(reply_once(&mut fake, &new, &inbox, &a, "wrong account", true).is_err());
        assert!(fake.0.is_empty());
        reply_once(&mut fake, &new, &inbox, &b, "right account", true).unwrap();
        assert_eq!(inbox.read().unwrap()[0].status, Status::Pending);
        let mut changed = old.clone();
        changed.kind = ChannelKind::Slack;
        changed.rotate_if_changed(&old).unwrap();
        assert_ne!(changed.id, old.id);
        let hook = configured(ChannelKind::Webhook);
        let mut other_hook = hook.clone();
        other_hook.endpoint_url = Some(ChannelEndpoint::Callback { callback_url: "https://example.test/other".into(), bearer_env_var: None });
        other_hook.rotate_if_changed(&hook).unwrap();
        assert_ne!(other_hook.id, hook.id);
    }

    #[test]
    fn reports_keep_earlier_errors_and_partial_counts_and_skip_passive_channels() {
        let mut rows = vec![channel(), channel(), channel(), configured(ChannelKind::Webhook), channel()];
        for (i, row) in rows.iter_mut().enumerate() { row.id = i.to_string(); }
        rows[4].enabled = false;
        assert!(super::super::can_reply(&rows[3]));
        assert!(!super::super::can_poll(&rows[3]));
        assert!(!super::super::can_reply(&rows[4]));
        let result = collect_polls(&rows, |channel, count| match channel.id.as_str() {
            "0" => { *count = 1; Err(Fault::TooBig) }
            "1" => { *count = 2; Ok(()) }
            "2" => Err(unavailable()),
            _ => panic!("a passive or disabled channel was polled"),
        });
        assert_eq!(result.total, 3);
        assert_eq!(result.outcomes.len(), 3);
        assert_eq!(result.outcomes[0].channel_id, "0");
        assert_eq!(result.outcomes[0].admitted, 1);
        assert_eq!(result.outcomes[0].error, Some(Fault::TooBig));
        assert_eq!(result.outcomes[1].admitted, 2);
        assert!(result.outcomes[1].error.is_none());
        assert_eq!(result.outcomes[2].error, Some(unavailable()));
        assert!(result.notice().is_err());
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
        assert!(telegram_poll_once(&mut fake, &channel, &inbox, 0, &mut 0, || Ok(())).is_err());
        assert!(fake.0.is_empty());
        channel.enabled = true;
        assert!(telegram_poll_once(&mut fake, &channel, &inbox, 0, &mut 0, || Err(unavailable())).is_err());
        assert_eq!(inbox.pending_count().unwrap(), 0);
    }

    fn configured(kind: ChannelKind) -> ChannelConfig {
        let mut config = channel();
        config.kind = kind;
        config.who_can_ask.allow_chats = vec!["80".into()];
        if kind == ChannelKind::Webhook {
            config.endpoint_url = Some(ChannelEndpoint::Callback {
                callback_url: "https://example.test/receive".into(), bearer_env_var: None,
            });
        }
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
                assert_eq!(check(&mut fake, &config, &inbox, &mut cursors).unwrap(), n);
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
        assert_eq!(check(&mut fake, &config, &inbox, &mut cursors).unwrap(), 1);
        assert_eq!(fake.0[1][0], "/repos/a/b/issues/comments/100");
        assert_eq!(check(&mut fake, &config, &inbox, &mut cursors).unwrap(), 0);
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
            assert_eq!(check(&mut fake, &config, &inbox, &mut cursors).unwrap(), n);
        }
        assert_eq!(fake.0[1][1]["variables"]["filter"]["updatedAt"]["gte"], "2026-04-04T10:00:00.000Z");
        assert!(inbox.read().unwrap().iter().all(|m| !m.text.contains("canary")));
        assert!(check(&mut fake, &config, &inbox, &mut cursors).is_err());
    }

    #[test]
    fn webhook_replies_use_only_the_reviewed_destination_and_separate_bearer() {
        struct Wire<'a>(&'a ChannelConfig, Vec<String>);
        impl Http for Wire<'_> {
            fn request(&mut self, _: &str, _: Option<Value>) -> Result<Value, Fault> { panic!("unprepared reply") }
            fn prepare_reply<'a>(&'a mut self, path: &'a str, body: Value)
                -> Result<impl FnOnce() -> Result<Value, Fault> + 'a, Fault>
            {
                let input = curl_input(self.0, |name| match name {
                    "BOT_TOKEN" => Some("fake-shared".into()),
                    "OUTBOUND" => Some("reply-only".into()),
                    _ => None,
                }, path, Some(body))?;
                Ok(move || { self.1.push(input); Ok(Value::Null) })
            }
        }
        let mut config = configured(ChannelKind::Webhook);
        let inbox = inbox();
        let id = inbox.enqueue(&config, "e1", "7", "80", "question").unwrap().unwrap();
        let mut fake = Fake(vec![], vec![]);
        assert!(check(&mut fake, &config, &inbox, &mut Cursors::new()).is_err());
        config.endpoint_url = None;
        assert!(!super::super::can_reply(&config));
        assert!(reply_once(&mut fake, &config, &inbox, &id, "answer", true).is_err());
        let url = "https://example.test/reply";
        config.endpoint_url = Some(ChannelEndpoint::Url(url.into()));
        assert!(!super::super::can_reply(&config));
        for bearer in [None, Some("OUTBOUND".to_owned())] {
            config.endpoint_url = Some(ChannelEndpoint::Callback { callback_url: url.into(), bearer_env_var: bearer.clone() });
            let id = inbox.enqueue(&config, if bearer.is_some() { "e2" } else { "e3" }, "7", "80", "hi").unwrap().unwrap();
            let mut wire = Wire(&config, vec![]);
            assert!(reply_once(&mut wire, &config, &inbox, &id, "echo fake-shared", true).is_err());
            assert!(wire.1.is_empty());
            reply_once(&mut wire, &config, &inbox, &id, "answer", true).unwrap();
            let input = &wire.1[0];
            assert!(input.starts_with("url = \"https://example.test/reply\"\n"));
            assert!(!input.contains("fake-shared") && input.contains("answer"));
            assert_eq!(input.contains("Authorization: Bearer reply-only"), bearer.is_some());
            assert_eq!(input.contains("header ="), bearer.is_some());
            assert_eq!(inbox.read().unwrap().iter().find(|row| row.id == id).unwrap().status, Status::Replied);
        }
        for token in [None, Some("fake-shared"), Some("has\nnewline")] {
            assert!(curl_input(&config, |name| if name == "BOT_TOKEN" { Some("fake-shared".into()) }
                else { token.map(str::to_owned) }, "", Some(json!({"text":"test"}))).is_err());
        }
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
            let input = curl_input(&configured(kind), |_| Some("fake-value".into()), "", Some(json!({"text":"test\"\nurl = fake"}))).unwrap();
            assert_eq!(input.lines().count(), 3);
            assert_eq!(input.lines().next().unwrap(), format!("header = \"Authorization: {scheme}fake-value\""));
            assert_eq!(input.matches("fake-value").count(), 1);
        }
    }
}

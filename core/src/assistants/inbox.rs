//! A private inbox for each assistant. Writers in different windows take the
//! same file lock and re-read the latest state before changing it.
use super::{Fault, channels::{self, Admission, ChannelConfig, ChannelKind}, id::AssistantId, soul};
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const CAPACITY: usize = 200;
pub const BODY_LIMIT: usize = 4096;
const FILE_LIMIT: usize = 12 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status { Pending, Routed, Replied, Dismissed }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InboundMessage {
    pub id: String,
    pub channel_id: String,
    pub kind: ChannelKind,
    pub external_id: String,
    pub sender: String,
    pub chat_id: String,
    pub text: String,
    pub received_at: u64,
    pub status: Status,
    pub thread_binding: Option<String>,
    pub reply_text: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Inbox { path: PathBuf }

fn disk(e: std::io::Error) -> Fault { Fault::Disk(crate::io_words::why(&e)) }
fn invalid() -> Fault { Fault::Text(tr!("Bot activity did not load.").into()) }

fn body(text: &str) -> String {
    crate::graphemes::head_bytes(&channels::scrub(text), BODY_LIMIT).to_owned()
}

fn message_id(channel: &str, external: &str) -> String {
    crate::sha256::hex(format!("{channel}\0{external}").as_bytes())
}

impl Inbox {
    pub fn here(id: &AssistantId) -> Self { Self::at(&crate::config::data_dir(), id) }

    pub fn at(data: &Path, id: &AssistantId) -> Self {
        let key = crate::sha256::hex(id.as_str().as_bytes());
        Self { path: data.join("bot-inbox").join(format!("{key}.json")) }
    }

    pub fn read(&self) -> Result<Vec<InboundMessage>, Fault> {
        let (bytes, version) = soul::read(&self.path, FILE_LIMIT).map_err(disk)?;
        if version.is_none() { return Ok(Vec::new()) }
        let rows: Vec<InboundMessage> = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if rows.len() > CAPACITY || rows.iter().any(|m| m.text.len() > BODY_LIMIT
            || m.reply_text.as_ref().is_some_and(|s| s.len() > BODY_LIMIT)
            || m.id != message_id(&m.channel_id, &m.external_id))
        { return Err(invalid()) }
        Ok(rows)
    }

    pub fn pending_count(&self) -> Result<usize, Fault> {
        Ok(self.read()?.iter().filter(|m| m.status == Status::Pending).count())
    }

    fn change<T>(&self, edit: impl FnOnce(&mut Vec<InboundMessage>) -> Result<T, Fault>) -> Result<T, Fault> {
        atomic_file::private_folder(self.path.parent().ok_or_else(invalid)?).map_err(disk)?;
        let turn = crate::install::hold(&self.path);
        if turn.gave_up() { return Err(Fault::Disk(tr!("Bot activity is busy. Try again.").into())) }
        let mut rows = self.read()?;
        let result = edit(&mut rows)?;
        let bytes = serde_json::to_vec(&rows).map_err(|_| invalid())?;
        if bytes.len() > FILE_LIMIT { return Err(Fault::TooBig) }
        atomic_file::write(&self.path, &bytes, atomic_file::PRIVATE).map_err(disk)?;
        Ok(result)
    }

    /// The caller supplies only external fields. A sender cannot choose a
    /// status, binding, arrival time or local identity.
    pub fn enqueue(&self, channel: &ChannelConfig, external: &str, sender: &str, chat: &str, text: &str)
        -> Result<Option<String>, Fault>
    {
        if !channel.enabled || channel.who_can_ask.admit(sender, chat) == Admission::Denied { return Ok(None) }
        channel.validate()?;
        if !channels::identifier(external) { return Err(invalid()) }
        let text = body(text);
        if text.trim().is_empty() { return Ok(None) }
        let id = message_id(&channel.id, external);
        self.change(|rows| {
            if rows.iter().any(|m| m.id == id) { return Ok(None) }
            if rows.len() == CAPACITY { rows.remove(0); }
            rows.push(InboundMessage {
                id: id.clone(), channel_id: channel.id.clone(), kind: channel.kind, external_id: external.into(),
                sender: sender.into(), chat_id: chat.into(), text, received_at: crate::manager_notes::now(),
                status: Status::Pending, thread_binding: None, reply_text: None,
            });
            Ok(Some(id))
        })
    }

    fn update(&self, id: &str, edit: impl FnOnce(&mut InboundMessage) -> Result<(), Fault>) -> Result<(), Fault> {
        self.change(|rows| {
            let item = rows.iter_mut().find(|m| m.id == id).ok_or_else(invalid)?;
            if matches!(item.status, Status::Replied | Status::Dismissed) { return Err(invalid()) }
            edit(item)
        })
    }

    pub fn mark_routed(&self, id: &str, binding: &str) -> Result<(), Fault> {
        self.update(id, |item| {
            if item.status != Status::Pending || !channels::identifier(binding) { return Err(invalid()) }
            item.thread_binding = Some(binding.into());
            item.status = Status::Routed;
            Ok(())
        })
    }

    pub fn mark_replied(&self, id: &str, reply: &str) -> Result<(), Fault> {
        self.update(id, |item| {
            let text = body(reply);
            if text.trim().is_empty() { return Err(invalid()) }
            item.reply_text = Some(text);
            item.status = Status::Replied;
            Ok(())
        })
    }

    pub fn dismiss(&self, id: &str) -> Result<(), Fault> {
        self.update(id, |item| { item.status = Status::Dismissed; Ok(()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::{channels::example, fixtures::place};

    fn inbox() -> Inbox { Inbox::at(&place("inbox"), &AssistantId::fresh(|_| false).unwrap()) }

    #[test]
    fn denial_and_duplicates_do_not_replace_messages_or_reopen_them() {
        let inbox = inbox();
        let mut channel = example();
        assert_eq!(inbox.enqueue(&channel, "a", "1", "-8", "hi").unwrap(), None);
        channel.enabled = false;
        assert_eq!(inbox.enqueue(&channel, "a", "7", "-8", "hi").unwrap(), None);
        assert!(!inbox.path.exists());
        channel.enabled = true;
        let id = inbox.enqueue(&channel, "a", "7", "-8", "hi").unwrap().unwrap();
        assert_eq!(inbox.pending_count().unwrap(), 1);
        inbox.mark_routed(&id, "thread").unwrap();
        assert_eq!(inbox.pending_count().unwrap(), 0);
        assert!(inbox.mark_routed(&id, "other").is_err());
        inbox.mark_replied(&id, "token=example").unwrap();
        assert!(inbox.dismiss(&id).is_err());
        assert_eq!(inbox.enqueue(&channel, "a", "7", "-8", "again").unwrap(), None);
        let row = inbox.read().unwrap().remove(0);
        assert_eq!(row.status, Status::Replied);
        assert_eq!(row.thread_binding.as_deref(), Some("thread"));
        assert!(!row.reply_text.unwrap().contains("example"));
        channel.id = "second".into();
        let other = inbox.enqueue(&channel, "a", "7", "-8", "hi").unwrap().unwrap();
        inbox.dismiss(&other).unwrap();
        assert!(inbox.mark_replied(&other, "late").is_err());
        assert_eq!(inbox.read().unwrap()[1].status, Status::Dismissed);
    }

    #[test]
    fn scrubs_before_clipping_and_never_overwrites_a_broken_inbox() {
        let inbox = inbox();
        let channel = example();
        let text = format!("Authorization: Bearer canary\n{}\ne\u{301}", "a".repeat(4096));
        inbox.enqueue(&channel, "a", "7", "-8", &text).unwrap();
        inbox.enqueue(&channel, "b", "7", "-8", "123456:abcdefghijklmnop").unwrap();
        let rows = inbox.read().unwrap();
        assert_eq!(rows[0].text.len(), BODY_LIMIT);
        let bytes = std::fs::read_to_string(&inbox.path).unwrap();
        assert!(!bytes.contains("canary") && !bytes.contains("abcdefghijklmnop"));
        atomic_file::write(&inbox.path, b"{", atomic_file::PRIVATE).unwrap();
        assert!(inbox.enqueue(&channel, "c", "7", "-8", "again").is_err());
        assert_eq!(std::fs::read(&inbox.path).unwrap(), b"{");
    }

    #[test]
    fn concurrent_windows_do_not_drop_messages() {
        let inbox = inbox();
        let other = inbox.clone();
        let first = std::thread::spawn(move || other.enqueue(&example(), "left", "7", "-8", "one").unwrap());
        inbox.enqueue(&example(), "right", "7", "-8", "two").unwrap();
        first.join().unwrap();
        assert_eq!(inbox.pending_count().unwrap(), 2);
    }

    #[test]
    fn retains_the_latest_two_hundred_across_reopen() {
        let data = place("bounded");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let inbox = Inbox::at(&data, &owner);
        let channel = example();
        for n in 0..=CAPACITY { inbox.enqueue(&channel, &n.to_string(), "7", "-8", "ok").unwrap(); }
        let reopened = Inbox::at(&data, &owner);
        assert_eq!(reopened.pending_count().unwrap(), CAPACITY);
        assert_eq!(reopened.read().unwrap()[0].external_id, "1");
        assert_eq!(Inbox::at(&data, &AssistantId::fresh(|_| false).unwrap()).pending_count().unwrap(), 0);
    }
}

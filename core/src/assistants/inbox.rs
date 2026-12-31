//! A private inbox for each assistant. Writers in different windows take the
//! same file lock and re-read the latest state before changing it.
use super::{Fault, channels::{self, Admission, ChannelConfig, ChannelKind}, id::AssistantId, soul};
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

pub const CAPACITY: usize = 200;
pub const BODY_LIMIT: usize = 4096;
const REPLAY_LIMIT: usize = 4096;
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

// Keep the row, the send intent and the eviction history in one atomic write.
// A claim without a confirmed reply is uncertain, even after a restart.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    rows: Vec<InboundMessage>,
    settled: VecDeque<String>,
    replay: VecDeque<String>,
    attempts: BTreeMap<String, Attempt>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    operation: String,
    prior: Status,
    fingerprint: String,
    receipt: Option<String>,
}

pub struct ReplyClaim {
    id: String,
    operation: String,
    text: String,
}

enum Completion {
    Accepted(Option<String>),
    Rejected,
}

impl State {
    fn check(&self) -> Result<(), Fault> {
        let mut closed = std::collections::BTreeSet::new();
        if self.rows.len() > CAPACITY || self.replay.len() > REPLAY_LIMIT || self.attempts.len() > CAPACITY
            || self.replay.iter().any(|id| id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()))
        { return Err(invalid()) }
        for m in &self.rows {
            if m.text.len() > BODY_LIMIT || m.reply_text.as_ref().is_some_and(|s| s.len() > BODY_LIMIT)
                || m.id != message_id(&m.channel_id, &m.external_id) { return Err(invalid()) }
            if matches!(m.status, Status::Dismissed | Status::Replied) { closed.insert(m.id.as_str()); }
        }
        if self.settled.len() != closed.len() || self.settled.iter().any(|id| !closed.remove(id.as_str()))
            || self.attempts.iter().any(|(id, attempt)| !matches!(attempt.prior, Status::Pending | Status::Routed)
                || !self.rows.iter().any(|m| m.id == *id && (m.status == attempt.prior || m.status == Status::Replied)))
        { return Err(invalid()) }
        Ok(())
    }

    fn actionable(&mut self, id: &str) -> Result<&mut InboundMessage, Fault> {
        let item = self.rows.iter_mut().find(|m| m.id == id && matches!(m.status, Status::Pending | Status::Routed))
            .ok_or_else(invalid)?;
        if self.attempts.contains_key(id) { return Err(uncertain()) }
        Ok(item)
    }
}

fn uncertain() -> Fault {
    Fault::Text(tr_f!("Delivery to {}{on} unconfirmed: {why}", tr!("Channels"), on = "", why = tr!("Needs attention")))
}

// Windows share counts only, never message bodies. Check the file stamp on a
// cache lookup so another process replacing the inbox invalidates it too.
type Stamp = Option<(SystemTime, u64)>;
static COUNTS: Mutex<BTreeMap<PathBuf, (Stamp, usize)>> = Mutex::new(BTreeMap::new());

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

    fn load(&self) -> Result<State, Fault> {
        let (bytes, version) = soul::read(&self.path, FILE_LIMIT).map_err(disk)?;
        if version.is_none() { return Ok(State::default()) }
        // Older files were a bare array. Arrival order is the only order those
        // files retained for messages that were already settled.
        let state: State = if bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'[') {
            let rows: Vec<InboundMessage> = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
            let settled = rows.iter().filter(|m| matches!(m.status, Status::Dismissed | Status::Replied))
                .map(|m| m.id.clone()).collect();
            State { rows, settled, ..State::default() }
        } else { serde_json::from_slice(&bytes).map_err(|_| invalid())? };
        state.check()?;
        Ok(state)
    }

    fn stamp(&self) -> Result<Stamp, Fault> {
        match std::fs::symlink_metadata(&self.path) {
            Ok(meta) if meta.is_file() => Ok(Some((meta.modified().map_err(disk)?, meta.len()))),
            Ok(_) => Err(invalid()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(disk(e)),
        }
    }

    fn remember(&self, stamp: Stamp, rows: &[InboundMessage]) {
        if let Ok(mut counts) = COUNTS.lock() {
            if counts.len() >= 512 { counts.pop_first(); }
            counts.insert(self.path.clone(), (stamp, rows.iter().filter(|m| m.status == Status::Pending).count()));
        }
    }

    pub fn read(&self) -> Result<Vec<InboundMessage>, Fault> {
        let before = self.stamp()?;
        let rows = self.load()?.rows;
        if self.stamp().ok() == Some(before) { self.remember(before, &rows); }
        Ok(rows)
    }

    pub fn pending_count(&self) -> Result<usize, Fault> {
        let stamp = self.stamp()?;
        if let Ok(counts) = COUNTS.lock() && let Some((saved, count)) = counts.get(&self.path)
            && *saved == stamp { return Ok(*count) }
        Ok(self.read()?.iter().filter(|m| m.status == Status::Pending).count())
    }

    fn change<T>(&self, edit: impl FnOnce(&mut State) -> Result<T, Fault>) -> Result<T, Fault> {
        atomic_file::private_folder(self.path.parent().ok_or_else(invalid)?).map_err(disk)?;
        let turn = crate::install::hold(&self.path);
        if turn.gave_up() { return Err(Fault::Disk(tr!("Bot activity is busy. Try again.").into())) }
        let mut state = self.load()?;
        let result = edit(&mut state)?;
        let bytes = serde_json::to_vec(&state).map_err(|_| invalid())?;
        if bytes.len() > FILE_LIMIT { return Err(Fault::TooBig) }
        atomic_file::write(&self.path, &bytes, atomic_file::PRIVATE).map_err(disk)?;
        if let Ok(stamp) = self.stamp() { self.remember(stamp, &state.rows); }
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
        self.change(|state| {
            if state.rows.iter().any(|m| m.id == id) || state.replay.contains(&id) { return Ok(None) }
            if state.rows.len() == CAPACITY {
                let retired = state.settled.pop_front().ok_or(Fault::Full { what: tr!("Messages"), most: CAPACITY })?;
                let index = state.rows.iter().position(|m| m.id == retired).ok_or_else(invalid)?;
                state.rows.remove(index);
                state.attempts.remove(&retired);
                if state.replay.len() == REPLAY_LIMIT { state.replay.pop_front(); }
                state.replay.push_back(retired);
            }
            state.rows.push(InboundMessage {
                id: id.clone(), channel_id: channel.id.clone(), kind: channel.kind, external_id: external.into(),
                sender: sender.into(), chat_id: chat.into(), text, received_at: crate::manager_notes::now(),
                status: Status::Pending, thread_binding: None, reply_text: None,
            });
            Ok(Some(id))
        })
    }

    /// Recheck the row under the writer lock so a second window cannot
    /// dismiss or claim it while the composer is being filled.
    pub fn route_with(&self, id: &str, binding: &str, insert: impl FnOnce(&InboundMessage) -> Result<(), Fault>)
        -> Result<(), Fault>
    {
        self.change(|state| {
            let item = state.actionable(id)?;
            if item.status != Status::Pending || !channels::identifier(binding) { return Err(invalid()) }
            insert(item)?;
            item.thread_binding = Some(binding.into());
            item.status = Status::Routed;
            Ok(())
        })
    }

    pub fn mark_routed(&self, id: &str, binding: &str) -> Result<(), Fault> {
        self.route_with(id, binding, |_| Ok(()))
    }

    /// The caller must finish all local validation before claiming. A lost
    /// claim is never leased out again, even if the request timed out.
    pub fn claim_reply(&self, expected: &InboundMessage, reply: &str) -> Result<ReplyClaim, Fault> {
        let text = body(reply);
        if text.trim().is_empty() { return Err(invalid()) }
        let mut nonce = [0; 16];
        crate::os_fs::random_bytes(&mut nonce).ok_or(Fault::NoId)?;
        let operation = crate::sha256::hex(&nonce);
        self.change(|state| {
            let id = expected.id.clone();
            if &*state.actionable(&id)? != expected { return Err(invalid()) }
            state.attempts.insert(id.clone(), Attempt { operation: operation.clone(), prior: expected.status,
                fingerprint: crate::sha256::hex(reply.as_bytes()), receipt: None });
            Ok(ReplyClaim { id, operation, text })
        })
    }

    pub fn mark_replied(&self, claim: ReplyClaim, receipt: Option<String>) -> Result<(), Fault> {
        self.finish(claim, Completion::Accepted(receipt))
    }

    /// Only a definite refusal by the provider permits a fresh attempt.
    pub fn rejected(&self, claim: ReplyClaim) -> Result<(), Fault> {
        self.finish(claim, Completion::Rejected)
    }

    fn finish(&self, claim: ReplyClaim, completion: Completion) -> Result<(), Fault> {
        self.change(|state| {
            let attempt = state.attempts.get_mut(&claim.id).filter(|a| a.operation == claim.operation).ok_or_else(invalid)?;
            let item = state.rows.iter_mut().find(|m| m.id == claim.id && m.status == attempt.prior).ok_or_else(invalid)?;
            if let Completion::Accepted(receipt) = completion {
                attempt.receipt = receipt.filter(|s| channels::identifier(s));
                item.reply_text = Some(claim.text);
                item.status = Status::Replied;
                state.settled.push_back(claim.id);
            } else {
                state.attempts.remove(&claim.id);
            }
            Ok(())
        })
    }

    pub fn dismiss(&self, id: &str) -> Result<(), Fault> {
        self.change(|state| {
            state.actionable(id)?.status = Status::Dismissed;
            state.settled.push_back(id.to_owned());
            Ok(())
        })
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
        let claim = inbox.claim_reply(&inbox.read().unwrap()[0], "token=example").unwrap();
        inbox.mark_replied(claim, None).unwrap();
        assert!(inbox.dismiss(&id).is_err());
        assert_eq!(inbox.enqueue(&channel, "a", "7", "-8", "again").unwrap(), None);
        let row = inbox.read().unwrap().remove(0);
        assert_eq!(row.status, Status::Replied);
        assert_eq!(row.thread_binding.as_deref(), Some("thread"));
        assert!(!row.reply_text.unwrap().contains("example"));
        channel.id = "second".into();
        let other = inbox.enqueue(&channel, "a", "7", "-8", "hi").unwrap().unwrap();
        let stale = inbox.read().unwrap().remove(1);
        inbox.dismiss(&other).unwrap();
        assert!(inbox.claim_reply(&stale, "late").is_err());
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
    fn full_inbox_preserves_unresolved_work_and_replays_only_unadmitted_messages() {
        let data = place("bounded");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let inbox = Inbox::at(&data, &owner);
        let channel = example();
        let add = |inbox: &Inbox, n: usize| inbox.enqueue(&channel, &n.to_string(), "7", "-8", "ok");
        for n in 0..CAPACITY { add(&inbox, n).unwrap().unwrap(); }
        let original = inbox.read().unwrap();
        inbox.mark_routed(&original[0].id, "thread").unwrap();
        let reopened = Inbox::at(&data, &owner);
        assert!(matches!(add(&reopened, CAPACITY), Err(Fault::Full { most: CAPACITY, .. })));
        assert_eq!(add(&reopened, 0).unwrap(), None);
        let rows = reopened.read().unwrap();
        assert_eq!(rows[0].status, Status::Routed);
        assert_eq!(rows[1..], original[1..]);
        // Settlement order differs from arrival order. Both terminal kinds
        // make room before any pending, routed or claimed message.
        let claim = inbox.claim_reply(&rows[9], "done").unwrap();
        inbox.mark_replied(claim, Some("10".into())).unwrap();
        inbox.dismiss(&rows[3].id).unwrap();
        add(&reopened, CAPACITY).unwrap().unwrap();
        assert_eq!(add(&inbox, 9).unwrap(), None);
        let rows = inbox.read().unwrap();
        assert_eq!(rows[3].status, Status::Dismissed);
        assert!(!rows.iter().any(|m| m.external_id == "9"));
        add(&inbox, CAPACITY + 1).unwrap().unwrap();
        assert_eq!(add(&reopened, 3).unwrap(), None);
        assert_eq!(reopened.pending_count().unwrap(), CAPACITY - 1);
        assert_eq!(reopened.read().unwrap()[0].status, Status::Routed);
        assert_eq!(Inbox::at(&data, &AssistantId::fresh(|_| false).unwrap()).pending_count().unwrap(), 0);
    }

    #[test]
    fn legacy_rows_migrate_and_lost_claims_survive_restart() {
        let data = place("intent");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let inbox = Inbox::at(&data, &owner);
        let id = inbox.enqueue(&example(), "1", "7", "-8", "hi").unwrap().unwrap();
        let old = inbox.read().unwrap();
        atomic_file::write(&inbox.path, &serde_json::to_vec(&old).unwrap(), atomic_file::PRIVATE).unwrap();
        assert!(inbox.route_with(&id, "thread", |_| Err(invalid())).is_err());
        assert_eq!(inbox.read().unwrap(), old);
        inbox.mark_routed(&id, "thread").unwrap();
        assert!(inbox.claim_reply(&old[0], "stale").is_err());
        let row = inbox.read().unwrap().remove(0);
        drop(inbox.claim_reply(&row, "sent or not").unwrap());
        let reopened = Inbox::at(&data, &owner);
        assert!(reopened.claim_reply(&row, "second").is_err());
        assert!(reopened.dismiss(&id).is_err());
        assert!(reopened.mark_routed(&id, "other").is_err());
        assert_eq!(reopened.read().unwrap()[0], row);
    }

    #[test]
    fn only_the_current_operation_can_record_a_receipt() {
        let inbox = inbox();
        let id = inbox.enqueue(&example(), "1", "7", "-8", "hi").unwrap().unwrap();
        let row = inbox.read().unwrap().remove(0);
        let claim = inbox.claim_reply(&row, "first").unwrap();
        let stale = ReplyClaim { id: id.clone(), operation: claim.operation.clone(), text: "first".into() };
        inbox.rejected(claim).unwrap();
        let claim = inbox.claim_reply(&row, "second").unwrap();
        assert!(inbox.mark_replied(stale, None).is_err());
        assert!(inbox.dismiss(&id).is_err());
        inbox.mark_replied(claim, Some("101".into())).unwrap();
        assert_eq!(inbox.load().unwrap().attempts[&id].receipt.as_deref(), Some("101"));
        assert!(inbox.dismiss(&id).is_err());
        assert!(inbox.claim_reply(&row, "third").is_err());
    }
}

//! An assistant keeps its choices across renames, Projects and conversations.
//! Each switch has its own atomic file so simultaneous edits to different switches cannot overwrite one another.
use std::path::PathBuf;

pub use crate::notify::choices::Kind;

fn path(id: &str, kind: Option<Kind>) -> Option<PathBuf> {
    crate::assistants::id::AssistantId::parse(id)?;
    let key = match kind {
        None => "mute",
        Some(Kind::Approval) => "approval",
        Some(Kind::Completed) => "completed",
        Some(Kind::Failed) => "failed",
    };
    let root = crate::config::data_dir().join("assistant-notifications");
    let owner = root.join(id);
    let switch = owner.join(key);
    // A linked profile must never read or write another assistant’s watches.
    if root.is_symlink() || owner.is_symlink() || switch.is_symlink() { return None }
    Some(switch)
}

fn read(id: &str, kind: Option<Kind>) -> bool {
    let Some(file) = path(id, kind) else { return kind.is_none() };
    crate::notify::choices::value(kind, std::fs::read(file).as_deref().map_err(|error| error.kind()))
}

fn save(id: &str, kind: Option<Kind>, on: bool) -> Result<(), String> {
    let Some(file) = path(id, kind) else {
        return Err(tr!("That assistant is not there any more").to_string());
    };
    crate::atomic_file::write(&file, if on { b"1" } else { b"0" }, crate::atomic_file::PRIVATE)
        .map_err(|error| format!("{}: {}", tr!("Could not save notification settings"), crate::io_words::why(&error)))
}

pub fn muted(id: &str) -> bool {
    read(id, None)
}

/// The individual switch keeps its value while all notifications are muted.
pub fn enabled(id: &str, k: Kind) -> bool {
    read(id, Some(k))
}

pub fn set_muted(id: &str, on: bool) -> Result<(), String> {
    save(id, None, on)
}

pub fn set_enabled(id: &str, k: Kind, on: bool) -> Result<(), String> {
    save(id, Some(k), on)
}

pub(crate) fn allows(id: &str, kind: Option<Kind>) -> bool {
    // A worker or an open Thread can finish after the switch. Suppress
    // system delivery without changing the saved preferences or local queue.
    !crate::assistant_availability::paused(id) && crate::notify::choices::permits(kind, |key| read(id, key))
}

/// Only a fresh event from the dispatcher may advance a task. History restoration
/// must never manufacture a new assignment, request or result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Milestone {
    Assigned,
    Review,
    Permission(u32),
    Completed,
    Blocked,
    Failed,
}

impl Milestone {
    /// Resolve a fresh dispatcher receipt against the latest state of its round.
    /// A closed question must not turn into a result when the UI catches up.
    pub(crate) fn reported(seq: Option<u32>, outcome: Option<crate::assistant_tasks::phase::Outcome>) -> Option<Self> {
        use crate::assistant_tasks::phase::Outcome;
        match (seq, outcome) {
            (Some(n), None) => Some(Self::Permission(n)),
            (None, Some(Outcome::Done)) => Some(Self::Completed),
            (None, Some(Outcome::Blocked)) => Some(Self::Blocked),
            (None, Some(Outcome::Failed)) => Some(Self::Failed),
            _ => None,
        }
    }

    /// The caller's unread mark survives mute and is acknowledged by viewing that Thread.
    pub(crate) fn mark_unread(self, watched: bool, attention: &mut bool) -> bool {
        !watched && self != Self::Assigned && !std::mem::replace(attention, true)
    }

    pub(crate) fn switch(self) -> Option<Kind> {
        match self {
            Self::Assigned => None,
            Self::Review | Self::Permission(_) => Some(Kind::Approval),
            Self::Completed => Some(Kind::Completed),
            Self::Blocked | Self::Failed => Some(Kind::Failed),
        }
    }

    pub(crate) fn key(self, task: &str, round: u32) -> String {
        let step = match self {
            Self::Assigned => "start".into(),
            Self::Review => "review".into(),
            Self::Permission(seq) => format!("ask-{seq}"),
            Self::Completed | Self::Blocked | Self::Failed => "end".into(),
        };
        format!("task/{task}/{round}/{step}")
    }
}

/// Expiry can precede the store sweep while a UI callback waits.
pub(crate) fn pending_request(open: bool, until: Option<u64>, now: u64) -> bool {
    open && until.is_none_or(|deadline| now < deadline)
}

/// A live task can advance while a delivery callback is waiting for the UI.
/// An old row may only resolve within its original attempt.
pub(crate) fn same_delivery<T: Eq>(expected: &T, round: u32, current: Option<(&T, u32)>) -> bool {
    current == Some((expected, round))
}

/// The operation and attempt stay local to the app. A permission also
/// identifies the particular question that was still open at posting time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Delivery {
    pub id: crate::assistant_tasks::id::OperationId,
    pub round: u32,
    pub event: Milestone,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Posting {
    Fresh,
    Restore,
    Seen,
}

impl Delivery {
    // Only opaque local ids and a single unread bit are stored. Resolve the
    // title, question, owner and destination from the current book on replay.
    fn receipt(&self) -> PathBuf {
        crate::config::data_dir().join("assistant-notifications")
            .join(self.event.key(self.id.as_str(), self.round))
    }

    pub(crate) fn unread(&self) -> bool {
        std::fs::read(self.receipt()).as_deref().is_ok_and(|bytes| bytes == b"1")
    }

    pub(crate) fn acknowledge(&self) {
        let path = self.receipt();
        // A row can be shown while storage is unavailable. If it has
        // recovered by the time the person reads it, persist that read too.
        match std::fs::read(&path).as_deref() {
            Ok(b"1") => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // If another window just claimed it, acknowledge its bit.
                if !matches!(crate::atomic_file::write_new(&path, b"0", crate::atomic_file::PRIVATE), Ok(false))
                    || !self.unread() { return }
            }
            _ => return,
        }
        let _ = crate::atomic_file::write(&path, b"0", crate::atomic_file::PRIVATE);
    }

    /// The first window owns interruption. On storage failure keep the
    /// in-memory row and unread indication, but avoid a second banner.
    pub(crate) fn claim(&self, watched: bool) -> Posting {
        let unread = !watched && self.event != Milestone::Assigned;
        let path = self.receipt();
        match crate::atomic_file::write_new(&path, if unread { b"1" } else { b"0" }, crate::atomic_file::PRIVATE) {
            Ok(true) => Posting::Fresh,
            Ok(false) if !self.unread() => Posting::Seen,
            Ok(false) | Err(_) => Posting::Restore,
        }
    }

    /// Claim on the worker before waiting for a window. Only a live callback
    /// carries the right to interrupt. A restart can recover just the dot.
    pub(crate) fn reserve(id: &crate::assistant_tasks::id::OperationId, round: u32, event: Milestone) -> (Self, Posting) {
        let route = Self { id: id.clone(), round, event };
        let posting = route.claim(false);
        (route, posting)
    }

    /// Recovery is silent. Fill a missing receipt only for a report that
    /// is still owed or a verified outstanding preview. Existing read bits
    /// always win, even if the parent is still closed.
    pub(crate) fn recover_unread(&self, owed: bool) -> bool {
        let eligible = match self.event {
            Milestone::Review => true,
            Milestone::Completed | Milestone::Blocked | Milestone::Failed => owed,
            Milestone::Assigned | Milestone::Permission(_) => false,
        };
        if eligible && matches!(self.receipt().try_exists(), Ok(false)) {
            self.claim(false);
        }
        self.unread()
    }

    /// Another window may have acknowledged the row while the parent was
    /// receiving its report. An in-memory fallback has no receipt to check.
    pub(crate) fn resume(&self, posting: Posting) -> Posting {
        match posting {
            Posting::Fresh if !self.unread() => Posting::Seen,
            Posting::Restore => match std::fs::read(self.receipt()).as_deref() {
                Ok(b"0") => Posting::Seen,
                // Retry a failed worker write when the window receives it.
                // Recovery never acquires the right to interrupt again.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => match self.claim(false) {
                    Posting::Seen => Posting::Seen,
                    _ => Posting::Restore,
                },
                _ => Posting::Restore,
            },
            _ => posting,
        }
    }

    pub(crate) fn matches(&self, id: &crate::assistant_tasks::id::OperationId, round: u32, active: bool,
        outcome: Option<crate::assistant_tasks::phase::Outcome>, pending: impl FnOnce(u32) -> bool, review: impl FnOnce() -> bool) -> bool {
        same_delivery(&self.id, self.round, Some((id, round))) && match self.event {
            Milestone::Assigned => active,
            Milestone::Review => !active && outcome.is_none() && review(),
            Milestone::Permission(seq) => active && pending(seq),
            result => Milestone::reported(None, outcome) == Some(result),
        }
    }
}

/// A system banner may outlive both its pane and the binding that owned it.
/// Never fall back to another conversation just because its project matches.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Recipient {
    pub assistant: String,
    pub binding: String,
    pub task: Option<Delivery>,
}

impl Recipient {
    pub(crate) fn accepts(&self, thread: Option<&str>, current: Option<(&Self, &str)>) -> bool {
        let Some((recipient, session)) = current else { return false };
        !self.assistant.is_empty() && !self.binding.is_empty()
            && thread.is_some_and(|id| !id.is_empty() && id == session)
            && self.assistant == recipient.assistant && self.binding == recipient.binding
    }
}

/// Keep the last local assistant banner per pane across process restarts. The
/// pane indexes a receipt only. Never use it as the destination of a tap.
pub(crate) struct Banner {
    pub(crate) recipient: Recipient,
}

fn session() -> &'static str {
    static RUN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    RUN.get_or_init(crate::assistant_tasks::id::run_token)
}

fn banner_file(pane: u32) -> PathBuf {
    crate::config::data_dir().join("assistant-notifications").join("banners").join(pane.to_string())
}

impl Banner {
    /// Preserve the existing decimal bound-name protocol. A clock sequence
    /// alone is guessable when there is no longer a live ledger.
    pub(crate) fn issue(tag: &str, pane: u32, recipient: &Recipient) -> Option<String> {
        // A binding owns exactly one conversation for its lifetime. Keep
        // neither the provider session nor any project path in this file.
        crate::assistants::id::AssistantId::parse(&recipient.assistant)?;
        crate::assistants::id::BindingId::parse(&recipient.binding)?;
        let mut target = format!("{}/{}", recipient.assistant, recipient.binding);
        if let Some(task) = &recipient.task {
            if !task.unread() { return None }
            let result = match task.event {
                Milestone::Completed => "completed",
                Milestone::Blocked => "blocked",
                Milestone::Failed => "failed",
                Milestone::Review => "review",
                Milestone::Permission(_) | Milestone::Assigned => return None,
            };
            target = format!("{target}/{}/{}/{result}", task.id.as_str(), task.round);
        } else {
            target.push_str("/thread");
        }
        let nonce = crate::assistant_tasks::id::OperationId::fresh(|_| false)?;
        let (_, digits) = nonce.as_str().rsplit_once('-')?;
        let number = u128::from_str_radix(digits, 16).ok()?;
        let name = format!("{tag}#r{number}");
        let bytes = format!("{}\n{name}\n{target}", session());
        crate::atomic_file::write(&banner_file(pane), bytes.as_bytes(), crate::atomic_file::PRIVATE).ok()?;
        Some(name)
    }

    pub(crate) fn previous(name: &str, pane: u32) -> Option<Self> {
        let bytes = std::fs::read_to_string(banner_file(pane)).ok()?;
        Self::verify(name, &bytes, session())
    }

    fn verify(name: &str, bytes: &str, run: &str) -> Option<Self> {
        let (origin, rest) = bytes.split_once('\n')?;
        let (saved, target) = rest.split_once('\n')?;
        if origin.is_empty() || origin == run || saved != name { return None }
        let (_, digits) = saved.rsplit_once("#r")?;
        if digits.parse::<u128>().ok()?.to_string() != digits { return None }
        let mut parts = target.split('/');
        let assistant = crate::assistants::id::AssistantId::parse(parts.next()?)?;
        let binding = crate::assistants::id::BindingId::parse(parts.next()?)?;
        let key = parts.next()?;
        let task = if key == "thread" {
            None
        } else {
            let id = crate::assistant_tasks::id::OperationId::parse(key)?;
            let attempt = parts.next()?;
            let round = attempt.parse::<u32>().ok()?;
            if round.to_string() != attempt { return None }
            let event = match parts.next()? {
                "completed" => Milestone::Completed,
                "blocked" => Milestone::Blocked,
                "failed" => Milestone::Failed,
                "review" => Milestone::Review,
                _ => return None,
            };
            Some(Delivery { id, round, event })
        };
        if parts.next().is_some() { return None }
        Some(Self { recipient: Recipient {
            assistant: assistant.as_str().to_owned(),
            binding: binding.as_str().to_owned(),
            task,
        } })
    }

    pub(crate) fn opens_thread(&self, thread: Option<&str>, current: Option<&Recipient>) -> bool {
        self.recipient.task.is_none() && thread.is_some_and(|id| !id.is_empty()) && current == Some(&self.recipient)
    }

    pub(crate) fn points_to(&self, route: &Delivery, assistant: &str, binding: &str) -> bool {
        self.recipient.assistant == assistant && self.recipient.binding == binding
            && self.recipient.task.as_ref() == Some(route) && route.unread()
    }
}

/// A restored row can precede the worker callback. Track its right to
/// interrupt separately from its presence in this window.
#[derive(Default)]
pub(crate) struct Receipts {
    rounds: std::collections::HashMap<String, Round>,
}

#[derive(Default)]
struct Round {
    number: u32,
    rows: std::collections::HashSet<String>,
    interrupted: std::collections::HashSet<String>,
}

impl Receipts {
    /// Closing a pane drops its rows without reading them. The durable bit
    /// decides whether they return when the conversation is opened again.
    pub(crate) fn detach(&mut self, route: &Delivery) {
        if let Some(state) = self.rounds.get_mut(route.id.as_str())
            && state.number == route.round {
            state.rows.remove(&route.event.key(route.id.as_str(), route.round));
        }
    }

    pub(crate) fn take(&mut self, task: &str, round: u32, event: Milestone, posting: Posting) -> Option<Posting> {
        if posting == Posting::Seen { return None }
        let state = self.rounds.entry(task.to_owned()).or_default();
        if round < state.number { return None }
        if round > state.number {
            *state = Round { number: round, ..Round::default() };
        }
        let key = event.key(task, round);
        let end = Milestone::Completed.key(task, round);
        if key != end && (state.rows.contains(&end) || state.interrupted.contains(&end)) { return None }
        let insert = state.rows.insert(key.clone());
        if posting == Posting::Fresh && state.interrupted.insert(key) {
            Some(Posting::Fresh)
        } else {
            insert.then_some(Posting::Restore)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_restart_uses_the_live_binding_and_rejects_a_replaced_banner() {
        use crate::assistants::id::{AssistantId, BindingId};
        let mut to = Recipient {
            assistant: AssistantId::fresh(|_| false).unwrap().as_str().into(),
            binding: BindingId::fresh(|_| false).unwrap().as_str().into(),
            task: None,
        };
        let pane = 724;
        let name = Banner::issue("local", pane, &to).unwrap();
        let bytes = std::fs::read_to_string(banner_file(pane)).unwrap();
        assert!(Banner::previous(&name, pane).is_none());
        let restored = Banner::verify(&name, &bytes, "restart").unwrap();
        assert!(restored.opens_thread(Some("session"), Some(&to)));
        assert!(!restored.opens_thread(None, Some(&to)));
        assert!(!restored.opens_thread(Some(""), Some(&to)));
        assert!(!restored.opens_thread(Some("session"), None));
        assert!(Banner::verify(&name, &format!("{bytes}/extra"), "restart").is_none());
        assert!(Banner::verify(&name, bytes.rsplit_once('/').unwrap().0, "restart").is_none());
        let sibling = BindingId::fresh(|id| id.as_str() == to.binding).unwrap();
        to.binding = sibling.as_str().into();
        assert!(!restored.opens_thread(Some("session"), Some(&to)));
        let second = Banner::issue("local", pane, &to).unwrap();
        let latest = std::fs::read_to_string(banner_file(pane)).unwrap();
        assert!(Banner::verify(&name, &latest, "restart").is_none());
        let current = Banner::verify(&second, &latest, "restart").unwrap();
        to.assistant = AssistantId::fresh(|id| id.as_str() == to.assistant).unwrap().as_str().into();
        assert!(!current.opens_thread(Some("session"), Some(&to)));
        to.binding.push_str("/../");
        assert!(Banner::issue("local", pane, &to).is_none());
    }

    #[test]
    fn only_a_saved_unread_banner_can_cross_a_restart() {
        use crate::assistant_tasks::id::OperationId;
        let id = OperationId::fresh(|_| false).unwrap();
        let (route, _) = Delivery::reserve(&id, 3, Milestone::Blocked);
        let assistant = crate::assistants::id::AssistantId::fresh(|_| false).unwrap();
        let binding = crate::assistants::id::BindingId::fresh(|_| false).unwrap();
        let (owner, origin) = (assistant.as_str(), binding.as_str());
        let recipient = Recipient { assistant: owner.into(), binding: origin.into(), task: Some(route.clone()) };
        let pane = 513;
        let name = Banner::issue("local", pane, &recipient).unwrap();
        let bytes = std::fs::read_to_string(banner_file(pane)).unwrap();
        assert!(Banner::previous(&name, pane).is_none());
        assert!(Banner::verify(&format!("{name}0"), &bytes, "new").is_none());
        assert!(Banner::verify(&name, "?", "new").is_none());
        let banner = Banner::verify(&name, &bytes, "new").unwrap();
        assert!(banner.points_to(&route, owner, origin));
        assert!(!banner.opens_thread(Some("session"), Some(&recipient)));
        assert!(Banner::verify(&name, &bytes.replace("/blocked", "/unknown"), "new").is_none());
        assert!(Banner::verify(&name, &bytes.replace("/blocked", "/blocked/extra"), "new").is_none());
        assert!(!banner.points_to(&route, "other", origin));
        assert!(!banner.points_to(&route, owner, "other"));
        assert!(!banner.points_to(&Delivery { round: 4, ..route.clone() }, owner, origin));
        assert!(!banner.points_to(&Delivery { event: Milestone::Failed, ..route.clone() }, owner, origin));
        route.acknowledge();
        assert!(!banner.points_to(&route, owner, origin));
        assert!(Banner::issue("local", pane, &recipient).is_none());
    }

    #[test]
    fn replay_before_callback_and_reopening_after_close() {
        use crate::assistant_tasks::id::OperationId;
        let mut receipts = Receipts::default();
        for event in [Milestone::Completed, Milestone::Blocked, Milestone::Failed] {
            let id = OperationId::fresh(|_| false).unwrap();
            let (route, ticket) = Delivery::reserve(&id, 0, event);
            let take = |book: &mut Receipts, posting| book.take(id.as_str(), 0, event, route.resume(posting));
            assert!(route.recover_unread(false));
            assert_eq!(take(&mut receipts, Posting::Restore), Some(Posting::Restore));
            assert_eq!(take(&mut receipts, ticket), Some(Posting::Fresh));
            assert_eq!(take(&mut receipts, ticket), None);
            receipts.detach(&route);
            assert!(route.unread());
            assert_eq!(take(&mut receipts, Posting::Restore), Some(Posting::Restore));
            assert_eq!(take(&mut receipts, ticket), None);
            route.acknowledge();
            assert_eq!(take(&mut Receipts::default(), ticket), None);
            assert!(!route.recover_unread(true));
        }
    }

    #[test]
    fn a_preview_needs_a_current_offer_on_post_and_on_open() {
        use crate::assistant_tasks::{id::OperationId, phase::Outcome};
        let id = OperationId::fresh(|_| false).unwrap();
        let route = Delivery { id: id.clone(), round: 0, event: Milestone::Review };
        assert_eq!(route.event.switch(), Some(Kind::Approval));
        assert_ne!(route.event.key(id.as_str(), 0), Milestone::Permission(0).key(id.as_str(), 0));
        assert!(route.matches(&id, 0, false, None, |_| panic!(), || true));
        assert!(!route.matches(&id, 0, false, None, |_| panic!(), || false));
        assert!(!route.matches(&id, 0, true, None, |_| panic!(), || true));
        assert!(!route.matches(&id, 1, false, None, |_| panic!(), || true));
        assert!(!route.matches(&id, 0, false, Some(Outcome::Done), |_| panic!(), || true));
        assert!(route.recover_unread(false));
        route.acknowledge();
        assert!(!route.recover_unread(false));
    }

    #[test]
    fn only_owed_results_can_recover_a_missing_receipt() {
        use crate::assistant_tasks::id::OperationId;
        let mut route = Delivery { id: OperationId::fresh(|_| false).unwrap(), round: 0, event: Milestone::Permission(7) };
        assert!(!route.recover_unread(true));
        route.event = Milestone::Blocked;
        assert!(!route.recover_unread(false));
        assert!(route.recover_unread(true));
        assert_eq!(route.claim(false), Posting::Restore);
        route.acknowledge();
        assert!(!route.recover_unread(true));
        assert_eq!(route.claim(false), Posting::Seen);
        route.round += 1;
        crate::atomic_file::write(&route.receipt(), b"?", crate::atomic_file::PRIVATE).unwrap();
        assert!(!route.recover_unread(true));
    }

    #[test]
    fn reading_a_fallback_row_after_storage_recovers_survives_replay() {
        use crate::assistant_tasks::id::OperationId;
        let id = OperationId::fresh(|_| false).unwrap();
        let route = Delivery { id, round: 1, event: Milestone::Failed };
        let folder = route.receipt().parent().unwrap().to_owned();
        assert!(crate::atomic_file::write_new(&folder, b"x", crate::atomic_file::PRIVATE).unwrap());
        assert_eq!(route.claim(false), Posting::Restore);
        assert!(!route.unread());
        std::fs::remove_file(folder).unwrap();
        let pending = Delivery { round: 2, ..route.clone() };
        assert_eq!(pending.resume(Posting::Restore), Posting::Restore);
        assert!(pending.unread());
        assert_eq!(pending.claim(false), Posting::Restore);
        route.acknowledge();
        assert!(!route.recover_unread(true));
        assert_eq!(route.claim(false), Posting::Seen);
        pending.acknowledge();
        assert_eq!(pending.resume(Posting::Restore), Posting::Seen);
        assert_eq!(Delivery { round: 3, ..route }.claim(false), Posting::Fresh);
    }

    #[test]
    fn worker_commit_survives_a_lost_window_and_a_late_callback() {
        use crate::assistant_tasks::id::OperationId;
        use Milestone::*;
        let id = OperationId::fresh(|_| false).unwrap();
        let other = OperationId::fresh(|_| false).unwrap();
        let (question, raised) = Delivery::reserve(&id, 0, Permission(42));
        assert_eq!(raised, Posting::Fresh);
        assert!(question.unread());
        assert!(!question.matches(&id, 0, true, None, |_| pending_request(true, Some(93), 93), || false));
        assert!(!question.matches(&other, 0, true, None, |_| true, || false));

        let (result, ticket) = Delivery::reserve(&id, 0, Failed);
        assert_eq!(ticket, Posting::Fresh);
        assert_eq!(result.resume(ticket), Posting::Fresh);
        let (reopened, retry) = Delivery::reserve(&id, 0, Failed);
        assert_eq!(retry, Posting::Restore);
        assert!(reopened.unread());
        reopened.acknowledge();
        assert_eq!(result.resume(ticket), Posting::Seen);
        assert_eq!(result.resume(retry), Posting::Seen);
        assert_eq!(result.claim(false), Posting::Seen);
        assert_eq!(Delivery::reserve(&id, 1, Completed).1, Posting::Fresh);
        assert_eq!(Delivery::reserve(&other, 0, Failed).1, Posting::Fresh);
    }

    #[test]
    fn concurrent_windows_share_one_interruption_without_consuming_the_dot() {
        use crate::assistant_tasks::id::OperationId;
        let route = Delivery {
            id: OperationId::parse("task-ba91735261ae4ae49aa52a62a70b648f").unwrap(),
            round: 7,
            event: Milestone::Completed,
        };
        let other = route.clone();
        let outcomes = std::thread::scope(|scope| {
            let first = scope.spawn(|| route.claim(false));
            let second = other.claim(false);
            [first.join().unwrap(), second]
        });
        assert!(outcomes.contains(&Posting::Fresh));
        assert!(outcomes.contains(&Posting::Restore));
        assert!(route.unread());
        route.acknowledge();
        assert_eq!(other.claim(false), Posting::Seen);
    }

    #[test]
    fn restart_rehydrates_only_unread_and_never_renotifies() {
        use crate::assistant_tasks::id::OperationId;
        let mut route = Delivery {
            id: OperationId::parse("task-51fe34d90ab42107beed72011a7c38fa").unwrap(),
            round: 3,
            event: Milestone::Permission(23),
        };
        assert_eq!(route.claim(false), Posting::Fresh);
        let reopened = route.clone();
        assert_eq!(reopened.claim(true), Posting::Restore);
        assert!(reopened.unread());
        reopened.acknowledge();
        assert!(!route.unread());
        assert_eq!(route.claim(false), Posting::Seen);
        route.event = Milestone::Failed;
        assert_eq!(route.claim(false), Posting::Fresh);
        assert!(route.unread());
        route.round += 1;
        assert!(!route.unread());
        assert_eq!(route.claim(true), Posting::Fresh);
        assert!(!route.unread());
    }

    #[test]
    fn background_results_and_requests_stay_local_until_seen() {
        use crate::assistant_tasks::phase::Outcome;
        use Milestone::*;
        let a = "asst-1aa00000000000000000000000000004";
        let b = "asst-1aa00000000000000000000000000005";
        let mut chats = [false; 3];
        set_muted(a, true).unwrap();
        for (result, event) in [(Outcome::Blocked, Blocked), (Outcome::Failed, Failed), (Outcome::Done, Completed)] {
            assert_eq!(Milestone::reported(None, Some(result)), Some(event));
            assert_eq!(Milestone::reported(Some(2), Some(result)), None);
            assert!(!allows(a, event.switch()));
            assert!(allows(b, event.switch()));
            assert!(event.mark_unread(false, &mut chats[1]));
            assert!(!event.mark_unread(false, &mut chats[1]));
            assert!(!event.mark_unread(true, &mut chats[0]));
            assert_eq!(chats, [false, true, false]);
            chats[1] = false;
        }
        assert_eq!(Milestone::reported(None, None), None);
        assert_eq!(Milestone::reported(Some(3), None), Some(Permission(3)));
        assert!(Permission(3).mark_unread(false, &mut chats[2]));
        assert!(!Assigned.mark_unread(false, &mut chats[0]));
        set_muted(a, false).unwrap();
        set_enabled(a, Kind::Failed, false).unwrap();
        assert!(!allows(a, Blocked.switch()));
        assert!(allows(a, Completed.switch()));
        set_enabled(a, Kind::Failed, true).unwrap();
        assert!(allows(a, Blocked.switch()));
        assert_eq!(chats, [false, false, true]);
    }

    #[test]
    fn closing_reopening_and_reusing_a_pane() {
        let origin = ("a", "binding-1", "thread-1");
        assert!(!same_delivery(&origin, 1, None));
        for other in [("b", "binding-1", "thread-1"), ("a", "binding-2", "thread-1"), ("a", "binding-1", "thread-2")] {
            assert!(!same_delivery(&origin, 1, Some((&other, 1))));
        }
        assert!(!same_delivery(&origin, 1, Some((&origin, 2))));
        assert!(same_delivery(&origin, 1, Some((&origin, 1))));
    }

    #[test]
    fn one_end_per_round_and_one_request_per_sequence() {
        use Milestone::*;
        assert_eq!(Completed.key("a", 1), Failed.key("a", 1));
        assert_ne!(Completed.key("a", 1), Completed.key("a", 2));
        assert_ne!(Permission(1).key("a", 1), Permission(2).key("a", 1));
        assert_ne!(Assigned.key("a", 1), Assigned.key("b", 1));
        assert!(!allows("../", None));
        let id = "asst-1aa00000000000000000000000000003";
        for event in [Assigned, Review, Permission(1), Completed, Blocked, Failed] {
            set_muted(id, true).unwrap();
            assert!(!allows(id, event.switch()));
            set_muted(id, false).unwrap();
            assert!(allows(id, event.switch()));
            if let Some(k) = event.switch() {
                set_enabled(id, k, false).unwrap();
                assert!(!allows(id, event.switch()));
                assert!(allows(id, Assigned.switch()));
                set_enabled(id, k, true).unwrap();
            }
        }
    }

    #[test]
    fn mute_preserves_choices_and_a_broken_switch_can_be_reset() {
        let a = "asst-1aa00000000000000000000000000001";
        let b = "asst-1aa00000000000000000000000000002";
        assert!(allows(a, Some(Kind::Approval)));
        set_enabled(a, Kind::Completed, false).unwrap();
        assert!(!allows(a, Some(Kind::Completed)));
        assert!(allows(b, Some(Kind::Completed)));
        set_muted(a, true).unwrap();
        assert!(enabled(a, Kind::Approval));
        assert!(!allows(a, None));
        assert!(!allows(a, Some(Kind::Approval)));
        set_muted(a, false).unwrap();
        assert!(allows(a, Some(Kind::Approval)));
        assert!(!allows(a, Some(Kind::Completed)));
        let file = path(a, Some(Kind::Failed)).unwrap();
        crate::atomic_file::write(&file, b"?", crate::atomic_file::PRIVATE).unwrap();
        assert!(!allows(a, Some(Kind::Failed)));
        set_enabled(a, Kind::Failed, true).unwrap();
        assert!(allows(a, Some(Kind::Failed)));
        assert!(set_muted("../", true).is_err());
    }

    #[test]
    fn retry_after_dismissal_and_late_receipts() {
        use Milestone::*;
        let mut receipts = Receipts::default();
        let mut take = |task: &str, round, event| receipts.take(task, round, event, Posting::Fresh).is_some();
        assert!(take("a", 1, Permission(1)));
        assert!(!take("a", 1, Permission(1)));
        assert!(take("a", 1, Permission(2)));
        assert!(take("a", 1, Failed));
        assert!(!take("a", 1, Completed));
        assert!(!take("a", 1, Permission(91)));
        assert!(!take("a", 1, Assigned));
        assert!(take("a", 2, Completed));
        assert!(!take("a", 1, Permission(3)));
        assert!(take("b", 1, Completed));
    }

    #[test]
    fn only_the_original_result_or_live_request_can_be_opened() {
        use crate::assistant_tasks::{id::OperationId, phase::Outcome};
        let id = OperationId::parse("task-5ef618da5124415cb124f30fbf8726fa").unwrap();
        let other = OperationId::parse("task-917fd810191c902eefbca142ad93111b").unwrap();
        let mut delivery = Delivery { id: id.clone(), round: 6, event: Milestone::Completed };
        assert!(delivery.matches(&id, 6, false, Some(Outcome::Done), |_| false, || false));
        assert!(!delivery.matches(&other, 6, false, Some(Outcome::Done), |_| true, || false));
        assert!(!delivery.matches(&id, 7, false, Some(Outcome::Done), |_| true, || false));
        assert!(!delivery.matches(&id, 6, false, Some(Outcome::Failed), |_| true, || false));
        delivery.event = Milestone::Permission(17);
        assert!(delivery.matches(&id, 6, true, None, |seq| seq == 17, || false));
        assert!(!delivery.matches(&id, 6, true, None, |seq| seq == 18, || false));
        assert!(!delivery.matches(&id, 6, false, Some(Outcome::Withdrawn), |_| true, || false));
    }

    #[test]
    fn closed_and_expired_requests_cannot_raise_attention() {
        use crate::assistant_tasks::phase::Outcome;
        for outcome in [Outcome::Stopped, Outcome::Withdrawn, Outcome::Dropped] {
            assert_eq!(Milestone::reported(None, Some(outcome)), None);
            assert_eq!(Milestone::reported(Some(9), Some(outcome)), None);
        }
        assert!(!pending_request(false, None, 117));
        assert!(!pending_request(true, Some(116), 117));
        assert!(!pending_request(true, Some(117), 117));
        assert!(pending_request(true, Some(118), 117));
        assert!(pending_request(true, None, 117));
    }

    #[test]
    fn activation_requires_the_same_assistant_binding_and_thread() {
        let route = |assistant: &str, binding: &str| Recipient {
            assistant: assistant.into(),
            binding: binding.into(),
            task: None,
        };
        let a = route("a", "first");
        assert!(a.accepts(Some("thread"), Some((&a, "thread"))));
        assert!(!a.accepts(Some("thread"), Some((&a, "other"))));
        assert!(!a.accepts(Some("thread"), Some((&route("b", "first"), "thread"))));
        assert!(!a.accepts(Some("thread"), Some((&route("a", "second"), "thread"))));
        assert!(!a.accepts(Some("thread"), None));
        assert!(!a.accepts(None, None));
    }
}

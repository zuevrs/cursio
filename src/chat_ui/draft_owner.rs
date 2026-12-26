//! Two programs may number a session alike. A pane number can also be reused after a
//! restart. Reserve each old storage slot for a single owner before using it. Other
//! owners keep independent records, including the book of unsent and timed messages.
//! A record made before ownership was recorded is never evidence for a claim.

use super::*;
use crate::{atomic_file, later_kept, scrollsave, sends_kept};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

mod restart;
pub(super) use restart::{blocked, restart};

fn marker(state: &Path, key: &str) -> PathBuf {
    scrollsave::draft_path(state, key).with_extension("owner")
}

fn has_data(state: &Path, key: &str) -> bool {
    [scrollsave::draft_path(state, key), sends_kept::path(state, key), later_kept::path(state, key)]
        .iter().any(|path| path.try_exists().unwrap_or(true))
}

fn owner(state: &Path, key: &str) -> Option<u64> {
    let path = marker(state, key);
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() != 8 {
        return None;
    }
    Some(u64::from_le_bytes(std::fs::read(path).ok()?.try_into().ok()?))
}

/// Never replace another pane's claim. If a volume cannot make a marker the key
/// with the owner in it is safe too. Never adopt a file of unknown origin.
fn reserve(state: &Path, key: &str, id: u64) -> bool {
    if let Some(known) = owner(state, key) {
        return known == id;
    }
    !has_data(state, key) && match atomic_file::write_new(&marker(state, key), &id.to_le_bytes(), atomic_file::PRIVATE) {
        Ok(true) => true,
        Ok(false) => owner(state, key) == Some(id),
        Err(_) => false,
    }
}

fn scoped(state: &Path, key: &str, id: u64) -> String {
    let other = format!("{key}:owner:{id:016x}");
    if !has_data(state, &other) && reserve(state, key, id) {
        return key.to_owned();
    }
    // A restart knows the old pane number before it knows the agent. Record
    // the suffix as well, so moving a pane twice can still find the draft.
    if key.starts_with("chat-pane:") {
        let entry = marker(state, key).with_extension("owners").join(format!("{id:016x}"));
        let _ = atomic_file::write_new(&entry, &[], atomic_file::PRIVATE);
    }
    other
}

/// Moving pane numbers must move the same owner's records, including delayed
/// messages. A move of unclaimed data never gives it an owner or overwrites
/// an existing record. An empty source clears a retired pane as before.
pub(super) fn destination(state: &Path, from: &str, to: &str) -> Option<String> {
    match owner(state, from) {
        Some(id) => Some(scoped(state, to, id)),
        None if !has_data(state, from) && owner(state, to).is_some() => Some(to.to_owned()),
        None if owner(state, to).is_none() && !has_data(state, to) => Some(to.to_owned()),
        None => None,
    }
}

/// Move every occupied slot of this pane with its own owner. In particular,
/// do not mistake the empty original for the words in a suffixed slot.
pub(super) fn moves(state: &Path, from: String, to: &str) -> Vec<(String, String)> {
    indexed_moves(state, from, to).unwrap_or_default()
}

fn indexed_moves(state: &Path, from: String, to: &str) -> std::io::Result<Vec<(String, String)>> {
    let mut keys = Vec::new();
    for id in restart::slots(state, &from)? {
        let other = format!("{from}:owner:{id:016x}");
        if has_data(state, &other) {
            keys.push((other, scoped(state, to, id)));
        }
    }
    if (keys.is_empty() || has_data(state, &from)) && let Some(target) = destination(state, &from, to) {
        keys.push((from, target));
    }
    Ok(keys)
}

#[cfg(test)]
pub(crate) fn test_key(state: &Path, key: &str, agent: &str, folder: &str) -> String {
    scoped(state, key, identity(agent, folder, None))
}

fn identity(agent: &str, folder: &str, account: Option<&Path>) -> u64 {
    let mut bytes = format!("{}:{agent}:{}:{folder}:", agent.len(), folder.len()).into_bytes();
    if let Some(profile) = account {
        bytes.extend_from_slice(profile.as_os_str().as_encoded_bytes());
    }
    scrollsave::checksum(&bytes)
}

/// A switch can happen without a ChatView (a terminal that has just been
/// brought back). Resolve its keys by the same rule as the ordinary field.
pub(super) fn for_switch(state: &Path, keys: &mut [String], machine: &str, agent: &str, cwd: &Path) {
    let profile = profile(agent, Some(cwd), machine.is_empty());
    let id = identity(agent, &cwd.to_string_lossy(), profile.as_deref());
    for key in keys {
        *key = scoped(state, key, id);
    }
}

fn profile(agent: &str, folder: Option<&Path>, local: bool) -> Option<PathBuf> {
    if !local { return None }
    let product = crate::accounts::product_for_command(&[], agent)?;
    crate::accounts::active_env_kept(&crate::accounts::accounts_dir(), product, folder).map(|(_, dir)| dir)
}

/// A label is data from the other computer. Never resolve it to a local directory.
/// In particular, "own login" is explicit, and different from an absent declaration.
fn remote_account(log: &crate::chat::ChatLog) -> Option<&str> {
    if log.awaiting_declaration { return None }
    let name = log.account_told()?;
    (name.is_empty() || (crate::vendors::session_actions::Said::full_account_name(name)
        && crate::accounts::valid_profile_name(name).ok() == Some(name))).then_some(name)
}

fn remote_id(agent: &str, folder: &str, account: &str) -> u64 {
    identity(agent, folder, Some(Path::new(&format!("ssh:{account}"))))
}

fn pending_keys(pane: &str) -> impl Iterator<Item = String> + '_ {
    (0..32).map(move |i| format!("{pane}:pending:{i}"))
}

#[derive(Default)]
pub(super) struct Book {
    /// Resolve a profile only when the agent or session changes. Never look at a
    /// profile store or write a claim for each character typed in the composer.
    bound: RefCell<Option<Binding>>,
    /// While there is only Hello, keep typing local. Never read a previous connection's staging file.
    pending: RefCell<Option<String>>,
}

struct Binding {
    agent: String,
    folder: String,
    machine: String,
    session: String,
    remote: Option<String>,
    keys: Vec<(String, String)>,
    id: u64,
    earlier: Vec<u64>,
    dismissed: bool,
}

impl ChatView {
    /// Compare the account already bound to this view with the current launch.
    /// A profile switch between typing and retry must not relabel the old field.
    pub(crate) fn resume_draft_owner(&self, cx: &App) -> Option<u64> {
        if !self.local || !self.draft_machine(cx).is_empty() {
            return None;
        }
        let term = self.terminal.read(cx);
        let log = term.chat()?;
        let agent = term.agent_card().map_or(log.who.as_str(), |vendor| vendor.key);
        let folder = log.folder()?;
        let current = identity(agent, &log.cwd, profile(agent, Some(&folder), true).as_deref());
        if self.draft_owner.bound.borrow().as_ref().is_some_and(|binding| binding.id != current) {
            return None;
        }
        Some(current)
    }

    pub(super) fn owned_drafts(&self, machine: &str, keys: &mut Vec<String>, cx: &App) {
        let term = self.terminal.read(cx);
        let Some(log) = term.chat() else { keys.clear(); return };
        let Some(state) = scrollsave::draft_state_dir() else { keys.clear(); return };
        let agent = term.agent_card().map_or(log.who.as_str(), |vendor| vendor.key);
        if agent.is_empty() { keys.clear(); return }
        let session = term.session().unwrap_or_default();
        let remote = if machine.is_empty() {
            None
        } else if let Some(account) = remote_account(log) {
            Some(account)
        } else {
            // The new connection may declare the same account after a
            // profile switch. Rebuild its keys and ownership checks then.
            self.draft_owner.bound.borrow_mut().take();
            self.pending_draft(&state, cx);
            keys.clear();
            return;
        };
        let mut book = self.draft_owner.bound.borrow_mut();
        if book.as_ref().is_none_or(|b| b.machine != machine || b.agent != agent || b.folder != log.cwd || b.session != session || b.remote.as_deref() != remote) {
            let folder = log.folder().or_else(|| term.cwd.clone());
            let profile = profile(agent, folder.as_deref(), machine.is_empty() && self.local);
            let id = match remote {
                Some(account) => remote_id(agent, &log.cwd, account),
                None => identity(agent, &log.cwd, profile.as_deref()),
            };
            *book = Some(Binding {
                agent: agent.to_owned(), folder: log.cwd.clone(), machine: machine.to_owned(),
                session: session.to_owned(), remote: remote.map(str::to_owned), keys: Vec::new(), id, earlier: Vec::new(), dismissed: false,
            });
        }
        let Some(bound) = book.as_mut() else { return };
        for key in keys {
            if let Some((_, name)) = bound.keys.iter().find(|(old, _)| old == key) {
                key.clone_from(name);
                continue;
            }
            let name = scoped(&state, key, bound.id);
            if name != *key && owner(&state, key).is_none() && has_data(&state, key) {
                bound.earlier.push(scrollsave::checksum(key.as_bytes()));
            }
            if remote.is_some() {
                // Older clients claimed these records for the agent alone. Offer local recovery,
                // never the words, even for an explicitly unnamed account.
                let old = identity(agent, &log.cwd, None);
                if owner(&state, key) == Some(old) && has_data(&state, key) {
                    bound.earlier.push(scrollsave::checksum(key.as_bytes()));
                }
                let other = format!("{key}:owner:{old:016x}");
                if has_data(&state, &other) {
                    bound.earlier.push(scrollsave::checksum(other.as_bytes()));
                }
                if key.starts_with("chat-pane:") {
                    for staged in pending_keys(key) {
                        if self.draft_owner.pending.borrow().as_ref() == Some(&staged) || !has_data(&state, &staged) {
                            continue;
                        }
                        bound.earlier.push(scrollsave::checksum(staged.as_bytes()));
                    }
                }
            }
            bound.keys.push((key.clone(), name.clone()));
            *key = name;
        }
    }

    /// Old local windows saved plain text before owner markers existed. Only
    /// consult it on an explicit return to the same session. Never add these
    /// aliases to the keys used to save, clear, schedule or replay messages.
    pub(super) fn legacy_resume_text(&self, state: &Path, read: &[String], cx: &App) -> Option<scrollsave::ChatDraft> {
        let term = self.terminal.read(cx);
        let session = term.resumed_from().filter(|id| crate::sessions::valid_session_id(id))?;
        if term.session() != Some(session) || term.draft_scope().is_some() || !self.local {
            return None;
        }
        let book = self.draft_owner.bound.borrow();
        let bound = book.as_ref()?;
        if !bound.machine.is_empty() || bound.session != session || bound.earlier.is_empty() {
            return None;
        }
        let requested = format!("chat-session::{session}");
        for resolved in read {
            let Some((base, _)) = bound.keys.iter().find(|(base, name)| name == resolved && base != name) else { continue };
            // The session was explicitly requested. A recycled pane number
            // has no such proof, even if its file contains just text.
            if base != &requested
                || !bound.earlier.contains(&scrollsave::checksum(base.as_bytes()))
                || marker(state, base).try_exists().unwrap_or(true)
                || sends_kept::path(state, base).try_exists().unwrap_or(true)
                || later_kept::path(state, base).try_exists().unwrap_or(true) {
                continue;
            }
            let Some(draft) = scrollsave::read_chat_draft_in(state, std::slice::from_ref(base)) else { continue };
            if draft.files.is_empty() && draft.edits.is_empty() && draft.open_edit.is_none()
                && draft.chips.is_empty() && draft.front.is_none() {
                return Some(draft);
            }
        }
        None
    }

    pub(super) fn awaiting_remote_account(&self, cx: &App) -> bool {
        let term = self.terminal.read(cx);
        term.draft_scope().is_none() && !self.draft_machine(cx).is_empty()
            && term.chat().is_some_and(|log| remote_account(log).is_none())
    }

    /// The pending file is a crash copy, never a source of prompts. Leave a prior
    /// unknown draft alone and make a fresh slot if the connection failed earlier.
    pub(super) fn pending_draft(&self, state: &Path, cx: &App) -> Option<String> {
        if !self.awaiting_remote_account(cx) { return None }
        let mut pending = self.draft_owner.pending.borrow_mut();
        let pane = self.terminal.read(cx).pane_id();
        let base = format!("chat-pane:{}:{pane}", self.draft_machine(cx));
        if !pending.as_ref().is_some_and(|slot| pending_keys(&base).any(|key| key == *slot)) {
            *pending = pending_keys(&base).find(|key| !has_data(state, key));
        }
        pending.clone()
    }

    pub(super) fn take_pending_draft(&self, cx: &App) -> Option<String> {
        if self.awaiting_remote_account(cx) { return None }
        self.draft_owner.pending.borrow_mut().take()
    }

    pub(super) fn owned_before(&self, key: &str) -> bool {
        self.draft_owner.bound.borrow().as_ref().is_none_or(|book| book.keys.iter().any(|(_, resolved)| resolved == key))
    }

    /// The empty Thread does not always show its initial notes. Keep one
    /// local recovery action within reach of the field even there. Neither
    /// the path nor the old words are inserted into the conversation.
    pub(super) fn earlier_strip(&self, taken: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        use super::foot_card::{FootCard, Sign, Way};
        const SHOW: &str = "chat-recovery-show";
        const DISMISS: &str = "chat-recovery-dismiss";
        forget_named("chat-recovery");
        if taken || self.terminal.read(cx).draft_scope().is_some() { return None }
        let book = self.draft_owner.bound.borrow();
        let bound = book.as_ref()?;
        if bound.dismissed { return None }
        let draft = bound.earlier.first().copied();
        let queue = if self.agent_is_here() {
            self.terminal.read(cx).chat()?.items.iter().rev().take(12).find_map(|item| match item {
                crate::chat::Item::Note { text, bad: false } => u64::from_str_radix(crate::chat::queue_join::earlier_file(text)?, 16).ok(),
                _ => None,
            })
        } else { None };
        let title = match (draft, queue) {
            (None, None) => return None,
            (Some(_), None) => tr!("Earlier draft kept separately. Its agent or account is unknown."),
            _ => tr!(crate::chat::queue_join::EARLIER),
        };
        let id = bound.id;
        let show = Way::icon(SHOW, assets::FOLDER, tr!(crate::os_words::file_words(tr_const!("Show in Finder"))),
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                let mut book = this.draft_owner.bound.borrow_mut();
                let Some(bound) = book.as_mut().filter(|b| b.id == id) else { return };
                let Some(state) = scrollsave::draft_state_dir() else { return };
                let path = if let Some(number) = draft {
                    let Some(path) = reveal(&state, number) else { return };
                    bound.earlier.clear();
                    path
                } else if let Some(number) = queue {
                    bound.dismissed = true;
                    scrollsave::queues_folder(&state).join(format!("{number:016x}.queue.json"))
                } else { return };
                drop(book);
                crate::links::clicked(&crate::acp::file_uri(&path), cx);
                cx.notify();
            })).stop(self.stop_handle(SHOW, cx));
        let close = Way::icon(DISMISS, assets::CLOSE, tr!("Dismiss"), cx.listener(move |this, _: &ClickEvent, _, cx| {
            if let Some(bound) = this.draft_owner.bound.borrow_mut().as_mut().filter(|b| b.id == id) {
                bound.dismissed = true;
            }
            cx.notify();
        })).stop(self.stop_handle(DISMISS, cx));
        Some(FootCard::new(self.theme, "chat-recovery", Sign::Info, title).ways([show, close]).width(self.foot_width()).element())
    }
}

fn reveal(state: &Path, number: u64) -> Option<PathBuf> {
    let draft = scrollsave::drafts_folder(state).join(format!("{number:016x}.draft"));
    let sent = sends_kept::folder(state).join(format!("{number:016x}.sends.json"));
    let later = later_kept::folder(state).join(format!("{number:016x}.later.json"));
    [draft, sent, later].into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_a_silent_tab_moves_only_its_own_draft_when_the_session_number_was_reused() {
        let drafts = crate::testkit::scrollsave::use_test_draft_dir("reopen-draft-owner");
        let state = drafts.path();
        let key = |slot: &str, agent| test_key(state, slot, agent, "/work");
        let read = |slot, agent| scrollsave::read_chat_draft_in(state, &[key(slot, agent)]).map(|draft| draft.text);
        let old = "chat-session::same";
        let new = "chat-pane::7";
        for agent in ["claude", "codex"] {
            let draft = scrollsave::ChatDraft { text: agent.to_owned(), ..Default::default() };
            scrollsave::write_chat_draft_in(state, &[key(old, agent)], &draft).unwrap();
        }
        ChatView::carry_session_draft("", "same", 7, "codex", Path::new("/work"));
        assert_eq!(read(old, "claude").as_deref(), Some("claude"));
        assert_eq!(read(new, "codex").as_deref(), Some("codex"));
        assert!(read(new, "claude").is_none());
        assert!(read(old, "codex").is_none());
    }

    #[test]
    fn two_panes_before_their_sessions_follow_two_renumberings_and_a_switch() {
        let drafts = crate::testkit::scrollsave::use_test_draft_dir("two-draft-moves");
        let state = drafts.path();
        let key = |n: u32, agent: &str| test_key(state, &format!("chat-pane::{n}"), agent, "/work");
        let read = |n, agent| scrollsave::read_chat_draft_in(state, &[key(n, agent)]).map(|draft| draft.text);
        for (n, agent) in [(1, "claude"), (2, "codex")] {
            let draft = scrollsave::ChatDraft { text: agent.to_owned(), ..Default::default() };
            scrollsave::write_chat_draft_in(state, &[key(n, agent)], &draft).unwrap();
        }
        ChatView::carry_drafts_of_a_restart("", &[(1, 2), (2, 1)]);
        assert_eq!(read(1, "codex").as_deref(), Some("codex"));
        assert_eq!(read(2, "claude").as_deref(), Some("claude"));
        ChatView::carry_drafts_of_a_restart("", &[(2, 3), (1, 4)]);
        assert_eq!(read(3, "claude").as_deref(), Some("claude"));
        assert_eq!(read(4, "codex").as_deref(), Some("codex"));
        assert!(read(3, "codex").is_none());
        assert!(read(4, "claude").is_none());
        ChatView::carry_screen_words("", 3, None, "unfinished", "codex", Path::new("/work"));
        assert_eq!(read(3, "codex").as_deref(), Some("unfinished"));
        assert_eq!(read(3, "claude").as_deref(), Some("claude"));
    }

    #[test]
    fn unknown_drafts_stay_intact_and_two_profiles_can_recover_their_own_words() {
        let scratch = crate::testkit::scratch::Scratch::new("unknown-draft");
        let state = scratch.create();
        let key = "chat-session::same";
        let save = |key: &str, words: &str| {
            let draft = scrollsave::ChatDraft { text: words.to_owned(), ..Default::default() };
            scrollsave::write_chat_draft_in(state, &[key.to_owned()], &draft).unwrap();
        };
        let read = |key: &str| scrollsave::read_chat_draft_in(state, &[key.to_owned()]).map(|draft| draft.text);
        let profile = |name| scoped(state, key, identity("claude", "/work", Some(Path::new(name))));
        save(key, "old");
        let a = profile("one");
        assert!(read(&a).is_none());
        save(&a, "one");
        let b = profile("two");
        assert!(read(&b).is_none());
        save(&b, "two");
        assert_eq!(read(&profile("one")).as_deref(), Some("one"));
        assert_eq!(read(&profile("two")).as_deref(), Some("two"));
        assert_eq!(read(key).as_deref(), Some("old"));
        assert!(owner(state, key).is_none());
    }

    #[test]
    fn two_children_and_two_accounts_keep_their_files_after_reopening() {
        let scratch = crate::testkit::scratch::Scratch::new("child-draft-owners");
        let state = scratch.create();
        let key = |child, account| {
            let session = format!("chat-session:host:/bot/{child}");
            scoped(state, &session, remote_id("codex", "/work", account))
        };
        for (child, account) in [("main", "a"), ("child", "a"), ("child", "b")] {
            let draft = scrollsave::ChatDraft {
                text: format!("{child}-{account}"),
                files: vec![format!("/{account}/{child}")],
                ..Default::default()
            };
            scrollsave::write_chat_draft_in(state, &[key(child, account)], &draft).unwrap();
        }
        for (child, account) in [("child", "b"), ("main", "a"), ("child", "a"), ("child", "b")] {
            let draft = scrollsave::read_chat_draft_in(state, &[key(child, account)]).unwrap();
            assert_eq!(draft.text, format!("{child}-{account}"));
            assert_eq!(draft.files, [format!("/{account}/{child}")]);
        }
        assert!(scrollsave::read_chat_draft_in(state, &[key("main", "b")]).is_none());
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[gpui_kit::test]
fn retry_moves_the_field_beside_the_queue_without_resubmitting_either(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("retry-field-and-queue");
    let (_guard, handle, terminal, view) = super::window_tests::chat_window(cx, false, Vec::new());
    let file = drafts.path().join("notes with spaces.txt");
    std::fs::write(&file, b"synthetic attachment").unwrap();
    let words = "  input\n\n  pending change\n";
    cx.update_window(handle, |_, window, cx| {
        let replacement = cx.new(|cx| ChatView::new(terminal.clone(), Theme::new(Appearance::Dark), "Menlo".into(), true, window, cx));
        let (saved, waiting) = view.update(cx, |chat, cx| {
            chat.hold("already queued".into(), vec!["queued.dat".into()], cx);
            chat.attach(std::slice::from_ref(&file), cx);
            chat.type_text(words, window, cx);
            (chat.field_for_resume(cx).unwrap(), chat.give_up_held())
        });
        assert_eq!(saved.text, words);
        assert_eq!(saved.files, [file.to_string_lossy().into_owned()]);
        replacement.update(cx, |chat, cx| {
            chat.take_back_held(waiting, cx);
            chat.restore_resume_field(saved, window, cx);
            assert_eq!(chat.held_words(), ["already queued"]);
            assert_eq!(chat.draft(cx), words);
            assert_eq!(chat.attached(), [file.to_string_lossy().into_owned()]);
            assert!(terminal.read(cx).pending_words.is_empty());
            let back = chat.draft_now(cx);
            assert_eq!(back.text, format!("already queued\n\n{words}"));
            assert_eq!(back.files, ["queued.dat".to_owned(), file.to_string_lossy().into_owned()]);
        });
    }).unwrap();
}

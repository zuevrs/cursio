//! Two programs may number a session alike. A pane number can also be reused after a
//! restart. Reserve each old storage slot for a single owner before using it. Other
//! owners keep independent records, including the book of unsent and timed messages.
//! A record made before ownership was recorded is never evidence for a claim.

use super::*;
use crate::{atomic_file, later_kept, scrollsave, sends_kept};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

fn marker(state: &Path, key: &str) -> PathBuf {
    scrollsave::draft_path(state, key).with_extension("owner")
}

fn has_data(state: &Path, key: &str) -> bool {
    [scrollsave::draft_path(state, key), sends_kept::path(state, key), later_kept::path(state, key)]
        .iter().any(|path| path.try_exists().unwrap_or(true))
}

fn owner(state: &Path, key: &str) -> Option<u64> {
    let path = marker(state, key);
    if std::fs::symlink_metadata(&path).ok()?.len() != 8 {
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
    if !has_data(state, &other) && reserve(state, key, id) { key.to_owned() } else { other }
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

#[derive(Default)]
pub(super) struct Book {
    /// Resolve a profile only when the agent or session changes. Never look at a
    /// profile store or write a claim for each character typed in the composer.
    bound: RefCell<Option<Binding>>,
}

struct Binding {
    agent: String,
    folder: String,
    machine: String,
    session: String,
    keys: Vec<(String, String)>,
    id: u64,
    earlier: Vec<u64>,
}

impl ChatView {
    pub(super) fn owned_drafts(&self, machine: &str, keys: &mut Vec<String>, cx: &App) {
        let term = self.terminal.read(cx);
        let Some(log) = term.chat() else { keys.clear(); return };
        let Some(state) = scrollsave::draft_state_dir() else { return };
        let agent = term.agent_card().map_or(log.who.as_str(), |vendor| vendor.key);
        if agent.is_empty() { keys.clear(); return }
        let session = term.session().unwrap_or_default();
        let mut book = self.draft_owner.bound.borrow_mut();
        if book.as_ref().is_none_or(|b| b.machine != machine || b.agent != agent || b.folder != log.cwd || b.session != session) {
            let folder = log.folder().or_else(|| term.cwd.clone());
            let profile = if machine.is_empty() && self.local {
                crate::accounts::product_for_command(&[], agent)
                    .and_then(|product| crate::accounts::active_env_kept(&crate::accounts::accounts_dir(), product, folder.as_deref()))
                    .map(|(_, dir)| dir)
            } else {
                None
            };
            let id = identity(agent, &log.cwd, profile.as_deref());
            *book = Some(Binding {
                agent: agent.to_owned(), folder: log.cwd.clone(), machine: machine.to_owned(),
                session: session.to_owned(), keys: Vec::new(), id, earlier: Vec::new(),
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
            bound.keys.push((key.clone(), name.clone()));
            *key = name;
        }
    }

    pub(super) fn owned_before(&self, key: &str) -> bool {
        self.draft_owner.bound.borrow().as_ref().is_none_or(|book| book.keys.iter().any(|(_, resolved)| resolved == key))
    }

    pub(super) fn offer_earlier_draft(&self, cx: &mut Context<Self>) {
        let mut book = self.draft_owner.bound.borrow_mut();
        let Some(bound) = book.as_mut() else { return };
        let earlier = std::mem::take(&mut bound.earlier);
        if earlier.is_empty() { return }
        let view = cx.entity().downgrade();
        let id = bound.id;
        cx.defer(move |cx| {
            let _ = view.update(cx, |this, cx| {
                if this.draft_owner.bound.borrow().as_ref().is_some_and(|b| b.id == id) {
                    for number in earlier {
                        this.quiet(&format!("{EARLIER} · {number:016x}"), cx);
                    }
                }
            });
        });
    }
}

/// A file on this computer, never a path taken from a note. No text of an
/// unclaimed draft, even one containing a file, goes through the model.
pub(super) const EARLIER: &str = tr_const!("Earlier draft kept separately. Its agent or account is unknown.");

pub(super) fn earlier(text: &str) -> Option<&str> {
    let number = text.strip_prefix(EARLIER)?.strip_prefix(" · ")?;
    if number.len() != 16 || !number.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
    Some(number)
}

pub(super) fn reveal(text: &str) -> Option<PathBuf> {
    let number = earlier(text)?;
    let state = scrollsave::draft_state_dir()?;
    let draft = scrollsave::drafts_folder(&state).join(format!("{number}.draft"));
    let sent = sends_kept::folder(&state).join(format!("{number}.sends.json"));
    let later = later_kept::folder(&state).join(format!("{number}.later.json"));
    [draft, sent, later].into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}

//! Before Hello there is no provider or account to consult. Resolve the old
//! claims before moving any of the three files behind a composer key.
use super::{indexed_moves, later_kept, marker, owner, scrollsave, sends_kept};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

pub(super) fn slots(state: &Path, pane: &str) -> io::Result<BTreeSet<u64>> {
    let dir = marker(state, pane).with_extension("owners");
    match std::fs::symlink_metadata(&dir) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(io::Error::from(ErrorKind::InvalidData)),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(error) => return Err(error),
    }
    let entries = std::fs::read_dir(dir)?;
    let mut ids = BTreeSet::new();
    for entry in entries {
        let entry = entry?;
        let Ok(hex) = entry.file_name().into_string() else { continue };
        let Ok(id) = u64::from_str_radix(&hex, 16) else { continue };
        if hex == format!("{id:016x}") && entry.file_type()?.is_file() {
            ids.insert(id);
        }
    }
    Ok(ids)
}

fn records(state: &Path, key: &str) -> [PathBuf; 4] {
    let field = scrollsave::draft_path(state, key);
    let stamp = field.with_extension("conversation");
    [field, sends_kept::path(state, key), later_kept::path(state, key), stamp]
}

pub(in crate::chat_ui) fn restart(state: &Path, panes: impl Iterator<Item = (String, String)>) -> io::Result<()> {
    scrollsave::settle_drafts();
    let mut sources = BTreeMap::new();
    let mut targets = BTreeSet::new();
    let mut ambiguous = false;
    for (old, new) in panes {
        if sources.get(&old) == Some(&new) {
            continue;
        }
        if !targets.insert(new.clone()) || sources.insert(old, new).is_some() {
            ambiguous = true;
        }
    }
    let result = if ambiguous {
        Err(io::Error::from(ErrorKind::InvalidInput))
    } else {
        transfer(state, &sources)
    };
    // After rollback the old files are safe, but the live panes already
    // have their new numbers. Only a session key can identify them now.
    BLOCKED.with_borrow_mut(|blocked| {
        for new in targets {
            if !ambiguous && sources.get(&new) == Some(&new) { continue }
            let entry = (state.to_owned(), new);
            if result.is_err() {
                blocked.insert(entry);
            } else {
                blocked.remove(&entry);
            }
        }
    });
    result
}

thread_local! {
    static BLOCKED: std::cell::RefCell<BTreeSet<(PathBuf, String)>> = const { std::cell::RefCell::new(BTreeSet::new()) };
}

pub(in crate::chat_ui) fn blocked(state: &Path, pane: &str) -> bool {
    BLOCKED.with_borrow(|entries| !entries.is_empty() && entries.contains(&(state.to_owned(), pane.to_owned())))
}

fn transfer(state: &Path, sources: &BTreeMap<String, String>) -> io::Result<()> {
    let mut files = Vec::new();
    let mut retired = Vec::new();
    for (old, new) in sources {
        if old == new { continue }
        let mut remaining = BTreeSet::new();
        if owner(state, new).is_some() {
            remaining.insert(new.clone());
        }
        remaining.extend(slots(state, new)?.iter().map(|id| format!("{new}:owner:{id:016x}")));
        let moved = indexed_moves(state, old.clone(), new)?;
        let registered = slots(state, new)?.into_iter().map(|id| format!("{new}:owner:{id:016x}")).collect::<BTreeSet<_>>();
        for (from, to) in moved {
            // A failed index write would orphan this copy on the next restart.
            if &to != new && !registered.contains(&to) {
                return Err(io::Error::from(ErrorKind::InvalidData));
            }
            remaining.remove(&to);
            files.extend(records(state, &from).into_iter().zip(records(state, &to)));
        }
        // A remote field written before account declaration has no owner.
        // Keep it discoverable as local recovery only, never under a live key.
        if !old.starts_with("chat-pane::") {
            let mut vacant = super::pending_keys(new).filter(|key| !super::has_data(state, key));
            for pending in super::pending_keys(old).filter(|key| super::has_data(state, key)) {
                let Some(slot) = vacant.next() else { break };
                files.extend(records(state, &pending).into_iter().zip(records(state, &slot)));
            }
        }
        // A retired number can have more accounts than the incoming pane.
        // Leaving even one of them behind reopens it when that account returns.
        for key in remaining {
            retired.extend(records(state, &key));
        }
    }
    later_kept::carry_files(&files, &retired, |from, to| crate::os_fs::rename_over_quick(from, to))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{has_data, identity, remote_id, scoped};
    use std::fs;

    #[test]
    fn crossing_with_a_blocked_timer_keeps_the_whole_field_until_retry() {
        let scratch = crate::testkit::scratch::Scratch::new("restart-owned-files");
        let state = scratch.create();
        let a = "chat-pane:build:19";
        let b = "chat-pane:build:37";
        let owner = remote_id("adapter", "/work/a", "review");
        let key = |pane| scoped(state, pane, owner);
        let files = |pane| records(state, &key(pane));
        let input = "  α\r\n\n  next line\n".as_bytes();
        let image = state.join("sample.png");
        fs::write(&image, [137, 80, 78, 71]).unwrap();
        let reply = scrollsave::ChatDraft {
            text: String::from_utf8(input.to_vec()).unwrap(),
            files: vec![image.to_string_lossy().into_owned()],
            ..Default::default()
        };
        let payload = crate::chat_ui::draft_waiting::put_first(reply, "  pending\nwork", Vec::new(), &[]).unwrap();
        scrollsave::write_chat_draft_whole_in(state, &[key(a)], &payload).unwrap();
        let read = |pane| scrollsave::read_chat_draft_in(state, &[key(pane)]).unwrap();
        for (file, bytes) in files(a)[1..].iter().zip([b"uncertain".as_slice(), b"waiting"]) {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        }
        fs::write(&files(a)[3], 79u64.to_le_bytes()).unwrap();
        let [_, _, obstacle, _] = files(b);
        scrollsave::write_draft_in(state, &[key(b)], "second").unwrap();
        fs::create_dir(&obstacle).unwrap();
        let swap = || [(a.to_owned(), b.to_owned()), (b.to_owned(), a.to_owned())].into_iter();
        assert!(restart(state, swap()).is_err());
        assert!(blocked(state, a) && blocked(state, b));
        assert!(!blocked(state, "chat-pane:elsewhere:19"));
        assert_eq!(read(b).text, "second");
        assert_eq!(read(a), payload);
        fs::remove_dir(&obstacle).unwrap();
        restart(state, swap()).unwrap();
        assert!(!blocked(state, a) && !blocked(state, b));
        assert_eq!(read(b), payload);
        assert_eq!(fs::read(&files(b)[3]).unwrap(), 79u64.to_le_bytes());
        assert_eq!(fs::read(&files(b)[1]).unwrap(), b"uncertain");
        assert_eq!(fs::read(&obstacle).unwrap(), b"waiting");
        assert_eq!(read(a).text, "second");
        assert!(!files(a)[1].exists() && !files(a)[2].exists());
        restart(state, swap()).unwrap();
        assert_eq!(read(a), payload);
        assert_eq!(read(b).text, "second");
    }

    #[test]
    fn recycled_pane_does_not_restore_retired_secondary_accounts() {
        let scratch = crate::testkit::scratch::Scratch::new("restart-retired-accounts");
        let state = scratch.create();
        let old = "chat-pane::44";
        let new = "chat-pane::17";
        let agent = identity("adapter", "/project", None);
        let other = identity("adapter", "/other", None);
        let suffix = identity("different", "/project", None);
        let key = |pane, id| scoped(state, pane, id);
        let retired = key(new, other);
        let extra = key(new, suffix);
        let incoming = key(old, agent);
        for slot in [&retired, &extra, &incoming] {
            for path in records(state, slot) {
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, slot.as_bytes()).unwrap();
            }
        }
        assert!(restart(state, [(old.into(), new.into()), (new.into(), new.into())].into_iter()).is_err());
        assert!(blocked(state, new));
        assert!(has_data(state, &extra));
        restart(state, std::iter::once((old.into(), new.into()))).unwrap();
        for id in [other, suffix] {
            assert!(!has_data(state, &key(new, id)));
        }
        for path in records(state, &key(new, agent)) {
            assert_eq!(fs::read(path).unwrap(), incoming.as_bytes());
        }
        assert!(!has_data(state, &incoming));
        assert!(!has_data(state, &key("chat-pane:other:17", agent)));
    }

    #[test]
    fn undeclared_remote_input_survives_renumbering_without_becoming_a_prompt() {
        let scratch = crate::testkit::scratch::Scratch::new("remote-recovery-renumbering");
        let state = scratch.create();
        let old = "chat-pane:lab:51";
        let new = "chat-pane:lab:8";
        let pending = |pane| super::super::pending_keys(pane).next().unwrap();
        scrollsave::write_draft_in(state, &[pending(old)], "  notes\n detail").unwrap();
        scrollsave::write_draft_in(state, &[pending(new)], "previous crash").unwrap();
        restart(state, std::iter::once((old.into(), new.into()))).unwrap();
        let local = super::super::pending_keys(new).filter_map(|key| {
            scrollsave::read_chat_draft_in(state, &[key]).map(|draft| draft.text)
        }).collect::<Vec<_>>();
        assert_eq!(local, ["previous crash", "  notes\n detail"]);
        assert!(!has_data(state, &pending(old)));
        for profile in ["", "work"] {
            let slot = scoped(state, new, remote_id("adapter", "/work", profile));
            assert!(!has_data(state, &slot));
        }
    }
}

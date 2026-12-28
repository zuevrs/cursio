//! A local index beside Memory. Only stable decision keys live here. A missing
//! assignment means ungrouped, including decisions restored from an older backup.
use crate::assistant_memory::{Fault, book::Book, id::DecisionId, journal::Groups, store::Memory};
use crate::assistants::id::AssistantId;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct Index {
    pub(in super::super) names: BTreeSet<String>,
    assignments: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
pub(in super::super) enum Change {
    Name(Option<String>, String),
    Remove(String),
    Restore(Index),
    Move(DecisionId, Option<String>),
}

#[derive(Debug, PartialEq)]
pub(in super::super) enum Error {
    Invalid,
    Duplicate,
    Changed,
    Disk,
}

const LIMIT: u64 = 4 * 1024 * 1024;
const HEADER: &str = "topics-v1\n";

fn valid(name: &str) -> bool {
    !name.is_empty() && name == name.trim() && name.chars().count() <= 48
        && !name.chars().any(|c| c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

impl Index {
    pub(in super::super) fn group(&self, id: &DecisionId) -> Option<&str> {
        self.assignments.get(id.as_str()).map(String::as_str)
    }

    /// Partition only the caller's already scoped rows. Keep original indices,
    /// proposal order and revision-bearing references intact within each group.
    pub(in super::super) fn sections<'a, T>(&'a self, rows: &mut [T], key: impl Fn(&T) -> &DecisionId)
        -> impl Iterator<Item = (Option<&'a str>, std::ops::Range<usize>)>
    {
        rows.sort_by_key(|row| self.group(key(row)));
        let mut start = 0;
        std::iter::once(None).chain(self.names.iter().map(String::as_str).map(Some)).map(move |name| {
            let from = start;
            start += rows[from..].partition_point(|row| self.group(key(row)) == name);
            (name, from..start)
        })
    }

    /// An assignment is a label, never authority to look up another record.
    pub(in super::super) fn document<'a, T>(&self, name: &str, owner: &AssistantId, project: &crate::assistants::id::ProjectId,
        rows: impl IntoIterator<Item = &'a T>, keys: impl Fn(&T) -> (&AssistantId, &crate::assistants::id::ProjectId, &DecisionId))
        -> Option<Vec<(usize, &'a T)>>
    {
        self.names.contains(name).then(|| rows.into_iter().enumerate().filter(|(_, row)| {
            let (who, place, id) = keys(row);
            who == owner && place == project && self.group(id) == Some(name)
        }).collect())
    }

    fn apply(&mut self, change: Change) -> Result<(), Error> {
        match change {
            Change::Name(old, name) => {
                if !valid(&name) {
                    return Err(Error::Invalid);
                }
                if self.names.iter().any(|other| Some(other) != old.as_ref() && other.to_lowercase() == name.to_lowercase()) {
                    return Err(Error::Duplicate);
                }
                if let Some(old) = old {
                    if !self.names.remove(&old) {
                        return Err(Error::Changed);
                    }
                    for value in self.assignments.values_mut() {
                        if *value == old {
                            value.clone_from(&name);
                        }
                    }
                }
                self.names.insert(name);
            }
            Change::Restore(previous) => {
                // Undo only the exact removal. Another window may have moved
                // decisions since the confirmation, even under the same name.
                let mut expected = previous.clone();
                let name = previous.names.difference(&self.names).next().ok_or(Error::Changed)?.clone();
                expected.apply(Change::Remove(name))?;
                if expected != *self {
                    return Err(Error::Changed);
                }
                *self = previous;
            }
            Change::Remove(name) => {
                if !self.names.remove(&name) {
                    return Err(Error::Changed);
                }
                self.assignments.retain(|_, value| value != &name);
            }
            Change::Move(id, Some(name)) => {
                if !self.names.contains(&name) {
                    return Err(Error::Changed);
                }
                self.assignments.insert(id.as_str().into(), name);
            }
            Change::Move(id, None) => {
                self.assignments.remove(id.as_str());
            }
        }
        Ok(())
    }

    // One line per topic, then one per assignment. Names cannot contain separators.
    #[cfg(test)]
    fn encode(&self) -> String {
        let mut data = HEADER.to_owned();
        for name in &self.names {
            data.push_str(name);
            data.push('\n');
        }
        for (id, name) in &self.assignments {
            data.push_str(id);
            data.push('\t');
            data.push_str(name);
            data.push('\n');
        }
        // A whole-line truncation is still damage. Verify the length before
        // accepting the file as a basis for a subsequent write.
        let bytes = data.len();
        data.push_str(&format!("\t{bytes}\n"));
        data
    }

    fn read(path: &Path) -> Result<Self, Error> {
        match std::fs::symlink_metadata(path) {
            Ok(info) if info.is_file() => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            _ => return Err(Error::Disk),
        }
        let file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => return Err(Error::Disk),
        };
        let mut data = String::new();
        file.take(LIMIT + 1).read_to_string(&mut data).map_err(|_| Error::Disk)?;
        if data.len() as u64 > LIMIT || !data.ends_with('\n') {
            return Err(Error::Disk);
        }
        let (data, length) = data.strip_suffix('\n').and_then(|text| text.rsplit_once('\t')).ok_or(Error::Disk)?;
        if length.parse::<usize>().ok() != Some(data.len()) {
            return Err(Error::Disk);
        }
        let mut index = Self::default();
        for line in data.strip_prefix(HEADER).ok_or(Error::Disk)?.split_terminator('\n') {
            if let Some((id, name)) = line.split_once('\t') {
                if DecisionId::parse(id).is_none() || !index.names.contains(name)
                    || index.assignments.insert(id.into(), name.into()).is_some() {
                    return Err(Error::Disk);
                }
            } else if !valid(line) || !index.names.insert(line.into()) {
                return Err(Error::Disk);
            }
        }
        Ok(index)
    }

    pub(in super::super) fn path(owner: &AssistantId) -> PathBuf {
        Self::beside(&crate::assistant_memory::file::place(), owner)
    }

    fn beside(memory: &Path, owner: &AssistantId) -> PathBuf {
        memory.with_file_name(format!("{}.topics", owner.as_str()))
    }

    pub(in super::super) fn load(owner: &AssistantId) -> Result<Self, Error> {
        Self::from_book(&Memory::here().inspect(), owner)
    }

    pub(super) fn groups(&self) -> Groups {
        Groups { names: self.names.clone(), assignments: self.assignments.clone() }
    }

    pub(super) fn from_book(book: &Book, owner: &AssistantId) -> Result<Self, Error> {
        if book.found().forbids_writing().is_some() { return Err(Error::Disk); }
        let Some(Groups { names, assignments }) = book.groups(owner).map_err(|_| Error::Disk)? else {
            return Self::read(&Self::path(owner));
        };
        if names.iter().any(|name| !valid(name)) || assignments.iter().any(|(id, name)| {
            DecisionId::parse(id).is_none() || !names.contains(name)
        }) {
            return Err(Error::Disk);
        }
        Ok(Self { names, assignments })
    }

    // Migrate the legacy sidecar on the first change. Its assignments and the
    // journal now share the decision file's lock and atomic replacement.
    pub(super) fn commit(&self, memory: &Memory, owner: &AssistantId, change: Change, allowed: impl FnOnce(&Book) -> bool) -> Result<(), Error> {
        let mut next = self.clone();
        next.apply(change)?;
        memory.change(|book, now| {
            if Self::from_book(book, owner).as_ref() != Ok(self) || !allowed(book) {
                return Err(Fault::Stale { revision: book.revision() });
            }
            book.set_groups(owner, &self.groups(), &next.groups(), now)
        }).map_err(|fault| match fault {
            Fault::Stale { .. } => Error::Changed,
            _ => Error::Disk,
        })
    }

    #[cfg(test)]
    fn save(&self, path: &Path, change: Change, allowed: impl FnOnce() -> bool) -> Result<(), Error> {
        let mut next = self.clone();
        next.apply(change)?;
        let data = next.encode();
        if data.len() as u64 > LIMIT {
            return Err(Error::Disk);
        }
        crate::atomic_file::make_private_folders(path.parent().ok_or(Error::Disk)?).map_err(|_| Error::Disk)?;
        let turn = crate::install::hold_for(path, std::time::Duration::from_millis(100), |_| {});
        if turn.gave_up() || Self::read(path)? != *self || !allowed() {
            return Err(Error::Changed);
        }
        if let Some(owner) = path.file_stem().and_then(|stem| stem.to_str()).and_then(AssistantId::parse) {
            crate::assistant_memory::topic_files::discard(path, &owner, None).map_err(|_| Error::Disk)?;
        }
        crate::atomic_file::write(path, data.as_bytes(), crate::atomic_file::PRIVATE).map_err(|_| Error::Disk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            Self(crate::atomic_file::fresh_private_folder(&std::env::temp_dir(), "decision-topics").unwrap())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn reopen(path: &Path, change: Change) -> Index {
        Index::read(path).unwrap().save(path, change, || true).unwrap();
        Index::read(path).unwrap()
    }

    #[test]
    fn reopening_after_moves_rename_and_removal_preserves_other_topics_and_owners() {
        let folder = Folder::new();
        let memory = folder.0.join("decisions.json");
        let facts = b"stand-in decision book with source, proposal and scope";
        crate::atomic_file::write(&memory, facts, crate::atomic_file::PRIVATE).unwrap();
        let a = AssistantId::fresh(|_| false).unwrap();
        let b = AssistantId::fresh(|id| id == &a).unwrap();
        let first = Index::beside(&memory, &a);
        let second = Index::beside(&memory, &b);
        let key = DecisionId::fresh(|_| false).unwrap();
        let other = DecisionId::fresh(|id| id == &key).unwrap();
        let name = "Build / CI".to_owned();
        for path in [&first, &second] {
            reopen(path, Change::Name(None, name.clone()));
            reopen(path, Change::Move(key.clone(), Some(name.clone())));
        }
        let before = Index::read(&second).unwrap();
        reopen(&first, Change::Name(None, "发布".into()));
        reopen(&first, Change::Move(other.clone(), Some(name.clone())));
        reopen(&first, Change::Move(key.clone(), Some("发布".into())));
        let renamed = reopen(&first, Change::Name(Some(name), "Checks".into()));
        let unassigned = DecisionId::fresh(|id| id == &key || id == &other).unwrap();
        let mut shown = [(9, &key), (2, &unassigned), (5, &other)];
        let groups: Vec<_> = renamed.sections(&mut shown, |row| row.1).collect();
        assert_eq!(groups, [(None, 0..1), (Some("Checks"), 1..2), (Some("发布"), 2..3)]);
        assert_eq!(shown.map(|row| row.0), [2, 5, 9]);
        assert_eq!(renamed.group(&other), Some("Checks"));
        assert_eq!(renamed.group(&key), Some("发布"));
        let after = reopen(&first, Change::Remove("Checks".into()));
        assert_eq!(after.group(&other), None);
        let mut concurrent = after.clone();
        concurrent.apply(Change::Move(key.clone(), None)).unwrap();
        assert_eq!(concurrent.apply(Change::Restore(renamed.clone())), Err(Error::Changed));
        let restored = reopen(&first, Change::Restore(renamed.clone()));
        assert_eq!(restored, renamed);
        let after = reopen(&first, Change::Remove("Checks".into()));
        assert_eq!(after.group(&key), Some("发布"));
        assert_eq!(reopen(&first, Change::Move(key.clone(), None)).group(&key), None);
        assert_eq!(Index::read(&second).unwrap(), before);
        assert!(Index::read(&first).unwrap().names.contains("发布"));
        assert_eq!(std::fs::read(&memory).unwrap(), facts);
    }

    #[test]
    fn stale_denied_and_damaged_writes_leave_the_file_recoverable() {
        let folder = Folder::new();
        let file = folder.0.join("memory.topics");
        let stale = Index::read(&file).unwrap();
        let new = Change::Name(None, "Archive".into());
        let current = reopen(&file, new.clone());
        let add = Change::Name(None, "Other".into());
        assert_eq!(stale.save(&file, add.clone(), || true), Err(Error::Changed));
        assert_eq!(current.save(&file, add.clone(), || false), Err(Error::Changed));
        assert_eq!(current.save(&file, new, || true), Err(Error::Duplicate));
        for name in ["", "a\tb", "a\nb", "  ", &"x".repeat(49)] {
            assert_eq!(current.save(&file, Change::Name(None, name.into()), || true), Err(Error::Invalid));
        }
        let original = std::fs::read(&file).unwrap();
        let cut = original.iter().rposition(|b| *b == b'\t').unwrap();
        crate::atomic_file::write(&file, &original[..cut], crate::atomic_file::PRIVATE).unwrap();
        assert_eq!(Index::read(&file), Err(Error::Disk));
        let broken = &original[..original.len()-1];
        crate::atomic_file::write(&file, broken, crate::atomic_file::PRIVATE).unwrap();
        assert_eq!(current.save(&file, add.clone(), || true), Err(Error::Disk));
        assert_eq!(std::fs::read(&file).unwrap(), broken);
        crate::atomic_file::write(&file, &original, crate::atomic_file::PRIVATE).unwrap();
        assert!(reopen(&file, add).names.contains("Archive"));
    }
}

#[cfg(test)]
mod document_tests {
    use super::*;
    use crate::assistants::id::ProjectId;

    #[test]
    fn topic_selection_checks_both_keys_even_for_indexed_foreign_rows() {
        let owner = AssistantId::fresh(|_| false).unwrap();
        let other = AssistantId::fresh(|id| id == &owner).unwrap();
        let here = ProjectId::of("local", Path::new("/fixture/a"));
        let away = ProjectId::of("local", Path::new("/fixture/b"));
        let mut index = Index::default();
        for name in ["one", "two"] {
            index.apply(Change::Name(None, name.into())).unwrap();
        }
        let mut rows = Vec::new();
        for at in 0..305 {
            let key = DecisionId::fresh(|id| index.group(id).is_some()).unwrap();
            index.apply(Change::Move(key.clone(), Some(if at == 2 { "two" } else { "one" }.into()))).unwrap();
            rows.push((if at == 0 { &other } else { &owner }, if at == 1 { &away } else { &here }, key));
        }
        let select = |index: &Index| index.document("one", &owner, &here, &rows, |r| (r.0, r.1, &r.2));
        let selected = select(&index).unwrap();
        assert_eq!(selected.iter().map(|r| r.0).collect::<Vec<_>>(), (3..305).collect::<Vec<_>>());
        index.apply(Change::Remove("one".into())).unwrap();
        assert!(select(&index).is_none());
        index.apply(Change::Name(None, "one".into())).unwrap();
        assert!(select(&index).unwrap().is_empty());
    }
}

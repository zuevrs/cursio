//! Topic Markdown is a private projection. Disk edits are untrusted proposals
//! until the person confirms the exact replacements against current decisions.
use crate::assistants::id::{AssistantId, ProjectId};
use crate::atomic_file;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

fn folder(memory: &Path) -> io::Result<PathBuf> {
    let parent = memory.parent().ok_or(io::ErrorKind::InvalidInput)?;
    if !memory.is_absolute() || !fs::symlink_metadata(parent)?.is_dir() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(fs::canonicalize(parent)?.join("topic-documents"))
}

fn scope(owner: &AssistantId, project: &ProjectId) -> String {
    format!("{}-{}-", owner.as_str(), project.as_str())
}

#[derive(PartialEq, Eq)]
pub(crate) struct Document {
    memory: PathBuf,
    filename: String,
    body: String,
}

impl Document {
    fn new(memory: &Path, owner: &AssistantId, project: &ProjectId, name: &str, body: String) -> Self {
        let key = crate::sha256::hex(name.as_bytes());
        let filename = format!("{}{key}.md", scope(owner, project));
        Self { memory: memory.into(), filename, body }
    }

    pub(crate) fn location(&self) -> io::Result<PathBuf> {
        let dir = folder(&self.memory)?;
        atomic_file::private_folder(&dir)?;
        if !crate::os_fs::is_own_private_folder(&fs::symlink_metadata(&dir)?) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(dir.join(&self.filename))
    }

    /// Recheck the whole projection even if the timestamp and length match.
    fn read(&self) -> io::Result<&str> {
        let bytes = private_bytes(&self.location()?, self.body.len() as u64)?;
        if bytes != self.body.as_bytes() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(&self.body)
    }

    /// The order, scope and row identities come from the authorized view.
    /// Even equal timestamps need distinct headings when an editor moves sections.
    pub(crate) fn projection(
        memory: &Path, owner: &AssistantId, project: &ProjectId, name: &str, rows: &[(usize, &Decision)],
    ) -> Option<Self> {
        if rows.iter().any(|(_, one)| &one.owner != owner || &one.project != project) {
            return None;
        }
        let mut doc = Self::new(memory, owner, project, name, topic_markdown(name, rows)?);
        let mut sections = doc.body.split("\n## ");
        let mut bound = sections.next()?.to_owned();
        for (_, one) in rows {
            let (date, block) = sections.next()?.split_once('\n')?;
            let identity = format!("{}:{}:{}:{}", doc.filename, one.id.as_str(), one.revision, crate::sha256::hex(one.text.as_bytes()));
            bound.push_str(&format!("\n## {date} <!-- {} -->\n{block}", crate::sha256::hex(identity.as_bytes())));
        }
        doc.body = bound;
        Some(doc)
    }

    /// Only literal replacements are candidates. No extra rows, paths, metadata,
    /// implicit normalization or partial import of a malformed document.
    pub(crate) fn inspect(&self) -> io::Result<Snapshot> {
        let bytes = private_bytes(&self.location()?, LIMIT)?;
        let fingerprint = crate::sha256::hex(&bytes);
        let edits = std::str::from_utf8(&bytes).ok().and_then(|text| self.changes(text));
        Ok(Snapshot { fingerprint, edits })
    }

    fn changes(&self, text: &str) -> Option<Vec<(usize, String)>> {
        let mut normalized = text.replace("\r\n", "\n");
        if !normalized.ends_with('\n') {
            normalized.push('\n');
        }
        let mut incoming = normalized.split("\n## ");
        let mut expected = self.body.split("\n## ");
        if incoming.next()? != expected.next()? {
            return None;
        }
        let mut edits = Vec::new();
        for (index, section) in expected.enumerate() {
            let (heading, old) = section.split_once("\n\n")?;
            let (label, literal) = incoming.next()?.split_once("\n\n")?;
            if label != heading {
                return None;
            }
            if literal == old {
                continue;
            }
            // Indentation can add four bytes per character. Bound the split
            // before allocating one entry per line in a hostile literal.
            if literal.len() > 5 * 8 * 1024 + 1 {
                return None;
            }
            let raw = literal.strip_suffix('\n')?.split('\n').map(|line| line.strip_prefix("    ")).collect::<Option<Vec<_>>>()?.join("\n");
            let words = super::words::clean(&raw).ok()?;
            if words != raw || !safe(&words) || !words.lines().all(safe) {
                return None;
            }
            edits.push((index, words));
        }
        (incoming.next().is_none() && !edits.is_empty()).then_some(edits)
    }

    pub(crate) fn verify(&self) -> io::Result<()> {
        self.read().map(|_| ())
    }

    /// Only read indented literals after matching the complete authorized
    /// projection. Headings and empty paragraphs cannot shift the chosen row.
    pub(crate) fn block(&self, index: usize) -> io::Result<String> {
        let data = self.read()?;
        let section = data.split("\n## ").nth(index + 1).ok_or(io::ErrorKind::InvalidData)?;
        let (_, literal) = section.split_once("\n\n").ok_or(io::ErrorKind::InvalidData)?;
        let words = literal.lines().map_while(|line| line.strip_prefix("    ")).collect::<Vec<_>>().join("\n");
        if words.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(words)
    }

    /// The caller holds the Memory turn. Move a conflict aside before
    /// publishing so a failed creation or concurrent save cannot erase it.
    pub(crate) fn open(&self, reset: Option<&Snapshot>) -> io::Result<()> {
        let path = self.location()?;
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound && reset.is_none() => {}
            Ok(_) if let Some(seen) = reset => {
                seen.verify(self)?;
                retire(&path, Some(&seen.fingerprint))?;
            }
            Ok(_) => {
                self.verify()?;
                return remember(&path, &self.body);
            }
            Err(error) => return Err(error),
        }
        if !atomic_file::write_new(&path, self.body.as_bytes(), atomic_file::PRIVATE)? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.verify()?;
        remember(&path, &self.body)
    }
}

#[derive(PartialEq, Eq)]
pub(crate) struct Snapshot {
    fingerprint: String,
    pub(crate) edits: Option<Vec<(usize, String)>>,
}

impl Snapshot {
    /// Called only inside Memory::change. The caller has rechecked access,
    /// membership and the exact book version. An error aborts the whole turn.
    pub(crate) fn apply(
        &self, doc: &Document, rows: &[Decision], book: &mut Book, at: &super::scope::Anchor, now: u64,
        stale: impl Fn() -> super::Fault,
    ) -> Result<(), super::Fault> {
        let edits = self.edits.as_ref().ok_or_else(&stale)?;
        if rows.iter().any(|row| &row.owner != at.assistant() || &row.project != at.project()
            || !row.is_accepted() || book.get(&row.id) != Some(row))
        {
            return Err(stale());
        }
        self.verify(doc).map_err(|_| stale())?;
        for (index, words) in edits {
            let one = rows.get(*index).ok_or_else(&stale)?;
            book.edit(at, &one.id, one.revision, words, now)?;
        }
        self.verify(doc).map_err(|_| stale())
    }

    fn verify(&self, doc: &Document) -> io::Result<()> {
        if doc.inspect()? != *self {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }
}

const LIMIT: u64 = 2 * super::file::READ_AT_MOST;

fn private_bytes(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let before = fs::symlink_metadata(path)?;
    if !before.is_file() || before.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        #[cfg(target_os = "macos")]
        options.custom_flags(crate::os_fs::O_NONBLOCK | 0x20000000); // O_NOFOLLOW_ANY
        #[cfg(not(target_os = "macos"))]
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    #[cfg(windows)]
    let expected = crate::os_query::file_identity(path).ok_or(io::ErrorKind::InvalidData)?;
    let file = options.open(path)?;
    let meta = file.metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 || meta.mode() & 0o077 != 0 || meta.uid() != crate::os_fs::effective_user() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    #[cfg(unix)]
    let same = crate::os_fs::file_identity(&before) == crate::os_fs::file_identity(&meta);
    #[cfg(windows)]
    let same = crate::os_query::held_identity(&file) == Some(expected) && crate::os_query::file_identity(path) == Some(expected);
    if !meta.is_file() || meta.len() != before.len() || !same {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::new();
    file.take(meta.len() + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != meta.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

// This receipt is only for distinguishing generated bytes from user edits
// during invalidation. It never authorizes a decision or supplies its identity.
fn remember(path: &Path, body: &str) -> io::Result<()> {
    let receipt = path.with_extension("base");
    let hash = crate::sha256::hex(body.as_bytes());
    if !atomic_file::write_new(&receipt, hash.as_bytes(), atomic_file::PRIVATE)?
        && private_bytes(&receipt, 64)? != hash.as_bytes()
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn retire(path: &Path, expected: Option<&str>) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let receipt = path.with_extension("base");
    let backup = atomic_file::fresh_private_folder(dir, "recovery")?;
    let saved = backup.join(path.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    if let Err(error) = crate::os_fs::rename_over(path, &saved) {
        let _ = fs::remove_dir(backup);
        return Err(error);
    }
    let hash = private_bytes(&saved, LIMIT).map(|data| crate::sha256::hex(&data));
    let unchanged = hash.as_ref().is_ok_and(|digest| private_bytes(&receipt, 64).is_ok_and(|base| base == digest.as_bytes()));
    if let Ok(meta) = fs::symlink_metadata(&receipt) && meta.is_file() {
        fs::remove_file(receipt)?;
    }
    if let Some(seen) = expected {
        if hash? != seen {
            return Err(io::ErrorKind::InvalidData.into());
        }
    } else if unchanged {
        fs::remove_file(saved)?;
        let _ = fs::remove_dir(backup);
    }
    Ok(())
}

// Drop the projection BEFORE replacing the book or index. A failed second
// write leaves the old authority intact and a missing, rebuildable document.
pub(crate) fn discard(memory: &Path, owner: &AssistantId, project: Option<&ProjectId>) -> io::Result<()> {
    if !memory.is_absolute() {
        return Ok(());
    }
    let dir = folder(memory)?;
    match fs::symlink_metadata(&dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Ok(meta) if crate::os_fs::is_own_private_folder(&meta) => {}
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    }
    let prefix = project.map_or_else(|| format!("{}-", owner.as_str()), |place| scope(owner, place));
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(tail) = name.strip_prefix(&prefix).and_then(|part| part.strip_suffix(".md")) else { continue };
        let digest = if project.is_some() {
            tail
        } else {
            let Some((place, key)) = tail.rsplit_once('-') else { continue };
            if ProjectId::parse(place).is_none() {
                continue;
            }
            key
        };
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        if entry.file_type()?.is_file() {
            retire(&entry.path(), None)?;
        }
    }
    Ok(())
}

use crate::assistant_memory::{book::Book, id::DecisionId};
use std::collections::{BTreeMap, BTreeSet};

/// Only revision keys live across a mutation. Delivery marks do not change
/// document text. Includes removals by clear, assistant deletion and cleanup.
pub(super) struct Versions(BTreeMap<DecisionId, (AssistantId, ProjectId, u64)>);

impl Versions {
    pub(super) fn of(book: &Book) -> Self {
        Self(book.all().iter().map(|one| (one.id.clone(), (one.owner.clone(), one.project.clone(), one.revision))).collect())
    }

    pub(super) fn invalidate(mut self, memory: &Path, book: &Book) -> io::Result<()> {
        let mut changed = BTreeSet::new();
        for one in book.all() {
            if let Some((owner, project, revision)) = self.0.remove(&one.id) {
                if revision != one.revision || owner != one.owner || project != one.project {
                    changed.insert((owner, project));
                }
            }
        }
        changed.extend(self.0.into_values().map(|(owner, project, _)| (owner, project)));
        for (owner, project) in changed {
            discard(memory, &owner, Some(&project))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_round_trip_conflict_recovery_and_scoped_erasure() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "markdown-roundtrip").unwrap();
        let memory = home.join("book");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let other = AssistantId::fresh(|id| id == &owner).unwrap();
        let here = ProjectId::of("desk", &home);
        let away = ProjectId::of("remote", &home);
        let topic = "../../CON: 🧩";
        let make = |who, place, words: &str| Document::new(&memory, who, place, topic,
            format!("# topic\n\n## date\n\n    {words}\n\n## date\n\n    ## detail\n    \n    [link](file:///path)\n"));
        let first = make(&owner, &here, "initial");
        let peer = make(&other, &here, "different");
        let remote = make(&owner, &away, "separate");
        for doc in [&first, &peer, &remote] {
            doc.open(None).unwrap();
            assert_eq!(doc.location().unwrap().parent().unwrap(), folder(&memory).unwrap());
            assert_eq!(doc.block(1).unwrap(), "## detail\n\n[link](file:///path)");
            assert!(doc.block(2).is_err());
        }
        let path = first.location().unwrap();
        let reopened = make(&owner, &here, "initial");
        assert_eq!(reopened.block(0).unwrap(), "initial");
        atomic_file::write(&path, first.body.replace("initial", "foreign").as_bytes(), atomic_file::PRIVATE).unwrap();
        assert!(first.verify().is_err());
        assert!(reopened.open(None).is_err());
        assert!(fs::read_to_string(&path).unwrap().contains("foreign"));
        reopened.open(Some(&reopened.inspect().unwrap())).unwrap();
        assert_eq!(reopened.block(0).unwrap(), "initial");
        discard(&memory, &owner, Some(&here)).unwrap();
        assert!(!path.exists());
        let next = make(&owner, &here, "revised");
        next.open(None).unwrap();
        assert!(first.verify().is_err());
        assert_eq!(next.block(0).unwrap(), "revised");
        assert_eq!(remote.block(0).unwrap(), "separate");
        discard(&memory, &owner, None).unwrap();
        assert!(!path.exists());
        assert!(!remote.location().unwrap().exists());
        assert_eq!(peer.block(0).unwrap(), "different");
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn only_complete_literal_replacements_survive_review_and_stale_retries() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-review").unwrap();
        let memory = home.join("book");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let place = ProjectId::of("desk", &home);
        let body = "# details\n\n## stamp alpha\n\n    floor\n\n## stamp beta\n\n    roof\n";
        let doc = Document::new(&memory, &owner, &place, "layout", body.into());
        doc.open(None).unwrap();
        let path = doc.location().unwrap();
        let write = |text: &str| atomic_file::write(&path, text.as_bytes(), atomic_file::PRIVATE).unwrap();
        let first = body.replace("floor", "deck").replace("roof", "vault");
        write(&first);
        let seen = doc.inspect().unwrap();
        assert_eq!(seen.edits.as_deref(), Some(&[(0, "deck".into()), (1, "vault".into())][..]));
        let later = first.replace("deck", "pier");
        write(&later);
        assert!(seen.verify(&doc).is_err());
        assert!(doc.open(Some(&seen)).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), later);
        for bad in [
            first.replace("alpha", "beta"), first.replace("    vault", "## unrelated"),
            first.replace("deck", "wrong\u{202e}"), first.replace("deck", &"x".repeat(9000)),
            first.replace("    vault", ""), format!("{first}\n## another\n\n    word\n"),
        ] {
            write(&bad);
            assert!(doc.inspect().unwrap().edits.is_none());
        }
        write(&later);
        let retry = doc.inspect().unwrap();
        doc.open(Some(&retry)).unwrap();
        doc.verify().unwrap();
        assert!(doc.open(Some(&retry)).is_err());
        let dir = folder(&memory).unwrap();
        let recovered = fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|entry| entry.path().is_dir())
            .any(|entry| fs::read_to_string(entry.path().join(&doc.filename)).ok().as_ref() == Some(&later));
        assert!(recovered);
        fs::remove_dir_all(home).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn linked_file_and_directory_cannot_redirect_a_reset() {
        use std::os::unix::fs::symlink;
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "markdown-link").unwrap();
        let memory = home.join("book");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let project = ProjectId::of("local", &home);
        let file = Document::new(&memory, &owner, &project, "item", "private".into());
        let path = file.location().unwrap();
        assert!(file.open(None).is_ok());
        fs::remove_file(&path).unwrap();
        atomic_file::write(&memory, b"private", atomic_file::PRIVATE).unwrap();
        symlink(&memory, &path).unwrap();
        assert!(file.inspect().is_err());
        assert!(file.open(None).is_err());
        fs::remove_file(path.with_extension("base")).unwrap();
        fs::remove_file(path).unwrap();
        let dir = folder(&memory).unwrap();
        fs::remove_dir(&dir).unwrap();
        symlink(&home, &dir).unwrap();
        assert!(file.open(None).is_err());
        assert!(discard(&memory, &owner, None).is_err());
        assert_eq!(fs::read(&memory).unwrap(), b"private");
        fs::remove_dir_all(home).unwrap();
    }
}

use super::record::Decision;
fn safe(text: &str) -> bool {
    crate::report::redact(text) == text && !crate::typeahead::looks_secret(text) && !crate::elicit::says_secret(text)
}

// Use literal blocks so a stored link, image or heading remains plain text.
// Source navigation stays inside the authorized Thread controls.
pub(crate) fn topic_markdown(name: &str, rows: &[(usize, &Decision)]) -> Option<String> {
    if rows.is_empty() || !safe(name) || rows.iter().any(|(_, one)| !one.is_accepted() || !one.text.lines().all(safe) || !safe(&one.text)) {
        return None;
    }
    let mut result = format!("# {}\n", name.replace('\\', "\\\\").replace('[', "\\[").replace('<', "\\<"));
    for (_, one) in rows {
        result.push_str(&format!("\n## {} UTC\n\n", crate::manager_notes::stamp(one.changed.max(one.made), 0)));
        for line in one.text.split('\n') {
            result.push_str("    ");
            result.push_str(line);
            result.push('\n');
        }
    }
    Some(result)
}

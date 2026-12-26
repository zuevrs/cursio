//! Markdown is a replaceable view of current decisions. Nothing reads a path
//! from Markdown or uses its contents to populate the decision book.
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
    Ok(parent.join("topic-documents"))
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
    pub(crate) fn new(memory: &Path, owner: &AssistantId, project: &ProjectId, name: &str, body: String) -> Self {
        let key = crate::sha256::hex(name.as_bytes());
        let filename = format!("{}{key}.md", scope(owner, project));
        Self { memory: memory.into(), filename, body }
    }

    fn path(&self) -> io::Result<PathBuf> {
        let dir = folder(&self.memory)?;
        atomic_file::private_folder(&dir)?;
        Ok(dir.join(&self.filename))
    }

    /// Check the entire file even when its size and timestamp didn't change.
    /// Never show a byte from a mismatched file, even in an error message.
    fn read(&self) -> io::Result<String> {
        let path = self.path()?;
        let meta = fs::symlink_metadata(&path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() != 1 || meta.mode() & 0o077 != 0 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
        if !meta.is_file() || meta.len() != self.body.len() as u64 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)?.take(meta.len() + 1).read_to_end(&mut bytes)?;
        if bytes != self.body.as_bytes() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        String::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData.into())
    }

    pub(crate) fn verify(&self) -> io::Result<()> {
        self.read().map(drop)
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

    /// Caller holds the Memory turn. Only an explicit reset replaces a
    /// conflicting file. A missing projection is rebuilt after undo or a crash.
    pub(crate) fn open(&self, reset: bool) -> io::Result<()> {
        let path = self.path()?;
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Ok(meta) if reset && meta.is_file() => {
                // Never follow a replacement link through atomic_file::write.
                fs::remove_file(&path)?;
            }
            Ok(_) => return self.verify(),
            Err(error) => return Err(error),
        }
        if !atomic_file::write_new(&path, self.body.as_bytes(), atomic_file::PRIVATE)? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.verify()
    }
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
        Ok(meta) if meta.is_dir() => atomic_file::private_folder(&dir)?,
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
        if !entry.file_type()?.is_dir() {
            fs::remove_file(entry.path())?;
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
            doc.open(false).unwrap();
            assert_eq!(doc.path().unwrap().parent().unwrap(), folder(&memory).unwrap());
            assert_eq!(doc.block(1).unwrap(), "## detail\n\n[link](file:///path)");
            assert!(doc.block(2).is_err());
        }
        let path = first.path().unwrap();
        let reopened = make(&owner, &here, "initial");
        assert_eq!(reopened.block(0).unwrap(), "initial");
        atomic_file::write(&path, first.body.replace("initial", "foreign").as_bytes(), atomic_file::PRIVATE).unwrap();
        assert!(first.verify().is_err());
        assert!(reopened.open(false).is_err());
        assert!(fs::read_to_string(&path).unwrap().contains("foreign"));
        reopened.open(true).unwrap();
        assert_eq!(reopened.block(0).unwrap(), "initial");
        discard(&memory, &owner, Some(&here)).unwrap();
        assert!(!path.exists());
        let next = make(&owner, &here, "revised");
        next.open(false).unwrap();
        assert!(first.verify().is_err());
        assert_eq!(next.block(0).unwrap(), "revised");
        assert_eq!(remote.block(0).unwrap(), "separate");
        discard(&memory, &owner, None).unwrap();
        assert!(!path.exists());
        assert!(!remote.path().unwrap().exists());
        assert_eq!(peer.block(0).unwrap(), "different");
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
        let path = file.path().unwrap();
        assert!(file.open(false).is_ok());
        fs::remove_file(&path).unwrap();
        atomic_file::write(&memory, b"private", atomic_file::PRIVATE).unwrap();
        symlink(&memory, &path).unwrap();
        assert!(file.open(true).is_err());
        fs::remove_file(path).unwrap();
        let dir = folder(&memory).unwrap();
        fs::remove_dir(&dir).unwrap();
        symlink(&home, &dir).unwrap();
        assert!(file.open(false).is_err());
        assert!(discard(&memory, &owner, None).is_err());
        assert_eq!(fs::read(&memory).unwrap(), b"private");
        fs::remove_dir_all(home).unwrap();
    }
}

use super::record::Decision;
// Use literal blocks so a stored link, image or heading remains plain text.
// Source navigation stays inside the authorized Thread controls.
pub(crate) fn topic_markdown(name: &str, rows: &[(usize, &Decision)]) -> Option<String> {
    let safe = |text: &str| crate::report::redact(text) == text && !crate::typeahead::looks_secret(text) && !crate::elicit::says_secret(text);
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

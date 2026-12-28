//! One assistant's private, single-document skills. Validate directory entries even on
//! case-insensitive volumes, where opening the requested spelling alone is ambiguous.

use super::catalog::Template;
use crate::assistants::{id::AssistantId, store::Store};
use crate::atomic_file::{self, PRIVATE};
use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

pub(super) const FILE: &str = "SKILL.md";

pub(super) fn invalid() -> Error {
    ErrorKind::InvalidData.into()
}

pub(super) fn slug(name: &str) -> Result<()> {
    let lower = name.to_ascii_lowercase();
    let reserved = matches!(lower.as_str(), "con" | "aux" | "prn" | "nul")
        || ["com", "lpt"].iter().any(|prefix| lower.strip_prefix(prefix).is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit()));
    if reserved || name.is_empty() || name.len() > 64 || name.starts_with('-') || name.ends_with('-')
        || name.contains("--") || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(ErrorKind::InvalidInput.into());
    }
    Ok(())
}

pub(super) fn metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn plain(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !meta.is_symlink()
}

pub(super) fn directory(path: &Path) -> Result<()> {
    match metadata(path)? {
        Some(meta) if plain(&meta) && meta.is_dir() => Ok(()),
        Some(_) => Err(invalid()),
        None => {
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            builder.create(path)
        }
    }
}

pub(super) fn document(path: &Path) -> Result<Option<String>> {
    match metadata(path)? {
        Some(meta) if plain(&meta) && meta.is_file() => fs::read_to_string(path).map(Some),
        Some(_) => Err(invalid()),
        None => Ok(None),
    }
}

pub(super) fn names(root: &Path) -> Result<Vec<String>> {
    fs::read_dir(root)?.map(|item| item?.file_name().into_string().map_err(|_| invalid())).collect()
}

pub(super) fn exact(root: &Path, name: &str) -> Result<bool> {
    let mut found = false;
    for entry in names(root)? {
        if entry.eq_ignore_ascii_case(name) {
            if entry != name {
                return Err(ErrorKind::AlreadyExists.into());
            }
            found = true;
        }
    }
    if !found && metadata(&root.join(name))?.is_some() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    Ok(found)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub slug: String,
    pub text: String,
    pub clipped: bool,
}

#[derive(Clone, Debug)]
pub struct Home {
    root: PathBuf,
}

impl Home {
    /// Pass the original home name on rename, as for the assistant's existing allowance.
    pub fn new(store: &Store, id: &AssistantId, name: &str) -> Self {
        Self { root: store.home_of(id, name).join("skills") }
    }

    pub(super) fn root(&self) -> Result<PathBuf> {
        let base = self.root.ancestors().nth(4).ok_or_else(invalid)?;
        if self.root.to_str().is_none() || self.root.components().any(|c| c == std::path::Component::ParentDir) {
            return Err(invalid());
        }
        fs::create_dir_all(base)?;
        directory(base)?;
        for path in self.root.ancestors().take(4).collect::<Vec<_>>().into_iter().rev() {
            directory(path)?;
        }
        self.root.canonicalize()
    }

    fn turn(&self) -> Result<crate::install::Held> {
        let turn = crate::install::hold(&self.root()?.join(FILE));
        if turn.gave_up() {
            return Err(ErrorKind::WouldBlock.into());
        }
        Ok(turn)
    }

    fn folder(&self, name: &str, create: bool) -> Result<PathBuf> {
        slug(name)?;
        let root = self.root()?;
        let path = root.join(name);
        if !exact(&root, name)? && !create {
            return Err(ErrorKind::NotFound.into());
        }
        directory(&path)?;
        if names(&path)?.iter().any(|s| s != FILE) {
            return Err(invalid());
        }
        Ok(path)
    }

    pub fn read(&self, name: &str) -> Result<String> {
        document(&self.folder(name, false)?.join(FILE))?.ok_or_else(|| ErrorKind::NotFound.into())
    }

    pub fn save(&self, name: &str, body: &str) -> Result<()> {
        slug(name)?;
        let _turn = self.turn()?;
        let file = self.folder(name, true)?.join(FILE);
        document(&file)?;
        atomic_file::write(&file, body.as_bytes(), PRIVATE)
    }

    pub fn remove(&self, name: &str) -> Result<()> {
        slug(name)?;
        let _turn = self.turn()?;
        let folder = self.folder(name, false)?;
        self.read(name)?;
        fs::remove_file(folder.join(FILE))?;
        fs::remove_dir(folder)
    }

    /// Retrying creation can finish an interrupted selection without replacing an edit.
    pub fn seed(&self, template: &Template, selected: &[&str]) -> Result<()> {
        if selected.iter().any(|name| !template.skills.iter().any(|s| s.slug == *name)) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let _turn = self.turn()?;
        for skill in template.skills.iter().filter(|s| selected.contains(&s.slug)) {
            let file = self.folder(skill.slug, true)?.join(FILE);
            let body = skill.markdown();
            if !atomic_file::write_new(&file, body.as_bytes(), PRIVATE)? && document(&file)?.as_ref() != Some(&body) {
                return Err(ErrorKind::AlreadyExists.into());
            }
        }
        Ok(())
    }

    pub fn list(&self, limit: usize) -> Result<Vec<Preview>> {
        let mut entries = names(&self.root()?)?;
        entries.sort_by_key(|s| s.to_ascii_lowercase());
        entries.into_iter().map(|slug| {
            let body = self.read(&slug)?;
            let excerpt = crate::graphemes::head(&body, limit);
            Ok(Preview { slug, text: excerpt.into(), clipped: excerpt.len() < body.len() })
        }).collect()
    }
}

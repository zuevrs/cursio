//! A manifest per assistant and destination, outside the agent's skills directory.
//! Only a recorded link with the original target, or a marked copy with exactly
//! the recorded contents, can be retired. Never recursively remove a directory.

use super::home::{Home, FILE, directory, document, exact, invalid, metadata, names, slug};
use crate::atomic_file::{self, PRIVATE};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Result};
use std::path::{Component, Path, PathBuf};

const MARK: &str = ".cursio-assistant-skill";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    PreferLink,
    Copy,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sync {
    pub linked: Vec<String>,
    pub copied: Vec<String>,
    pub removed: Vec<String>,
    pub conflicts: Vec<String>,
}

#[derive(Serialize, Deserialize)]
enum Entry {
    Link,
    Copy { marker: String, digest: String, backup: Option<String> },
}

#[derive(Default, Serialize, Deserialize)]
pub struct CopyManifest {
    entries: BTreeMap<String, Entry>,
}

fn hash(body: &str) -> String {
    Sha256::digest(body.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

impl CopyManifest {
    fn load(path: &Path) -> Result<Self> {
        let Some(text) = document(path)? else { return Ok(Self::default()) };
        let manifest: Self = serde_json::from_str(&text)?;
        let mut seen = BTreeSet::new();
        for name in manifest.entries.keys() {
            slug(name)?;
            if !seen.insert(name.to_ascii_lowercase()) {
                return Err(invalid());
            }
        }
        Ok(manifest)
    }

    fn save(&self, path: &Path) -> Result<()> {
        document(path)?;
        atomic_file::write(path, &serde_json::to_vec(self)?, PRIVATE)
    }

    // Persist the previous document before publishing the replacement. After an
    // interruption either version is valid. Anything else belongs to the user.
    fn publish(&mut self, path: &Path, folder: &Path, name: &str, marker: String, previous: Option<String>, body: &str) -> Result<()> {
        let digest = hash(body);
        let file = folder.join(FILE);
        self.entries.insert(name.into(), Entry::Copy { marker: marker.clone(), digest: digest.clone(), backup: previous.clone() });
        self.save(path)?;
        if previous.is_some() {
            atomic_file::write_checked(&file, body.as_bytes(), PRIVATE, |target| {
                // `write_checked` creates a temporary staging file inside `folder` before calling this guard.
                let only_owned = names(folder)?.iter().all(|s| s == MARK || s == FILE || atomic_file::is_piece_of(s, FILE));
                if target != file || !only_owned || document(&folder.join(MARK))?.as_deref() != Some(marker.as_str()) || document(&file)? != previous {
                    return Err(invalid());
                }
                Ok(())
            })?;
        } else if !atomic_file::write_new(&file, body.as_bytes(), PRIVATE)? {
            return Err(ErrorKind::AlreadyExists.into());
        }
        self.entries.insert(name.into(), Entry::Copy { marker, digest, backup: None });
        self.save(path)
    }
}

fn marked(folder: &Path, marker: &str) -> Result<bool> {
    let Some(meta) = metadata(folder)? else { return Ok(false) };
    if !meta.is_dir() || meta.is_symlink() {
        return Ok(false);
    }
    directory(folder)?;
    Ok(names(folder)?.iter().all(|s| s == MARK || s == FILE)
        && document(&folder.join(MARK))?.as_deref() == Some(marker))
}

fn destination(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || path.to_str().is_none() || path.components().any(|c| c == Component::ParentDir) {
        return Err(invalid());
    }
    if metadata(path)?.is_some() {
        directory(path)?;
        return path.canonicalize();
    }
    let parent = path.parent().ok_or_else(invalid)?;
    let leaf = path.file_name().ok_or_else(invalid)?;
    let base = if parent.exists() { parent.canonicalize()? } else { destination(parent)? };
    let target = base.join(leaf);
    directory(&target)?;
    target.canonicalize()
}

impl Home {
    /// Run off the UI thread, once per private agent folder. Copy also works
    /// for agents that skip links even when the OS permits creating them.
    pub fn sync(&self, agent: &Path, mode: Mode) -> Result<Sync> {
        let root = self.root()?;
        let source_turn = crate::install::hold(&root.join(FILE));
        let agent = destination(agent)?;
        if agent.starts_with(&root) || root.starts_with(&agent) {
            return Err(invalid());
        }
        let turn = crate::install::hold(&agent.join(FILE));
        if turn.gave_up() || source_turn.gave_up() {
            return Err(ErrorKind::WouldBlock.into());
        }
        let key = hash(agent.to_str().ok_or_else(invalid)?);
        let path = root.ancestors().nth(2).ok_or_else(invalid)?.join(format!(".skills-{key}.json"));
        let mut manifest = CopyManifest::load(&path)?;
        let wanted = self.list(0)?.into_iter().map(|s| s.slug).collect::<BTreeSet<_>>();
        let mut result = Sync::default();
        let all: BTreeSet<_> = manifest.entries.keys().chain(wanted.iter()).cloned().collect();
        for name in all {
            let folder = agent.join(&name);
            let source = root.join(&name);
            let keep = wanted.contains(&name);
            let exists = match exact(&agent, &name) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    result.conflicts.push(name);
                    continue;
                }
                other => other?,
            };
            if exists {
                match manifest.entries.get(&name) {
                    Some(Entry::Link) if fs::read_link(&folder).ok().as_ref() == Some(&source) => {
                        if keep && mode == Mode::PreferLink {
                            result.linked.push(name);
                            continue;
                        }
                        crate::os_fs::remove_link(&folder)?;
                    }
                    Some(Entry::Copy { marker, digest, backup }) if marked(&folder, marker)? => {
                        let file = folder.join(FILE);
                        let mut current = document(&file)?;
                        if current.is_none() && let Some(old) = backup {
                            if !atomic_file::write_new(&file, old.as_bytes(), PRIVATE)? {
                                return Err(invalid());
                            }
                            current = Some(old.clone());
                        }
                        if current.as_ref().is_some_and(|body| hash(body) != *digest && Some(body) != backup.as_ref()) {
                            result.conflicts.push(name);
                            continue;
                        }
                        if keep {
                            let body = self.read(&name)?;
                            if current.as_ref() != Some(&body) || backup.is_some() {
                                manifest.publish(&path, &folder, &name, marker.clone(), current, &body)?;
                            }
                            result.copied.push(name);
                            continue;
                        }
                        if current.is_some() {
                            fs::remove_file(file)?;
                        }
                        fs::remove_file(folder.join(MARK))?;
                        fs::remove_dir(&folder)?;
                    }
                    _ => {
                        result.conflicts.push(name);
                        continue;
                    }
                }
            }
            if manifest.entries.remove(&name).is_some() {
                manifest.save(&path)?;
                if !keep {
                    result.removed.push(name);
                    continue;
                }
            }
            if !keep {
                continue;
            }
            if mode == Mode::PreferLink && crate::os_fs::symlink(&source, &folder).is_ok() {
                manifest.entries.insert(name.clone(), Entry::Link);
                manifest.save(&path)?;
                result.linked.push(name);
            } else {
                let body = self.read(&name)?;
                let mut bytes = [0; 16];
                crate::os_fs::random_bytes(&mut bytes).ok_or(ErrorKind::Other)?;
                let marker = format!("{:032x}", u128::from_le_bytes(bytes));
                fs::create_dir(&folder)?;
                if !atomic_file::write_new(&folder.join(MARK), marker.as_bytes(), PRIVATE)? {
                    return Err(invalid());
                }
                manifest.publish(&path, &folder, &name, marker, None, &body)?;
                result.copied.push(name);
            }
        }
        Ok(result)
    }
}

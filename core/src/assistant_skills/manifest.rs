//! A manifest per assistant and destination, outside the agent's skills directory.
//! Only a recorded link with the original target, or a marked copy with exactly
//! the recorded contents, can be retired. Never recursively remove a directory.

use super::home::{Home, FILE, directory, document, exact, invalid, metadata, names, slug};
use crate::atomic_file::{self, PRIVATE};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::fs;
use std::io::{ErrorKind, Result};
use std::path::{Component, Path, PathBuf};

const MARK: &str = ".cursio-assistant-skill";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    pub failed: Vec<(String, ErrorKind)>,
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

// A home belongs to one Bot. Include the provider even when two providers
// read the same project directory. A completed install is never a cache hit.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Target {
    home: PathBuf,
    agent: PathBuf,
    provider: String,
    mode: Mode,
    version: Vec<(String, String)>,
}

type Flight = OnceLock<std::result::Result<Sync, ErrorKind>>;
static SYNCING: LazyLock<Mutex<HashMap<Target, Arc<Flight>>>> = LazyLock::new(Default::default);

impl Target {
    fn flight(&self) -> Arc<Flight> {
        SYNCING.lock().unwrap_or_else(|e| e.into_inner()).entry(self.clone()).or_default().clone()
    }

    fn join(&self, install: impl FnOnce() -> Result<Sync>) -> Result<Sync> {
        let flight = self.flight();
        let result = flight.get_or_init(|| install().map_err(|error| error.kind()));
        let mut active = SYNCING.lock().unwrap_or_else(|e| e.into_inner());
        if active.get(self).is_some_and(|current| Arc::ptr_eq(current, &flight)) {
            active.remove(self);
        }
        result.clone().map_err(Into::into)
    }
}

impl Home {
    fn version(&self) -> Result<Vec<(String, String)>> {
        Ok(self.list(usize::MAX)?.into_iter().map(|row| (row.slug, hash(&row.text))).collect())
    }

    /// Run off the UI thread, once per private agent folder. Copy also works
    /// for agents that skip links even when the OS permits creating them.
    pub fn sync(&self, agent: &Path, mode: Mode) -> Result<Sync> {
        self.sync_for(agent, "", mode)
    }

    pub(super) fn sync_for(&self, agent: &Path, provider: &str, mode: Mode) -> Result<Sync> {
        self.sync_with(agent, provider, mode, || {})
    }

    fn sync_with(&self, agent: &Path, provider: &str, mode: Mode, before_install: impl FnOnce()) -> Result<Sync> {
        let mut before_install = Some(before_install);
        let root = self.root()?;
        for _ in 0..3 {
            let target = Target {
                home: root.clone(), agent: agent.to_owned(), provider: provider.into(), mode, version: self.version()?,
            };
            let mut report = target.join(|| {
                if let Some(before) = before_install.take() { before(); }
                self.install(agent, mode)
            })?;
            // Also check a joined result. An editor can change either side
            // during installation, without participating in our locks.
            if self.version()? != target.version { continue }
            for (name, digest) in &target.version {
                if report.conflicts.contains(name) { continue }
                let folder = agent.join(name);
                let valid = if report.linked.contains(name) {
                    fs::read_link(&folder).ok() == Some(root.join(name))
                } else {
                    report.copied.contains(name) && fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir() && !m.is_symlink())
                        && document(&folder.join(FILE)).is_ok_and(|body| body.is_some_and(|body| hash(&body) == *digest))
                };
                if !valid {
                    report.copied.retain(|slug| slug != name);
                    report.linked.retain(|slug| slug != name);
                    report.conflicts.push(name.clone());
                }
            }
            if self.version()? == target.version { return Ok(report) }
        }
        Err(ErrorKind::WouldBlock.into())
    }

    fn install(&self, agent: &Path, mode: Mode) -> Result<Sync> {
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
                    Some(Entry::Copy { marker, digest, backup }) if marked(&folder, marker).unwrap_or(false) => {
                        let file = folder.join(FILE);
                        let Ok(mut current) = document(&file) else {
                            result.conflicts.push(name);
                            continue;
                        };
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn delayed_install_leaves_the_draft_editable_and_the_first_scan_sees_the_latest_text() {
        use crate::assistants::{id::AssistantId, store::Store};
        let base = crate::testkit::scratch::fresh("delayed-skills").canonicalize().unwrap();
        let store = Store::at(base.join("assistants.json"));
        let id = AssistantId::fresh(|_| false).unwrap();
        let home = Home::new(&store, &id, "Reader");
        for mode in [Mode::Copy, Mode::PreferLink] {
            let agent = base.join(format!("{mode:?}"));
            home.save("review", "first").unwrap();
            let (waiting, ready) = channel();
            let (release, held) = channel();
            let (started, scan) = channel();
            let mut draft = String::new();
            std::thread::scope(|scope| {
                let source = &home;
                scope.spawn(move || {
                    let report = source.sync_with(&agent, "provider", mode, || {
                        waiting.send(()).unwrap();
                        held.recv().unwrap();
                    }).unwrap();
                    assert!(report.conflicts.is_empty());
                    #[cfg(unix)]
                    if mode == Mode::PreferLink { assert_eq!(report.linked, ["review"]) }
                    // A provider that scans exactly once at startup.
                    started.send(fs::read_to_string(agent.join("review/SKILL.md")).unwrap()).unwrap();
                });
                ready.recv().unwrap();
                draft.push_str("keep this");
                home.save("review", "second").unwrap();
                assert!(scan.try_recv().is_err());
                release.send(()).unwrap();
                assert_eq!(scan.recv().unwrap(), "second");
            });
            assert_eq!(draft, "keep this");
        }
    }

    #[test]
    fn only_overlapping_installs_share_a_result_and_a_new_source_never_waits_for_the_old_one() {
        let key = Target {
            home: "bot".into(), agent: "project".into(), provider: "claude".into(),
            mode: Mode::Copy, version: vec![("review".into(), hash("before"))],
        };
        let (entered, waiting) = channel();
        let (release, held) = channel();
        std::thread::scope(|scope| {
            let first = scope.spawn(|| key.join(move || {
                entered.send(()).unwrap();
                held.recv().unwrap();
                Err(ErrorKind::PermissionDenied.into())
            }));
            waiting.recv().unwrap();
            let next = Target { version: vec![("review".into(), hash("after"))], ..key.clone() };
            next.join(|| Ok(Sync::default())).unwrap();
            let second = key.flight();
            release.send(()).unwrap();
            assert_eq!(first.join().unwrap().unwrap_err().kind(), ErrorKind::PermissionDenied);
            assert_eq!(second.get_or_init(|| panic!("duplicate install")), &Err(ErrorKind::PermissionDenied));
            key.join(|| Ok(Sync::default())).unwrap();
        });
    }
}

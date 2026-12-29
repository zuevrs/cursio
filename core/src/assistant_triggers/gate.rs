//! One state file per approved gate definition. Hold the trigger store's turn
//! across load and observe. The caller supplies the schedule's local day number.
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::{io, path::{Component, Path, PathBuf}};

pub const DAILY_LIMIT: u8 = 4;

/// Keep the private HEAD and index separate from the shared refs. A valid Git
/// backlink proves registration, never permission to run in another checkout.
pub(crate) struct Checkout {
    pub root: PathBuf,
    pub admin: PathBuf,
    pub common: PathBuf,
}

fn line(file: &Path) -> Option<String> {
    use std::io::Read;
    let meta = file.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 8192 { return None }
    let mut text = String::new();
    std::fs::File::open(file).ok()?.take(8193).read_to_string(&mut text).ok()?;
    if text.len() > 8192 { return None }
    if text.ends_with("\r\n") { text.truncate(text.len() - 2); }
    else if text.ends_with('\n') { text.pop(); }
    (!text.is_empty() && !text.chars().any(char::is_control)).then_some(text)
}

fn pointer(file: &Path, prefix: &str) -> Option<PathBuf> {
    let text = line(file)?;
    let value = text.strip_prefix(prefix)?;
    if value.is_empty() || value.trim() != value { return None }
    let path = Path::new(value);
    // Git writes leading parents in relative links (commondir is normally ../..).
    // Reject a climb after a named component, or above the volume root.
    let mut resolved = if path.is_absolute() { PathBuf::new() } else { file.parent()?.to_owned() };
    let mut may_climb = !path.is_absolute();
    for part in path.components() {
        match part {
            Component::ParentDir if may_climb => { if !resolved.pop() { return None } }
            Component::ParentDir => return None,
            Component::CurDir => {}
            Component::Normal(name) => {
                may_climb = false;
                resolved.push(name);
            }
            Component::RootDir | Component::Prefix(_) if path.is_absolute() => resolved.push(part),
            _ => return None,
        }
    }
    let real = crate::os_fs::canonical(&resolved).ok()?;
    (real == crate::os_fs::plain(&resolved)).then_some(real)
}

impl Checkout {
    /// Stop at the first marker, even when malformed. Never fall back to an outer repository.
    pub(crate) fn find(dir: &Path, grant: &Path) -> Option<Self> {
        for root in dir.ancestors().take_while(|path| path.starts_with(grant)) {
            let marker = root.join(".git");
            let meta = match marker.symlink_metadata() {
                Ok(meta) => meta,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(_) => return None,
            };
            if meta.is_dir() {
                if !marker.join("commondir").symlink_metadata().is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
                    return None
                }
                return Some(Self { root: root.to_owned(), common: marker.clone(), admin: marker });
            }
            let admin = pointer(&marker, "gitdir: ")?;
            if !admin.is_dir() || admin.parent()?.file_name()? != "worktrees"
                || pointer(&admin.join("gitdir"), "")? != marker { return None }
            let common = pointer(&admin.join("commondir"), "")?;
            if common != admin.parent()?.parent()? { return None }
            return Some(Self { root: root.to_owned(), admin, common });
        }
        None
    }

    pub(crate) fn linked_branch(&self) -> Option<String> {
        if self.admin == self.common { return None }
        let head = line(&self.admin.join("HEAD"))?;
        Some(head.strip_prefix("ref: refs/heads/")?.to_owned())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WatchGateKind {
    PrChecks(u64),
    BranchHead(String),
    Url(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GateState {
    pub(super) baseline: Option<String>,
    pub(super) day: i64,
    pub(super) wakes: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub enum GateDecision {
    BaselineStored,
    Unchanged,
    WakeDelta { old: String, new: String },
    RateLimited,
    ProbeErrorSilent,
}

fn preview(value: &str) -> String {
    crate::graphemes::head(value, 160).to_owned()
}

pub(super) fn load<T: Default + serde::de::DeserializeOwned>(file: &Path) -> io::Result<T> {
    match std::fs::read(file) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(error),
    }
}

pub(super) fn save(file: &Path, state: &impl Serialize) -> io::Result<()> {
    atomic_file::write(file, &serde_json::to_vec(state)?, atomic_file::PRIVATE)
}

impl GateState {
    pub fn load(file: &Path) -> io::Result<Self> {
        load(file)
    }

    pub fn baseline(&self) -> Option<String> {
        self.baseline.as_deref().map(preview)
    }

    pub fn remaining(&self, day: i64) -> u8 {
        if day > self.day { DAILY_LIMIT } else { DAILY_LIMIT.saturating_sub(self.wakes) }
    }

    /// Keep the last delivered value through a limit or a failed write. A
    /// transient change that reverted by tomorrow needs no catch-up wake.
    pub fn observe(&mut self, file: &Path, day: i64, sample: Option<String>) -> io::Result<GateDecision> {
        use GateDecision::*;
        let Some(value) = sample.filter(|s| !s.is_empty()) else { return Ok(ProbeErrorSilent) };
        let (decision, wakes) = match &self.baseline {
            None => (BaselineStored, 0),
            Some(old) if old == &value => return Ok(Unchanged),
            Some(_) if self.remaining(day) == 0 => return Ok(RateLimited),
            Some(old) => (WakeDelta { old: preview(old), new: preview(&value) }, DAILY_LIMIT - self.remaining(day) + 1),
        };
        let next = Self { baseline: Some(value), day: day.max(self.day), wakes };
        save(file, &next)?;
        *self = next;
        Ok(decision)
    }
}

#[cfg(test)]
mod tests {
    use super::{GateDecision::*, *};

    #[test]
    fn only_a_durable_change_spends_a_wake() {
        let dir = atomic_file::kit::folder("gate-budget");
        let file = dir.join("gate");
        let mut state = GateState::load(&file).unwrap();
        assert_eq!(state.observe(&file, 1, None).unwrap(), ProbeErrorSilent);
        assert!(!file.exists());
        assert_eq!(state.observe(&file, 1, Some("0".into())).unwrap(), BaselineStored);
        assert_eq!(state.observe(&file, 1, Some("0".into())).unwrap(), Unchanged);
        for n in 1..=4 {
            state = GateState::load(&file).unwrap();
            assert_eq!(state.observe(&file, 1, Some(n.to_string())).unwrap(),
                WakeDelta { old: (n - 1).to_string(), new: n.to_string() });
        }
        for day in [1, 0] {
            assert_eq!(state.observe(&file, day, Some("5".into())).unwrap(), RateLimited);
        }
        state = GateState::load(&file).unwrap();
        assert_eq!(state.remaining(1), 0);
        assert_eq!(state.observe(&file, 2, None).unwrap(), ProbeErrorSilent);
        assert_eq!(state.observe(&file, 2, Some("5".into())).unwrap(), WakeDelta { old: "4".into(), new: "5".into() });
        assert_eq!(state.remaining(2), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn full_values_are_compared_and_a_failed_save_cannot_consume_the_delta() {
        let dir = atomic_file::kit::folder("gate-preview");
        let file = dir.join("gate");
        let mut state = GateState::default();
        let prefix = "x".repeat(159);
        state.observe(&file, 1, Some(format!("{prefix}e\u{301}a"))).unwrap();
        assert_eq!(state.baseline(), Some(prefix.clone()));
        let value = Some(format!("{prefix}e\u{301}b"));
        assert!(state.observe(&file.join("bad"), 1, value.clone()).is_err());
        assert_eq!(state, GateState::load(&file).unwrap());
        assert!(matches!(state.observe(&file, 1, value).unwrap(), WakeDelta { .. }));
        atomic_file::write(&file, b"{", atomic_file::PRIVATE).unwrap();
        assert!(GateState::load(&file).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

//! One state file per approved gate definition. Hold the trigger store's turn
//! across load and observe. The caller supplies the schedule's local day number.
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

pub const DAILY_LIMIT: u8 = 4;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WatchGateKind {
    PrChecks(u64),
    BranchHead(String),
    Url(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateState {
    baseline: Option<String>,
    day: i64,
    wakes: u8,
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

//! Background observations belong to one assistant and one uninterrupted active period.
//! The switch may have changed without changing the schedule, task or memory store.
use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Activation<'a> {
    owner: &'a str,
    resumed: Option<Duration>,
}

impl<'a> Activation<'a> {
    pub(crate) fn read(owner: &'a str) -> Option<Self> {
        Self::read_in(&crate::assistant_availability::folder(), owner)
    }

    pub(crate) fn read_in(folder: &std::path::Path, owner: &'a str) -> Option<Self> {
        let resumed = crate::assistant_availability::activation(folder, owner).ok()?;
        Some(Self { owner, resumed })
    }

    pub(crate) fn holds(self, owner: &str) -> bool {
        self.owner == owner && Self::read(self.owner) == Some(self)
    }

    /// The clock has whole seconds. A tie cannot establish that the tick was later.
    pub(crate) fn after_resume(self, due: i64) -> bool {
        self.resumed.is_none_or(|stamp| u64::try_from(due).is_ok_and(|at| at > stamp.as_secs()))
    }

    /// A file baseline must also distinguish two resumes in the same second.
    pub(crate) fn baseline(self) -> Option<String> {
        self.resumed.map(|stamp| stamp.as_nanos().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_on_the_boundary_and_a_scan_from_an_earlier_resume_are_stale() {
        let first = Activation { owner: "west", resumed: Some(Duration::new(391, 8)) };
        let later = Activation { resumed: Some(Duration::new(391, 9)), ..first };
        assert_ne!(first.baseline(), later.baseline());
        assert!(!later.after_resume(i64::MIN));
        assert!(!later.after_resume(391));
        assert!(later.after_resume(392));
        assert!(!first.holds("east"));
    }
}

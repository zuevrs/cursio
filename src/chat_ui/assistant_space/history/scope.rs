#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    #[default]
    All,
    Threads,
    Unfinished,
    Errors,
}

impl Scope {
    pub(super) fn next(self) -> Self {
        match self {
            Self::All => Self::Threads,
            Self::Threads => Self::Unfinished,
            Self::Unfinished => Self::Errors,
            Self::Errors => Self::All,
        }
    }

    pub(super) fn accepts(self, done: bool, error: bool) -> bool {
        match self {
            Self::All => true,
            Self::Threads => false,
            Self::Unfinished => !done,
            Self::Errors => error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_includes_interruptions_and_can_narrow_to_failures() {
        let states = [(true, false), (false, true), (false, false)];
        let rows = |scope: Scope| states.iter().enumerate()
            .filter_map(|(at, &(done, error))| scope.accepts(done, error).then_some(at)).collect::<Vec<_>>();
        let threads = Scope::All.next();
        assert!(rows(threads).is_empty());
        let unfinished = threads.next();
        assert_eq!(rows(unfinished), [1, 2]);
        assert_eq!(rows(unfinished.next()), [1]);
        assert_eq!(rows(unfinished.next().next()), [0, 1, 2]);
    }
}

//! A result belongs to one opening, even when two projections have the
//! same path and body. Never treat a failed read as an empty proposal.
use std::io;
use std::rc::{Rc, Weak};

pub(crate) enum Action {
    Continue,
    Stop,
    Reload(io::ErrorKind),
}

pub(crate) struct Session<D, S> {
    source: Weak<D>,
    original: Option<S>,
}

impl<D, S: Eq> Session<D, S> {
    pub(crate) fn new(source: &Rc<D>) -> Self {
        Self { source: Rc::downgrade(source), original: None }
    }

    /// The worker sends one exact file/receipt pair. A comparison already
    /// has its own baseline. Otherwise bind the first sample to the document
    /// opened by the panel, including an editor replacement with equal bytes.
    pub(crate) fn observe(
        &mut self,
        active: Option<&Rc<D>>,
        reviewed: Option<&S>,
        reading: io::Result<S>,
        verify: impl FnOnce(&D) -> io::Result<()>,
    ) -> Action {
        let Some(source) = self.source.upgrade() else { return Action::Stop };
        if !active.is_some_and(|now| Rc::ptr_eq(&source, now)) {
            return Action::Stop;
        }
        let latest = match reading {
            Ok(latest) => latest,
            Err(error) => return Action::Reload(error.kind()),
        };
        if let Some(expected) = reviewed.or(self.original.as_ref()) {
            if expected != &latest {
                return Action::Reload(io::ErrorKind::InvalidData);
            }
        } else {
            if let Err(error) = verify(&source) {
                return Action::Reload(error.kind());
            }
            self.original = Some(latest);
        }
        Action::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delayed_failure_cannot_invalidate_another_opening_or_owner() {
        let source = Rc::new(("A", "north"));
        let mut session = Session::<_, usize>::new(&source);
        for other in [Rc::new(*source), Rc::new(("B", "north")), Rc::new(("A", "west"))] {
            let action = session.observe(Some(&other), None, Err(io::ErrorKind::NotFound.into()), |_| unreachable!());
            assert!(matches!(action, Action::Stop));
        }
        assert!(matches!(session.observe(None, None, Ok(9), |_| unreachable!()), Action::Stop));
    }

    #[test]
    fn first_sample_must_still_belong_to_the_open_file() {
        let source = Rc::new(());
        let mut session = Session::new(&source);
        let action = session.observe(Some(&source), None, Ok(4), |_| Err(io::ErrorKind::InvalidData.into()));
        assert!(matches!(action, Action::Reload(_)));
        assert!(session.original.is_none());
    }

    #[test]
    fn identity_content_and_receipt_each_invalidate_a_comparison() {
        let source = Rc::new(());
        let original = (5, "λ", Some(41));
        for next in [(6, "λ", Some(41)), (5, "β", Some(41)), (5, "λ", None)] {
            let mut session = Session::new(&source);
            for _ in 0..2 {
                let action = session.observe(Some(&source), Some(&original), Ok(original), |_| unreachable!());
                assert!(matches!(action, Action::Continue));
            }
            let action = session.observe(Some(&source), Some(&original), Ok(next), |_| unreachable!());
            assert!(matches!(action, Action::Reload(_)));
        }
    }

    #[test]
    fn missing_or_inaccessible_keeps_the_last_baseline() {
        let source = Rc::new(());
        let mut session = Session::new(&source);
        assert!(matches!(session.observe(Some(&source), None, Ok(9), |_| Ok(())), Action::Continue));
        for kind in [io::ErrorKind::NotFound, io::ErrorKind::PermissionDenied, io::ErrorKind::InvalidData] {
            let action = session.observe(Some(&source), None, Err(kind.into()), |_| unreachable!());
            assert!(matches!(action, Action::Reload(reason) if reason == kind));
        }
        assert!(matches!(session.observe(Some(&source), None, Ok(10), |_| unreachable!()), Action::Reload(_)));
    }
}

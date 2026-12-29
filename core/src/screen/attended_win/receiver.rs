//! A resolved pattern remains local to the selected node and its COM apartment.
//! Resolution can block. Validate after it and send at most once.

use super::backend::{Do, DoError};

pub(super) trait Receiver {
    type Invoke;
    type Edit;
    type Scroll;

    fn viewport(&self) -> Result<Self::Scroll, DoError>;
    fn scroll(&self, pattern: Self::Scroll, lines: i32) -> Result<(), DoError>;

    fn button(&self) -> Result<Self::Invoke, DoError>;
    fn edit(&self, text: &str) -> Result<Self::Edit, DoError>;
    fn invoke(&self, pattern: Self::Invoke) -> Result<(), DoError>;
    fn focus(&self) -> Result<(), DoError>;
    fn targeted(&self, _: &Do, _: impl FnOnce() -> bool) -> Result<(), DoError> { Err(DoError::Denied) }
    fn replace(&self, edit: Self::Edit) -> Result<(), DoError>;
}

/// Only a successful last check can consume the bound receiver. A provider
/// error is final even when another pattern is available on the same node.
pub(super) fn send<R: Receiver>(
    receiver: &R,
    what: &Do,
    check: impl FnOnce(Option<&R::Edit>, Option<&R::Scroll>) -> bool,
) -> Result<(), DoError> {
    match what {
        Do::Scroll(lines @ (-1 | 1)) => {
            let pattern = receiver.viewport()?;
            if !check(None, Some(&pattern)) {
                return Err(DoError::Changed);
            }
            receiver.scroll(pattern, *lines)
        }
        Do::Key(_) | Do::Toggle | Do::Select | Do::Expand | Do::Collapse => receiver.targeted(what, || check(None, None)),
        Do::Invoke => {
            let button = receiver.button()?;
            if !check(None, None) {
                return Err(DoError::Changed);
            }
            receiver.invoke(button)
        }
        Do::Focus => {
            if !check(None, None) {
                return Err(DoError::Changed);
            }
            receiver.focus()
        }
        Do::SetValue(text) => {
            let edit = receiver.edit(text)?;
            if !check(Some(&edit), None) {
                return Err(DoError::Changed);
            }
            receiver.replace(edit)
        }
        _ => Err(DoError::Denied),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct Provider {
        resolved: Cell<bool>,
        sent: RefCell<Vec<Do>>,
    }

    impl Receiver for Provider {
        type Invoke = ();
        type Edit = String;
        type Scroll = ();

        fn viewport(&self) -> Result<(), DoError> {
            self.resolved.set(true);
            Ok(())
        }

        fn scroll(&self, (): (), lines: i32) -> Result<(), DoError> {
            self.sent.borrow_mut().push(Do::Scroll(lines));
            Ok(())
        }

        fn button(&self) -> Result<(), DoError> {
            self.resolved.set(true);
            Ok(())
        }

        fn edit(&self, text: &str) -> Result<String, DoError> {
            self.resolved.set(true);
            Ok(text.into())
        }

        fn invoke(&self, (): ()) -> Result<(), DoError> {
            self.sent.borrow_mut().push(Do::Invoke);
            Err(DoError::Failed("ambiguous result".into()))
        }

        fn targeted(&self, what: &Do, check: impl FnOnce() -> bool) -> Result<(), DoError> {
            if !matches!(what, Do::Expand | Do::Collapse) { return Err(DoError::Denied) }
            if !check() { return Err(DoError::Changed) }
            self.sent.borrow_mut().push(what.clone());
            Ok(())
        }

        fn focus(&self) -> Result<(), DoError> {
            self.sent.borrow_mut().push(Do::Focus);
            Ok(())
        }

        fn replace(&self, text: String) -> Result<(), DoError> {
            self.sent.borrow_mut().push(Do::SetValue(text));
            Ok(())
        }
    }

    #[test]
    fn expansion_checks_before_dispatch_and_never_resends_on_lost_confirmation() {
        for action in [Do::Expand, Do::Collapse] {
            let node = Provider::default();
            assert_eq!(send(&node, &action, |_, _| false), Err(DoError::Changed));
            assert!(node.sent.borrow().is_empty());
            let result = super::super::outcome::verified(|| send(&node, &action, |_, _| true), || false);
            assert!(matches!(result, Err(DoError::Failed(_))));
            assert_eq!(*node.sent.borrow(), [action]);
        }
    }

    #[test]
    fn only_the_bound_pattern_runs_after_the_last_check_without_retry_or_focus_fallback() {
        let node = Provider::default();
        let write = Do::SetValue("π 🚀".into());
        for action in [Do::Invoke, write.clone(), Do::Scroll(-1), Do::Focus] {
            node.resolved.set(false);
            let result = send(&node, &action, |_, _| {
                assert_eq!(node.resolved.get(), action != Do::Focus);
                false
            });
            assert_eq!(result, Err(DoError::Changed));
        }
        assert_eq!(send(&node, &Do::Toggle, |_, _| true), Err(DoError::Denied));
        for lines in [0, i32::MIN, 2, -45, i32::MAX] {
            assert_eq!(send(&node, &Do::Scroll(lines), |_, _| panic!("invalid distance")), Err(DoError::Denied));
        }
        assert!(node.sent.borrow().is_empty());
        assert!(send(&node, &Do::Scroll(1), |edit, pattern| edit.is_none() && pattern.is_some()).is_ok());
        assert!(matches!(send(&node, &Do::Invoke, |_, _| true), Err(DoError::Failed(_))));
        assert!(send(&node, &Do::Focus, |_, _| true).is_ok());
        assert!(send(&node, &write, |bound, _| bound.is_some()).is_ok());
        assert_eq!(*node.sent.borrow(), [Do::Scroll(1), Do::Invoke, Do::Focus, write]);
    }
}

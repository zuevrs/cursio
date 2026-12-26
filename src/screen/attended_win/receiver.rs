//! A resolved pattern remains local to the selected node and its COM apartment.
//! Resolution can block. Validate after it and send at most once.

use super::backend::{Do, DoError};

pub(super) trait Receiver {
    type Invoke;
    type Edit;

    fn button(&self) -> Result<Self::Invoke, DoError>;
    fn edit(&self, text: &str) -> Result<Self::Edit, DoError>;
    fn invoke(&self, pattern: Self::Invoke) -> Result<(), DoError>;
    fn focus(&self) -> Result<(), DoError>;
    fn replace(&self, edit: Self::Edit) -> Result<(), DoError>;
}

/// Only a successful last check can consume the bound receiver. A provider
/// error is final even when another pattern is available on the same node.
pub(super) fn send<R: Receiver>(
    receiver: &R,
    what: &Do,
    check: impl FnOnce(Option<&R::Edit>) -> bool,
) -> Result<(), DoError> {
    match what {
        Do::Invoke => {
            let button = receiver.button()?;
            if !check(None) {
                return Err(DoError::Changed);
            }
            receiver.invoke(button)
        }
        Do::Focus => {
            if !check(None) {
                return Err(DoError::Changed);
            }
            receiver.focus()
        }
        Do::SetValue(text) => {
            let edit = receiver.edit(text)?;
            if !check(Some(&edit)) {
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
    fn only_the_bound_pattern_runs_after_the_last_check_without_retry_or_focus_fallback() {
        let node = Provider::default();
        let write = Do::SetValue("π 🚀".into());
        for action in [Do::Invoke, write.clone(), Do::Focus] {
            node.resolved.set(false);
            let result = send(&node, &action, |_| {
                assert_eq!(node.resolved.get(), action != Do::Focus);
                false
            });
            assert_eq!(result, Err(DoError::Changed));
        }
        assert_eq!(send(&node, &Do::Toggle, |_| true), Err(DoError::Denied));
        assert!(node.sent.borrow().is_empty());
        assert!(matches!(send(&node, &Do::Invoke, |_| true), Err(DoError::Failed(_))));
        assert!(send(&node, &Do::Focus, |_| true).is_ok());
        assert!(send(&node, &write, |bound| bound.is_some()).is_ok());
        assert_eq!(*node.sent.borrow(), [Do::Invoke, Do::Focus, write]);
    }
}

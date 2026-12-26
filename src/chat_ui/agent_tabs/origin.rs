/// A menu belongs to one terminal and one run. Two restored panes can have
/// identical session metadata, so keep the local terminal identity as well.
pub(crate) struct Origin<T> {
    opened: Option<(u64, T)>,
}

impl<T: Eq> Origin<T> {
    pub(crate) fn new(opened: Option<(u64, T)>) -> Self {
        Self { opened }
    }

    /// Consume a closing choice before emitting it. The window can deliver
    /// another Return before the parent has dismissed the menu.
    pub(crate) fn accept(&mut self, current: Option<(u64, T)>, closing: bool) -> bool {
        if self.opened.is_none() || self.opened != current {
            self.opened = None;
            return false;
        }
        if closing {
            self.opened = None;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_sessions_and_sibling_panes_cannot_take_a_late_choice() {
        let start = Some((1, ("a", "s", 0)));
        for other in [None, Some((2, ("a", "s", 0))), Some((1, ("b", "s", 0))),
            Some((1, ("a", "t", 0))), Some((1, ("a", "s", 1)))] {
            let mut menu = Origin::new(start);
            assert!(!menu.accept(other, false));
            assert!(!menu.accept(start, true));
            let mut reopened = Origin::new(other);
            assert_eq!(reopened.accept(other, true), other.is_some());
        }
    }

    #[test]
    fn browsing_can_repeat_but_switching_commits_once_per_opening() {
        let here = Some((7, "thread"));
        for _ in 0..3 {
            let mut menu = Origin::new(here);
            assert!(menu.accept(here, false));
            assert!(menu.accept(here, false));
            assert!(menu.accept(here, true));
            assert!(!menu.accept(here, true));
        }
        assert!(!Origin::<()>::new(None).accept(None, true));
    }
}

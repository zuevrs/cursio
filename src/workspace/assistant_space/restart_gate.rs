#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Route {
    Reload,
    Resume,
}

#[derive(PartialEq, Eq, Debug)]
pub(super) struct Review {
    pub(super) route: Route,
    pub(super) revision: u64,
    pub(super) scope: String,
    pub(super) policy: crate::workspace::assistant_toolbox::access::Policy,
}

pub(super) fn route(ended: bool, idle: bool, saved: &str, allowed: &str) -> Option<Route> {
    if !idle || saved.is_empty() || allowed.is_empty() || (saved == "none" && allowed != saved) {
        return None;
    }
    if ended {
        return Some(Route::Resume);
    }
    (saved == allowed && saved != "none").then_some(Route::Reload)
}

/// The approval covers one observed state. Consume it even on a failed
/// validation so that a late callback cannot retry on behalf of the user.
pub(super) struct Approval(std::cell::Cell<Option<Review>>);

impl Approval {
    pub(super) fn new(review: Review) -> Self {
        Self(std::cell::Cell::new(Some(review)))
    }

    pub(super) fn confirm(&self, current: Option<Review>) -> Option<Route> {
        let expected = self.0.take()?;
        (current.as_ref() == Some(&expected)).then_some(expected.route)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_replacement_can_apply_a_tighter_ceiling() {
        for scope in ["read", "panes", "all"] {
            assert_eq!(route(false, true, scope, scope), Some(Route::Reload));
            assert_eq!(route(false, true, scope, "none"), None);
            assert_eq!(route(true, true, scope, "none"), Some(Route::Resume));
            for ended in [true, false] {
                assert_eq!(route(ended, false, scope, scope), None);
            }
        }
        assert_eq!(route(false, true, "none", "none"), None);
        assert_eq!(route(false, true, "", ""), None);
        assert_eq!(route(true, true, "none", "read"), None);
        assert_eq!(route(true, true, "", "all"), None);
    }

    #[test]
    fn losing_access_or_changing_the_launch_invalidates_the_review_even_after_recovery() {
        let live = || Review { route: Route::Reload, revision: 17, scope: "read".into(), policy: Default::default() };
        for changed in [None, Some(Review { revision: 18, ..live() }), Some(Review { route: Route::Resume, ..live() }),
            Some(Review { scope: "none".into(), ..live() })] {
            let press = Approval::new(live());
            assert_eq!(press.confirm(changed), None);
            assert_eq!(press.confirm(Some(live())), None);
            let retry = Approval::new(live());
            assert_eq!(retry.confirm(Some(live())), Some(Route::Reload));
            assert_eq!(retry.confirm(Some(live())), None);
        }
    }
}

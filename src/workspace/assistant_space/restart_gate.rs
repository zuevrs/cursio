#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Route {
    Reload,
    Resume,
}

#[derive(PartialEq, Eq)]
pub(super) struct Review {
    pub(super) route: Route,
    pub(super) revision: u64,
    pub(super) scope: String,
    pub(super) launch: String,
    pub(super) policy: crate::workspace::assistant_toolbox::access::Policy,
}

// Reload reuses the running engine, so compare the scope before applying
// today's Project ceiling with the capped plan. Normalizing both under the
// current ceiling would hide revocations. ACP keeps legacy levels distinct.
pub(super) fn route(ended: bool, idle: bool, saved: &str, allowed: &str) -> Option<Route> {
    if !idle || saved.is_empty() || allowed.is_empty() {
        return None;
    }
    use crate::config::ChatTools;
    let original = crate::acp::restored_scope(saved, ChatTools::All);
    if original == "none" && allowed != "none" {
        return None;
    }
    if ended {
        // A plan may keep the original or be one of the parser's own
        // intersections. Never accept a different or invented entitlement.
        return (allowed == "none" || original == allowed
            || [ChatTools::Read, ChatTools::Panes].into_iter().any(|cap| crate::acp::restored_scope(saved, cap) == allowed))
            .then_some(Route::Resume);
    }
    (original == allowed && original != "none").then_some(Route::Reload)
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
        assert_eq!(route(true, true, "read", "all"), None);
        assert_eq!(route(true, true, "browser", "git"), None);
        assert_eq!(route(true, true, "browser", "read,browser"), Some(Route::Resume));
        assert_eq!(route(true, true, "", "all"), None);
    }

    #[test]
    fn the_scope_of_the_running_engine_is_compared_before_the_project_cap() {
        for (saved, effective) in [
            (" Git, browser,git ", "browser,git"), ("READ-ONLY,project", "read,git"), ("PANES", "panes"),
            ("panes,panes", "panes,panes"),
        ] {
            assert_eq!(route(false, true, saved, effective), Some(Route::Reload));
        }
        for (saved, clipped) in [
            ("read,browser,git", "read,browser"), ("panes", "panes,panes"), ("panes,panes", "panes"),
            ("unknown", "none"), ("off", "none"), ("panes,browser", "read,panes,browser"),
        ] {
            assert_eq!(route(false, true, saved, clipped), None);
        }
    }

    #[test]
    fn an_unreadable_policy_while_the_menu_is_open_requires_a_new_review() {
        use crate::workspace::assistant_toolbox::access::{self, Policy};
        let command = "cursio acp --name Relay --tools git,browser -- driver --tools none";
        let inspect = |policy: Result<Policy, ()>| {
            let mut launch = command.replace("--tools git,browser", "--resume held");
            crate::agents::cap_restored_tools(command, &mut launch, crate::config::ChatTools::All);
            let line = access::restrict_line(policy.clone(), launch)?;
            let saved = crate::agents::saved_tools_scope(command)?;
            let scope = crate::agents::saved_tools_scope(&line)?;
            let route = route(false, true, saved, scope)?;
            Some(Review { route, revision: 8, scope: scope.to_owned(), launch: line, policy: policy.ok()? })
        };
        let policy = Ok(Policy::default());
        let open = Approval::new(inspect(policy.clone()).unwrap());
        assert_eq!(open.confirm(inspect(Err(()))), None);
        assert_eq!(open.confirm(inspect(policy.clone())), None);
        let retry = Approval::new(inspect(policy.clone()).unwrap());
        assert_eq!(retry.confirm(inspect(policy)), Some(Route::Reload));
    }

    #[test]
    fn losing_access_or_changing_the_launch_invalidates_the_review_even_after_recovery() {
        let live = || Review {
            route: Route::Reload, revision: 17, scope: "read".into(), launch: "first".into(), policy: Default::default(),
        };
        for changed in [None, Some(Review { revision: 18, ..live() }), Some(Review { route: Route::Resume, ..live() }),
            Some(Review { launch: "second".into(), ..live() }), Some(Review { scope: "none".into(), ..live() })] {
            let press = Approval::new(live());
            assert_eq!(press.confirm(changed), None);
            assert_eq!(press.confirm(Some(live())), None);
            let retry = Approval::new(live());
            assert_eq!(retry.confirm(Some(live())), Some(Route::Reload));
            assert_eq!(retry.confirm(Some(live())), None);
        }
    }
}

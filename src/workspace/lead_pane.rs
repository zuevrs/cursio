//! Which pane of a tab speaks for it: what asks, then what failed, then what is done, then what works; of two alike an agent's, then the one in front. A pane that only finished and
//! was begun by a pane of the same tab that is still at work does not speak while that one works (`family::pulls_family`): the row of the tab keeps saying that it works until the end
//! of the helper is the tab's own. A helper that asks or failed speaks first, as it always did.

use super::*;

/// What the rule needs to know of one pane of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Candidate {
    pub(super) look: rail::Look,
    /// It is an agent's pane, not a shell.
    pub(super) agent: bool,
    /// It is the pane in front of its tab.
    pub(super) focused: bool,
    /// How the pane of this tab that began it stands, where the tab has one.
    pub(super) parent: Option<rail::Look>,
}

/// Where in `panes` the one that speaks for the tab is; of two that stand alike the first. None for a tab with no pane.
pub(super) fn speaker(panes: &[Candidate]) -> Option<usize> {
    let held_back = |pane: &Candidate| pane.parent.is_some_and(|parent| !crate::family::pulls_family(pane.look, parent));
    let first = |with_held_back: bool| {
        panes
            .iter()
            .enumerate()
            .filter(|(_, pane)| with_held_back || !held_back(pane))
            .min_by_key(|(_, pane)| (pane.look.urgency(), !pane.agent, !pane.focused))
            .map(|(at, _)| at)
    };
    first(false).or_else(|| first(true))
}

impl Workspace {
    /// The badge of the pane that speaks for a tab, of the badges of its panes (`speaker`): `is_agent` says whether a pane is an agent's, `focused` is the pane in front.
    pub(super) fn lead_badge<'a>(&self, badges: &'a [Badge], focused: PaneId, is_agent: impl Fn(PaneId) -> bool) -> Option<&'a Badge> {
        let candidates: Vec<Candidate> = badges
            .iter()
            .map(|badge| Candidate {
                look: badge.look,
                agent: is_agent(badge.pane),
                focused: badge.pane == focused,
                parent: self.session.parent_pane(badge.pane).and_then(|parent| badges.iter().find(|other| other.pane == parent)).map(|parent| parent.look),
            })
            .collect();
        speaker(&candidates).and_then(|at| badges.get(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rail::Look;

    fn pane(look: Look, agent: bool, focused: bool, parent: Option<Look>) -> Candidate {
        Candidate { look, agent, focused, parent }
    }

    #[test]
    fn a_tab_is_told_by_what_asks_then_what_failed_then_what_finished_then_what_works() {
        let all = [pane(Look::Working, true, false, None), pane(Look::Done, true, false, None), pane(Look::Error, true, false, None), pane(Look::Waiting, true, false, None)];
        assert_eq!(speaker(&all), Some(3));
        assert_eq!(speaker(&all[..3]), Some(2));
        assert_eq!(speaker(&all[..2]), Some(1));
        assert_eq!(speaker(&all[..1]), Some(0));
        assert_eq!(speaker(&[]), None);
    }

    #[test]
    fn of_two_alike_an_agent_speaks_before_a_shell_and_the_pane_in_front_before_the_rest() {
        let shell_and_agent = [pane(Look::Working, false, true, None), pane(Look::Working, true, false, None)];
        assert_eq!(speaker(&shell_and_agent), Some(1));
        let both_agents = [pane(Look::Working, true, false, None), pane(Look::Working, true, true, None)];
        assert_eq!(speaker(&both_agents), Some(1));
        let alike = [pane(Look::Working, true, false, None), pane(Look::Working, true, false, None)];
        assert_eq!(speaker(&alike), Some(0));
    }

    #[test]
    fn a_helper_that_finished_does_not_take_the_tab_from_the_parent_that_still_works() {
        let tab = [pane(Look::Working, true, true, None), pane(Look::Done, true, false, Some(Look::Working))];
        assert_eq!(speaker(&tab), Some(0), "the parent works, so the tab says it works");
        let after = [pane(Look::Done, true, true, None), pane(Look::Done, true, false, Some(Look::Done))];
        assert_eq!(speaker(&after), Some(0), "once the parent has finished too, the first of the two that stand alike speaks");
        let idle_parent = [pane(Look::Idle, true, true, None), pane(Look::Done, true, false, Some(Look::Idle))];
        assert_eq!(speaker(&idle_parent), Some(1), "a parent that does not work leaves the end of its helper as news");
    }

    #[test]
    fn a_helper_that_asks_or_failed_takes_the_tab_from_a_parent_that_works() {
        let asks = [pane(Look::Working, true, true, None), pane(Look::Waiting, true, false, Some(Look::Working))];
        assert_eq!(speaker(&asks), Some(1));
        let failed = [pane(Look::Working, true, true, None), pane(Look::Error, true, false, Some(Look::Working))];
        assert_eq!(speaker(&failed), Some(1));
    }
}

//! What a family cost (`build11_family_cost`), the rules with no window: an agent that does not tell is not counted and is never priced by
//! a guess; `at least` when one of the family does not tell; nothing at all, never `$0.00`, when none does or when there is no family; dollars
//! only; whole nanodollars, so that a `Bar` keeps its `Eq`; and the sum is of the agents that are open now.

use super::*;
use crate::chat::Cost as Said;

/// What an agent says its session cost, in dollars.
fn usd(amount: f64) -> Option<Said> {
    Some(Said { amount, currency: "USD".into() })
}

/// The family under the panes `heads`, as the window gives it: who began whom (`relations`, in whatever order the window's map has them),
/// and the panes that are agents with what each said (`agents`: a pane that is not here is a shell or a pane of something else).
fn family(heads: &[u32], relations: &[(u32, Option<u32>)], agents: &[(u32, &str, Option<Said>)]) -> Cost {
    cost_under(heads, relations, |pane| agents.iter().find(|agent| agent.0 == pane).map(|(_, name, said)| (name.to_string(), said.clone())))
}

/// A manager (pane 1) with three helpers (2, 3, 4) that it began, each told by name and by what it said.
fn manager_with_three(said: [Option<Said>; 4]) -> Cost {
    let [lead, build, review, test] = said;
    family(
        &[1],
        &[(1, None), (2, Some(1)), (3, Some(1)), (4, Some(1))],
        &[(1, "lead", lead), (2, "build", build), (3, "review", review), (4, "test", test)],
    )
}

#[test]
fn a_family_where_every_agent_tells_says_the_sum_and_nothing_else() {
    let cost = manager_with_three([usd(0.45), usd(0.31), usd(0.12), usd(0.32)]);
    assert_eq!(cost.words().as_deref(), Some("$1.20"));
    assert_eq!(cost.sum(), Some(1_200_000_000), "whole nanodollars: the sum of four whole numbers");
}

#[test]
fn an_agent_that_does_not_tell_is_not_counted_and_the_sum_says_at_least() {
    let cost = manager_with_three([usd(0.45), usd(0.09), None, None]);
    assert_eq!(cost.words().as_deref(), Some("at least $0.54"));
    // The ones that said nothing add exactly nothing: the sum is the sum of the others, not a guess at them.
    assert_eq!(cost.sum(), Some(540_000_000));
    let only_the_two = family(&[1], &[(1, None), (2, Some(1))], &[(1, "lead", usd(0.45)), (2, "build", usd(0.09))]);
    assert_eq!(only_the_two.sum(), cost.sum());
}

#[test]
fn a_family_where_no_one_tells_draws_nothing_and_never_says_zero_dollars() {
    let silent = manager_with_three([None, None, None, None]);
    assert_eq!((silent.words(), silent.tip()), (None, None), "nobody told: no line, not `$0.00`");
    // An agent that does not know its prices says `0`, and a cost that is not a number or is under zero is no cost: none of it is told.
    for amount in [0.0, -0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let odd = manager_with_three([usd(amount), usd(amount), usd(amount), usd(amount)]);
        assert_eq!(odd.words(), None, "{amount} is not a cost to add");
    }
    // One that says nothing among agents that say `0`: still nothing to draw.
    let mixed = manager_with_three([usd(0.0), None, usd(0.0), None]);
    assert_eq!(mixed.words(), None);
}

#[test]
fn a_manager_with_no_helpers_draws_nothing_its_own_cost_stays_on_its_card() {
    let alone = family(&[1], &[(1, None)], &[(1, "lead", usd(0.52))]);
    assert_eq!(alone.words(), None, "a manager that began nothing has no family");
    assert_eq!(alone.tip(), None);
    // A worker that is a shell and no agent does not make a family of agents: there is still one agent that could tell.
    let with_a_shell = family(&[1], &[(1, None), (2, Some(1))], &[(1, "lead", usd(0.52))]);
    assert_eq!(with_a_shell.words(), None);
    // A pane that is no agent at all is nothing to sum.
    let nothing = family(&[7], &[(7, None)], &[]);
    assert_eq!((nothing.words(), nothing.tip()), (None, None));
}

#[test]
fn panes_that_no_one_here_began_are_no_family_whatever_they_tell() {
    // Two Threads of one tab, neither began the other.
    let tab = family(&[1, 2], &[(1, None), (2, None)], &[(1, "left", usd(0.40)), (2, "right", usd(0.20))]);
    assert_eq!(tab.words(), None);
    // A helper whose manager is not under these heads is not in the sum of a tab that does not hold the manager.
    let orphan = family(&[2], &[(1, None), (2, Some(1))], &[(1, "lead", usd(0.40)), (2, "build", usd(0.20))]);
    assert_eq!(orphan.words(), None, "the head is the helper; the manager above it is not under it");
}

#[test]
fn an_amount_in_another_currency_is_not_told_and_is_never_added_to_dollars() {
    let euros = Some(Said { amount: 0.30, currency: "EUR".into() });
    let cost = manager_with_three([usd(0.45), euros.clone(), usd(0.12), None]);
    assert_eq!(cost.words().as_deref(), Some("at least $0.57"), "0.45 + 0.12 in dollars, and the euros are not in it");
    let tip = cost.tip().expect("a family that has a sum has a tip").1;
    assert!(tip.contains("build not told"), "the agent that said euros is `not told`: {tip}");
    // Every agent in euros: nothing to say in dollars.
    let all_euros = manager_with_three([euros.clone(), euros.clone(), euros.clone(), euros]);
    assert_eq!(all_euros.words(), None);
    // The code is an ISO code, and a person's tool may say it in lower case or with a blank; both are dollars.
    let loose = Some(Said { amount: 0.30, currency: " usd ".into() });
    assert_eq!(manager_with_three([usd(0.45), loose, None, None]).words().as_deref(), Some("at least $0.75"));
}

#[test]
fn closing_an_agent_takes_its_dollars_out_of_the_sum() {
    let relations = [(1, None), (2, Some(1)), (3, Some(1))];
    let agents = [(1, "lead", usd(0.45)), (2, "build", usd(0.31)), (3, "review", usd(0.12))];
    assert_eq!(family(&[1], &relations, &agents).words().as_deref(), Some("$0.88"));
    // The pane of `review` is closed: it is in no list the window gives, and a Thread's cost is gone with its pane.
    assert_eq!(family(&[1], &relations[..2], &agents[..2]).words().as_deref(), Some("$0.76"), "its 0.12 is out of the sum");
    // Closed too, the only helper is gone, and a manager with no helper draws nothing.
    assert_eq!(family(&[1], &relations[..1], &agents[..1]).words(), None);
    // One that did not tell closes: the line that said `at least` says the plain sum.
    let with_a_silent = [(1, "lead", usd(0.45)), (2, "build", usd(0.31)), (3, "review", None)];
    assert_eq!(family(&[1], &relations, &with_a_silent).words().as_deref(), Some("at least $0.76"));
    assert_eq!(family(&[1], &relations[..2], &with_a_silent[..2]).words().as_deref(), Some("$0.76"));
}

#[test]
fn the_tip_says_of_the_agents_open_now_and_lists_each_in_the_order_it_started() {
    // The panes are given in the order of a map that has none; the numbers say who began first.
    let relations = [(9, Some(1)), (1, None), (4, Some(1)), (6, Some(4))];
    let agents = [(9, "docs", usd(0.04)), (1, "lead", usd(0.45)), (4, "plan", usd(0.31)), (6, "test", None)];
    let (title, hint) = family(&[1], &relations, &agents).tip().expect("this family has a sum, so a tip");
    assert_eq!(title, "Of the agents open now");
    assert_eq!(hint, "lead $0.45 \u{b7} plan $0.31 \u{b7} test not told \u{b7} docs $0.04");
}

#[test]
fn a_pane_under_two_heads_counts_once_and_a_helper_of_a_helper_counts() {
    let relations = [(1, None), (4, Some(1)), (6, Some(4))];
    let agents = [(1, "lead", usd(0.10)), (4, "plan", usd(0.20)), (6, "test", usd(0.30))];
    // Pane 4 is under pane 1 and is a head itself: the family under both is the same three.
    assert_eq!(family(&[1, 4], &relations, &agents).sum(), Some(600_000_000));
    // The family under the helper is the helper and what it began: its own bar says that, and not the manager's.
    assert_eq!(family(&[4], &relations, &agents).sum(), Some(500_000_000));
}

#[test]
fn a_line_that_goes_round_ends_and_counts_each_pane_once() {
    let relations = [(1, Some(2)), (2, Some(1))];
    let agents = [(1, "one", usd(0.10)), (2, "two", usd(0.20))];
    assert_eq!(family(&[1], &relations, &agents).sum(), Some(300_000_000));
}

#[test]
fn money_is_whole_nanodollars_so_a_bar_keeps_its_eq_and_a_sum_has_no_float_in_it() {
    fn is_eq<T: Eq>() {}
    is_eq::<Bar>();
    // 0.1 and 0.2 as floats add to 0.30000000000000004; as nanodollars they are 300,000,000 and the same either way round.
    let one_way = family(&[1], &[(1, None), (2, Some(1))], &[(1, "a", usd(0.1)), (2, "b", usd(0.2))]);
    let other_way = family(&[1], &[(1, None), (2, Some(1))], &[(1, "a", usd(0.2)), (2, "b", usd(0.1))]);
    assert_eq!(one_way.sum(), Some(300_000_000));
    assert_eq!(one_way.words(), other_way.words());
    // A bar tells a different cost from another: what a bar says is part of what it is.
    let kids = vec![Kin { pane: 2, name: "b".into(), look: Look::Working, said: None, offers: None, how: None, mark: None, held: None }];
    let (a, b) = (Bar::new(kids.clone(), None).with_cost(one_way), Bar::new(kids, None));
    assert_ne!(a, b);
    assert_eq!(Bar::default().cost, Cost::default());
}

#[test]
fn less_than_a_cent_is_said_as_the_rail_says_it_and_a_huge_amount_does_not_overflow() {
    let small = family(&[1], &[(1, None), (2, Some(1))], &[(1, "a", usd(0.004)), (2, "b", usd(0.003))]);
    assert_eq!(small.words().as_deref(), Some("<$0.01"), "seven thousandths of a dollar");
    let three = manager_with_three([usd(0.004), usd(0.004), usd(0.004), None]);
    assert_eq!(three.words().as_deref(), Some("at least $0.01"), "twelve thousandths round to a cent");
    let huge = family(&[1], &[(1, None), (2, Some(1))], &[(1, "a", usd(1e30)), (2, "b", usd(1e30))]);
    assert_eq!(huge.sum(), Some(u64::MAX), "two amounts that do not fit add up to the most that does: no wrap round to a small sum");
    assert!(huge.words().is_some_and(|words| words.starts_with('$')), "no overflow, no panic: {:?}", huge.words());
}

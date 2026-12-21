//! The Board's view (`view_filter`): which cards stay under a choice of projects, Computers, agents and lanes, a family kept whole, what is counted of what is taken off, and the choice
//! that is still one once its values are gone. The cards are made up as the Board's layout is given them, so no window is opened.

use super::*;
use crate::activity::Stand;

fn tab(column: Column, stand: Stand) -> Placed {
    Placed { column, plain: column, stand, head: None, shell: false }
}

/// A card of `project` that `agent` names, on this Computer.
fn of(project: &str, agent: &str) -> Option<Facts> {
    Some(Facts { project: Some(project.to_string()), computer: None, agent: Some(agent.to_string()) })
}

fn chosen(projects: &[&str], agents: &[&str]) -> View {
    View { projects: projects.iter().map(|value| value.to_string()).collect(), agents: agents.iter().map(|value| value.to_string()).collect(), ..View::default() }
}

/// Which tabs stay, for tabs laid out as they are given.
fn stay(view: &View, facts: &[Option<Facts>], placed: &[Placed]) -> Vec<bool> {
    keeps(view, facts, &lay_out(placed))
}

/// Five cards in the three lanes: two projects, two agents.
fn five() -> (Vec<Placed>, Vec<Option<Facts>>) {
    let placed = vec![
        tab(Column::NeedsInput, Stand::NeedsYou),
        tab(Column::Working, Stand::Running),
        tab(Column::IdleDone, Stand::Done),
        tab(Column::ReviewReady, Stand::Done),
        tab(Column::Working, Stand::Running),
    ];
    let facts = vec![of("/w/app", "Claude"), of("/w/app", "Codex"), of("/w/docs", "Claude"), of("/w/docs", "Codex"), of("/w/infra", "Claude")];
    (placed, facts)
}

#[test]
fn with_nothing_chosen_every_card_stays_and_nothing_is_counted() {
    let (mut placed, facts) = five();
    assert_eq!(stay(&View::default(), &facts, &placed), [true; 5]);
    let whole = lay_out(&placed);
    let (laid, seen) = lay_out_under(&View::default(), &facts, &mut placed, lay_out);
    assert_eq!(laid, whole, "the Board lies as it did");
    assert_eq!((seen.hidden, seen.cards, seen.on()), (Hidden::default(), 5, false));
}

#[test]
fn a_choice_of_projects_keeps_the_cards_of_any_of_them_in_every_lane() {
    let (placed, facts) = five();
    assert_eq!(stay(&chosen(&["/w/app", "/w/infra"], &[]), &facts, &placed), [true, true, false, false, true]);
    assert_eq!(stay(&chosen(&["/w/docs"], &[]), &facts, &placed), [false, false, true, true, false], "the Done lane and its review cards are held to it too");
}

#[test]
fn choices_of_different_kinds_must_all_fit() {
    let (placed, facts) = five();
    assert_eq!(stay(&chosen(&["/w/app", "/w/docs"], &["Codex"]), &facts, &placed), [false, true, false, true, false]);
    let by_lane = View { lanes: vec![Lane::Working], ..chosen(&["/w/app", "/w/docs"], &["Codex"]) };
    assert_eq!(stay(&by_lane, &facts, &placed), [false, true, false, false, false], "and the lane it lies in is one more of them");
}

#[test]
fn a_card_that_has_no_value_of_a_kind_that_is_chosen_does_not_fit_it() {
    let placed = vec![tab(Column::Working, Stand::Running), tab(Column::Working, Stand::Running)];
    let facts = vec![of("/w/app", "Claude"), Some(Facts { project: Some("/w/app".into()), computer: None, agent: None })];
    assert_eq!(stay(&chosen(&[], &["Claude"]), &facts, &placed), [true, false]);
}

#[test]
fn a_family_is_kept_whole_when_any_of_its_cards_fits_and_taken_whole_when_none_does() {
    // 0 is a Manager of app and Claude, 1 is its helper in docs that Codex names, 2 is a card alone in docs.
    let placed = vec![tab(Column::Working, Stand::Running), Placed { head: Some(0), ..tab(Column::Working, Stand::Running) }, tab(Column::Working, Stand::Running)];
    let facts = vec![of("/w/app", "Claude"), of("/w/docs", "Codex"), of("/w/docs", "Claude")];
    assert_eq!(stay(&chosen(&[], &["Codex"]), &facts, &placed), [true, true, false], "the helper fits: the Manager that began it stays with it");
    assert_eq!(stay(&chosen(&["/w/app"], &[]), &facts, &placed), [true, true, false], "the Manager fits: its helper stays with it, in another project");
    assert_eq!(stay(&chosen(&["/w/infra"], &[]), &facts, &placed), [false, false, false]);
    assert_eq!(
        stay(&chosen(&["/w/app"], &["Codex"]), &facts, &placed),
        [false, false, false],
        "no one card of the family is in the project and named by the agent: a family is not kept for choices that two of its cards fit between them"
    );
    assert_eq!(stay(&chosen(&["/w/docs"], &["Codex"]), &facts, &placed), [true, true, false], "the helper fits both: the Manager stays with it");
}

#[test]
fn a_family_that_is_taken_off_leaves_no_helper_standing_under_a_head_that_is_not_there() {
    let mut placed = vec![tab(Column::Working, Stand::Running), Placed { head: Some(0), ..tab(Column::NeedsInput, Stand::NeedsYou) }, tab(Column::Working, Stand::Running)];
    let facts = vec![of("/w/app", "Claude"), of("/w/app", "Claude"), of("/w/docs", "Claude")];
    let (laid, seen) = lay_out_under(&chosen(&["/w/docs"], &[]), &facts, &mut placed, lay_out);
    assert_eq!(laid.cards(), 1, "the Manager and its helper are both off the Board");
    assert!(laid.shows(2) && !laid.shows(0) && !laid.shows(1));
    assert!(laid.kids.iter().all(Vec::is_empty) && laid.under.iter().all(Option::is_none), "no card stands under a card that is not there");
    assert_eq!(seen.hidden.cards, 2, "counted by tab, once each");
}

#[test]
fn the_lane_is_the_familys_and_a_family_that_asks_lies_in_the_first_whatever_its_manager_does() {
    // The Manager works and its helper asks: the family lies in the first lane, as the Board lays it.
    let placed = vec![tab(Column::Working, Stand::Running), Placed { head: Some(0), ..tab(Column::NeedsInput, Stand::NeedsYou) }, tab(Column::Working, Stand::Running)];
    let facts = vec![of("/w/app", "Claude"), of("/w/app", "Claude"), of("/w/app", "Claude")];
    let in_lane = |lane| stay(&View { lanes: vec![lane], ..View::default() }, &facts, &placed);
    assert_eq!(in_lane(Lane::Needs), [true, true, false], "the family stays whole in the lane that the helper's question put it in");
    assert_eq!(in_lane(Lane::Working), [false, false, true], "and it is not in the lane of its Manager's own work");
    assert_eq!(in_lane(Lane::Done), [false, false, false]);
}

#[test]
fn what_is_taken_off_is_counted_once_for_each_tab_and_says_how_many_of_them_ask_and_where_they_lay() {
    let mut placed = vec![
        tab(Column::Working, Stand::Running),
        Placed { head: Some(0), ..tab(Column::NeedsInput, Stand::NeedsYou) },
        Placed { head: Some(0), ..tab(Column::NeedsInput, Stand::NeedsYou) },
        tab(Column::Working, Stand::Running),
        tab(Column::IdleDone, Stand::Done),
    ];
    let facts = vec![of("/w/app", "Claude"), of("/w/app", "Codex"), of("/w/app", "Codex"), of("/w/docs", "Claude"), of("/w/docs", "Claude")];
    let (laid, seen) = lay_out_under(&chosen(&["/w/docs"], &[]), &facts, &mut placed, lay_out);
    assert_eq!(seen.cards, 5, "the Board has five cards, the ones that are off as well");
    assert_eq!(seen.hidden.cards, 3, "the Manager and its two helpers, each once");
    assert_eq!(seen.hidden.asking, 2, "two of them call for the person");
    assert_eq!(seen.hidden.questions, 2, "and both of them ask");
    assert_eq!(seen.hidden.by_lane, [3, 0, 0], "and the family lay in the first lane");
    assert_eq!(laid.cards(), 2);
    assert!(seen.on() && !seen.all_hidden());
}

#[test]
fn a_hidden_card_that_failed_or_ended_unseen_calls_for_the_person_but_asks_no_question() {
    // Five cards: in docs one asks, one failed, one ended while the person was away and one works; the choice of app takes the four of docs off.
    let mut placed = vec![
        tab(Column::NeedsInput, Stand::NeedsYou),
        tab(Column::NeedsInput, Stand::Failed),
        Placed { plain: Column::IdleDone, ..tab(Column::NeedsInput, Stand::Unread) },
        tab(Column::Working, Stand::Running),
        tab(Column::Working, Stand::Running),
    ];
    let facts = vec![of("/w/docs", "Claude"), of("/w/docs", "Claude"), of("/w/docs", "Codex"), of("/w/docs", "Claude"), of("/w/app", "Claude")];
    let (laid, seen) = lay_out_under(&chosen(&["/w/app"], &[]), &facts, &mut placed, lay_out);
    assert_eq!(laid.cards(), 1, "only the card of app is left");
    assert_eq!(seen.hidden.cards, 4);
    assert_eq!(seen.hidden.asking, 3, "the one that asks, the one that failed and the one that ended unseen call for the person: the header says so");
    assert_eq!(seen.hidden.questions, 1, "only the one that asks is a question that a step to the next question would have gone to");
    assert_eq!(seen.hidden.by_lane, [3, 1, 0]);
}

#[test]
fn a_view_that_takes_every_card_off_says_so_and_a_board_with_no_card_says_nothing_of_the_kind() {
    let (mut placed, facts) = five();
    let needs_in_docs = View { lanes: vec![Lane::Needs], projects: vec!["/w/docs".into()], ..View::default() };
    let (laid, seen) = lay_out_under(&needs_in_docs, &facts, &mut placed, lay_out);
    assert_eq!(laid.cards(), 0);
    assert!(seen.all_hidden(), "the Board is empty because of the view");
    assert_eq!(seen.hidden.by_lane, [1, 2, 2], "each lane knows how many of its cards are off");
    // A Board with no card at all is not under a view that took them: nothing is hidden and nothing is on.
    let (mut none, no_facts): (Vec<Placed>, Vec<Option<Facts>>) = (Vec::new(), Vec::new());
    let (laid, seen) = lay_out_under(&needs_in_docs, &no_facts, &mut none, lay_out);
    assert_eq!((laid.cards(), seen.hidden.cards, seen.all_hidden()), (0, 0, false));
}

#[test]
fn a_tab_that_has_no_card_stays_as_it_was_and_is_not_counted() {
    let mut placed = vec![Placed { shell: true, ..tab(Column::IdleDone, Stand::Draft) }, tab(Column::Working, Stand::Running), tab(Column::Working, Stand::Running)];
    let facts = vec![None, of("/w/app", "Claude"), of("/w/docs", "Claude")];
    let (laid, seen) = lay_out_under(&chosen(&["/w/docs"], &[]), &facts, &mut placed, lay_out);
    assert_eq!(laid.cards(), 1);
    assert_eq!((seen.cards, seen.hidden.cards), (2, 1), "only cards are counted, and the one that is taken off is one of them");
}

#[test]
fn a_choice_whose_values_are_gone_is_let_go_of_and_a_kind_with_none_left_asks_nothing() {
    let (mut placed, facts) = five();
    let (_, seen) = lay_out_under(&View::default(), &facts, &mut placed, lay_out);
    let known = seen.known;
    let view = chosen(&["/w/gone", "/w/app"], &["Gemini"]);
    assert_eq!(view.effective(&known), chosen(&["/w/app"], &[]), "the project that was closed and the agent that went away no longer hide anything");
    assert_eq!(view.gone(&known), [(Facet::Project, "/w/gone".to_string()), (Facet::Agent, "Gemini".to_string())], "and they are what a recall says it did not bring back");
    // A view of values that are all gone is no view: the Board is not shown empty for what is not there.
    let all_gone = chosen(&["/w/gone"], &[]);
    let (laid, seen) = lay_out_under(&all_gone, &facts, &mut placed, lay_out);
    assert_eq!((laid.cards(), seen.hidden.cards, seen.on()), (5, 0, false));
}

#[test]
fn a_computer_that_is_not_this_one_is_gone_for_a_board_that_has_one() {
    let (mut placed, mut facts) = five();
    for facts in facts.iter_mut().flatten() {
        facts.computer = Some("devbox".to_string());
    }
    let (_, seen) = lay_out_under(&View::default(), &facts, &mut placed, lay_out);
    let there = View { computers: vec!["devbox".into()], ..View::default() };
    assert_eq!(there.effective(&seen.known), there, "the Computer that the cards are of stays");
    let elsewhere = View { computers: vec!["laptop".into()], ..View::default() };
    assert!(elsewhere.effective(&seen.known).is_empty(), "another Computer's name is let go of, so that the Board is not emptied by it");
    assert_eq!(elsewhere.gone(&seen.known), [(Facet::Computer, "laptop".to_string())]);
}

/// Two Computers on one set of cards (a Board has the cards of one Computer, so this is the rule alone, with the cards made up): a choice of one keeps its cards and takes the other's and this Mac's off, what there
/// is to choose from counts the cards of each, a view that was kept with one of them comes back as it was, and a Computer that the cards do not name is let go of instead of emptying the Board.
#[test]
fn two_computers_on_one_set_of_cards_are_chosen_between_and_a_kept_choice_of_one_comes_back() {
    use super::super::view_sets::{Saved, recall};
    let (mut placed, mut facts) = five();
    for (at, host) in [(0, "devbox"), (1, "devbox"), (2, "laptop"), (3, "laptop")] {
        facts[at].as_mut().expect("a card of the five has its facts").computer = Some(host.to_string());
    }
    let computers = |names: &[&str]| View { computers: names.iter().map(|name| name.to_string()).collect(), ..View::default() };
    assert_eq!(stay(&computers(&["devbox"]), &facts, &placed), [true, true, false, false, false], "the Computer that is chosen: the other's cards and the card of this Mac (it names none) are off");
    assert_eq!(stay(&computers(&["devbox", "laptop"]), &facts, &placed), [true, true, true, true, false], "either of two");
    let (_, whole) = lay_out_under(&View::default(), &facts, &mut placed, lay_out);
    let known = whole.known;
    let counted: Vec<(&str, usize)> = known.computers.iter().map(|value| (value.name.as_str(), value.cards)).collect();
    assert_eq!(counted, [("devbox", 2), ("laptop", 2)], "each Computer is offered with its cards, and the card of this Mac counts for neither");
    assert!(known.offers_choice());
    // The cards that a choice takes off are marked in the cards it is given, so it is laid out over a set of its own.
    let (mut own, _) = five();
    let (laid, seen) = lay_out_under(&computers(&["laptop"]), &facts, &mut own, lay_out);
    assert_eq!((laid.cards(), seen.hidden.cards), (2, 3), "what the other Computer and this Mac have is counted as taken off");
    // A choice is let go of by the same press that made it, and the Board is whole again.
    assert!(computers(&["devbox"]).toggled(Facet::Computer, "devbox").is_empty());
    assert_eq!(stay(&computers(&["devbox"]).toggled(Facet::Computer, "devbox"), &facts, &placed), [true; 5]);
    // A view kept with one of them comes back as it was while both are on the Board, and is let go of, said, where only the other is.
    let kept = Saved::of("Devbox", &computers(&["devbox"]));
    let back = recall(&kept, &known);
    assert_eq!((back.view, back.gone), (computers(&["devbox"]), Vec::<String>::new()));
    for facts in facts.iter_mut().flatten() {
        facts.computer = Some("laptop".to_string());
    }
    let (_, alone) = lay_out_under(&View::default(), &facts, &mut placed, lay_out);
    let back = recall(&kept, &alone.known);
    assert_eq!((back.view.is_empty(), back.gone), (true, vec!["devbox".to_string()]), "the Board is not emptied by a Computer that is not on it, and it says so");
}

#[test]
fn what_there_is_to_choose_from_counts_each_card_once_and_tells_two_projects_of_one_name_apart() {
    let (mut placed, mut facts) = five();
    facts[4] = of("/other/app", "Claude");
    let (_, seen) = lay_out_under(&View::default(), &facts, &mut placed, lay_out);
    let known = seen.known;
    let projects: Vec<(&str, &str, usize)> = known.projects.iter().map(|value| (value.key.as_str(), value.name.as_str(), value.cards)).collect();
    assert_eq!(projects, [("/w/app", "w/app", 2), ("/w/docs", "docs", 2), ("/other/app", "other/app", 1)], "two projects called app are told apart by the folder over them");
    let agents: Vec<(&str, usize)> = known.agents.iter().map(|value| (value.name.as_str(), value.cards)).collect();
    assert_eq!(agents, [("Claude", 3), ("Codex", 2)], "a card has one agent, so the counts add up to the cards");
    assert_eq!(known.lanes, [1, 2, 2], "needs you, working, and the one lane that holds review and done");
    assert!(known.computers.is_empty(), "no card says a Computer: this window's own");
    assert!(known.offers_choice());
}

#[test]
fn a_board_with_one_value_of_every_kind_has_nothing_to_choose_between() {
    let mut placed = vec![tab(Column::Working, Stand::Running), tab(Column::Working, Stand::Running)];
    let facts = vec![of("/w/app", "Claude"), of("/w/app", "Claude")];
    let (_, seen) = lay_out_under(&View::default(), &facts, &mut placed, lay_out);
    assert!(!seen.known.offers_choice());
}

#[test]
fn a_value_is_chosen_and_let_go_of_by_the_same_press() {
    let view = View::default().toggled(Facet::Project, "/w/app").toggled(Facet::Agent, "Codex").toggled(Facet::Lane, "needs");
    assert_eq!(view.describe(), "project=/w/app agent=Codex lane=needs");
    assert_eq!(view.count(), 3);
    assert!(view.has(Facet::Project, "/w/app") && view.has(Facet::Lane, "needs") && !view.has(Facet::Lane, "working"));
    let back = view.toggled(Facet::Project, "/w/app").toggled(Facet::Agent, "Codex").toggled(Facet::Lane, "needs");
    assert!(back.is_empty() && back.describe() == "none");
    assert_eq!(View::default().toggled(Facet::Lane, "no such lane"), View::default(), "a word that is no lane's chooses nothing");
}

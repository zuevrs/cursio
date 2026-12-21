//! What the list of the Board's view offers (`view_menu`): which kinds of choice it lists for what the Board has, which rows the keys can be on, and what the header says of what the view takes
//! off. Nothing here is a window; the window's keys and header are in `view_window_tests`.

use super::super::view_filter::Value;
use super::*;

fn value(key: &str, cards: usize) -> Value {
    Value { key: key.to_string(), name: key.to_string(), cards }
}

fn known(projects: &[&str], agents: &[&str]) -> Known {
    Known {
        projects: projects.iter().map(|key| value(key, 1)).collect(),
        agents: agents.iter().map(|key| value(key, 1)).collect(),
        lanes: [1, 2, 3],
        ..Known::default()
    }
}

/// The kinds of choice that the rows list, in the order of the list.
fn kinds(rows: &[Row]) -> Vec<Facet> {
    let mut kinds: Vec<Facet> = Vec::new();
    for row in rows {
        if let Row::Pick { facet, .. } = row
            && !kinds.contains(facet)
        {
            kinds.push(*facet);
        }
    }
    kinds
}

fn headings(rows: &[Row]) -> usize {
    rows.iter().filter(|row| matches!(row, Row::Head(_))).count()
}

#[test]
fn a_kind_of_choice_with_one_value_that_is_not_chosen_has_nothing_to_choose_and_is_left_out() {
    let on_board = known(&["/w/app"], &["Claude", "Codex"]);
    assert_eq!(kinds(&rows(&on_board, &View::default(), &[])), [Facet::Agent, Facet::Lane], "one project has no list; a Board has no other Computer than its own");
    let chosen = View { projects: vec!["/w/app".into()], ..View::default() };
    assert_eq!(kinds(&rows(&on_board, &chosen, &[])), [Facet::Project, Facet::Agent, Facet::Lane], "a value that is chosen stays on offer, so that it can be let go of");
}

#[test]
fn the_three_lanes_are_always_listed_with_how_many_cards_each_holds() {
    let listed = rows(&known(&["/w/app", "/w/docs"], &[]), &View::default(), &[]);
    let lanes: Vec<(String, usize, bool)> = listed
        .iter()
        .filter_map(|row| match row {
            Row::Pick { facet: Facet::Lane, name, cards, on, .. } => Some((name.clone(), *cards, *on)),
            _ => None,
        })
        .collect();
    let expected: Vec<(String, usize, bool)> = Lane::ALL.iter().map(|lane| (lane.label().to_string(), [1, 2, 3][lane.index()], false)).collect();
    assert_eq!(lanes, expected, "each lane, by the name its head has, with its cards");
}

#[test]
fn keeping_and_clearing_are_offered_only_while_something_is_chosen_and_the_kept_views_stand_between() {
    let kept = [Saved::of("Review", &View { agents: vec!["Codex".into()], ..View::default() })];
    let on_board = known(&["/w/a", "/w/b"], &[]);
    let none = rows(&on_board, &View::default(), &kept);
    assert!(!none.contains(&Row::Keep) && !none.contains(&Row::Clear), "nothing to keep or to clear");
    let view = Row::Kept { at: 0, name: "Review".into(), count: 1 };
    assert!(none.contains(&view), "a view that is kept is listed whatever stands");
    let some = rows(&on_board, &View { projects: vec!["/w/a".into()], ..View::default() }, &kept);
    assert_eq!(&some[some.len() - 2..], [Row::Keep, Row::Clear], "the two actions end the list, in this order");
    let at = |what: &Row| some.iter().position(|row| row == what).unwrap();
    assert!(at(&view) < at(&Row::Keep), "the kept views come before the actions");
}

#[test]
fn a_heading_is_not_a_row_the_keys_can_be_on() {
    let listed = rows(&known(&["/w/a", "/w/b"], &["Claude", "Codex"]), &View::default(), &[]);
    let places = stops(&listed);
    assert!(places.iter().all(|&at| !matches!(listed[at], Row::Head(_))));
    assert_eq!(places.len(), listed.len() - headings(&listed));
}

#[test]
fn a_value_that_is_chosen_is_marked_on_in_its_row() {
    let view = View { agents: vec!["Codex".into()], lanes: vec![Lane::Working], ..View::default() };
    let listed = rows(&known(&["/w/a", "/w/b"], &["Claude", "Codex"]), &view, &[]);
    let on: Vec<(Facet, String)> = listed.iter().filter_map(|row| if let Row::Pick { facet, key, on: true, .. } = row { Some((*facet, key.clone())) } else { None }).collect();
    assert_eq!(on, [(Facet::Agent, "Codex".to_string()), (Facet::Lane, Lane::Working.key().to_string())]);
}

#[test]
fn the_header_says_how_many_cards_are_hidden_and_how_many_of_them_call_for_the_person() {
    let (cards, asking) = hidden_words(&Hidden { cards: 3, asking: 1, questions: 1, by_lane: [1, 2, 0] });
    assert!(cards.contains('3') && asking.contains('1'), "{cards} / {asking}");
    let (cards, asking) = hidden_words(&Hidden { cards: 4, asking: 2, questions: 1, by_lane: [2, 2, 0] });
    assert!(cards.contains('4') && asking.contains('2'), "{cards} / {asking}: the header counts what calls for the person, not only the questions");
    let (cards, asking) = hidden_words(&Hidden { cards: 2, asking: 0, questions: 0, by_lane: [0, 1, 1] });
    assert!(!cards.is_empty() && asking.is_empty(), "nothing asks: only the count");
    assert_eq!(hidden_words(&Hidden::default()), (String::new(), String::new()), "a view that takes nothing off says nothing");
}

//! The tree of the one search as a list: which rows it has with nothing typed and with words typed, where the lines of each row run, and what Left and Right do. Nothing here needs a window.

use super::tree::{Fold, Folds, Node, Place, Planned, Step, Treed, forest, left, plan, right};

/// The window's things in the order of a tree: a project `A` with a tab `B` (two panes `C`, `D`) and a tab `E`, then a loose tab `F`.
fn window() -> Vec<Node> {
    let rows: [(&str, Option<usize>); 6] = [("A", None), ("B", Some(0)), ("C", Some(1)), ("D", Some(1)), ("E", Some(0)), ("F", None)];
    rows.iter().map(|(key, parent)| Node { key: key.to_string(), parent: *parent, found: true }).collect()
}

fn keys(rows: &[Planned], nodes: &[Node]) -> Vec<String> {
    rows.iter().map(|row| nodes[row.node].key.clone()).collect()
}

fn place<'a>(rows: &'a [Planned], nodes: &[Node], key: &str) -> &'a Place {
    &rows.iter().find(|row| nodes[row.node].key == key).unwrap_or_else(|| panic!("{key} is not listed")).place
}

#[test]
fn a_page_lists_its_things_in_the_order_of_a_tree() {
    // The tabs of a project stand together where its first tab was listed; what hangs from nothing the page has stands at the top.
    let items: Vec<(String, Option<String>)> = [("tab1", Some("p")), ("loose", None), ("tab2", Some("p")), ("pane1", Some("tab2")), ("p", None), ("orphan", Some("gone"))]
        .iter()
        .map(|(key, parent)| (key.to_string(), parent.map(str::to_string)))
        .collect();
    let order = forest(&items);
    let named: Vec<(&str, Option<&str>)> = order.iter().map(|(at, parent)| (items[*at].0.as_str(), parent.map(|parent| items[order[parent].0].0.as_str()))).collect();
    assert_eq!(
        named,
        [("p", None), ("tab1", Some("p")), ("tab2", Some("p")), ("pane1", Some("tab2")), ("loose", None), ("orphan", None)],
        "the project stands where its first tab was listed, ahead of the loose tab that came after that tab"
    );
}

#[test]
fn a_thing_that_hangs_from_itself_or_from_what_hangs_from_it_stands_at_the_top() {
    let items: Vec<(String, Option<String>)> = [("a", Some("b")), ("b", Some("a")), ("c", Some("c"))].iter().map(|(key, parent)| (key.to_string(), parent.map(str::to_string))).collect();
    let order = forest(&items);
    assert_eq!(order.len(), 3, "every thing is listed once");
    assert!(order.iter().any(|(_, parent)| parent.is_none()), "a ring is cut somewhere");
    let c = order.iter().find(|(at, _)| items[*at].0 == "c").expect("c is listed");
    assert_eq!(c.1, None, "a thing that hangs from itself is at the top");
}

#[test]
fn nothing_typed_lists_every_thing_that_is_not_under_a_folded_one() {
    let nodes = window();
    let open = plan(&nodes, false, &Folds::new(3));
    assert_eq!(keys(&open, &nodes), ["A", "B", "C", "D", "E", "F"]);
    // The projects open and the tabs folded: the panes are out of the list and their tab says so.
    let folded = plan(&nodes, false, &Folds::new(1));
    assert_eq!(keys(&folded, &nodes), ["A", "B", "E", "F"]);
    assert_eq!(place(&folded, &nodes, "A").fold, Fold::Open);
    assert_eq!(place(&folded, &nodes, "B").fold, Fold::Folded);
    assert_eq!(place(&folded, &nodes, "E").fold, Fold::Leaf, "a tab of one pane has nothing to unfold");
    assert_eq!(place(&folded, &nodes, "F").fold, Fold::Leaf);
}

#[test]
fn a_fold_a_person_turned_is_kept_by_the_key() {
    let nodes = window();
    let mut folds = Folds::new(1);
    assert!(folds.is_folded("B", 1) && !folds.is_folded("A", 0), "a tab begins folded and a project open");
    folds.set("B", 1, false);
    folds.set("A", 0, true);
    assert_eq!(keys(&plan(&nodes, false, &folds), &nodes), ["A", "F"], "the project is folded over its tabs");
    folds.set("A", 0, false);
    assert_eq!(keys(&plan(&nodes, false, &folds), &nodes), ["A", "B", "C", "D", "E", "F"], "and the tab that was unfolded shows its panes");
    // Saying what it already is changes nothing.
    folds.set("B", 1, false);
    folds.set("B", 1, false);
    assert!(!folds.is_folded("B", 1));
}

#[test]
fn the_lines_of_a_row_say_which_levels_go_on_through_it_and_whether_it_has_a_sibling_after_it() {
    let nodes = window();
    let rows = plan(&nodes, false, &Folds::new(3));
    let line = |key: &str| {
        let place = place(&rows, &nodes, key);
        (place.depth, place.continuing.clone(), place.has_next)
    };
    assert_eq!(line("A"), (0, vec![], true), "a project is at the top; the loose tab after it is its sibling");
    assert_eq!(line("B"), (1, vec![], true), "its tab has another tab after it");
    assert_eq!(line("C"), (2, vec![true], true), "the line of the project goes on through the panes of the tab that has a tab after it");
    assert_eq!(line("D"), (2, vec![true], false), "the last pane ends the line of its tab");
    assert_eq!(line("E"), (1, vec![], false), "the last tab ends the line of its project");
    assert_eq!(line("F"), (0, vec![], false));
}

#[test]
fn the_line_of_a_level_ends_at_its_last_listed_row() {
    // Typing finds `D` alone: the project and the tab are listed for it, and the tab that comes after it in the window is not, so the tab is the last row of its project and the line of the
    // project has nothing to go on to through the pane.
    let mut nodes = window();
    nodes.iter_mut().for_each(|node| node.found = node.key == "D");
    let typed = plan(&nodes, true, &Folds::new(3));
    assert_eq!(keys(&typed, &nodes), ["A", "B", "D"]);
    assert!(!place(&typed, &nodes, "B").has_next, "the tab after it was not found, so it is the last of its project");
    assert_eq!(place(&typed, &nodes, "D").continuing, vec![false], "and the line of the project does not go on through the pane");
    // Found as well, the tab keeps the line going.
    nodes.iter_mut().for_each(|node| node.found = node.key == "D" || node.key == "E");
    let both = plan(&nodes, true, &Folds::new(3));
    assert_eq!(keys(&both, &nodes), ["A", "B", "D", "E"]);
    assert!(place(&both, &nodes, "B").has_next);
    assert_eq!(place(&both, &nodes, "D").continuing, vec![true]);
}

#[test]
fn words_typed_list_what_was_found_with_what_it_hangs_from_and_never_hide_a_match() {
    let mut nodes = window();
    nodes.iter_mut().for_each(|node| node.found = node.key == "D");
    // Even where the tab and the project are folded the match is there.
    let mut folds = Folds::new(0);
    folds.set("A", 0, true);
    let rows = plan(&nodes, true, &folds);
    assert_eq!(keys(&rows, &nodes), ["A", "B", "D"], "the match, and the tab and the project it hangs from");
    assert!(place(&rows, &nodes, "A").context && place(&rows, &nodes, "B").context, "those two are listed for the match, not found themselves");
    assert!(!place(&rows, &nodes, "D").context);
    assert_eq!(place(&rows, &nodes, "D").depth, 2);
    assert_eq!(place(&rows, &nodes, "A").fold, Fold::Open, "the one that holds a match is open, whatever it was");
    assert_eq!(place(&rows, &nodes, "D").fold, Fold::Leaf);
}

#[test]
fn a_thing_that_was_found_does_not_bring_what_hangs_from_it_unless_that_was_found_too() {
    let mut nodes = window();
    nodes.iter_mut().for_each(|node| node.found = node.key == "A" || node.key == "E");
    let rows = plan(&nodes, true, &Folds::new(3));
    assert_eq!(keys(&rows, &nodes), ["A", "E"]);
    assert!(!place(&rows, &nodes, "A").context, "the project was found by its own name");
    assert_eq!(place(&rows, &nodes, "A").fold, Fold::Open, "it has the tab that was found under it");
    assert_eq!(place(&rows, &nodes, "E").fold, Fold::Leaf);
}

#[test]
fn words_that_find_nothing_list_nothing() {
    let mut nodes = window();
    nodes.iter_mut().for_each(|node| node.found = false);
    assert!(plan(&nodes, true, &Folds::new(3)).is_empty());
}

fn treed(nodes: &[Node], folds: &Folds) -> Vec<Treed> {
    plan(nodes, false, folds).into_iter().map(|row| Treed { key: nodes[row.node].key.clone(), place: row.place }).collect()
}

#[test]
fn left_folds_what_is_open_and_goes_to_the_parent_from_anything_else() {
    let nodes = window();
    let rows = treed(&nodes, &Folds::new(3));
    let at = |key: &str| rows.iter().position(|row| row.key == key).expect("listed");
    assert_eq!(left(&rows, at("B")), Some(Step::Fold("B".into())), "an open tab folds");
    assert_eq!(left(&rows, at("D")), Some(Step::Light(at("B"))), "a pane goes to its tab");
    assert_eq!(left(&rows, at("E")), Some(Step::Light(at("A"))), "a tab of one pane goes to its project");
    assert_eq!(left(&rows, at("F")), None, "a loose tab is at the top and has nowhere to go");
    // A folded one goes to its parent too, as an outline does.
    let closed = treed(&nodes, &Folds::new(1));
    let b = closed.iter().position(|row| row.key == "B").expect("listed");
    assert_eq!(left(&closed, b), Some(Step::Light(0)));
    assert_eq!(left(&rows, rows.len()), None);
}

#[test]
fn right_unfolds_what_is_folded_and_goes_into_what_is_open() {
    let nodes = window();
    let closed = treed(&nodes, &Folds::new(1));
    let b = closed.iter().position(|row| row.key == "B").expect("listed");
    assert_eq!(right(&closed, b), Some(Step::Unfold("B".into())));
    let rows = treed(&nodes, &Folds::new(3));
    let at = |key: &str| rows.iter().position(|row| row.key == key).expect("listed");
    assert_eq!(right(&rows, at("A")), Some(Step::Light(at("B"))), "an open project goes to its first tab");
    assert_eq!(right(&rows, at("B")), Some(Step::Light(at("C"))));
    assert_eq!(right(&rows, at("D")), None, "a pane has nothing under it");
    assert_eq!(right(&rows, at("E")), None);
}

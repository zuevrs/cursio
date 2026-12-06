use super::*;

const AREA: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };
const GAP: f32 = 4.0;

fn split(axis: Axis, ratio: f32, first: Node, second: Node) -> Node {
    Node::Split { axis, ratio, placed: false, first: Box::new(first), second: Box::new(second) }
}

/// Panes 1 and 2 side by side.
fn two_columns() -> Node {
    split(Axis::Columns, 0.5, Node::Leaf(1), Node::Leaf(2))
}

/// Pane 1 at the left; panes 2 over 3 at the right.
fn left_and_two_rows() -> Node {
    split(Axis::Columns, 0.5, Node::Leaf(1), split(Axis::Rows, 0.5, Node::Leaf(2), Node::Leaf(3)))
}

fn applied(mut root: Node, moved: &Resized) -> Node {
    root.set_ratio(&moved.path, moved.ratio);
    root
}

#[test]
fn an_edge_names_the_side_and_the_way_of_the_split_the_layout_knows() {
    for (edge, side, axis) in [
        (Edge::Left, Direction::Left, Axis::Columns),
        (Edge::Right, Direction::Right, Axis::Columns),
        (Edge::Up, Direction::Up, Axis::Rows),
        (Edge::Down, Direction::Down, Axis::Rows),
    ] {
        assert_eq!(side_of(edge), side);
        assert_eq!(axis_of(edge), axis);
    }
}

#[test]
fn room_for_a_split_at_a_half_is_the_layouts_own_answer_and_a_smaller_share_needs_more() {
    // At a half it is exactly `room_to_split`, on both sides of the line.
    for along in [2.0 * layout::MIN_PANE + GAP - 1.0, 2.0 * layout::MIN_PANE + GAP, 2.0 * layout::MIN_PANE + GAP + 1.0, 900.0] {
        let rect = Rect::new(0.0, 0.0, along, along);
        for axis in [Axis::Columns, Axis::Rows] {
            assert_eq!(room_for_split(rect, axis, GAP, 0.5), layout::room_to_split(rect, axis, GAP), "{along} {axis:?}");
        }
    }
    // A share of a fifth gives the new pane a fifth of the room: the room has to be five times the least, and a point more or less is either side of the line.
    let wide = Rect::new(0.0, 0.0, 5.0 * layout::MIN_PANE + GAP + 1.0, 100.0);
    assert!(room_for_split(wide, Axis::Columns, GAP, 0.2));
    assert!(!room_for_split(Rect::new(0.0, 0.0, 5.0 * layout::MIN_PANE + GAP - 1.0, 100.0), Axis::Columns, GAP, 0.2));
    // The share of the other side counts the same: a share of four fifths leaves the old pane a fifth.
    assert!(room_for_split(wide, Axis::Columns, GAP, 0.8));
    assert!(!room_for_split(Rect::new(0.0, 0.0, 5.0 * layout::MIN_PANE + GAP - 1.0, 100.0), Axis::Columns, GAP, 0.8));
}

#[test]
fn room_beside_a_pane_is_judged_by_the_room_that_pane_has_in_its_tab() {
    let root = two_columns();
    // A tab 500 wide and 600 tall: each column is 248 wide, which cannot be split again side by side but can be above and below.
    let narrow = Rect::new(0.0, 0.0, 500.0, 600.0);
    assert!(!room_beside(&root, narrow, GAP, 1, Edge::Right));
    assert!(!room_beside(&root, narrow, GAP, 2, Edge::Left));
    assert!(room_beside(&root, narrow, GAP, 1, Edge::Down));
    assert!(room_beside(&root, narrow, GAP, 2, Edge::Up));
    // The same panes in a tab twice as wide have the room both ways.
    assert!(room_beside(&root, AREA, GAP, 1, Edge::Right));
    // A pane that is not in the tab has no room to give.
    assert!(!room_beside(&root, AREA, GAP, 9, Edge::Down));
}

#[test]
fn the_way_to_a_pane_leads_from_the_root_through_the_splits_above_it() {
    let root = left_and_two_rows();
    assert_eq!(path_to(&root, 1), Some(vec![false]));
    assert_eq!(path_to(&root, 2), Some(vec![true, false]));
    assert_eq!(path_to(&root, 3), Some(vec![true, true]));
    assert_eq!(path_to(&root, 4), None);
    assert_eq!(path_to(&Node::Leaf(7), 7), Some(Vec::new()));
}

#[test]
fn a_step_moves_the_divider_the_way_the_key_does_by_a_twentieth_of_its_room() {
    let root = two_columns();
    // Toward the right: the divider beside pane 1 on its right moves right, and pane 1 grows.
    let grown = stepped(&root, AREA, GAP, 1, Direction::Right, 1).unwrap();
    assert!(grown.changed && grown.wide, "a divider between columns changes widths");
    assert_eq!(grown.path, Vec::<bool>::new());
    assert!((grown.ratio - 0.55).abs() < 0.01, "{}", grown.ratio);
    // Three steps are three times as far.
    let more = stepped(&root, AREA, GAP, 1, Direction::Right, 3).unwrap();
    assert!((more.ratio - 0.65).abs() < 0.01, "{}", more.ratio);
    // Pane 1 is at the window's edge on its left: toward the left pushes the divider on its other side, and the pane gets smaller, as the key does.
    let smaller = stepped(&root, AREA, GAP, 1, Direction::Left, 1).unwrap();
    assert!((smaller.ratio - 0.45).abs() < 0.01, "{}", smaller.ratio);
    // Pane 2 growing toward the left is the same divider moving left.
    let other = stepped(&root, AREA, GAP, 2, Direction::Left, 1).unwrap();
    assert!((other.ratio - 0.45).abs() < 0.01, "{}", other.ratio);
    // Panes one over the other: a divider between rows changes heights, and pane 2 growing up is the divider going up.
    let rows = split(Axis::Rows, 0.5, Node::Leaf(1), Node::Leaf(2));
    let up = stepped(&rows, AREA, GAP, 2, Direction::Up, 1).unwrap();
    assert!(up.changed && !up.wide, "a divider between rows changes heights");
    assert!((up.ratio - 0.45).abs() < 0.01, "{}", up.ratio);
}

#[test]
fn a_step_stops_where_the_least_of_a_pane_is_and_says_nothing_changed() {
    let mut root = two_columns();
    for _ in 0..40 {
        let next = stepped(&root, AREA, GAP, 1, Direction::Right, 1).unwrap();
        if !next.changed {
            break;
        }
        root = applied(root, &next);
    }
    let at_limit = stepped(&root, AREA, GAP, 1, Direction::Right, 1).unwrap();
    assert!(!at_limit.changed);
    // The pane at the other side keeps the least, and no less.
    let rest = root.layout(AREA, GAP).rect_of(2).unwrap();
    assert!(rest.w >= layout::MIN_PANE - 0.5, "{}", rest.w);
}

#[test]
fn a_pane_with_no_neighbour_has_no_divider_to_move_and_the_words_say_so() {
    let root = Node::Leaf(1);
    let refused = stepped(&root, AREA, GAP, 1, Direction::Right, 1).unwrap_err();
    assert!(refused.contains("pane 1") && refused.contains("only pane"), "{refused}");
    let refused = shared(&root, AREA, GAP, 1, true, 30).unwrap_err();
    assert!(refused.contains("whole width"), "{refused}");
    let refused = shared(&root, AREA, GAP, 1, false, 30).unwrap_err();
    assert!(refused.contains("whole height"), "{refused}");
}

#[test]
fn a_share_gives_the_pane_that_part_of_the_width_or_the_height_of_the_tab() {
    let root = two_columns();
    for percent in [20, 30, 50, 70, 80] {
        let first = applied(root.clone(), &shared(&root, AREA, GAP, 1, true, percent).unwrap());
        let got = share_of(&first, AREA, GAP, 1, true).unwrap();
        assert!(got.abs_diff(percent) <= 1, "pane 1 asked {percent} got {got}");
        // The pane that is the second child of its split reads the same way.
        let second = applied(root.clone(), &shared(&root, AREA, GAP, 2, true, percent).unwrap());
        let got = share_of(&second, AREA, GAP, 2, true).unwrap();
        assert!(got.abs_diff(percent) <= 1, "pane 2 asked {percent} got {got}");
    }
    let rows = split(Axis::Rows, 0.5, Node::Leaf(1), Node::Leaf(2));
    let tall = applied(rows.clone(), &shared(&rows, AREA, GAP, 2, false, 40).unwrap());
    assert!(share_of(&tall, AREA, GAP, 2, false).unwrap().abs_diff(40) <= 1);
}

#[test]
fn a_share_is_of_the_tab_and_moves_the_split_that_divides_the_way_asked() {
    let root = left_and_two_rows();
    // Pane 2 is in the right column over pane 3: its width is the root split's, its height is the inner split's.
    let width = shared(&root, AREA, GAP, 2, true, 30).unwrap();
    assert_eq!(width.path, Vec::<bool>::new());
    let tall = shared(&root, AREA, GAP, 2, false, 25).unwrap();
    assert_eq!(tall.path, vec![true]);
    let wide = applied(root.clone(), &width);
    assert!(share_of(&wide, AREA, GAP, 2, true).unwrap().abs_diff(30) <= 1);
    // Pane 1 has no neighbour above or below it.
    let refused = shared(&root, AREA, GAP, 1, false, 30).unwrap_err();
    assert!(refused.contains("above or below"), "{refused}");
}

#[test]
fn a_share_that_the_split_cannot_give_is_the_nearest_it_can_and_a_share_outside_the_range_is_refused() {
    let root = two_columns();
    let most = shared(&root, AREA, GAP, 1, true, 95).unwrap();
    let after = applied(root.clone(), &most);
    let rest = after.layout(AREA, GAP).rect_of(2).unwrap();
    assert!(rest.w >= layout::MIN_PANE - 0.5, "the other pane keeps its least: {}", rest.w);
    let least = shared(&root, AREA, GAP, 1, true, 5).unwrap();
    let after = applied(root.clone(), &least);
    let own = after.layout(AREA, GAP).rect_of(1).unwrap();
    assert!(own.w >= layout::MIN_PANE - 0.5, "the pane keeps its least: {}", own.w);
    for percent in [0, 4, 96, 100] {
        let refused = shared(&root, AREA, GAP, 1, true, percent).unwrap_err();
        assert!(refused.contains("from 5 to 95"), "{refused}");
    }
}

#[test]
fn a_share_that_is_the_one_a_pane_has_changes_nothing() {
    // Half of the tab is 500 of the 996 that the two panes share, with the gap between them left out.
    let root = split(Axis::Columns, 500.0 / 996.0, Node::Leaf(1), Node::Leaf(2));
    let same = shared(&root, AREA, GAP, 1, true, 50).unwrap();
    assert!(!same.changed, "{}", same.ratio);
    assert_eq!(share_of(&root, AREA, GAP, 1, true), Some(50));
}

#[test]
fn a_pane_that_does_not_share_the_room_has_no_share() {
    let root = two_columns();
    assert_eq!(share_of(&root, AREA, GAP, 9, true), None);
    assert!(shared(&root, AREA, GAP, 9, true, 30).unwrap_err().contains("not one of the panes"));
    assert_eq!(share_of(&root, Rect::default(), GAP, 1, true), None);
}

/// The sentences of `says` are made from facts, so each must carry the ones it is about (the panes, the figures) and none may be left with a hole in it.
#[test]
fn every_sentence_that_the_window_says_names_the_panes_and_the_figures_it_is_about_and_has_no_hole_left() {
    fn check(said: impl AsRef<str>, facts: &[&str]) {
        let said = said.as_ref();
        assert!(!said.contains(['{', '}']), "a hole is left in: {said}");
        for fact in facts {
            assert!(said.contains(fact), "`{fact}` is missing from: {said}");
        }
    }
    let (pane, other, zoomed) = (4711, 4712, 4714);
    let (percent, now, least) = (37, 41, 140);
    check(says::float_has_no_place_to_split(pane), &["4711"]);
    check(says::no_room_to_split(pane, Edge::Down, percent, least), &["4711", "down", "37%", "140 points"]);
    check(says::split_behind_a_zoom(zoomed), &["4714"]);
    check(says::has_the_keyboard(pane), &["4711"]);
    check(says::in_front_and_the_keyboard_stays(pane), &["4711"]);
    check(says::the_person_was_asked(pane), &["4711"]);
    check(says::float_has_no_zoom(pane), &["4711"]);
    check(says::back_among_the_panes(pane), &["4711"]);
    check(says::not_zoomed(pane, Some(zoomed)), &["4711", "4714"]);
    check(says::not_zoomed(pane, None), &["4711"]);
    check(says::zoomed_already(pane), &["4711"]);
    check(says::the_only_pane(pane), &["4711"]);
    check(says::zoom_would_hide_the_keyboard(pane), &["4711"]);
    check(says::is_zoomed(pane), &["4711"]);
    check(says::float_cannot_be_moved(pane), &["4711"]);
    check(says::alone_in_its_tab_already(pane), &["4711"]);
    check(says::in_a_tab_of_its_own(pane), &["4711"]);
    check(says::other_is_in_no_tab_to_go_beside(other, pane), &["4711", "4712"]);
    check(says::other_floats(other), &["4712"]);
    check(says::no_room_beside(other, pane, least), &["4711", "4712", "140 points"]);
    check(says::now_stands(pane, Edge::Up, other), &["4711", "4712", "above"]);
    check(says::other_is_in_no_tab_to_swap_with(other, pane), &["4711", "4712"]);
    check(says::float_cannot_change_places(pane), &["4711"]);
    check(says::changed_places(pane, other), &["4711", "4712"]);
    check(says::float_has_no_divider(pane), &["4711"]);
    check(says::was_resized(pane), &["4711"]);
    check(says::cannot_go_further(pane, now, says::way_of(true), least), &["4711", "41%", "width", "140 points"]);
    check(says::not_that_share(pane, now, says::way_of(false), percent, least), &["4711", "41%", "height", "37%", "140 points"]);
    check(says::share_is(pane, now, says::way_of(true)), &["4711", "41%", "width"]);
    check(says::tab_is_called(pane, "Build"), &["4711", "Build"]);
    check(says::tab_has_its_own_name(pane), &["4711"]);
    check(says::THE_PERSON_IS_RENAMING, &[]);
    check(says::NO_NAME_FOR_A_TAB, &["--clear"]);
    check(says::CANNOT_GO_BESIDE_ITSELF, &[]);
    check(says::CANNOT_CHANGE_PLACES_WITH_ITSELF, &[]);
    for edge in [Edge::Left, Edge::Right, Edge::Up, Edge::Down] {
        assert!(!says::where_it_stands(edge).is_empty());
    }
}

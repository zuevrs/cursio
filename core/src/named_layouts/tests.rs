use super::*;
use crate::config::{FloatHome, FloatState, WindowState};
use crate::layout::Axis;

fn leaf(id: u32) -> Node {
    Node::Leaf(id)
}

fn cols(first: Node, second: Node, ratio: f32) -> Node {
    Node::Split { axis: Axis::Columns, ratio, placed: false, first: Box::new(first), second: Box::new(second) }
}

fn rows(first: Node, second: Node, ratio: f32) -> Node {
    Node::Split { axis: Axis::Rows, ratio, placed: false, first: Box::new(first), second: Box::new(second) }
}

fn tab(id: u64, root: Node) -> LiveTab {
    LiveTab { id, focused: root.leaves()[0], root, floats: Vec::new(), frames: Vec::new(), floated: Vec::new(), name: None, kept_with: None, pinned: false, zoomed: None }
}

/// How a float stands: in `corner` (`top-left`, `bottom-right`...), with the share of the tab that it was resized to, if it was.
fn frame(pane: u32, corner: &str, size: Option<(f32, f32)>) -> FloatState {
    FloatState { pane, cwd: None, corner: corner.to_string(), size, owner: None, home: None, minimized: false }
}

/// A tab of `root` with the panes `floats` floating over it, each as `frames` says (by the number of its pane).
fn floating(id: u64, root: Node, frames: &[FloatState]) -> LiveTab {
    LiveTab { floats: frames.iter().map(|frame| frame.pane).collect(), frames: frames.to_vec(), ..tab(id, root) }
}

fn live(run: u64, tabs: Vec<LiveTab>, sessions: &[(u32, &str)]) -> Live {
    Live { run, tabs, sessions: sessions.iter().map(|(pane, session)| (*pane, session.to_string())).collect() }
}

/// A layout as the window takes it from what it has open: the arrangement of each tab, who each pane is, the keyboard.
fn capture(name: &str, live: &Live) -> Layout {
    super::capture(name, "/p", live, Some(0), None, &|_| None, &|id| format!("pane {id}"))
}

fn panes_of(made: &Made) -> Vec<u32> {
    let mut panes = made.root.leaves();
    panes.sort_unstable();
    panes
}

#[test]
fn a_layout_put_back_over_the_tabs_it_was_taken_from_changes_nothing() {
    let now = live(7, vec![tab(10, cols(leaf(1), leaf(2), 0.3)), tab(11, leaf(3))], &[(1, "a"), (2, "b")]);
    let layout = capture("review", &now);
    let plan = super::plan(&layout, &now);
    assert!(!plan.changed, "the tabs stand as the layout says");
    assert_eq!(plan.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(), vec![Some(10), Some(11)], "each tab is the tab it was");
    assert!(plan.missing.is_empty());
    assert!(plan.tabs.iter().all(|tab| tab.from.is_some()), "every tab of the layout is open");
}

#[test]
fn panes_are_gathered_into_the_tabs_of_the_layout_by_who_they_are() {
    let before = live(7, vec![tab(10, cols(leaf(1), leaf(3), 0.5)), tab(11, leaf(2))], &[(1, "a"), (2, "b"), (3, "c")]);
    let layout = capture("review", &before);
    // Now the panes stand differently: 1 and 2 together, 3 alone, and the tab that held 2 is first.
    let now = live(7, vec![tab(20, leaf(3)), tab(21, cols(leaf(1), leaf(2), 0.5))], &[(1, "a"), (2, "b"), (3, "c")]);
    let plan = super::plan(&layout, &now);
    assert!(plan.changed);
    assert_eq!(plan.tabs.len(), 2, "two tabs: nothing is left over, and no tab stands empty");
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 3], "the first tab of the layout holds what it held");
    assert_eq!(panes_of(&plan.tabs[1]), vec![2]);
    // The first tab of the layout is made in the open tab that holds most of its panes (a tie goes to the earlier one), the second in the other.
    assert_eq!(plan.tabs[0].id, Some(20));
    assert_eq!(plan.tabs[1].id, Some(21));
}

#[test]
fn a_thread_is_found_by_its_session_in_another_run_and_a_terminal_is_not_found_at_all() {
    let before = live(1, vec![tab(10, cols(leaf(5), cols(leaf(6), leaf(7), 0.5), 0.5))], &[(5, "alpha"), (6, "beta")]);
    let layout = capture("pair", &before);
    // The server was started again: the Threads came back as panes 40 and 41, and a shell that happens to be pane 7 is not the Terminal that was pane 7.
    let now = live(2, vec![tab(30, cols(leaf(41), cols(leaf(40), leaf(7), 0.5), 0.5))], &[(40, "alpha"), (41, "beta")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(panes_of(&plan.tabs[0]), vec![40, 41], "the two Threads are in the tab, by their sessions");
    assert_eq!(plan.missing.len(), 1);
    assert_eq!(plan.missing[0].pane, 7);
    assert!(!plan.missing[0].can_return, "a Terminal of another run is gone for good");
    // The shell that is pane 7 now was not in the layout: it is not pulled into it, and stays in a tab of its own.
    assert_eq!(plan.tabs.len(), 2);
    assert_eq!(panes_of(&plan.tabs[1]), vec![7]);
}

#[test]
fn a_pane_with_no_session_is_the_pane_of_that_number_in_the_same_run_only() {
    let before = live(3, vec![tab(10, cols(leaf(1), leaf(2), 0.5))], &[]);
    let layout = capture("shells", &before);
    let same_run = live(3, vec![tab(10, leaf(2)), tab(11, leaf(1))], &[]);
    let plan_same = super::plan(&layout, &same_run);
    assert_eq!(panes_of(&plan_same.tabs[0]), vec![1, 2], "the same run: the two shells are joined again");
    let other_run = live(4, vec![tab(10, leaf(2)), tab(11, leaf(1))], &[]);
    let plan_other = super::plan(&layout, &other_run);
    assert!(plan_other.nothing_open(), "another run: none of the numbers means anything");
    assert!(!plan_other.changed, "so the tabs stand as they were");
    assert_eq!(plan_other.missing.len(), 2);
}

#[test]
fn a_pane_that_is_not_open_is_left_out_listed_and_its_room_goes_to_its_neighbour() {
    let before = live(7, vec![tab(10, cols(leaf(1), cols(leaf(2), leaf(3), 0.5), 0.4))], &[(1, "a"), (2, "b"), (3, "c")]);
    let layout = capture("three", &before);
    // Thread b was closed.
    let now = live(7, vec![tab(10, cols(leaf(1), leaf(3), 0.5))], &[(1, "a"), (3, "c")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.missing, vec![Missing { tab: 0, pane: 2, label: "pane 2".to_string(), can_return: true }]);
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 3]);
    let Node::Split { ratio, .. } = &plan.tabs[0].root else { panic!("two panes are split") };
    assert!((ratio - 0.4).abs() < 0.001, "the share the first pane had is kept: {ratio}");
    // The layout itself is untouched by a plan: the Thread that is not open is still in it.
    assert_eq!(counts(&layout), (1, 3));
}

#[test]
fn a_tab_with_nothing_open_is_not_made() {
    let before = live(7, vec![tab(10, leaf(1)), tab(11, leaf(2))], &[(1, "a"), (2, "b")]);
    let layout = capture("two", &before);
    let now = live(7, vec![tab(10, leaf(1)), tab(12, leaf(9))], &[(1, "a")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.tabs.iter().filter(|tab| tab.from.is_some()).count(), 1, "the second tab of the layout has nothing to show");
    assert_eq!(plan.tabs.last().and_then(|tab| tab.id), Some(12), "the tab that was opened since stays");
    assert_eq!(plan.missing.iter().map(|missing| missing.pane).collect::<Vec<_>>(), vec![2]);
}

#[test]
fn a_tab_opened_after_the_layout_was_saved_stays_after_the_tabs_of_the_layout() {
    let before = live(7, vec![tab(10, leaf(1)), tab(11, leaf(2))], &[(1, "a"), (2, "b")]);
    let layout = capture("two", &before);
    let now = live(7, vec![tab(30, leaf(8)), tab(11, leaf(2)), tab(10, leaf(1))], &[(1, "a"), (2, "b"), (8, "new")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(), vec![Some(10), Some(11), Some(30)], "the layout's own order, then what it knows nothing of");
    assert!(plan.changed);
}

#[test]
fn what_a_hosting_tab_is_left_with_becomes_a_tab_of_its_own() {
    let before = live(7, vec![tab(10, leaf(1))], &[(1, "a")]);
    let layout = capture("one", &before);
    // Pane 4 was opened beside pane 1 after the layout was saved.
    let now = live(7, vec![tab(10, cols(leaf(1), leaf(4), 0.5))], &[(1, "a"), (4, "d")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.tabs.len(), 2);
    assert_eq!(plan.tabs[0].id, Some(10));
    assert_eq!(panes_of(&plan.tabs[0]), vec![1]);
    assert_eq!(plan.tabs[1].id, None, "the pane that the layout does not name goes to a new tab, not to nowhere");
    assert_eq!(panes_of(&plan.tabs[1]), vec![4]);
    assert_eq!(plan.tabs[1].from, None);
}

#[test]
fn a_tab_that_hosts_nothing_keeps_its_number_and_what_is_left_of_it() {
    let before = live(7, vec![tab(10, leaf(1)), tab(11, leaf(3))], &[(1, "a"), (3, "c")]);
    let mut layout = capture("one", &before);
    // The layout wants 1 and 3 together.
    layout.tabs = vec![Slot { root: cols(leaf(1), leaf(3), 0.5).to_state(&|_| None), who: layout.tabs[0].who.iter().chain(layout.tabs[1].who.iter()).map(|(k, v)| (*k, v.clone())).collect(), run: 7, ..Slot::default() }];
    let now = live(7, vec![tab(10, leaf(1)), tab(11, cols(leaf(3), leaf(8), 0.5))], &[(1, "a"), (3, "c")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.tabs.len(), 2);
    assert_eq!(plan.tabs[0].id, Some(10));
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 3]);
    assert_eq!(plan.tabs[1].id, Some(11), "the tab that gave a pane up goes on with the pane it still has");
    assert_eq!(panes_of(&plan.tabs[1]), vec![8]);
}

#[test]
fn the_sizes_that_were_saved_are_kept_as_placed() {
    let before = live(7, vec![tab(10, rows(cols(leaf(1), leaf(2), 0.7), leaf(3), 0.25))], &[(1, "a"), (2, "b"), (3, "c")]);
    let layout = capture("sized", &before);
    let plan = super::plan(&layout, &before);
    let Node::Split { ratio, placed, first, .. } = &plan.tabs[0].root else { panic!("split") };
    assert!((ratio - 0.25).abs() < 0.001);
    assert!(*placed, "an even-out when a pane opens does not undo the sizes");
    let Node::Split { ratio: inner, placed: inner_placed, .. } = first.as_ref() else { panic!("split") };
    assert!((inner - 0.7).abs() < 0.001);
    assert!(*inner_placed);
}

#[test]
fn the_keyboard_the_zoom_and_the_front_tab_come_back_where_their_panes_are_open() {
    let mut first = tab(10, cols(leaf(1), leaf(2), 0.5));
    first.focused = 2;
    first.zoomed = Some(2);
    let second = tab(11, leaf(3));
    let before = live(7, vec![first, second], &[(1, "a"), (2, "b"), (3, "c")]);
    let mut layout = capture("keys", &before);
    layout.front = Some(1);
    let now = live(7, vec![tab(10, cols(leaf(1), leaf(2), 0.5)), tab(11, leaf(3))], &[(1, "a"), (2, "b"), (3, "c")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.tabs[0].focused, 2);
    assert_eq!(plan.tabs[0].zoomed, Some(2));
    assert_eq!(plan.front, Some(1), "the tab that was in front is in front");
    // With pane 2 gone the keyboard goes to the first pane the tab has, and nothing is zoomed.
    let without = live(7, vec![tab(10, leaf(1)), tab(11, leaf(3))], &[(1, "a"), (3, "c")]);
    let plan = super::plan(&layout, &without);
    assert_eq!(plan.tabs[0].focused, 1);
    assert_eq!(plan.tabs[0].zoomed, None);
}

#[test]
fn a_floating_pane_of_a_layout_that_kept_no_frame_for_it_comes_back_docked_and_is_not_docked_twice() {
    let before = live(7, vec![tab(10, leaf(1)), tab(11, leaf(5))], &[(1, "a"), (5, "f")]);
    let mut layout = capture("floats", &before);
    // Pane 5 floated over the first tab, and the layout says only that (a layout from before kept no frame): it docks.
    layout.tabs.truncate(1);
    layout.tabs[0].floats = vec![5];
    layout.tabs[0].who.insert(5, Who { session: Some("f".into()), label: "pane 5".into() });
    let plan = super::plan(&layout, &before);
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 5]);
    assert!(plan.tabs[0].floats.is_empty());
    // A float that is also a leaf of the arrangement is one pane in it.
    layout.tabs[0].root = cols(leaf(1), leaf(5), 0.5).to_state(&|_| None);
    let plan = super::plan(&layout, &before);
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 5]);
}

const NAMES: [(u32, &str); 4] = [(1, "a"), (2, "b"), (3, "c"), (5, "f")];

/// The tabs as they stand after a switch has docked every float: pane 5 is docked beside pane 2.
fn docked_now() -> Live {
    live(7, vec![tab(10, cols(leaf(1), cols(leaf(2), leaf(5), 0.5), 0.5)), tab(11, leaf(3))], &NAMES)
}

#[test]
fn a_float_comes_back_floating_where_it_stood_and_is_in_no_tree() {
    let kept = frame(5, "top-left", Some((0.4, 0.3)));
    let before = live(7, vec![floating(10, cols(leaf(1), leaf(2), 0.5), &[kept.clone()]), tab(11, leaf(3))], &NAMES);
    let layout = capture("floats", &before);
    assert_eq!(layout.tabs[0].frames, vec![kept.clone()], "the layout keeps how the float stood");
    assert!(layout.tabs[1].frames.is_empty());
    let plan = super::plan(&layout, &docked_now());
    assert!(plan.changed, "the float is a tile now and the layout has it float");
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 2], "it is in no tree");
    assert_eq!(plan.tabs[0].floats, vec![MadeFloat { pane: 5, frame: kept }]);
    assert!(plan.tabs[1].floats.is_empty());
    assert!(plan.missing.is_empty(), "and it is not called missing");
    assert_eq!(plan.tabs[0].id, Some(10), "the tab is the tab it was, and keeps what hangs on it");
}

#[test]
fn tabs_that_stand_as_a_layout_says_floats_included_are_left_alone_and_any_float_that_differs_is_a_change() {
    let stands = |frames: &[FloatState]| live(7, vec![floating(10, cols(leaf(1), leaf(2), 0.5), frames), tab(11, leaf(3))], &NAMES);
    let kept = frame(5, "top-left", None);
    let layout = capture("same", &stands(&[kept.clone()]));
    assert!(!super::plan(&layout, &stands(&[kept.clone()])).changed, "the layout is in place already");
    assert!(super::plan(&layout, &stands(&[frame(5, "bottom-right", None)])).changed, "the float stands in another corner");
    assert!(super::plan(&layout, &stands(&[frame(5, "top-left", Some((0.5, 0.5)))])).changed, "it was resized");
    assert!(super::plan(&layout, &stands(&[FloatState { minimized: true, ..kept }])).changed, "it was put away");
    assert!(super::plan(&layout, &docked_now()).changed, "it is docked");
    // A float with its frame is not told apart by what it floats over, which is no part of where it stands.
    let over = FloatState { owner: Some(2), ..frame(5, "top-left", None) };
    assert!(!super::plan(&layout, &stands(&[over])).changed);
}

#[test]
fn a_float_that_no_pane_of_the_layout_names_is_no_business_of_the_layout_and_is_no_change() {
    let kept = frame(5, "top-left", None);
    let layout = capture("some", &live(7, vec![floating(10, cols(leaf(1), leaf(2), 0.5), &[kept.clone()])], &NAMES));
    // Another float opened over that tab since, and a float over a tab that the layout says nothing of.
    let names = [(1, "a"), (2, "b"), (3, "c"), (5, "f"), (6, "g"), (7, "h"), (8, "i")];
    let now = live(
        7,
        vec![floating(10, cols(leaf(1), leaf(2), 0.5), &[kept, frame(6, "top-right", None)]), floating(11, cols(leaf(3), leaf(7), 0.5), &[frame(8, "bottom-left", None)])],
        &names,
    );
    let plan = super::plan(&layout, &now);
    assert!(!plan.changed, "the floats that the layout has a say in are as it says, and the others are left alone");
    assert_eq!(plan.tabs.len(), 2);
    assert_eq!(plan.tabs[1].id, Some(11), "the tab that the layout says nothing of goes on");
}

const MORE_NAMES: [(u32, &str); 8] = [(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e"), (6, "f"), (7, "g"), (8, "h")];

#[test]
fn a_float_that_no_pane_of_the_layout_names_floats_again_where_it_was_when_a_switch_docks_every_float() {
    // The layout was kept over one tab of two docked panes. Since then pane 2 floats, and a tab of its own was opened with a float: pane 8 over pane 7, with the keyboard, over a zoomed pane 3.
    let layout = capture("one", &live(7, vec![tab(10, cols(leaf(1), leaf(2), 0.5))], &MORE_NAMES));
    let kept = FloatState { owner: Some(7), home: Some(FloatHome { beside: 7, side: "right".into(), corner: "bottom-left".into() }), ..frame(8, "bottom-left", Some((0.3, 0.4))) };
    let mut over = floating(11, cols(leaf(3), leaf(7), 0.5), &[kept.clone()]);
    over.focused = 8;
    over.zoomed = Some(3);
    let before = live(7, vec![floating(10, leaf(1), &[frame(2, "top-right", None)]), over], &MORE_NAMES);
    assert!(super::plan(&layout, &before).changed, "the first tab does not stand as the layout says");
    // The window docks every float and a tab that was zoomed is not any more; the plan is made over that, with each tab remembering how it stood.
    let docked = live(7, vec![tab(10, cols(leaf(1), leaf(2), 0.5)), LiveTab { focused: 8, ..tab(11, cols(leaf(3), cols(leaf(7), leaf(8), 0.5), 0.5)) }], &MORE_NAMES).after_docking(&before);
    let plan = super::plan(&layout, &docked);
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 2], "the layout's own tab is as it says");
    assert!(plan.tabs[0].floats.is_empty());
    assert_eq!(plan.tabs[1].id, Some(11), "the tab that the layout says nothing of goes on");
    assert_eq!(panes_of(&plan.tabs[1]), vec![3, 7], "its float is in no tree");
    assert_eq!(plan.tabs[1].floats, vec![MadeFloat { pane: 8, frame: kept }], "and floats again in its corner, at its size, over the pane it floated over");
    assert_eq!(plan.tabs[1].focused, 8, "the keyboard is in it still");
    assert_eq!(plan.tabs[1].zoomed, Some(3), "and the zoom is not let go");
}

#[test]
fn a_float_goes_on_floating_in_the_tab_it_is_left_in_when_the_pane_it_floated_over_goes_to_a_tab_of_the_layout() {
    // The layout puts pane 7 with pane 1; pane 8 floated over pane 7 in a tab of its own.
    let mut layout = capture("together", &live(7, vec![tab(10, cols(leaf(1), leaf(7), 0.5))], &MORE_NAMES));
    layout.tabs[0].focused = 1;
    let kept = FloatState { owner: Some(7), home: Some(FloatHome { beside: 7, side: "right".into(), corner: "top-left".into() }), ..frame(8, "top-left", None) };
    let before = live(7, vec![tab(10, leaf(1)), floating(11, cols(leaf(3), leaf(7), 0.5), &[kept.clone()])], &MORE_NAMES);
    let docked = live(7, vec![tab(10, leaf(1)), tab(11, cols(leaf(3), cols(leaf(7), leaf(8), 0.5), 0.5))], &MORE_NAMES).after_docking(&before);
    let plan = super::plan(&layout, &docked);
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 7], "pane 7 went to the layout's tab");
    let float = &plan.tabs[1].floats[0];
    assert_eq!(panes_of(&plan.tabs[1]), vec![3]);
    assert_eq!((float.pane, float.frame.corner.as_str()), (8, "top-left"));
    assert_eq!((float.frame.owner, float.frame.home.clone()), (None, None), "it floats over the first pane of its tab now: it names no pane that is not in it");
}

#[test]
fn what_a_hosting_tab_is_left_with_keeps_its_floats_in_the_tab_of_its_own() {
    let layout = capture("one", &live(7, vec![tab(10, leaf(1))], &MORE_NAMES));
    // Panes 4 and 5 were opened beside pane 1 after the layout was kept, and pane 5 floats.
    let before = live(7, vec![floating(10, cols(leaf(1), leaf(4), 0.5), &[frame(5, "bottom-right", None)])], &MORE_NAMES);
    let docked = live(7, vec![tab(10, cols(leaf(1), cols(leaf(4), leaf(5), 0.5), 0.5))], &MORE_NAMES).after_docking(&before);
    let plan = super::plan(&layout, &docked);
    assert_eq!(plan.tabs.len(), 2);
    assert_eq!(panes_of(&plan.tabs[0]), vec![1]);
    assert_eq!((plan.tabs[1].id, panes_of(&plan.tabs[1])), (None, vec![4]), "what is left of the tab is a tab of its own");
    assert_eq!(plan.tabs[1].floats.iter().map(|float| float.pane).collect::<Vec<_>>(), vec![5], "and pane 5 floats over it as it did");
}

#[test]
fn a_tab_that_the_layout_leaves_alone_keeps_a_pane_in_its_arrangement_and_no_more_floats_than_a_tab_has() {
    let layout = capture("one", &live(7, vec![tab(10, leaf(1))], &MORE_NAMES));
    let floating_panes = |plan: &Plan| plan.tabs[1].floats.iter().map(|float| float.pane).collect::<Vec<_>>();
    // Four panes floated over a tab that the layout says nothing of (a hand-written file could say that), and all five are docked now.
    let frames: Vec<FloatState> = (3..=6).map(|pane| frame(pane, "bottom-right", None)).collect();
    let before = live(7, vec![tab(10, leaf(1)), floating(11, leaf(2), &frames)], &MORE_NAMES);
    let docked = live(7, vec![tab(10, leaf(1)), tab(11, cols(leaf(2), cols(leaf(3), cols(leaf(4), cols(leaf(5), leaf(6), 0.5), 0.5), 0.5), 0.5))], &MORE_NAMES).after_docking(&before);
    let plan = super::plan(&layout, &docked);
    assert_eq!(floating_panes(&plan), vec![3, 4, 5], "three float, as many as a tab has");
    assert_eq!(panes_of(&plan.tabs[1]), vec![2, 6], "the one that is over stays in the arrangement, and nothing is lost");
    // The pane that tiled the tab is closed, and the two that floated over it are all it has: one of them stays tiled.
    let only = [frame(3, "top-left", None), frame(4, "top-right", None)];
    let before = live(7, vec![tab(10, leaf(1)), floating(11, leaf(2), &only)], &MORE_NAMES);
    let docked = live(7, vec![tab(10, leaf(1)), tab(11, cols(leaf(3), leaf(4), 0.5))], &MORE_NAMES).after_docking(&before);
    let plan = super::plan(&layout, &docked);
    assert_eq!((panes_of(&plan.tabs[1]), floating_panes(&plan)), (vec![4], vec![3]), "a tab keeps a pane in its arrangement");
}

#[test]
fn a_float_that_the_layout_names_is_not_floated_a_second_time_by_what_a_tab_remembers() {
    // The layout names pane 5, which floated; it is docked now with the memory of how it stood, and the layout says it is docked.
    let layout = capture("docked", &live(7, vec![tab(10, cols(leaf(1), leaf(5), 0.5))], &NAMES));
    let before = live(7, vec![floating(10, leaf(1), &[frame(5, "top-left", None)])], &NAMES);
    let docked = live(7, vec![tab(10, cols(leaf(1), leaf(5), 0.5))], &NAMES).after_docking(&before);
    let plan = super::plan(&layout, &docked);
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 5]);
    assert!(plan.tabs[0].floats.is_empty(), "the layout has a say in it: it is docked as the layout says");
    // A tab that was not given a memory is made as it always was.
    let bare = super::plan(&layout, &live(7, vec![tab(10, cols(leaf(1), leaf(5), 0.5))], &NAMES));
    assert!(bare.tabs[0].floats.is_empty());
    // The memory is of the tab that has the id, and a tab that was not there before has none.
    let other = live(7, vec![tab(30, cols(leaf(1), leaf(5), 0.5))], &NAMES).after_docking(&before);
    assert!(other.tabs[0].floated.is_empty());
}

#[test]
fn only_the_floats_that_the_layout_kept_a_frame_for_come_back_floating() {
    let before = live(7, vec![floating(10, cols(leaf(1), leaf(2), 0.5), &[frame(5, "top-right", None)]), tab(11, leaf(3))], &NAMES);
    let mut layout = capture("some", &before);
    // Pane 3 floated over the first tab as well, but the layout kept no frame for it.
    layout.tabs[0].floats.push(3);
    layout.tabs[0].who.insert(3, Who { session: Some("c".into()), label: "pane 3".into() });
    let plan = super::plan(&layout, &docked_now());
    assert_eq!(plan.tabs[0].floats.iter().map(|float| float.pane).collect::<Vec<_>>(), vec![5], "the one with a frame floats");
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 2, 3], "the other is docked in the arrangement");
}

#[test]
fn a_frame_names_the_panes_that_are_open_now_and_no_pane_that_is_not() {
    let kept = FloatState {
        owner: Some(2),
        home: Some(FloatHome { beside: 2, side: "right".into(), corner: "top-left".into() }),
        ..frame(5, "top-left", None)
    };
    let before = live(7, vec![floating(10, cols(leaf(1), leaf(2), 0.5), &[kept])], &NAMES);
    let layout = capture("names", &before);
    // A fresh server numbers the panes again: the Threads are found by their sessions, and the frame names them by the numbers they have now.
    let now = live(9, vec![tab(20, cols(leaf(21), cols(leaf(22), leaf(25), 0.5), 0.5))], &[(21, "a"), (22, "b"), (25, "f")]);
    let plan = super::plan(&layout, &now);
    let float = &plan.tabs[0].floats[0];
    assert_eq!((float.pane, float.frame.pane), (25, 25));
    assert_eq!(float.frame.owner, Some(22), "it floats over the pane that is open now");
    assert_eq!(float.frame.home.as_ref().map(|home| home.beside), Some(22), "and would go back beside it");
    // The pane it floated over is not open: the float names none, and the tab says it is not open.
    let without = live(9, vec![tab(20, cols(leaf(21), leaf(25), 0.5))], &[(21, "a"), (25, "f")]);
    let plan = super::plan(&layout, &without);
    let float = &plan.tabs[0].floats[0];
    assert_eq!((float.frame.owner, float.frame.home.clone()), (None, None));
    assert_eq!(plan.missing.iter().map(|missing| missing.pane).collect::<Vec<_>>(), vec![2]);
}

#[test]
fn a_tab_keeps_a_pane_in_its_arrangement_so_the_first_float_docks_where_none_of_the_others_is_open() {
    let before = live(7, vec![floating(10, leaf(1), &[frame(5, "top-left", None), frame(6, "top-right", None)])], &[(1, "a"), (5, "f"), (6, "g")]);
    let layout = capture("lone", &before);
    // The pane that tiled the tab is not open any more: the first float takes its place and the next still floats.
    let now = live(7, vec![tab(10, cols(leaf(5), leaf(6), 0.5))], &[(5, "f"), (6, "g")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(panes_of(&plan.tabs[0]), vec![5], "the tab has a pane in its arrangement");
    assert_eq!(plan.tabs[0].floats.iter().map(|float| float.pane).collect::<Vec<_>>(), vec![6]);
    assert_eq!(plan.missing.iter().map(|missing| missing.pane).collect::<Vec<_>>(), vec![1]);
}

#[test]
fn a_layout_that_says_more_floats_than_a_tab_keeps_docks_the_rest() {
    let frames: Vec<FloatState> = (2..=5).map(|pane| frame(pane, "bottom-right", None)).collect();
    let names: Vec<(u32, &str)> = vec![(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e")];
    let before = live(7, vec![floating(10, leaf(1), &frames)], &names);
    let layout = capture("many", &before);
    let now = live(7, vec![tab(10, cols(leaf(1), cols(leaf(2), cols(leaf(3), cols(leaf(4), leaf(5), 0.5), 0.5), 0.5), 0.5))], &names);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.tabs[0].floats.len(), MOST_FLOATS, "a tab keeps no more floats than the window allows");
    assert_eq!(panes_of(&plan.tabs[0]), vec![1, 5], "the one that is over is docked, and not lost");
}

#[test]
fn the_keyboard_comes_back_to_a_float_that_had_it() {
    let mut first = floating(10, cols(leaf(1), leaf(2), 0.5), &[frame(5, "top-left", None)]);
    first.focused = 5;
    let layout = capture("keys", &live(7, vec![first, tab(11, leaf(3))], &NAMES));
    assert_eq!(layout.tabs[0].focused, 5);
    let plan = super::plan(&layout, &docked_now());
    assert_eq!(plan.tabs[0].focused, 5, "the float has the keyboard in the tab it floats over");
}

#[test]
fn where_the_pane_that_had_the_keyboard_is_not_open_the_keyboard_stays_with_its_pane_also_when_the_layout_floats_it() {
    let layout_with = |away: bool| {
        let kept = FloatState { minimized: away, ..frame(5, "top-left", None) };
        let mut layout = capture("keys", &live(7, vec![floating(10, cols(leaf(1), leaf(2), 0.5), &[kept]), tab(11, leaf(3))], &NAMES));
        // The pane that had the keyboard when the layout was kept has been closed since.
        layout.tabs[0].focused = 99;
        layout
    };
    let mut now = docked_now();
    now.tabs[0].focused = 5;
    let plan = super::plan(&layout_with(false), &now);
    assert_eq!(plan.tabs[0].floats.iter().map(|float| float.pane).collect::<Vec<_>>(), vec![5], "the layout floats it");
    assert_eq!(plan.tabs[0].focused, 5, "the keyboard stays with it, as it does with a pane that stays in the arrangement");
    now.tabs[0].focused = 2;
    assert_eq!(super::plan(&layout_with(false), &now).tabs[0].focused, 2, "or with the tiled pane that has it");
    // A float that the layout has put away is no place for the keyboard to stay in: the first pane of the tab has it.
    now.tabs[0].focused = 5;
    assert_eq!(super::plan(&layout_with(true), &now).tabs[0].focused, 1);
}

#[test]
fn a_float_put_away_stays_put_away_unless_it_has_the_keyboard_which_is_never_in_a_pane_that_is_not_drawn() {
    let away = FloatState { minimized: true, ..frame(5, "top-left", None) };
    let layout_with = |focused: u32| {
        let mut first = floating(10, cols(leaf(1), leaf(2), 0.5), &[away.clone()]);
        first.focused = focused;
        capture("away", &live(7, vec![first, tab(11, leaf(3))], &NAMES))
    };
    let quiet = super::plan(&layout_with(1), &docked_now());
    assert!(quiet.tabs[0].floats[0].frame.minimized, "it is put away, as it was");
    let typing = super::plan(&layout_with(5), &docked_now());
    assert!(!typing.tabs[0].floats[0].frame.minimized, "the float that has the keyboard is drawn");
}

#[test]
fn the_frames_of_the_floats_are_written_with_the_layout_and_a_layout_from_before_reads_with_none() {
    let now = live(7, vec![floating(10, cols(leaf(1), leaf(2), 0.5), &[frame(5, "top-right", Some((0.25, 0.5)))])], &NAMES);
    let layout = capture("write", &now);
    let text = serde_json::to_string(&layout).expect("a layout is written");
    assert!(text.contains(r#""frames":[{"pane":5,"corner":"top-right","size":[0.25,0.5]}]"#), "{text}");
    assert_eq!(serde_json::from_str::<Layout>(&text).expect("it is read back"), layout);
    // A layout with no float writes no such key, and a layout that was written before the key reads with no frame at all.
    let plain = serde_json::to_string(&capture("plain", &live(7, vec![tab(10, leaf(1))], &[]))).expect("a layout is written");
    assert!(!plain.contains("frames"), "{plain}");
    let older: Layout = serde_json::from_str(r#"{"name":"o","project":"/p","tabs":[{"root":{"leaf":{"pane":1,"cwd":null}},"floats":[5]}]}"#).expect("a layout from before");
    assert_eq!((older.tabs[0].floats.clone(), older.tabs[0].frames.is_empty()), (vec![5], true));
}

#[test]
fn the_names_and_pins_of_the_tabs_come_back_and_a_host_keeps_its_own_name_where_the_layout_has_none() {
    let mut named = tab(10, leaf(1));
    named.name = Some("api".to_string());
    named.pinned = true;
    let before = live(7, vec![named, tab(11, leaf(2))], &[(1, "a"), (2, "b")]);
    let layout = capture("names", &before);
    let mut now_first = tab(10, leaf(1));
    now_first.name = Some("renamed".to_string());
    let mut now_second = tab(11, leaf(2));
    now_second.name = Some("mine".to_string());
    let now = live(7, vec![now_first, now_second], &[(1, "a"), (2, "b")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.tabs[0].name.as_deref(), Some("api"), "the layout's name wins");
    assert!(plan.tabs[0].pinned);
    assert_eq!(plan.tabs[1].name.as_deref(), Some("mine"), "no name in the layout: the tab keeps the one it has");
    assert!(!plan.tabs[1].pinned);
}

#[test]
fn a_tab_kept_with_the_project_is_made_again_kept_with_it_and_a_host_keeps_what_it_had() {
    let mut kept = tab(11, leaf(2));
    kept.kept_with = Some(PathBuf::from("/p"));
    let before = live(7, vec![tab(10, leaf(1)), kept], &[(1, "a"), (2, "b")]);
    let layout = capture("kept", &before);
    assert!(!layout.tabs[0].kept && layout.tabs[1].kept);
    // Pane 2 is somewhere else now, in a tab that was kept with nothing: the tab that is made for it is kept with the project.
    let now = live(7, vec![tab(20, cols(leaf(1), leaf(2), 0.5))], &[(1, "a"), (2, "b")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.tabs.len(), 2);
    assert_eq!(plan.tabs[0].kept_with, None);
    assert_eq!(plan.tabs[1].kept_with, Some(PathBuf::from("/p")));
    // Where a tab of the window hosts it, what that tab had is not taken away.
    let mut hosting = tab(20, leaf(2));
    hosting.kept_with = Some(PathBuf::from("/elsewhere"));
    let now = live(7, vec![tab(21, leaf(1)), hosting], &[(1, "a"), (2, "b")]);
    let plan = super::plan(&layout, &now);
    assert_eq!(plan.tabs[1].kept_with, Some(PathBuf::from("/elsewhere")));
}

#[test]
fn a_layout_is_taken_with_its_floats_and_who_each_pane_is_and_a_float_that_is_open_is_not_missing() {
    let mut first = tab(10, cols(leaf(1), leaf(2), 0.4));
    first.floats = vec![5];
    first.kept_with = Some(PathBuf::from("/p"));
    let mut now = live(7, vec![first, tab(11, leaf(3))], &[(1, "a"), (5, "f")]);
    let layout = super::capture("all", "/p", &now, Some(1), None, &|id| Some(format!("/work/{id}")), &|id| format!("pane {id}"));
    assert_eq!(layout.tabs[0].floats, vec![5]);
    assert_eq!(layout.front, Some(1));
    assert_eq!(layout.tabs[0].who[&5], Who { session: Some("f".into()), label: "pane 5".into() });
    assert_eq!(layout.tabs[0].who[&2], Who { session: None, label: "pane 2".into() });
    assert_eq!(counts(&layout), (2, 4));
    // The float is open (it is over the tab), so a plan made against what is open now does not call it missing.
    assert!(super::plan(&layout, &now).missing.is_empty());
    // A float that was closed is.
    now.tabs[0].floats.clear();
    let gone = super::plan(&layout, &now);
    assert_eq!(gone.missing.iter().map(|missing| missing.pane).collect::<Vec<_>>(), vec![5]);
    assert!(gone.missing[0].can_return, "it was a Thread: it is found again by its session");
}

#[test]
fn a_pane_two_tabs_of_a_layout_name_goes_to_the_first_and_is_not_called_missing() {
    let before = live(7, vec![tab(10, leaf(1)), tab(11, leaf(2))], &[(1, "a"), (2, "b")]);
    let mut layout = capture("twice", &before);
    let copy = layout.tabs[0].clone();
    layout.tabs.push(copy);
    let plan = super::plan(&layout, &before);
    assert_eq!(plan.tabs.iter().filter(|tab| tab.from.is_some()).count(), 2, "the first tab and the one for pane 2");
    assert!(plan.missing.is_empty(), "the pane is open, in the first tab: the second copy has nothing left to show, and is not made");
}

#[test]
fn the_layout_is_one_layout_of_one_project_and_counts_its_panes() {
    let before = live(7, vec![tab(10, cols(leaf(1), leaf(2), 0.5)), tab(11, leaf(3))], &[]);
    let mut layout = capture("c", &before);
    layout.tabs[1].floats = vec![9];
    assert_eq!(counts(&layout), (2, 4));
}

#[test]
fn a_new_name_is_added_and_the_same_name_in_another_case_replaces_it() {
    let now = live(7, vec![tab(10, leaf(1))], &[(1, "a")]);
    let mut all = Vec::new();
    let (saved, old) = save(&mut all, capture("Review", &now), &now).expect("kept");
    assert_eq!(saved, Saved::Added);
    assert!(old.is_none());
    let (saved, old) = save(&mut all, capture("  review ", &now), &now).expect("kept");
    assert!(matches!(saved, Saved::Replaced { .. }));
    assert_eq!(old.expect("the one replaced is handed back").name, "Review");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].name, "review");
    assert!(find_named(&all, "/p", "REVIEW").is_some());
    assert!(find_named(&all, "/other", "review").is_none(), "layouts are of one project");
}

#[test]
fn a_name_with_nothing_in_it_and_a_layout_with_no_tab_are_refused() {
    let now = live(7, vec![tab(10, leaf(1))], &[]);
    let mut all = Vec::new();
    assert_eq!(save(&mut all, capture("   ", &now), &now).unwrap_err(), Refused::NoName);
    let mut empty = capture("x", &now);
    empty.tabs.clear();
    assert_eq!(save(&mut all, empty, &now).unwrap_err(), Refused::NoTabs);
    assert!(all.is_empty());
}

#[test]
fn the_words_of_the_built_in_arrangements_are_not_a_layouts_name() {
    let now = live(7, vec![tab(10, leaf(1))], &[]);
    let mut all = Vec::new();
    for word in ["top", "row", "col", "grid", " Grid ", "ROW"] {
        assert_eq!(save(&mut all, capture(word, &now), &now).unwrap_err(), Refused::Reserved, "{word}");
    }
    assert!(all.is_empty());
    save(&mut all, capture("grid review", &now), &now).unwrap();
    assert_eq!(all.len(), 1);
}

#[test]
fn a_project_keeps_twelve_layouts_and_a_replacement_is_never_refused() {
    let now = live(7, vec![tab(10, leaf(1))], &[]);
    let mut all = Vec::new();
    for n in 0..MOST_PER_PROJECT {
        save(&mut all, capture(&format!("l{n}"), &now), &now).expect("kept");
    }
    assert_eq!(save(&mut all, capture("one more", &now), &now).unwrap_err(), Refused::TooMany);
    assert!(save(&mut all, capture("L3", &now), &now).is_ok(), "the name that is kept is replaced");
    let mut other = capture("elsewhere", &now);
    other.project = "/q".to_string();
    assert!(save(&mut all, other, &now).is_ok(), "another project has its own twelve");
    assert_eq!(of_project(&all, "/p").len(), MOST_PER_PROJECT);
}

#[test]
fn a_replaced_layout_keeps_the_tabs_whose_threads_are_not_open_and_drops_those_that_cannot_return() {
    let before = live(7, vec![tab(10, leaf(1)), tab(11, leaf(2)), tab(12, leaf(3))], &[(1, "a"), (2, "b")]);
    let mut all = vec![capture("work", &before)];
    // Thread b is closed and shell 3 is closed; Thread a is open.
    let now = live(7, vec![tab(10, leaf(1))], &[(1, "a")]);
    let new = capture("work", &now);
    let (saved, _) = save(&mut all, new, &now).expect("kept");
    assert_eq!(saved, Saved::Replaced { kept_unopen: 1 });
    assert_eq!(all[0].tabs.len(), 2, "the tab with Thread b stays behind the new tab; the tab of shell 3 cannot come back and does not");
    // Thread b is opened again as another pane: the layout finds it.
    let later = live(8, vec![tab(50, leaf(60)), tab(51, leaf(61))], &[(60, "a"), (61, "b")]);
    let plan = super::plan(&all[0], &later);
    assert_eq!(plan.tabs.iter().filter(|tab| tab.from.is_some()).count(), 2);
    assert!(plan.missing.is_empty());
}

#[test]
fn a_layout_is_taken_out_by_name_and_one_is_kept_behind_for_each_project() {
    let now = live(7, vec![tab(10, leaf(1))], &[]);
    let mut all = Vec::new();
    save(&mut all, capture("a", &now), &now).unwrap();
    save(&mut all, capture("b", &now), &now).unwrap();
    let gone = remove(&mut all, "/p", " A ").expect("taken out");
    assert_eq!(gone.name, "a");
    assert!(remove(&mut all, "/p", "a").is_none());
    keep_behind(&mut all, "/p", "a", gone);
    let again = capture("c", &now);
    keep_behind(&mut all, "/p", "c", again);
    assert_eq!(all.iter().filter(|layout| layout.automatic).count(), 1, "one for the project, the later one");
    assert_eq!(previous(&all, "/p").map(|layout| layout.name.as_str()), Some("c"));
    assert_eq!(of_project(&all, "/p").len(), 1, "the one that is kept behind is not one of the named");
    assert!(find_named(&all, "/p", "c").is_none());
}

#[test]
fn a_name_typed_is_one_line_without_runs_of_blanks_and_not_too_long() {
    assert_eq!(tidy_name("  two   words\n"), Some("two words".to_string()));
    assert_eq!(tidy_name("  \t\n"), None);
    assert_eq!(tidy_name("a\u{7}b"), Some("ab".to_string()));
    let long = "x".repeat(200);
    assert_eq!(tidy_name(&long).map(|name| name.chars().count()), Some(MOST_NAME));
}

#[test]
fn a_layout_is_written_and_read_back_and_what_a_newer_build_added_does_not_stop_it() {
    let now = live(7, vec![tab(10, cols(leaf(1), leaf(2), 0.3)), tab(11, leaf(3))], &[(1, "a")]);
    let mut layout = capture("round", &now);
    layout.window = Some(WindowState { x: 10.0, y: 20.0, width: 1000.0, height: 700.0, maximized: false });
    let text = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&text).unwrap();
    assert_eq!(back, layout);
    // A key that this build does not know is left out, and the rest is read.
    let with_extra = text.replacen('{', "{\"colour\":\"red\",", 1);
    let read: Layout = serde_json::from_str(&with_extra).unwrap();
    assert_eq!(read, layout);
    // A tab with no arrangement is no tab: reading it fails, and the caller keeps the entries that read (`config::read_what_can_be_read`).
    assert!(serde_json::from_str::<Layout>("{\"name\":\"x\",\"tabs\":[{\"focused\":1}]}").is_err());
}

// The window of a layout comes back inside the screens there are now (row 5). The place is one `WindowState::placed` finds; these are the cases of a monitor that went, a screen that became
// smaller or has another scale, and a window that was bigger than what is left. Screens are the work areas as the system tells them (x, y, width, height) in points.
mod fit {
    use super::*;

    const LEAST: (f32, f32) = (480.0, 320.0);

    fn window(x: f32, y: f32, width: f32, height: f32) -> WindowState {
        WindowState { x, y, width, height, maximized: false }
    }

    #[test]
    fn a_window_on_a_screen_that_is_still_there_stays_where_it_was() {
        let screens = [(0.0, 25.0, 1728.0, 1055.0), (1728.0, 0.0, 1920.0, 1080.0)];
        let (placed, on) = window(1900.0, 100.0, 1200.0, 800.0).placed(&screens, 0, LEAST).unwrap();
        assert_eq!((placed.x, placed.y, placed.width, placed.height), (1900.0, 100.0, 1200.0, 800.0));
        assert_eq!(on, 1);
    }

    #[test]
    fn a_monitor_that_went_puts_the_window_whole_in_the_middle_of_the_main_screen() {
        let screens = [(0.0, 25.0, 1728.0, 1055.0)];
        // It was on the second monitor, which is unplugged.
        let (placed, on) = window(2000.0, 100.0, 1200.0, 800.0).placed(&screens, 0, LEAST).unwrap();
        assert_eq!(on, 0);
        assert_eq!((placed.width, placed.height), (1200.0, 800.0));
        assert!((placed.x - 264.0).abs() < 0.01 && (placed.y - 152.5).abs() < 0.01, "in the middle: {placed:?}");
    }

    #[test]
    fn a_window_bigger_than_what_is_left_is_made_to_fit_and_not_below_the_least_it_works_at() {
        let small = [(0.0, 0.0, 1280.0, 720.0)];
        let (placed, _) = window(0.0, 0.0, 2400.0, 1400.0).placed(&small, 0, LEAST).unwrap();
        assert_eq!((placed.width, placed.height), (1280.0, 720.0));
        let tiny = [(0.0, 0.0, 400.0, 300.0)];
        let (placed, _) = window(0.0, 0.0, 900.0, 600.0).placed(&tiny, 0, LEAST).unwrap();
        assert_eq!((placed.width, placed.height), LEAST, "never smaller than the window can work at");
    }

    #[test]
    fn a_screen_whose_scale_changed_is_a_smaller_work_area_in_points() {
        // The same panel at 1x was 3456 by 2160 points; at 2x it is 1728 by 1080.
        let sharp = [(0.0, 25.0, 1728.0, 1055.0)];
        let (placed, _) = window(1400.0, 600.0, 2000.0, 1500.0).placed(&sharp, 0, LEAST).unwrap();
        assert!(placed.x >= 0.0 && placed.x + placed.width <= 1728.0, "inside across: {placed:?}");
        assert!(placed.y >= 25.0 && placed.y + placed.height <= 1080.0, "inside down: {placed:?}");
    }

    #[test]
    fn a_window_half_off_the_screen_is_pulled_back_whole_and_maximized_is_kept() {
        let screens = [(0.0, 0.0, 1920.0, 1080.0)];
        let mut hanging = window(1500.0, 800.0, 800.0, 600.0);
        hanging.maximized = true;
        let (placed, _) = hanging.placed(&screens, 0, LEAST).unwrap();
        assert_eq!((placed.x, placed.y), (1120.0, 480.0));
        assert!(placed.maximized);
    }

    #[test]
    fn no_screen_at_all_and_a_place_that_is_not_a_number_give_no_place() {
        assert!(window(0.0, 0.0, 800.0, 600.0).placed(&[], 0, LEAST).is_none());
        assert!(window(f32::NAN, 0.0, 800.0, 600.0).placed(&[(0.0, 0.0, 1920.0, 1080.0)], 0, LEAST).is_none());
    }
}

/// A small deterministic stream of numbers, so that a test that tries many arrangements says the same thing every time.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % below.max(1)
    }
}

/// A tree of the panes in `ids`, split this way and that, with shares that are not even.
fn tree_of(ids: &[u32], dice: &mut Dice) -> Node {
    match ids {
        [one] => leaf(*one),
        _ => {
            let (head, tail) = ids.split_at(1 + dice.next(ids.len() as u64 - 1) as usize);
            let share = 0.2 + dice.next(60) as f32 / 100.0;
            if dice.next(2) == 0 { cols(tree_of(head, dice), tree_of(tail, dice), share) } else { rows(tree_of(head, dice), tree_of(tail, dice), share) }
        }
    }
}

#[test]
fn whatever_is_asked_every_pane_that_is_open_is_in_exactly_one_tab_afterwards() {
    let mut dice = Dice(7);
    for round in 0..600 {
        // What is open: one to four tabs of one to four panes, half of them Threads with a session.
        let mut next = 1u32;
        let mut tabs = Vec::new();
        let mut sessions: Vec<(u32, String)> = Vec::new();
        for id in 0..1 + dice.next(4) {
            let count = 1 + dice.next(4) as u32;
            let ids: Vec<u32> = (next..next + count).collect();
            next += count;
            for pane in &ids {
                if dice.next(2) == 0 {
                    sessions.push((*pane, format!("s{pane}")));
                }
            }
            tabs.push(tab(100 + id, tree_of(&ids, &mut dice)));
        }
        let now = Live { run: 5, tabs, sessions: sessions.iter().cloned().collect() };
        let every: Vec<u32> = (1..next).collect();
        // The layout regroups some of them into tabs of its own, names two panes that are not open (one a Thread), and leaves some out.
        let mut named: Vec<u32> = every.iter().copied().filter(|_| dice.next(5) != 0).collect();
        named.push(900);
        named.push(901);
        let mut slots = Vec::new();
        let mut who: BTreeMap<u32, Who> = BTreeMap::new();
        for pane in &named {
            let session = if *pane == 901 { Some("ghost".to_string()) } else { sessions.iter().find(|(id, _)| id == pane).map(|(_, session)| session.clone()) };
            who.insert(*pane, Who { session, label: format!("pane {pane}") });
        }
        let groups = 1 + dice.next(3) as usize;
        for group in 0..groups {
            let ids: Vec<u32> = named.iter().copied().enumerate().filter(|(at, _)| at % groups == group).map(|(_, id)| id).collect();
            if ids.is_empty() {
                continue;
            }
            // One run in four was taken from another run of the server: only the Threads can be found.
            let run = if dice.next(4) == 0 { 4 } else { 5 };
            slots.push(Slot { root: tree_of(&ids, &mut dice).to_state(&|_| None), run, focused: ids[0], who: who.clone(), ..Slot::default() });
        }
        let layout = Layout { name: "x".into(), project: "/p".into(), tabs: slots, front: Some(0), window: None, automatic: false };
        let plan = super::plan(&layout, &now);
        let mut after: Vec<u32> = plan.tabs.iter().flat_map(|tab| tab.root.leaves()).collect();
        after.sort_unstable();
        assert_eq!(after, every, "round {round}: no pane is lost, made or doubled");
        assert!(plan.tabs.iter().all(|tab| tab.root.contains(tab.focused)), "round {round}: the keyboard is in a pane of its tab");
        assert!(plan.front.is_none_or(|front| front < plan.tabs.len()));
        let mut ids: Vec<u64> = plan.tabs.iter().filter_map(|tab| tab.id).collect();
        let before = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), before, "round {round}: a tab of the window is used once");
    }
}

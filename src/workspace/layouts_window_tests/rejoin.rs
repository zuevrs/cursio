//! Two stacks (tabs that hold several panes each) are compared and put back with words in the fields of their Threads, in windows of GPUI's test platform with stand-in panes: nothing is started, no agent
//! is run and no file is written. What is looked at is that each pane is the pane it was (the same terminal, the same words in its field), that no Thread is in two panes, where the tabs and the
//! keyboard are afterwards, and what the window would write for next time if it were written in the middle of a comparison. No test here pins a word, a size or a colour of the window.

use super::*;

/// The words in the fields of the Threads of `panes`, in that order.
pub(super) fn words_in(cx: &mut TestAppContext, view: &Entity<Workspace>, panes: &[PaneId]) -> Vec<String> {
    panes.iter().map(|pane| draft_of(cx, view, *pane)).collect()
}

/// Whether no session is in two panes of the window.
pub(super) fn no_session_twice(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    let sessions = cx.update(|cx| {
        let ws = view.read(cx);
        let places: Vec<usize> = (0..ws.tabs.len()).collect();
        ws.layout_live(&places, cx).sessions
    });
    sessions.values().collect::<std::collections::BTreeSet<_>>().len() == sessions.len()
}

/// Whether every pane that the window has is in one tab, tiled or floating, and in no more than one.
pub(super) fn each_pane_in_one_tab(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| {
        let ws = view.read(cx);
        let mut seen: Vec<PaneId> = ws.tabs.iter().flat_map(|tab| ws.float.panes(tab)).collect();
        seen.sort_unstable();
        let mut open: Vec<PaneId> = ws.panes.keys().copied().collect();
        open.sort_unstable();
        seen == open
    })
}

/// The share of the first pane of the tab at `place`, which a hand placed: it is kept through a comparison.
fn share_of(cx: &mut TestAppContext, view: &Entity<Workspace>, place: usize) -> f32 {
    cx.update(|cx| match &view.read(cx).tabs[place].root {
        Node::Split { ratio, .. } => *ratio,
        Node::Leaf(_) => 0.0,
    })
}

/// What the layout file would keep of each tab now: its name, the panes in its arrangement, and the panes that float over it.
fn saved_tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<(Option<String>, Vec<u32>, Vec<u32>)> {
    let state = cx.update(|cx| view.read(cx).state(cx));
    state.tabs.iter().map(|tab| (tab.name.clone(), panes_saved(&tab.root), tab.floats.iter().map(|float| float.pane).collect())).collect()
}

#[gpui_kit::test]
fn words_in_both_compared_threads_come_home_whole_when_the_row_was_rearranged_and_the_second_stack_was_picked_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3, 4], None), ("docs", &[5], None)], 0, false);
    for pane in [1, 2, 3, 4] {
        make_thread(cx, handle, &view, pane, pane);
        type_in(cx, handle, &view, pane, &format!("words {pane}"));
    }
    act(cx, handle, &view, |ws, _, _| {
        if let Node::Split { ratio, placed, .. } = &mut ws.tabs[0].root {
            *ratio = 0.3;
            *placed = true;
        }
    });
    let (home_ids, panes) = (tab_ids(cx, &view), identity(cx, &view));
    let (solo, pair, docs) = (tab_id(cx, &view, "solo"), tab_id(cx, &view, "pair"), tab_id(cx, &view, "docs"));

    // The first pane of the comparison is in the second stack, the other way round from the row.
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(3, 1, window, cx));
    assert!(compare_on(cx, &view));
    assert!(tabs(cx, &view).iter().any(|(_, panes)| *panes == vec![3, 1]), "the two stand side by side, the pane of the second stack first: {:?}", tabs(cx, &view));
    assert_eq!(identity(cx, &view), panes, "they are the same panes: none was made again");
    assert!(no_session_twice(cx, &view), "no Thread is in two panes");
    assert!(each_pane_in_one_tab(cx, &view), "each pane is in one tab and in no other");
    assert_eq!(words_in(cx, &view, &[1, 2, 3, 4]), ["words 1", "words 2", "words 3", "words 4"], "every field has its words while the two are side by side");

    // Meanwhile more is typed in both compared Threads and the row is rearranged: the last tab goes to the front, and the tab of the second stack to the end.
    type_in(cx, handle, &view, 3, " more");
    type_in(cx, handle, &view, 1, " more");
    act(cx, handle, &view, |ws, _, cx| {
        ws.move_tab(docs, 0, cx);
        let last = ws.tabs.len() - 1;
        ws.move_tab(pair, last, cx);
    });
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx), "a comparison was on");
    });

    assert!(!compare_on(cx, &view));
    assert_eq!(tabs(cx, &view), named_tabs(&[("docs", &[5]), ("solo", &[1, 2]), ("pair", &[3, 4])]), "each pane is in the tab it came from");
    let mut now_ids = tab_ids(cx, &view);
    assert_eq!(now_ids, [docs, solo, pair], "the tabs stand where the hand put them");
    now_ids.sort_unstable();
    let mut was_ids = home_ids.clone();
    was_ids.sort_unstable();
    assert_eq!(now_ids, was_ids, "with the numbers they had: no tab was made or lost");
    assert_eq!(identity(cx, &view), panes, "no pane was started, closed or made again");
    assert_eq!(words_in(cx, &view, &[1, 2, 3, 4]), ["words 1 more", "words 2", "words 3 more", "words 4"], "the words are where they were, with what was typed meanwhile");
    assert!(no_session_twice(cx, &view) && each_pane_in_one_tab(cx, &view));
    assert_eq!(front(cx, &view), (1, 1), "the tab that was in front is in front again, where the hand left it, with the keyboard in the pane that had it");
    assert!((share_of(cx, &view, 1) - 0.3).abs() < 0.001, "and the share that was placed is kept: {}", share_of(cx, &view, 1));
}

#[gpui_kit::test]
fn the_same_stacks_compared_and_put_back_again_and_again_make_no_copy_and_lose_no_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3, 4], None), ("docs", &[5, 6], None)], 0, false);
    for pane in [1, 2, 3, 4, 5] {
        make_thread(cx, handle, &view, pane, pane);
        type_in(cx, handle, &view, pane, &format!("words {pane}"));
    }
    let (home, home_ids, panes) = (tabs(cx, &view), tab_ids(cx, &view), identity(cx, &view));
    let words = ["words 1", "words 2", "words 3", "words 4", "words 5"];

    // A pair is begun and ended, then the other way round, then pairs of the other tabs; the same panes each time.
    for (first, second) in [(1, 3), (3, 1), (2, 5), (4, 2), (1, 5)] {
        act(cx, handle, &view, |ws, window, cx| ws.begin_compare(first, second, window, cx));
        assert!(compare_on(cx, &view), "{first} and {second} are side by side");
        assert!(no_session_twice(cx, &view) && each_pane_in_one_tab(cx, &view));
        act(cx, handle, &view, |ws, window, cx| {
            assert!(ws.end_compare(window, cx), "a comparison was on");
        });
        assert!(!act(cx, handle, &view, |ws, window, cx| ws.end_compare(window, cx)), "a second end finds nothing to put back");
        assert_eq!(tabs(cx, &view), home, "after {first} and {second}: every pane is in the tab it came from");
        assert_eq!(tab_ids(cx, &view), home_ids, "and no tab was made");
        assert_eq!(identity(cx, &view), panes);
        assert_eq!(words_in(cx, &view, &[1, 2, 3, 4, 5]), words);
        assert_eq!(front(cx, &view), (0, 1), "the tab that was in front is in front again");
    }

    // A pair is begun while another is on: the first is put back first, and nothing is in two places.
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(2, 5, window, cx));
    assert!(compare_on(cx, &view));
    assert!(tabs(cx, &view).iter().any(|(_, panes)| *panes == vec![2, 5]), "the second pair is side by side: {:?}", tabs(cx, &view));
    assert!(tabs(cx, &view).iter().any(|(name, panes)| name.as_deref() == Some("pair") && *panes == vec![3, 4]), "and the first pair is home");
    assert_eq!(identity(cx, &view), panes);
    assert!(no_session_twice(cx, &view) && each_pane_in_one_tab(cx, &view));
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx));
    });
    assert_eq!(tabs(cx, &view), home);
    assert_eq!(tab_ids(cx, &view), home_ids);
    assert_eq!(words_in(cx, &view, &[1, 2, 3, 4, 5]), words);
}

// Numbers that no other test gives a pane: a tab that is brought back is made with a pane that the session numbers from the start, and that must not be one of these.
const FIRST: PaneId = 9951;

#[gpui_kit::test]
fn a_tab_that_a_compared_pane_came_from_is_closed_and_brought_back_while_comparing_and_the_pane_goes_home_once(cx: &mut TestAppContext) {
    let (a, b, c, d, e) = (FIRST, FIRST + 1, FIRST + 2, FIRST + 3, FIRST + 4);
    let (_guard, handle, view) = scene(cx, &[("solo", &[a, b], None), ("pair", &[c], None), ("docs", &[d, e], None)], 0, false);
    // The programs of a closed tab are not kept, so that the tab is made again when it is brought back, and the folders are there for it.
    act(cx, handle, &view, |ws, _, cx| {
        ws.config.closed_tab_keep_secs = 0;
        for pane in [b, c, e] {
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(std::env::temp_dir()));
        }
    });
    make_thread(cx, handle, &view, a, a);
    type_in(cx, handle, &view, a, "first");
    make_thread(cx, handle, &view, d, d);
    type_in(cx, handle, &view, d, "second");
    let panes = identity(cx, &view);
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(a, d, window, cx));

    // The tab that the first pane came from is all the pane `b` now: it is closed, and brought back at once.
    let place = place_of(cx, &view, "solo");
    act(cx, handle, &view, |ws, window, cx| ws.close_tab_at(place, window, cx));
    assert!(tabs(cx, &view).iter().all(|(_, panes)| !panes.contains(&b)), "the pane went with its tab");
    act(cx, handle, &view, |ws, window, cx| ws.reopen_closed_tab(0, window, cx));
    assert!(compare_on(cx, &view), "the comparison goes on");
    assert!(each_pane_in_one_tab(cx, &view));

    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx), "a comparison was on");
    });
    assert!(!compare_on(cx, &view));
    let now = tabs(cx, &view);
    assert!(now.iter().any(|(name, panes)| name.as_deref() == Some("docs") && *panes == vec![d, e]), "the second pane is back in the tab it came from: {now:?}");
    assert!(now.iter().any(|(name, panes)| name.as_deref() == Some("pair") && *panes == vec![c]), "and so is the tab that was all the pane `c`");
    assert_eq!(now.iter().filter(|(_, panes)| panes.contains(&a)).count(), 1, "the first pane is in one tab: {now:?}");
    let kept = identity(cx, &view);
    for (pane, terminal) in &panes {
        if *pane != b {
            assert!(kept.contains(&(*pane, *terminal)), "pane {pane} is the program it was");
        }
    }
    assert_eq!(kept.len(), panes.len(), "the closed pane is gone, one pane was made for the tab that was brought back, and nothing else");
    assert!(each_pane_in_one_tab(cx, &view) && no_session_twice(cx, &view));
    assert_eq!(words_in(cx, &view, &[a, d]), ["first", "second"], "the words are where they were");
    let (at, keyboard) = front(cx, &view);
    let ((front_name, front_panes), open) = (tabs(cx, &view)[at].clone(), cx.update(|cx| view.read(cx).panes.contains_key(&keyboard)));
    assert!(open && front_panes.contains(&keyboard), "the keyboard is in a pane of the tab in front ({front_name:?}, {front_panes:?}): {keyboard}");
    assert_eq!(keyboard, a, "the tab that was in front is in front again, with the keyboard in the pane that was compared from it");
}

/// A hand that has taken up the chip of the tab `tab`, which stands at `at`.
fn gap_of(tab: u64, at: usize) -> crate::workspace::tab_gap::Gap {
    crate::workspace::tab_gap::Gap::new(tab, false, at, std::time::Instant::now())
}

#[gpui_kit::test]
fn a_tab_that_is_carried_when_the_comparison_ends_is_let_go_of_with_no_gap_left_and_nothing_lost(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3], None), ("docs", &[4, 5], None)], 0, false);
    let (home, panes) = (tabs(cx, &view), identity(cx, &view));
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 4, window, cx));
    let carried = cx.update(|cx| view.read(cx).tabs[view.read(cx).active].id);
    // The hand has taken up the chip of the comparison's tab, and the panes are put back by a key before it is let go (no frame is drawn in between).
    act(cx, handle, &view, |ws, window, cx| {
        ws.tab_gap = Some(gap_of(carried, ws.active));
        assert!(ws.carries_tab(), "a tab is carried");
        assert!(ws.end_compare(window, cx), "a comparison was on");
        // The hand is let go over a chip: the tab it carried is not there, so the drop moves nothing; the frame that follows has no tab carried.
        ws.drop_tab_on(carried, 0, cx);
        ws.end_tab_gap();
        assert!(ws.tab_gap.is_none() && !ws.carries_tab(), "the gap is gone");
    });
    assert_eq!(tabs(cx, &view), home, "every pane is in the tab it came from");
    assert_eq!(identity(cx, &view), panes, "and none was made or closed");
    assert!(each_pane_in_one_tab(cx, &view) && !compare_on(cx, &view));
}

#[gpui_kit::test]
fn a_tab_that_is_carried_while_a_comparison_begins_is_let_go_over_the_new_row_and_loses_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3], None), ("docs", &[4, 5], None)], 0, false);
    let (home, panes, docs) = (tabs(cx, &view), identity(cx, &view), tab_id(cx, &view, "docs"));
    // The hand has taken up the last chip, and the comparison begins by a key before it is let go: the row under the hand is another row, one tab shorter after the one that a pane was all of.
    act(cx, handle, &view, |ws, window, cx| {
        ws.tab_gap = Some(gap_of(docs, 2));
        ws.begin_compare(1, 3, window, cx);
        assert!(ws.carries_tab(), "the hand still holds the tab");
        // It is let go over the chip of a place that is not in the row any more, and then the frame draws.
        ws.drop_tab_on(docs, 9, cx);
        ws.end_tab_gap();
    });
    assert!(compare_on(cx, &view), "the comparison goes on");
    assert!(each_pane_in_one_tab(cx, &view) && no_session_twice(cx, &view));
    assert_eq!(identity(cx, &view), panes, "no pane was made or closed");
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx), "a comparison was on");
    });
    let (mut now, mut was) = (tabs(cx, &view), home);
    now.sort();
    was.sort();
    assert_eq!(now, was, "every pane is in the tab it came from, wherever the hand put the tab that it carried");
    assert!(!cx.update(|cx| view.read(cx).carries_tab()), "no tab is carried");
}

#[gpui_kit::test]
fn a_window_written_while_panes_are_compared_keeps_the_panes_that_floated_over_the_two_tabs_floating(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2, 3], None), ("pair", &[4, 5], None)], 0, false);
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out_at(3, Some(float::Corner::TopLeft), window, cx), "a pane of the first tab floats");
        assert!(ws.pop_out_at(5, Some(float::Corner::BottomLeft), window, cx), "and so does a pane of the second");
    });
    let at_rest = saved_tabs(cx, &view);
    assert_eq!(at_rest, vec![(Some("solo".to_string()), vec![1, 2], vec![3]), (Some("pair".to_string()), vec![4], vec![5])], "the file keeps a float as a float");
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 4, window, cx));
    assert!(compare_on(cx, &view));
    assert_eq!(saved_tabs(cx, &view), at_rest, "written in the middle of the comparison, the file is what the end would leave: the panes float again over the tabs they came back to");
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx));
    });
    assert_eq!(saved_tabs(cx, &view), at_rest, "and once the panes are home");
}

#[gpui_kit::test]
fn a_window_written_while_a_compared_pane_floats_over_the_comparison_keeps_every_pane_in_the_tab_it_came_from(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3], None), ("docs", &[4], None)], 0, false);
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    // In the comparison's tab the first pane is popped out, over the second.
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out_at(1, Some(float::Corner::TopRight), window, cx), "the pane floats over the other");
    });
    let saved = saved_tabs(cx, &view);
    let mut every: Vec<u32> = saved.iter().flat_map(|(_, tiled, floating)| tiled.iter().chain(floating)).copied().collect();
    every.sort_unstable();
    assert_eq!(every, [1, 2, 3, 4], "each pane is in the file once, and none is lost: {saved:?}");
    let home = |pane: u32| saved.iter().find(|(_, tiled, floating)| tiled.contains(&pane) || floating.contains(&pane)).and_then(|(name, ..)| name.clone());
    assert_eq!((home(1), home(3)), (Some("solo".to_string()), Some("pair".to_string())), "each compared pane is in the tab it came from: {saved:?}");
}

#[gpui_kit::test]
fn a_tab_that_was_all_one_compared_pane_has_its_mute_its_section_and_its_time_again_when_the_pane_goes_home(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1], None), ("pair", &[2, 3], None), ("docs", &[4], None)], 0, false);
    let solo = tab_id(cx, &view, "solo");
    act(cx, handle, &view, |ws, _, cx| {
        ws.mute_tab_of_pane_for_test(1, true, cx);
        ws.list.add("Review");
        assert!(ws.list.put(solo, Some("Review")), "the tab is in a section");
        ws.list.stamp(solo, 7);
    });
    let opened = cx.update(|cx| view.read(cx).list.opened_of(solo));
    assert!(opened.is_some(), "the list knows when the tab was first seen");
    assert!(cx.update(|cx| view.read(cx).pane_muted(1)), "the tab is muted");

    // Its pane is compared with a pane of another tab: the tab leaves the row with it, and the window is written and looked at meanwhile.
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 2, window, cx));
    assert!(compare_on(cx, &view));
    act(cx, handle, &view, |ws, _, cx| ws.touch(cx));
    let state = cx.update(|cx| view.read(cx).state(cx));
    assert!(state.muted.contains(&1), "a window written meanwhile keeps the tab muted: {:?}", state.muted);
    assert!(state.list_tabs.iter().any(|tab| tab.panes.contains(&1) && tab.section.as_deref() == Some("Review")), "and in its section: {:?}", state.list_tabs);
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx));
    });
    assert_eq!(tab_id(cx, &view, "solo"), solo, "the tab is made again with the number it had");
    let (muted, section, time) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.pane_muted(1), ws.list.section_of(solo).map(str::to_string), ws.list.opened_of(solo))
    });
    assert!(muted, "the tab is muted again: what it would tell the system is held back, as it was");
    assert_eq!(section.as_deref(), Some("Review"), "it is in its section again");
    assert_eq!(time, opened, "and it was first seen when it was");
}

#[gpui_kit::test]
fn the_side_panel_of_a_tab_that_was_all_one_compared_pane_is_as_wide_as_it_was_when_the_pane_goes_home(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1], None), ("pair", &[2, 3], None), ("docs", &[4], None)], 0, false);
    let width = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).files.width);
    // The panel of the tab in front is made wider than it begins.
    act(cx, handle, &view, |ws, _, _| {
        ws.follow_panel_memory();
        ws.files.width = Some(files_panel::Made::Share(0.3));
    });
    // The tab leaves the row with its pane, and the person has the panel another width beside the two panes.
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 2, window, cx));
    act(cx, handle, &view, |ws, _, _| {
        ws.follow_panel_memory();
        ws.files.width = Some(files_panel::Made::Share(0.4));
    });
    assert_eq!(width(cx), Some(files_panel::Made::Share(0.4)));
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx), "a comparison was on");
        ws.follow_panel_memory();
    });
    assert_eq!(width(cx), Some(files_panel::Made::Share(0.3)), "the tab that is in front again has the panel as wide as it left it");
}

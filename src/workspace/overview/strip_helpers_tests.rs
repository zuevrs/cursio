//! The group of a Manager's helpers in the strip along the top (`strip_helpers.rs`, b1693), in windows of GPUI's test platform with plain panes that say how they stand (no program starts, no
//! server is asked): the chip at the end of the group that counts the helpers that are folded, the list that a press opens and what its lines do, the tabs of the helpers that are quiet leaving the
//! strip while the ones that ask stay, the tab in front that never leaves, the keys that count the tabs that are in the strip, and the list at the side, which nests the rows itself and has no chip.

use super::trays::names_tests::{attach_seen_tab, pane_info, quiet_workspace, status_of};
use super::*;
use crate::config::TabsLayout;
use crate::wire::AgentState;
use crate::workspace::popover_kit::{self, click, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The animations of the window are over, and two frames are drawn: what changed is what the next read sees.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = std::time::Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A window of 1440 by 900 with a Manager in tab 0, in front, and a tab behind it for each of `states`, in the panes after the Manager's, each a helper of it that stands as its state says.
pub(super) fn strip_with(cx: &mut TestAppContext, manager: PaneId, states: &[AgentState], layout: TabsLayout) -> Opened {
    strip_of(cx, manager, states.iter().copied().map(Some).collect(), layout)
}

/// As `strip_with`, and a helper may be none: a pane that runs on and has said nothing, which is at rest. A helper that failed is one that nobody has looked at, which a failure that was seen is not
/// (it is over, as far as a tab goes).
fn strip_of(cx: &mut TestAppContext, manager: PaneId, states: Vec<Option<AgentState>>, layout: TabsLayout) -> Opened {
    strip_named(cx, manager, states, &[], layout)
}

/// As `strip_of`, and the helper at `at` is called `names[at]` where `names` has one (`helper N` where it has not).
fn strip_named(cx: &mut TestAppContext, manager: PaneId, states: Vec<Option<AgentState>>, names: &[&str], layout: TabsLayout) -> Opened {
    let names: Vec<String> = (0..states.len()).map(|at| names.get(at).map_or_else(|| format!("helper {at}"), |name| name.to_string())).collect();
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        let lead = pane_info(manager, "claude", Some(status_of(AgentState::Working, "Working", "lead the family", manager as u64)));
        attach_seen_tab(&mut ws, &lead, Some("manager"), window, cx);
        ws.session.set_manager(manager, true);
        for (at, state) in states.iter().enumerate() {
            let pane = manager + 1 + at as PaneId;
            let status = state.map(|state| {
                let words = match state {
                    AgentState::Waiting => "Needs approval: Run cargo test",
                    AgentState::Error => "Build failed",
                    _ => "Finished",
                };
                status_of(state, words, "Run the tests", pane as u64)
            });
            let helper = pane_info(pane, "claude", status);
            attach_seen_tab(&mut ws, &helper, Some(&names[at]), window, cx);
            if matches!(state, Some(AgentState::Error))
                && let Some(helper) = ws.panes.get_mut(&pane)
            {
                helper.attention = true;
            }
            ws.session.set_parent_pane(pane, manager);
        }
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(opened.1, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1440.0), gpui_kit::px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, opened.1);
    opened
}

/// What the strip shows now, as the window's keys and its draw both ask.
fn items(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> Vec<tabs::Item> {
    cx.update(|cx| workspace.read(cx).strip_items())
}

/// The places of the tabs that the strip draws a chip for.
fn tabs_drawn(cx: &mut TestAppContext, opened: &Opened) -> Vec<usize> {
    let mut drawn: Vec<usize> = spots(cx, opened.1, "tab-").keys().filter_map(|name| name.strip_prefix("tab-")?.parse().ok()).collect();
    drawn.sort_unstable();
    drawn
}

/// The person folds the helpers of the Manager that began them from `manager`, as the line of the list does.
fn fold(cx: &mut TestAppContext, opened: &Opened, manager: PaneId, folded: bool) {
    cx.update(|cx| opened.2.update(cx, |ws, cx| ws.toggle_family((None, manager), !folded, cx)));
    settle(cx, opened.1);
}

fn report(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> String {
    cx.update(|cx| workspace.read(cx).strip_helpers_report(cx))
}

#[gpui_kit::test]
fn a_manager_whose_helpers_have_tabs_has_one_chip_at_the_end_of_its_group_that_counts_the_folded_ones(cx: &mut TestAppContext) {
    use AgentState::*;
    let opened = strip_with(cx, 62100, &[Waiting, Working, Done], TabsLayout::Horizontal);
    let chips = spots(cx, opened.1, "strip-helpers-");
    assert!(chips.contains_key("strip-helpers-0"), "the Manager's group has the chip: {:?}", chips.keys().collect::<Vec<_>>());
    assert_eq!(chips.len(), 1, "one chip, and no dot or number on it for the helper that asks: that helper is a tab of the group: {:?}", chips.keys().collect::<Vec<_>>());
    let tabs = spots(cx, opened.1, "tab-");
    let (manager, asks, unseen, chip) = (tabs["tab-0"], tabs["tab-1"], tabs["tab-3"], chips["strip-helpers-0"]);
    assert!(manager[0] < asks[0] && asks[0] < unseen[0] && unseen[0] < chip[0], "the Manager's tab, the helpers that stay, then the chip: {manager:?} {asks:?} {unseen:?} {chip:?}");
    assert!(report(cx, &opened).contains("strip helpers: manager (3 helpers, 1 ask, folded true, 1 behind it)"), "{}", report(cx, &opened));
    assert_eq!(tabs_drawn(cx, &opened), [0, 1, 3], "the helper that only works is behind the chip; the one that asks and the one that finished unseen keep their tabs");
}

#[gpui_kit::test]
fn a_manager_that_began_nothing_has_no_chip_and_a_helper_has_none(cx: &mut TestAppContext) {
    let alone = strip_with(cx, 62110, &[], TabsLayout::Horizontal);
    assert!(spots(cx, alone.1, "strip-helpers-").is_empty(), "no helper in this window: nothing to count");
    assert!(report(cx, &alone).is_empty());
}

#[gpui_kit::test]
fn the_tabs_of_helpers_that_are_quiet_leave_the_strip_when_folded_and_the_one_that_asks_stays(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 62120;
    let opened = strip_with(cx, manager, &[Waiting, Working, Working], TabsLayout::Horizontal);
    fold(cx, &opened, manager, true);
    assert_eq!(items(cx, &opened), [tabs::Item::Tab(0), tabs::Item::Tab(1), tabs::Item::Helpers { head: 0, tabs: vec![2, 3], stand: vec![1], chip: true }], "the helper that asks, and the chip last");
    assert_eq!(tabs_drawn(cx, &opened), [0, 1], "the two that work have no chip of their own in the row");
    assert!(report(cx, &opened).contains("strip helpers: manager (3 helpers, 1 ask, folded true, 2 behind it)"), "{}", report(cx, &opened));
    fold(cx, &opened, manager, false);
    assert_eq!(tabs_drawn(cx, &opened), [0, 1, 2, 3], "opened by hand they are all back");
    assert_eq!(items(cx, &opened).iter().filter(|item| matches!(item, tabs::Item::Helpers { .. })).count(), 1, "and the chip stays, for it is the way to the list");
}

#[gpui_kit::test]
fn a_helper_that_only_works_is_behind_the_chip_and_one_that_finished_is_never_put_away_by_itself(cx: &mut TestAppContext) {
    use AgentState::*;
    let opened = strip_with(cx, 62130, &[Working, Done], TabsLayout::Horizontal);
    assert_eq!(tabs_drawn(cx, &opened), [0, 2], "one works and one finished: the strip folds the line, and what finished still wants a look");
    // One window at a time: the lock of the windows is held by the one that is open.
    drop(opened);
    // The list's rule: what finished stands as an ending nobody has looked at, which wants a look, so no fold of its own leaves it out.
    let finished = strip_with(cx, 62140, &[Done, Done], TabsLayout::Horizontal);
    assert_eq!(tabs_drawn(cx, &finished), [0, 1, 2], "what finished wants a look and stays");
    assert!(report(cx, &finished).contains("0 behind it"), "{}", report(cx, &finished));
    assert!(!spots(cx, finished.1, "strip-helpers-").contains_key("strip-helpers-0"), "nothing is folded and the person has not opened the line: no chip, the helpers are the group");
}

#[gpui_kit::test]
fn one_helper_that_asks_does_not_bring_the_others_out_of_the_chip(cx: &mut TestAppContext) {
    use AgentState::*;
    // His A1146c: five helpers, one of them asks, and the strip was six tabs and `6 v`. The family is the Manager, its chip and the one that asks.
    let opened = strip_with(cx, 62135, &[Working, Working, Waiting, Working, Working], TabsLayout::Horizontal);
    assert_eq!(tabs_drawn(cx, &opened), [0, 3], "the Manager and the helper that asks");
    assert!(report(cx, &opened).contains("strip helpers: manager (5 helpers, 1 ask, folded true, 4 behind it)"), "{}", report(cx, &opened));
    let order: Vec<_> = items(cx, &opened);
    assert_eq!(order.len(), 3, "{order:?}");
    assert_eq!(crate::tabs::family_runs(&order), vec![(0, 2)], "and they are one run: the Manager's tab, the helper's tab, the chip");
}

#[gpui_kit::test]
fn a_line_of_helpers_that_have_said_nothing_is_folded_by_itself_and_the_chip_still_counts_them(cx: &mut TestAppContext) {
    let opened = strip_of(cx, 62145, vec![None, None], TabsLayout::Horizontal);
    assert_eq!(items(cx, &opened), [tabs::Item::Tab(0), tabs::Item::Helpers { head: 0, tabs: vec![1, 2], stand: vec![], chip: true }], "nobody said anything: their tabs are behind the chip");
    assert_eq!(tabs_drawn(cx, &opened), [0]);
    assert!(report(cx, &opened).contains("strip helpers: manager (2 helpers, 0 ask, folded true, 2 behind it)"), "{}", report(cx, &opened));
    assert!(spots(cx, opened.1, "strip-helpers-").contains_key("strip-helpers-0"), "and the chip is the way to them");
}

#[gpui_kit::test]
fn the_tab_in_front_is_never_put_away_and_goes_back_behind_the_chip_when_it_is_left(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 62150;
    let opened = strip_with(cx, manager, &[Working, Working], TabsLayout::Horizontal);
    fold(cx, &opened, manager, true);
    assert_eq!(tabs_drawn(cx, &opened), [0], "both helpers are behind the chip");
    cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.select_tab_at(2, window, cx))).expect("the window is open");
    settle(cx, opened.1);
    assert_eq!(tabs_drawn(cx, &opened), [0, 2], "the helper that is in front is in the strip: where the keyboard is is to be seen");
    cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.select_tab_at(0, window, cx))).expect("the window is open");
    settle(cx, opened.1);
    assert_eq!(tabs_drawn(cx, &opened), [0], "left again, it goes behind the chip");
}

#[gpui_kit::test]
fn the_keys_count_the_tabs_of_the_strip_and_not_the_ones_behind_the_chip(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 62160;
    let opened = strip_with(cx, manager, &[Waiting, Working], TabsLayout::Horizontal);
    fold(cx, &opened, manager, true);
    let (order, folded) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.strip_key_order(), (0..ws.tabs.len()).map(|ix| ws.tab_folded(ix)).collect::<Vec<_>>())
    });
    assert_eq!(order, [0, 1], "⌘1 and ⌘2 go to the Manager and to the helper that asks");
    assert_eq!(folded, [false, false, true], "the helper that works is out of the strip as a folded project's tab is");
}

#[gpui_kit::test]
fn a_press_on_the_chip_opens_a_list_of_the_helpers_in_the_order_of_need_and_a_line_brings_one_to_the_front(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 62170;
    let opened = strip_with(cx, manager, &[Working, Done, Waiting, Error], TabsLayout::Horizontal);
    assert!(!report(cx, &opened).contains("menu: open"), "the list is not there until it is asked for");
    click(cx, opened.1, "strip-helpers-", "strip-helpers-0");
    settle(cx, opened.1);
    assert!(report(cx, &opened).contains("strip helpers menu: open"), "{}", report(cx, &opened));
    let mut rows: Vec<(f32, usize)> = spots(cx, opened.1, "strip-helpers-row-")
        .iter()
        .map(|(name, at)| (at[1], name.rsplit('-').next().and_then(|ix| ix.parse().ok()).expect("a row is named for its tab")))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let order: Vec<usize> = rows.into_iter().map(|(_, ix)| ix).collect();
    assert_eq!(order, [3, 4, 2, 1], "what asks stands first, then what failed, then what finished, and what carries on last");
    click(cx, opened.1, "strip-helpers-row-", "strip-helpers-row-1");
    settle(cx, opened.1);
    assert_eq!(cx.update(|cx| opened.2.read(cx).active), 1, "the line brought that helper's tab to the front");
    assert!(!report(cx, &opened).contains("menu: open"), "and the list is put away");
}

#[gpui_kit::test]
fn the_last_line_of_the_list_shows_the_quiet_helpers_in_the_strip_and_folds_them_away_again(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 62180;
    let opened = strip_with(cx, manager, &[Working, Working], TabsLayout::Horizontal);
    assert_eq!(tabs_drawn(cx, &opened), [0], "the helpers that work are behind the chip until the person opens the line");
    click(cx, opened.1, "strip-helpers-", "strip-helpers-0");
    settle(cx, opened.1);
    click(cx, opened.1, "strip-helpers-fold", "strip-helpers-fold");
    settle(cx, opened.1);
    assert_eq!(tabs_drawn(cx, &opened), [0, 1, 2], "the line shows them");
    let kept = cx.update(|cx| opened.2.read(cx).files.card.family_open.get(&(None, manager)).copied());
    assert_eq!(kept, Some(true), "and what was chosen is the list's and the Sessions panel's own memory, by the pane that began them");
    click(cx, opened.1, "strip-helpers-", "strip-helpers-0");
    settle(cx, opened.1);
    click(cx, opened.1, "strip-helpers-fold", "strip-helpers-fold");
    settle(cx, opened.1);
    assert_eq!(tabs_drawn(cx, &opened), [0], "the same line puts them away again");
}

#[gpui_kit::test]
fn a_second_press_on_the_chip_puts_the_list_away(cx: &mut TestAppContext) {
    use AgentState::*;
    let opened = strip_with(cx, 62190, &[Waiting, Working], TabsLayout::Horizontal);
    click(cx, opened.1, "strip-helpers-", "strip-helpers-0");
    settle(cx, opened.1);
    assert!(report(cx, &opened).contains("strip helpers menu: open"));
    click(cx, opened.1, "strip-helpers-", "strip-helpers-0");
    settle(cx, opened.1);
    assert!(!report(cx, &opened).contains("menu: open"), "the chip that opened the list puts it away");
}

#[gpui_kit::test]
fn the_list_at_the_side_nests_the_rows_itself_and_the_strip_has_no_chip_for_it(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 62200;
    let opened = strip_with(cx, manager, &[Waiting, Working], TabsLayout::Vertical);
    fold(cx, &opened, manager, true);
    assert!(report(cx, &opened).is_empty(), "{}", report(cx, &opened));
    assert!(items(cx, &opened).iter().all(|item| matches!(item, tabs::Item::Tab(_))), "no chip, and every tab is in the items");
}

#[test]
fn a_chip_that_was_drawn_is_told_by_its_width_for_the_words_it_had_and_for_no_others() {
    // The strip shares its room out once the chips have theirs, and what the words of a chip come to is for the person's language to say (his A1146, the bar pack): the room the chip took when
    // it was drawn is the room it takes, until its words change; a guess that stood 8 points over put his case into cells at 1100 points.
    let moves = crate::workspace::strip_moves::StripMoves::default();
    assert_eq!(moves.chip_width(7, "+2"), None, "a chip that was never drawn is guessed");
    moves.chip_drawn(7, "+2", 112.0);
    assert_eq!(moves.chip_width(7, "+2"), Some(112.0));
    assert_eq!(moves.chip_width(7, "+3"), None, "other words, other width");
    assert_eq!(moves.chip_width(7, ""), None, "a chevron alone, another width");
    assert_eq!(moves.chip_width(8, "+2"), None, "another Manager's chip");
    moves.chip_drawn(7, "+3", 120.0);
    assert_eq!(moves.chip_width(7, "+3"), Some(120.0));
    assert_eq!(moves.chip_width(7, "+2"), None, "the last drawing is the one told");
}

// ---- the family and its list (his A1176c: «не нравится также как выглядит когда агент запускает агента») ----

#[test]
fn every_helper_has_one_word_for_how_it_stands_and_one_at_rest_or_over_has_one_too() {
    use crate::mark::Status;
    use crate::rail::Look;
    // The first line of his list was a dot and a name and said nothing of what the helper did or whether it was quiet. The words are the tab's and the Sessions panel's own: what is read here is that
    // every state has one, that the three that want a look are told apart from each other and from the one that has said nothing, and never what the words are.
    let word = |status: Option<Status>, look: Look| crate::workspace::strip_helpers::helper_word(status, look);
    let (asks, failed, works, rests) = (word(Some(Status::Needs), Look::Waiting), word(Some(Status::Failed), Look::Error), word(Some(Status::Working), Look::Working), word(None, Look::Idle));
    for (name, words) in [("asks", asks), ("failed", failed), ("works", works), ("rests", rests), ("limit", word(Some(Status::Limit), Look::Error)), ("done", word(Some(Status::Unseen), Look::Done))] {
        assert!(!words.trim().is_empty(), "{name} has a word");
    }
    let told = [asks, failed, works, rests];
    for (at, one) in told.iter().enumerate() {
        assert!(told.iter().skip(at + 1).all(|other| other != one), "{told:?}: the states that want a look, work and rest are each said by a word of their own");
    }
    assert_eq!(word(None, Look::Done), word(Some(Status::Unseen), Look::Done), "a helper that finished says one word whether it was seen or not");
    assert_eq!(word(None, Look::Error), failed, "a failure that was seen is still a failure, not a helper at rest");
}

#[gpui_kit::test]
fn the_line_that_shows_the_quiet_helpers_is_ticked_while_they_are_in_the_strip_and_is_no_chevron(cx: &mut TestAppContext) {
    use AgentState::*;
    // His A1176c: the last line of the list was the words and a chevron that turned over, which read as an open fold of the list above it when it is the very switch that puts the quiet helpers in
    // the strip. It is a line of a menu that is a setting now: the same words either way, with a tick while the quiet helpers are in the strip.
    let manager = 62210;
    let opened = strip_with(cx, manager, &[Working, Working], TabsLayout::Horizontal);
    click(cx, opened.1, "strip-helpers-", "strip-helpers-0");
    settle(cx, opened.1);
    assert!(spots(cx, opened.1, "strip-helpers-tick").is_empty(), "the quiet helpers are behind the chip: the line is not ticked");
    click(cx, opened.1, "strip-helpers-fold", "strip-helpers-fold");
    settle(cx, opened.1);
    click(cx, opened.1, "strip-helpers-", "strip-helpers-0");
    settle(cx, opened.1);
    assert!(spots(cx, opened.1, "strip-helpers-tick").contains_key("strip-helpers-tick"), "the quiet helpers are in the strip: the line is ticked");
}

/// The width of the list of the helpers that a press on the chip of `manager` opens, when the helpers are called `names`: the width of its lines, which are the width of the list. The helpers work and
/// none asks, so they are folded behind the chip: a helper that asks stands in the group as a tab of its own, and a group whose helpers all ask has nothing behind a chip and none to press.
fn list_width(cx: &mut TestAppContext, manager: PaneId, names: &[&str]) -> f32 {
    let opened = strip_named(cx, manager, vec![Some(AgentState::Working); names.len()], names, TabsLayout::Horizontal);
    click(cx, opened.1, "strip-helpers-", "strip-helpers-0");
    settle(cx, opened.1);
    let rows = spots(cx, opened.1, "strip-helpers-row-");
    assert!(!rows.is_empty(), "the list is open: {:?}", spots(cx, opened.1, "strip-helpers-").keys().collect::<Vec<_>>());
    let (least, widest) = rows.values().map(|row| row[2]).fold((f32::MAX, 0.0), |(least, widest), width| (least.min(width), f32::max(widest, width)));
    assert!((widest - least).abs() <= 0.6, "the lines of one list are as wide as one another: {least} and {widest}");
    widest
}

#[gpui_kit::test]
fn the_list_is_as_wide_as_its_longest_line_and_not_padded_to_a_least_width(cx: &mut TestAppContext) {
    // His A1176c, the fault he SAW: two lines in a list 530 pixels wide (265 points: `MENU_LEAST`, a least width that the list was padded to, so a short name and a short word left the right half
    // of it empty). The width is what the longest line needs, so a list of short names is narrower than a list with a long one; with the old least both would have been the same.
    let short = list_width(cx, 62220, &["fix", "docs"]);
    let long = list_width(cx, 62221, &["review the whole of the settings page again and again", "docs"]);
    assert!(short < long, "a list of short names is narrower than one with a long name, as the width is the longest line's: {short} and {long}");
}

#[gpui_kit::test]
fn the_chip_of_a_family_is_quiet_and_has_no_dot_for_the_helper_that_asks_for_that_helper_is_a_tab_of_the_group(cx: &mut TestAppContext) {
    use AgentState::*;
    // His A1176c: «ONE quiet chip». The loader that it wore while helpers worked and none asked is gone: what they do is in the list, one word a line. The dot and the number of the helpers that ask went
    // with the redone group: a helper that asks stands in the group as a tab of its own, so the chip said it a second time.
    let working = strip_with(cx, 62230, &[Working, Working], TabsLayout::Horizontal);
    let chips = spots(cx, working.1, "strip-helpers-");
    assert!(chips.contains_key("strip-helpers-0"), "the chip is there");
    assert!(!chips.keys().any(|name| name.contains("asking") || name.contains("busy")), "nobody asks: the chip has no dot and no loader: {:?}", chips.keys().collect::<Vec<_>>());
    drop(working);
    let asking = strip_with(cx, 62240, &[Waiting, Working], TabsLayout::Horizontal);
    assert!(!spots(cx, asking.1, "strip-helpers-").contains_key("strip-helpers-asking-0"), "a helper asks: it is a tab of the group and the chip has no number for it");
    assert!(spots(cx, asking.1, "tab-").contains_key("tab-1"), "the one that asks has its tab");
}

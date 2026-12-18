//! The helpers of a Manager in the vertical list (`design38_helpers_fold`, Form B): each is a row of its own, 16 points in and 32 high, under the row of its Manager
//! wherever its tab stands; the Manager's row says how many helpers it has and how many ask; a press on the chevron under the pointer folds the whole line (all but the tab in
//! front, the ones that ask too: the row keeps saying how many do), and the fold is the Sessions panel's own memory (`Card.family_open`). A window of GPUI's test platform with stand-in panes whose agents are set as the
//! server tells them; what stands under what is `sidebar/nest_tests.rs`.

use super::popover_kit::{click, spots};
use super::tab_list_rows_tests::{agent, middle_of, open, point_at, set, Opened};
use super::*;
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const MANAGER: PaneId = 31001;
const NOTES: PaneId = 31002;
const SCOUT: PaneId = 31003;
const BUILDER_A: PaneId = 31004;
const BUILDER_B: PaneId = 31005;
const BUILDER_C: PaneId = 31006;
const TESTS: PaneId = 31007;
const DOCS: PaneId = 31008;
const LINT: PaneId = 31009;
const REVIEWER: PaneId = 31010;
const HELPERS: [PaneId; 8] = [SCOUT, BUILDER_A, BUILDER_B, BUILDER_C, TESTS, DOCS, LINT, REVIEWER];

/// A Manager in front (the first tab), a Terminal called `notes` after it, and the eight helpers that it began, each in a tab of its own: two ask (`tests`, the
/// tab 6, and `reviewer`, the tab 9), four work and two are quiet. The tabs are 0 to 9 in the order of this list.
fn crowd(cx: &mut TestAppContext) -> Opened {
    let tabs = [
        (MANAGER, "claude"),
        (NOTES, "notes"),
        (SCOUT, "scout"),
        (BUILDER_A, "builder-a"),
        (BUILDER_B, "builder-b"),
        (BUILDER_C, "builder-c"),
        (TESTS, "tests"),
        (DOCS, "docs"),
        (LINT, "lint"),
        (REVIEWER, "reviewer"),
    ];
    let opened = open(cx, &tabs, false);
    let view = opened.2.clone();
    cx.update(|cx| {
        for helper in HELPERS {
            view.read(cx).session.set_parent_pane(helper, MANAGER);
        }
    });
    set(cx, &view, MANAGER, agent(AgentState::Working, Some("Leading the release")));
    for helper in [BUILDER_A, BUILDER_B, BUILDER_C, DOCS] {
        set(cx, &view, helper, agent(AgentState::Working, Some("Writing")));
    }
    for helper in [TESTS, REVIEWER] {
        set(cx, &view, helper, agent(AgentState::Waiting, Some("Run the tests before I merge? (y/n)")));
    }
    opened
}

/// The tabs that a frame draws a row for, top to bottom, with where each stands.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(usize, [f32; 4])> {
    let mut rows: Vec<(usize, [f32; 4])> =
        spots(cx, handle, "side-tab-").into_iter().filter_map(|(name, at)| Some((name.strip_prefix("side-tab-")?.parse().ok()?, at))).collect();
    rows.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]));
    rows
}

/// The places of the tabs that a frame draws a row for, top to bottom.
fn drawn_order(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    drawn(cx, handle).into_iter().map(|(place, _)| place).collect()
}

/// The numbers of the rows that have a mark of this word (`count`, `asking`, `chevron`) in a frame drawn now.
fn marked(cx: &mut TestAppContext, handle: AnyWindowHandle, word: &str) -> Vec<String> {
    let prefix = format!("side-nest-{word}-");
    spots(cx, handle, "side-nest-").into_keys().filter_map(|name| name.strip_prefix(&prefix).map(str::to_string)).collect()
}

fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_sidebar(cx))
}

/// The line that `describe` gives for the row of the tab at `place`.
fn line_of(said: &str, place: usize) -> String {
    let start = format!("row {place} ");
    said.lines().map(str::trim).find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("no row {place} in:\n{said}")).to_string()
}

/// What the memory of the fold says for the Manager, which the Sessions panel keeps its own fold of the same helpers by.
fn remembered(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<bool> {
    cx.update(|cx| view.read(cx).files.card.family_open.get(&(None, MANAGER)).copied())
}

#[gpui_kit::test]
fn the_helpers_stand_under_their_manager_16_points_in_on_rows_of_one_height_wherever_their_tabs_are(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = crowd(cx);
    let rows = drawn(cx, handle);
    // The Terminal that stands between the Manager and its helpers in the row of tabs is listed after them: they hang from their Manager.
    let order: Vec<usize> = rows.iter().map(|(place, _)| *place).collect();
    assert_eq!(order, [0, 2, 3, 4, 5, 6, 7, 8, 9, 1], "the helpers are right under the Manager, and the tab between them is after them");
    for pair in rows.windows(2) {
        let pitch = pair[1].1[1] - pair[0].1[1];
        let row = crate::scale::row_height(crate::scale::Row::Tab);
        assert!((pitch - row).abs() < 0.5, "a helper's row is as high as every row, {row} points: {pitch} between {} and {}", pair[0].0, pair[1].0);
    }
    let piles = spots(cx, handle, "side-pile-");
    let x = |place: usize| piles[&format!("side-pile-{place}")][0];
    for helper in 2..=9 {
        assert!((x(helper) - x(0) - 16.0).abs() < 0.5, "the mark of the helper in tab {helper} stands 16 points in: {} against {}", x(helper), x(0));
    }
    assert!((x(1) - x(0)).abs() < 0.5, "the Terminal is no helper and stands where the Manager does");
}

#[gpui_kit::test]
fn the_row_of_the_manager_says_how_many_helpers_it_has_and_how_many_ask_and_no_other_row_does(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = crowd(cx);
    assert_eq!(marked(cx, handle, "count"), ["0"], "the Manager's row has the count, and no other");
    assert_eq!(marked(cx, handle, "asking"), ["0"], "and the number of the ones that ask, for it alone");
    let said = described(cx, &view);
    // Mended to the new fact (his A992, H2): the dump says the count in the words the row does, `8 helpers`, and not `helpers 8` after a branch sign.
    assert!(line_of(&said, 0).ends_with("| 8 helpers, 2 ask"), "the Manager has 8 helpers and 2 of them ask:\n{said}");
    for helper in 2..=9 {
        assert!(line_of(&said, helper).ends_with("| helper"), "the tab {helper} is a helper:\n{said}");
    }
    let notes = line_of(&said, 1);
    assert!(!notes.contains("helper"), "the Terminal is neither: {notes}");
    // Nobody asks: the number and its dot are gone, the count stays.
    set(cx, &view, TESTS, agent(AgentState::Working, Some("Running")));
    set(cx, &view, REVIEWER, agent(AgentState::Working, Some("Reading")));
    assert_eq!(marked(cx, handle, "count"), ["0"]);
    assert_eq!(marked(cx, handle, "asking"), Vec::<String>::new(), "no helper asks, so the row says no number");
    assert!(line_of(&described(cx, &view), 0).ends_with("| 8 helpers"), "{}", described(cx, &view));
}

#[gpui_kit::test]
fn a_helper_has_no_branch_sign_before_its_name_and_its_mark_says_who_began_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = crowd(cx);
    let marks = spots(cx, handle, "side-kid-");
    let mut places: Vec<usize> = marks.keys().filter_map(|name| name.strip_prefix("side-kid-")?.parse().ok()).collect();
    places.sort_unstable();
    assert_eq!(places, [2, 3, 4, 5, 6, 7, 8, 9], "the helpers say who began them, and the Manager and the Terminal do not");
    for (name, at) in &marks {
        // MENDED to the new fact: the mark of a row is the fan of its cards (`sidebar::fan`), in a column as wide as the widest of the list, and no longer the 20 points of a disc.
        assert!(at[2] >= crate::sidebar::fan::MARK - 0.5, "{name} is the mark of the row (a card at the least), not the 12 of a branch sign: {at:?}");
    }
}

/// The press of the chevron is one call; a script's window test of the call itself, with no pointer in it (`the_chevron_...` is the press).
#[gpui_kit::test]
fn the_fold_of_a_family_puts_away_the_whole_line_and_is_the_memory_the_sessions_panel_reads(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = crowd(cx);
    assert_eq!(drawn_order(cx, handle), [0, 2, 3, 4, 5, 6, 7, 8, 9, 1], "every helper is listed to begin with: not all of them are at rest");
    assert_eq!(remembered(cx, &view), None, "nothing was chosen");
    // Folded: none of the helpers is listed, the two that ask with the rest (it used to keep those two, so a person could not fold the whole line), and the Terminal is where it was.
    // The row still says how many ask (`the_row_of_the_manager_says_how_many_helpers_it_has_and_how_many_ask_and_no_other_row_does`, `tab_list_chevron_tests`).
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_family((None, MANAGER), false, cx)));
    assert_eq!(drawn_order(cx, handle), [0, 1], "the two that ask are put away with the rest");
    assert_eq!(marked(cx, handle, "asking"), ["0"], "and the Manager's row says that two of them ask");
    assert_eq!(remembered(cx, &view), Some(false), "the person chose to fold, which is what the Sessions panel reads for the same helpers");
    // A helper that begins to ask does not come back into the folded family: the line opens when the person opens it.
    set(cx, &view, DOCS, agent(AgentState::Waiting, Some("Allow the edit?")));
    assert_eq!(drawn_order(cx, handle), [0, 1], "a helper that waits does not open a line that the person folded");
    assert_eq!(marked(cx, handle, "asking"), ["0"]);
    // Opened again: all of them.
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_family((None, MANAGER), true, cx)));
    assert_eq!(drawn_order(cx, handle), [0, 2, 3, 4, 5, 6, 7, 8, 9, 1]);
    assert_eq!(remembered(cx, &view), Some(true));
}

#[gpui_kit::test]
fn the_chevron_is_under_the_pointer_only_and_a_press_on_it_folds_the_helpers_and_a_second_press_lists_them_all(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = crowd(cx);
    // The Terminal is the tab in front, so that a press that picked the Manager's row would be seen.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(1, window, cx))).expect("the window is open");
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "at rest no row has a chevron");
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    assert_eq!(marked(cx, handle, "chevron"), ["0"], "the Manager's row under the pointer has its chevron, and no other row");
    click(cx, handle, "side-nest-", "side-nest-chevron-0");
    // Mended to the new fact: the press folds the whole line, the two that ask with it; it kept them under the row.
    assert_eq!(drawn_order(cx, handle), [0, 1], "the press folded the family to the Manager's row");
    assert_eq!(cx.update(|cx| view.read(cx).active), 1, "and it did not pick the row it is in: the press was the chevron's");
    let said = described(cx, &view);
    assert!(line_of(&said, 0).ends_with("| 8 helpers, 2 ask [folded, 8 away]"), "the row says how many it put away, and still counts them all and how many ask:\n{said}");
    assert_eq!(remembered(cx, &view), Some(false));
    click(cx, handle, "side-nest-", "side-nest-chevron-0");
    assert_eq!(drawn_order(cx, handle), [0, 2, 3, 4, 5, 6, 7, 8, 9, 1], "a second press lists them all again");
    assert!(line_of(&described(cx, &view), 0).ends_with("| 8 helpers, 2 ask"), "and the row no longer says it is folded");
    assert_eq!(remembered(cx, &view), Some(true));
    point_at(cx, handle, 900.0, 600.0);
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "the pointer is away and so is the chevron");
    assert_eq!(marked(cx, handle, "count"), ["0"], "the count is not the pointer's");
}

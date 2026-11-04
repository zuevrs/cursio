//! A project's heading folds on a press (`build130_tab_list_one_list`, group 5, his A555 «формат скрытий и отображения не как рекс»): the press puts away
//! the quiet tabs of the project but the one in front and the ones that wait for the person, a second press lists them all again, the chevron that says
//! so is drawn under the pointer only, and the fold is the layout's own (`State.folded`, which the strip's chips share). A window of GPUI's test
//! platform with stand-in panes whose agents are set as the server tells them; the rule of what stays is `sidebar/fold_tests.rs`.

use super::popover_kit::{click, spots};
use super::tab_list_rows_tests::{agent, middle_of, open, point_at, set, Opened};
use super::*;
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FRONT: PaneId = 9301;
const AT_WORK: PaneId = 9302;
const ASKS: PaneId = 9303;
const BETA_ONE: PaneId = 9304;
const BETA_TWO: PaneId = 9305;
const LOOSE: PaneId = 9306;

const ALPHA: &str = "/work/alpha";
const BETA: &str = "/work/beta";

/// Six tabs: three of the project `alpha` (the first in front, the second at work, the third asking), two of `beta` and one that is in no project.
fn six(cx: &mut TestAppContext) -> Opened {
    let opened = open(cx, &[(FRONT, "front"), (AT_WORK, "works"), (ASKS, "asks"), (BETA_ONE, "beta one"), (BETA_TWO, "beta two"), (LOOSE, "loose")], false);
    let view = opened.2.clone();
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for (ix, root) in [Some(ALPHA), Some(ALPHA), Some(ALPHA), Some(BETA), Some(BETA), None].into_iter().enumerate() {
                ws.tabs[ix].kept_with = root.map(PathBuf::from);
            }
            cx.notify();
        })
    });
    set(cx, &view, AT_WORK, agent(AgentState::Working, Some("Reading src/lib.rs")));
    set(cx, &view, ASKS, agent(AgentState::Waiting, Some("Run `ls`?")));
    opened
}

/// The places of the tabs that a frame draws a row for.
fn drawn_tabs(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    let mut places: Vec<usize> = spots(cx, handle, "side-tab-").into_keys().filter_map(|name| name.strip_prefix("side-tab-")?.parse().ok()).collect();
    places.sort_unstable();
    places
}

/// The numbers of the headings that have a mark of this word (`chevron`, `away`) in a frame drawn now. The marks are `side-fold-*`, not
/// `side-heading-*`: the tests and scripts that count the headings by that prefix (`move_tab_tests::headings`) must not count a chevron as one.
fn marked(cx: &mut TestAppContext, handle: AnyWindowHandle, word: &str) -> Vec<String> {
    let prefix = format!("side-fold-{word}-");
    spots(cx, handle, "side-fold-").into_keys().filter_map(|name| name.strip_prefix(&prefix).map(str::to_string)).collect()
}

fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_sidebar(cx))
}

#[gpui_kit::test]
fn a_press_on_a_heading_folds_its_project_to_the_tab_in_front_and_the_tabs_that_ask_and_a_second_press_lists_them_all(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "every tab is listed to begin with");
    click(cx, handle, "side-heading-", "side-heading-0");
    assert_eq!(drawn_tabs(cx, handle), [0, 2, 3, 4, 5], "the tab at work is put away; the tab in front and the tab that asks stay, and the other projects are whole");
    let said = described(cx, &view);
    assert!(said.contains("heading alpha [folded, 1 away]"), "the list says what it put away:\n{said}");
    assert!(said.contains("heading beta\n"), "another project is as it was:\n{said}");
    click(cx, handle, "side-heading-", "side-heading-0");
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "a second press lists them all again");
    assert!(described(cx, &view).contains("heading alpha\n"), "and the heading no longer says it is folded");
}

#[gpui_kit::test]
fn a_tab_that_begins_to_ask_comes_back_into_a_folded_project_and_the_tab_in_front_stays_where_the_person_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    click(cx, handle, "side-heading-", "side-heading-0");
    assert_eq!(drawn_tabs(cx, handle), [0, 2, 3, 4, 5]);
    // The agent that was at work asks: it stands in the list again, with its project folded.
    set(cx, &view, AT_WORK, agent(AgentState::Waiting, Some("Allow the edit?")));
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "a tab that waits is never put away");
    assert!(described(cx, &view).contains("heading alpha [folded]"), "nothing is away, and it still says it is folded");
    // The person goes to a tab of the other project: the one in front of alpha is quiet and is put away, the two that ask stay.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(3, window, cx))).expect("the window is open");
    assert_eq!(drawn_tabs(cx, handle), [1, 2, 3, 4, 5], "the tab that was in front is quiet and goes; the one that is now in front is listed");
}

#[gpui_kit::test]
fn the_fold_is_the_layouts_own_and_a_folded_project_with_no_tab_is_not_kept(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    assert!(cx.update(|cx| view.read(cx).state(cx).folded.is_empty()), "nothing is folded to begin with");
    click(cx, handle, "side-heading-", "side-heading-0");
    assert_eq!(cx.update(|cx| view.read(cx).state(cx).folded), [PathBuf::from(ALPHA)], "the press is kept in the layout, which is where the strip keeps its chips");
    click(cx, handle, "side-heading-", "side-heading-0");
    assert!(cx.update(|cx| view.read(cx).state(cx).folded.is_empty()), "and the second press takes it out");
}

#[gpui_kit::test]
fn the_chevron_is_drawn_under_the_pointer_only_and_a_folded_project_says_how_many_tabs_are_away(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "at rest no heading has a chevron");
    assert_eq!(marked(cx, handle, "away"), Vec::<String>::new(), "and none says a number");
    let (x, y) = middle_of(cx, handle, "side-heading-0");
    point_at(cx, handle, x, y);
    assert_eq!(marked(cx, handle, "chevron"), ["0"], "the heading that the pointer is on has its chevron, and no other");
    click(cx, handle, "side-heading-", "side-heading-0");
    assert_eq!(marked(cx, handle, "chevron"), ["0"], "the pointer stays on the heading that was pressed");
    assert_eq!(marked(cx, handle, "away"), ["0"], "a folded project says how many it put away");
    point_at(cx, handle, 900.0, 600.0);
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "the pointer is away and so is the chevron");
    assert_eq!(marked(cx, handle, "away"), ["0"], "the number is not the pointer's: it stays while the project is folded");
}

#[gpui_kit::test]
fn the_heading_of_the_tabs_in_no_project_has_no_chevron_and_a_press_on_it_folds_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    // The heading of the tabs that are in no project is the third.
    let (x, y) = middle_of(cx, handle, "side-heading-2");
    point_at(cx, handle, x, y);
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "no folder, nothing to fold by, nothing to say");
    click(cx, handle, "side-heading-", "side-heading-2");
    assert!(cx.update(|cx| view.read(cx).state(cx).folded.is_empty()), "a press on it is not a fold");
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5]);
}

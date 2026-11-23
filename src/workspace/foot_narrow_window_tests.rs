//! The words typed in the foot of the list narrow it as they are typed (`b3343`): the tabs of this computer, the rows of the other computers and the computers none of whose rows
//! is asked for. A window of GPUI's test platform with stand-in panes; the field is the pill of `foot_filter_window_tests`.

use super::foot_filter_window_tests::{later, six, type_in_the_pill, type_more, typed};
use super::popover_kit::{click, spots};
use super::sidebar::computers_tests::{add, told};
use super::tab_list_rows_tests::open;
use super::*;
use crate::machines::Status;
use crate::rail::Look;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// A number that no other test gives a pane.
const ONLY: PaneId = 9691;

/// The places of the tabs that a frame draws a row for.
fn drawn_tabs(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    let mut places: Vec<usize> = spots(cx, handle, "side-tab-").into_keys().filter_map(|name| name.strip_prefix("side-tab-")?.parse().ok()).collect();
    places.sort_unstable();
    places
}

/// The names of what a frame draws for the computers that are not in front: their headings and the rows of their tabs.
fn far_names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "side-").into_keys().filter(|name| name.starts_with("side-far-tab-") || name.starts_with("side-machine-") || name == "side-computers-hidden").collect()
}

#[gpui_kit::test]
fn the_tabs_narrow_as_the_words_are_typed_and_a_filter_that_nothing_answers_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "every tab is listed to begin with");
    type_in_the_pill(cx, handle, "bet");
    assert_eq!(drawn_tabs(cx, handle), [3, 4], "the tabs whose words have `bet` in them");
    type_more(cx, handle, "a two");
    assert_eq!(drawn_tabs(cx, handle), [4], "and each word narrows it further, in any order");
    assert!(spots(cx, handle, "side-empty").is_empty(), "a filter that lets a tab through says nothing");
    type_more(cx, handle, "zzz");
    assert_eq!(drawn_tabs(cx, handle), Vec::<usize>::new(), "no tab has them");
    assert!(spots(cx, handle, "side-empty").contains_key("side-empty"), "and the list says so, in the place of the rows (the block has parts of its own, named by that word)");
}

#[gpui_kit::test]
fn the_cross_and_escape_put_every_tab_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    type_in_the_pill(cx, handle, "beta");
    assert_eq!(drawn_tabs(cx, handle), [3, 4]);
    click(cx, handle, "side-", "side-filter-clear");
    later(cx, handle, Duration::ZERO);
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "a press on the cross takes the words back and every tab is listed again");
    type_in_the_pill(cx, handle, "loose");
    assert_eq!(drawn_tabs(cx, handle), [5]);
    cx.simulate_keystrokes(handle, "escape");
    later(cx, handle, Duration::ZERO);
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "Escape in the field does the same");
    assert_eq!(typed(cx, &view), "");
}

#[gpui_kit::test]
fn a_project_that_is_put_away_lists_what_the_words_ask_for_while_they_are_typed(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            // Three tabs of one project, two of another, and one that is in none: the headings of the first two are the places 0 and 1.
            for (ix, root) in [Some("/work/alpha"), Some("/work/alpha"), Some("/work/alpha"), Some("/work/beta"), Some("/work/beta"), None].into_iter().enumerate() {
                ws.tabs[ix].kept_with = root.map(PathBuf::from);
            }
            cx.notify();
        })
    });
    click(cx, handle, "side-heading-", "side-heading-0");
    later(cx, handle, Duration::from_secs(2));
    assert!(!drawn_tabs(cx, handle).contains(&1), "the heading is folded: the quiet tab of the project is put away");
    type_in_the_pill(cx, handle, "works");
    assert_eq!(drawn_tabs(cx, handle), [1], "the words ask for it, and it is listed: a fold does not hide what was asked for");
    click(cx, handle, "side-", "side-filter-clear");
    later(cx, handle, Duration::from_secs(2));
    assert!(!drawn_tabs(cx, handle).contains(&1), "and when the words are gone the heading is as folded as it was");
}

#[gpui_kit::test]
fn the_words_narrow_the_rows_of_the_other_computers_and_leave_out_the_computer_that_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(ONLY, "only")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, Some("/w/api")), told("studio", 1, "web", Look::Waiting, Some("/w/web"))]);
    add(cx, &view, "lab", Status::Ready, vec![told("lab", 0, "bench", Look::Idle, None)]);
    let all = far_names(cx, handle);
    for name in ["side-far-tab-1-0", "side-far-tab-1-1", "side-far-tab-2-0", "side-machine-1", "side-machine-2"] {
        assert!(all.iter().any(|one| one == name), "{name} is listed to begin with: {all:?}");
    }
    assert!(!all.iter().any(|one| one == "side-computers-hidden"), "and no computer is left out");
    type_in_the_pill(cx, handle, "web");
    let some = far_names(cx, handle);
    assert!(some.iter().any(|one| one == "side-far-tab-1-1"), "the row of the other computer that has the word: {some:?}");
    assert!(!some.iter().any(|one| one == "side-far-tab-1-0"), "and not the one that has not: {some:?}");
    assert!(!some.iter().any(|one| one == "side-machine-2" || one == "side-far-tab-2-0"), "the computer none of whose rows has it is left out: {some:?}");
    assert!(some.iter().any(|one| one == "side-computers-hidden"), "and the list says that one was: {some:?}");
    // The name of a computer is a word that finds all its rows.
    click(cx, handle, "side-", "side-filter-clear");
    type_in_the_pill(cx, handle, "lab");
    let named = far_names(cx, handle);
    assert!(named.iter().any(|one| one == "side-far-tab-2-0"), "the name of a computer finds its rows: {named:?}");
    assert!(!named.iter().any(|one| one == "side-far-tab-1-0" || one == "side-far-tab-1-1"), "and no row of the others: {named:?}");
}

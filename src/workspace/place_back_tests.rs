//! The badge of how many places back a step of Back has taken the person (`place_back.rs`, b5274). Logic and the window's own run: what is counted, when it is drawn and when it is not. No word, size
//! or colour of the badge is read.

use super::nav_history::{History, Place};
use super::nav_history_tests::open;
use super::popover_kit::drawn;
use super::*;
use crate::testkit::steps::press_keys as press;
use gpui_kit::TestAppContext;
use std::time::Duration;

fn at(tab: u64) -> Place {
    Place { tab, pane: 1, file: None }
}

#[test]
fn the_places_back_are_the_places_forward_that_can_be_gone_to() {
    let mut history = History::default();
    for tab in [1, 2, 3, 4] {
        history.note(at(tab), false, |_| None);
    }
    let all = |_: &Place| true;
    assert_eq!(history.places_forward(&at(4), all), 0, "at the newest place none lie forward");
    history.back(&at(4), all);
    assert_eq!(history.places_forward(&at(3), all), 1, "one step back, one place back");
    history.back(&at(3), all);
    assert_eq!(history.places_forward(&at(2), all), 2, "two steps back, two places back");
    assert_eq!(history.places_forward(&at(2), |place: &Place| place.tab != 3), 1, "a place that cannot be gone to any more is not one that Forward would pass over");
    history.forward(&at(2), all);
    assert_eq!(history.places_forward(&at(3), all), 1, "a step forward takes one away");
}

#[gpui_kit::test]
fn a_step_back_says_how_many_places_back_where_the_capsule_is_off_and_it_goes_when_the_run_is_over(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 0);
    press(cx, handle, "cmd-2");
    press(cx, handle, "cmd-3");
    let said = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).places_back_in_run());
    assert_eq!(said(cx), None, "no step has been taken: there is no run to count");
    assert!(drawn(cx, handle, "place-back").is_empty(), "and no badge stands over the panes");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(said(cx), Some(1), "one step back");
    assert_eq!(drawn(cx, handle, "place-back"), ["place-back"], "the badge is over the panes while the run is on");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(said(cx), Some(2), "two places back");
    press(cx, handle, "cmd-alt-]");
    assert_eq!(said(cx), Some(1), "a step forward takes one away");
    press(cx, handle, "cmd-alt-]");
    assert_eq!(said(cx), None, "at the newest place there is nothing to say");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(said(cx), Some(1));
    widgets::advance_clock(Duration::from_millis(2100));
    assert_eq!(said(cx), None, "the run is over two seconds after its last step, and so is the badge");
    assert!(drawn(cx, handle, "place-back").is_empty(), "nothing is drawn any more");
}

#[gpui_kit::test]
fn where_the_capsule_is_drawn_it_counts_the_run_and_the_badge_over_the_panes_stays_away(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 0);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.config.nav_buttons = true;
            cx.notify();
        })
    });
    press(cx, handle, "cmd-2");
    press(cx, handle, "cmd-3");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(cx.update(|cx| view.read(cx).places_back_in_run()), None, "the capsule's own badge says the steps of the run");
    assert!(drawn(cx, handle, "place-back").is_empty());
}

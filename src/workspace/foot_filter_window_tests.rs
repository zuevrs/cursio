//! The foot of the list as a filter (`b3342`, after Rex's foot: his A1085e): the funnel of the view alone at rest, a press on the empty part of the row that opens a capsule with the field
//! in it, which takes the keyboard and widens while it has it or has words in it, and a cross that takes the words back. A window of GPUI's test platform with stand-in panes, the clock of its
//! motion stepped by hand and counted in the time of the move (`foot_filter::EXPAND`).

use super::foot_filter::EXPAND;
use super::popover_kit::{click, spots};
use super::tab_list_rows_tests::{open, Opened};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane.
const FRONT: PaneId = 9681;
const WORKS: PaneId = 9682;
const ASKS: PaneId = 9683;
const BETA_ONE: PaneId = 9684;
const BETA_TWO: PaneId = 9685;
const LOOSE: PaneId = 9686;

/// Six tabs in the full list, named as the words they are told by.
pub(super) fn six(cx: &mut TestAppContext) -> Opened {
    open(cx, &[(FRONT, "front"), (WORKS, "works"), (ASKS, "asks"), (BETA_ONE, "beta one"), (BETA_TWO, "beta two"), (LOOSE, "loose")], false)
}

/// Time goes by for the motion of the list, and a frame is drawn.
pub(super) fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Where a control was drawn in a frame drawn now: its left and top edge, its width and its height, as they were laid out and not as `spots` rounds them.
fn at(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32, f32, f32) {
    spots(cx, handle, "");
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn:\n{}", crate::probe::all()));
    (x, y, w, h)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

/// The words are typed in the field that the filter opens, as a hand does: a press beside the funnel, where nothing is drawn, a frame for the field to come, then the keys.
/// Mended to the new fact (his A1085e; rule 8): the press was on `side-filter-field`, which stood drawn at rest, a word and a frame beside the funnel; it is not drawn at rest now.
pub(super) fn type_in_the_pill(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    // The capsule is where it was going before the press (after a cross or Escape it is still on its way back to the funnel, and the room that takes the press is not whole yet), and again
    // after the words, so that the cross stands where a press can reach it.
    later(cx, handle, EXPAND * 2);
    click(cx, handle, "side-", "side-filter-open");
    later(cx, handle, Duration::ZERO);
    type_more(cx, handle, words);
    later(cx, handle, EXPAND * 2);
}

/// Whether the last frame painted a solid fill of the place and the size of `area` (`[x, y, w, h]`, in points): the fill of a capsule. The platform draws no picture, so this is what the
/// window was given to paint.
fn a_fill_is_painted(cx: &mut TestAppContext, handle: AnyWindowHandle, area: (f32, f32, f32, f32)) -> bool {
    cx.update_window(handle, |_, window, _| {
        let scale = window.scale_factor();
        window.painted_quads().iter().any(|quad| {
            let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
            let (w, h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
            quad.background.as_solid().is_some() && (x - area.0).abs() <= 1.0 && (y - area.1).abs() <= 1.0 && (w - area.2).abs() <= 1.0 && (h - area.3).abs() <= 1.0
        })
    })
    .expect("the window is open")
}

/// More words typed into the field that has the keyboard already: the keys only.
pub(super) fn type_more(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    cx.simulate_input(handle, words);
    later(cx, handle, Duration::ZERO);
}

/// What is typed in the field of the foot.
pub(super) fn typed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    view.read_with(cx, |ws, cx| ws.foot_text(cx))
}

/// His A1085e (picture 05: a framed pill with the funnel and the letter F, frames that Rex's filter has not): Rex's filter at rest is the funnel
/// alone, with no field, no word and no frame, and the room beside it is where a press opens the field. A fault that he saw, so the frame is pinned.
#[gpui_kit::test]
fn at_rest_the_filter_is_the_funnel_alone_with_no_frame_and_a_press_beside_it_opens_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    later(cx, handle, EXPAND * 2);
    let (funnel, capsule) = (at(cx, handle, "side-eye"), at(cx, handle, "side-filter"));
    assert!(spots(cx, handle, "side-filter-field").is_empty() && spots(cx, handle, "side-filter-clear").is_empty(), "no field, no word and no cross are drawn at rest");
    assert!(near(capsule.0, funnel.0) && capsule.2 <= funnel.2 + 0.6, "the capsule at rest is the funnel and nothing else: {capsule:?} {funnel:?}");
    assert!(!a_fill_is_painted(cx, handle, capsule), "and it paints no fill and no edge of its own: {capsule:?}");
    // Beside the funnel, as far as the buttons at the right, the row is the press that opens the field.
    let (room, plus) = (at(cx, handle, "side-filter-open"), at(cx, handle, "new-tab"));
    assert!(room.0 >= capsule.0 + capsule.2 - 0.6 && room.0 + room.2 <= plus.0 + 0.6 && room.2 > 40.0, "the press is the room between the funnel and the buttons: {room:?} {capsule:?} {plus:?}");
    click(cx, handle, "side-", "side-filter-open");
    later(cx, handle, EXPAND * 2);
    let open = at(cx, handle, "side-filter");
    assert!(spots(cx, handle, "side-filter-field").len() == 1, "the field is there once the press has been made");
    assert!(open.2 > capsule.2 + 40.0 && a_fill_is_painted(cx, handle, open), "and the capsule has taken the room and the fill of a field: {open:?}");
    assert!(at(cx, handle, "side-filter-open").2 < 1.0, "nothing is left of the press when the capsule has the room");
    cx.simulate_keystrokes(handle, "escape");
    later(cx, handle, EXPAND * 2);
    assert!(spots(cx, handle, "side-filter-field").is_empty() && !a_fill_is_painted(cx, handle, open), "Escape gives the keyboard away, and the funnel is alone again");
}

#[gpui_kit::test]
fn the_pill_widens_when_the_field_has_the_keyboard_and_is_short_again_when_it_has_none_and_nothing_typed(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    later(cx, handle, EXPAND * 2);
    let rest = at(cx, handle, "side-filter");
    let funnel = at(cx, handle, "side-eye");
    // Mended to the new fact (his A1085e; rule 8): the press was on `side-filter-field`, which was drawn at rest; the empty part of the row is the press now.
    click(cx, handle, "side-", "side-filter-open");
    assert!(near(at(cx, handle, "side-filter").2, rest.2), "the press has been made and no time has gone by: the pill is as wide as it was");
    later(cx, handle, EXPAND.mul_f32(0.2));
    let early = at(cx, handle, "side-filter").2;
    assert!(early > rest.2 + 1.0, "a fifth of the time on it is part of the way: {early} of {}", rest.2);
    later(cx, handle, EXPAND.mul_f32(0.2));
    let middle = at(cx, handle, "side-filter").2;
    assert!(middle >= early, "and it does not go back: {early} then {middle}");
    later(cx, handle, EXPAND * 2);
    let wide = at(cx, handle, "side-filter");
    assert!(wide.2 > middle && wide.2 > rest.2, "when the time is out it has taken the room of the foot: {wide:?} from {rest:?}");
    let plus = at(cx, handle, "new-tab");
    assert!(wide.0 + wide.2 <= plus.0 + 0.5, "and still ends before the button of a new tab, which it does not cover: {wide:?} {plus:?}");
    assert!(near(at(cx, handle, "side-eye").0, funnel.0), "the funnel does not move while the pill widens");
    cx.simulate_keystrokes(handle, "escape");
    later(cx, handle, EXPAND * 2);
    assert!(near(at(cx, handle, "side-filter").2, rest.2), "Escape gives the keyboard away, and a pill with nothing in it is short again");
}

#[gpui_kit::test]
fn the_cross_is_there_while_words_are_in_the_field_and_a_press_on_it_takes_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    assert!(spots(cx, handle, "side-filter-clear").is_empty(), "nothing typed, nothing to take back");
    type_in_the_pill(cx, handle, "beta");
    assert_eq!(typed(cx, &view), "beta");
    assert_eq!(spots(cx, handle, "side-filter-clear").len(), 1, "the cross is there while words are");
    click(cx, handle, "side-", "side-filter-clear");
    later(cx, handle, Duration::ZERO);
    assert_eq!(typed(cx, &view), "", "a press on it takes the words back");
    assert!(spots(cx, handle, "side-filter-clear").is_empty(), "and the cross goes");
    type_in_the_pill(cx, handle, "loose");
    assert_eq!(typed(cx, &view), "loose");
    cx.simulate_keystrokes(handle, "escape");
    later(cx, handle, Duration::ZERO);
    assert_eq!(typed(cx, &view), "", "Escape in the field does the same");
}

/// His A1283g (an open field with nothing in it and nothing to say how to shut it): the cross stands as soon as the field has the keyboard, with no words in it, and a press on it gives the
/// keyboard away, so that the capsule is the funnel alone again.
#[gpui_kit::test]
fn the_cross_stands_in_an_open_empty_field_and_a_press_on_it_shuts_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    later(cx, handle, EXPAND * 2);
    let rest = at(cx, handle, "side-filter").2;
    assert!(spots(cx, handle, "side-filter-clear").is_empty(), "shut, the filter has no cross");
    click(cx, handle, "side-", "side-filter-open");
    later(cx, handle, EXPAND * 2);
    assert_eq!(typed(cx, &view), "", "nothing is typed");
    assert_eq!(spots(cx, handle, "side-filter-clear").len(), 1, "the field is open and has the keyboard: the cross is there, as the way out");
    click(cx, handle, "side-", "side-filter-clear");
    later(cx, handle, EXPAND * 2);
    assert!(spots(cx, handle, "side-filter-field").is_empty() && spots(cx, handle, "side-filter-clear").is_empty(), "a press on it shuts the field: the funnel is alone again");
    assert!(near(at(cx, handle, "side-filter").2, rest), "and the capsule is as short as it was at rest");
}

/// His A1283g (the open field of a list with the chip of an update in its foot showed no words: the chip, the menu and the plus took the row, and the field was left a few points with the cross in
/// them): where the buttons would leave an open field under `WORDS_ROOM` they step aside while it is wanted, and only there and only then, and the room that is left without them holds the words.
#[test]
fn the_buttons_step_aside_for_an_open_field_only_where_they_would_leave_it_no_room_for_words() {
    use super::foot_filter::{field_room, takes_the_row, WORDS_ROOM};
    let button = controls::CONTROL;
    let gap = crate::design::rhythm::BETWEEN_BUTTONS;
    let chip = super::update_notice::chip_width(5, super::update_notice::Shown::Count);
    let narrow = field_room(crate::sidebar::LEAST, chip + 2.0 * button + 2.0 * gap, false);
    assert!(narrow < WORDS_ROOM && takes_the_row(true, narrow), "the least list with the chip of an update in its foot: the buttons step aside for the open field ({narrow} points left)");
    assert!(!takes_the_row(false, narrow), "a field that is not wanted leaves the buttons where they are");
    let usual = field_room(crate::sidebar::WIDTH, 2.0 * button + gap, false);
    assert!(usual >= WORDS_ROOM && !takes_the_row(true, usual), "the usual list with the menu and the plus has the room: the buttons stay ({usual} points)");
    assert!(field_room(crate::sidebar::LEAST, 0.0, true) >= WORDS_ROOM, "and once they have stepped aside the field has the room for its words even in the least list, with the number of the Board by the funnel");
}

#[gpui_kit::test]
fn the_pill_stays_wide_while_there_are_words_in_it_and_the_funnel_in_it_still_turns_the_view(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    later(cx, handle, EXPAND * 2);
    let rest = at(cx, handle, "side-filter").2;
    type_in_the_pill(cx, handle, "beta");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    later(cx, handle, EXPAND * 2);
    assert!(at(cx, handle, "side-filter").2 > rest, "the keyboard is back in the pane and the words are in the field: the pill stays wide");
    click(cx, handle, "side-", "side-eye");
    later(cx, handle, EXPAND * 2);
    assert!(cx.update(|cx| view.read(cx).sidebar.activity), "the funnel in the pill is still the one that turns the view");
    assert_eq!(typed(cx, &view), "beta", "and the words are where they were");
}

/// The word `Filter` is said by the open field only where the field has room for it whole (his A1085e: the narrow list showed a cut letter, «F», in its pill). The room is what the row leaves
/// (`field_room`) and the rule is one line (`word_fits`); the lists are the usual ones: 240 with the chip of an update at its widest, the same with no chip, and 200 with the dot.
#[test]
fn the_field_says_its_word_only_where_the_word_fits_whole() {
    use super::foot_filter::{field_room, word_fits};
    let button = controls::CONTROL;
    let gap = crate::design::rhythm::BETWEEN_BUTTONS;
    let chip = super::update_notice::chip_width(5, super::update_notice::Shown::Count);
    assert!(!word_fits(field_room(240.0, chip + 2.0 * button + 2.0 * gap, false)), "the chip takes the row: the field has a few points and says nothing, not a letter of its word");
    assert!(word_fits(field_room(240.0, 2.0 * button + gap, false)), "the same list with no chip has the room for the word");
    assert!(word_fits(field_room(200.0, 3.0 * button + 2.0 * gap, false)), "the least list with the dot of an update in the foot has it as well");
    assert!(!word_fits(field_room(200.0, 3.0 * button + 2.0 * gap, true)), "and with the number of what waits by the funnel it has not");
    let (narrow, wide) = (field_room(240.0, 60.0, false), field_room(300.0, 60.0, false));
    assert!((wide - narrow - 60.0).abs() < 0.001, "a wider list gives the field its points, one for one: {narrow} and {wide}");
}

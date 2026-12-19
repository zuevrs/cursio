//! What the panels of a share do when the displays change (`screen_strip.rs`): the strip stays, with its name, microphone, Pause and Stop and the question under it, every one of them still the
//! person's to press; and the marks go with what they mark, to the display that holds it, and away where no display does, as a display is plugged in, taken out or made another size. The displays are
//! those a test says (`Pretended`) and the news is what the system gives the app when they change; a test window has no panel of the system under it, so where the strip itself is put is decided and tried in
//! `tests/screen_strip_displays.rs`, and what is tried here is that the news reaches the panels, which of them are open afterwards, and that the strip is drawn whole and answers.

use super::menus_and_slash::names_with;
use super::screen_share::{Connected, hello};
use super::screen_strip::{begin, clicked, draw_in, marks_of, say, strip_of};
use super::*;
use crate::chat_ui::screen_strip::{Pretended, marks_over};
use crate::quick_terminal::Display;
use crate::screen::attended_ui as share;
use crate::summon::Frame;
use gpui_kit::DisplayId;
use std::time::Duration;

fn at(x: f64, y: f64, w: f64, h: f64) -> Frame {
    Frame { x, y, w, h }
}

/// A display as the system lists it: the menu bar takes the top of it and no Dock is in the way.
fn display(name: &str, whole: Frame) -> Display {
    Display { name: name.into(), free: Frame { h: whole.h - 24.0, ..whole }, whole }
}

/// The display with the menu bar, and one to its right (its bottom where the main one's is, its top higher where it is taller).
fn main_display(w: f64, h: f64) -> Display {
    display("Built-in", at(0.0, 0.0, w, h))
}

fn right_display(w: f64, h: f64) -> Display {
    display("Studio", at(1440.0, 0.0, w, h))
}

/// What the agent points at, on the second display, counted from the top of the main one going down: a thing at 1600 across and 300 down is on the second display at its full size and at the size it is
/// made smaller to, and one at 2800 across is on it at its full size only.
fn on_second() -> share::Rect {
    share::Rect::new(1600.0, 300.0, 120.0, 30.0)
}

fn far_on_second() -> share::Rect {
    share::Rect::new(2800.0, 300.0, 120.0, 30.0)
}

fn marked(rect: share::Rect) -> share::Event {
    share::Event::Marked(share::Highlight { rect, label: "Save".into(), says: "this saves the list".into(), doing: false })
}

fn asked(id: u64, rect: share::Rect) -> share::Event {
    share::Event::Asks(share::Ask { id, kind: share::AskKind::Target, target: share::Target { selector: "save".into(), label: "Save".into(), action: "click".into(), rect } })
}

/// What the system says of the display that comes and goes, as GPUI hears it.
enum News {
    Plugged,
    Unplugged,
    /// Its size or scale changed; the test platform can say only that its refresh interval did, and to the panels any change of a display is the same news.
    Changed(u64),
}

/// The displays are these now, and the system says so.
fn displays_change(cx: &mut TestAppContext, world: &Pretended, now: Vec<Display>, news: News) {
    world.now(now);
    match news {
        News::Plugged => cx.simulate_display_added(DisplayId::new(7), None),
        News::Unplugged => cx.simulate_display_removed(DisplayId::new(7)),
        News::Changed(millis) => cx.simulate_display_refresh_interval_change(DisplayId::new(7), Some(Duration::from_millis(millis))),
    }
    cx.run_until_parked();
}

/// Which display the marks are over, and the height of the main display they were counted from.
fn over(cx: &mut TestAppContext) -> Option<(Frame, f64)> {
    cx.update(|cx| marks_over(cx))
}

/// The strip draws its name, microphone, Pause and Stop, each of them inside it: nothing a display did has taken one off.
fn whole_strip(cx: &mut TestAppContext, strip: AnyWindowHandle) {
    let drawn = draw_in(cx, strip, 440.0);
    for name in ["screen-strip", "screen-strip-drag", "screen-strip-mic", "screen-strip-pause", "screen-strip-stop"] {
        let Some(&(x, y, w, h)) = drawn.get(name) else { panic!("{name} is on the strip: {:?}", names_with(&drawn, "screen-strip")) };
        assert!(x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0 && x + w <= 440.5, "{name} is inside the strip: {:?}", (x, y, w, h));
    }
}

/// The marks, ring and card, are drawn.
fn whole_marks(cx: &mut TestAppContext, width: f32) {
    let marks = marks_of(cx).expect("the marks are open");
    let drawn = draw_in(cx, marks, width);
    assert!(drawn.contains_key("screen-mark-ring") && drawn.contains_key("screen-mark-card"), "a ring and what it says: {:?}", names_with(&drawn, "screen-mark"));
}

#[gpui_kit::test]
fn what_is_explained_on_a_second_display_goes_with_that_display_when_it_is_unplugged_made_smaller_and_plugged_in_again(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let world = Pretended::new(vec![main_display(1440.0, 900.0), right_display(1920.0, 1080.0)]);
    cx.simulate_display_added(DisplayId::new(7), None);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    let strip = strip_of(cx).expect("the strip");
    // Show explanation: the agent points at something on the second display and says what it is.
    say(cx, marked(on_second()));
    assert_eq!(over(cx), Some((right_display(1920.0, 1080.0).whole, 900.0)), "the ring and its card are over the second display");
    whole_marks(cx, 1920.0);
    whole_strip(cx, strip);
    // The second display is unplugged: what the agent points at is on no display, so nothing is rung; the share goes on with its strip, and says the same of it.
    displays_change(cx, &world, vec![main_display(1440.0, 900.0)], News::Unplugged);
    assert_eq!(marks_of(cx), None, "there is nothing on a display to ring");
    assert_eq!(strip_of(cx), Some(strip), "the strip is the same one, and it stays");
    assert!(share::with(|ui| ui.live().is_some_and(|live| live.marking.is_some())), "and the agent still points: the share goes on");
    whole_strip(cx, strip);
    // It is plugged in again: the ring is where the thing is.
    displays_change(cx, &world, vec![main_display(1440.0, 900.0), right_display(1920.0, 1080.0)], News::Plugged);
    assert_eq!(over(cx), Some((right_display(1920.0, 1080.0).whole, 900.0)), "back over the second display");
    whole_marks(cx, 1920.0);
    // It is made smaller, and the thing is still on it: the marks are counted again from the display as it is.
    let smaller = right_display(1280.0, 720.0);
    displays_change(cx, &world, vec![main_display(1440.0, 900.0), smaller.clone()], News::Changed(8));
    assert_eq!(over(cx), Some((smaller.whole, 900.0)), "over the display at its new size");
    whole_marks(cx, 1280.0);
    // Then the agent points at what the smaller display no longer holds: nothing is rung, for no display holds it.
    say(cx, marked(far_on_second()));
    assert_eq!(marks_of(cx), None, "a thing that is on no display is not marked on another");
    assert_eq!(strip_of(cx), Some(strip));
    // The display is made big again: it holds the thing, and the ring is there.
    displays_change(cx, &world, vec![main_display(1440.0, 900.0), right_display(1920.0, 1080.0)], News::Changed(16));
    assert_eq!(over(cx), Some((right_display(1920.0, 1080.0).whole, 900.0)));
    whole_marks(cx, 1920.0);
    // The main display is made lower, and the second one is as it was: every thing is counted from the top of the main one, so the ring is laid out again though its display did not change.
    displays_change(cx, &world, vec![main_display(1440.0, 800.0), right_display(1920.0, 1080.0)], News::Changed(24));
    assert_eq!(over(cx), Some((right_display(1920.0, 1080.0).whole, 800.0)), "counted from where the main display ends now");
    whole_marks(cx, 1920.0);
    whole_strip(cx, strip);
    // And news that changes nothing for the share changes nothing for the panels.
    let before = marks_of(cx);
    displays_change(cx, &world, vec![main_display(1440.0, 800.0), right_display(1920.0, 1080.0)], News::Changed(32));
    assert_eq!((marks_of(cx), strip_of(cx)), (before, Some(strip)), "the marks are not drawn again for a display that is as it was");
}

#[gpui_kit::test]
fn a_step_asked_about_on_a_second_display_is_still_answered_and_the_strip_still_obeyed_after_that_display_is_unplugged(cx: &mut TestAppContext) {
    let held = Connected::held();
    let world = Pretended::new(vec![main_display(1440.0, 900.0), right_display(1920.0, 1080.0)]);
    cx.simulate_display_added(DisplayId::new(7), None);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    let strip = strip_of(cx).expect("the strip");
    // Do next target: the agent asks to work a thing on the second display; the question stands under the strip and the step is rung where it is.
    say(cx, asked(7, on_second()));
    assert_eq!(over(cx), Some((right_display(1920.0, 1080.0).whole, 900.0)), "the step is rung on the second display");
    whole_marks(cx, 1920.0);
    let under = draw_in(cx, strip, 440.0);
    for name in ["screen-strip-ask", "screen-strip-allow", "screen-strip-refuse"] {
        assert!(under.contains_key(name), "{name} is under the strip: {:?}", names_with(&under, "screen-strip"));
    }
    // The display is unplugged: the ring has nothing to stand on, and the question is where it was, with its name, microphone, Pause and Stop.
    displays_change(cx, &world, vec![main_display(1440.0, 900.0)], News::Unplugged);
    assert_eq!(marks_of(cx), None);
    assert_eq!(strip_of(cx), Some(strip));
    whole_strip(cx, strip);
    let still = draw_in(cx, strip, 440.0);
    for name in ["screen-strip-ask", "screen-strip-allow", "screen-strip-refuse"] {
        assert!(still.contains_key(name), "{name} is still under the strip: {:?}", names_with(&still, "screen-strip"));
    }
    // Either answer reaches the controller as the person's own press, and so do the microphone, Pause and Stop.
    clicked(cx, strip, "screen-strip-allow");
    assert_eq!(held.asked().last(), Some(&share::Request::Answer { ask: 7, allow: true }), "{:?}", held.asked());
    whole_strip(cx, strip);
    clicked(cx, strip, "screen-strip-mic");
    assert_eq!(held.asked().last(), Some(&share::Request::Listen(true)), "{:?}", held.asked());
    whole_strip(cx, strip);
    clicked(cx, strip, "screen-strip-pause");
    assert_eq!(held.asked().last(), Some(&share::Request::Pause), "{:?}", held.asked());
    whole_strip(cx, strip);
    clicked(cx, strip, "screen-strip-stop");
    assert_eq!(held.asked().last(), Some(&share::Request::Stop(share::EndWhy::Person)), "{:?}", held.asked());
    assert_eq!(strip_of(cx), None, "the strip goes with the share");
}

#[gpui_kit::test]
fn a_display_that_changes_while_no_share_goes_on_opens_nothing_and_one_that_changes_after_it_is_over_opens_nothing_again(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let world = Pretended::new(vec![main_display(1440.0, 900.0)]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    displays_change(cx, &world, vec![main_display(1440.0, 900.0), right_display(1920.0, 1080.0)], News::Plugged);
    assert_eq!((strip_of(cx), marks_of(cx)), (None, None), "nothing is shown before a share goes on");
    begin(cx, handle);
    let strip = strip_of(cx).expect("the strip");
    draw_in(cx, strip, 440.0);
    clicked(cx, strip, "screen-strip-stop");
    assert_eq!(strip_of(cx), None);
    displays_change(cx, &world, vec![main_display(1440.0, 900.0)], News::Unplugged);
    assert_eq!((strip_of(cx), marks_of(cx)), (None, None), "a share that is over is not shown again by a display that goes");
}

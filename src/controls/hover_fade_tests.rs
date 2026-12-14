//! The fill of what is pointed at comes and goes (`hover_fade`): the level of it at any moment, as data, and what a window draws of it. The numbers of the
//! spring are pinned in `design/springs_tests.rs`; here is only what the fill does with them, and that it ends on the colour of the recipe.

use super::hover_fade::{Wash, press_of, step_between};
use crate::design::springs::{self, Glide};
use crate::widgets;
use std::time::{Duration, Instant};
use crate::testkit::small::after;

/// How long the move from clear to whole takes to be over.
fn run() -> Duration {
    Glide::between(springs::FADE, [0.0], [1.0], Instant::now()).run()
}

#[test]
fn a_wash_is_where_the_pointer_is_when_it_is_first_drawn_and_nothing_fades_in_for_it() {
    let start = Instant::now();
    let lit = Wash::resting(true, start);
    assert_eq!((lit.level(start), lit.wants_frame(start)), (1.0, false), "a row that is drawn under the pointer is lit and asks for nothing");
    let clear = Wash::resting(false, start);
    assert_eq!((clear.level(start), clear.wants_frame(start)), (0.0, false), "one that is not is clear and asks for nothing");
}

#[test]
fn the_pointer_coming_brings_the_level_up_through_the_middle_and_it_ends_whole_and_asks_for_no_more_frames() {
    // The window lock first, where there are windows: a window test that holds it may have motion turned off for a while (`probe/motion_lock_order_tests.rs`).
    #[cfg(feature = "offscreen")]
    let _guard = crate::probe::lock_window();
    assert!(widgets::moves(), "the test binary wants motion");
    let start = Instant::now();
    let mut wash = Wash::resting(false, start);
    wash.point(true, start);
    assert_eq!(wash.level(start), 0.0, "the frame in which the pointer comes draws what was drawn");
    assert!(wash.wants_frame(start), "and the window is drawn again for it");
    let (early, later) = (wash.level(after(start, 20)), wash.level(after(start, 50)));
    assert!(early > 0.0 && early < 1.0, "on its way: {early}");
    assert!(later > early && later < 1.0, "and further along: {early} then {later}");
    let end = start + run() + Duration::from_millis(50);
    assert_eq!(wash.level(end), 1.0, "whole to the last bit");
    assert!(!wash.wants_frame(end), "and at rest");
}

#[test]
fn the_pointer_going_takes_the_level_down_and_it_ends_clear() {
    #[cfg(feature = "offscreen")]
    let _guard = crate::probe::lock_window();
    assert!(widgets::moves(), "the test binary wants motion");
    let start = Instant::now();
    let mut wash = Wash::resting(true, start);
    wash.point(false, start);
    assert_eq!(wash.level(start), 1.0);
    let early = wash.level(after(start, 20));
    assert!(early > 0.0 && early < 1.0, "on its way down: {early}");
    let end = start + run() + Duration::from_millis(50);
    assert_eq!((wash.level(end), wash.wants_frame(end)), (0.0, false));
}

#[test]
fn the_pointer_turning_on_the_way_goes_on_from_where_the_level_is_and_never_jumps() {
    #[cfg(feature = "offscreen")]
    let _guard = crate::probe::lock_window();
    assert!(widgets::moves(), "the test binary wants motion");
    let start = Instant::now();
    // In and out again: it was on its way up and is sent down from where it had got to.
    let mut wash = Wash::resting(false, start);
    wash.point(true, start);
    let turn = after(start, 40);
    let before = wash.level(turn);
    assert!(before > 0.1 && before < 1.0, "it is on its way up: {before}");
    wash.point(false, turn);
    assert!((wash.level(turn) - before).abs() < 1e-3, "at the moment of the turn it is where it was: {before} and {}", wash.level(turn));
    assert!(wash.level(after(turn, 30)) < before, "and it goes down from there");
    assert_eq!(wash.level(turn + run() + Duration::from_millis(400)), 0.0);
    // Out and in again.
    let mut wash = Wash::resting(true, start);
    wash.point(false, start);
    let low = wash.level(turn);
    assert!(low > 0.0 && low < 0.9, "it is on its way down: {low}");
    wash.point(true, turn);
    assert!((wash.level(turn) - low).abs() < 1e-3, "no jump up to whole when the pointer comes back");
    assert_eq!(wash.level(turn + run() + Duration::from_millis(400)), 1.0);
}

#[test]
fn the_pointer_that_is_still_where_it_was_changes_nothing() {
    #[cfg(feature = "offscreen")]
    let _guard = crate::probe::lock_window();
    assert!(widgets::moves(), "the test binary wants motion");
    let start = Instant::now();
    let mut once = Wash::resting(false, start);
    once.point(true, start);
    let mut again = Wash::resting(false, start);
    again.point(true, start);
    again.point(true, after(start, 30));
    again.point(true, after(start, 60));
    for millis in [10, 40, 80, 120] {
        assert_eq!(once.level(after(start, millis)), again.level(after(start, millis)), "{millis} ms: it does not begin again");
    }
}

#[test]
fn the_level_is_never_outside_clear_and_whole_whatever_the_spring_does_on_its_way() {
    let start = Instant::now();
    for from_lit in [false, true] {
        let mut wash = Wash::resting(from_lit, start);
        wash.point(!from_lit, start);
        for millis in 0..500 {
            let level = wash.level(after(start, millis));
            assert!((0.0..=1.0).contains(&level), "{millis} ms: {level}");
        }
    }
}

#[test]
fn where_motion_is_not_wanted_the_level_is_at_the_end_at_once_and_no_frame_is_asked_for() {
    let start = Instant::now();
    let mut wash = Wash::resting(false, start);
    widgets::still(|| {
        wash.point(true, start);
        assert_eq!((wash.level(start), wash.wants_frame(start)), (1.0, false), "lit at the very moment the pointer comes");
        wash.point(false, start);
        assert_eq!((wash.level(start), wash.wants_frame(start)), (0.0, false), "and clear at the very moment it goes");
    });
}

#[test]
fn the_press_of_a_wash_is_the_windows_press_in_the_same_ink_and_a_whole_colour_or_none_has_no_press_to_derive() {
    use crate::theme::{Appearance, Theme};
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let wash = crate::design::wash(&theme);
        let press = press_of(wash).expect("a wash has a press");
        let own = crate::design::press(&theme);
        assert_eq!((press.h, press.s, press.l), (own.h, own.s, own.l), "the same ink");
        assert!((press.a - own.a).abs() < 1e-5, "and the very step that the window gives a press: {} and {}", press.a, own.a);
        // A wash of another strength has a press that keeps the proportion, and never less than it began with.
        let stronger = gpui_kit::Hsla { a: wash.a * 2.0, ..wash };
        assert!(press_of(stronger).is_some_and(|pressed| pressed.a > stronger.a));
    }
    let whole = gpui_kit::Hsla { a: 1.0, ..crate::design::wash(&Theme::new(Appearance::Dark)) };
    assert_eq!(press_of(whole), None, "a whole colour is no wash: a place that has one says its press itself");
    assert_eq!(press_of(gpui_kit::Hsla { a: 0.0, ..whole }), None, "and a fill of nothing has none");
}

/// The pictures of a window: the lit fill of a thing that is given the eased fill, drawn by the window's own way of drawing (the pointer is found by the hit test
/// that the window takes between the two halves of a frame).
#[cfg(feature = "offscreen")]
pub(crate) mod stage {
    use crate::controls::hover_fade::take_painted;
    use crate::widgets::{advance_clock, step_clock_in_test};
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{
        AnyElement, Bounds, Context, Corners, Hsla, IntoElement, Modifiers, MouseButton, MouseMoveEvent, ParentElement as _, Pixels, PlatformInput, Render, Styled as _, TestAppContext,
        VisualTestContext, Window, div, point, px,
    };
    use std::time::Duration;

    /// A fill that was laid: its box, its colour and its corners.
    pub(crate) type Laid = (Bounds<Pixels>, Hsla, Corners<Pixels>);

    /// The window's one view: a column of things that fills the window, made again for every frame as the app's views are.
    pub(crate) struct Stage {
        pub(crate) things: Box<dyn Fn() -> Vec<AnyElement>>,
    }

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().p(px(20.0)).flex().flex_col().gap(px(30.0)).children((self.things)())
        }
    }

    /// A window with its one view, the motion clock held by hand, and the pointer far away. The window draws once as it opens, before anything is done to it.
    pub(crate) struct Screen<'a> {
        cx: &'a mut VisualTestContext,
        _clock: crate::widgets::TestStepClockGuard,
    }

    impl<'a> Screen<'a> {
        pub(crate) fn open(cx: &'a mut TestAppContext, things: impl Fn() -> Vec<AnyElement> + 'static) -> Screen<'a> {
            cx.update(gpui_kit::init);
            let clock = step_clock_in_test();
            let (_, cx) = cx.add_window_view(|_, _| Stage { things: Box::new(things) });
            let mut screen = Screen { cx, _clock: clock };
            screen.pointer_to(1.0, 1.0);
            screen
        }

        /// One frame, drawn as the window draws one, and the fills that it laid.
        pub(crate) fn frame(&mut self) -> Vec<Laid> {
            take_painted();
            self.cx.update(|window, cx| window.render_frame(cx));
            take_painted()
        }

        /// The frame drawn after the motion clock has been moved on by `millis`.
        pub(crate) fn frame_after(&mut self, millis: u64) -> Vec<Laid> {
            advance_clock(Duration::from_millis(millis));
            self.frame()
        }

        /// The pointer put on this point of the window (and no frame drawn for it).
        pub(crate) fn pointer_to(&mut self, x: f32, y: f32) {
            let position = point(px(x), px(y));
            self.cx.update(|window, cx| {
                let _ = window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }), cx);
            });
        }

        /// The left button put down on this point and let go of, one half at a time.
        pub(crate) fn button(&mut self, x: f32, y: f32, down: bool) {
            let position = point(px(x), px(y));
            if down {
                self.cx.simulate_mouse_down(position, MouseButton::Left, Modifiers::none());
            } else {
                self.cx.simulate_mouse_up(position, MouseButton::Left, Modifiers::none());
            }
        }
    }
}

#[cfg(feature = "offscreen")]
mod window {
    use super::stage::{Laid, Screen};
    use crate::design::{self, Surface as _, Tone};
    use crate::theme::{Appearance, Theme};
    use gpui_kit::{Corners, InteractiveElement as _, IntoElement as _, Styled as _, TestAppContext, div, px};
    use std::cell::Cell;
    use std::rc::Rc;

    fn dark() -> Theme {
        Theme::new(Appearance::Dark)
    }

    /// A thing 200 by 30 with corners of nine points of its own choosing, under the pointer at (60, 30), and a way of finding where it is drawn: the column puts it at (20, 20).
    fn thing(theme: Theme, press: bool) -> gpui_kit::AnyElement {
        let base = div().id("fade-thing").w(px(200.0)).h(px(30.0)).rounded(px(9.0)).cursor_pointer();
        let eased = if press { base.eased_hover_press_tone(&theme, Tone::Raised) } else { base.eased_hover_tone(&theme, Tone::Raised) };
        eased.into_any_element()
    }

    const ON: (f32, f32) = (60.0, 30.0);
    const OFF: (f32, f32) = (400.0, 400.0);

    /// How much of its colour a laid fill shows: its alpha over the alpha of the colour it comes to.
    fn shown(laid: &Laid, whole: f32) -> f32 {
        laid.1.a / whole
    }

    #[gpui_kit::test]
    fn the_fill_is_not_laid_at_rest_comes_up_while_the_pointer_is_on_the_thing_and_is_the_recipes_own_colour_at_the_end(cx: &mut TestAppContext) {
        // The window lock first: a window test that holds it may have motion turned off for a while (`probe/motion_lock_order_tests.rs`).
        let _guard = crate::probe::lock_window();
        assert!(crate::widgets::moves(), "the test binary wants motion");
        let theme = dark();
        let mut screen = Screen::open(cx, move || vec![thing(theme, true)]);
        assert!(screen.frame().is_empty() && screen.frame_after(50).is_empty(), "nothing is laid while the pointer is away");
        let whole = design::hover(&theme, Tone::Raised);
        screen.pointer_to(ON.0, ON.1);
        assert!(screen.frame().is_empty(), "the frame in which the pointer comes draws what was drawn");
        let early = screen.frame_after(20);
        assert_eq!(early.len(), 1, "one fill: {early:?}");
        let level = shown(&early[0], whole.a);
        assert!(level > 0.0 && level < 1.0, "it is on its way up: {level}");
        assert_eq!((early[0].1.h, early[0].1.s, early[0].1.l), (whole.h, whole.s, whole.l), "in the recipe's colour, laid thinner");
        assert_eq!(early[0].2, Corners::all(px(9.0)), "with the corners that the thing was given");
        assert_eq!(early[0].0.size, gpui_kit::size(px(200.0), px(30.0)), "over the whole of the thing");
        let end = screen.frame_after(600);
        assert_eq!(end.len(), 1);
        assert_eq!(end[0].1, whole, "and it ends on the colour that `hover_tone` gives, to the bit");
    }

    #[gpui_kit::test]
    fn the_pointer_going_takes_the_fill_down_from_where_it_is_and_it_is_gone_at_the_end(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let theme = dark();
        let mut screen = Screen::open(cx, move || vec![thing(theme, true)]);
        let whole = design::hover(&theme, Tone::Raised);
        screen.pointer_to(ON.0, ON.1);
        screen.frame();
        screen.frame_after(600);
        // On its way up it is turned: the fill goes down from the level it had, with no jump to whole.
        screen.pointer_to(OFF.0, OFF.1);
        let turned = screen.frame_after(1);
        assert_eq!(turned.len(), 1, "{turned:?}");
        assert!(shown(&turned[0], whole.a) > 0.95, "the frame in which it goes draws what was drawn: {turned:?}");
        let low = screen.frame_after(25);
        assert!(shown(&low[0], whole.a) < shown(&turned[0], whole.a), "it is going down: {low:?}");
        screen.pointer_to(ON.0, ON.1);
        let back = screen.frame_after(0);
        assert!((shown(&back[0], whole.a) - shown(&low[0], whole.a)).abs() < 0.02, "it comes back from where it had got to and does not jump: {back:?} after {low:?}");
        screen.pointer_to(OFF.0, OFF.1);
        screen.frame_after(5);
        assert!(screen.frame_after(600).is_empty(), "and at the end of its time it is not laid at all");
    }

    #[gpui_kit::test]
    fn the_fill_is_not_laid_while_the_button_is_down_on_a_thing_that_has_a_pressed_fill_and_is_laid_again_after(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let theme = dark();
        let mut screen = Screen::open(cx, move || vec![thing(theme, true)]);
        screen.pointer_to(ON.0, ON.1);
        screen.frame();
        assert_eq!(screen.frame_after(600).len(), 1, "lit");
        screen.button(ON.0, ON.1, true);
        screen.frame();
        assert!(screen.frame_after(5).is_empty(), "the press is the element's own fill and the lit one does not cover it");
        screen.button(ON.0, ON.1, false);
        screen.frame();
        assert_eq!(screen.frame_after(5).len(), 1, "once the button is up the pointer is still on the thing");
    }

    #[gpui_kit::test]
    fn a_thing_with_no_pressed_fill_keeps_its_lit_one_while_the_button_is_down(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let theme = dark();
        let mut screen = Screen::open(cx, move || vec![thing(theme, false)]);
        screen.pointer_to(ON.0, ON.1);
        screen.frame();
        screen.frame_after(600);
        screen.button(ON.0, ON.1, true);
        screen.frame();
        assert_eq!(screen.frame_after(5).len(), 1, "as the plain hover style stays lit while the button is down");
        screen.button(ON.0, ON.1, false);
    }

    #[gpui_kit::test]
    fn where_motion_is_not_wanted_nothing_is_laid_and_the_thing_has_the_plain_hover_style(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let theme = dark();
        let mut screen = Screen::open(cx, move || vec![thing(theme, true)]);
        screen.pointer_to(ON.0, ON.1);
        crate::widgets::still(|| {
            screen.frame();
            assert!(screen.frame_after(600).is_empty(), "no child draws a fill: the picture of the thing is what it was");
        });
    }

    #[gpui_kit::test]
    fn a_thing_that_is_first_drawn_under_the_pointer_is_lit_at_once(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let theme = dark();
        // The window draws once as it opens, so the thing is not there yet: it is put in the column after the pointer is where it will be.
        let put_in = Rc::new(Cell::new(false));
        let mut screen = Screen::open(cx, {
            let put_in = put_in.clone();
            move || if put_in.get() { vec![thing(theme, true)] } else { Vec::new() }
        });
        screen.pointer_to(ON.0, ON.1);
        put_in.set(true);
        // The first frame is the one in which the thing is found under the pointer.
        let first = screen.frame();
        assert_eq!(first.len(), 1, "a thing under a resting pointer is lit in its first frame and does not fade in from clear: {first:?}");
        assert_eq!(first[0].1, design::hover(&theme, Tone::Raised), "whole, in the colour of the recipe");
    }
}

/// What `top` makes of `ground` laid over it: straight (not premultiplied) red, green, blue and alpha over a whole ground.
fn laid(top: [f32; 4], ground: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|at| top[at] * top[3] + ground[at] * (1.0 - top[3]))
}

#[test]
fn the_step_from_a_see_through_fill_to_a_stronger_one_comes_to_the_stronger_one_over_every_ground() {
    // A tint at rest and the same tint under the pointer (a diff line, a warning), the ink at two strengths, a fill of nothing, and two colours that are near each other.
    let cases = [
        ([0.2, 0.7, 0.3, 0.12], [0.2, 0.7, 0.3, 0.22]),
        ([0.9, 0.5, 0.1, 0.22], [0.9, 0.5, 0.1, 0.34]),
        ([1.0, 1.0, 1.0, 0.06], [1.0, 1.0, 1.0, 0.15]),
        ([0.0, 0.0, 0.0, 0.0], [0.4, 0.4, 0.9, 0.16]),
        ([0.5, 0.5, 0.5, 0.10], [0.6, 0.4, 0.5, 0.30]),
    ];
    for (own, lit) in cases {
        let step = step_between(own, lit);
        for ground in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.1, 0.12, 0.15], [0.9, 0.85, 0.8]] {
            let (with_the_step, plain) = (laid(step, laid(own, ground)), laid(lit, ground));
            for at in 0..3 {
                assert!((with_the_step[at] - plain[at]).abs() < 1e-4, "own {own:?}, lit {lit:?}, ground {ground:?}: {with_the_step:?} and not {plain:?}");
            }
        }
    }
}

#[test]
fn the_step_between_two_strengths_of_one_colour_is_that_colour_with_the_alpha_that_is_missing() {
    let step = step_between([0.2, 0.7, 0.3, 0.10], [0.2, 0.7, 0.3, 0.19]);
    assert!((step[3] - 0.1).abs() < 1e-5, "one tenth that is left over, not {}", step[3]);
    for at in 0..3 {
        assert!((step[at] - [0.2, 0.7, 0.3][at]).abs() < 1e-5, "the colour is the colour: {step:?}");
    }
}

#[test]
fn where_no_wash_can_take_a_fill_to_the_lit_one_the_lit_one_is_laid_as_it_is() {
    // A fill that is whole is replaced, and a lit fill that is no stronger than the own one cannot be laid over it.
    assert_eq!(step_between([0.2, 0.2, 0.2, 1.0], [0.5, 0.5, 0.5, 1.0]), [0.5, 0.5, 0.5, 1.0]);
    assert_eq!(step_between([0.2, 0.2, 0.2, 0.22], [0.3, 0.3, 0.3, 0.16]), [0.3, 0.3, 0.3, 0.16]);
    assert_eq!(step_between([0.2, 0.2, 0.2, 0.22], [0.3, 0.3, 0.3, 0.22]), [0.3, 0.3, 0.3, 0.22]);
    // A lit fill that is whole comes whole over any own fill.
    assert_eq!(step_between([0.9, 0.1, 0.1, 0.22], [0.1, 0.2, 0.3, 1.0]), [0.1, 0.2, 0.3, 1.0]);
}

#[test]
fn a_step_that_would_need_a_colour_beyond_the_range_is_held_to_the_range() {
    let step = step_between([0.2, 0.7, 0.3, 0.10], [0.8, 0.2, 0.4, 0.30]);
    assert!(step.iter().all(|part| (0.0..=1.0).contains(part)), "{step:?}");
}

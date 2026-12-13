//! The quiet pulse of a window that was asked for less motion (`quiet.rs`, b3406): its opacity goes between whole and `QUIET_LOW` over `QUIET_PERIOD` by the clock and nothing moves; a timer asks for its
//! frames at `QUIET_FPS` of the second and not at the rate of the display; the mark of the rail pulses as the marks of the tabs do; what comes up fades in without rising; and a picture that is kept still draws the plain mark.
use super::quiet::{QUIET_FPS, QUIET_LOW, QUIET_PERIOD, quiet_opacity, quiet_phase};
use super::*;
use crate::probe::{drawn_of, named};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, IntoElement, TestAppContext, WindowOptions};

#[test]
fn the_pulse_is_whole_at_its_start_and_its_end_and_faintest_at_its_middle() {
    assert!((quiet_opacity(0.0) - 1.0).abs() < 1e-6, "whole at the start");
    assert!((quiet_opacity(0.5) - QUIET_LOW).abs() < 1e-6, "faintest at the middle: {}", quiet_opacity(0.5));
    assert!((quiet_opacity(1.0) - 1.0).abs() < 1e-6, "whole at the end");
    let steps: Vec<f32> = (0..=100).map(|step| quiet_opacity(step as f32 / 100.0)).collect();
    assert!(steps.iter().all(|opacity| (QUIET_LOW - 1e-6..=1.0 + 1e-6).contains(opacity)), "never fainter than QUIET_LOW and never over whole: {steps:?}");
    assert!(steps[..=50].windows(2).all(|pair| pair[1] <= pair[0] + 1e-6), "it falls for the first half: {steps:?}");
    assert!(steps[50..].windows(2).all(|pair| pair[1] >= pair[0] - 1e-6), "and rises for the second");
    assert!(steps.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.05), "in no step of a hundredth of the period does it jump");
}

#[test]
fn the_phase_goes_round_each_two_seconds_and_is_never_a_whole_one() {
    assert_eq!(QUIET_PERIOD, Duration::from_millis(2000), "Cursor's pulse for reduced motion takes two seconds");
    assert_eq!(quiet_phase(Duration::ZERO), 0.0);
    assert!((quiet_phase(Duration::from_millis(500)) - 0.25).abs() < 1e-6);
    assert!((quiet_phase(Duration::from_millis(2500)) - 0.25).abs() < 1e-6, "and again after a period");
    assert!(quiet_phase(Duration::from_millis(1999)) < 1.0);
    assert_eq!(quiet_phase(Duration::from_secs(86_400)), 0.0, "a day on, the pulse is still at its start and loses no precision");
}

#[test]
fn a_pulse_is_asked_for_slower_than_the_breathing_dot_and_far_under_a_display() {
    const { assert!(QUIET_FPS <= Motion::PULSE_FPS && QUIET_FPS >= 6.0, "twelve frames a second show a change of two seconds, and the dot of motion takes 24") };
}

/// A view with a mark in it that pulses quietly, named so that the opacity and the place that the pulse gave it can be read.
struct Mark;

impl Render for Mark {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let dot = named(div().size(px(8.0)).flex_none(), || "quiet-mark".to_string());
        div().size_full().flex().items_center().justify_center().child(quiet(dot, "quiet-test"))
    }
}

/// A window with the mark in it, and the count of what asks for it to be drawn.
fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<super::idle_frames_tests::Asked>) {
    let (handle, view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Mark)).expect("a window"));
    let asked = super::idle_frames_tests::watch(cx, &view);
    (handle, asked)
}

/// The window is closed, with what its timers had left to draw.
fn close(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
}

/// The window is drawn, and what the mark was drawn as is returned: its box, opacity and offset.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32, f32, f32, f32, f32, f32) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    drawn_of("quiet-mark").expect("the mark was drawn")
}

/// The clock of the window moves, and the executor's with it (a test pins the clock: it moves only by this).
fn tick(cx: &mut TestAppContext, step: Duration) {
    crate::widgets::advance_clock(step);
    cx.executor().advance_clock(step);
    cx.run_until_parked();
}

/// The system's word for motion, as a window takes it: motion wanted.
fn motion_wanted(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(false);
        follow_the_system(cx);
    });
}

/// Less motion is asked for during `body` and motion is wanted again after it, also when it fails. The flag is the process's, so a test takes the window lock first.
fn less_motion(cx: &mut TestAppContext, body: impl FnOnce(&mut TestAppContext)) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(cx)));
    motion_wanted(cx);
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn where_less_motion_is_asked_for_a_busy_mark_pulses_in_its_opacity_by_the_clock_and_never_moves(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    less_motion(cx, |cx| {
        if !fades() || step_mode() {
            eprintln!("quiet: this run does not show motion (a scripted run, or one that steps it by hand); nothing is read");
            return;
        }
        assert!(!moves(), "the system asked for less motion");
        let (handle, _asked) = open(cx);
        let first = draw(cx, handle);
        assert!((first.4 - 1.0).abs() < 0.01, "the pulse begins whole: {first:?}");
        let mut elapsed = Duration::ZERO;
        for millis in [250_u64, 250, 500, 500, 500, 500, 250] {
            tick(cx, Duration::from_millis(millis));
            elapsed += Duration::from_millis(millis);
            let seen = draw(cx, handle);
            let want = quiet_opacity(quiet_phase(elapsed));
            assert!((seen.4 - want).abs() < 0.01, "at {elapsed:?} the mark is {} whole and the pulse says {want}: {seen:?}", seen.4);
            assert_eq!((seen.5, seen.6), (0.0, 0.0), "nothing travels at {elapsed:?}: {seen:?}");
            assert_eq!((seen.0, seen.1, seen.2, seen.3), (first.0, first.1, first.2, first.3), "and the mark has its box at {elapsed:?}");
        }
        assert!(elapsed >= QUIET_PERIOD, "a whole pulse was seen");
        close(cx, handle);
    });
}

#[gpui_kit::test]
fn a_quiet_pulse_asks_for_a_few_frames_a_second_by_a_timer_and_not_for_one_at_every_refresh(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    less_motion(cx, |cx| {
        if !fades() || step_mode() {
            eprintln!("quiet: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
            return;
        }
        for hz in [60_u32, 120] {
            let (handle, asked) = open(cx);
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            let a_second = super::idle_frames_tests::frames_drawn(cx, handle, &asked, hz, 2);
            eprintln!("quiet: {hz:>3} Hz  {a_second:>5.1} frames a second");
            assert!((2.0..=QUIET_FPS + 1.0).contains(&a_second), "a quiet pulse on a display of {hz} Hz asks for {a_second} frames a second, and {QUIET_FPS} are meant at the most");
            close(cx, handle);
        }
    });
}

/// A view with a mark that breathes together with the others of the window, and a second one that comes in only when `late` is set.
struct Together {
    late: bool,
}

impl Render for Together {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let first = named(div().size(px(8.0)).flex_none(), || "together-first".to_string());
        let second = named(div().size(px(8.0)).flex_none(), || "together-second".to_string());
        let mut row = div().size_full().flex().items_center().justify_center().gap(px(8.0)).child(quiet_together(first, "together-test-first"));
        if self.late {
            row = row.child(quiet_together(second, "together-test-second"));
        }
        row
    }
}

#[gpui_kit::test]
fn where_less_motion_is_asked_for_marks_that_breathe_together_are_at_one_opacity_whenever_they_came_in(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    less_motion(cx, |cx| {
        if !fades() || step_mode() {
            eprintln!("quiet: this run does not show motion (a scripted run, or one that steps it by hand); nothing is read");
            return;
        }
        let (handle, view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Together { late: false })).expect("a window"));
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        tick(cx, Duration::from_millis(700));
        view.update(cx, |this, cx| {
            this.late = true;
            cx.notify();
        });
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        let want = quiet_opacity(quiet_phase(clock_elapsed()));
        assert!(want < 0.9, "the test is read where a pulse that began a moment ago would still be nearly whole: {want}");
        for name in ["together-first", "together-second"] {
            let seen = drawn_of(name).unwrap_or_else(|| panic!("{name} was drawn"));
            assert!((seen.4 - want).abs() < 0.01, "{name} is {} whole and the clock of the window says {want}: {seen:?}", seen.4);
        }
        close(cx, handle);
    });
}

/// A view with the mark that the rail draws for an agent at work.
struct RailMark;

impl Render for RailMark {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = crate::theme::Theme::new(crate::theme::Appearance::Dark);
        let mark = crate::work_motion::mark(crate::work_motion::Place::Rail, crate::work_motion::Size::Tile, false, theme.working(), crate::work_motion::Beat::Rail(Duration::ZERO));
        div().size_full().flex().items_center().justify_center().child(mark)
    }
}

#[gpui_kit::test]
fn where_less_motion_is_asked_for_the_mark_of_the_rail_pulses_as_the_marks_of_the_tabs_do(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    less_motion(cx, |cx| {
        if !fades() || step_mode() {
            eprintln!("quiet: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
            return;
        }
        let (handle, view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| RailMark)).expect("a window"));
        let asked = super::idle_frames_tests::watch(cx, &view);
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        let a_second = super::idle_frames_tests::frames_drawn(cx, handle, &asked, 60, 2);
        eprintln!("quiet: the rail's mark  {a_second:>5.1} frames a second");
        assert!((2.0..=QUIET_FPS + 1.0).contains(&a_second), "the mark of the rail asks for {a_second} frames a second: a pulse asks for a few ({QUIET_FPS} at the most), a mark that stands still for none");
        close(cx, handle);
    });
}

#[test]
fn a_picture_that_is_kept_still_draws_the_plain_mark_where_less_motion_would_pulse() {
    let mut kept = crate::widgets::still(|| quiet(div(), "quiet-kept-still"));
    assert!(kept.downcast_mut::<Div>().is_some(), "what is kept still is the dot as it is");
    let mut open = quiet(div(), "quiet-open");
    assert_eq!(open.downcast_mut::<Div>().is_some(), !fades(), "and where the window may fade it is the pulse, which is not a plain Div");
}

/// What comes up (a card, a list, a dialog) in a window that was asked for less motion: it fades in and does not rise.
struct Card;

impl Render for Card {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let card = named(div().w(px(40.0)).h(px(20.0)), || "quiet-mark".to_string());
        div().size_full().flex().items_center().justify_center().child(arrive(card, "quiet-arrive"))
    }
}

#[gpui_kit::test]
fn what_comes_up_fades_in_where_less_motion_is_asked_for_and_does_not_rise_and_where_motion_is_wanted_it_rises_too(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let read = |cx: &mut TestAppContext| {
        let (handle, _) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Card)).expect("a window"));
        let first = draw(cx, handle);
        tick(cx, ARRIVAL);
        let last = draw(cx, handle);
        close(cx, handle);
        (first, last)
    };
    motion_wanted(cx);
    if !moves() || step_mode() {
        eprintln!("quiet: this run does not show motion; nothing is read");
        return;
    }
    let (first, last) = read(cx);
    assert!(first.4 < 0.1 && first.6 > 1.0, "motion wanted: it begins clear of nothing and below its place: {first:?}");
    assert!((last.4 - 1.0).abs() < 0.01 && last.6.abs() < 0.01, "and ends whole in its place: {last:?}");
    less_motion(cx, |cx| {
        let (first, last) = read(cx);
        assert!(first.4 < 0.1, "less motion: it begins clear of nothing, which is a fade: {first:?}");
        assert_eq!((first.5, first.6), (0.0, 0.0), "and is in its place from the first frame: {first:?}");
        assert!((last.4 - 1.0).abs() < 0.01, "and ends whole: {last:?}");
        assert_eq!((last.5, last.6), (0.0, 0.0));
    });
}

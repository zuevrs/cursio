//! The word that shimmers (`Shimmer`, `shimmer.rs`, fix104 g1) in a window of GPUI's test platform, on the motion clock that a test pins: where its
//! band is at each frame that is drawn (the place that the clock says, in steps of the pace and not of the display), what asks for the frames (a
//! timer at `SHIMMER_FPS`, and nothing where the clock is stepped by hand or motion is not wanted), and that the word has the same box
//! drawn in each of the three ways, so that nothing round it moves when it begins to shimmer.
//! The text system of the test platform lays out no glyphs that can be seen, so the band is read where it is decided, as the place of it
//! that each paint was given (`painted`).
use super::shimmer::{How, SHIMMER_FPS, how_now, painted};
use super::*;
use crate::probe::{drawn_of, named};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, IntoElement, TestAppContext, WindowOptions};

/// A view with the word in it, drawn the way that a test says (a run is in one way only, so a test names the way it wants), or, with none
/// said, as the window draws it (`Shimmer` as an element, which asks `how_now`).
struct Word {
    how: Option<How>,
    text: &'static str,
    width: Option<f32>,
}

impl Render for Word {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let word = match self.how {
            Some(how) => Shimmer::new(self.text).id("shimmer-test").dressed(how, cx),
            None => Shimmer::new(self.text).id("shimmer-test").into_any_element(),
        };
        let boxed = named(div().child(word), || "shimmer-box".to_string());
        div().size_full().flex().items_center().justify_center().child(match self.width {
            Some(width) => div().w(px(width)).child(boxed).into_any_element(),
            None => boxed.into_any_element(),
        })
    }
}

/// How many times the view was told that it had changed: what asks for a frame does it by that, in a timer or in a callback for the next refresh.
struct Asked(u32);

/// A window with the word in it and the count of what asks for it to be drawn.
fn open(cx: &mut TestAppContext, how: Option<How>, text: &'static str, width: Option<f32>) -> (AnyWindowHandle, Entity<Asked>) {
    let opened = cx.update(|cx| {
        let (handle, view) = gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Word { how, text, width })).expect("a window");
        let asked = cx.new(|_| Asked(0));
        asked.update(cx, |_, cx| cx.observe(&view, |asked, _, _| asked.0 += 1).detach());
        (handle, asked)
    });
    // The window is drawn once as it opens: that paint is not one of a frame that the test asked for.
    painted();
    opened
}

/// The system's word for motion, as a window takes it: motion wanted. A run that wants none is the one test that says so.
fn motion_wanted(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(false);
        follow_the_system(cx);
    });
}

/// The window is closed, with what its timers had left to draw: a window that stays open goes on asking and drawing while the clock moves, and
/// the places of the band that it is given are recorded for the thread, not for the window.
fn close(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    painted();
}

/// The window is drawn, and what the word was given at each paint since the last time is returned (the platform draws a window that has been
/// told that it changed, on its own, and the test draws it again: the clock has not moved between, so all of them say one place).
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<f32> {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    painted()
}

/// Where the band was in a frame that was drawn: the one place that every paint of it was given.
fn place(places: &[f32]) -> f32 {
    let first = *places.first().expect("the word was painted");
    assert!(places.iter().all(|place| *place == first), "the clock did not move between the paints of one frame: {places:?}");
    first
}

/// The clock of the window moves, and the executor's with it (a test pins the clock: it moves only by this). The window's clock goes first: the
/// executor runs the timers that become due as it moves, and a window that a timer told to change is drawn then, on the clock that it finds.
fn tick(cx: &mut TestAppContext, step: Duration) {
    crate::widgets::advance_clock(step);
    cx.executor().advance_clock(step);
    cx.run_until_parked();
}

/// A frame that was drawn: where the clock was, how long after the run began (which was at a whole second of the clock, where a sweep begins),
/// and the place of the band that the paint gave.
#[derive(Clone, Copy, Debug)]
struct Seen {
    at: Duration,
    since: Duration,
    phase: f32,
}

/// A display of `hz` refreshes a second for `seconds`, as the platform's frame loop takes one (`idle_frames_tests`): at each refresh the clock
/// moves, the timers that are due have run, the callbacks for the next frame run, and the window is drawn if something asked for it. Returns the
/// frames that were drawn, with the place of the band in each (the first, which is not asked for, is not in it).
fn frames(cx: &mut TestAppContext, how: Option<How>, hz: u32, seconds: u32) -> Vec<Seen> {
    // A run begins where a sweep does, at a whole second of the clock.
    let into = crate::widgets::clock_elapsed().as_nanos() % 1_000_000_000;
    if into != 0 {
        tick(cx, Duration::from_nanos((1_000_000_000 - into) as u64));
    }
    let began = crate::widgets::clock_elapsed();
    let (handle, asked) = open(cx, how, "Working", None);
    draw(cx, handle);
    let step = Duration::from_secs_f64(1.0 / f64::from(hz));
    let mut known = cx.update(|cx| asked.read(cx).0);
    let mut drawn = Vec::new();
    for _ in 0..hz * seconds {
        tick(cx, step);
        cx.update_window(handle, |_, window, cx| window.simulate_next_frame(cx)).expect("the window is open");
        let now = cx.update(|cx| asked.read(cx).0);
        if now > known {
            known = now;
            let at = crate::widgets::clock_elapsed();
            let places = draw(cx, handle);
            drawn.push(Seen { at, since: at - began, phase: place(&places) });
        }
    }
    close(cx, handle);
    drawn
}

#[gpui_kit::test]
fn the_band_is_where_the_clock_says_at_each_frame_and_moves_in_steps_of_the_pace_and_not_of_the_display(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    motion_wanted(cx);
    if !moves() || step_mode() {
        eprintln!("shimmer: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    for hz in [60_u32, 120] {
        let seen = frames(cx, None, hz, 3);
        let per_second = seen.len() as f32 / 3.0;
        let first_sweep: Vec<f32> = seen.iter().filter(|frame| frame.since < Duration::from_millis(900)).map(|frame| frame.phase).collect();
        eprintln!("shimmer: {hz:>3} Hz  {per_second:>5.1} frames a second, {} places of the band in the first sweep", first_sweep.len());
        assert!((15.0..=SHIMMER_FPS + 1.0).contains(&per_second), "{hz} Hz: {per_second} frames a second asked for, and {SHIMMER_FPS} are meant: {seen:?}");
        for frame in &seen {
            assert!((frame.phase - shimmer_phase(frame.at)).abs() < 1e-6, "{hz} Hz: the band is where the clock says at {:?}: {frame:?}", frame.at);
        }
        assert!(first_sweep.len() >= 15, "{hz} Hz: at least 15 places of the band in the 900 ms of a sweep, as a glide needs: {first_sweep:?}");
        assert!(first_sweep.windows(2).all(|pair| pair[1] > pair[0]), "{hz} Hz: the band only goes on in a sweep: {first_sweep:?}");
        assert!(first_sweep.windows(2).all(|pair| pair[1] - pair[0] < 0.08), "{hz} Hz: and no step of it is more than a twelfth of the word: {first_sweep:?}");
        let rest: Vec<f32> = seen.iter().filter(|frame| (frame.since.as_millis() % 1000) >= 900).map(|frame| frame.phase).collect();
        assert!(!rest.is_empty(), "{hz} Hz: some frame was drawn in the rest at the end of a second: {seen:?}");
        assert!(rest.iter().all(|phase| *phase == 1.0), "{hz} Hz: in the last tenth of the second the band is off the word, at its end: {rest:?}");
    }
}

#[gpui_kit::test]
fn a_run_that_steps_the_clock_by_hand_has_the_band_where_a_tick_puts_it_and_asks_for_no_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    motion_wanted(cx);
    if !moves() {
        eprintln!("shimmer: this run does not show motion; nothing is counted");
        return;
    }
    let (handle, asked) = open(cx, Some(How::Stepped), "Working", None);
    let mut seen = Vec::new();
    // The script's `tick`: the clock moves by what it says, and the frame after it is drawn by the script, not asked for by the word.
    for millis in [0_u64, 225, 225, 225, 225, 50, 50, 450] {
        tick(cx, Duration::from_millis(millis));
        seen.push(place(&draw(cx, handle)));
    }
    let want = [0.0, 0.25, 0.5, 0.75, 1.0, 1.0, 0.0, 0.5];
    assert!(seen.iter().zip(want).all(|(got, want)| (got - want).abs() < 1e-5), "the band is a quarter on at each 225 ms, rests at the end, begins again and is half way at 1450 ms: {seen:?}");
    // Nothing is asked for, whatever the display and however long the script waits.
    let step = Duration::from_secs_f64(1.0 / 120.0);
    let before = cx.update(|cx| asked.read(cx).0);
    for _ in 0..240 {
        cx.executor().advance_clock(step);
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.simulate_next_frame(cx)).expect("the window is open");
    }
    assert_eq!(cx.update(|cx| asked.read(cx).0), before, "two seconds of a display of 120 Hz, and not one frame asked for by a word of a stepped clock");
}

/// Motion is off for `body` (the system asked for less) and on again after it, also when it fails. The flag is the process's, so a test takes its
/// window first (the lock that the window tests share) and only then turns motion off: another test that is running would lose its motion.
fn without_motion(cx: &mut TestAppContext, body: impl FnOnce(&mut TestAppContext)) {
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
fn where_motion_is_not_wanted_the_word_is_plain_has_no_band_and_asks_for_no_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    without_motion(cx, |cx| {
        assert_eq!(how_now(), How::Plain, "someone who asked the system for less motion has the plain word");
        let (handle, asked) = open(cx, None, "Working", None);
        for millis in [0_u64, 225, 450, 900] {
            tick(cx, Duration::from_millis(millis));
            assert!(draw(cx, handle).is_empty(), "a plain word has no band at {millis} ms");
        }
        let step = Duration::from_secs_f64(1.0 / 60.0);
        let before = cx.update(|cx| asked.read(cx).0);
        for _ in 0..120 {
            tick(cx, step);
            cx.update_window(handle, |_, window, cx| window.simulate_next_frame(cx)).expect("the window is open");
        }
        assert_eq!(cx.update(|cx| asked.read(cx).0), before, "two seconds of a display of 60 Hz, and not one frame asked for by a plain word");
    });
}

#[gpui_kit::test]
fn the_word_has_the_same_box_plain_stepped_and_paced_so_nothing_round_it_moves_when_it_begins_to_shimmer(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    motion_wanted(cx);
    for (text, width) in [("Working", None), ("Searching the whole of the project for it", Some(90.0)), ("", None)] {
        let mut boxes = Vec::new();
        for how in [How::Plain, How::Stepped, How::Paced] {
            let (handle, _) = open(cx, Some(how), text, width);
            tick(cx, Duration::from_millis(450));
            draw(cx, handle);
            let (x, y, w, h, ..) = drawn_of("shimmer-box").expect("the word was drawn");
            boxes.push((how, [x, y, w, h]));
            close(cx, handle);
        }
        let plain = boxes[0].1;
        for (how, found) in &boxes[1..] {
            assert!(found.iter().zip(plain).all(|(a, b)| (a - b).abs() < 0.01), "{text:?}: the box of the word in {how:?} is {found:?} and the plain word's is {plain:?}");
        }
        if !text.is_empty() {
            assert!(plain[2] > 0.0 && plain[3] > 0.0, "{text:?}: the word has a box ({plain:?})");
        }
    }
}

#[gpui_kit::test]
fn a_word_of_no_width_or_a_long_one_in_a_narrow_box_is_drawn_at_every_place_of_the_band_without_a_fault(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    motion_wanted(cx);
    for (text, width) in [("", None), ("W", Some(1.0)), ("Reading a very long name of a file that wraps over a few lines of a narrow box", Some(40.0)), ("\u{1F680} launching", Some(60.0))] {
        let (handle, _) = open(cx, Some(How::Stepped), text, width);
        let mut drawn = 0;
        for _ in 0..40 {
            tick(cx, Duration::from_millis(25));
            place(&draw(cx, handle));
            drawn += 1;
        }
        assert_eq!(drawn, 40, "{text:?}: every place of a sweep was drawn");
        close(cx, handle);
    }
}

//! How often what pulses, turns or steps while an agent is at work asks the display for a frame (build67 s7, b274). GPUI's `repeat` asks for the
//! next frame at every refresh of the display, so a dot that breathes on a screen of 120 hertz was a redraw of its whole view 120 times a
//! second for as long as the agent worked; `with_max_fps` asks by a timer instead, and the chrome's pulse, its turning ring and the sign of its mark
//! now take 24 of the second each, and since fix104 g1 so do the word that shimmers (`Shimmer`) and the skeleton of a Thread that loads
//! (`paced_skeleton`), which asked at every refresh when they were the library's `ShimmerText` and a bare `request_animation_frame`; the
//! library's word is still drawn here as the second control, so that the table keeps the number that it was. The numbers here are of a window
//! of GPUI's test platform with the executor's clock stepped by hand
//! (a display of 60 or of 120 hertz is a clock that ticks 60 or 120 times a second), so they are the number of frames ASKED, as the platform's
//! frame loop would take them, and not a time that a screen was seen to take; `cargo test idle_frames -- --nocapture` prints the table.
use super::*;
use crate::chat_states::paced_skeleton;
use crate::theme::{Appearance, Theme};
// The library's word is here only as what the shimmer was before: nothing of Cursio's draws it any more.
use gpui_kit::component::shimmer::ShimmerText;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, IntoElement, TestAppContext, WindowOptions};

/// What the view of the test draws, one of the things that animate while something is at work.
#[derive(Clone, Copy, Debug)]
enum Show {
    Breathing,
    Spinner,
    /// The sign of the mark that tells work (`work_motion::mark`, asked for at `PULSE_FPS`).
    Sign,
    /// The sweep over the word that says that an agent works (`Shimmer`, asked for at `SHIMMER_FPS`).
    Shimmer,
    /// The bars of the wait for a session, with the band over them (`paced_skeleton`, asked for at the shimmer's pace).
    Skeleton,
    /// The sweep over the word as the component library's `ShimmerText` draws it, which asks as `repeat` does and lets the app choose no rate:
    /// what the shimmer was before fix104 g1, kept as a control that is not Cursio's to change.
    LibraryShimmer,
    /// An element with the animation as GPUI's `repeat` gives it, left as it was: what the others were before, and the proof that the count
    /// below sees a frame asked for at every refresh (without it a count of nothing would pass for a quiet animation).
    EveryRefresh,
}

struct Idle(Show);

impl Render for Idle {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let colour = Theme::new(Appearance::Dark).text;
        div().size_full().flex().items_center().justify_center().child(match self.0 {
            Show::Breathing => breathing(dot(colour, 8.0), "idle-breathing"),
            Show::Spinner => spinner(16.0, colour, "idle-spinner"),
            Show::Sign => crate::work_motion::mark(
                crate::work_motion::Place::Elsewhere,
                crate::work_motion::Size::Tile,
                false,
                Theme::new(Appearance::Dark).working(),
                crate::work_motion::Beat::own("idle-sign"),
            ),
            Show::Shimmer => Shimmer::new("Working").id("idle-shimmer").into_any_element(),
            Show::Skeleton => paced_skeleton(Theme::new(Appearance::Dark)),
            Show::LibraryShimmer => ShimmerText::new("Working").id("idle-library-shimmer").duration(Dur::SHIMMER).spread(SHIMMER_SPREAD).into_any_element(),
            Show::EveryRefresh => div()
                .size(px(8.0))
                .bg(colour)
                .with_animation("idle-every-refresh", Animation::new(Motion::PULSE).repeat(), |element, _| element)
                .into_any_element(),
        })
    }
}

/// How many times the view was told that it had changed: an animation that asks for a frame does it by that, either in the callback that it
/// leaves for the next refresh of the display or in the timer that it sets.
pub(crate) struct Asked(u32);

/// The count of what asks for `view` to be drawn, from now.
pub(crate) fn watch<V: 'static>(cx: &mut TestAppContext, view: &Entity<V>) -> Entity<Asked> {
    cx.update(|cx| {
        let asked = cx.new(|_| Asked(0));
        asked.update(cx, |_, cx| cx.observe(view, |asked, _, _| asked.0 += 1).detach());
        asked
    })
}

/// A window with the view of `show` in it and the count of what asks for it to be drawn.
fn open(cx: &mut TestAppContext, show: Show) -> (AnyWindowHandle, Entity<Asked>) {
    let (handle, view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Idle(show))).expect("a window"));
    let asked = watch(cx, &view);
    (handle, asked)
}

/// A display that refreshes `hz` times a second, for `seconds` of the executor's clock, taken as the platform's frame loop takes one: at each
/// refresh the callbacks that asked for the next frame run, the timers that are due have run, and the window is drawn if one of them asked for
/// it. Returns how many refreshes drew a frame, in a second.
fn frames_a_second(cx: &mut TestAppContext, show: Show, hz: u32, seconds: u32) -> f32 {
    let (handle, asked) = open(cx, show);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    // MENDED to the new fact: the sign comes in over `SIGN_IN` of the motion clock, and asks for a frame at every refresh until it is in (`widgets::eased`: a tween that ends by itself). The
    // clock that is stepped here is the executor's and not that one, so the sign never came in and was counted at the display's rate. The motion clock is moved past the coming in, and what is
    // counted is what the sign asks for while it stands.
    if matches!(show, Show::Sign) {
        crate::widgets::advance_clock(crate::work_motion::SIGN_IN * 2);
    }
    frames_drawn(cx, handle, &asked, hz, seconds)
}

/// The same for a window that is open and has been drawn once, with its `asked` (`watch`) made before this: how many refreshes of a display
/// of `hz` hertz drew a frame of it in a second, over `seconds` of the executor's clock.
pub(crate) fn frames_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, asked: &Entity<Asked>, hz: u32, seconds: u32) -> f32 {
    let step = Duration::from_secs_f64(1.0 / f64::from(hz));
    let mut seen = cx.update(|cx| asked.read(cx).0);
    let mut drawn = 0_u32;
    for _ in 0..hz * seconds {
        cx.executor().advance_clock(step);
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.simulate_next_frame(cx);
        })
        .expect("the window is open");
        let now = cx.update(|cx| asked.read(cx).0);
        if now > seen {
            seen = now;
            drawn += 1;
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        }
    }
    drawn as f32 / seconds as f32
}

#[gpui_kit::test]
fn what_pulses_or_turns_or_steps_asks_for_a_few_frames_a_second_and_not_for_one_at_every_refresh(cx: &mut TestAppContext) {
    // The window's lock first and the system's word for motion after it, as the other tests of the window do (the flag is the process's).
    let _guard = crate::probe::lock_window();
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(false);
        follow_the_system(cx);
    });
    if !moves() || step_mode() {
        eprintln!("idle_frames: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    eprintln!("idle_frames (frames asked a second; display, breathing dot, spinner, sign of work, shimmer, skeleton, library shimmer, every refresh):");
    for hz in [60_u32, 120] {
        let (breathing, spinner, sign, shimmer, skeleton, library, control) = (
            frames_a_second(cx, Show::Breathing, hz, 2),
            frames_a_second(cx, Show::Spinner, hz, 2),
            frames_a_second(cx, Show::Sign, hz, 2),
            frames_a_second(cx, Show::Shimmer, hz, 2),
            frames_a_second(cx, Show::Skeleton, hz, 2),
            frames_a_second(cx, Show::LibraryShimmer, hz, 2),
            frames_a_second(cx, Show::EveryRefresh, hz, 2),
        );
        eprintln!("idle_frames: {hz:>3} Hz  {breathing:>5.1}  {spinner:>5.1}  {sign:>5.1}  {shimmer:>6.1}  {skeleton:>6.1}  {library:>6.1}  {control:>6.1}");
        assert!(control >= hz as f32 * 0.95, "the count sees a frame for each refresh of {hz} Hz in what repeats as it was ({control})");
        assert!(library >= hz as f32 * 0.95, "and in the library's shimmer, which is what the word was ({library})");
        for (what, seen) in [("a breathing dot", breathing), ("a spinner", spinner), ("the sign of the mark", sign), ("the word that shimmers", shimmer), ("the skeleton", skeleton)] {
            assert!((15.0..=30.0).contains(&seen), "{what} on a display of {hz} Hz asks for {seen} frames a second, and 24 are meant");
        }
    }
}

#[test]
fn the_pulse_is_one_breath_that_repeats_and_is_asked_for_by_a_timer() {
    let pulse = pulse();
    assert_eq!(pulse.duration, Motion::PULSE);
    assert!(!pulse.oneshot, "it repeats");
    assert_eq!(pulse.max_fps, Some(Motion::PULSE_FPS), "a timer asks, not the display");
}

// The test that stood here pinned the pace of the grid of dots against its steps (twice in each step of 175 ms). The grid is gone, and the sign that took its place asks at the pulse's
// pace, which is read above: what is left to say is that the pace is far under a display's.
#[test]
fn the_pace_of_the_pulse_is_far_under_a_displays() {
    const { assert!(Motion::PULSE_FPS <= 30.0, "far under a display's 60") };
}

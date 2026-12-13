//! The hairline along the foot of a line that has a button and goes by itself (the Undo of a clean-up of branches, the Undo after Archive): one point of
//! the dim ink that is as long as the line's room at the start and shortens over the time the line has, so that a person who wants the Undo sees how
//! long it has. It stands where it is while the pointer is on the line, as the line does, and goes on from there when the pointer leaves; the line it is on
//! goes when the hairline has gone. A run that wants no motion has no hairline. No agent runs.

use super::door_tests::quiet_workspace;
use super::notice::{Action, UNDO_LINE};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseMoveEvent, TestAppContext};
use crate::testkit::steps::wait;

/// The button of the line: what it does is not pressed here.
fn undo() -> Action {
    Action::UndoBranches { machine: None, root: PathBuf::from("/tmp/notice-ebb"), batch: "ebb-1".to_string() }
}

/// The pointer on a place, and the frame after that.
fn point_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(MouseMoveEvent { position, pressed_button: None, modifiers: Default::default() }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// How long the hairline is now, and how wide the line is: None where no hairline is drawn.
fn length(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<(f32, f32)> {
    let line = spots(cx, handle, "window-notice");
    let (frame, bar) = (line.get("window-notice")?, line.get("window-notice-ebb")?);
    Some((bar[2], frame[2]))
}

/// The window with the line of the Undo of a clean-up up (it has `READ` of time), and the clock held where only a test moves it.
fn with_the_line(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, crate::widgets::TestStepClockGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, quiet_workspace);
    let clock = crate::widgets::step_clock_in_test();
    cx.update(|cx| view.update(cx, |ws, cx| ws.notice_offering_to_read("Deleted 3 merged branches", undo(), cx)));
    (guard, clock, handle, view)
}

/// How long after it comes a line is whole: it comes in at nine tenths of its size and settles over a quarter of a second (`notice_card::look_at`), and what the hairline is a share of is the width that the
/// line has at the moment. So the length that it has in the first frame is not the one that half of it is read against at half the time (220 at first against 240 once the line is whole, in a line of
/// this window). Half a second is longer than the spring takes to come within a hair of its end.
const CAME_IN: Duration = Duration::from_millis(500);

/// How long the hairline is when the line is whole and none of its `lasts` has gone, worked out from how long it is once the line has come in and the share of the time that is left then. This moves the
/// clock on by `CAME_IN`.
fn whole_when_settled(cx: &mut TestAppContext, handle: AnyWindowHandle, lasts: Duration) -> f32 {
    wait(cx, CAME_IN);
    let (now, _) = length(cx, handle).expect("a hairline when the line has come in");
    now / (1.0 - CAME_IN.as_secs_f32() / lasts.as_secs_f32())
}

#[gpui_kit::test]
fn the_hairline_is_whole_at_first_half_at_half_the_time_and_gone_with_the_line(cx: &mut TestAppContext) {
    let (_guard, _clock, handle, view) = with_the_line(cx);

    let (first, line) = length(cx, handle).unwrap_or_else(|| panic!("the line has a hairline when it comes:\n{}", crate::probe::all()));
    assert!(first > 100.0 && first < line, "it is the line's room, less what is left at both ends: {first} of a line {line} wide");
    let whole = whole_when_settled(cx, handle, Duration::from_secs(8));

    wait(cx, Duration::from_millis(3_500));
    let (now, _) = length(cx, handle).expect("the hairline at 4 s");
    assert!((now - whole / 2.0).abs() < 1.0, "half of it at 4 s of the 8: {now} of {whole}");

    wait(cx, Duration::from_millis(3_900));
    let (now, _) = length(cx, handle).expect("the hairline at 7.9 s");
    assert!(now > 0.0 && now < whole * 0.03, "a sliver of it at 7.9 s: {now} of {whole}");

    wait(cx, Duration::from_millis(200));
    assert!(cx.update(|cx| view.read(cx).notice_report()).is_empty(), "its time is up: the line is gone");
    assert!(length(cx, handle).is_none(), "and its hairline with it");
}

#[gpui_kit::test]
fn the_hairline_of_the_line_that_follows_archive_runs_over_its_own_time(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, quiet_workspace);
    let _clock = crate::widgets::step_clock_in_test();
    let key = "Claude Code:ebb".to_string();
    cx.update(|cx| view.update(cx, |ws, cx| ws.notice_offering("Archived, not deleted", Action::UndoArchive { key, before: Default::default() }, cx)));
    let whole = whole_when_settled(cx, handle, UNDO_LINE);
    // b3724 mends this pin to the new fact: the line of Archive runs five seconds (`UNDO_LINE`), where it ran the two and a half of `SETTLED`.
    wait(cx, UNDO_LINE / 2 - CAME_IN);
    let (now, _) = length(cx, handle).expect("a hairline");
    assert!((now - whole / 2.0).abs() < 1.0, "half of it at half of UNDO_LINE ({UNDO_LINE:?}) and not at half of eight seconds: {now} of {whole}");
}

#[gpui_kit::test]
fn the_hairline_stands_still_under_the_pointer_and_goes_on_from_where_it_stood_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let (_guard, _clock, handle, view) = with_the_line(cx);
    let whole = whole_when_settled(cx, handle, Duration::from_secs(8));
    wait(cx, Duration::from_millis(1_500));
    let (before, _) = length(cx, handle).expect("a hairline at 2 s");
    assert!((before - whole * 0.75).abs() < 1.0, "three quarters of it at 2 s of the 8: {before} of {whole}");

    // The pointer comes onto the line: the line is kept, and the hairline stays where it was for as long as the pointer is there.
    let line = spots(cx, handle, "window-notice")["window-notice"];
    point_to(cx, handle, (line[0] + line[2] / 2.0, line[1] + line[3] / 2.0));
    assert!(cx.update(|cx| view.read(cx).notice_report()).contains("[kept]"));
    wait(cx, Duration::from_secs(3));
    let (held, _) = length(cx, handle).expect("a hairline under the pointer");
    assert!((held - before).abs() < 0.5, "it stood still for three seconds: {before} then {held}");
    wait(cx, Duration::from_secs(30));
    let (held, _) = length(cx, handle).expect("and it stands for as long as the pointer is on the line");
    assert!((held - before).abs() < 0.5, "even past the time of the line: {before} then {held}");

    // The pointer leaves after the line's time was past, so that the line has the two seconds that leaving gives it: the hairline goes on from
    // where it stood, and it is gone when the line is.
    point_to(cx, handle, (2.0, 2.0));
    let (left, _) = length(cx, handle).expect("a hairline as the pointer leaves");
    assert!((left - before).abs() < 0.5, "no jump when it goes on: {before} then {left}");
    wait(cx, Duration::from_secs(1));
    let (half, _) = length(cx, handle).expect("a hairline a second after");
    assert!((half - before / 2.0).abs() < 1.0, "half of what it was, a second into the two: {half} of {before}");
    wait(cx, Duration::from_millis(1_100));
    assert!(length(cx, handle).is_none() && cx.update(|cx| view.read(cx).notice_report()).is_empty(), "the line and the hairline are gone together");
}

/// Motion is turned back on when the test ends, well or not (the flag is the process's).
struct Quiet;

impl Drop for Quiet {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_line_has_no_hairline(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, quiet_workspace);
    let _clock = crate::widgets::step_clock_in_test();
    let _quiet = Quiet;
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        crate::widgets::follow_the_system(cx);
    });
    cx.update(|cx| view.update(cx, |ws, cx| ws.notice_offering_to_read("Deleted 3 merged branches", undo(), cx)));
    let line = spots(cx, handle, "window-notice");
    assert!(line.contains_key("window-notice"), "the line is there: {:?}", line.keys().collect::<Vec<_>>());
    assert!(spots(cx, handle, "branch-cleanup-undo").contains_key("branch-cleanup-undo"), "and its button");
    assert!(!line.contains_key("window-notice-ebb"), "but nothing runs out along it: {:?}", line.keys().collect::<Vec<_>>());
    wait(cx, Duration::from_secs(4));
    assert!(!spots(cx, handle, "window-notice").contains_key("window-notice-ebb"));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        crate::widgets::follow_the_system(cx);
    });
}

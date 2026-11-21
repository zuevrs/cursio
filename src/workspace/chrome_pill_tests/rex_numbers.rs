//! The window's top buttons under the pointer with the numbers of Rex's own window (his A1044a-b of 2026-11-21, rule 18: the shape of the app follows Rex; the numbers were read from
//! Rex's code and are Cursio's own now), each one the test that was red before the number went in: no wait, the band is as wide as the window, a margin of 12 points under it that only
//! holds, 120 ms each way, and a slide of eight points toward the top edge while the buttons fade, the window's own buttons on the same line.

use super::*;

/// The band's height as the last frame laid it, and its width.
fn band(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (f32, f32) {
    read(cx, workspace, |ws| {
        let zone = ws.chrome_zone();
        (zone.width, zone.height)
    })
}

/// Where the capsule of the buttons stands now: its top, as a probe says it (whole points, from the window's top edge). None where it is not drawn.
fn capsule_top(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<f32> {
    names(cx, handle).get("chrome-pill-buttons").map(|at| at[1])
}

/// Where the window's own buttons were last asked to stand: their middle, in real points from the window's top edge.
fn lights_middle(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.sidebar.one_row.lights.get())
}

#[gpui_kit::test]
fn it_goes_the_moment_the_pointer_is_past_the_margin_under_the_band_and_the_margin_only_holds(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    // The margin of 12 points under the band brings nothing: the pill is away and the pointer in the margin leaves it so.
    let (_, height) = band(cx, &workspace);
    point_at(cx, handle, (40.0, height + reveal::ZONE_MARGIN - 1.0));
    assert!(!up(cx, &workspace), "the margin is for holding and not for bringing");
    // In the band it comes, and in the margin it stays.
    bring(cx, handle);
    assert!(up(cx, &workspace));
    point_at(cx, handle, (40.0, height + reveal::ZONE_MARGIN - 1.0));
    assert!(up(cx, &workspace), "the pointer is in the 12 points under the band: it keeps the pill");
    assert_eq!(shown(cx, &workspace), 1.0);
    // Past the margin it goes in that very frame, with nothing left to wait for (motion is off: whole and at once).
    point_at(cx, handle, (40.0, height + reveal::ZONE_MARGIN + 1.0));
    assert!(!up(cx, &workspace), "a point past the margin: gone, with no wait");
    assert_eq!(shown(cx, &workspace), 0.0);
    assert!(!names(cx, handle).contains_key("chrome-pill"), "nothing is drawn of it");
}

#[gpui_kit::test]
fn the_pointer_leaving_the_band_and_the_window_puts_it_away_at_once_and_a_press_in_the_margin_does_too(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    bring(cx, handle);
    assert!(up(cx, &workspace));
    leave(cx, handle, (40.0, 0.0));
    assert!(!up(cx, &workspace), "the pointer left the window through its top edge: gone at once");
    bring(cx, handle);
    let (_, height) = band(cx, &workspace);
    press_at(cx, handle, MouseButton::Left, (300.0, height + 6.0), 1);
    assert!(!up(cx, &workspace), "a press in the margin is a press away from the buttons: gone at once");
}

#[gpui_kit::test]
fn the_pointer_at_the_right_end_of_the_top_strip_brings_it_as_it_does_at_the_left(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    let (width, height) = band(cx, &workspace);
    assert_eq!(width, 900.0, "the band is as wide as the window");
    assert!(height > 20.0, "and as high as the foot of the capsules: {height}");
    for at in [(880.0, 10.0), (450.0, 20.0), (899.0, 0.0), (100.0, height - 1.0)] {
        leave(cx, handle, OVER_THE_PANES);
        pass(cx, handle, 1300);
        assert!(!up(cx, &workspace), "the pointer is out of the window: the pill is away");
        point_at(cx, handle, at);
        assert!(up(cx, &workspace), "the pointer at {at:?} of the top strip brings it");
    }
    // Under the band the same places bring nothing.
    leave(cx, handle, OVER_THE_PANES);
    pass(cx, handle, 1300);
    point_at(cx, handle, (880.0, height + 6.0));
    assert!(!up(cx, &workspace), "the margin under the band brings nothing, at the right end as at the left");
}

#[gpui_kit::test]
fn with_motion_it_comes_in_120_ms_and_goes_in_120_ms_sliding_eight_points_and_the_windows_own_buttons_go_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    assert!(motion(cx, true), "motion is on");
    names(cx, handle);
    assert_eq!(shown(cx, &workspace), 0.0);
    point_at(cx, handle, IN_THE_STRIP);
    assert!(up(cx, &workspace), "the rule has it up at once");
    assert_eq!(shown(cx, &workspace), 0.0, "and the pill has not begun to come in the frame that started it");
    // A tenth of the time in, and the middle of it.
    pass(cx, handle, 12);
    let early = shown(cx, &workspace);
    assert!(early > 0.0 && early < 1.0, "on its way in after 12 ms: {early}");
    let (top_early, lights_early) = (capsule_top(cx, handle), lights_middle(cx, &workspace));
    pass(cx, handle, 48);
    let half = shown(cx, &workspace);
    assert!(half > early && half < 1.0, "half way in after 60 ms: {half}");
    assert_eq!(lights(cx, &workspace), half, "the window's own buttons are as clear as the pill, at every frame");
    let (top_half, lights_half) = (capsule_top(cx, handle), lights_middle(cx, &workspace));
    pass(cx, handle, 60);
    assert_eq!(shown(cx, &workspace), 1.0, "all the way in by 120 ms, exactly");
    let (top_rest, lights_rest) = (capsule_top(cx, handle).expect("drawn"), lights_middle(cx, &workspace));
    // The slide: eight points toward the top edge when the share is none, none when it is all, in between by the share. A probe says whole points, a real point is what the system is told.
    for (share, top, lights) in [(early, top_early, lights_early), (half, top_half, lights_half)] {
        let lifted = 8.0 * (1.0 - share);
        let top = top.expect("drawn while on its way");
        assert!((top_rest - top - lifted).abs() < 1.5, "the capsule {} points above its place at {share} of the way in, and should be {lifted}", top_rest - top);
        let asked = crate::scale::lens(lifted);
        assert!((lights_rest - lights - asked).abs() < 0.6, "the window's own buttons {} above their place at {share} of the way in, and should be {asked}", lights_rest - lights);
    }
    // And out again: the same time, the same eight points, the buttons clear again as they come back.
    point_at(cx, handle, OVER_THE_PANES);
    assert!(!up(cx, &workspace), "the rule puts it away in that very frame: there is no wait");
    assert_eq!(shown(cx, &workspace), 1.0, "and it has not begun to go in the frame that started it");
    pass(cx, handle, 60);
    let going = shown(cx, &workspace);
    assert!(going > 0.0 && going < 1.0, "on its way out after 60 ms: {going}");
    assert_eq!(lights(cx, &workspace), going);
    let lifted = 8.0 * (1.0 - going);
    let top_going = capsule_top(cx, handle).expect("drawn while on its way out");
    assert!((top_rest - top_going - lifted).abs() < 1.5, "the capsule {} points above its place at {going}, and should be {lifted}", top_rest - top_going);
    assert!(read(cx, &workspace, |ws| ws.describe_chrome()).is_some_and(|said| said.contains("pill down")));
    pass(cx, handle, 60);
    assert_eq!(shown(cx, &workspace), 0.0, "all the way out by 120 ms, exactly");
    assert_eq!(lights(cx, &workspace), 0.0);
    assert!(!names(cx, handle).contains_key("chrome-pill"), "nothing is drawn of it");
}

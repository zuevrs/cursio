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

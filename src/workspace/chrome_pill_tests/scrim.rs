//! The scrim under the pill that comes over the panes (b3303): drawn while the pill is and not while it is away, under the pill's capsules, and holding nothing (a press on its place falls on the
//! pane under it).

use super::*;

#[gpui_kit::test]
fn it_is_drawn_with_the_pill_under_its_capsules_and_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    let away = names(cx, handle);
    assert!(!away.contains_key("chrome-scrim"), "nothing is drawn at rest: {:?}", away.keys().collect::<Vec<_>>());
    let seen = bring(cx, handle);
    assert!(up(cx, &workspace), "the pill is up");
    let scrim = seen["chrome-scrim"];
    let capsules = ["chrome-pill-lights", "chrome-pill-buttons"].into_iter().filter_map(|name| seen.get(name)).collect::<Vec<_>>();
    assert!(!capsules.is_empty(), "the pill has a capsule: {:?}", seen.keys().collect::<Vec<_>>());
    // The capsules lie over it.
    for at in capsules {
        assert!(at[0] >= scrim[0] - 1.0 && at[0] + at[2] <= scrim[0] + scrim[2] + 1.0 && at[1] >= scrim[1] - 1.0 && at[1] + at[3] <= scrim[1] + scrim[3] + 1.0, "{at:?} is over the scrim {scrim:?}");
    }
    // The pointer leaves for the panes: the pill goes and the scrim with it.
    leave(cx, handle, OVER_THE_PANES);
    pass(cx, handle, 1300);
    assert!(!names(cx, handle).contains_key("chrome-scrim"), "it goes with the pill");
}

#[gpui_kit::test]
fn a_press_on_the_scrim_outside_the_capsules_falls_on_the_pane_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100, 101]);
    names(cx, handle);
    let seen = bring(cx, handle);
    let scrim = seen["chrome-scrim"];
    // The pane that has not the keyboard, and a place of it just under the foot of the pill's capsules (the margin that keeps the pill up is under them, and the scrim lies over it): the press
    // goes to the pane, with the pill still up.
    let foot = ["chrome-pill-lights", "chrome-pill-buttons"].into_iter().filter_map(|name| seen.get(name)).map(|at| at[1] + at[3]).fold(0.0_f32, f32::max);
    let focused = read(cx, &workspace, |ws| ws.tabs[0].focused);
    let (other, rect) = panes(cx, &workspace).into_iter().find(|(id, _)| *id != focused).expect("a second pane");
    let place = (rect.x + rect.w / 2.0, foot + 6.0);
    assert!(place.1 < scrim[1] + scrim[3] && place.0 < scrim[0] + scrim[2], "the place {place:?} is under the scrim {scrim:?}");
    point_at(cx, handle, place);
    assert!(up(cx, &workspace) && names(cx, handle).contains_key("chrome-scrim"), "the pill and its scrim are still there with the pointer at {place:?}");
    press_at(cx, handle, MouseButton::Left, place, 1);
    assert_eq!(read(cx, &workspace, |ws| ws.tabs[0].focused), other, "the pane under the scrim had the press");
}

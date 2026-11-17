//! The row at the top of a window of Windows (his A979b of 2026-11-17: «вообще не нравится как там шапка сделана, т.к. там светофор с другой стороны»), in each place that has one: the strip of the
//! tabs along the top, the list at the left with the bar's buttons over the heads, the list at the right, and the list put away. It does not wait for the lights of a Mac: the first control at
//! the left stands a margin from the edge, at rest and with the pill up. It keeps clear of the three buttons of the caption only while they or their pill are shown (`caption::room`): at rest the
//! head's own buttons (the search, the panel, the menu) stand at the edge, and with the pill up they keep clear of it, so the title of the first pane never goes under the pill (the rule that the
//! Mac's `chrome_pill_tests` pin for its lights). A window that keeps its buttons drawn keeps their room, as it did.

use super::*;

/// The three buttons of the system's own width, which the window drew in the bar before: what the row keeps clear for them unless it hides them.
const DRAWN_ROOM: f32 = 138.0;

/// How much of the right end of the top row the window keeps clear for the caption's buttons or its pill now.
fn room(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    cx.update_window(handle, |_, window, _| crate::caption::room(window)).expect("the window is open")
}

/// The control of the top row whose left edge is farthest to the left.
fn leftmost(seen: &BTreeMap<String, [f32; 4]>) -> Option<(String, [f32; 4])> {
    leaves(seen).into_iter().min_by(|a, b| a.1[0].total_cmp(&b.1[0]))
}

/// Everything that stands in the top row, from the left: what a failure shows of the row.
fn top_row(seen: &BTreeMap<String, [f32; 4]>) -> Vec<(&String, [f32; 4])> {
    let mut row: Vec<(&String, [f32; 4])> = seen.iter().filter(|(_, at)| at[1] + at[3] <= ROW_LIMIT).map(|(name, at)| (name, *at)).collect();
    row.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    row
}

// ---- the right end: the room is the pill's, and only while it is shown ----------------------------------------------------------------------

#[gpui_kit::test]
fn on_windows_the_row_keeps_no_room_for_the_buttons_at_rest_and_the_room_of_the_pill_only_while_it_is_shown_in_every_place(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for place in PLACES {
        let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, place, &[100]);
        drawn(cx, handle);
        assert_eq!(room(cx, handle), 0.0, "{place:?}: at rest the bar and the heads keep no room for buttons that are not drawn");
        point_at(cx, handle, IN_THE_BAND);
        assert!(up(cx, &workspace), "{place:?}: the pill is up");
        drawn(cx, handle);
        assert_eq!(room(cx, handle), pill::ROOM, "{place:?}: the row keeps the room of the pill while it is shown");
        leave(cx, handle, (WIDTH, 2.0));
        pass(cx, handle, 1400);
        assert!(!up(cx, &workspace), "{place:?}: the wait is over");
        drawn(cx, handle);
        assert_eq!(room(cx, handle), 0.0, "{place:?}: and the room goes with the pill");
    }
}

#[gpui_kit::test]
fn on_windows_the_buttons_of_the_head_stand_at_the_edge_at_rest_and_keep_clear_of_the_pill_while_it_is_shown_in_every_place(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for place in PLACES {
        let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, place, &[100]);
        let rest = drawn(cx, handle);
        let (name, at) = rightmost(&rest).unwrap_or_else(|| panic!("{place:?}: the top row has controls: {:?}", keys(&rest)));
        assert!(
            at[0] + at[2] > WIDTH - pill::ROOM,
            "{place:?}: at rest {name} {at:?} stands in the place where the pill comes (right of {}): nothing is kept clear for what is not drawn",
            WIDTH - pill::ROOM
        );
        assert!(WIDTH - (at[0] + at[2]) <= 40.0, "{place:?}: and it stands at the edge ({name} {at:?}), not {DRAWN_ROOM} points in from it as before: {:?}", top_row(&rest));
        point_at(cx, handle, IN_THE_BAND);
        assert!(up(cx, &workspace), "{place:?}: the pill is up");
        let shown = drawn(cx, handle);
        let capsule = shown["chrome-pill-caption"];
        for (name, at) in leaves(&shown) {
            assert!(!cross(at, capsule), "{place:?}: {name} {at:?} is under the pill {capsule:?}");
        }
        let (name, at) = rightmost(&shown).unwrap_or_else(|| panic!("{place:?}: the top row has controls with the pill up: {:?}", keys(&shown)));
        assert!(at[0] + at[2] <= capsule[0] + SAME, "{place:?}: with the pill up the last control {name} {at:?} ends before the pill {capsule:?}");
    }
}

#[gpui_kit::test]
fn on_windows_a_window_under_700_points_and_one_that_asks_for_always_keep_the_room_of_the_buttons_that_are_drawn(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for (width, way) in [(690.0, ChromeWhenListAway::Hover), (WIDTH, ChromeWhenListAway::Always)] {
        for place in PLACES {
            let (_guard, handle, _workspace) = open_in(cx, width, way, place, &[100]);
            let seen = drawn(cx, handle);
            assert_eq!(room(cx, handle), DRAWN_ROOM, "{place:?} at {width}, {way:?}: the row keeps the room that the drawn buttons take");
            let (name, at) = rightmost(&seen).unwrap_or_else(|| panic!("{place:?} at {width}, {way:?}: the top row has controls: {:?}", keys(&seen)));
            assert!(at[0] + at[2] <= width - DRAWN_ROOM + SAME, "{place:?} at {width}, {way:?}: {name} {at:?} stands under the buttons that are drawn: {:?}", top_row(&seen));
        }
    }
}

#[gpui_kit::test]
fn on_windows_the_key_that_is_changed_gives_the_room_back_at_once_and_takes_it_again(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, Place::ListLeft, &[100]);
    point_at(cx, handle, IN_THE_BAND);
    drawn(cx, handle);
    assert_eq!(room(cx, handle), pill::ROOM, "the pill is up and the row keeps its room");
    set_way(cx, &workspace, ChromeWhenListAway::Always);
    draw(cx, handle);
    assert_eq!(room(cx, handle), DRAWN_ROOM, "the key says always: the row keeps the room of the buttons that are drawn again");
    set_way(cx, &workspace, ChromeWhenListAway::Hover);
    draw(cx, handle);
    assert_eq!(room(cx, handle), 0.0, "the key says hover: nothing at rest");
}

// ---- the left end: no room for the lights of a Mac ---------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn on_windows_no_room_is_kept_at_the_left_for_the_lights_of_a_mac_and_the_title_of_the_first_pane_never_goes_under_the_pill(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for place in PLACES {
        for width in [720.0, WIDTH] {
            let (_guard, handle, workspace) = open_in(cx, width, ChromeWhenListAway::Hover, place, &[100]);
            let rest = drawn(cx, handle);
            point_at(cx, handle, (width - 30.0, 2.0));
            assert!(up(cx, &workspace), "{place:?} at {width}: the pill is up");
            let shown = drawn(cx, handle);
            let capsule = *shown.get("chrome-pill-caption").unwrap_or_else(|| panic!("{place:?} at {width}: the pill is drawn: {:?}", keys(&shown)));
            for (state, seen) in [("at rest", &rest), ("with the pill up", &shown)] {
                // The window's first control at the left stands a margin from its edge: a Mac keeps 78 points there for its lights, which a Windows window has not.
                let (name, at) = leftmost(seen).unwrap_or_else(|| panic!("{place:?} at {width}, {state}: the top row has controls: {:?}", keys(seen)));
                assert!(at[0] < 40.0, "{place:?} at {width}, {state}: {name} {at:?} begins at {}: no room is kept for lights: {:?}", at[0], top_row(seen));
                for part in ["pane-head-tile-100", "pane-head-name-100"] {
                    let at = *seen.get(part).unwrap_or_else(|| panic!("{place:?} at {width}, {state}: {part} is drawn: {:?}", keys(seen)));
                    if state == "with the pill up" {
                        assert!(!cross(at, capsule), "{place:?} at {width}: {part} {at:?} is under the pill {capsule:?}");
                    }
                }
            }
            // Nothing in the head moves at its left when the pill comes.
            for part in ["pane-head-tile-100", "pane-head-name-100"] {
                assert!((rest[part][0] - shown[part][0]).abs() <= SAME, "{place:?} at {width}: {part} stands at {} at rest and at {} with the pill up", rest[part][0], shown[part][0]);
            }
        }
    }
}

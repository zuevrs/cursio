//! The Quick Terminal's arithmetic and rules: where the panel goes, which display, what is kept, what a press does. Tests of logic: no window, no pointer, no screen.

use super::*;

fn area() -> Frame {
    Frame { x: 0.0, y: 0.0, w: 1440.0, h: 875.0 }
}

fn inside(inner: &Frame, outer: &Frame) -> bool {
    inner.x >= outer.x && inner.y >= outer.y && inner.x + inner.w <= outer.x + outer.w && inner.y + inner.h <= outer.y + outer.h
}

fn display(name: &str, x: f64, y: f64, w: f64, h: f64) -> Display {
    let whole = Frame { x, y, w, h };
    Display { name: name.to_string(), whole, free: Frame { x, y, w, h: h - 25.0 } }
}

fn two_displays() -> Vec<Display> {
    vec![display("Built-in", 0.0, 0.0, 1440.0, 900.0), display("Studio", 1440.0, -100.0, 1920.0, 1080.0)]
}

const EDGES: [QuickEdge; 5] = [QuickEdge::Off, QuickEdge::Top, QuickEdge::Left, QuickEdge::Right, QuickEdge::Bottom];

#[test]
fn with_no_edge_the_panel_is_half_the_display_each_way_in_the_middle() {
    let (across, down) = starting_shares(QuickEdge::Off);
    assert_eq!((across, down), (50, 50));
    assert_eq!(frame_in(area(), QuickEdge::Off, across, down), Frame { x: 360.0, y: 219.0, w: 720.0, h: 437.0 });
}

#[test]
fn against_the_top_or_the_bottom_it_is_all_the_width_and_a_fifth_of_the_height() {
    assert_eq!(starting_shares(QuickEdge::Top), (100, 20));
    assert_eq!(starting_shares(QuickEdge::Bottom), (100, 20));
    // A fifth of 875 is 175, which is under the least: the panel is as high as the least (the first draft of this line said 175 and the least was forgotten).
    assert_eq!(frame_in(area(), QuickEdge::Top, 100, 20), Frame { x: 0.0, y: 875.0 - LEAST.1, w: 1440.0, h: LEAST.1 });
    assert_eq!(frame_in(area(), QuickEdge::Bottom, 100, 20), Frame { x: 0.0, y: 0.0, w: 1440.0, h: LEAST.1 });
    // On a tall display a fifth is more than the least.
    let tall = Frame { x: 0.0, y: 0.0, w: 1440.0, h: 2000.0 };
    assert_eq!(frame_in(tall, QuickEdge::Top, 100, 20), Frame { x: 0.0, y: 1600.0, w: 1440.0, h: 400.0 });
    assert_eq!(frame_in(tall, QuickEdge::Bottom, 100, 20), Frame { x: 0.0, y: 0.0, w: 1440.0, h: 400.0 });
}

#[test]
fn against_a_side_it_is_a_fifth_of_the_width_and_all_the_height() {
    assert_eq!(starting_shares(QuickEdge::Left), (20, 100));
    assert_eq!(starting_shares(QuickEdge::Right), (20, 100));
    // A fifth of 1440 is 288, which is under the least: the panel is as wide as the least.
    assert_eq!(frame_in(area(), QuickEdge::Left, 20, 100), Frame { x: 0.0, y: 0.0, w: LEAST.0, h: 875.0 });
    assert_eq!(frame_in(area(), QuickEdge::Right, 20, 100), Frame { x: 1440.0 - LEAST.0, y: 0.0, w: LEAST.0, h: 875.0 });
    // On a wide display a fifth is more than the least.
    let wide = Frame { x: 0.0, y: 0.0, w: 3000.0, h: 1500.0 };
    assert_eq!(frame_in(wide, QuickEdge::Left, 20, 100), Frame { x: 0.0, y: 0.0, w: 600.0, h: 1500.0 });
}

#[test]
fn a_pinned_panel_with_less_than_the_whole_edge_is_in_the_middle_of_the_way_along_it() {
    let top = frame_in(area(), QuickEdge::Top, 60, 40);
    assert_eq!((top.w, top.h), (864.0, 350.0));
    assert_eq!(top.x, 288.0, "in the middle of the width");
    assert_eq!(top.y + top.h, area().top(), "touching the top");
    let right = frame_in(area(), QuickEdge::Right, 40, 60);
    assert_eq!(right.x + right.w, area().x + area().w, "touching the right edge");
    assert_eq!(right.y, ((875.0 - right.h) / 2.0).floor(), "in the middle of the height");
}

#[test]
fn the_least_wins_over_a_small_share_and_the_display_wins_over_the_least() {
    // A share of a fifth of a display 1440 wide is 288: the least.
    assert_eq!(frame_in(area(), QuickEdge::Off, 20, 20).w, LEAST.0);
    assert_eq!(frame_in(area(), QuickEdge::Off, 20, 20).h, LEAST.1);
    // A display smaller than the least is filled and not overflowed, whatever the edge and the shares.
    let small = Frame { x: 100.0, y: 50.0, w: 400.0, h: 200.0 };
    for edge in EDGES {
        for (across, down) in [(20, 20), (50, 50), (100, 100)] {
            let frame = frame_in(small, edge, across, down);
            assert_eq!(frame, small, "{edge:?} {across} {down}");
        }
    }
}

#[test]
fn a_share_outside_what_a_share_may_be_is_held_to_it() {
    for (asked, kept) in [(0, 20), (1, 20), (19, 20), (20, 20), (57, 57), (100, 100), (101, 100), (5000, 100), (u32::MAX, 100)] {
        assert_eq!(clamp_share(asked), kept, "{asked}");
    }
    assert_eq!(frame_in(area(), QuickEdge::Top, 0, 0), frame_in(area(), QuickEdge::Top, SHARE_LEAST, SHARE_LEAST));
    assert_eq!(frame_in(area(), QuickEdge::Top, u32::MAX, u32::MAX), frame_in(area(), QuickEdge::Top, SHARE_MOST, SHARE_MOST));
    // What the file says is held the same way, and the edge's own stands where it says nothing.
    assert_eq!(shares(QuickEdge::Off, Some(3), Some(900)), (20, 100));
    assert_eq!(shares(QuickEdge::Top, None, Some(60)), (100, 60));
    assert_eq!(shares(QuickEdge::Left, Some(35), None), (35, 100));
}

#[test]
fn a_display_that_is_not_a_rectangle_is_taken_for_the_screen_a_test_is_told_of() {
    let nothing = [
        Frame { x: 0.0, y: 0.0, w: 0.0, h: 0.0 },
        Frame { x: 0.0, y: 0.0, w: -5.0, h: 800.0 },
        Frame { x: f64::NAN, y: 0.0, w: 1440.0, h: 900.0 },
        Frame { x: 0.0, y: 0.0, w: f64::INFINITY, h: 900.0 },
        Frame { x: 0.0, y: 0.0, w: 1440.0, h: f64::NAN },
    ];
    for bad in nothing {
        for edge in EDGES {
            assert_eq!(frame_in(bad, edge, 50, 50), frame_in(crate::panel::FALLBACK.0, edge, 50, 50), "{bad:?} {edge:?}");
        }
    }
}

#[test]
fn the_panel_stays_on_its_display_wherever_the_display_is_and_whatever_it_is_asked() {
    let areas = [
        Frame { x: 0.0, y: 0.0, w: 1440.0, h: 875.0 },
        Frame { x: -1920.0, y: -200.0, w: 1920.0, h: 1055.0 },
        Frame { x: 1440.0, y: 300.0, w: 2560.0, h: 1415.0 },
        Frame { x: 0.0, y: 0.0, w: 300.0, h: 700.0 },
        Frame { x: -50.5, y: 10.25, w: 1000.5, h: 333.5 },
    ];
    for area in areas {
        for edge in EDGES {
            for across in [0, 20, 33, 50, 99, 100, 400] {
                for down in [0, 20, 50, 100, 7777] {
                    let frame = frame_in(area, edge, across, down);
                    assert!(inside(&frame, &area), "{area:?} {edge:?} {across} {down}: {frame:?}");
                    assert!(frame.w >= LEAST.0.min(area.w) && frame.h >= LEAST.1.min(area.h), "{area:?} {edge:?} {across} {down}: {frame:?}");
                }
            }
        }
    }
}

#[test]
fn the_display_is_the_one_with_the_pointer_the_one_with_the_window_or_the_primary() {
    let displays = two_displays();
    let name = |way, pointer, window| choose_display(&displays, way, pointer, window).map(|display| display.name.clone());
    // The pointer: the display that holds it; its left edge is in, the right edge of the one before it is not.
    assert_eq!(name(QuickDisplay::Mouse, Some((1500.0, 0.0)), None).as_deref(), Some("Studio"));
    assert_eq!(name(QuickDisplay::Mouse, Some((10.0, 10.0)), None).as_deref(), Some("Built-in"));
    assert_eq!(name(QuickDisplay::Mouse, Some((1440.0, 0.0)), None).as_deref(), Some("Studio"));
    assert_eq!(name(QuickDisplay::Mouse, Some((1439.9, 0.0)), None).as_deref(), Some("Built-in"));
    // The pointer is nowhere that a display is, or the system could not say: the primary.
    assert_eq!(name(QuickDisplay::Mouse, Some((9000.0, 9000.0)), None).as_deref(), Some("Built-in"));
    assert_eq!(name(QuickDisplay::Mouse, Some((f64::NAN, 0.0)), None).as_deref(), Some("Built-in"));
    assert_eq!(name(QuickDisplay::Mouse, None, None).as_deref(), Some("Built-in"));
    // The primary is the primary, wherever the pointer and the window are.
    assert_eq!(name(QuickDisplay::MenuBar, Some((1500.0, 0.0)), Some(Frame { x: 1500.0, y: 0.0, w: 800.0, h: 600.0 })).as_deref(), Some("Built-in"));
}

#[test]
fn a_window_on_two_displays_is_on_the_one_that_has_most_of_it() {
    let displays = two_displays();
    let name = |window| choose_display(&displays, QuickDisplay::Window, Some((10.0, 10.0)), window).map(|display| display.name.clone());
    assert_eq!(name(Some(Frame { x: 1500.0, y: 0.0, w: 800.0, h: 600.0 })).as_deref(), Some("Studio"));
    assert_eq!(name(Some(Frame { x: 100.0, y: 100.0, w: 800.0, h: 600.0 })).as_deref(), Some("Built-in"));
    // 300 of it is on the first display and 500 on the second.
    assert_eq!(name(Some(Frame { x: 1140.0, y: 0.0, w: 800.0, h: 600.0 })).as_deref(), Some("Studio"));
    // 500 and 300.
    assert_eq!(name(Some(Frame { x: 940.0, y: 0.0, w: 800.0, h: 600.0 })).as_deref(), Some("Built-in"));
    // The app in front has no window to look at, the window is on a display that is gone, or it is not a rectangle: the primary, not the pointer's.
    assert_eq!(name(None).as_deref(), Some("Built-in"));
    assert_eq!(name(Some(Frame { x: 9000.0, y: 9000.0, w: 800.0, h: 600.0 })).as_deref(), Some("Built-in"));
    assert_eq!(name(Some(Frame { x: f64::NAN, y: 0.0, w: 800.0, h: 600.0 })).as_deref(), Some("Built-in"));
}

#[test]
fn with_no_display_there_is_none_to_choose() {
    for way in [QuickDisplay::Mouse, QuickDisplay::Window, QuickDisplay::MenuBar] {
        assert!(choose_display(&[], way, Some((1.0, 1.0)), Some(area())).is_none());
    }
}

#[test]
fn what_a_drag_left_is_for_its_display_and_its_edge_and_is_held_to_what_a_share_may_be() {
    let displays = two_displays();
    let mut kept = Kept::default();
    assert!(kept.is_empty());
    kept.keep(&displays[1], QuickEdge::Left, 33, 4);
    assert_eq!(kept.shares_for(&displays[1], QuickEdge::Left), Some((33, 20)), "held to the least on the way in");
    assert_eq!(kept.shares_for(&displays[1], QuickEdge::Right), None, "another edge is another thing");
    assert_eq!(kept.shares_for(&displays[0], QuickEdge::Left), None, "another display is another thing");
    kept.keep(&displays[1], QuickEdge::Top, 100, 40);
    assert_eq!(kept.shares_for(&displays[1], QuickEdge::Left), None, "a display has one thing kept, the last");
    kept.forget_all();
    assert!(kept.is_empty());
    assert_eq!(kept.shares_for(&displays[1], QuickEdge::Top), None);
}

#[test]
fn a_display_that_is_gone_leaves_what_was_kept_for_it_unused_and_the_settings_stand() {
    let displays = two_displays();
    let gone = display("Old projector", 0.0, 0.0, 1024.0, 768.0);
    let mut kept = Kept::default();
    kept.keep(&gone, QuickEdge::Off, 80, 80);
    let settings = QuickTerminalConfig::default();
    // Nothing is kept for the display it opens on now: the shares are the settings' own.
    assert_eq!(place_on(&displays[0], &settings, &kept), frame_in(displays[0].free, QuickEdge::Off, 50, 50));
    // Kept for this display and this edge, the shares are the drag's.
    kept.keep(&displays[0], QuickEdge::Off, 80, 60);
    assert_eq!(place_on(&displays[0], &settings, &kept), frame_in(displays[0].free, QuickEdge::Off, 80, 60));
    // The person changed the edge in the settings: what the drag left was for another edge and is not used.
    let top = QuickTerminalConfig { edge: QuickEdge::Top, ..QuickTerminalConfig::default() };
    assert_eq!(place_on(&displays[0], &top, &kept), frame_in(displays[0].free, QuickEdge::Top, 100, 20));
    // A percent in the settings is used where nothing is kept.
    let wide = QuickTerminalConfig { edge: QuickEdge::Top, height: Some(35), ..QuickTerminalConfig::default() };
    assert_eq!(place_on(&displays[0], &wide, &Kept::default()), frame_in(displays[0].free, QuickEdge::Top, 100, 35));
}

#[test]
fn a_display_is_known_by_its_name_and_its_size() {
    let a = display("Studio", 0.0, 0.0, 1920.0, 1080.0);
    let b = display("Studio", 1440.0, 0.0, 2560.0, 1440.0);
    assert_ne!(a.key(), b.key(), "two displays of one make are two");
    assert_eq!(a.key(), display("Studio", 5000.0, 0.0, 1920.0, 1080.0).key(), "where it stands among the others is not what it is");
}

#[test]
fn what_is_kept_is_read_back_whole_and_a_file_that_is_not_ours_is_an_empty_one() {
    let folder = crate::testkit::scratch::dir("quick-terminal-kept");
    let path = folder.join(KEPT_FILE);
    assert!(Kept::read(&path).is_empty(), "no file is no shares");
    let displays = two_displays();
    let mut kept = Kept::default();
    kept.keep(&displays[0], QuickEdge::Bottom, 100, 35);
    kept.keep(&displays[1], QuickEdge::Off, 70, 70);
    kept.write(&path).unwrap();
    assert_eq!(Kept::read(&path), kept);
    // Whatever else is in the place, nothing is lost that mattered and nothing is broken by it.
    for garbage in [&b""[..], b"not json", b"[1,2,3]", b"{\"displays\": 5}", b"{\"displays\": {\"x\": {\"edge\": \"diagonal\", \"across\": 1, \"down\": 2}}}"] {
        std::fs::write(&path, garbage).unwrap();
        assert!(Kept::read(&path).is_empty(), "{:?}", String::from_utf8_lossy(garbage));
    }
    // A share written by hand outside the clamp is held to it on the way out.
    std::fs::write(&path, br#"{"displays": {"Built-in 1440x900": {"edge": "top", "across": 4000, "down": 1}}}"#).unwrap();
    assert_eq!(Kept::read(&path).shares_for(&displays[0], QuickEdge::Top), Some((100, 20)));
}

#[test]
fn what_a_drag_leaves_is_written_without_a_wait_for_the_disk() {
    // The end of a drag is on the window's own thread, with the panel under the pointer: a wait for the disk there (a full flush on a Mac) is a stall that the person feels, and what is kept is
    // three numbers that the next drag writes again.
    let folder = crate::testkit::scratch::dir("quick-terminal-kept-quick");
    let path = folder.join(KEPT_FILE);
    let displays = two_displays();
    let mut kept = Kept::default();
    kept.keep(&displays[0], QuickEdge::Top, 100, 30);
    let before = crate::testkit::atomic_file::kit::synced_here();
    kept.write(&path).unwrap();
    assert_eq!(crate::testkit::atomic_file::kit::synced_here(), before, "the write did not wait for the disk");
    assert_eq!(Kept::read(&path), kept, "and what it wrote is whole");
}

#[test]
fn a_press_shows_hides_takes_the_keyboard_or_waits_for_the_window_that_is_coming() {
    assert_eq!(press(false, false, false), Press::Show);
    assert_eq!(press(true, true, false), Press::Hide);
    assert_eq!(press(true, false, false), Press::Focus, "up but another window has the keyboard");
    assert_eq!(press(false, false, true), Press::Wait, "Cursio's window is being summoned");
    // A panel that is up goes away whatever the window is doing: waiting is only for coming up.
    assert_eq!(press(true, true, true), Press::Hide);
    assert_eq!(press(true, false, true), Press::Focus);
    assert_eq!(press(false, true, true), Press::Wait);
}

#[test]
fn the_panel_leaves_when_the_keyboard_does_only_when_asked_and_not_while_it_is_coming_up() {
    let long = SETTLE + Duration::from_millis(1);
    assert!(leaves_with_the_keyboard(true, false, long));
    assert!(!leaves_with_the_keyboard(false, false, long), "the setting is off: it stays on top");
    assert!(!leaves_with_the_keyboard(true, true, long), "it has the keyboard");
    assert!(!leaves_with_the_keyboard(true, false, Duration::ZERO), "the keyboard is still being moved about");
    assert!(!leaves_with_the_keyboard(true, false, SETTLE), "at the end of the settling time it is still settling");
}

#[test]
fn no_key_is_the_start_and_a_written_one_is_read_as_the_other_keys_are() {
    use crate::quick_entry::WantedKey;
    let mut settings = QuickTerminalConfig::default();
    assert_eq!(wanted_key(&settings), WantedKey::None);
    settings.key = "   ".to_string();
    assert_eq!(wanted_key(&settings), WantedKey::None);
    settings.key = "ctrl-alt-t".to_string();
    assert!(matches!(wanted_key(&settings), WantedKey::Key(_)));
    settings.key = "ctrl-alt-".to_string();
    assert!(matches!(wanted_key(&settings), WantedKey::Invalid(_)));
}

#[test]
fn against_an_edge_only_the_side_that_faces_away_from_it_can_be_dragged_and_in_the_middle_all_four() {
    assert_eq!(grips(QuickEdge::Top), &[Grip::Bottom]);
    assert_eq!(grips(QuickEdge::Bottom), &[Grip::Top]);
    assert_eq!(grips(QuickEdge::Left), &[Grip::Right]);
    assert_eq!(grips(QuickEdge::Right), &[Grip::Left]);
    assert_eq!(grips(QuickEdge::Off).len(), 4);
    for edge in EDGES {
        assert!(!grips(edge).is_empty(), "{edge:?}: a panel can always be made bigger or smaller");
    }
}

#[test]
fn a_drag_asks_for_the_share_that_the_pointer_is_at_and_only_for_the_one_the_side_changes() {
    let area = area();
    // Against the top the share of the height is how far down from the top the pointer is; against the bottom, how far up from the bottom.
    assert_eq!(dragged(QuickEdge::Top, Grip::Bottom, area, (700.0, 700.0)), (None, Some(20)));
    assert_eq!(dragged(QuickEdge::Top, Grip::Bottom, area, (700.0, 437.5)), (None, Some(50)));
    assert_eq!(dragged(QuickEdge::Bottom, Grip::Top, area, (0.0, 437.5)), (None, Some(50)));
    // Against a side the share of the width is how far from that side.
    assert_eq!(dragged(QuickEdge::Left, Grip::Right, area, (720.0, 10.0)), (Some(50), None));
    assert_eq!(dragged(QuickEdge::Right, Grip::Left, area, (720.0, 10.0)), (Some(50), None));
    // In the middle the panel grows to both sides: twice how far the pointer is from the middle of the display.
    assert_eq!(dragged(QuickEdge::Off, Grip::Right, area, (720.0 + 360.0, 0.0)), (Some(50), None));
    assert_eq!(dragged(QuickEdge::Off, Grip::Left, area, (720.0 - 360.0, 0.0)), (Some(50), None));
    assert_eq!(dragged(QuickEdge::Off, Grip::Top, area, (0.0, 437.5 + 175.0)), (None, Some(40)));
    assert_eq!(dragged(QuickEdge::Off, Grip::Bottom, area, (0.0, 437.5 - 175.0)), (None, Some(40)));
}

#[test]
fn a_drag_past_the_ends_is_held_to_them_and_one_that_cannot_be_read_asks_for_nothing() {
    let area = area();
    assert_eq!(dragged(QuickEdge::Left, Grip::Right, area, (5.0, 0.0)), (Some(SHARE_LEAST), None), "no thinner than the least share");
    assert_eq!(dragged(QuickEdge::Left, Grip::Right, area, (99999.0, 0.0)), (Some(SHARE_MOST), None), "no wider than the display");
    assert_eq!(dragged(QuickEdge::Left, Grip::Right, area, (-500.0, 0.0)), (Some(SHARE_LEAST), None), "a pointer on the other side of the edge");
    // A side that cannot be dragged asks for nothing, nor does a pointer that is not a point, or an area that is not a rectangle.
    assert_eq!(dragged(QuickEdge::Left, Grip::Left, area, (500.0, 0.0)), (None, None));
    assert_eq!(dragged(QuickEdge::Top, Grip::Top, area, (500.0, 0.0)), (None, None));
    assert_eq!(dragged(QuickEdge::Left, Grip::Right, area, (f64::NAN, 0.0)), (None, None));
    assert_eq!(dragged(QuickEdge::Top, Grip::Bottom, area, (0.0, f64::INFINITY)), (None, None));
    assert_eq!(dragged(QuickEdge::Left, Grip::Right, Frame { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, (5.0, 5.0)), (None, None));
}

#[test]
fn the_side_that_is_dragged_ends_up_where_the_pointer_let_go_to_within_a_percent() {
    let area = area();
    // Down from the top: the lower side of the panel is under the pointer. (The least height, 280, is left alone: the pointers are further from the top than that.)
    for pointer_y in [500.0, 400.0, 300.0] {
        let (_, down) = dragged(QuickEdge::Top, Grip::Bottom, area, (500.0, pointer_y));
        let frame = frame_in(area, QuickEdge::Top, 100, down.expect("the height is asked for"));
        assert!((frame.y - pointer_y).abs() <= area.h / 100.0, "{pointer_y}: {frame:?}");
    }
    // Out from the left side: the right side of the panel is under the pointer.
    for pointer_x in [600.0, 900.0, 1200.0] {
        let (across, _) = dragged(QuickEdge::Left, Grip::Right, area, (pointer_x, 10.0));
        let frame = frame_in(area, QuickEdge::Left, across.expect("the width is asked for"), 100);
        assert!((frame.x + frame.w - pointer_x).abs() <= area.w / 100.0, "{pointer_x}: {frame:?}");
    }
}

#[test]
fn the_glass_is_carried_past_the_window_on_the_side_of_the_edge_and_so_is_square_where_it_touches_it() {
    let radius = 12.0;
    let shape = |edge| glass_shape(600.0, 400.0, edge, radius);
    let whole = |x, y, w, h| crate::panel::Shape { x, y, w, h, radius };
    assert_eq!(shape(QuickEdge::Off), whole(0.0, 0.0, 600.0, 400.0));
    assert_eq!(shape(QuickEdge::Top), whole(0.0, -12.0, 600.0, 412.0), "above the window, so the window cuts the top corners off");
    assert_eq!(shape(QuickEdge::Bottom), whole(0.0, 0.0, 600.0, 412.0), "below it");
    assert_eq!(shape(QuickEdge::Left), whole(-12.0, 0.0, 612.0, 400.0));
    assert_eq!(shape(QuickEdge::Right), whole(0.0, 0.0, 612.0, 400.0));
}

#[test]
fn a_scripted_run_has_the_one_screen_every_picture_is_told_of_and_the_ceiling_is_where_the_first_display_ends() {
    let scripted = displays(true);
    assert_eq!(scripted.len(), 1, "one screen, whatever this computer has");
    assert_eq!(scripted[0].free, crate::panel::FALLBACK.0);
    assert_eq!(ceiling(&scripted), crate::panel::FALLBACK.1);
    // The ceiling is the top of the display with the menu bar, which is the first one, and the fallback's where there is none.
    assert_eq!(ceiling(&two_displays()), 900.0);
    assert_eq!(ceiling(&[]), crate::panel::FALLBACK.1);
}

#[test]
fn a_key_the_system_does_not_give_and_one_the_file_cannot_say_are_each_a_line_and_no_key_is_none() {
    use crate::quick_entry::WantedKey;
    assert_eq!(key_problem(&WantedKey::None, "taken"), None);
    let mut settings = QuickTerminalConfig { key: "ctrl-alt-t".to_string(), ..QuickTerminalConfig::default() };
    let line = key_problem(&wanted_key(&settings), "already in use").expect("a line for a key the system refused");
    assert!(line.contains("already in use"), "it says what the system answered: {line}");
    settings.key = "ctrl-alt-".to_string();
    let line = key_problem(&wanted_key(&settings), "never said").expect("a line for a key that is no key");
    assert!(!line.contains("never said"), "a key the file cannot say is the file's fault and not the system's: {line}");
}

#[test]
fn command_and_w_alone_put_the_panel_away_and_no_other_chord_does() {
    let stroke = |text: &str| crate::testkit::keys::parse(text).expect("a keystroke");
    assert!(host::closes_the_panel(&stroke("cmd-w")));
    for other in ["w", "shift-cmd-w", "alt-cmd-w", "ctrl-cmd-w", "cmd-q", "cmd-e", "ctrl-w", "alt-w"] {
        assert!(!host::closes_the_panel(&stroke(other)), "{other} leaves the panel where it is");
    }
}

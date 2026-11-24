//! The pill that follows the pointer down the list leans (b3345, Rex Beta's way): a quick pointer tilts it, up to four degrees about its near corner, and it swings a little past and comes
//! level when the pointer stops, where the window shows motion; where it does not, or for a picture that is kept still, it is the plain pill that it always was. What is read is what the
//! window painted turned (`lean::painted`) and the box that the pill takes, which a lean never changes. The card of a Sessions row that is carried to a pane leans the same way; the chip of
//! the strip does not.

use crate::tabs::TabGhost;
use crate::tabs::lean::{self, Painted};
use crate::tabs::sway::MOST;
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{spots, window};
use crate::workspace::tab_hook::{HookGhost, Says};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Modifiers, MouseMoveEvent, SharedString, TestAppContext, point, px};
use std::{cell::RefCell, rc::Rc, time::Duration};

/// A window that has nothing in it but the pill of a tab that was taken at (20, 12) of its row, with the words `says` under its name.
fn carried(cx: &mut TestAppContext, says: Says) -> (crate::probe::WindowGuard, AnyWindowHandle) {
    let (guard, handle, _view) = window(cx, move |_, _| {
        HookGhost::new(SharedString::from("a tab"), Theme::new(Appearance::Dark), (20.0, 12.0), Rc::new(RefCell::new(says.clone())))
    });
    (guard, handle)
}

/// The pointer is at `(x, y)` of the window `ms` milliseconds of the motion clock after it was where it was, and a frame is drawn.
fn pointer_after(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64, (x, y): (f32, f32)) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(MouseMoveEvent { position: point(px(x), px(y)), pressed_button: None, modifiers: Modifiers::default() }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The angles that the plate was painted at, oldest first.
fn plates(painted: &[Painted]) -> Vec<f32> {
    painted.iter().filter_map(|piece| if let Painted::Plate { degrees, .. } = piece { Some(*degrees) } else { None }).collect()
}

/// The box that the last plate in `painted` filled.
fn plate_box(painted: &[Painted]) -> Option<[f32; 4]> {
    painted.iter().rev().find_map(|piece| if let Painted::Plate { bounds, .. } = piece { Some(*bounds) } else { None })
}

/// The box of what is carried, whose probe name starts with `prefix`, in a frame drawn as a picture that is kept still: no motion in it, whatever the window is showing.
fn box_when_still(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> [f32; 4] {
    cx.update_window(handle, |_, window, cx| {
        crate::widgets::still(|| {
            window.render_frame(cx);
            crate::probe::forget_named(prefix);
            window.render_frame(cx);
        });
        crate::probe::all()
            .lines()
            .find_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                name.starts_with(prefix).then_some(())?;
                let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                <[f32; 4]>::try_from(at).ok()
            })
            .expect("the pill is drawn")
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_pill_carried_quickly_down_the_list_leans_the_way_the_pointer_pulls_and_comes_level_when_it_stops(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle) = carried(cx, Says::default());
    pointer_after(cx, handle, 0, (20.0, 200.0));
    let _ = lean::painted();
    // The pointer goes down 10 points a frame of 16 ms, which is 625 points a second: the pill, held at its corner, trails it and its far end is the higher (a turn against the clock).
    let mut angles = Vec::new();
    for frame in 1..=30u32 {
        pointer_after(cx, handle, 16, (20.0, 200.0 + 10.0 * frame as f32));
        angles.extend(plates(&lean::painted()));
    }
    let leaning = *angles.last().expect("a pill that is carried is painted");
    assert!((-MOST..-1.0).contains(&leaning), "it leans while the pointer pulls it down, and no more than {MOST} degrees: {leaning}");
    assert!(angles.iter().all(|angle| angle.abs() <= MOST), "at no frame past {MOST}: {angles:?}");
    // The pointer stops: the frames go on and the pill swings back, and comes level.
    let mut after = Vec::new();
    for _ in 0..150 {
        pointer_after(cx, handle, 16, (20.0, 500.0));
        after.extend(plates(&lean::painted()));
    }
    assert_eq!(after.last().copied(), Some(0.0), "the pointer is at rest and the pill is level again: {:?}", &after[after.len().saturating_sub(5)..]);
    let words = lean::painted();
    pointer_after(cx, handle, 16, (20.0, 500.0));
    assert!(
        lean::painted().iter().all(|piece| !matches!(piece, Painted::Words { .. })),
        "a level pill has its words painted by the text system as any text is: {words:?}"
    );
}

#[gpui_kit::test]
fn a_pointer_that_goes_up_leans_the_pill_the_other_way(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle) = carried(cx, Says::default());
    pointer_after(cx, handle, 0, (20.0, 600.0));
    let _ = lean::painted();
    let mut angle = 0.0;
    for frame in 1..=30u32 {
        pointer_after(cx, handle, 16, (20.0, 600.0 - 10.0 * frame as f32));
        angle = plates(&lean::painted()).last().copied().unwrap_or(angle);
    }
    assert!(angle > 1.0 && angle <= MOST, "pulled up it leans with the clock: {angle}");
}

#[gpui_kit::test]
fn the_words_of_a_leaning_pill_are_painted_turned_by_the_angle_of_its_plate(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle) = carried(cx, Says { words: Some("Add under the Manager".into()), refuses: false });
    pointer_after(cx, handle, 0, (20.0, 200.0));
    let _ = lean::painted();
    let mut words_turned = 0;
    for frame in 1..=20u32 {
        pointer_after(cx, handle, 16, (20.0, 200.0 + 10.0 * frame as f32));
        let seen = lean::painted();
        let plate = plates(&seen);
        // Whatever the text system lays out of the line, each turned piece is turned by the one angle of its frame.
        for piece in &seen {
            if let Painted::Words { degrees, .. } = piece {
                words_turned += 1;
                assert_eq!(Some(degrees), plate.last(), "the words and the plate of one frame are turned alike: {seen:?}");
            }
        }
    }
    assert!(words_turned >= 2, "the name and the second line are painted turned once the pill leans: {words_turned} pieces in twenty frames");
}

#[gpui_kit::test]
fn the_pill_takes_the_same_box_whether_it_leans_or_not(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle) = carried(cx, Says { words: Some("Add under the Manager".into()), refuses: false });
    pointer_after(cx, handle, 0, (20.0, 200.0));
    for frame in 1..=20u32 {
        pointer_after(cx, handle, 16, (20.0, 200.0 + 10.0 * frame as f32));
    }
    let _ = lean::painted();
    let leaning = spots(cx, handle, "side-ghost-").values().next().copied().expect("the pill is drawn");
    assert!(!plates(&lean::painted()).is_empty(), "the pill that was read was the one that leans");
    let plain = box_when_still(cx, handle, "side-ghost-");
    assert!(plates(&lean::painted()).is_empty(), "a picture that is kept still has no lean: nothing was painted turned");
    for (tilted, flat) in leaning.iter().zip(plain) {
        assert!((tilted - flat).abs() <= 0.5, "a lean paints turned and lays out where it did: {leaning:?} against {plain:?}");
    }
}

#[gpui_kit::test]
fn a_pill_in_a_picture_kept_still_is_the_plain_pill_and_leans_not_at_all(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle) = carried(cx, Says::default());
    pointer_after(cx, handle, 0, (20.0, 200.0));
    let _ = lean::painted();
    cx.update_window(handle, |_, window, cx| {
        crate::widgets::still(|| {
            for frame in 1..=20u32 {
                crate::widgets::advance_clock(Duration::from_millis(16));
                let _ = window.dispatch_event(
                    gpui_kit::PlatformInput::MouseMove(MouseMoveEvent {
                        position: point(px(20.0), px(200.0 + 10.0 * frame as f32)),
                        pressed_button: None,
                        modifiers: Modifiers::default(),
                    }),
                    cx,
                );
                window.render_frame(cx);
            }
        });
    })
    .expect("the window is open");
    assert!(lean::painted().is_empty(), "where motion is not shown nothing of the pill is turned");
}

/// A window that has nothing in it but the card that a Sessions row becomes while it is carried to a pane, or, with `chip`, the lifted chip of the strip.
fn carried_card(cx: &mut TestAppContext, chip: bool) -> (crate::probe::WindowGuard, AnyWindowHandle) {
    let (guard, handle, _view) = window(cx, move |_, _| {
        let ghost = TabGhost::new(SharedString::from("a session"), Theme::new(Appearance::Dark));
        if chip { ghost.of_chip(30.0) } else { ghost }
    });
    (guard, handle)
}

#[gpui_kit::test]
fn a_card_carried_to_a_pane_leans_the_way_the_pointer_pulls_and_comes_level_when_it_stops(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle) = carried_card(cx, false);
    // The card is held near its left end, and the pointer goes down 10 points a frame of 16 ms: the card trails it, with its far end the higher.
    pointer_after(cx, handle, 0, (4.0, 100.0));
    let _ = lean::painted();
    let mut angles = Vec::new();
    let mut words = Vec::new();
    for frame in 1..=30u32 {
        pointer_after(cx, handle, 16, (4.0, 100.0 + 10.0 * frame as f32));
        let seen = lean::painted();
        angles.extend(plates(&seen));
        words.extend(seen.into_iter().filter_map(|piece| if let Painted::Words { degrees, .. } = piece { Some(degrees) } else { None }));
    }
    let leaning = *angles.last().expect("a card that is carried is painted");
    assert!((-MOST..-0.5).contains(&leaning), "it leans while the pointer pulls it down, and no more than {MOST} degrees: {leaning}");
    assert!(angles.iter().all(|angle| angle.abs() <= MOST), "at no frame past {MOST}: {angles:?}");
    assert!(!words.is_empty() && words.iter().all(|degrees| angles.contains(degrees)), "its words are turned by the angles of its plate: {words:?} against {angles:?}");
    // The pointer stops: the card swings back and comes level.
    let mut after = Vec::new();
    for _ in 0..150 {
        pointer_after(cx, handle, 16, (4.0, 400.0));
        after.extend(plates(&lean::painted()));
    }
    assert_eq!(after.last().copied(), Some(0.0), "the pointer is at rest and the card is level again: {:?}", &after[after.len().saturating_sub(5)..]);
}

#[gpui_kit::test]
fn the_chip_of_the_strip_is_never_leaned_whatever_the_pointer_does(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // The chip that a tab of the strip becomes when it is carried: the pointer goes as quickly as it likes and nothing of it is painted turned.
    let (_guard, handle) = carried_card(cx, true);
    pointer_after(cx, handle, 0, (4.0, 100.0));
    for frame in 1..=20u32 {
        pointer_after(cx, handle, 16, (4.0, 100.0 + 10.0 * frame as f32));
    }
    assert!(lean::painted().is_empty(), "the chip of the strip stays upright");
}

#[gpui_kit::test]
fn the_card_takes_the_same_box_whether_it_leans_or_not(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle) = carried_card(cx, false);
    pointer_after(cx, handle, 0, (4.0, 100.0));
    for frame in 1..=20u32 {
        pointer_after(cx, handle, 16, (4.0, 100.0 + 10.0 * frame as f32));
    }
    let _ = lean::painted();
    let leaning = spots(cx, handle, "tab-ghost").values().next().copied().expect("the card is drawn");
    assert!(!plates(&lean::painted()).is_empty(), "the card that was read was the one that leans");
    let plain = box_when_still(cx, handle, "tab-ghost");
    assert!(plates(&lean::painted()).is_empty(), "a picture that is kept still has no lean");
    for (tilted, flat) in leaning.iter().zip(plain) {
        assert!((tilted - flat).abs() <= 0.5, "a lean paints turned and lays out where it did: {leaning:?} against {plain:?}");
    }
}

#[gpui_kit::test]
fn the_plate_of_a_leaning_pill_and_of_a_leaning_card_fills_the_box_that_each_takes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // The plate is painted over the box of what is carried, whatever the lean: it is the thing that is turned, and the box that the window reads is where it was laid out.
    for (prefix, pill) in [("side-ghost-", true), ("tab-ghost", false)] {
        let (_guard, handle) =
            if pill { carried(cx, Says { words: Some("Add under the Manager".into()), refuses: false }) } else { carried_card(cx, false) };
        pointer_after(cx, handle, 0, (4.0, 200.0));
        for frame in 1..=20u32 {
            pointer_after(cx, handle, 16, (4.0, 200.0 + 10.0 * frame as f32));
        }
        let _ = lean::painted();
        let taken = spots(cx, handle, prefix).values().next().copied().expect("what is carried is drawn");
        let filled = plate_box(&lean::painted()).expect("what is carried leans, and its plate is painted");
        for (plate, laid) in filled.iter().zip(taken) {
            assert!((plate - laid).abs() <= 0.5, "{prefix}: the plate fills the box that is laid out: {filled:?} against {taken:?}");
        }
    }
}

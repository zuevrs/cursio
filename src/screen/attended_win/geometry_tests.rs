//! Places on a screen of several monitors of different scales: what the agent is told, what the host is told, and what is not believed.

use super::backend::{Element, Monitor, Rect};
use super::fake_tests::{Fake, LEASE, OTHER, Rig, SAVE_AT, WINDOW, WINDOW_AT, code, is_ok, preview_of};
use super::revoke::State;
use serde_json::json;

type Change = fn(&mut Fake);

fn monitor(id: u32, x: i32, y: i32, w: i32, h: i32, dpi: u32) -> Monitor {
    Monitor { id, rect: Rect::new(x, y, w, h), dpi }
}

fn state_of(rig: &Rig) -> Option<State> {
    rig.adapter.bindings.get(LEASE).map(|binding| binding.state)
}

fn shift(element: &mut Element, dx: i32, dy: i32) {
    if let Some(rect) = element.rect.as_mut() {
        rect.x += dx;
        rect.y += dy;
    }
    for child in &mut element.children {
        shift(child, dx, dy);
    }
}

/// Drags the window, and everything in it, by this much.
fn drag(fake: &mut Fake, dx: i32, dy: i32) {
    let window = fake.window_mut(WINDOW);
    window.rect.x += dx;
    window.rect.y += dy;
    for root in &mut fake.tree_mut(WINDOW).roots {
        shift(root, dx, dy);
    }
}

/// A rectangle as a monitor of another scale draws it, from the corner of the window: every size in pixels is as much larger as the scale is.
fn grown(rect: Rect, dpi: u32) -> Rect {
    let grow = |value: i32| value * i32::try_from(dpi).expect("a small number") / 96;
    Rect::new(WINDOW_AT.x + grow(rect.x - WINDOW_AT.x), WINDOW_AT.y + grow(rect.y - WINDOW_AT.y), grow(rect.w), grow(rect.h))
}

fn grow_all(element: &mut Element, dpi: u32) {
    if let Some(rect) = element.rect.as_mut() {
        *rect = grown(*rect, dpi);
    }
    for child in &mut element.children {
        grow_all(child, dpi);
    }
}

/// The same window as it is on a monitor of this scale: it counts in the pixels of that monitor.
fn rescale(fake: &mut Fake, dpi: u32) {
    let window = fake.window_mut(WINDOW);
    window.rect = grown(window.rect, dpi);
    window.dpi = dpi;
    for root in &mut fake.tree_mut(WINDOW).roots {
        grow_all(root, dpi);
    }
    fake.monitors = vec![monitor(1, 0, 0, 3840, 2160, dpi)];
}

#[test]
fn places_are_told_in_points_of_the_window_from_its_corner() {
    let mut rig = Rig::new();
    let answer = rig.call(&preview_of(LEASE));
    assert_eq!(answer["tree"]["window"]["size"], json!([800.0, 600.0]));
    assert_eq!(answer["tree"]["elements"][1]["at"], json!([20.0, 40.0, 80.0, 30.0]));

    // The window says that its pixels are a third as large again as a point: what is told is the pixels divided by that.
    let mut rig = Rig::new();
    rig.fake().window_mut(WINDOW).dpi = 144;
    let answer = rig.call(&preview_of(LEASE));
    assert!(is_ok(&answer), "{answer}");
    let window = &answer["tree"]["window"];
    assert_eq!((window["dpi"].clone(), window["scale"].clone()), (json!(144), json!(1.5)));
    assert_eq!(window["size"], json!([533.3, 400.0]));
    assert_eq!(answer["tree"]["elements"][1]["at"], json!([13.3, 26.7, 53.3, 20.0]));
    assert_eq!(window["virtualized"], json!(true), "the monitor counts in other pixels than the window does");
}

#[test]
fn the_agent_is_told_the_same_places_on_a_monitor_of_any_scale() {
    let mut told = Vec::new();
    for dpi in [96, 144, 192] {
        let mut rig = Rig::new();
        rescale(rig.fake(), dpi);
        let answer = rig.call(&preview_of(LEASE));
        assert!(is_ok(&answer), "{dpi}: {answer}");
        let window = &answer["tree"]["window"];
        assert_eq!(window["dpi"], json!(dpi));
        assert_eq!(window["virtualized"], json!(false), "{dpi}");
        told.push((window["size"].clone(), answer["tree"]["elements"].clone()));
    }
    assert_eq!(told[0].0, json!([800.0, 600.0]));
    assert_eq!(told[1], told[0], "150 percent");
    assert_eq!(told[2], told[0], "200 percent");
}

#[test]
fn what_is_framed_and_what_is_called_is_in_the_pixels_of_the_monitor() {
    for dpi in [96, 144, 192] {
        let mut rig = Rig::new();
        rescale(rig.fake(), dpi);
        let (generation, frame) = rig.open();
        let shown = rig.show(&generation, &frame, 2, "invoke");
        assert!(is_ok(&shown), "{dpi}: {shown}");
        let pixels = rig.fake().element_mut(2).rect;
        assert_eq!(rig.fake().lit, pixels, "{dpi}: the host frames the pixels");
        assert_eq!(pixels, Some(grown(SAVE_AT, dpi)), "{dpi}");
        assert_eq!(shown["evidence"]["element"]["at"], json!([20.0, 40.0, 80.0, 30.0]), "{dpi}: the agent is told points");
        assert_eq!(shown["evidence"]["monitor"], json!(1));
        assert!(is_ok(&rig.act(&generation, &frame, 2, "invoke")), "{dpi}");
        assert_eq!(rig.fake().done.len(), 1, "{dpi}");
    }
}

#[test]
fn a_monitor_to_the_left_or_above_has_places_below_zero() {
    let layouts = [
        ("left", vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, -1920, 0, 1920, 1080, 96)], (-1100, 0)),
        ("above", vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 0, -1080, 1920, 1080, 96)], (0, -900)),
        ("both", vec![monitor(2, -1920, -1080, 1920, 1080, 96), monitor(1, 0, 0, 1920, 1080, 96)], (-1100, -900)),
    ];
    for (name, layout, (dx, dy)) in layouts {
        let mut rig = Rig::new();
        rig.fake().monitors = layout;
        drag(rig.fake(), dx, dy);
        let (generation, frame) = rig.open();
        let shown = rig.show(&generation, &frame, 2, "invoke");
        assert!(is_ok(&shown), "{name}: {shown}");
        assert_eq!(shown["evidence"]["monitor"], json!(2), "{name}");
        assert_eq!(shown["evidence"]["element"]["at"], json!([20.0, 40.0, 80.0, 30.0]), "{name}");
        assert_eq!(rig.fake().lit, Some(Rect::new(SAVE_AT.x + dx, SAVE_AT.y + dy, SAVE_AT.w, SAVE_AT.h)), "{name}");
        assert!(is_ok(&rig.act(&generation, &frame, 2, "invoke")), "{name}");
        assert_eq!(rig.fake().done.len(), 1, "{name}");
    }
}

#[test]
fn a_window_between_two_monitors_is_on_the_one_that_holds_most_of_it() {
    // The window is 800 wide, and the monitors meet at 1920.
    let cases = [(1500, 1), (1500, 2), (1600, 2), (1600, 1), (1520, 1), (1520, 2)];
    for (x, ids) in cases {
        for reversed in [false, true] {
            // `ids` 1 has the lower number on the left monitor, 2 on the right one.
            let (left, right) = if ids == 1 { (1, 2) } else { (2, 1) };
            let mut layout = vec![monitor(left, 0, 0, 1920, 1080, 96), monitor(right, 1920, 0, 1920, 1080, 96)];
            if reversed {
                layout.reverse();
            }
            let expected = match x {
                1500 => left,
                1600 => right,
                _ => 1,
            };
            let mut rig = Rig::new();
            rig.fake().monitors = layout;
            drag(rig.fake(), x - WINDOW_AT.x, 0);
            let answer = rig.call(&preview_of(LEASE));
            assert!(is_ok(&answer), "{x} {ids} {reversed}: {answer}");
            assert_eq!(answer["tree"]["window"]["monitor"], json!(expected), "{x} {ids} {reversed}");
        }
    }
}

#[test]
fn an_element_over_the_gap_between_two_monitors_is_seen_when_most_of_it_is_on_one() {
    // Nothing is between 1000 and 1100, and the window is across both.
    let cases = [
        (Rect::new(950, 140, 80, 30), true),
        (Rect::new(960, 140, 80, 30), true),
        (Rect::new(961, 140, 80, 30), false),
        (Rect::new(980, 140, 80, 30), false),
        (Rect::new(1020, 140, 60, 30), false),
        (Rect::new(1050, 140, 80, 30), false),
        (Rect::new(1070, 140, 80, 30), true),
    ];
    for (place, seen) in cases {
        let mut rig = Rig::new();
        rig.fake().monitors = vec![monitor(1, 0, 0, 1000, 1080, 96), monitor(2, 1100, 0, 1000, 1080, 96)];
        rig.fake().window_mut(WINDOW).rect = Rect::new(900, 100, 1000, 600);
        rig.fake().element_mut(2).rect = Some(place);
        let (generation, frame) = rig.open();
        let answer = rig.show(&generation, &frame, 2, "invoke");
        if seen {
            assert!(is_ok(&answer), "{place:?}: {answer}");
            assert_eq!(rig.fake().lit, Some(place));
        } else {
            assert_eq!(code(&answer), "offscreen_element", "{place:?}: {answer}");
            assert_eq!(rig.fake().lit, None, "{place:?}");
            assert_eq!(state_of(&rig), Some(State::Active), "{place:?}: an element in the gap is not the window's fault");
        }
    }
}

#[test]
fn a_window_that_is_on_no_monitor_pauses_the_lease() {
    let gone: [(&str, Change); 3] = [
        ("dragged off", |fake| fake.window_mut(WINDOW).rect.x += 5000),
        ("monitor unplugged", |fake| fake.monitors.clear()),
        ("monitor moved away", |fake| fake.monitors[0].rect.x += 4000),
    ];
    for (what, change) in gone {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        change(rig.fake());
        let answer = rig.show(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), "off_screen", "{what}: {answer}");
        assert_eq!(state_of(&rig), Some(State::Paused("off_screen")), "{what}");
        assert_eq!(rig.fake().lit, None, "{what}");
        assert_eq!(code(&rig.call(&preview_of(LEASE))), "paused", "{what}");
    }
}

#[test]
fn a_scale_that_is_unknown_or_not_counted_pauses_the_lease() {
    let cases: [(&str, &str, Change); 7] = [
        ("dpi_unknown", "zero", |fake| fake.window_mut(WINDOW).dpi = 0),
        ("dpi_unknown", "below the range", |fake| fake.window_mut(WINDOW).dpi = 47),
        ("dpi_unknown", "above the range", |fake| fake.window_mut(WINDOW).dpi = 961),
        ("dpi_unknown", "the largest number", |fake| fake.window_mut(WINDOW).dpi = u32::MAX),
        ("dpi_unaware", "Cursio counts in virtual pixels", |fake| fake.aware = false),
        ("dpi_unknown", "zero, with the monitor at zero too", |fake| {
            fake.window_mut(WINDOW).dpi = 0;
            fake.monitors[0].dpi = 0;
        }),
        ("dpi_unaware", "unaware and not known", |fake| {
            fake.aware = false;
            fake.window_mut(WINDOW).dpi = 0;
        }),
    ];
    for (expected, what, change) in cases {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        change(rig.fake());
        let answer = rig.show(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), expected, "{what}: {answer}");
        assert_eq!(state_of(&rig), Some(State::Paused(expected)), "{what}");
        assert_eq!(rig.fake().lit, None, "{what}");
    }
    // The ends of the range are believed.
    for dpi in [48, 96, 960] {
        let mut rig = Rig::new();
        rig.fake().window_mut(WINDOW).dpi = dpi;
        assert!(is_ok(&rig.call(&preview_of(LEASE))), "{dpi}");
    }
}

#[test]
fn a_tree_is_not_used_after_the_screen_it_was_read_on_has_changed() {
    let changes: [(&str, Change); 8] = [
        ("moved right", |fake| fake.window_mut(WINDOW).rect.x += 1),
        ("moved down", |fake| fake.window_mut(WINDOW).rect.y += 1),
        ("wider", |fake| fake.window_mut(WINDOW).rect.w += 1),
        ("lower", |fake| fake.window_mut(WINDOW).rect.h -= 1),
        ("another scale", |fake| fake.window_mut(WINDOW).dpi = 144),
        ("a monitor came", |fake| fake.monitors.push(monitor(2, 1920, 0, 1920, 1080, 96))),
        ("a monitor changed its scale", |fake| fake.monitors[0].dpi = 144),
        ("a monitor changed its size", |fake| fake.monitors[0].rect.w = 1600),
    ];
    for (what, change) in changes {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        change(rig.fake());
        for _ in 0..2 {
            let answer = rig.show(&generation, &frame, 2, "invoke");
            assert_eq!(code(&answer), "stale_frame", "{what}: {answer}");
        }
        assert_eq!(state_of(&rig), Some(State::Active), "{what}: the window is where it can be, so the lease is not paused");
        assert!(rig.fake().done.is_empty() && rig.fake().lit.is_none(), "{what}");
        // Looking again is all that is needed.
        let (generation, frame) = Rig::tokens(&rig.call(&preview_of(LEASE)));
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")), "{what}");
    }

    // What happens to another window changes nothing of this one.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    rig.fake().window_mut(OTHER).rect.x += 300;
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
}

#[test]
fn a_window_that_moved_to_a_monitor_of_another_scale_is_looked_at_again() {
    let mut rig = Rig::new();
    rig.fake().monitors = vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 1920, 0, 2880, 1620, 144)];
    let (generation, frame) = rig.open();
    // The person drags the window over, and Windows redraws it at the scale of the monitor that it is on now.
    rescale_onto_second(rig.fake());
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "stale_frame");
    let answer = rig.call(&preview_of(LEASE));
    assert!(is_ok(&answer), "{answer}");
    let window = &answer["tree"]["window"];
    assert_eq!((window["monitor"].clone(), window["scale"].clone(), window["virtualized"].clone()), (json!(2), json!(1.5), json!(false)));
    assert_eq!(window["size"], json!([800.0, 600.0]));
    assert_eq!(answer["tree"]["elements"][1]["at"], json!([20.0, 40.0, 80.0, 30.0]));
}

/// The fixture window, drawn at 150 percent on the second monitor of a layout of two.
fn rescale_onto_second(fake: &mut Fake) {
    let layout = fake.monitors.clone();
    rescale(fake, 144);
    drag(fake, 2000 - 100, 0);
    fake.monitors = layout;
}

#[test]
fn a_layout_of_monitors_that_cannot_be_is_not_believed() {
    let layouts: [(&str, Vec<Monitor>, bool); 7] = [
        ("overlapping", vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 1000, 0, 1920, 1080, 96)], false),
        ("the same place twice", vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 0, 0, 1920, 1080, 96)], false),
        ("one number twice", vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(1, 1920, 0, 1920, 1080, 96)], false),
        ("one without a size", vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 1920, 0, 0, 1080, 96)], false),
        ("one of a negative size", vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 1920, 0, -1920, 1080, 96)], false),
        ("touching, as monitors do", vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 1920, 0, 1920, 1080, 96)], true),
        ("apart, as some are", vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 5000, 0, 1920, 1080, 96)], true),
    ];
    for (what, layout, believed) in layouts {
        let mut rig = Rig::new();
        rig.open();
        rig.fake().monitors = layout;
        let answer = rig.call(&preview_of(LEASE));
        if believed {
            assert!(is_ok(&answer), "{what}: {answer}");
        } else {
            assert_eq!(code(&answer), "screen_layout", "{what}: {answer}");
            assert_eq!(state_of(&rig), Some(State::Paused("screen_layout")), "{what}");
        }
    }

    // As many as there can be, and one more.
    for (count, believed) in [(32, true), (33, false)] {
        let mut rig = Rig::new();
        rig.open();
        let beyond = (1..count).map(|id| monitor(id + 1, 2000 * i32::try_from(id).expect("a small number"), 0, 1920, 1080, 96));
        rig.fake().monitors = std::iter::once(monitor(1, 0, 0, 1920, 1080, 96)).chain(beyond).collect();
        let answer = rig.call(&preview_of(LEASE));
        assert_eq!(is_ok(&answer), believed, "{count}: {answer}");
    }
}

#[test]
fn rectangles_at_the_ends_of_the_range_are_handled() {
    let ends = [i32::MIN, -5, 0, 7, i32::MAX];
    let mut rects = Vec::new();
    for x in ends {
        for y in ends {
            for w in ends {
                for h in ends {
                    rects.push(Rect::new(x, y, w, h));
                }
            }
        }
    }
    for a in &rects {
        assert!(a.area() >= 0);
        let (x, y) = a.center();
        assert!(a.is_empty() || a.holds(x, y), "{a:?}: the middle of a rectangle is in it");
        for b in &rects {
            let both = a.intersect(b);
            assert_eq!(both, b.intersect(a), "{a:?} {b:?}");
            if let Some(part) = both {
                assert!(!part.is_empty());
                assert!(part.area() <= a.area().min(b.area()));
                assert!(a.holds(part.x, part.y) && b.holds(part.x, part.y), "{a:?} {b:?}");
            }
        }
    }
}

#[test]
fn places_that_cannot_be_are_refused_and_nothing_stops_working() {
    let hostile = [
        Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX),
        Rect::new(0, 0, i32::MAX, i32::MAX),
        Rect::new(i32::MAX, i32::MAX, i32::MAX, i32::MAX),
        Rect::new(120, 140, -80, 30),
        Rect::new(120, 140, 0, 0),
        Rect::new(i32::MIN, 140, 80, 30),
    ];
    for place in hostile {
        let mut rig = Rig::new();
        rig.fake().element_mut(2).rect = Some(place);
        let (generation, frame) = rig.open();
        let answer = rig.show(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), "offscreen_element", "{place:?}: {answer}");
        assert!(rig.fake().done.is_empty() && rig.fake().lit.is_none(), "{place:?}");
        // The rest of the window is as it was.
        assert!(is_ok(&rig.show(&generation, &frame, 5, "invoke")), "{place:?}");
    }

    let hostile_windows: [(&str, Change); 4] = [
        ("at the end of the range", |fake| fake.window_mut(WINDOW).rect = Rect::new(i32::MAX, i32::MAX, i32::MAX, i32::MAX)),
        ("at the other end", |fake| fake.window_mut(WINDOW).rect = Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX)),
        ("without a size", |fake| fake.window_mut(WINDOW).rect = Rect::new(0, 0, 0, 0)),
        ("a monitor as large as the range", |fake| fake.monitors = vec![monitor(1, i32::MIN, i32::MIN, i32::MAX, i32::MAX, 96)]),
    ];
    for (what, change) in hostile_windows {
        let mut rig = Rig::new();
        change(rig.fake());
        let answer = rig.call(&preview_of(LEASE));
        assert!(answer["ok"].is_boolean() && answer["reason"].is_string(), "{what}: {answer}");
        assert!(rig.fake().done.is_empty(), "{what}");
    }
}

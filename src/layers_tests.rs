//! The table of the layers (`layers.rs`): the order is strict, and no deferred layer takes a priority of its own. Pure facts: no window, no pane.

use crate::layers::*;
use crate::layout::Rect;

#[test]
fn the_layers_stand_in_one_strict_order_and_the_kits_popups_are_the_top_two() {
    for pair in Layer::ALL.windows(2) {
        assert!(pair[0].level() < pair[1].level(), "{:?} is not under {:?}", pair[0], pair[1]);
    }
    assert_eq!(Layer::Popup.level(), gpui_kit::base::POPUP_PRIORITY, "the kit lays its own popups here");
    assert_eq!(Layer::PopupOver.level(), Layer::Popup.level() + 1, "a submenu is one over the popup it hangs from");
    assert_eq!(Layer::Window.level(), 0, "the window's own layer is the default of a deferred layer");
    // What a menu was made for: over a sheet and over the card of a row, so that neither takes the presses that are meant for the menu's lines.
    assert!(Layer::Menu > Layer::Sheet && Layer::Sheet > Layer::Card && Layer::Card > Layer::Window);
}

/// Every `.rs` file under `dir`, with its path from the tree's root.
fn sources(dir: &std::path::Path, root: &std::path::Path, found: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).expect("a folder of the sources") {
        let path = entry.expect("an entry of the sources").path();
        if path.is_dir() {
            sources(&path, root, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let name = path.strip_prefix(root).expect("under the root").to_string_lossy().replace('\\', "/");
            found.push((name, std::fs::read_to_string(&path).expect("a source file")));
        }
    }
}

/// How many calls give a deferred layer a priority, and the `file:line` of each that does not take it from the table. `layers.rs` and this file talk about the call and are not calls of it,
/// and a comment is not a call.
fn priorities_by_number<'a>(files: impl IntoIterator<Item = &'a (String, String)>) -> (usize, Vec<String>) {
    let (mut calls, mut numbers) = (0, Vec::new());
    for (name, text) in files {
        if name == "src/layers.rs" || name == "src/layers_tests.rs" {
            continue;
        }
        for (at, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            if let Some(from) = line.find(".with_priority(") {
                calls += 1;
                let argument = &line[from + ".with_priority(".len()..];
                if !(argument.starts_with("crate::layers::Layer::") || argument.starts_with("Layer::")) {
                    numbers.push(format!("{name}:{}", at + 1));
                }
            }
        }
    }
    (calls, numbers)
}

#[test]
fn no_deferred_layer_takes_a_priority_that_the_table_does_not_give() {
    let root = crate::testkit::tree::root();
    let mut files = Vec::new();
    sources(&root.join("src"), root, &mut files);
    let (calls, numbers) = priorities_by_number(&files);
    assert!(calls >= 10, "the scan found only {calls} calls: it is not looking at the sources");
    assert!(numbers.is_empty(), "a priority is written as a number or a constant here; it comes from `layers::Layer::X.level()`: {numbers:?}");
    // The scan itself: a number, a constant and a table entry are told apart.
    let sample = vec![
        ("src/a.rs".to_string(), "x.with_priority(Layer::Menu.level())\ny.with_priority(2)\n// z.with_priority(3)\nw.with_priority(MENU)\n".to_string()),
        ("src/layers.rs".to_string(), "v.with_priority(9)\n".to_string()),
    ];
    let (calls, numbers) = priorities_by_number(&sample);
    assert_eq!((calls, numbers), (3, vec!["src/a.rs:2".to_string(), "src/a.rs:4".to_string()]));
}

/// Whether two rects share some area (two that only touch at an edge do not, and a rect that has no width or no height has none to share).
fn overlap(a: Rect, b: Rect) -> bool {
    let has_area = |rect: Rect| rect.w > 0.001 && rect.h > 0.001;
    has_area(a) && has_area(b) && a.x < b.right() - 0.001 && b.x < a.right() - 0.001 && a.y < b.bottom() - 0.001 && b.y < a.bottom() - 0.001
}

/// Whether `inner` is within `outer`, to a thousandth of a point.
fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x - 0.001 && inner.y >= outer.y - 0.001 && inner.right() <= outer.right() + 0.001 && inner.bottom() <= outer.bottom() + 0.001
}

#[test]
fn a_card_that_hangs_under_a_head_begins_at_its_lower_edge_and_at_the_rooms_right() {
    let room = Rect::new(12.0, 0.0, 400.0, 500.0);
    let spot = hang_under(Rect::new(0.0, 0.0, 424.0, 52.0), room, 300.0, 8.0);
    assert_eq!((spot.x, spot.y, spot.w), (112.0, 60.0, 300.0), "a gap under the head's lower edge, and the card's right edge on the room's");
    assert_eq!(spot.bottom(), 500.0, "and all that is left of the room under it, for the card's rows to scroll in");
    // A head that lies over nothing (it keeps its own room, or stands in the bar's row) is a row of no height: the card is at the gap from the room's top.
    assert_eq!(hang_under(Rect::new(0.0, 0.0, 424.0, 0.0), room, 300.0, 8.0).y, 8.0);
}

#[test]
fn a_card_that_hangs_under_a_head_never_lies_over_it_and_never_leaves_the_room() {
    let room_of = |height: f32| Rect::new(12.0, 0.0, 300.0, height);
    for room_h in [0.0, 20.0, 60.0, 200.0, 700.0] {
        for head_h in [0.0, 10.0, 52.0, 120.0, 800.0] {
            for width in [0.0, 100.0, 300.0, 900.0] {
                for gap in [0.0, 8.0] {
                    let (room, head) = (room_of(room_h), Rect::new(0.0, 0.0, 324.0, head_h));
                    let spot = hang_under(head, room, width, gap);
                    let asked = format!("room {room_h}, head {head_h}, width {width}, gap {gap}: {spot:?}");
                    assert!(inside(spot, room), "the card leaves the room: {asked}");
                    assert!(!overlap(spot, head), "the card lies over its head: {asked}");
                    assert!(spot.w <= width.max(0.0) + 0.001 && spot.h >= 0.0, "the card is not the width it asked for or less: {asked}");
                    assert!((spot.right() - room.right()).abs() < 0.001, "the card does not stand at the room's right: {asked}");
                    if head_h + gap < room_h {
                        assert!(spot.y >= head_h + gap - 0.001, "the card is under the head and its gap: {asked}");
                        assert!((spot.bottom() - room.bottom()).abs() < 0.001, "the card has not all that is left under it: {asked}");
                    }
                }
            }
        }
    }
}

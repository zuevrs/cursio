//! Two monitors of one make and size are two displays (`distinguish`, b4886): what a drag leaves of the panel's shares is kept under a display's key, a name and a size, and the two were one key, so a drag on
//! the one was the other's.

use super::*;

fn display(name: &str, x: f64, y: f64, w: f64, h: f64) -> Display {
    let whole = Frame { x, y, w, h };
    Display { name: name.to_string(), whole, free: Frame { x, y, w, h: h - 25.0 } }
}

fn keys(displays: &[Display]) -> Vec<String> {
    displays.iter().map(Display::key).collect()
}

#[test]
fn two_monitors_of_one_make_and_size_are_two_displays_and_the_one_on_the_left_keeps_its_name() {
    // The one with the menu bar is the one on the right: the list keeps its order, and the one that stands furthest left is the first of the two.
    let found = vec![display("Studio", 1920.0, 0.0, 1920.0, 1080.0), display("Studio", 0.0, 0.0, 1920.0, 1080.0)];
    let named = distinguish(found.clone());
    assert_eq!(keys(&named), ["Studio (2) 1920x1080", "Studio 1920x1080"]);
    assert_eq!((named[0].whole, named[1].whole), (found[0].whole, found[1].whole), "nothing but the name changed, and the order is the list's");
    assert_eq!(named[1].key(), found[1].key(), "what was kept for the first is kept for it still");
}

#[test]
fn three_like_ones_are_numbered_from_the_left_and_a_name_that_is_taken_is_not_used_twice() {
    let found = vec![
        display("Studio", 3840.0, 0.0, 1920.0, 1080.0),
        display("Studio", 0.0, 0.0, 1920.0, 1080.0),
        display("Studio", 1920.0, 0.0, 1920.0, 1080.0),
        // A monitor that is itself called `Studio (2)`, at the same size.
        display("Studio (2)", 5760.0, 0.0, 1920.0, 1080.0),
    ];
    let named = distinguish(found);
    let all = keys(&named);
    let mut unique = all.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), all.len(), "no two displays have one key: {all:?}");
    assert_eq!(named[1].key(), "Studio 1920x1080", "the leftmost keeps the name");
    assert_eq!(named[2].name, "Studio (3)", "the next, in the order from the left, takes the next number that is free, the second being a monitor's own name");
    assert_eq!(named[3].name, "Studio (2)", "a monitor that has the name of its own is not renamed");
    assert_eq!(named[0].name, "Studio (4)");
}

#[test]
fn displays_that_differ_in_name_or_size_and_a_lone_display_are_left_as_they_are() {
    let found = vec![display("Studio", 0.0, 0.0, 1920.0, 1080.0), display("Studio", 1920.0, 0.0, 2560.0, 1440.0), display("Laptop", -1440.0, 0.0, 1440.0, 900.0)];
    assert_eq!(distinguish(found.clone()), found);
    assert!(distinguish(Vec::new()).is_empty());
    let alone = vec![display("", 0.0, 0.0, 1440.0, 900.0)];
    assert_eq!(distinguish(alone.clone()), alone);
}

#[test]
fn a_drag_on_one_of_two_like_monitors_is_not_the_others() {
    let found = distinguish(vec![display("Studio", 0.0, 0.0, 1920.0, 1080.0), display("Studio", 1920.0, 0.0, 1920.0, 1080.0)]);
    let mut kept = Kept::default();
    kept.keep(&found[0], QuickEdge::Off, 80, 60);
    assert_eq!(kept.shares_for(&found[0], QuickEdge::Off), Some((80, 60)));
    assert_eq!(kept.shares_for(&found[1], QuickEdge::Off), None, "the other monitor was not dragged");
}

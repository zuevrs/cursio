//! The one rule that says how narrow a Thread's pane is (`narrow::class`) and what the parts of the Thread that ask it say.

use crate::chat_ui::narrow::{class, Class};

#[test]
fn the_class_by_width() {
    // The widths of the study's table (`research34`, `tables.md` 4.1): both sides of each edge, and the widths of its pictures.
    let table = [
        (140.0, Class::Tiny),
        (199.0, Class::Tiny),
        (199.9, Class::Tiny),
        (200.0, Class::Small),
        (226.0, Class::Small),
        (260.0, Class::Small),
        (279.0, Class::Small),
        (279.9, Class::Small),
        (280.0, Class::Medium),
        (320.0, Class::Medium),
        (419.0, Class::Medium),
        (419.9, Class::Medium),
        (420.0, Class::Wide),
        (520.0, Class::Wide),
        (1200.0, Class::Wide),
    ];
    for (width, expected) in table {
        assert_eq!(class(width), expected, "a pane of {width} points");
    }
    // A pane never gets less room by getting wider: the classes only go up as the width does.
    let mut last = Class::Tiny;
    for width in (0..1600).map(|n| n as f32) {
        let now = class(width);
        assert!(now >= last, "at {width} the class fell from {last:?} to {now:?}");
        last = now;
    }
    // The narrowest pane that the layout makes is one that a Thread cannot work in.
    assert_eq!(class(crate::layout::MIN_PANE), Class::Tiny);
}

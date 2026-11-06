//! The one rule that says how narrow a Thread is (`narrow::class`) and what the parts of the Thread that ask it say.

use crate::chat_ui::cards::hint_words;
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

/// How wide the words of the field are in the system font at the Thread's size (`PROSE`, 15 points), measured with CoreText on the mini
/// (`NSFont.systemFont(ofSize: 15)`): the font that the field sets them in (`Ask anything, @ for files` is 165 points, as the picture
/// `golden_chat_footer_row_200` draws it). The test platform of the window tests measures every letter alike, so the table is here and the
/// test is a pure one. A new wording is measured and added; the test refuses words that it has no width for.
const WIDTHS: [(&str, f32); 4] = [
    ("Ask anything", 88.1),
    ("Ask anything, @ for files", 165.0),
    ("Ask anything, / for commands", 203.2),
    ("Ask anything, @ for files, / for commands", 280.0),
];

/// The room that the words have in the field of a Thread `width` points wide: the card is the width less the column's margin (`S4`, 16, at each
/// side), and the words stand 12 from its left edge and end 8 from its right (in the card of 168 points of `golden_chat_footer_row_200`
/// `Ask anything, @ for fil` is seen and the next letter is not, so 20 is the figure that the picture shows).
fn room(width: f32) -> f32 {
    width - 2.0 * crate::chat_ui::S4 - 20.0
}

#[test]
fn the_placeholder_is_never_cut_mid_letter() {
    for commands in [false, true] {
        for files in [false, true] {
            // From the narrowest Thread that works (Small, from 200) to one far wider than the column.
            for width in (200..=1200).map(|n| n as f32) {
                let words = hint_words(commands, files, class(width));
                let wide = WIDTHS
                    .iter()
                    .find(|(known, _)| *known == words)
                    .map(|(_, wide)| *wide)
                    .unwrap_or_else(|| panic!("the field says `{words}`, which has no measured width: measure it and add it to WIDTHS"));
                assert!(
                    wide <= room(width),
                    "a Thread of {width} points (commands: {commands}, files: {files}) says `{words}`, {wide} points, where the field has room for {}",
                    room(width)
                );
            }
        }
    }
}

#[test]
fn the_field_says_less_as_the_thread_narrows() {
    // (commands, files, class): what the field says. Wide is what it always said; Medium keeps the files and drops the commands, which no
    // Thread under about 330 points has room for; Small and Tiny say only what the field is for.
    let table = [
        (true, true, Class::Wide, "Ask anything, @ for files, / for commands"),
        (false, true, Class::Wide, "Ask anything, @ for files"),
        (true, false, Class::Wide, "Ask anything, / for commands"),
        (false, false, Class::Wide, "Ask anything"),
        (true, true, Class::Medium, "Ask anything, @ for files"),
        (false, true, Class::Medium, "Ask anything, @ for files"),
        (true, false, Class::Medium, "Ask anything"),
        (false, false, Class::Medium, "Ask anything"),
        (true, true, Class::Small, "Ask anything"),
        (false, true, Class::Small, "Ask anything"),
        (true, true, Class::Tiny, "Ask anything"),
    ];
    for (commands, files, class, words) in table {
        assert_eq!(hint_words(commands, files, class), words, "commands: {commands}, files: {files}, {class:?}");
    }
}

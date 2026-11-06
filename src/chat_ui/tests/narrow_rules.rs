//! The one rule that says how narrow a Thread is (`narrow::class`) and what the parts of the Thread that ask it say.

use crate::chat_ui::cards::hint_words;
use crate::chat_ui::narrow::{class, class_of_thread, margin, one_line, Class, AROUND};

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

#[test]
fn a_thread_is_counted_by_the_pane_that_holds_it() {
    // A Thread is `AROUND` (26: the pane's border and the 12 of its body at each side) narrower than its pane, and the study's table counts the pane: the
    // Thread of `golden_chat_footer_row_200` is 200 points in a pane of 226, the one of `_300` is 300 in 326, and the window of `golden_pane_head_find_300`
    // (324 points) holds a pane of 300 and a Thread of 274, which is Medium, so the words of its field stay as they were.
    assert_eq!(AROUND, 26.0);
    let table = [
        (200.0, Class::Small),
        (300.0, Class::Medium),
        (274.0, Class::Medium),
        (116.0, Class::Tiny),
        (173.9, Class::Tiny),
        (174.0, Class::Small),
        (253.9, Class::Small),
        (254.0, Class::Medium),
        (393.9, Class::Medium),
        (394.0, Class::Wide),
        (470.0, Class::Wide),
    ];
    for (thread, expected) in table {
        assert_eq!(class_of_thread(thread), expected, "a Thread of {thread} points, in a pane of {}", thread + AROUND);
    }
    // The narrowest pane that the layout makes holds a Thread of 116 points, which is the picture 18 of the study.
    assert_eq!(class_of_thread(crate::layout::MIN_PANE - AROUND), class(crate::layout::MIN_PANE));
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

/// The room that the words have in the field of a Thread `width` points wide: the card is the width less the column's margin at each side (16, and
/// 8 in a Small pane since `build160_thread_narrow_rest`: mended here to the new fact, the table of the words below is unchanged), and the words
/// stand 12 from its left edge and end 8 from its right (in the card of 168 points of `golden_chat_footer_row_200` `Ask anything, @ for fil` is seen
/// and the next letter is not, so 20 is the figure that the picture shows).
fn room(width: f32) -> f32 {
    width - 2.0 * margin(class_of_thread(width)) - 20.0
}

#[test]
fn the_placeholder_is_never_cut_mid_letter() {
    for commands in [false, true] {
        for files in [false, true] {
            // From the narrowest Thread whose field has room for the fewest words (`Ask anything`: 141, in a pane of 167) to one far wider than the
            // column. Under 141 even those are cut: that is a Thread that gives up (a later item of the pack), not one that says less.
            for width in (141..=1200).map(|n| n as f32) {
                let words = hint_words(commands, files, class_of_thread(width));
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
    // (commands, files, class): what the field says. Wide is what it always said; Medium keeps the files and drops the commands (the whole words need
    // a Thread of about 332 points, and a Medium pane holds Threads from 254); Small and Tiny say only what the field is for.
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

#[test]
fn the_composer_margin_follows_the_class() {
    // 16 where the Thread as it always was has room (Wide and Medium), 8 in a Small pane; a Tiny Thread gives up and has the Small one.
    let table = [(Class::Wide, 16.0), (Class::Medium, 16.0), (Class::Small, 8.0), (Class::Tiny, 8.0)];
    for (class, expected) in table {
        assert_eq!(margin(class), expected, "{class:?}");
    }
    // By the pane's width, both sides of the edge between Small and Medium and the widths of the study's pictures.
    for (pane, expected) in [(140.0, 8.0), (199.9, 8.0), (200.0, 8.0), (226.0, 8.0), (260.0, 8.0), (279.9, 8.0), (280.0, 16.0), (326.0, 16.0), (419.9, 16.0), (420.0, 16.0), (900.0, 16.0)] {
        assert_eq!(margin(class(pane)), expected, "a pane of {pane} points");
    }
    // The margin only gets less as a pane narrows: no width has a wider margin than a wider one.
    let mut last = f32::MAX;
    for width in (0..1600).rev().map(|n| n as f32) {
        let now = margin(class(width));
        assert!(now <= last, "at {width} the margin rose from {last} to {now}");
        last = now;
    }
}

#[test]
fn the_one_line_keeps_the_first_part_whole_and_each_other_only_where_it_fits_whole_beside_those_before_it() {
    // b972: parts of 136 (the agent as the test platform draws "Claude Code" with its mark and caret), 72 and 56 points, and a gap of 4 between two.
    let (agent, place, folder, gap) = (136.0, 72.0, 56.0, 4.0);
    let table: [(f32, &[f32], &[bool], &str); 9] = [
        // A line that has no room for even the first part still has it: there is nothing for it to give way to, and the others are not there.
        (100.0, &[agent, folder], &[true, false], "a line shorter than the agent"),
        (158.0, &[agent, folder], &[true, false], "a Thread of 174: the agent and not the folder"),
        (184.0, &[agent, folder], &[true, false], "a Thread of 200: 136 + 4 + 56 + 1 is 197 and the line is 184"),
        (197.0, &[agent, folder], &[true, true], "197 is the narrowest line that has both"),
        (196.9, &[agent, folder], &[true, false], "a fraction short of it the folder is out, and is not cut"),
        (237.0, &[agent, place, folder], &[true, true, false], "the place is kept before the folder, and then the folder has no room"),
        (273.0, &[agent, place, folder], &[true, true, true], "all three where they all fit"),
        // The part that does not fit is left out and the next is tried: a long part does not take a short one's place.
        (200.0, &[agent, 90.0, 40.0], &[true, false, true], "a long part that is left out leaves the short one after it its place"),
        (250.0, &[], &[], "no parts, no answer"),
    ];
    for (room, widths, expected, why) in table {
        assert_eq!(one_line(room, gap, widths), expected, "{why}: a line of {room} points for {widths:?}");
    }
    // Whatever the line and the parts: the first part stands, the parts that stand fit the line with a point to spare, and a part that is left out is
    // one that would not have fitted beside the parts that stand before it.
    for widths in [vec![agent, folder], vec![agent, place, folder], vec![136.0, 120.0, 30.0], vec![80.0], vec![]] {
        for room in (0..400).map(|n| n as f32 / 2.0) {
            let kept = one_line(room, gap, &widths);
            assert_eq!(kept.len(), widths.len());
            let mut used: Option<f32> = None;
            for (at, (wide, stands)) in widths.iter().zip(&kept).enumerate() {
                let next = used.map_or(*wide, |used| used + gap + wide);
                if *stands {
                    assert!(at == 0 || next + crate::chat_ui::narrow::ONE_LINE_SAFETY <= room, "part {at} stands at {room} and its line is {next} long");
                    used = Some(next);
                } else {
                    assert!(at > 0 && next + crate::chat_ui::narrow::ONE_LINE_SAFETY > room, "part {at} is out at {room} and would have fitted at {next}");
                }
            }
        }
    }
}

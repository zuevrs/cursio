//! What is drawn of a line of words when the room it has is less than it needs. The owner's rule since r42 is that a word a person has to
//! read is never drawn cut and left at that: a line is said whole; or, where it is the second line of a lane, it is its own beginning to
//! a whole word and an ellipsis, with the whole of it in the tooltip of the lane. The rest of the Timeline only draws what is decided here.
//! (The head's hint, which has to be another form that is a whole sentence too, is the next piece: its draft is in
//! `.par/ref/timeline_cuts_draft/`.)
//!
//! The functions are arithmetic on widths that the caller measures (`width`), so that the rule is tested with a width of its own making.

use super::*;
use gpui_kit::FontWeight;

/// What a width may be over the room by and still be said to fit: the half point that a layout rounds a box to.
const SLACK: f32 = 0.5;

/// How wide `text` is when it is set on one line in the window's font at this size (in design points) and weight, in the real points that
/// it is drawn at. The room that a line has is worked out in real points as well (`scale::lens` of each length that makes it), so that
/// nothing is converted, and rounded to the half point, twice.
pub(super) fn width(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width)
}

/// `line` cut to a room of `room` points, where `width` measures a string as it is set. It is `None` when the line fits as it is. Else it is
/// the line's own beginning, to the last whole word that leaves room for the ellipsis ("Drop the legacy…", not "Drop the legacy t…"), or,
/// when not even the first word does, to as many letters as do: a line is cut at its tail and never at its head or in the middle, so that
/// what is seen is what the line begins with. Nothing that is returned is wider than the room, but for the ellipsis alone.
pub(super) fn tail(line: &str, room: f32, width: impl Fn(&str) -> f32) -> Option<String> {
    if width(line) <= room + SLACK {
        return None;
    }
    let fits = |kept: &str| {
        let cut = format!("{}\u{2026}", kept.trim_end());
        (width(&cut) <= room + SLACK).then_some(cut)
    };
    // The ends of the words, from the last: each is a place to cut at that leaves a whole word before the ellipsis.
    let mut ends: Vec<usize> = line.char_indices().filter(|(at, ch)| *at > 0 && ch.is_whitespace()).map(|(at, _)| at).collect();
    ends.reverse();
    if let Some(cut) = ends.into_iter().find_map(|end| fits(&line[..end])) {
        return Some(cut);
    }
    let letters: Vec<usize> = line.char_indices().map(|(at, _)| at).filter(|at| *at > 0).collect();
    if let Some(cut) = letters.into_iter().rev().find_map(|end| fits(&line[..end])) {
        return Some(cut);
    }
    Some("\u{2026}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seven points a letter: what a face of this size would be, and a width that is the same on every machine.
    fn seven(text: &str) -> f32 {
        7.0 * text.chars().count() as f32
    }

    #[test]
    fn a_line_that_fits_the_room_is_said_as_it_is() {
        assert_eq!(tail("Cursor Agent", 84.0, seven), None, "twelve letters are 84 points");
        assert_eq!(tail("Cursor Agent", 83.6, seven), None, "the half point that a layout rounds a box to is not a cut");
        assert_eq!(tail("", 10.0, seven), None);
    }

    #[test]
    fn a_line_that_does_not_fit_is_cut_at_the_last_whole_word_that_leaves_room_for_the_ellipsis() {
        let line = "Drop the legacy table?";
        assert_eq!(tail(line, 150.0, seven).as_deref(), Some("Drop the legacy\u{2026}"), "'Drop the legacy' and the dots are 16 letters, 112 points");
        assert_eq!(tail(line, 111.0, seven).as_deref(), Some("Drop the\u{2026}"), "a point less and the last word goes, whole");
        assert_eq!(tail(line, 62.0, seven).as_deref(), Some("Drop\u{2026}"));
        // Never a half of a word where a whole one is the way to say less: "Cursor", not "Cursor A".
        assert_eq!(tail("Cursor Agent", 70.0, seven).as_deref(), Some("Cursor\u{2026}"));
    }

    #[test]
    fn a_first_word_that_does_not_fit_is_cut_to_the_letters_that_do_and_never_leaves_a_blank_before_the_ellipsis() {
        assert_eq!(tail("Researcher", 50.0, seven).as_deref(), Some("Resear\u{2026}"), "six letters and the dots are seven, 49 points");
        assert_eq!(tail("OpenCode CLI", 42.0, seven).as_deref(), Some("OpenC\u{2026}"), "the first word is 63 points with its dots, more than the room");
        // A blank that the cut leaves at the end is not kept: "Cursor …" is a cut that says nothing more than "Cursor…".
        assert_eq!(tail("ab  cd", 21.0, seven).as_deref(), Some("ab\u{2026}"));
        // Nothing fits but the ellipsis: that much is said.
        assert_eq!(tail("Researcher", 3.0, seven).as_deref(), Some("\u{2026}"));
    }

    #[test]
    fn what_is_cut_is_never_wider_than_the_room_and_is_the_beginning_of_the_line() {
        let line = "Trace session restore edge cases in the resume flow";
        for tenths in 70..=seven(line) as u32 * 10 {
            let room = tenths as f32 / 10.0;
            match tail(line, room, seven) {
                None => assert!(seven(line) <= room + SLACK, "the whole line fits {room}"),
                Some(cut) => {
                    assert!(seven(&cut) <= room + SLACK, "{cut:?} is {} points in a room of {room}", seven(&cut));
                    let kept = cut.strip_suffix('\u{2026}').expect("a cut ends with the ellipsis");
                    assert!(line.starts_with(kept) && !kept.ends_with(' '), "{cut:?} is the line's own beginning");
                    assert!(seven(line) > room + SLACK, "a line that fits is not cut ({room})");
                }
            }
        }
    }
}

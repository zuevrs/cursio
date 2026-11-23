//! The badge of a pane that is in copy mode: one small line over the top right corner of the text that says so, what is selected, what is being typed (a count, a
//! letter that a find waits for, the words of a search), what the last key found or did not find, and where the cursor is in the whole of the history. It lies over
//! the text and takes no room from it, as the way back to the live screen does (`jump_button`, which it stands clear of the scroll lane like), and it has no key
//! or press of its own: the keys of the mode are the pane's (`copy_mode::TABLE`).

use super::{Kind, Note, Status, Way};
use crate::design::{self, Surface as _};
use crate::probe;
use crate::theme::Theme;
use gpui_kit::{AnyElement, InteractiveElement, IntoElement as _, ParentElement, SharedString, Styled, div, px, relative};

/// What the badge is called to a script (`ctl pane-copy-mode`) and to the tests.
pub const NAME: &str = "pane-copy-mode";

/// How far from the top of the text it stands; from the right it stands where the way back to the live screen does, clear of the track of the scroll thumb.
pub const EDGE: f32 = 12.0;

/// The size of its words.
pub const TEXT_SIZE: f32 = 11.0;

/// What is being typed, as the badge shows it: the words of a search with the sign of its way and a caret, or the count and the letter that the next key is for.
fn typing(status: &Status) -> Option<String> {
    if let Some((way, text)) = &status.typing {
        let sign = if *way == Way::Forward { '/' } else { '?' };
        return Some(format!("{sign}{text}\u{258f}"));
    }
    let mut said = String::new();
    if let Some(count) = status.count {
        said.push_str(&count.to_string());
    }
    if let Some((way, till)) = status.finding {
        said.push(match (way, till) {
            (Way::Forward, false) => 'f',
            (Way::Backward, false) => 'F',
            (Way::Forward, true) => 't',
            (Way::Backward, true) => 'T',
        });
        said.push('\u{2026}');
    }
    if status.top {
        said.push_str("g\u{2026}");
    }
    (!said.is_empty()).then_some(said)
}

/// What a note says.
fn note_words(note: &Note) -> String {
    match note {
        Note::NoMatch(words) => tr_f!("No match for {words}", words = words),
        Note::NotFound(letter) => tr_f!("No {letter} in the line", letter = letter),
        Note::Wrapped => tr!("Search began again from the other end").to_string(),
        Note::NothingSelected => tr!("Nothing is selected").to_string(),
        Note::NothingToCopy => tr!("Nothing to copy").to_string(),
    }
}

/// What the badge says, in one line: the mode, the kind of selection, then what is being typed or the note of the last key (or, with neither, the keys that begin
/// the things that a first visit looks for), and the place of the cursor, row and rows.
pub fn words(status: &Status) -> String {
    let mut parts = vec![tr!("Copy mode").to_string()];
    match status.selecting {
        Some(Kind::Char) => parts.push(tr!("Selecting").to_string()),
        Some(Kind::Line) => parts.push(tr!("Selecting lines").to_string()),
        Some(Kind::Block) => parts.push(tr!("Selecting a block").to_string()),
        None => {}
    }
    if let Some(typed) = typing(status) {
        parts.push(typed);
    } else if let Some(note) = &status.note {
        parts.push(note_words(note));
    } else if status.selecting.is_none() {
        parts.push(tr!("v selects, / searches, q leaves").to_string());
    } else {
        parts.push(tr!("y copies, o swaps ends").to_string());
    }
    parts.push(format!("{}/{}", status.row, status.rows));
    parts.join("  \u{b7}  ")
}

/// The badge, to be a child of the pane's view (which is `relative`).
pub fn badge(theme: &Theme, status: &Status) -> AnyElement {
    let face = div()
        .elevated(theme, design::POP.small())
        .id(NAME)
        .absolute()
        .top(px(EDGE))
        .right(px(crate::jump_button::RIGHT))
        .max_w(relative(0.8))
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .text_size(px(TEXT_SIZE))
        .text_color(theme.text_dim)
        .child(SharedString::from(words(status)));
    probe::named(face, || NAME.to_string()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status() -> Status {
        Status { selecting: None, typing: None, finding: None, top: false, count: None, note: None, row: 12, rows: 340 }
    }

    #[test]
    fn the_place_of_the_cursor_is_always_said() {
        for selecting in [None, Some(Kind::Char), Some(Kind::Line), Some(Kind::Block)] {
            let said = words(&Status { selecting, ..status() });
            assert!(said.ends_with("12/340"), "{said}");
        }
    }

    #[test]
    fn what_is_being_typed_is_in_the_line_with_the_sign_of_the_way_of_the_search() {
        let forward = words(&Status { typing: Some((Way::Forward, "err".to_string())), ..status() });
        let backward = words(&Status { typing: Some((Way::Backward, "err".to_string())), ..status() });
        assert!(forward.contains("/err") && !forward.contains("?err"), "{forward}");
        assert!(backward.contains("?err") && !backward.contains("/err"), "{backward}");
    }

    #[test]
    fn a_count_and_the_letter_that_a_find_waits_for_are_shown_with_what_comes_of_them() {
        assert_eq!(typing(&Status { count: Some(12), ..status() }).as_deref(), Some("12"));
        assert_eq!(typing(&Status { count: Some(3), finding: Some((Way::Backward, true)), ..status() }).as_deref(), Some("3T\u{2026}"));
        assert_eq!(typing(&Status { top: true, ..status() }).as_deref(), Some("g\u{2026}"));
        assert_eq!(typing(&status()), None);
    }

    #[test]
    fn a_note_is_in_the_line_with_the_words_that_came_of_it() {
        let said = words(&Status { note: Some(Note::NoMatch("needle".to_string())), ..status() });
        assert!(said.contains("needle"), "{said}");
        let said = words(&Status { note: Some(Note::NotFound('Z')), ..status() });
        assert!(said.contains('Z'), "{said}");
    }
}

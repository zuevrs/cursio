//! The label of a page in the list of pages at the side of the window (`SettingsView::sidebar`). A row of the list is 24 points high, so a label is one line; where the words that a
//! language gives a page (the Russian `Использование и лимиты` was one, before its row said `Лимиты и расход`) are wider than the room that the row leaves them, the label ends at a whole word and an ellipsis, and the list is as wide as it
//! was. The room is measured with the label set as it is drawn: a count of letters is not a width (a wide letter is wide, `i` is narrow, and a language has its own), and the cut of a
//! person's text keeps whole clusters (`graphemes`).

use super::*;
use crate::graphemes;

/// What stands where a cut was made.
const MARK: char = '\u{2026}';

/// The size that a label is set at: the row's own, in design points.
const SIZE: f32 = 13.0;

/// The most that the badge of a page takes (`count_badge`: 14 across, and a number of two figures a little wider).
const BADGE_MOST: f32 = 20.0;

/// The most that the number of settings found takes, at the right of a row while a search runs: three figures of its small size.
const FOUND_MOST: f32 = 22.0;

/// How much of a row of the list is for the words of its label, in design points: the width of the list less the room round it and round the row (on both sides), the picture and the gap
/// after it, and what stands beside the label (a badge, or the number of what a search found, with the gap before it).
fn room(badge: bool, found: bool) -> f32 {
    let inside = SIDEBAR - 4.0 * controls::MD;
    let beside = if found {
        controls::SM + FOUND_MOST
    } else if badge {
        controls::SM + BADGE_MOST
    } else {
        0.0
    };
    (inside - controls::ICON - controls::SM - beside).max(0.0)
}

/// How wide `text` is when it is set on one line as a label is, in the real points it is drawn at.
fn width_of(window: &Window, text: &str) -> f32 {
    width_at(window, text, SIZE)
}

/// How wide `text` is when it is set on one line at `size` design points, in the real points it is drawn at.
fn width_at(window: &Window, text: &str, size: f32) -> f32 {
    let run = window.text_style().to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width)
}

/// The size that the words of a link at the foot of the list are set at (`keys::foot_link`), in design points.
const FOOT_SIZE: f32 = 12.5;

/// How much of the row of the foot of the wide list is for the words of the way to the file, in design points: the row is the width of the list less the room round it, the way to the docs (the
/// picture alone, a control wide) and the gap before it are taken, and the link's own padding, its picture and the gap after the picture. A language whose name for the file is longer than that
/// pushed the way to the docs out of the list, and its picture was cut by the list's edge.
fn foot_room() -> f32 {
    let row = SIDEBAR - 2.0 * controls::MD;
    let docs = controls::CONTROL + controls::XS;
    let link = 2.0 * controls::SM + controls::ICON + controls::SM;
    (row - docs - link).max(0.0)
}

/// The words of the way to the file as the foot of the wide list writes them: the whole name where the row has room for it, else its longest start of whole words with an ellipsis, so
/// that the way to the docs beside it always stands whole (the tip of the link says the whole name). The room is measured with the words set as they are drawn.
pub(super) fn foot_words(window: &Window, name: &str) -> String {
    let room = crate::scale::lens(foot_room());
    words_to_fit(name, |text| width_at(window, text, FOOT_SIZE) <= room + 0.5)
}

/// The label of the page as its row draws it, in the words of the window's language: the whole title where the row has room for it, else its longest start of whole words with an
/// ellipsis. `badge` says that the row has the badge of what waits for a look, `found` that a search runs and the row says how many of its settings were found.
pub(super) fn shown(window: &Window, title: &str, badge: bool, found: bool) -> String {
    let room = crate::scale::lens(room(badge, found));
    words_to_fit(title, |text| width_of(window, text) <= room + 0.5)
}

/// The longest start of `title` that is whole words with an ellipsis after them and `fits`, which the caller decides by measuring the text as it is drawn; the title itself when it fits.
/// A title whose first word is wider than the room by itself is cut inside that word at a whole cluster (`graphemes::head`: a letter and its accents stay together), and where not even one
/// cluster and the ellipsis fit, the ellipsis stands alone. The room is searched for by halving where the first word is cut, so a long word is measured about ten times.
pub(super) fn words_to_fit(title: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(title) {
        return title.to_string();
    }
    // The places where a space begins, the last first: each is the end of a start that is whole words.
    let ends: Vec<usize> = title.match_indices(char::is_whitespace).map(|(at, _)| at).collect();
    for end in ends.into_iter().rev() {
        let start = title[..end].trim_end();
        if start.is_empty() {
            continue;
        }
        let cut = format!("{start}{MARK}");
        if fits(&cut) {
            return cut;
        }
    }
    // No whole word and the ellipsis fit, or there is only one word: its start, as many whole clusters as the room has.
    let word = title.split_whitespace().next().unwrap_or(title);
    let (mut best, mut low, mut high) = (MARK.to_string(), 1, word.chars().count().saturating_sub(1));
    while low <= high {
        let mid = low + (high - low) / 2;
        let cut = format!("{}{MARK}", graphemes::head(word, mid));
        if fits(&cut) {
            best = cut;
            low = mid + 1;
        } else {
            high = mid - 1;
        }
    }
    best
}

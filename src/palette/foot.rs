//! The line at the foot of the palette in a narrow window (`fix110`, b209): the keys that the chosen row takes, `↑↓ choose` and `esc close`, and
//! the count of the results. At 410 points the card is 385 wide and the line was cut in the middle of `esc close`; now the keys that do not fit
//! are given up, whole, in the order of their worth, as the selection bar of a Thread gives up its key caps before it is cut
//! (`chat_ui::selection::keys_fit`, at 200 and 300 points).
//!
//! The order of worth: the count of the results goes first (it is not a key), then the keys of the row from the last to the first but one, then
//! `↑↓ choose`, then the first key of the row (`↵`), and `esc close` is kept to the last: it is the way out, and it is never given up. `keep` is the
//! rule, as data; `kept` measures the words the way the window draws them and asks it.

use crate::controls;
use gpui_kit::{FontWeight, SharedString, Window};

/// How soon a hint goes where there is not room: 0 stays to the last (`esc close`), a greater number goes before a lesser one.
pub(super) type Worth = u8;

/// What a measure is trusted to: the words are shaped the way the window draws them, and a hair of rounding is left over so that a key that
/// just fits is not cut by it.
const MARGIN: f32 = 2.0;

/// One hint of the foot: the keys, what they do, and how soon it goes. `what` is the English text of what they do, a key of the table of a language:
/// the foot says it in the language of the window, so it is measured as it is drawn (`hint_width`), and a script's name for the hint stays English.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hint {
    pub keys: &'static str,
    pub what: &'static str,
    pub worth: Worth,
}

/// What the foot keeps: for each hint, in the order that they were given, whether it stays, and whether the count of the results does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Kept {
    pub hints: Vec<bool>,
    pub count: bool,
}

/// How wide the foot is when it holds hints of these widths and, when `count` is some, the count of that width after a flexible gap: each child
/// is `controls::MD` from the next one, and the gap that pushes the count to the right edge is a child too.
fn line_width(widths: &[f32], count: Option<f32>) -> f32 {
    let children = widths.len() + if count.is_some() { 2 } else { 0 };
    let words: f32 = widths.iter().sum::<f32>() + count.unwrap_or(0.0);
    words + children.saturating_sub(1) as f32 * controls::MD
}

/// The hints that `room` design points have room for, given how wide each is (`hints`: width and worth) and how wide the count is (none where
/// there is none). The count goes first; then the hint that goes soonest of those that are left, until what is left fits. A hint of worth 0 is
/// never given up, whatever the room.
pub(super) fn keep(hints: &[(f32, Worth)], count: Option<f32>, room: f32) -> Kept {
    let mut kept = vec![true; hints.len()];
    let mut count = count;
    let room = room - MARGIN;
    loop {
        let widths: Vec<f32> = hints.iter().zip(&kept).filter(|(_, stays)| **stays).map(|((width, _), _)| *width).collect();
        if line_width(&widths, count) <= room {
            break;
        }
        if count.take().is_some() {
            continue;
        }
        // Of the hints that stay, the one that goes soonest; of two of the same worth the later, so that what the row said first stays.
        let soonest = (0..hints.len()).filter(|&at| kept[at] && hints[at].1 > 0).max_by_key(|&at| (hints[at].1, at));
        match soonest {
            Some(at) => kept[at] = false,
            None => break,
        }
    }
    Kept { hints: kept, count: count.is_some() }
}

/// How wide `text` is when the window draws it at `size` design points and `weight`, in design points.
fn measure(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    let line = window.text_system().shape_line(SharedString::from(text.to_string()), crate::scale::px(size), &[run], None);
    crate::scale::design(f32::from(line.width))
}

/// How wide a hint is as `foot_hint` draws it: its key cap (as wide as its text and the room each side of it, and not under `CAP`), the gap, and
/// the words.
fn hint_width(window: &Window, hint: &Hint) -> f32 {
    let cap = (measure(window, hint.keys, 11.0, crate::theme::medium()) + 2.0 * controls::XS).max(controls::CAP);
    cap + controls::SM + measure(window, tr!(hint.what), 11.0, FontWeight::NORMAL)
}

/// How wide a chip of the row under the field is as the palette draws it: the room each side, the key cap of its character, the gap, and the word.
fn chip_width(window: &Window, mark: &str, word: &str) -> f32 {
    let cap = (measure(window, mark, 11.0, crate::theme::medium()) + 2.0 * controls::XS).max(controls::CAP);
    2.0 * controls::SM + cap + controls::XS + measure(window, word, 11.5, FontWeight::NORMAL)
}

/// The chips of the row under the field that have room in a card `room` design points wide, each with its character and its word, in the order they
/// are drawn. A chip is shown whole or not at all: the card cuts what is wider than itself, and a word cut in the middle reads as a mistake.
pub(super) fn chips_kept(window: &Window, chips: &[(String, &str)], room: f32) -> Vec<bool> {
    let widths: Vec<f32> = chips.iter().map(|(mark, word)| chip_width(window, mark, word)).collect();
    chips_fit(&widths, room)
}

/// Which of chips this wide stay in `room` points: the last one, which lists the others, always stays, and the chips before it give way from the end.
fn chips_fit(widths: &[f32], room: f32) -> Vec<bool> {
    let mut kept = vec![true; widths.len()];
    let line = |kept: &[bool]| {
        let shown: Vec<f32> = widths.iter().zip(kept).filter(|(_, stays)| **stays).map(|(width, _)| *width).collect();
        shown.iter().sum::<f32>() + shown.len().saturating_sub(1) as f32 * controls::XS
    };
    while line(&kept) > room - MARGIN {
        match (0..widths.len().saturating_sub(1)).rev().find(|&at| kept[at]) {
            Some(at) => kept[at] = false,
            None => break,
        }
    }
    kept
}

/// What the foot keeps in a card `room` design points wide inside the foot's padding.
pub(super) fn kept(window: &Window, hints: &[Hint], count: Option<&str>, room: f32) -> Kept {
    let widths: Vec<(f32, Worth)> = hints.iter().map(|hint| (hint_width(window, hint), hint.worth)).collect();
    keep(&widths, count.map(|words| measure(window, words, 11.0, FontWeight::NORMAL)), room)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hints of a Thread that was found, as the foot lists them: `↑↓ choose`, `↵`, `⌘↵`, `⇧↵` and `esc close`, as (width, worth).
    const THREAD: [(f32, Worth); 5] = [(60.0, 2), (100.0, 1), (60.0, 3), (60.0, 4), (68.0, 0)];

    fn stays(kept: &Kept) -> Vec<usize> {
        (0..kept.hints.len()).filter(|&at| kept.hints[at]).collect()
    }

    #[test]
    fn where_there_is_room_everything_stays() {
        let kept = keep(&THREAD, Some(40.0), 1000.0);
        assert_eq!((stays(&kept), kept.count), (vec![0, 1, 2, 3, 4], true));
    }

    #[test]
    fn the_count_goes_first_then_the_keys_of_the_row_from_the_last_then_select_and_esc_is_never_given_up() {
        let gap = controls::MD;
        // All five and the count: 348 of words, 40 of count and six gaps. One point short of that, the count goes and the keys stay.
        let with_count = 348.0 + 40.0 + 6.0 * gap;
        let kept = keep(&THREAD, Some(40.0), with_count + MARGIN - 1.0);
        assert_eq!((stays(&kept), kept.count), (vec![0, 1, 2, 3, 4], false), "the count is not a key: it goes before any key does");
        // Short of the five keys: `⇧↵ copy`, the last key of the row, goes; then `⌘↵ split`; then `↑↓ choose`; `↵` and `esc` are left.
        let five = 348.0 + 4.0 * gap;
        assert_eq!(stays(&keep(&THREAD, Some(40.0), five + MARGIN - 1.0)), vec![0, 1, 2, 4], "`⇧↵ copy` goes first of the keys");
        let four = 288.0 + 3.0 * gap;
        assert_eq!(stays(&keep(&THREAD, Some(40.0), four + MARGIN - 1.0)), vec![0, 1, 4], "then `⌘↵ split`");
        let three = 228.0 + 2.0 * gap;
        assert_eq!(stays(&keep(&THREAD, Some(40.0), three + MARGIN - 1.0)), vec![1, 4], "then `↑↓ choose`");
        let two = 168.0 + gap;
        let kept = keep(&THREAD, Some(40.0), two + MARGIN - 1.0);
        assert_eq!((stays(&kept), kept.count), (vec![4], false), "the first key of the row goes before `esc close` does");
        let kept = keep(&THREAD, Some(40.0), 0.0);
        assert_eq!((stays(&kept), kept.count), (vec![4], false), "`esc close` is what is left, whatever the room");
    }

    #[test]
    fn a_hint_that_fits_to_the_point_stays_and_one_that_is_half_a_point_over_goes() {
        let hints = [(50.0, 1), (50.0, 0)];
        let fits = 50.0 + 50.0 + controls::MD + MARGIN;
        assert_eq!(stays(&keep(&hints, None, fits)), vec![0, 1]);
        assert_eq!(stays(&keep(&hints, None, fits - 0.5)), vec![1]);
    }

    #[test]
    fn the_chips_under_the_field_give_way_from_the_end_and_the_last_one_stays() {
        let row = [60.0, 60.0, 60.0, 60.0];
        let all = 240.0 + 3.0 * controls::XS;
        assert_eq!(chips_fit(&row, all + MARGIN), vec![true; 4], "what fits to the point stays");
        assert_eq!(chips_fit(&row, all + MARGIN - 1.0), vec![true, true, false, true], "the one before the last goes first");
        assert_eq!(chips_fit(&row, 0.0), vec![false, false, false, true], "the chip that lists the others stays, whatever the room");
        assert_eq!(chips_fit(&[], 10.0), Vec::<bool>::new());
    }

    #[test]
    fn of_two_hints_that_go_as_soon_it_is_the_later_that_goes() {
        let hints = [(50.0, 1), (50.0, 1), (50.0, 0)];
        let room = 3.0 * 50.0 + 2.0 * controls::MD + MARGIN - 1.0;
        assert_eq!(stays(&keep(&hints, None, room)), vec![0, 2], "what the row said first stays");
    }
}

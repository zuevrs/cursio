//! The shape of a choice in the settings, decided in ONE place from how many options it has and how wide their words are.
//!
//! The pages drew a choice by whatever they had at hand: the kit's track for a few words, a select from four (`SELECT_FROM`), a short list of rows kept by name for the three-word tracks that came out
//! too wide, and, for the things a person may put on a list (a host that ssh names, a folder that is usual), chips that a page laid out beside its words and let wrap where it ran out of room: four on
//! one line and two on the next, each line ending where its last chip did, or a second line that began under the first chip and not under the label. The rule is a pure function of the words now
//! (`shape_of`), so it is the same on every page and no row is named by hand:
//!
//! - A choice of a value (`Asks::Value`) is ONE track of up to three words that fit a line of the narrowest window, and else ONE select (`select`, the control of the `Cursor` row).
//! - A list of things that a press puts on (`Asks::Things`) is a flow of chips, left-aligned under its label, while the chips fit in two lines of the narrowest page, and else ONE select that says what it
//!   picks from.
//!
//! The words are measured as the window sets them (`words_width`), so a word that is long in the language of the window makes the select that it must, and a short one keeps its track.

use super::*;

/// What a choice is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asks {
    /// A setting that has one of its words at a time.
    Value,
    /// A list of things that a press puts on (a host, a folder): none of them is the value of a row.
    Things,
}

/// The control that a choice is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Every word at once, the one that is chosen raised (`words_track`).
    Track,
    /// A chip with the value that opens a list (`select`).
    Select,
    /// Chips left-aligned, which go on under the first and not beside it (`flow`).
    Flow,
}

/// How many words a track holds at the most: from `SELECT_FROM` words a choice is a select.
pub const TRACK_WORDS: usize = SELECT_FROM - 1;
/// How wide a track is at the most, in points of design: a line of the narrowest window. A track is never wrapped, so one that is wider than that line is clipped or runs out of its card there; the
/// words that make it are a select instead. (A track that fits is the control of its row at every width: beside the words, or under them where the window is narrow.)
pub const TRACK_MOST: f32 = FLOW_LINE;
/// How many chips a flow holds at the most, and in how many lines of the narrowest page: more, or more lines, and the things are one select.
pub const FLOW_CHIPS: usize = 6;
pub const FLOW_LINES: usize = 2;
/// How wide a line of a flow is in the narrowest window, in points of design: what stands under the head of a card there (the window's least width, less the page and the card's padding).
pub const FLOW_LINE: f32 = 420.0;
/// The gap between the chips of a flow, across and down alike.
pub const FLOW_GAP: f32 = 6.0;
/// What a chip adds to its words: ten points to a side (`widgets::chip`).
pub const CHIP_PAD: f32 = 20.0;
/// The size that the words of a track and of a chip are set in (`segment`, `widgets::chip`).
pub const WORDS_SIZE: f32 = 12.5;

/// How wide a track of words that are `words` wide is: the room at each end of it and the padding of each word (`segmented`, `segment`).
pub fn track_width(words: &[f32]) -> f32 {
    2.0 * SEGMENT_INSET + words.iter().map(|word| word + 2.0 * MD).sum::<f32>()
}

/// How many lines the chips of words that are `words` wide take in a flow `line` wide, as wrapping fills them: each chip goes after the last on its line while it fits, else it begins the next.
pub fn flow_lines(words: &[f32], line: f32) -> usize {
    let mut lines = 0;
    let mut used = 0.0_f32;
    for word in words {
        let chip = word + CHIP_PAD;
        if lines > 0 && used + FLOW_GAP + chip <= line {
            used += FLOW_GAP + chip;
        } else {
            lines += 1;
            used = chip;
        }
    }
    lines
}

/// The shape of a choice whose options are `words` wide (each as one line of words, in points of design).
pub fn shape_of(asks: Asks, words: &[f32]) -> Shape {
    match asks {
        Asks::Value if words.len() <= TRACK_WORDS && track_width(words) <= TRACK_MOST => Shape::Track,
        Asks::Value => Shape::Select,
        Asks::Things if words.len() <= FLOW_CHIPS && words.iter().all(|word| word + CHIP_PAD <= FLOW_LINE) && flow_lines(words, FLOW_LINE) <= FLOW_LINES => Shape::Flow,
        Asks::Things => Shape::Select,
    }
}

/// How wide `text` stands on one line at `size` points in `weight`, in points of design: set in the window's own font, as `workspace::notice_card::measured` sets a title (the app is asked and not a
/// window, so that a choice that is made where no window is at hand measures the same).
pub fn words_width(cx: &App, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut run = gpui_kit::TextStyle::default().to_run(text.len());
    run.font.weight = weight;
    let line = gpui_kit::WindowTextSystem::new(cx.text_system().clone()).shape_line(SharedString::from(text.to_string()), crate::scale::px(size), &[run], None);
    crate::scale::design(f32::from(line.width))
}

/// The shape of a choice whose options say `labels`. A choice of more words than a track holds is not measured: it is a select whatever they are.
pub fn shape_for(cx: &App, asks: Asks, labels: &[SharedString]) -> Shape {
    if asks == Asks::Value && labels.len() > TRACK_WORDS {
        return Shape::Select;
    }
    let weight = if asks == Asks::Value { FontWeight::MEDIUM } else { FontWeight::NORMAL };
    let words: Vec<f32> = labels.iter().map(|label| words_width(cx, label, WORDS_SIZE, weight)).collect();
    shape_of(asks, &words)
}

/// A flow of chips: left-aligned, one gap between neighbours across and down, and nothing in it stretched, so that every line begins where the first does. Where a page puts it is its own: under its
/// label, in the column of the field below it.
pub fn flow() -> Div {
    div().flex().flex_wrap().items_center().gap(px(FLOW_GAP))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of `n` words that make a track `width` wide.
    fn each(n: usize, width: f32) -> Vec<f32> {
        vec![(width - 2.0 * SEGMENT_INSET) / n as f32 - 2.0 * MD; n]
    }

    /// The words of `n` chips that take `across` of them in a line of the narrowest page and no more.
    fn chips_of(n: usize, across: usize) -> Vec<f32> {
        let across = across as f32;
        vec![(FLOW_LINE - (across - 1.0) * FLOW_GAP) / across - CHIP_PAD - 0.5; n]
    }

    #[test]
    fn a_choice_of_a_value_is_a_track_for_up_to_three_words_that_fit_and_a_select_for_the_rest() {
        let table: Vec<(&str, Vec<f32>, Shape)> = vec![
            ("no words", vec![], Shape::Track),
            ("one short word", vec![40.0], Shape::Track),
            ("three short words", vec![40.0, 60.0, 50.0], Shape::Track),
            ("four short words", vec![20.0; 4], Shape::Select),
            ("three words that make the widest track", each(3, TRACK_MOST - 0.5), Shape::Track),
            ("three words that make a track a little wider", each(3, TRACK_MOST + 0.5), Shape::Select),
            ("two words that make a track too wide", each(2, TRACK_MOST + 0.5), Shape::Select),
            ("one word that is the widest a track may be", each(1, TRACK_MOST - 0.5), Shape::Track),
            ("one word that is longer", each(1, TRACK_MOST + 0.5), Shape::Select),
        ];
        for (what, words, shape) in table {
            assert_eq!(shape_of(Asks::Value, &words), shape, "{what}: {words:?}");
        }
    }

    #[test]
    fn a_list_of_things_is_a_flow_while_it_is_few_and_fits_in_two_lines_and_a_select_after() {
        let table: Vec<(&str, Vec<f32>, Shape)> = vec![
            ("none", vec![], Shape::Flow),
            ("one", vec![40.0], Shape::Flow),
            ("six short ones", vec![40.0; 6], Shape::Flow),
            ("seven short ones", vec![40.0; 7], Shape::Select),
            ("six that take two lines", chips_of(6, 3), Shape::Flow),
            ("six that take three lines", chips_of(6, 2), Shape::Select),
            ("two that take a line each", chips_of(2, 1), Shape::Flow),
            ("three that take a line each", chips_of(3, 1), Shape::Select),
            ("a name that is wider than the line", vec![FLOW_LINE], Shape::Select),
            ("a name that fills the line", vec![FLOW_LINE - CHIP_PAD], Shape::Flow),
        ];
        for (what, words, shape) in table {
            assert_eq!(shape_of(Asks::Things, &words), shape, "{what}: {words:?}");
        }
    }

    #[test]
    fn chips_are_counted_into_lines_as_wrapping_fills_them() {
        assert_eq!(flow_lines(&[], 100.0), 0);
        assert_eq!(flow_lines(&[10.0], 100.0), 1);
        // Two chips of 30 + 20 and the gap between them are 106 wide: they fit in 106 and not in 105.
        assert_eq!(flow_lines(&[30.0, 30.0], 2.0 * (30.0 + CHIP_PAD) + FLOW_GAP), 1);
        assert_eq!(flow_lines(&[30.0, 30.0], 2.0 * (30.0 + CHIP_PAD) + FLOW_GAP - 0.5), 2);
        // A chip that is wider than the line has a line of its own, and the chips after it begin the next line together.
        assert_eq!(flow_lines(&[200.0, 10.0, 10.0], 100.0), 2);
        // Chips fill a line to its last point, and the one that does not fit begins the next.
        assert_eq!(flow_lines(&[10.0, 10.0, 10.0], 3.0 * (10.0 + CHIP_PAD) + 2.0 * FLOW_GAP), 1);
        assert_eq!(flow_lines(&[10.0, 10.0, 10.0], 3.0 * (10.0 + CHIP_PAD) + 2.0 * FLOW_GAP - 0.5), 2);
    }

    #[test]
    fn the_order_of_the_words_does_not_change_the_shape_of_a_choice_of_a_value() {
        let widths = [10.0, 40.0, 70.0, 120.0, 200.0];
        for first in widths {
            for second in widths {
                for third in widths {
                    let words = [first, second, third];
                    let mut reversed = words;
                    reversed.reverse();
                    assert_eq!(shape_of(Asks::Value, &words), shape_of(Asks::Value, &reversed), "{words:?}");
                }
            }
        }
    }

    /// Every list of up to `len` widths from `of`.
    fn lists(of: &[f32], len: usize) -> Vec<Vec<f32>> {
        let mut all: Vec<Vec<f32>> = vec![Vec::new()];
        let mut last: Vec<Vec<f32>> = vec![Vec::new()];
        for _ in 0..len {
            last = last.iter().flat_map(|list| of.iter().map(move |word| list.iter().copied().chain(std::iter::once(*word)).collect())).collect();
            all.extend(last.iter().cloned());
        }
        all
    }

    #[test]
    fn one_more_word_never_makes_a_choice_a_smaller_control() {
        // A select stays a select when a word is added, a flow becomes a select and never the other way, and so does a track.
        let rank = |shape: Shape| match shape {
            Shape::Track | Shape::Flow => 0,
            Shape::Select => 1,
        };
        for asks in [Asks::Value, Asks::Things] {
            for list in lists(&[15.0, 55.0, 130.0, 260.0], 7) {
                let before = rank(shape_of(asks, &list));
                for word in [15.0, 55.0, 130.0, 260.0] {
                    let mut more = list.clone();
                    more.push(word);
                    assert!(rank(shape_of(asks, &more)) >= before, "{asks:?}: {list:?} + {word}");
                }
            }
        }
    }

    #[test]
    fn a_track_never_holds_four_words_and_a_flow_never_holds_seven() {
        for list in lists(&[1.0, 5.0], 8) {
            if list.len() > TRACK_WORDS {
                assert_eq!(shape_of(Asks::Value, &list), Shape::Select, "{list:?}");
            }
            if list.len() > FLOW_CHIPS {
                assert_eq!(shape_of(Asks::Things, &list), Shape::Select, "{list:?}");
            }
        }
        assert_eq!(TRACK_WORDS + 1, SELECT_FROM, "a track holds the words that a select does not take");
    }
}

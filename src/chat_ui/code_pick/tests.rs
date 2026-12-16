//! What a drag inside a block of code selects (`CodePick`): the lines between the press and the pointer, as they were written; a press that goes nowhere selects nothing. The lines are the rows
//! that the block is drawn in (`highlight::Growing`, which `code_plan` reads them from), so that the line under the pointer and the line that is copied are the same one.

use super::*;
use crate::highlight::{Growing, Lang};

/// Five lines: the second has a tab, the third is blank, and the fourth ends the way a Windows file does.
fn block() -> Arc<str> {
    Arc::from("fn a() {}\n\tfn b() {}\n\nfn d() {}\r\nfn e() {}\n")
}

fn press(line: usize) -> CodePick {
    CodePick::press(7, block(), line, 1, (10.0, 10.0))
}

/// What a hand does: the press in line `from` of `code`, the pointer over line `to` (and a little along it, so that a drag that stays in its line selects it) and the button let go.
fn dragged(code: &str, from: usize, to: usize) -> CodePick {
    let mut pick = CodePick::press(7, Arc::from(code), from, 1, (10.0, 10.0));
    pick.dragged_to(to, (10.0 + SLOP, 10.0 + 20.0 * to as f32));
    pick.released();
    pick
}

/// The rows that a block of `code` is drawn in, as `code_plan` makes them: the lines that `Growing` cuts, of a block that names `lang` or of one that names none.
fn rows_of(code: &str, lang: Option<Lang>) -> Vec<String> {
    let mut growing = lang.map_or_else(Growing::unlit, Growing::new);
    growing.update(code);
    (0..growing.len()).filter_map(|at| growing.line(at)).map(|(text, _)| text.to_string()).collect()
}

/// Every text of up to `most` characters made of a letter, a tab, a carriage return and a line feed: each way that lines can end, begin and be blank.
fn every_text(most: usize) -> Vec<String> {
    let mut texts = vec![String::new()];
    let mut longest = texts.clone();
    for _ in 0..most {
        longest = longest.iter().flat_map(|text| ['a', '\t', '\r', '\n'].map(|ch| format!("{text}{ch}"))).collect();
        texts.extend(longest.iter().cloned());
    }
    texts
}

/// `words` of a pick that reaches the end of `code`, as the row has them. The one place where a line of a text and its row differ: a text that stops on a carriage return that no line feed has followed yet
/// (a stream that stopped between the two) has it in its last line and the row leaves it out. The bar trims the end of the words it is given (`selection::words`), so it never gets as far as a quote.
fn as_the_row_has_it<'a>(words: &'a str, code: &str, reaches_the_end: bool) -> &'a str {
    if reaches_the_end && code.ends_with('\r') { words.strip_suffix('\r').unwrap_or(words) } else { words }
}

#[test]
fn a_drag_selects_the_lines_between_its_ends_whichever_way_it_went() {
    let mut up = press(3);
    assert!(up.dragged_to(1, (10.0, 5.0)));
    assert_eq!(up.lines(), 1..=3);
    let mut down = press(1);
    assert!(down.dragged_to(4, (10.0, 90.0)));
    assert!(down.released());
    assert_eq!(down.lines(), 1..=4);
}

#[test]
fn the_lines_are_given_as_they_were_written_with_the_tab_and_the_blank_line_and_without_the_return() {
    let mut pick = press(0);
    pick.dragged_to(4, (10.0, 80.0));
    assert_eq!(pick.words(), "fn a() {}\n\tfn b() {}\n\nfn d() {}\nfn e() {}");
    let mut part = press(1);
    part.dragged_to(3, (10.0, 60.0));
    assert_eq!(part.words(), "\tfn b() {}\n\nfn d() {}");
}

#[test]
fn a_press_that_goes_nowhere_selects_nothing_and_one_that_goes_along_its_line_selects_the_line() {
    let mut click = press(2);
    assert!(!click.dragged_to(2, (11.0, 10.5)), "the shake of a hand is no drag");
    assert!(!click.released(), "so nothing is selected");
    let mut along = press(1);
    assert!(along.dragged_to(1, (60.0, 10.0)));
    assert!(along.released());
    assert_eq!((along.lines(), along.words()), (1..=1, "\tfn b() {}".to_string()));
}

#[test]
fn the_pointer_that_comes_back_to_the_line_of_the_press_keeps_that_line_selected() {
    let mut pick = press(2);
    assert!(pick.dragged_to(4, (10.0, 70.0)));
    assert!(pick.dragged_to(2, (10.0, 12.0)));
    assert_eq!(pick.lines(), 2..=2);
    assert!(!pick.dragged_to(2, (10.0, 12.5)), "the same line again changes nothing");
}

#[test]
fn a_second_press_takes_the_line_and_a_third_all_the_lines_and_neither_goes_on_with_a_drag() {
    let two = CodePick::press(7, block(), 3, 2, (0.0, 0.0));
    assert_eq!((two.lines(), two.words()), (3..=3, "fn d() {}".to_string()));
    let mut three = CodePick::press(7, block(), 3, 3, (0.0, 0.0));
    assert_eq!(three.lines(), 0..=4);
    assert!(!three.dragged_to(1, (0.0, 50.0)), "the button is not held for what a second or a third press took");
}

#[test]
fn a_line_past_the_end_is_the_last_line_and_a_block_with_no_line_gives_no_words() {
    let mut pick = press(1);
    pick.dragged_to(99, (10.0, 900.0));
    assert_eq!(pick.lines(), 1..=4);
    assert_eq!(CodePick::press(7, Arc::from(""), 0, 2, (0.0, 0.0)).words(), "");
}

#[test]
fn the_bar_is_given_the_lines_only_once_the_button_is_up() {
    let mut pick = press(0);
    pick.dragged_to(2, (10.0, 40.0));
    assert_eq!(pick.held_words(), None, "the bar waits for the button");
    assert!(pick.released());
    assert_eq!(pick.held_words(), Some("fn a() {}\n\tfn b() {}\n".to_string()));
    assert_eq!(press(0).held_words(), None, "and a press that went nowhere has none");
}

#[test]
fn the_lines_of_a_pick_are_the_rows_that_the_block_is_drawn_in() {
    for code in every_text(5) {
        for lang in [None, Lang::from_fence("rust")] {
            let rows = rows_of(&code, lang);
            let last = rows.len().saturating_sub(1);
            // The third press takes all the lines of the block: there are as many as there are rows, whatever the text ends in.
            let all = CodePick::press(7, Arc::from(code.as_str()), 0, 3, (0.0, 0.0));
            assert_eq!(all.lines(), 0..=last, "the lines of {code:?}");
            // The second press takes one line: it is the text of the row that the pointer is over.
            for (at, row) in rows.iter().enumerate() {
                let words = CodePick::press(7, Arc::from(code.as_str()), at, 2, (0.0, 0.0)).words();
                assert_eq!(as_the_row_has_it(&words, &code, at == last), row, "line {at} of {code:?}");
            }
        }
    }
}

#[test]
fn a_drag_takes_the_rows_between_its_ends_whichever_end_is_the_earlier_and_wherever_the_ends_are() {
    for code in every_text(4) {
        let rows = rows_of(&code, None);
        let last = rows.len().saturating_sub(1);
        for from in 0..rows.len() + 2 {
            for to in 0..rows.len() + 2 {
                let pick = dragged(&code, from, to);
                let (first, end) = (from.min(to).min(last), from.max(to).min(last));
                let wanted = rows.get(first..=end).map(|rows| rows.join("\n")).unwrap_or_default();
                let at = format!("{code:?}, from line {from} to line {to}");
                assert_eq!(pick.lines(), first..=end, "{at}");
                assert_eq!(as_the_row_has_it(&pick.words(), &code, end == last), wanted, "{at}");
                assert_eq!(pick.held_words(), Some(pick.words()), "{at}: the bar is given what was picked once the button is up");
            }
        }
    }
}

#[test]
fn a_drag_up_gives_what_the_same_drag_down_gives_and_the_line_of_the_press_stays_an_end_of_it() {
    let (down, up) = (dragged(&block(), 1, 3), dragged(&block(), 3, 1));
    assert_eq!((up.lines(), up.words()), (1..=3, "\tfn b() {}\n\nfn d() {}".to_string()));
    assert_eq!((down.lines(), down.words()), (up.lines(), up.words()));
    assert_eq!(up.held_words(), down.held_words());
    assert_eq!(dragged(&block(), 4, 0).lines(), 0..=4, "from the last line up to the first is all of them");
    // The pointer goes down past the line of the press and then up past it: the line of the press is an end of the range all along.
    let mut pick = press(2);
    assert!(pick.dragged_to(4, (10.0, 70.0)));
    assert_eq!(pick.lines(), 2..=4);
    assert!(pick.dragged_to(0, (10.0, -10.0)));
    assert_eq!(pick.lines(), 0..=2);
    assert!(pick.released());
    assert_eq!(pick.words(), "fn a() {}\n\tfn b() {}\n");
}

#[test]
fn a_block_that_ends_without_a_newline_gives_the_lines_of_one_that_ends_with_it() {
    for (bare, ended) in [("fn a() {}\nfn b() {}", "fn a() {}\nfn b() {}\n"), ("fn a() {}", "fn a() {}\n"), ("a\n\nb", "a\n\nb\n")] {
        let (bare, ended) = (dragged(bare, 0, 99), dragged(ended, 0, 99));
        assert_eq!((bare.lines(), bare.words()), (ended.lines(), ended.words()));
    }
    // The last line is the line whole, picked alone or with the press that takes all of them, and nothing comes after it.
    assert_eq!(dragged("fn a() {}\nfn b() {}", 1, 1).words(), "fn b() {}");
    let all = CodePick::press(7, Arc::from("fn a() {}\nfn b() {}"), 0, 3, (0.0, 0.0));
    assert_eq!((all.lines(), all.words()), (0..=1, "fn a() {}\nfn b() {}".to_string()));
    assert_eq!(CodePick::press(7, Arc::from("fn a() {}"), 0, 2, (0.0, 0.0)).words(), "fn a() {}");
}

#[test]
fn a_blank_last_line_is_a_line_of_its_own_and_the_newline_that_ends_the_text_is_not() {
    // `a` and a newline is one line; `a`, a newline and another is two, the second blank, so picking both has the newline between them.
    assert_eq!(dragged("a\n", 0, 99).words(), "a");
    let both = dragged("a\n\n", 0, 99);
    assert_eq!((both.lines(), both.words()), (0..=1, "a\n".to_string()));
    assert_eq!(dragged("a\n\n", 1, 1).words(), "");
    // A text that is only a newline is one blank line.
    assert_eq!(dragged("\n", 0, 99).lines(), 0..=0);
}

#[test]
fn a_block_written_with_windows_line_ends_is_given_with_none_of_the_returns_wherever_the_pick_ends() {
    let written_with_returns = "fn a() {}\r\n\tfn b() {}\r\n\r\nfn d() {}\r\n";
    let last_line_without_one = "fn a() {}\r\n\tfn b() {}\r\n\r\nfn d() {}";
    let written_with_line_feeds = "fn a() {}\n\tfn b() {}\n\nfn d() {}\n";
    for code in [written_with_returns, last_line_without_one, written_with_line_feeds] {
        let all = dragged(code, 0, 99);
        assert_eq!((all.lines(), all.words()), (0..=3, "fn a() {}\n\tfn b() {}\n\nfn d() {}".to_string()), "{code:?}");
        // Each line picked alone has none either: the blank one and the last one are among them.
        for (at, line) in ["fn a() {}", "\tfn b() {}", "", "fn d() {}"].into_iter().enumerate() {
            assert_eq!(dragged(code, at, at).words(), line, "line {at} of {code:?}");
        }
    }
}

#[test]
fn a_return_is_an_end_of_line_only_before_a_line_feed_and_one_that_ends_the_text_makes_no_line() {
    // Where no line feed follows it a return is a character of its line, as the row has it: the row of `a`, a return and `b` is one row.
    let (rows, pick) = (rows_of("a\rb\nc", None), dragged("a\rb\nc", 0, 99));
    assert_eq!((rows.len(), pick.lines()), (2, 0..=1));
    assert_eq!(pick.words(), "a\rb\nc");
    // A stream that stopped between the return and the line feed has the line so far, and no line after it.
    for stopped in ["fn a() {}\r", "fn a() {}\r\nfn b() {}\r"] {
        let rows = rows_of(stopped, None);
        assert_eq!(dragged(stopped, 0, 99).lines(), 0..=rows.len() - 1, "{stopped:?}");
    }
}

#[test]
fn tabs_are_given_as_written_and_not_as_the_four_spaces_that_the_row_shows() {
    let code = "fn a() {\n\tif b {\n\t\tc();\n\t}\n}\n";
    assert_eq!(dragged(code, 0, 99).words(), "fn a() {\n\tif b {\n\t\tc();\n\t}\n}");
    // A pick that begins inside the nest has the way in of its first line, and a tab inside a line and one at its end stay as they are.
    assert_eq!(dragged(code, 2, 3).words(), "\t\tc();\n\t}");
    assert_eq!(dragged("a\tb\t\nc", 0, 0).words(), "a\tb\t");
}

#[test]
fn blank_lines_are_lines_of_the_pick_at_its_ends_as_well_as_inside_it() {
    // Six lines: a blank one first and last, and one between the others.
    let code = "\n\tif x {\n\n\t\ty();\n\t}\n\n";
    assert_eq!(dragged(code, 0, 99).words(), "\n\tif x {\n\n\t\ty();\n\t}\n");
    // A pick that begins on a blank line begins with its end of line, and one that ends on a blank line ends with it.
    assert_eq!(dragged(code, 2, 3).words(), "\n\t\ty();");
    assert_eq!(dragged(code, 4, 5).words(), "\t}\n");
    // Blank lines in a row are one line each, and a line of blanks is not an empty one: what it holds is given.
    assert_eq!(dragged("a\n\n\nb", 1, 2).words(), "\n");
    assert_eq!(dragged("a\n\n\nb", 0, 3).words(), "a\n\n\nb");
    assert_eq!(dragged("a\n \t \nb", 1, 1).words(), " \t ");
}

#[test]
fn the_lines_that_are_written_stay_where_they_are_and_as_they_are_while_the_block_goes_on() {
    let full = "fn a() {}\r\n\tfn b() {}\r\n\r\nfn d() {}\nfn e() {}\n";
    let ended = rows_of(full, None);
    // One `Growing` for the block, and a byte more of its text each time, as the block is drawn while an agent writes it.
    let mut growing = Growing::unlit();
    for end in 1..=full.len() {
        let so_far = &full[..end];
        growing.update(so_far);
        let rows: Vec<String> = (0..growing.len()).filter_map(|at| growing.line(at)).map(|(text, _)| text.to_string()).collect();
        let last = rows.len() - 1;
        // The pick counts the rows that are drawn at this moment, and the rows that were finished are what they will be.
        assert_eq!(dragged(so_far, 0, 99).lines(), 0..=last, "the lines after {so_far:?}");
        assert_eq!(rows[..last], ended[..last], "the finished rows after {so_far:?}");
        // So a pick of finished lines has the words that it has in the whole block, wherever its ends are.
        for first in 0..last {
            for to in first..last {
                assert_eq!(dragged(so_far, first, to).words(), dragged(full, first, to).words(), "lines {first} to {to} after {so_far:?}");
            }
        }
    }
}

#[test]
fn ends_past_the_last_line_of_a_block_that_was_cut_back_are_its_last_line_and_the_lines_left_are_as_they_were() {
    let long = "one\ntwo\nthree\nfour\nfive\n";
    // The block is cut back to each number of its lines: the picks inside what is left say what they said, and no line of what is gone comes with them.
    for kept in 1..=5 {
        let cut: String = long.split_inclusive('\n').take(kept).collect();
        for from in 0..kept {
            for to in 0..kept {
                assert_eq!(dragged(&cut, from, to).words(), dragged(long, from, to).words(), "lines {from} to {to} of {cut:?}");
            }
        }
    }
    // An end that was on a line that is gone is the last line that is left, whichever end it is, and the last line of nothing has no words.
    let cut = "one\ntwo\nthree\n";
    for (from, to) in [(4, 1), (1, 4), (3, 99)] {
        let pick = dragged(cut, from, to);
        assert_eq!(pick.lines().end(), &2, "from {from} to {to}");
    }
    assert_eq!((dragged(cut, 4, 1).lines(), dragged(cut, 4, 1).words()), (1..=2, "two\nthree".to_string()));
    assert_eq!((dragged(cut, 4, 3).lines(), dragged(cut, 4, 3).words()), (2..=2, "three".to_string()));
    assert_eq!(dragged("", 4, 1).words(), "");
    // The rows of a block that was cut back are the lines that are left, and nothing of the longer text stays in them.
    let mut growing = Growing::unlit();
    growing.update(long);
    growing.update(cut);
    assert_eq!(growing.len(), 3);
    assert_eq!(growing.len(), dragged(cut, 0, 99).lines().count());
    // The same `Growing` given the text a byte shorter each time (a closing fence that was half written and is not part of the block any more) has the rows that the pick counts at every step.
    let mut growing = Growing::unlit();
    growing.update(long);
    for end in (1..long.len()).rev() {
        growing.update(&long[..end]);
        assert_eq!(growing.len(), dragged(&long[..end], 0, 99).lines().count(), "after cutting back to {:?}", &long[..end]);
    }
}

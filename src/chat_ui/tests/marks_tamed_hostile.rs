//! Words come to the library by more ways than the Thread's own blocks (`blocks` caps the marks of each line there): a plan, a note, the page of a file, what a program of the Terminal draws
//! as Markdown, a thought. The library reads a line of nested containers (`- - - ...`) in a time that grows with the cube of their number, seconds for sixteen kilobytes and for a page of
//! two hundred kilobytes more than anyone waits, and a lone carriage return ends a line for it where `str::lines` does not, so a run of marks after one went by the cap of the blocks too.

use super::*;
use crate::chat_ui::code_blocks::{MOST_MARKS, first_mark_past};
use crate::testkit::mutate::thread_cpu_time;
use markdown::{ParseOptions, to_mdast};
use std::borrow::Cow;
use std::time::Duration;

/// More than this of one thread's CPU time for the library to read what is capped is a fault; a capped text of sixteen kilobytes takes it a millisecond or two.
const MOST: Duration = Duration::from_millis(1500);

fn lines_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\n', '\r'])
}

#[test]
fn a_text_with_no_line_past_the_cap_is_given_back_as_it_is() {
    let eight = format!("{}x", "- ".repeat(MOST_MARKS));
    let texts = [
        "",
        "plain words",
        "- a\n- b\n",
        "> quote\r\n> more\r\n",
        "1. one\n   - two\n",
        eight.as_str(),
        "a - - - - - - - - - - - b",
        "     - - - - - - - - - - code",
        "a\rb\r\rc",
        "\r\n\r\n",
    ];
    for text in texts {
        match marks_tamed(text) {
            Cow::Borrowed(same) => assert!(std::ptr::eq(same, text), "{text:?}: the very text, not a copy of it"),
            Cow::Owned(copy) => panic!("{text:?} was copied as {copy:?}"),
        }
    }
}

#[test]
fn a_run_of_marks_is_capped_after_any_kind_of_line_end_and_nothing_else_is_changed() {
    // A tab goes to the next stop of four columns, so both runs with a tab leave three columns between two marks, which is a nesting and not the room of code.
    for run in ["- ", "+ ", "* ", "> ", ">", "1. ", "7) ", "\t- ", "- \t"] {
        for end in ["\n", "\r\n", "\r"] {
            let text = format!("a{end}{}x{end}b", run.repeat(2000));
            let tamed = marks_tamed(&text);
            for line in lines_of(&tamed) {
                assert!(first_mark_past(line, MOST_MARKS).is_none(), "{run:?} after {end:?}: a line of {} bytes is still past the cap", line.len());
            }
            assert_eq!(tamed.len(), text.len() + 1, "{run:?} after {end:?}: one backslash is put in");
            assert_eq!(tamed.replacen('\\', "", 1), text, "{run:?} after {end:?}: the words and every line end stay where they were");
        }
    }
}

#[test]
fn the_library_reads_a_hostile_text_that_is_capped_in_a_fraction_of_a_second() {
    // Sixteen kilobytes is what one view is handed (`MOST_PIECE`); each of these took the library from a third of a second to ten seconds before the cap.
    let shapes = [
        ("bullets on one line", "- ".repeat(8000)),
        ("quotes on one line", "> ".repeat(8000)),
        ("numbers after a lone carriage return", format!("a\r{}", "1. ".repeat(5000))),
        ("bullets after a carriage return and a line feed", format!("a\r\n{}", "- ".repeat(8000))),
        ("many lines of forty marks", (0..400).map(|_| "- ".repeat(40)).collect::<Vec<_>>().join("\r")),
        ("bullets with a tab after each", format!("a\n\n{}", "- \t".repeat(5000))),
    ];
    for (what, text) in shapes {
        let tamed = marks_tamed(&text);
        let begun = thread_cpu_time();
        let tree = to_mdast(&tamed, &ParseOptions::gfm());
        let cpu = thread_cpu_time().saturating_sub(begun);
        assert!(tree.is_ok(), "{what}: the library reads it");
        assert!(cpu < MOST, "{what}: {cpu:?} for {} bytes", tamed.len());
    }
}

/// A small generator of texts that are mostly runs of marks and line ends of the three kinds, so that the cap is met in every place a line can begin.
struct Shapes(u64);

impl Shapes {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }

    fn text(&mut self) -> String {
        const MARKS: [&str; 12] = ["- ", "> ", ">", "1. ", "+ ", "* ", "2) ", "  ", "\t", "-", "12.", "\\"];
        const TAILS: [&str; 9] = ["x", "\u{e9}", " ", "- ", "a b", "`", "|", "\u{200d}", "10. "];
        const ENDS: [&str; 5] = ["\n", "\r\n", "\r", "\n", "\r"];
        let mut out = String::new();
        for _ in 0..self.below(7) {
            for _ in 0..self.below(14) {
                out.push_str(MARKS[self.below(MARKS.len())]);
            }
            for _ in 0..self.below(3) {
                out.push_str(TAILS[self.below(TAILS.len())]);
            }
            if self.below(9) != 0 {
                out.push_str(ENDS[self.below(ENDS.len())]);
            }
        }
        out
    }
}

#[test]
fn the_cap_changes_only_the_lines_past_it_by_one_backslash_and_is_the_same_again() {
    let mut shapes = Shapes(0x9e37_79b9_7f4a_7c15);
    let (mut capped, mut kept) = (0, 0);
    for case in 0..20_000 {
        let text = shapes.text();
        let tamed = marks_tamed(&text);
        let ends = |words: &str| words.matches(['\n', '\r']).map(str::to_string).collect::<Vec<_>>();
        assert_eq!(ends(&text), ends(&tamed), "case {case}: the line ends of {text:?}");
        let (before, after): (Vec<&str>, Vec<&str>) = (lines_of(&text).collect(), lines_of(&tamed).collect());
        assert_eq!(before.len(), after.len(), "case {case}: {text:?}");
        let mut changed = false;
        for (was, is) in before.iter().zip(&after) {
            assert!(first_mark_past(is, MOST_MARKS).is_none(), "case {case}: {is:?} is still past the cap");
            match first_mark_past(was, MOST_MARKS) {
                None => assert_eq!(was, is, "case {case}: a line within the cap is as it was"),
                Some(at) => {
                    changed = true;
                    assert_eq!(*is, format!("{}\\{}", &was[..at], &was[at..]), "case {case}: the first mark past the cap has a backslash before it");
                }
            }
        }
        assert_eq!(matches!(tamed, Cow::Borrowed(_)), !changed, "case {case}: the text is copied when a line is capped and only then");
        assert_eq!(marks_tamed(&tamed), Cow::Borrowed(&*tamed), "case {case}: a capped text has nothing left to cap");
        if changed { capped += 1 } else { kept += 1 }
    }
    assert!(capped > 100 && kept > 100, "the generator meets both arms: {capped} capped, {kept} kept");
}

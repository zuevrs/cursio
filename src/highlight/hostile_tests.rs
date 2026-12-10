//! A line that a lexer is given is outside text, and one that is read again from each of its characters takes the square of its length:
//! a line of the longest size that is read (`MAX_LINE`) made of one odd kind of space took the YAML lexer tens of milliseconds, a block
//! of such lines seconds, and a block that arrives a few characters at a time (the unfinished line is read again for each piece) minutes.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// The spaces that are not the space and the tab (which every lexer steps over by itself): the ones a program prints by mistake and
/// the ones a person types in another script.
const ODD_SPACES: [&str; 8] = ["\r", "\u{b}", "\u{c}", "\u{85}", "\u{a0}", "\u{2003}", "\u{2028}", "\u{3000}"];

/// Every language that is told apart.
const LANGS: [Lang; 34] = [
    Lang::Rust,
    Lang::JavaScript,
    Lang::TypeScript,
    Lang::Json,
    Lang::Toml,
    Lang::Yaml,
    Lang::Python,
    Lang::Shell,
    Lang::Console,
    Lang::Go,
    Lang::C,
    Lang::Cpp,
    Lang::Java,
    Lang::Kotlin,
    Lang::Swift,
    Lang::Html,
    Lang::Css,
    Lang::Sql,
    Lang::Diff,
    Lang::Dockerfile,
    Lang::Ruby,
    Lang::Lua,
    Lang::Markdown,
    Lang::PowerShell,
    Lang::Protobuf,
    Lang::Scala,
    Lang::Groovy,
    Lang::Gradle,
    Lang::CMake,
    Lang::Ini,
    Lang::Properties,
    Lang::R,
    Lang::Perl,
    Lang::Latex,
];

/// More than this of one thread's CPU time for work that is linear is a fault, and under it is far from one: the whole block takes
/// a few milliseconds when it is read in linear time.
const MOST: Duration = Duration::from_millis(300);

/// The longest line of `unit`s that is still read.
fn longest(unit: &str) -> String {
    unit.repeat((MAX_LINE - 10) / unit.len())
}

fn tile(spans: &[Span], len: usize) -> bool {
    let mut at = 0;
    for span in spans {
        if span.range.start != at || span.range.end <= at {
            return false;
        }
        at = span.range.end;
    }
    at == len
}

#[test]
fn a_block_of_yaml_lines_of_odd_spaces_is_read_in_linear_time() {
    for unit in ODD_SPACES {
        let text = vec![longest(unit); 60].join("\n");
        let began = thread_cpu_time();
        let found = spans(Lang::Yaml, &text);
        let took = thread_cpu_time().saturating_sub(began);
        assert!(tile(&found, text.len()), "the spans of 60 lines of {unit:?} do not tile them");
        assert!(took < MOST, "60 lines of {unit:?} took {took:?} of CPU time to read: more than linear");
    }
}

#[test]
fn a_yaml_line_of_odd_spaces_that_arrives_in_pieces_is_not_read_again_in_square_time() {
    for unit in ODD_SPACES {
        let line = longest(unit);
        let mut growing = Growing::new(Lang::Yaml);
        let began = thread_cpu_time();
        let mut at = 0;
        while at < line.len() {
            at = (at + 10).min(line.len());
            while !line.is_char_boundary(at) {
                at += 1;
            }
            growing.update(&line[..at]);
        }
        let took = thread_cpu_time().saturating_sub(began);
        assert_eq!(growing.text(), line, "{unit:?}: the text that was said is the text that is kept");
        assert!(took < MOST, "a line of {unit:?} that came in pieces took {took:?} of CPU time to read: it is read in square time");
    }
}

/// The least CPU time of three readings of `line` by a lexer that remembers nothing, and is not helped by the cache of lines.
fn cost(lang: Lang, line: &str) -> Duration {
    (0..3)
        .map(|_| {
            let mut lexer = Highlighter::new(lang);
            let began = thread_cpu_time();
            let _ = lexer.lex_line_uncached(line);
            thread_cpu_time().saturating_sub(began)
        })
        .min()
        .unwrap_or_default()
}

/// A line that a lexer reads in less CPU time than this is quick however it scales: the clock of a loaded machine has noise at that size, and a ratio of two
/// readings that small says nothing. Such a line is passed over and never held to a bound.
const QUICK: Duration = Duration::from_millis(10);

#[test]
fn no_language_takes_more_than_linear_time_for_a_line_of_odd_spaces() {
    for lang in LANGS {
        for unit in ODD_SPACES {
            let (small, big) = (cost(lang, &unit.repeat(1000 / unit.len())), cost(lang, &longest(unit)));
            if big < QUICK {
                continue;
            }
            // A line four times as long may take four times as long, and ten times is a square at work.
            assert!(big < small * 10, "{lang:?} took {big:?} for a line of {unit:?} that is four times as long as one it read in {small:?}");
        }
    }
}

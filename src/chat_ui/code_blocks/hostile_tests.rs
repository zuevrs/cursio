//! The lines of code that a Thread shows are whatever an agent wrote, in any script and with tabs. A tab is four spaces on the screen,
//! so every colour is moved to where its letters are now, and the drawing call that is given the colours refuses a range that is not
//! on the edges of letters.

use super::*;
use crate::testkit::hostile;
use crate::theme::{Appearance, Theme};

/// The 34 languages that are told apart, by the words that a fence names them with.
fn languages() -> Vec<highlight::Lang> {
    let all: Vec<_> = [
        "rust", "js", "ts", "json", "toml", "yaml", "python", "sh", "console", "go", "c", "cpp", "java", "kotlin", "swift", "html", "css", "sql", "diff",
        "dockerfile", "ruby", "lua", "md", "powershell", "protobuf", "scala", "groovy", "gradle", "cmake", "ini", "properties", "r", "perl", "latex",
    ]
    .into_iter()
    .filter_map(highlight::Lang::from_fence)
    .collect();
    assert_eq!(all.len(), 34, "a language was left out");
    all
}

/// The lines of the table, each alone and with a tab in front and between, so that the colours have places to move; and each text
/// as one line.
fn lines() -> Vec<String> {
    let mut out = Vec::new();
    for (_, text) in hostile::texts() {
        for line in text.lines().take(40) {
            out.push(line.to_string());
            out.push(format!("\t{line}\t{line}"));
        }
        out.push(text.replace(['\n', '\r'], " "));
    }
    out
}

#[test]
fn the_colours_of_a_line_of_code_are_on_the_edges_of_its_letters_in_every_language() {
    let palette = code_palette(Theme::new(Appearance::Dark));
    for lang in languages() {
        // One lexer goes through all the lines, as it does through a block, so that what is begun in one line (a comment, a string) goes on.
        let mut lexer = highlight::Highlighter::new(lang);
        for text in lines() {
            let spans = lexer.line(&text);
            let line = code_line(&text, &spans, &palette);
            let shown = if text.is_empty() { " ".to_string() } else { text.replace('\t', "    ") };
            assert_eq!(&*line.text, shown.as_str(), "{lang:?}: the line is not the text with its tabs spread");
            let mut at = 0;
            for (range, _) in line.runs.iter() {
                assert!(
                    range.start >= at && range.start <= range.end && range.end <= line.text.len(),
                    "{lang:?} {text:?}: {range:?} of {} bytes, after {at}",
                    line.text.len()
                );
                assert!(line.text.is_char_boundary(range.start) && line.text.is_char_boundary(range.end), "{lang:?} {text:?}: {range:?} cuts a letter");
                at = range.end;
            }
        }
    }
    // A tab is four spaces, so a colour that ends at the byte where a tab stands ends before its spaces, and one that begins after it begins after them: the places are exact, not only on edges.
    let spans = [
        highlight::Span { range: 0..3, kind: highlight::Kind::Keyword },
        highlight::Span { range: 4..5, kind: highlight::Kind::Number },
        highlight::Span { range: 6..10, kind: highlight::Kind::Comment },
    ];
    let line = code_line("let\tx\t// c", &spans, &palette);
    assert_eq!(&*line.text, "let    x    // c");
    let runs: Vec<std::ops::Range<usize>> = line.runs.iter().map(|(range, _)| range.clone()).collect();
    assert_eq!(runs, [0..3, 7..8, 12..16], "the letters `let`, `x` and `// c` are under the colours, and no space of a tab is");
}

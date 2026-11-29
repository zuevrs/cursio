//! The cache of lines (`SpanCache`) is read by two callers: a snippet shown by itself (`cached_spans`, a line lexed from nothing whatever state it ends in)
//! and a block of code read line by line (`Highlighter::line`, which goes on from what the line before it left). A line that ends inside a comment or a string
//! must not be handed to the second by the first: its spans would come and the lexer would never be told that the comment began.

use super::*;

/// What a lexer makes of `lines` read one after the other, with no cache in the way.
fn read_through(lang: Lang, lines: &[&str]) -> Vec<Vec<Span>> {
    let mut lexer = Highlighter::new(lang);
    lines.iter().map(|line| lexer.lex_line_uncached(line)).collect()
}

#[test]
fn a_line_that_opens_a_comment_still_opens_it_after_the_same_line_was_shown_by_itself() {
    // Lines that no other test says, so that the cache of the whole process has not seen them before this one.
    let opener = "/* the opening of a note, cache and state 51e0";
    let after = "int x = 1; */ int y = 2;";
    // Shown by itself first, as a code node of a surface is.
    let alone = cached_spans(Lang::C, opener);
    assert_eq!(alone.first().map(|span| span.kind), Some(Kind::Comment), "the line is a comment by itself: {alone:?}");
    // Then read in a block, line by line: the second line is still inside the comment that the first opened.
    let mut block = Highlighter::new(Lang::C);
    let _ = block.line(opener);
    let got = block.line(after);
    let want = read_through(Lang::C, &[opener, after]).remove(1);
    assert_eq!(got, want, "the line after an opener is read inside its comment");
    assert_eq!(got.first().map(|span| span.kind), Some(Kind::Comment), "{got:?}");
}

#[test]
fn a_line_that_opens_a_string_that_goes_on_still_opens_it_after_the_same_line_was_shown_by_itself() {
    let opener = "let note = \"a string that goes on, cache and state 51e1";
    let after = "and ends here\"; let n = 1;";
    let _ = cached_spans(Lang::Rust, opener);
    let mut block = Highlighter::new(Lang::Rust);
    let _ = block.line(opener);
    let got = block.line(after);
    let want = read_through(Lang::Rust, &[opener, after]).remove(1);
    assert_eq!(got, want, "the line after an unfinished string is read inside it");
    assert_eq!(got.first().map(|span| span.kind), Some(Kind::String), "{got:?}");
}

#[test]
fn a_line_that_ends_in_plain_code_is_still_kept_and_given_to_both_callers() {
    let line = "let kept_alike = 7; // cache and state 51e2";
    let alone = cached_spans(Lang::Rust, line);
    let mut block = Highlighter::new(Lang::Rust);
    assert_eq!(*alone, *block.line(line), "the same line, the same spans, whichever asks first");
    let mut cache = SpanCache::new(4);
    let first = cache.spans_for_line(Lang::Rust, line);
    let again = cache.spans_for_line(Lang::Rust, line);
    assert!(std::sync::Arc::ptr_eq(&first, &again), "a line that leaves the lexer in code is kept");
    assert_eq!(cache.stats(), (1, 1));
}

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

#[test]
fn a_block_of_code_is_read_as_if_the_cache_was_not_there_whatever_was_shown_by_itself_before() {
    // Lines that open what goes on over lines, lines that close it, and lines that do neither: of every language there is one that each of them means something to.
    let pool = [
        "/* an opening, cache and state 51e3",
        "and its closing */ int z = 0;",
        "// a line note",
        "\"a string that goes on, cache and state 51e4",
        "and it ends\"; let t = 1;",
        "'''",
        "\"\"\"",
        "cat <<EOF",
        "EOF",
        "--[[ a block of Lua",
        "]] local y = 2",
        "=begin",
        "=end",
        "<!-- a note of markup",
        "-->",
        "```rust",
        "```",
        "RUN apt-get update \\",
        "  && apt-get install -y x",
        "$ echo one \\",
        "> two",
        "let plain = 1;",
        "{ \"key\": [1, 2, 3] }",
        "",
    ];
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut roll = |most: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % most as u64) as usize
    };
    for lang in LANGS {
        for _ in 0..200 {
            let lines: Vec<&str> = (0..2 + roll(7)).map(|_| pool[roll(pool.len())]).collect();
            // Some of the lines are shown by themselves first, as a snippet of a surface is.
            for line in &lines {
                if roll(3) == 0 {
                    let _ = cached_spans(lang, line);
                }
            }
            let mut block = Highlighter::new(lang);
            let got: Vec<Vec<Span>> = lines.iter().map(|line| block.line(line)).collect();
            assert_eq!(got, read_through(lang, &lines), "{lang:?}: {lines:?}");
        }
    }
}
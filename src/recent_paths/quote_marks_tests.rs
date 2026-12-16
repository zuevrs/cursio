//! What a quote holds of a word and what it leaves to the shell. Between `'` everything is a letter of the name, a `$` and a backtick too (`posts.$postId.tsx`, the folder `$Recycle.Bin`); between `"` and bare they are
//! expanded, and the word is then no name; a backslash of a Unix shell holds the sign after it. And PowerShell reads a typographic single quote as an apostrophe, so what is typed for a name that has one is that quote
//! twice (`'John\u{2019}\u{2019}s Report.docx'`), which the reading of a line of Windows takes for the one letter of the name that it is.

use super::*;
use crate::testkit::{spelled_as_unix, whole};

/// The places that a line names, run in the folder `/w`, when everything is on the disk; the folder is left out.
fn named_by(line: &str) -> Vec<String> {
    let runs = [Run { at: 1, folder: whole("/w"), line: line.to_string(), exit: Some(0) }];
    let found = recent(&Sources { panes: &[], runs: &runs, home: None }, &|_| true);
    found.iter().map(|path| spelled_as_unix(&path.to_string_lossy())).filter(|path| path != "/w").collect()
}

#[test]
fn a_dollar_or_a_backtick_between_single_quotes_is_a_letter_of_the_name() {
    assert_eq!(named_by("cat 'posts.$postId.tsx' 'a`b.md'"), ["/w/posts.$postId.tsx", "/w/a`b.md"]);
    assert_eq!(named_by("cat 'a$b/c' \"x/y z.md\" 'p q/$r.md'"), ["/w/a$b/c", "/w/x/y z.md", "/w/p q/$r.md"], "a name that has a blank or a sign, beside the ones that have none");
    // The quotes make one word with what stands against them: the `$` of the single quotes is held, and the `$` of the double ones is not.
    assert_eq!(named_by("cat 'a$b'\"c d\".md 'a'\"$b\".md"), ["/w/a$bc d.md"]);
}

#[test]
fn a_dollar_or_a_backtick_that_is_bare_or_between_double_quotes_makes_the_word_no_name() {
    assert!(named_by("cat posts.$postId.tsx \"posts.$postId.tsx\" a`b.md \"a`b.md\" $HOME/x.md \"$HOME/x.md\"").is_empty());
}

#[test]
fn the_marks_that_a_quote_holds_are_still_letters_of_a_name_and_bare_they_are_the_shells() {
    assert_eq!(
        named_by("cat 'a b.md' \"c d.md\" e.md ./f/g.md '(x).md' 'a*b.md' '[id].tsx'"),
        ["/w/a b.md", "/w/c d.md", "/w/e.md", "/w/f/g.md", "/w/(x).md", "/w/a*b.md", "/w/[id].tsx"],
        "the ordinary names, and the ones with a pattern or a bracket that the quotes hold, are as they were"
    );
    assert!(named_by("cat *.md a|b/c ;d/e $(x)/y.md a/[ab] x/{a,b} `date`/z.md >out.md").is_empty(), "bare, each is a mark of the shell");
}

#[cfg(unix)]
#[test]
fn a_backslash_of_a_unix_shell_holds_the_sign_after_it() {
    assert_eq!(named_by(r"cat \$HOME/x.md \*.md 'it'\''s.md' "), ["/w/$HOME/x.md", "/w/*.md", "/w/it's.md"]);
    assert_eq!(named_by(r#"cat "a\$b.md""#), ["/w/a$b.md"], "between `\"` the backslash holds a `$`");
}

/// The reading of a line by a Unix shell is a choice of the reader and no fact of the system, so it is read here whichever system the test runs on.
#[test]
fn the_reading_of_a_unix_shell_holds_the_sign_after_a_backslash_and_leaves_the_expansions_that_nothing_holds() {
    let words = words_marked(r"cat \$HOME/x.md \*.md 'it'\''s.md' ", true);
    assert_eq!(words.iter().map(|word| word.text.as_str()).collect::<Vec<_>>(), ["cat", "$HOME/x.md", "*.md", "it's.md"]);
    for word in &words[1..] {
        assert!(!word.text.contains(word.marks), "{:?} is held and has no mark of the shell in it, and the marks are {:?}", word.text, word.marks);
    }
    let words = words_marked(r#"cat "a\$b.md""#, true);
    assert_eq!(words[1].text, "a$b.md", "between `\"` the backslash holds a `$`");
    assert!(!words[1].text.contains(words[1].marks));
    // What is bare or between `"` and has a `$` or a backtick in it is expanded by the shell: the word is no name.
    let words = words_marked(r#"cat $HOME/x.md "$HOME/x.md" "a`b" a`b"#, true);
    assert_eq!(words.len(), 5);
    for word in &words[1..] {
        assert!(word.text.contains(word.marks), "{:?} has an expansion in it, and the marks are {:?}", word.text, word.marks);
    }
}

#[cfg(windows)]
#[test]
fn on_windows_a_backslash_holds_nothing_and_a_dollar_in_a_name_is_held_by_single_quotes() {
    assert!(named_by(r#"cat \$HOME/x.md "a\$b.md""#).is_empty(), "the backslash holds nothing: the `$` is a variable");
    assert_eq!(named_by(r"cat 'C:\a\$Recycle.Bin\x.md' C:\a\b.md"), ["/a/$Recycle.Bin/x.md", "/a/b.md"]);
}

#[test]
fn two_of_one_typographic_single_quote_between_single_quotes_are_one_letter_where_a_shell_of_windows_reads_them() {
    let (left, right, low, high) = ('\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}');
    // PowerShell reads each of them as `'`, and what is typed for a name that has one is that quote twice: between the quotes of the line each letter of the name is there twice.
    for (between, name) in [
        (format!("John{right}{right}s Report"), format!("John{right}s Report")),
        (format!("{left}{left}a{right}{right}"), format!("{left}a{right}")),
        (format!("low{low}{low}high{high}{high}"), format!("low{low}high{high}")),
        (format!("a{right}{right}{right}{right}b"), format!("a{right}{right}b")),
        (format!("a{left}{right}b"), format!("a{left}{right}b")),
    ] {
        let line = format!("vim '{between}'");
        assert_eq!(words_as(&line, false), ["vim", &name], "a shell of Windows: {line}");
        assert_eq!(words_as(&line, true), ["vim", &between], "a Unix shell has no such quote: each is a letter, as many as were typed");
    }
    // Where they are not between single quotes they are what they are, and an apostrophe of the keyboard is as it was.
    assert_eq!(words_as(&format!("vim John{right}{right}s \"John{right}{right}s\""), false), ["vim".to_string(), format!("John{right}{right}s"), format!("John{right}{right}s")]);
    assert_eq!(words_as("vim 'a''b' ''", false), ["vim", "a'b", ""], "the apostrophe is as it was");
    assert_eq!(words_as("vim 'a''b' ''", true), ["vim", "ab", ""], "and a Unix shell joins");
}

#[cfg(windows)]
#[test]
fn a_name_with_a_typographic_apostrophe_is_listed_from_the_line_that_was_typed_for_it() {
    let (left, right) = ('\u{2018}', '\u{2019}');
    let line = format!(r"vim 'C:\Docs\John{right}{right}s Report.docx' 'C:\Docs\{left}{left}x{right}{right}.md' C:\Docs\plain.md");
    assert_eq!(named_by(&line), [format!("/Docs/John{right}s Report.docx"), format!("/Docs/{left}x{right}.md"), "/Docs/plain.md".to_string()]);
}

//! The words of a chat's own command are read as a shell reads them (b4837): a program that is quoted because its path has a blank is one word with its path whole. A backslash inside double
//! quotes was always taken for an escape, so the path of a Windows program (`"C:\Program Files\Tool\tool.exe"`, the way `catalogue::shell_word_on` writes it) lost every backslash and the agent was asked
//! for a program that is not there. A shell takes a backslash for an escape inside double quotes before `"`, `\`, `$` and a backtick only.

use super::*;

#[test]
fn a_program_in_double_quotes_keeps_its_backslashes_and_its_blanks() {
    let line = r#""$CURSIO_BIN" acp --name "Tool" -- "C:\Program Files\Tool\tool.exe" --acp --model "fast one""#;
    let asker = asker_of("Tool", line).expect("a chat that is read");
    assert_eq!(asker.argv, [r"C:\Program Files\Tool\tool.exe", "--acp", "--model", "fast one"]);
}

#[test]
fn a_backslash_is_an_escape_where_a_shell_reads_one_and_a_letter_where_it_does_not() {
    let words = words_of(r#"tool "a\"b" "c\\d" "e\$f" "g\h" 'i\j' k\ l"#).expect("every quote is shut");
    assert_eq!(words, ["tool", r#"a"b"#, r"c\d", "e$f", r"g\h", r"i\j", "k l"]);
}

#[test]
fn a_line_that_a_shell_would_do_more_with_is_still_none() {
    assert_eq!(words_of(r#"tool "$HOME""#), None);
    assert_eq!(words_of(r#"tool "unshut"#), None);
}

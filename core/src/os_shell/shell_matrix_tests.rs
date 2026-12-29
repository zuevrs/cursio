//! One table for the shells that a pane of a Windows can have (`cmd`, Windows PowerShell, PowerShell 7 and a Git Bash): how a word is typed for each of them when it is plain, has a space or Russian letters in it,
//! ends in a `\`, has an apostrophe, a `%` or a `&` in it, is empty, or has no spelling at all, and the line that `start_line_in` makes of a prompt. Where the shells differ the table says how: `cmd` has the `"` only
//! and no spelling of a `"`; PowerShell writes a `'` twice and quotes a word that begins with `-`; a POSIX shell writes a `'` as `'\''` and keeps a `\` that ends a word outside the quotes. A shell is told by its
//! file, as a pane tells it (`form_of`), and every row is tried on every system.

use super::*;
use std::path::Path;

const CMD: &str = r"C:\Windows\System32\cmd.exe";
const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

/// A word, and how `cmd`, PowerShell and a Git Bash are typed it (none where the shell has no spelling of it).
type Row = (&'static str, Option<&'static str>, Option<&'static str>, Option<&'static str>);

const WORDS: &[Row] = &[
    // Plain, and a word that begins with `-`, which PowerShell reads as the name of an option unless it is in quotes.
    ("agent", Some("agent"), Some("agent"), Some("agent")),
    ("-x", Some("-x"), Some("'-x'"), Some("-x")),
    // A space, alone and with Russian letters in the folder of a person: the path is one word in the quotes that the shell has.
    (
        r"C:\Program Files\Cursio\cursio.exe",
        Some(r#""C:\Program Files\Cursio\cursio.exe""#),
        Some(r"'C:\Program Files\Cursio\cursio.exe'"),
        Some(r"'C:\Program Files\Cursio\cursio.exe'"),
    ),
    (
        r"C:\Users\Иван Петров\AppData\Local\Cursio\cursio.exe",
        Some(r#""C:\Users\Иван Петров\AppData\Local\Cursio\cursio.exe""#),
        Some(r"'C:\Users\Иван Петров\AppData\Local\Cursio\cursio.exe'"),
        Some(r"'C:\Users\Иван Петров\AppData\Local\Cursio\cursio.exe'"),
    ),
    // Russian letters are no plain word in any of them.
    ("Привет", Some(r#""Привет""#), Some("'Привет'"), Some("'Привет'")),
    // A `\` at the end of a word. `cmd` writes it twice (the program that is started reads `\"` as a quote); PowerShell quotes the word, since a bare word that ends in `\` goes on in the next line; a POSIX
    // shell writes it outside the quotes (fish reads `\'` as a quote). A path with no space and no letter but ASCII is bare in `cmd` only.
    (
        r"C:\Users\Иван\Мои проекты\",
        Some(r#""C:\Users\Иван\Мои проекты\\""#),
        Some(r"'C:\Users\Иван\Мои проекты\'"),
        Some(r"'C:\Users\Иван\Мои проекты'\\''"),
    ),
    (r"C:\proj\", Some(r"C:\proj\"), Some(r"'C:\proj\'"), Some(r"'C:\proj'\\''")),
    // An apostrophe: `cmd` has no single quote, PowerShell writes it twice, a POSIX shell writes `'\''`.
    (
        r"C:\Users\O'Brien\agent.cmd",
        Some(r#""C:\Users\O'Brien\agent.cmd""#),
        Some(r"'C:\Users\O''Brien\agent.cmd'"),
        Some(r"'C:\Users\O'\''Brien\agent.cmd'"),
    ),
    // An empty word is two quotes in each. A `%` is plain to a POSIX shell only (`cmd` reads `%NAME%` even between quotes, which no spelling stops), and a `&` is in quotes in all of them.
    ("", Some(r#""""#), Some("''"), Some("''")),
    ("100%", Some(r#""100%""#), Some("'100%'"), Some("100%")),
    ("R & D", Some(r#""R & D""#), Some("'R & D'"), Some("'R & D'")),
    // A `"` has no spelling in `cmd`, and a line break has none in any shell: the line editor of a shell reads it as a key.
    (r#"say "hi""#, None, Some(r#"'say "hi"'"#), Some(r#"'say "hi"'"#)),
    ("a\nb", None, None, None),
];

#[test]
fn one_word_is_typed_in_the_four_shells_of_a_windows_as_each_of_them_reads_it() {
    for (word, cmd, powershell, git_bash) in WORDS {
        for (shell, wanted) in [(CMD, cmd), (WINDOWS_POWERSHELL, powershell), (PWSH, powershell), (GIT_BASH, git_bash)] {
            assert_eq!(form_of(Path::new(shell)).quote(word).as_deref(), *wanted, "{word:?} in {shell}");
        }
    }
}

/// A prompt, and the line that `start_line_in` makes of `codex` and it for `cmd`, PowerShell and a POSIX shell (none where the shell has no spelling of the prompt).
type Line = (&'static str, Option<&'static str>, Option<&'static str>, Option<&'static str>);

const LINES: &[Line] = &[
    ("fix the build", Some("codex \"fix the build\"\n"), Some("codex 'fix the build'\n"), Some("codex 'fix the build'\n")),
    ("  fix the build  ", Some("codex \"fix the build\"\n"), Some("codex 'fix the build'\n"), Some("codex 'fix the build'\n")),
    ("Привет мир", Some("codex \"Привет мир\"\n"), Some("codex 'Привет мир'\n"), Some("codex 'Привет мир'\n")),
    (r"C:\Мои проекты\", Some("codex \"C:\\Мои проекты\\\\\"\n"), Some("codex 'C:\\Мои проекты\\'\n"), Some("codex 'C:\\Мои проекты'\\\\''\n")),
    // No prompt is no word: an empty prompt, and one of white space alone, make the line of the program itself.
    ("", Some("codex\n"), Some("codex\n"), Some("codex\n")),
    ("   ", Some("codex\n"), Some("codex\n"), Some("codex\n")),
    (r#"say "hi""#, None, Some("codex 'say \"hi\"'\n"), Some("codex 'say \"hi\"'\n")),
    // A line break has no spelling in `cmd` and PowerShell, and a POSIX shell is typed it as it always was: in `'`, with the line break kept.
    ("a\nb", None, None, Some("codex 'a\nb'\n")),
];

#[test]
fn a_prompt_is_the_one_word_after_the_program_in_each_dialect_and_an_empty_one_is_no_word() {
    for (prompt, cmd, powershell, posix) in LINES {
        for (dialect, wanted) in [(Dialect::Cmd, cmd), (Dialect::PowerShell, powershell), (Dialect::Posix, posix)] {
            assert_eq!(start_line_in(dialect, "codex", Some(*prompt)).as_deref(), *wanted, "{prompt:?}: {dialect:?}");
        }
    }
    for dialect in [Dialect::Cmd, Dialect::PowerShell, Dialect::Posix] {
        assert_eq!(start_line_in(dialect, "codex", None).as_deref(), Some("codex\n"), "{dialect:?}");
    }
}

#[test]
fn windows_powershell_hands_a_program_the_word_whole_unless_it_is_empty_has_a_quote_or_ends_in_a_backslash_after_a_space() {
    // Windows PowerShell writes the command line of the program itself, with a word in `"` where it has a space: an empty word is left out, a `"` of the word is read as a quote by the program, and a `\` that
    // ends a word with a space in it escapes the quote that closes it (`C:\Мои проекты\` arrives as `C:\Мои проекты"`). PowerShell 7.3 and later write all of them right, so a line is refused for the first only.
    for kept in ["Привет мир", "агент", r"C:\proj\", r"C:\Мои проекты", "100%", "R & D"] {
        assert!(PowerShell::windows_powershell_keeps(kept), "{kept:?}");
    }
    for changed in ["", r"C:\Мои проекты\", r"C:\My Dir\", r#"say "hi""#, "a \" b"] {
        assert!(!PowerShell::windows_powershell_keeps(changed), "{changed:?}");
    }
}

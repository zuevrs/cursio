//! The words of `cursio run` for a pane of PowerShell and for a pane of `cmd` (Windows) at their edges: a separator at the end of a word (one, or several, of either kind), a root, a
//! network share, a space, a letter that a quote is made of, a dash at the front, a mark of punctuation. How each is spelt, which are refused, and that the line comes back out as the same
//! words in the same number. What a word is spelt as for PowerShell is `os_shell::PowerShell::quote` (`run_verb_powershell_tests.rs` has the table of the common words and `os_shell::quote_tests`
//! the one of every odd name); this file is about the edges of it, and about what `run_verb` adds: the words that have no spelling, and the line that the words make.
//!
//! No shell is started. The line is read back by a few lines of the test that say how PowerShell reads a bare word and a word in single quotes, and how the C runtime of a Windows program splits
//! a command line, so every test runs on every system. No session server, no pane and no agent.

use super::*;
use crate::testkit::small::strings as said;

fn marks() -> Marks {
    Marks::new("c0ffee1")
}

/// The marks that PowerShell reads as a single quote: in a word in single quotes, two of them together are one of them.
const SINGLE_QUOTES: [char; 5] = ['\'', '\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'];

/// The words of a line as PowerShell reads it when `cursio run` has typed it: bare words of the letters of a path, and words in single quotes, with the call operator in front of a program that
/// is quoted. None for anything else (a `;`, a `$`, a `"`, a quote that is not closed, a word that goes on after its closing quote): it is not a line of words.
fn powershell_words(line: &str) -> Option<Vec<String>> {
    let mut chars = line.strip_prefix("& ").unwrap_or(line).chars().peekable();
    let mut words = Vec::new();
    loop {
        while chars.next_if_eq(&' ').is_some() {}
        let Some(first) = chars.next() else { return Some(words) };
        let mut word = String::new();
        if SINGLE_QUOTES.contains(&first) {
            loop {
                let ch = chars.next()?;
                if !SINGLE_QUOTES.contains(&ch) {
                    word.push(ch);
                } else if let Some(second) = chars.next_if(|next| SINGLE_QUOTES.contains(next)) {
                    word.push(second);
                } else {
                    break;
                }
            }
        } else {
            word.push(first);
            while let Some(ch) = chars.next_if(|ch| *ch != ' ') {
                word.push(ch);
            }
            if !word.chars().all(|ch| ch.is_ascii_alphanumeric() || "\\/._:-".contains(ch)) {
                return None;
            }
        }
        if chars.peek().is_some_and(|next| *next != ' ') {
            return None;
        }
        words.push(word);
    }
}

/// The words of a command line as the C runtime of a Windows program splits it (and `CommandLineToArgvW`): a space or a tab outside quotes ends a word; `2n` backslashes and a `"` are `n` backslashes and a
/// quote that opens or closes; `2n + 1` of them and a `"` are `n` backslashes and a `"` of the word; backslashes with no `"` after them are as they stand; and `""` inside quotes is one `"` of the word and the
/// quote stays open. It is how a program that `cmd` starts is given the words that `cmd_command_line` made.
fn program_words(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let (mut words, mut word) = (Vec::new(), String::new());
    let (mut at, mut inside, mut started) = (0, false, false);
    while at < chars.len() {
        match chars[at] {
            '\\' => {
                let run = chars[at..].iter().take_while(|ch| **ch == '\\').count();
                at += run;
                started = true;
                let before_quote = chars.get(at) == Some(&'"');
                word.push_str(&"\\".repeat(if before_quote { run / 2 } else { run }));
                if before_quote && run % 2 == 1 {
                    word.push('"');
                    at += 1;
                }
            }
            '"' if inside && chars.get(at + 1) == Some(&'"') => {
                word.push('"');
                started = true;
                at += 2;
            }
            '"' => {
                inside = !inside;
                started = true;
                at += 1;
            }
            ' ' | '\t' if !inside => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
                at += 1;
            }
            other => {
                word.push(other);
                started = true;
                at += 1;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// Whether `powershell_quoted` has no spelling for the word, as the words of that function say: empty, a `"` in it, a space in it with a `\` at its end (the two PowerShells hand it over in two
/// ways), or a control character (the console would read it as a key).
fn has_no_spelling(word: &str) -> bool {
    word.is_empty() || word.contains('"') || (word.ends_with('\\') && word.contains(char::is_whitespace)) || word.chars().any(|ch| ch.is_ascii_control())
}

/// The command that stands in the line that is typed for it: what is between the first mark and the code of the pane.
fn command_in(typed: &str) -> &str {
    let before = format!("Write-Output {}; ", Marks::sum(&marks().begin));
    let after = format!("; {POWERSHELL_CODE}; Write-Output ''; Write-Output {}; exit $code\r", Marks::sum(&marks().end));
    typed.strip_prefix(before.as_str()).and_then(|rest| rest.strip_suffix(after.as_str())).expect("the line that is typed has its frame round the command")
}

/// A command of `word` and others, in each place that it can stand: the program, between two words, and the last.
fn commands_with(word: &str) -> [Vec<String>; 3] {
    [said(&[word, "tail"]), said(&["echo", word, "tail"]), said(&["echo", word])]
}

/// Words of the kinds that this file is about, in one list: each is tried alone and in each place of a command.
const WORDS: &[&str] = &[
    // A separator at the end, one or more, of either kind; and the same words without it.
    r"C:\dir\", r"C:\dir\\", r"C:\dir\\\", r"C:\dir", r"C:\dir\x.exe", "C:/dir/", "C:/dir//", r"C:\dir/", r"C:/dir\", r"dir\", r".\", r"..\", "./", "../", r"\", r"\\", "/", "//", ".", "..",
    // A root and a network share.
    r"C:\", "C:", "C:/", r"\\server\share", r"\\server\share\", r"\\server\share\dir\", "//server/share/", r"\\?\C:\dir\", r"\\?\UNC\server\share\", r"\\.\pipe\name", r"\\.\pipe\name\",
    // A space in the word, with a separator at its end and without.
    "a b", "a b/", "a b\\ ", r"C:\My Dir", r"C:\My Dir\x", "C:/My Dir/", r"\\server\my share", r"C:\My Dir\", r"C:\My Dir\\", r"\\server\my share\", r"a b\", "a\u{a0}b\\", "a\u{3000}b\\", "a\tb\\", " lead",
    // Letters that a quote is made of, and letters of other scripts that it is not made of.
    "it's", "'", "''", "'a'", "\u{2018}", "\u{2019}", "\u{201a}", "\u{201b}", "\u{2018}x\u{2019}", "a'b\u{2019}c", "\u{201c}hi\u{201d}", "\u{201e}", "\u{2039}x\u{203a}", "say \"hi\"", "\"", "a\"b",
    "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}", "\u{65e5}\u{672c}\u{8a9e}", "e\u{301}", "\u{1f600}", "\u{202e}rtl", "C:\\Users\\\u{418}\u{432}\u{430}\u{43d}\\", "C:\\Users\\\u{418}\u{432}\u{430}\u{43d} \u{41f}\\",
    // Punctuation, and a dash at the front and inside.
    "&", "|", ";", ",", "(", ")", "{", "}", "[", "]", "<", ">", "$", "$HOME", "@", "@x", "#", "#c", "`", "a`b", "~", "~/x", "!", "=", "+", "*", "?", "%", "100%", "^", "a&b", "a;b", "a,b", "a|b",
    "-", "--", "-x", "-1", "--flag=1", "-Dfoo.bar", "--%", "a-b", "a-", "x--y", "./-x", r"C:\dir\-x",
    // Plain words.
    "cmd", "/c", "echo", "10mb", "x", "a.b_c-d:e/f\\g",
    // What no spelling is made of: nothing, a line break, a tab, an escape, a delete.
    "", "a\nb", "a\tb", "a\rb", "\u{1b}[31m", "\u{7f}",
];

// ---- a separator at the end, a root, a share -------------------------------------------------------------------------------------------------

#[test]
fn a_word_that_ends_in_a_backslash_is_in_quotes_for_powershell_and_the_same_word_without_it_is_as_it_was() {
    for (word, quoted) in [
        // A `\` at the end, one or more of them, after a drive, a folder or a dot: the word is in quotes, and the quotes keep each of the backslashes.
        (r"C:\dir\", r"'C:\dir\'"),
        (r"C:\dir\\", r"'C:\dir\\'"),
        (r"C:\dir\\\", r"'C:\dir\\\'"),
        (r"dir\", r"'dir\'"),
        (r".\", r"'.\'"),
        (r"..\", r"'..\'"),
        (r"\", r"'\'"),
        (r"\\", r"'\\'"),
        (r"C:/dir\", r"'C:/dir\'"),
        // The same words with no `\` at the end are bare, as they were.
        (r"C:\dir", r"C:\dir"),
        (r"C:\dir\x.exe", r"C:\dir\x.exe"),
        (r".\x.exe", r".\x.exe"),
        (r"C:\dir/", r"C:\dir/"),
        // A `/` at the end is no trouble to a reader that takes a `\` for an escape, and PowerShell reads `C:/dir/` as the path that it is.
        ("C:/dir/", "C:/dir/"),
        ("C:/dir//", "C:/dir//"),
        ("./", "./"),
        ("../", "../"),
        ("/", "/"),
        ("//", "//"),
    ] {
        assert_eq!(powershell_quoted(word), Ok(quoted.to_string()), "{word:?}");
        assert_eq!(powershell_words(quoted), Some(said(&[word])), "{quoted}: what the program is given is the word");
    }
    // In a command, as the program and as an argument, the quotes end where the word ends.
    assert_eq!(powershell_command_line(&said(&["dir", r"C:\dir\", r"C:\dir\\", "x"])), Ok(r"dir 'C:\dir\' 'C:\dir\\' x".to_string()));
    assert_eq!(powershell_command_line(&said(&[r"C:\tools\", "x"])), Ok(r"& 'C:\tools\' x".to_string()));
    // The closing quote stands before the `;` that ends the command, so that nothing after the word is part of it.
    let command = powershell_command_line(&said(&["dir", r"C:\dir\"])).expect("words that have a spelling");
    let typed = typed_for_powershell(&command, &marks()).expect("a line that can be typed");
    assert!(typed.contains(r"; dir 'C:\dir\'; $code = "), "{typed}");
    // One word is the line itself, as a person wrote it: its `\` is theirs and it is typed as it is.
    assert_eq!(powershell_command_line(&said(&[r"dir C:\dir\"])), Ok(r"dir C:\dir\".to_string()));
}

#[test]
fn a_root_and_a_network_share_are_one_word_that_is_in_quotes_where_it_ends_in_a_backslash() {
    for (word, quoted) in [
        (r"C:\", r"'C:\'"),
        (r"d:\", r"'d:\'"),
        ("C:", "C:"),
        ("C:/", "C:/"),
        (r"\\server\share", r"\\server\share"),
        (r"\\server\share\", r"'\\server\share\'"),
        (r"\\server\share\dir\", r"'\\server\share\dir\'"),
        (r"\\server\share\dir\file.txt", r"\\server\share\dir\file.txt"),
        ("//server/share/", "//server/share/"),
        // A word with a `?` in it is no bare word, so a long path is in quotes with or without a `\` at its end; a `.` is a letter of a bare word.
        (r"\\?\C:\dir", r"'\\?\C:\dir'"),
        (r"\\?\C:\dir\", r"'\\?\C:\dir\'"),
        (r"\\?\UNC\server\share\", r"'\\?\UNC\server\share\'"),
        (r"\\.\pipe\name", r"\\.\pipe\name"),
        (r"\\.\pipe\name\", r"'\\.\pipe\name\'"),
        // A share with a space in it is in quotes as a folder with a space is; it has a spelling as long as no `\` is at its end.
        (r"\\server\my share", r"'\\server\my share'"),
        ("//server/my share/", "'//server/my share/'"),
    ] {
        assert_eq!(powershell_quoted(word), Ok(quoted.to_string()), "{word:?}");
        assert_eq!(powershell_words(quoted), Some(said(&[word])), "{quoted}");
        // Each is one word of the command and the line has as many words as it was given.
        let command = powershell_command_line(&said(&["echo", word, "tail"])).expect("words that have a spelling");
        assert_eq!(powershell_words(&command).map(|words| words.len()), Some(3), "{command}");
    }
    // Spelt for `cmd`, a root and a share are bare (a `\` at the end of a word with no space is a letter of it to `cmd` and to the program), and a space puts them in `"` with the `\` at the end written twice.
    for (word, quoted) in [
        (r"C:\", r"C:\"),
        (r"\\server\share\", r"\\server\share\"),
        (r"\\server\share\dir\", r"\\server\share\dir\"),
        (r"\\server\my share", r#""\\server\my share""#),
        (r"\\server\my share\", r#""\\server\my share\\""#),
    ] {
        assert_eq!(cmd_quoted(word), quoted, "{word:?}");
        assert_eq!(program_words(quoted), said(&[word]), "{quoted}");
    }
}

#[test]
fn a_word_for_cmd_that_ends_in_a_separator_keeps_each_backslash_of_it_and_the_program_reads_it_whole() {
    for (word, quoted) in [
        // No space in the word: bare, whatever it ends with.
        (r"C:\dir\", r"C:\dir\"),
        (r"C:\dir\\", r"C:\dir\\"),
        ("C:/dir/", "C:/dir/"),
        // A space in it: in `"`, and the `\` at the end, one or more, is written twice (it would escape the closing quote); a `/` is a letter.
        (r"C:\My Dir\", r#""C:\My Dir\\""#),
        (r"C:\My Dir\\", r#""C:\My Dir\\\\""#),
        (r"C:\My Dir\\\", r#""C:\My Dir\\\\\\""#),
        ("C:/My Dir/", r#""C:/My Dir/""#),
        (r"C:\My Dir", r#""C:\My Dir""#),
        // A `\` before a space or a letter inside quotes is as it stands, and only the ones before a `"` or before the end are written twice.
        ("a b\\ ", "\"a b\\ \""),
        (r"C:\My Dir\x", r#""C:\My Dir\x""#),
        (r#"a b\""#, r#""a b\\""""#),
    ] {
        assert_eq!(cmd_quoted(word), quoted, "{word:?}");
        assert_eq!(program_words(quoted), said(&[word]), "{quoted}: the program is given the word");
    }
    // A line of several words has each of them, the last one with its `\` too.
    let words = said(&["dir", r"C:\dir\", r"C:\My Dir\"]);
    assert_eq!(cmd_command_line(&words), r#"dir C:\dir\ "C:\My Dir\\""#);
    assert_eq!(program_words(&cmd_command_line(&words)), words);
    // One word is the line itself.
    assert_eq!(cmd_command_line(&said(&[r"dir C:\dir\"])), r"dir C:\dir\");
}

// ---- spaces and the words that have no spelling ----------------------------------------------------------------------------------------------

#[test]
fn a_word_with_a_space_that_ends_in_a_backslash_is_refused_wherever_it_stands_and_a_slash_at_its_end_is_not() {
    // The two PowerShells hand such a word over in two ways: Windows PowerShell puts it in `"` and the program reads the `\` at its end as the escape of the closing quote (`C:\My Dir\` arrives as
    // `C:\My Dir"`), PowerShell 7.3 and later write it twice. No spelling is read as the word by both, so no line is typed.
    for word in [r"C:\My Dir\", r"C:\My Dir\\", r"\\server\my share\", r"a b\", "a\u{a0}b\\", "a\u{3000}b\\", "a\tb\\", "C:\\Users\\\u{418}\u{432}\u{430}\u{43d} \u{41f}\\"] {
        assert!(powershell_quoted(word).is_err(), "{word:?}");
        for words in commands_with(word) {
            let Err(message) = powershell_command_line(&words) else { panic!("{words:?} was spelt") };
            assert!(message.contains("PowerShell") && message.contains("one word"), "{words:?}: {message}");
        }
    }
    // A refused word anywhere stops the whole line.
    assert!(powershell_command_line(&said(&["echo", "fine", r"C:\My Dir\", "after"])).is_err());
    // The same words with a space and no `\` at the end are read alike by both, and so are a `/` at the end and a space after the `\`.
    for (word, quoted) in [
        (r"C:\My Dir", r"'C:\My Dir'"),
        (r"C:\My Dir\x", r"'C:\My Dir\x'"),
        ("C:/My Dir/", "'C:/My Dir/'"),
        (r"\\server\my share", r"'\\server\my share'"),
        ("a b/", "'a b/'"),
        ("a b\\ ", "'a b\\ '"),
    ] {
        assert_eq!(powershell_quoted(word), Ok(quoted.to_string()), "{word:?}");
    }
    // A person's own line is theirs, with a space and a `\` at its end too.
    assert_eq!(powershell_command_line(&said(&[r"dir 'C:\My Dir\'"])), Ok(r"dir 'C:\My Dir\'".to_string()));
}

// ---- the letters that a quote is made of -----------------------------------------------------------------------------------------------------

#[test]
fn each_mark_that_powershell_reads_as_a_single_quote_is_written_twice_and_no_other_letter_is() {
    for (word, quoted) in [
        ("it's", "'it''s'"),
        ("'", "''''"),
        ("''", "''''''"),
        ("'a'", "'''a'''"),
        // The four typographic ones that PowerShell reads as a `'`: a name with an apostrophe from a word processor would end the word early otherwise.
        ("\u{2018}", "'\u{2018}\u{2018}'"),
        ("\u{2019}", "'\u{2019}\u{2019}'"),
        ("\u{201a}", "'\u{201a}\u{201a}'"),
        ("\u{201b}", "'\u{201b}\u{201b}'"),
        ("\u{2018}x\u{2019}", "'\u{2018}\u{2018}x\u{2019}\u{2019}'"),
        ("a'b\u{2019}c", "'a''b\u{2019}\u{2019}c'"),
        ("C:\\Users\\O\u{2019}Neil\\", "'C:\\Users\\O\u{2019}\u{2019}Neil\\'"),
        // A letter that only looks like one is none to PowerShell, and its word is in quotes and nothing more: the double quotes of a typesetter, the quotes of French, the angle quotes.
        ("\u{201c}hi\u{201d}", "'\u{201c}hi\u{201d}'"),
        ("\u{201e}", "'\u{201e}'"),
        ("\u{ab}x\u{bb}", "'\u{ab}x\u{bb}'"),
        ("\u{2039}x\u{203a}", "'\u{2039}x\u{203a}'"),
        // Letters of other scripts, an accent apart from its letter, an emoji and a family of them are in quotes whole.
        ("\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}", "'\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}'"),
        ("C:\\Users\\\u{418}\u{432}\u{430}\u{43d}\\", "'C:\\Users\\\u{418}\u{432}\u{430}\u{43d}\\'"),
        ("\u{65e5}\u{672c}\u{8a9e}", "'\u{65e5}\u{672c}\u{8a9e}'"),
        ("e\u{301}", "'e\u{301}'"),
        ("\u{1f600}", "'\u{1f600}'"),
        ("\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "'\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}'"),
        ("\u{202e}rtl", "'\u{202e}rtl'"),
    ] {
        assert_eq!(powershell_quoted(word), Ok(quoted.to_string()), "{word:?}");
        assert_eq!(powershell_words(quoted), Some(said(&[word])), "{quoted}");
    }
    // In a command, each word is doubled on its own.
    assert_eq!(
        powershell_command_line(&said(&["echo", "it\u{2019}s", "\u{2018}x\u{2018}", "plain"])),
        Ok("echo 'it\u{2019}\u{2019}s' '\u{2018}\u{2018}x\u{2018}\u{2018}' plain".to_string())
    );
}

// ---- punctuation and a dash at the front -----------------------------------------------------------------------------------------------------

#[test]
fn a_dash_at_the_front_and_a_mark_of_punctuation_put_a_word_in_quotes_and_a_dash_inside_a_word_does_not() {
    for (word, quoted) in [
        ("-", "'-'"),
        ("--", "'--'"),
        ("-x", "'-x'"),
        ("-1", "'-1'"),
        ("--flag=1", "'--flag=1'"),
        ("-Dfoo.bar", "'-Dfoo.bar'"),
        ("--%", "'--%'"),
        (r"-C:\x\", r"'-C:\x\'"),
        // A dash that is not the first letter is a letter like another.
        ("a-b", "a-b"),
        ("a-", "a-"),
        ("x--y", "x--y"),
        ("./-x", "./-x"),
        (r"C:\dir\-x", r"C:\dir\-x"),
        // The marks that a path is made of are bare, inside a word.
        ("a.b_c-d:e/f\\g", "a.b_c-d:e/f\\g"),
        ("10mb", "10mb"),
    ] {
        assert_eq!(powershell_quoted(word), Ok(quoted.to_string()), "{word:?}");
        assert_eq!(powershell_words(quoted), Some(said(&[word])), "{quoted}");
    }
    // Every other mark of punctuation, alone, in front of a letter, behind one and between two, is in quotes as it stands: each is a letter of the word, and it reaches the program as one.
    for mark in ['&', '|', ';', ',', '(', ')', '{', '}', '[', ']', '<', '>', '$', '@', '#', '`', '~', '!', '=', '+', '*', '?', '%', '^'] {
        let m = mark.to_string();
        for word in [m.clone(), format!("{m}a"), format!("a{m}"), format!("a{m}b"), format!("{m}{m}")] {
            let quoted = powershell_quoted(&word).expect("a word that has a spelling");
            assert_eq!(quoted, format!("'{word}'"), "{word:?}");
            assert_eq!(powershell_words(&quoted), Some(vec![word]), "{quoted}");
        }
    }
    // `cmd` has its own rules for the same words: a dash is a letter of a bare word to it, and what it reads as more than a letter (`=`, `&`, `%`) puts the word in `"`. Each of them still reads back as the word.
    for (word, quoted) in [
        ("-x", "-x"),
        ("--", "--"),
        ("-", "-"),
        ("--flag=1", r#""--flag=1""#),
        ("-Dfoo.bar", "-Dfoo.bar"),
        ("a&b", r#""a&b""#),
        ("100%", r#""100%""#),
        ("a;b", r#""a;b""#),
    ] {
        assert_eq!(cmd_quoted(word), quoted, "{word:?}");
        assert_eq!(program_words(quoted), said(&[word]), "{quoted}");
    }
}

// ---- the line keeps the words --------------------------------------------------------------------------------------------------------------

#[test]
fn every_word_of_a_command_comes_back_out_of_its_line_as_the_same_word_for_powershell_and_for_cmd() {
    for &word in WORDS {
        for words in commands_with(word) {
            // PowerShell: the line has the words that were given, as many and as they were, or the word has no spelling and no line is made.
            match powershell_command_line(&words) {
                Ok(line) => {
                    assert!(!has_no_spelling(word), "{word:?} was spelt: {line}");
                    assert_eq!(powershell_words(&line), Some(words.clone()), "{line}");
                    // The frame that is typed round the command adds no word and takes none.
                    let typed = typed_for_powershell(&line, &marks()).expect("a line that can be typed");
                    assert_eq!(command_in(&typed), line);
                    assert!(typed.ends_with('\r') && typed.matches('\r').count() == 1 && !typed.contains('\n'), "one line that ends with Return: {typed:?}");
                }
                Err(message) => {
                    assert!(has_no_spelling(word), "{word:?} was refused: {message}");
                    assert!(message.contains("PowerShell"), "{word:?}: {message}");
                }
            }
            // `cmd`: every word has a spelling and the program is given the same words; a control character is refused where the line is typed, for the console would read it as a key.
            let line = cmd_command_line(&words);
            assert_eq!(program_words(&line), words, "{line}");
            assert_eq!(typed_for_cmd(&line, &marks()).is_err(), word.chars().any(|ch| ch.is_ascii_control()), "{line:?}");
        }
    }
}

#[test]
fn a_shim_of_npm_is_given_the_words_that_the_run_was_given_and_the_ones_that_end_in_a_backslash_keep_it() {
    // `found` says that `shim` is a `.cmd`, as `agents::find` does for a program that npm left: no file is needed, only what the lookup says.
    let found = |name: &str| (name == "shim").then(|| PathBuf::from("shim.cmd"));
    let words = ["shim", r"C:\Program Files\x\", r"C:\dir\", r"\\server\share\", "one two", "it's", "a&b", "100%", "-x"];
    let typed = shim_line(Dialect::PowerShell, &said(&words), &marks(), &found, &|_: &str| false).expect("a shim is spelt for PowerShell").expect("a line that can be typed");
    // The whole of what the program is handed is one word of the line of PowerShell, which `cmd` reads, and the program that it starts is given the words.
    let one = powershell_words(command_in(&typed).strip_prefix("cmd /d /s /c ").expect("the shim goes through cmd")).expect("the line is words");
    assert_eq!(one.len(), 1, "{one:?}");
    assert_eq!(program_words(&one[0]), said(&words), "{}", one[0]);
    // A word that ends in a `\` and has no space is bare to `cmd`, and one that has a space has it written twice.
    assert!(one[0].contains(r#" "C:\Program Files\x\\" C:\dir\ \\server\share\ "#), "{}", one[0]);
}

// ---- the cap on helpers ---------------------------------------------------------------------------------------------------------------------

#[test]
fn the_cap_on_helpers_reads_a_flag_that_comes_after_a_word_that_ends_in_a_backslash() {
    // A `\` that stands bare before a space takes the space with it to a reader that takes `\` for an escape, and the flag after it would be a part of that word and no flag. The quotes round the
    // word end it where it ends, so the cap reads the line on a Mac and on a Windows alike.
    let words = said(&["claude", r"C:\work\", "--dangerously-skip-permissions"]);
    let command = powershell_command_line(&words).expect("words that have a spelling");
    assert_eq!(command, r"claude 'C:\work\' '--dangerously-skip-permissions'");
    let typed = typed_for_powershell(&command, &marks()).expect("a line that can be typed");
    let asked = power::asked_by_all([typed.as_str()]);
    assert_eq!(asked, power::asked_by_all([crate::agents::command_line(&words).as_str()]));
    assert_ne!(asked, power::asked_by_all(["claude"]), "the flag is read");
    // The same command with no flag asks for what the same line of `sh` asks for.
    let words = said(&["claude", r"C:\work\"]);
    let plain = typed_for_powershell(&powershell_command_line(&words).expect("words that have a spelling"), &marks()).expect("a line that can be typed");
    assert_eq!(power::asked_by_all([plain.as_str()]), power::asked_by_all([crate::agents::command_line(&words).as_str()]));
}

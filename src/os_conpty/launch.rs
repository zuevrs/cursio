//! The line that a start gives to Windows, and the starts that are refused for it.
//!
//! `CreateProcessW` takes the program and all its words as ONE string, and a program cuts it into words by the rules of the C runtime (`command_line` writes each word so that those rules read it
//! back). A batch file (`.cmd` and `.bat`; npm leaves the programs that it installs as `.cmd` files) is no program: Windows starts `cmd` for it with the same line, and `cmd` reads the line first, by
//! rules of its own. For `cmd` a backslash is no escape and every `"` turns its quotes on or off, so a word with a quote in it (`a" & calc & "b` is written `"a\" & calc & \"b"`) ends its quotes where the
//! C runtime did not, and what follows is a command of `cmd`; and a word with no blank in it is not quoted at all (`a&b`, `a|b`, `a^b`), so `cmd` takes the sign for its own. A word of a command is a word
//! and never a command, so the line of a batch file is written in the spelling that `cmd` and the C runtime read the same way (`batch_word`), and a word that no spelling holds is refused as an error
//! with nothing started: a line end in a word of a batch file, and a path of a batch file that has a `%` or a `"` in it (the file is found by the first word of the line before `cmd` reads anything).
//! A NUL in any word is refused for every program: the line is a text that ends at the first, so the words behind it would be lost with no word said.

use std::io;

/// Whether `program` is a batch file, which Windows starts through `cmd`: a name that ends in `.cmd` or `.bat`, in any case. Windows takes no notice of the dots and blanks at the end of a name (it opens
/// `tool.cmd. ` as `tool.cmd`), so neither does this.
pub(crate) fn is_batch_file(program: &str) -> bool {
    let name = program.trim_end_matches(['.', ' ']);
    name.rsplit_once('.').is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat"))
}

/// Whether `letter` is one that `cmd` has no use for, and a word that has only such letters needs no quotes: letters and digits (of every script), and the signs that stand in paths and flags.
fn is_plain(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || "#$*+-./:?@\\_".contains(letter) || (!letter.is_ascii() && !letter.is_control())
}

/// One word of the line of a batch file, as `cmd` reads it whole and the C runtime reads it back as the word: in quotes unless it is made of plain letters only and does not end in a backslash (a batch file
/// that puts quotes of its own round a word, `"%1"`, would be given a quote that the backslash keeps; an empty word is `""`), each `"` in it doubled (the C runtime reads a doubled quote inside quotes as
/// one, and `cmd` has its quotes back on at once), the backslashes in front of such a quote doubled (they count there), the backslashes at the end doubled before the closing quote, and each `%` written
/// `%%cd:~,%`, in which `cmd` reads one percent sign and an expansion that is empty, which stands between the sign and the letters after it so that they are no name of a variable (`cmd` reads `%NAME%`
/// wherever it stands, in quotes too). What `cmd` still reads in quotes is a `!` when it was started with delayed expansion, which a start through the line of `CreateProcessW` is not.
fn batch_word(word: &str, into: &mut String) {
    if !word.is_empty() && !word.ends_with('\\') && word.chars().all(is_plain) {
        into.push_str(word);
        return;
    }
    into.push('"');
    let mut backslashes = 0;
    for letter in word.chars() {
        match letter {
            '\\' => {
                backslashes += 1;
                into.push('\\');
                continue;
            }
            '"' => {
                into.extend(std::iter::repeat_n('\\', backslashes));
                into.push_str("\"\"");
            }
            '%' => into.push_str("%%cd:~,%"),
            other => into.push(other),
        }
        backslashes = 0;
    }
    into.extend(std::iter::repeat_n('\\', backslashes));
    into.push('"');
}

/// The line that `CreateProcessW` is given to start `program` with `arguments`: `command_line` for a program, and for a batch file the line that `batch_word` writes. The error is `InvalidInput` for a start that
/// has no line that says what was meant, and nothing is started.
pub(crate) fn launch_line(program: &str, arguments: &[String]) -> io::Result<String> {
    if program.contains('\0') || arguments.iter().any(|word| word.contains('\0')) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a word of the command has a null character in it, which a command line cannot hold"));
    }
    if !is_batch_file(program) {
        return Ok(super::command_line(program, arguments));
    }
    if program.contains(['%', '"']) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a batch file with a % or a quote in its path cannot be started: cmd would read the path as more than a name"));
    }
    if arguments.iter().any(|word| word.contains(['\r', '\n'])) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a batch file cannot be given a word of more than one line: cmd would end its line there"));
    }
    let mut line = String::new();
    batch_word(program, &mut line);
    for argument in arguments {
        line.push(' ');
        batch_word(argument, &mut line);
    }
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spelt(word: &str) -> String {
        let mut line = String::new();
        batch_word(word, &mut line);
        line
    }

    #[test]
    fn a_name_that_windows_runs_through_cmd_is_a_batch_file_whatever_its_case_and_its_end() {
        for batch in ["a.cmd", "A.CMD", "x.bat", "x.Bat", "C:\\Users\\Иван\\npm.cmd", "C:\\a b\\claude.cmd", "/usr/bin/x.cmd", "x.cmd.", "x.cmd ", "x.cmd. .", ".cmd"] {
            assert!(is_batch_file(batch), "{batch:?}");
        }
        for program in ["a.exe", "x", "cmd", "cmd.exe", "x.cmdx", "x.cm", "x.batch", "dir.cmd\\tool.exe", "dir.cmd/tool", "", ".", "x.cmd.exe", "x.com", "bat", "x. cmd"] {
            assert!(!is_batch_file(program), "{program:?}");
        }
    }

    #[test]
    fn a_word_of_plain_letters_is_written_as_it_is_and_every_other_word_is_in_quotes() {
        for word in ["a", "--flag", "C:\\dir\\file.txt", "back\\slash", "Привет", "\u{1f600}", "100", "a.b-c_d+e", "@scope/pkg", "https://x.y/z?q#f", "$HOME", "*.rs"] {
            assert_eq!(spelt(word), word);
        }
        for (word, written) in [
            ("", "\"\""),
            ("two words", "\"two words\""),
            ("a&b", "\"a&b\""),
            ("a|b", "\"a|b\""),
            ("a<b>c", "\"a<b>c\""),
            ("a^b", "\"a^b\""),
            ("(a)", "\"(a)\""),
            ("!", "\"!\""),
            ("a,b;c=d", "\"a,b;c=d\""),
            ("a'b`c~d", "\"a'b`c~d\""),
            ("tab\there", "\"tab\there\""),
            ("C:\\Program Files (x86)\\a b\\", "\"C:\\Program Files (x86)\\a b\\\\\""),
            ("a\\", "\"a\\\\\""),
            ("\\\\", "\"\\\\\\\\\""),
        ] {
            assert_eq!(spelt(word), written, "{word:?}");
        }
    }

    #[test]
    fn a_quote_is_doubled_and_the_backslashes_in_front_of_it_are_doubled_so_that_both_readers_read_it_once() {
        for (word, written) in [
            ("\"", "\"\"\"\""),
            ("a\"b", "\"a\"\"b\""),
            ("a\\\"b", "\"a\\\\\"\"b\""),
            ("a\\\\\"b", "\"a\\\\\\\\\"\"b\""),
            ("say \"hi\" & bye", "\"say \"\"hi\"\" & bye\""),
            ("x\" & echo no & \"y", "\"x\"\" & echo no & \"\"y\""),
            ("\\\"", "\"\\\\\"\"\""),
        ] {
            assert_eq!(spelt(word), written, "{word:?}");
        }
    }

    #[test]
    fn a_percent_sign_is_written_so_that_cmd_reads_no_name_of_a_variable() {
        for (word, written) in [("50%", "\"50%%cd:~,%\""), ("%", "\"%%cd:~,%\""), ("%PATH%", "\"%%cd:~,%PATH%%cd:~,%\""), ("a%b c", "\"a%%cd:~,%b c\""), ("100%\\", "\"100%%cd:~,%\\\\\"")] {
            assert_eq!(spelt(word), written, "{word:?}");
        }
    }

    /// What `cmd` reads outside of its quotes: every `"` turns them on or off, and nothing else does.
    fn outside_the_quotes(line: &str) -> String {
        let mut inside = false;
        let mut outside = String::new();
        for letter in line.chars() {
            if letter == '"' {
                inside = !inside;
            } else if !inside {
                outside.push(letter);
            }
        }
        outside
    }

    /// The words of what comes after the program in `line`, as the C runtime of today reads them after `cmd` has handed the line on (`%%cd:~,%` is the one percent sign that it was written for), by the
    /// rules of `CommandLineToArgvW` with the doubled quote inside quotes that is one quote.
    fn read_by_the_runtime(line: &str) -> Vec<String> {
        let line = line.replace("%%cd:~,%", "%");
        let letters: Vec<char> = line.chars().collect();
        let mut at = 0;
        // The program: a name in quotes up to the closing quote, or up to the first blank.
        if letters.first() == Some(&'"') {
            at = 1;
            while at < letters.len() && letters[at] != '"' {
                at += 1;
            }
            at += 1;
        } else {
            while at < letters.len() && letters[at] != ' ' {
                at += 1;
            }
        }
        let mut words = Vec::new();
        loop {
            while at < letters.len() && (letters[at] == ' ' || letters[at] == '\t') {
                at += 1;
            }
            if at >= letters.len() {
                return words;
            }
            let (mut word, mut inside) = (String::new(), false);
            while at < letters.len() {
                match letters[at] {
                    ' ' | '\t' if !inside => break,
                    '\\' => {
                        let mut slashes = 0;
                        while at < letters.len() && letters[at] == '\\' {
                            slashes += 1;
                            at += 1;
                        }
                        if at < letters.len() && letters[at] == '"' {
                            word.extend(std::iter::repeat_n('\\', slashes / 2));
                            if slashes % 2 == 1 {
                                word.push('"');
                                at += 1;
                            }
                        } else {
                            word.extend(std::iter::repeat_n('\\', slashes));
                        }
                    }
                    '"' if inside && letters.get(at + 1) == Some(&'"') => {
                        word.push('"');
                        at += 2;
                    }
                    '"' => {
                        inside = !inside;
                        at += 1;
                    }
                    other => {
                        word.push(other);
                        at += 1;
                    }
                }
            }
            words.push(word);
        }
    }

    /// Every word of up to three letters of an alphabet of what `cmd` and the C runtime read as more than a letter, and the empty word.
    fn small_words() -> Vec<String> {
        let alphabet = ['a', ' ', '"', '\\', '&', '%', '^', '|', '<', '>', '(', ')', '!', '\t', 'ж', ',', '='];
        let mut words = vec![String::new()];
        let mut from = 0;
        for _ in 0..3 {
            let to = words.len();
            for at in from..to {
                for letter in alphabet {
                    words.push(format!("{}{letter}", words[at]));
                }
            }
            from = to;
        }
        words
    }

    const PROGRAM: &str = "C:\\Program Files (x86)\\npm & node\\claude.cmd";

    #[test]
    fn cmd_reads_no_sign_of_any_word_of_up_to_three_letters_outside_its_quotes_and_the_runtime_reads_the_word_back() {
        let words = small_words();
        assert!(words.len() > 5000);
        for word in &words {
            let line = launch_line(PROGRAM, std::slice::from_ref(word)).expect("a word of one line");
            let outside = outside_the_quotes(&line);
            assert!(outside.chars().all(|letter| letter == ' ' || is_plain(letter)), "{word:?} is written {line:?}, where cmd reads {outside:?} outside of its quotes");
            assert!(!line.replace("%%cd:~,%", "").contains('%'), "{word:?} is written {line:?}, where cmd reads a name of a variable");
            assert_eq!(read_by_the_runtime(&line), std::slice::from_ref(word), "{word:?} is written {line:?}");
        }
    }

    #[test]
    fn the_words_of_a_batch_file_come_back_in_their_places_whatever_stands_next_to_them() {
        let hostile = ["a&b", "\"", "", "x\" & echo no & \"y", "50%", "C:\\dir\\", "a b\\", "\\\"", "Привет мир", "\u{1f600}", "(", "^", "!", "a\tb"].map(str::to_string);
        for at in 0..hostile.len() {
            let mut words = hostile.to_vec();
            words.rotate_left(at);
            let line = launch_line(PROGRAM, &words).expect("words of one line");
            assert_eq!(read_by_the_runtime(&line), words, "{line:?}");
            let outside = outside_the_quotes(&line);
            assert!(outside.chars().all(|letter| letter == ' ' || is_plain(letter)), "{line:?} has {outside:?} outside of its quotes");
        }
    }

    #[test]
    fn the_path_of_a_batch_file_is_one_word_that_cmd_reads_whole_and_that_windows_finds_the_file_by() {
        let word = |program: &str| launch_line(program, &[]).expect("a path");
        assert_eq!(word("C:\\Users\\me\\npm.cmd"), "C:\\Users\\me\\npm.cmd");
        assert_eq!(word("C:\\Program Files\\nodejs\\npm.cmd"), "\"C:\\Program Files\\nodejs\\npm.cmd\"");
        assert_eq!(word("C:\\a&b\\x.bat"), "\"C:\\a&b\\x.bat\"");
        assert_eq!(word("C:\\Users\\Иван\\x.cmd"), "C:\\Users\\Иван\\x.cmd");
    }

    #[test]
    fn a_start_of_anything_but_a_batch_file_is_the_line_of_the_c_runtime_as_it_always_was() {
        for program in ["C:\\Program Files\\App\\app.exe", "app.exe", "C:\\bin\\tool", "C:\\bin\\x.cmd.exe", "C:\\a&b\\t.exe"] {
            for words in [vec![], vec!["a&b".to_string(), "".to_string(), "x y\\".to_string(), "a\"b".to_string(), "%PATH%".to_string(), "a\nb".to_string()]] {
                assert_eq!(launch_line(program, &words).expect("a line"), crate::os_conpty::command_line(program, &words), "{program:?}");
            }
        }
    }

    #[test]
    fn a_null_character_in_any_word_of_any_start_is_refused_and_nothing_is_cut_at_it() {
        for program in ["C:\\bin\\app.exe", "C:\\bin\\app.cmd", "app"] {
            for words in [vec!["a\0b".to_string()], vec!["\0".to_string()], vec!["ok".to_string(), "abc\0".to_string(), "after".to_string()]] {
                let error = launch_line(program, &words).expect_err("a null character cannot be in a command line");
                assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{program:?} {words:?}");
            }
        }
        for program in ["C:\\bin\\ap\0p.exe", "C:\\bin\\x\0.cmd", "\0"] {
            assert_eq!(launch_line(program, &[]).expect_err("a null character in the program").kind(), io::ErrorKind::InvalidInput, "{program:?}");
        }
    }

    #[test]
    fn a_batch_file_is_given_no_word_of_more_than_one_line_and_has_no_percent_sign_or_quote_in_its_path() {
        for word in ["a\nb", "a\rb", "\n", "\r\n", "line one\r\nline two"] {
            let error = launch_line("C:\\bin\\app.cmd", &[word.to_string()]).expect_err("a line end in a word of a batch file");
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{word:?}");
            assert!(error.to_string().contains("more than one line"), "{error}");
            // A program that is none says it as the C runtime reads it: quoted, and one word.
            assert!(launch_line("C:\\bin\\app.exe", &[word.to_string()]).is_ok(), "{word:?}");
        }
        for program in ["C:\\100%\\app.cmd", "C:\\%TEMP%\\app.bat", "C:\\a\"b\\app.cmd", "%COMSPEC%.cmd"] {
            let error = launch_line(program, &[]).expect_err("a path that cmd would read as more than a name");
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{program:?}");
            assert!(error.to_string().contains("path"), "{error}");
        }
    }
}

//! A name that a person drops on a pane, or a prompt that a plugin starts a program with, is typed into the shell as ONE word that the shell reads as exactly that text, whatever the text holds: a space, a quote, `$`, a backtick,
//! a backslash, a dash at the front, letters of a script, an emoji. The POSIX spelling is run through the real shells that this computer has (`sh`, `bash`, `dash`, `zsh`, `ksh`); fish and PowerShell are not here to run, so each is
//! read by a few lines that say how that shell reads a word (the documented rules of each: in `'` fish reads `\\` and `\'` as one character, PowerShell reads a doubled quote as one).

use super::*;

/// The names that a drop is tried with: the hard ones by hand, the corpus of odd text, and every printable ASCII character alone, between letters, doubled, and beside a quote and a backslash (the ones that fish and the others read differently).
fn names() -> Vec<String> {
    let mut names: Vec<String> = [
        "plain",
        "/tmp/a.txt",
        "a b",
        "  space in front and behind  ",
        "it's",
        "it\u{2019}s \u{2018}x\u{2018}",
        "\u{201a}\u{201b}",
        "'",
        "''",
        "'a'",
        "a\"b",
        "\"",
        "$HOME",
        "${x}",
        "$(date)",
        "`date`",
        "a;b",
        "a&b",
        "a|b",
        "a<b>c",
        "*",
        "?",
        "[x]",
        "{a,b}",
        "~",
        "~/x",
        "#c",
        "!x",
        "!!",
        "a\\b",
        "a\\\\b",
        "a\\'b",
        "a\\",
        "\\",
        "\\\\",
        "\\'",
        "'\\",
        "\\\\\\",
        "x\\\\'y",
        "-rf",
        "--",
        "-",
        "=ls",
        "==",
        "%1",
        "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43c}\u{438}\u{440}",
        "/Users/\u{437}\u{443}\u{435}\u{432}/\u{41c}\u{43e}\u{439} \u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}/\u{444}\u{430}\u{439}\u{43b}.rs",
        "\u{1f600} x",
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}",
        "e\u{301}",
        "\u{202e}rtl",
        "C:\\Users\\\u{418}\u{432}\u{430}\u{43d} \u{41f}\u{435}\u{442}\u{440}\u{43e}\u{432}\\\u{41c}\u{43e}\u{439} \u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}",
        "C:\\My Dir\\",
    ]
    .iter()
    .map(|name| name.to_string())
    .collect();
    names.extend(crate::testkit::hostile::texts().into_iter().map(|(_, text)| text));
    for code in 0x20u8..0x7f {
        let c = char::from(code);
        names.extend([format!("{c}"), format!("a{c}b"), format!("{c}{c}"), format!("{c}'"), format!("'{c}"), format!("{c}\\"), format!("\\{c}"), format!("\\{c}\\")]);
    }
    names
}

/// How fish reads one word that is typed: bare, a character that fish expands or splits on is a failure of the spelling; in `'` only `\\` and `\'` are escapes (every other backslash is itself); out of quotes a backslash makes the next
/// character itself. None where the word is not one word that fish reads without more (a quote that is not closed leaves fish waiting for the rest of the line).
fn fish_word(line: &str) -> Option<String> {
    let mut chars = line.chars().peekable();
    let mut word = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '\'' => loop {
                match chars.next()? {
                    '\'' => break,
                    '\\' => match chars.peek() {
                        Some('\\') | Some('\'') => word.push(chars.next()?),
                        _ => word.push('\\'),
                    },
                    other => word.push(other),
                }
            },
            '\\' => word.push(chars.next()?),
            ch if ch.is_whitespace() || "\"$(){}[]*?~#&;|<>`!".contains(ch) => return None,
            other => word.push(other),
        }
    }
    Some(word)
}

/// How PowerShell reads one word that is typed: bare, the letters and marks of a plain path; or a string in `'` (or in a typographic single quote) where a quote written twice is one.
fn powershell_word(line: &str) -> Option<String> {
    const QUOTES: [char; 5] = ['\'', '\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'];
    let mut chars = line.chars().peekable();
    if !chars.peek().is_some_and(|first| QUOTES.contains(first)) {
        return line.chars().all(|ch| ch.is_ascii_alphanumeric() || "\\/._:-".contains(ch)).then(|| line.to_string());
    }
    chars.next();
    let mut word = String::new();
    loop {
        let ch = chars.next()?;
        if !QUOTES.contains(&ch) {
            word.push(ch);
        } else if chars.peek().is_some_and(|next| QUOTES.contains(next)) {
            word.push(chars.next()?);
        } else {
            break;
        }
    }
    chars.next().is_none().then_some(word)
}

/// What each of `words` is when the shell at `shell` runs `printf '%s\0' WORD` for it, one line after another: the text that the shell made of the word. None where the shell is not on this computer.
#[cfg(unix)]
fn read_by(shell: &str, words: &[String]) -> Option<Vec<String>> {
    if !Path::new(shell).exists() {
        return None;
    }
    let script: String = words.iter().map(|word| format!("printf '%s\\0' {word}\n")).collect();
    let out = std::process::Command::new(shell).arg("-c").arg(script).env_clear().env("PATH", "/usr/bin:/bin").env("LC_ALL", "C").output().ok()?;
    let mut parts: Vec<String> = String::from_utf8_lossy(&out.stdout).split('\0').map(str::to_string).collect();
    parts.pop();
    Some(parts)
}

/// The names and the word that `quote` makes of each, for the names that have one (a control character has none).
fn quoted(quote: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    names().into_iter().filter_map(|name| quote(&name).map(|word| (name, word))).collect()
}

#[cfg(unix)]
#[test]
fn every_name_is_one_word_that_each_posix_shell_of_this_computer_reads_as_the_name() {
    let words = quoted(|name| Posix.quote(name));
    assert!(words.len() > 700, "the table has its names: {}", words.len());
    let mut shells_run = 0;
    for shell in ["/bin/sh", "/bin/bash", "/bin/dash", "/bin/zsh", "/bin/ksh"] {
        let only: Vec<String> = words.iter().map(|(_, word)| word.clone()).collect();
        let Some(read) = read_by(shell, &only) else { continue };
        shells_run += 1;
        if read.len() == words.len() && read.iter().zip(&words).all(|(got, (name, _))| got == name) {
            continue;
        }
        // One of them is wrong, and a line that does not parse stops the script: each is run by itself to say which.
        for (name, word) in &words {
            let alone = read_by(shell, std::slice::from_ref(word)).unwrap_or_default();
            assert_eq!(alone, std::slice::from_ref(name), "{shell} read {word} for {name:?}");
        }
    }
    assert!(shells_run > 0, "no shell to run the words in");
}

#[cfg(unix)]
#[test]
fn the_word_of_a_prompt_that_starts_a_program_is_read_the_same_by_each_posix_shell() {
    let prompts: Vec<(String, String)> = names()
        .into_iter()
        .filter(|name| !name.trim().is_empty() && !name.chars().any(|ch| ch.is_ascii_control()))
        .filter_map(|name| {
            let line = start_line_in(Dialect::Posix, "agent", Some(&name))?;
            Some((name.trim().to_string(), line.strip_prefix("agent ")?.trim_end_matches('\n').to_string()))
        })
        .collect();
    assert!(prompts.len() > 700, "{}", prompts.len());
    for shell in ["/bin/sh", "/bin/zsh"] {
        let only: Vec<String> = prompts.iter().map(|(_, word)| word.clone()).collect();
        let Some(read) = read_by(shell, &only) else { continue };
        for (at, (prompt, word)) in prompts.iter().enumerate() {
            assert_eq!(read.get(at), Some(prompt), "{shell} read {word} for the prompt {prompt:?}");
        }
    }
}

#[test]
fn fish_reads_every_posix_word_as_the_name_and_a_backslash_never_stands_before_a_quote_inside_quotes() {
    let words = quoted(|name| Posix.quote(name));
    for (name, word) in &words {
        assert_eq!(fish_word(word).as_deref(), Some(name.as_str()), "fish read {word} for {name:?}");
    }
    // The three spellings that fish read differently from the other shells (`'a\\b'` is `a\b`, `'a\'` and `'a\'b'` are words with no end), and the one that leaves a Windows path as it was.
    assert_eq!(Posix.quote("a\\\\b").as_deref(), Some("'a'\\\\'\\b'"));
    assert_eq!(Posix.quote("a\\").as_deref(), Some("'a'\\\\''"));
    assert_eq!(Posix.quote("a\\'b").as_deref(), Some("'a'\\\\''\\''b'"));
    assert_eq!(Posix.quote(r"C:\Users\x y").as_deref(), Some(r"'C:\Users\x y'"), "a backslash before a letter stays in the quotes");
    // A prompt is spelt the same way.
    let prompt = start_line_in(Dialect::Posix, "agent", Some("a\\")).expect("a line");
    assert_eq!(prompt, "agent 'a'\\\\''\n");
}

#[test]
fn powershell_reads_every_word_as_the_name_and_a_name_that_begins_with_a_dash_is_in_quotes() {
    let words = quoted(|name| PowerShell.quote(name));
    for (name, word) in &words {
        assert_eq!(powershell_word(word).as_deref(), Some(name.as_str()), "PowerShell read {word} for {name:?}");
    }
    assert_eq!(PowerShell.quote("-rf").as_deref(), Some("'-rf'"));
    assert_eq!(PowerShell.quote("--").as_deref(), Some("'--'"));
}

#[test]
fn a_word_that_ends_in_a_backslash_is_in_quotes_for_powershell_so_that_its_line_is_one_command() {
    // A `\` at the end of a line goes on in the next one to the reading that decides whether a line is one command (`agents::one_simple_command`), which is what takes an agent that is a shim through `cmd`.
    assert_eq!(PowerShell.quote("C:\\x\\").as_deref(), Some("'C:\\x\\'"));
    assert_eq!(PowerShell.quote("\\").as_deref(), Some("'\\'"));
    assert_eq!(PowerShell.quote("C:\\x\\y").as_deref(), Some("C:\\x\\y"), "a backslash inside a word is nothing");
    for prompt in ["C:\\x\\", "\\", "a\\b\\"] {
        let line = start_line_in(Dialect::PowerShell, "codex", Some(prompt)).expect("a line");
        assert!(crate::agents::one_simple_command(line.trim_end_matches('\n')), "{line:?}");
    }
}

#[test]
fn a_name_with_a_control_character_has_no_word_in_any_shell() {
    let hard = ["a\nb", "a\rb", "a\tb", "a\u{1b}[31mb", "a\0b", "a\u{7f}b", "\n"];
    let forms: [&dyn Typed; 3] = [&Posix, &PowerShell, &Cmd];
    for form in forms {
        for name in hard {
            assert_eq!(form.quote(name), None, "{name:?}");
        }
    }
}

#[test]
fn a_word_that_begins_with_an_equals_sign_is_in_quotes_for_zsh_reads_it_as_a_command() {
    assert_eq!(Posix.quote("=ls").as_deref(), Some("'=ls'"));
    assert_eq!(Posix.quote("a=b").as_deref(), Some("a=b"), "an equals sign inside a word is nothing");
}

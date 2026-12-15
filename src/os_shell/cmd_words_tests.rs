//! What `cmd` makes of the word that a prompt is, when an agent that npm left a `.cmd` shim for is started in PowerShell: the line is `cmd /c codex 'WORD'`, PowerShell reads the word in `'` as its text and writes that text into the
//! command line of `cmd` as it is (in `"` when it has a space in it, and a `"` of its own is not marked), and `cmd` reads that line by rules of its own. Measured with Windows PowerShell 5.1, `cmd` and a shim of the kind that npm
//! makes: a prompt `a>b` made a file `b` in the folder and the agent was given `a`, `a&calc` ran `calc`, `a|b` was a pipe, `Vec<String>` was read from a file, `%USERNAME%` was the name of the person, and a `"`, or a `\` at the end of a
//! word with a space in it, did not reach the agent as it was written. The word is spelt for `cmd` where `cmd` would read more than the word (`cmd_word`: the way that Rust spells an argument for a batch file), and every other word,
//! and every other shell, is typed as it was.

use super::*;
use std::path::{Path, PathBuf};

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const WINDOWS_POWERSHELL: &str = super::windows_powershell_tests::WINDOWS_POWERSHELL;

/// What npm left on a computer: a `.cmd` shim of Codex and of pi, and the `.exe` of Claude Code.
fn found(name: &str) -> Option<PathBuf> {
    match name {
        "codex" | "pi" => Some(PathBuf::from(format!(r"C:\Users\a\AppData\Roaming\npm\{name}.cmd"))),
        "claude" => Some(PathBuf::from(r"C:\Users\a\.local\bin\claude.exe")),
        _ => None,
    }
}

#[test]
fn a_word_is_spelt_for_cmd_where_cmd_would_read_more_than_the_word_and_is_as_it_was_where_it_would_not() {
    for (text, spelt) in [
        // As it was: plain words, a word with a space in it (PowerShell puts it in `"` and `cmd` reads each of these as a letter between them), and a `\` that ends a word with no space (the program reads it as itself).
        ("fix the build", "fix the build"),
        ("it's here", "it's here"),
        ("a & b", "a & b"),
        ("a > b.txt", "a > b.txt"),
        ("a^b c", "a^b c"),
        ("(a) b", "(a) b"),
        ("a\\b", "a\\b"),
        ("a\\", "a\\"),
        ("C:\\x\\", "C:\\x\\"),
        ("a,b=c;d", "a,b=c;d"),
        ("!x!", "!x!"),
        ("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{65e5}\u{672c}", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{65e5}\u{672c}"),
        // Spelt: a word with no space in it that `cmd` reads as its own, and `%`, `"` and a `\` before the end of a word with a space in it, as Rust writes an argument for a batch file.
        ("a&b", r#""a&b""#),
        ("a|b", r#""a|b""#),
        ("a<b", r#""a<b""#),
        ("a>b", r#""a>b""#),
        ("a^b", r#""a^b""#),
        ("(a)", r#""(a)""#),
        ("Vec<String>", r#""Vec<String>""#),
        ("100%", r#""100%%cd:~,%""#),
        ("%PATH%", r#""%%cd:~,%PATH%%cd:~,%""#),
        ("x %USERNAME% y", r#""x %%cd:~,%USERNAME%%cd:~,% y""#),
        (r#"say "hi""#, r#""say ""hi""""#),
        (r#"a"b"#, r#""a""b""#),
        (r#"""#, r#""""""#),
        (r"C:\My Dir\", r#""C:\My Dir\\""#),
        (r"a b\\", r#""a b\\\\""#),
        (r#"a\"b"#, r#""a\\""b""#),
        (r#"a\\"b"#, r#""a\\\\""b""#),
    ] {
        assert_eq!(cmd_word(text).as_deref(), Some(spelt), "{text:?}");
    }
    // A control character has no spelling.
    for text in ["a\u{7}b", "a\nb", "x\u{85}y", "\t"] {
        assert_eq!(cmd_word(text), None, "{text:?}");
    }
}

#[test]
fn a_word_in_single_quotes_is_read_as_powershell_reads_it() {
    assert_eq!(single_quoted_word("'a' rest"), Some(("a".to_string(), 3)));
    assert_eq!(single_quoted_word("'it''s' x"), Some(("it's".to_string(), 7)));
    assert_eq!(single_quoted_word("'a b&c'"), Some(("a b&c".to_string(), 7)));
    assert_eq!(single_quoted_word("''"), Some((String::new(), 2)));
    assert_eq!(single_quoted_word("'\u{2018}\u{2018}x' y"), Some(("\u{2018}x".to_string(), 9)), "a typographic quote is a quote, and written twice is one");
    assert_eq!(single_quoted_word("\u{2018}x\u{2019} y"), Some(("x".to_string(), 7)), "and it opens and closes a word");
    assert_eq!(single_quoted_word("'no end"), None);
    assert_eq!(single_quoted_word("bare 'x'"), None);
    assert_eq!(single_quoted_word("\"x\""), None);
}

#[test]
fn a_line_has_the_words_in_single_quotes_that_cmd_would_read_as_more_spelt_for_cmd_and_nothing_else_changed() {
    for (line, spelt) in [
        ("codex 'a&b'", r#"codex '"a&b"'"#),
        ("codex 'x' 'a^b' 'c d'", r#"codex 'x' '"a^b"' 'c d'"#),
        ("codex --prompt='a>b'", r#"codex --prompt='"a>b"'"#),
        ("codex 'say \"hi\"'", r#"codex '"say ""hi"""'"#),
        ("codex '100%'", r#"codex '"100%%cd:~,%"'"#),
        ("codex 'it''s a&b'", "codex 'it''s a&b'"),
        ("codex 'it''s&it'", r#"codex '"it''s&it"'"#),
        ("codex 'a&b' \"c&d\"", "codex '\"a&b\"' \"c&d\""),
        ("codex 'fix the build'\r", "codex 'fix the build'\r"),
        ("codex 'a&b'; exit $LASTEXITCODE\r", "codex '\"a&b\"'; exit $LASTEXITCODE\r"),
        ("codex 'no end", "codex 'no end"),
        ("codex 'a\u{7}&b'", "codex 'a\u{7}&b'"),
        ("codex plain words\r", "codex plain words\r"),
    ] {
        assert_eq!(spelt_for_cmd(line), spelt, "{line:?}");
    }
}

#[test]
fn an_agent_that_is_a_cmd_shim_is_started_through_cmd_with_its_words_spelt_for_cmd_in_both_powershells() {
    for shell in [WINDOWS_POWERSHELL, PWSH] {
        let go = |line: &str| through_cmd_for(Path::new(shell), line, found);
        assert_eq!(go("codex 'a&b'\r"), "cmd /c codex '\"a&b\"'\r", "{shell}");
        assert_eq!(go("codex 'fix the build; ship it'\r"), "cmd /c codex 'fix the build; ship it'\r", "{shell}: a word with a space in it is put in quotes by PowerShell");
        assert_eq!(go("codex 'a>b'; exit $LASTEXITCODE\r"), "cmd /c codex '\"a>b\"'; exit $LASTEXITCODE\r", "{shell}: the line that ends its pane");
        assert_eq!(go("pi 'x' && codex 'a|b'\r"), "cmd /c pi 'x'; if ($?) { cmd /c codex '\"a|b\"' }\r", "{shell}: each command of a line that `&&` joins");
        // The person's own quotes are theirs.
        assert_eq!(go("codex \"a&b\"\r"), "cmd /c codex \"a&b\"\r", "{shell}");
        // As it was: a program that is an `.exe` has the words PowerShell writes, one that is not found, and a line that is more than a command.
        for line in ["claude 'a&b'\r", "nothing-here 'a&b'\r", "codex 'a&b' | more\r"] {
            assert_eq!(go(line), line, "{shell}: {line:?}");
        }
    }
    // Every other shell reads the line as it did.
    assert_eq!(through_cmd_for(Path::new(r"C:\Windows\System32\cmd.exe"), "codex 'a&b'\r", found), "codex 'a&b'\r");
    assert_eq!(through_cmd_for(Path::new("/bin/zsh"), "codex 'a&b'\r", found), "codex 'a&b'\r");
}

/// Every prompt that is typed into the real Windows PowerShell for an agent that is a shim (`start_line`, then `through_cmd_for`) reaches the program that the shim runs as it was written, and nothing else is done by
/// `cmd` on the way: no file is made by a `>` and no program is run by a `&`. The corpus is the one of the prompts that are typed into the program itself, and the words that `cmd` reads as its own.
#[cfg(windows)]
#[test]
fn every_prompt_that_is_typed_for_a_shim_into_the_real_windows_powershell_reaches_the_program_as_it_was_written() {
    use super::windows_powershell_tests::{CHANGED, ECHO, WHOLE};
    use crate::testkit::{scratch::Scratch, stage_windows};
    let scratch = Scratch::new("cmd-words");
    let (bin, work) = (scratch.create().join("bin"), scratch.create().join("work"));
    std::fs::create_dir_all(&work).expect("a folder to work in");
    let Some(echo) = stage_windows::built(&bin, "echoargs.exe", "powershell-prompts-echo", ECHO) else { return };
    // What npm leaves of a program: a batch file that hands its words on as they came.
    let shim = stage_windows::batch(&bin, "echoshim", &format!("\"{}\" %*", echo.display()));
    let found = |name: &str| (name == "echoshim").then(|| shim.clone());
    let powershell = stage_windows::system_program(r"WindowsPowerShell\v1.0\powershell.exe");

    let mut prompts: Vec<String> = CHANGED.iter().chain(WHOLE.iter()).map(|prompt| prompt.to_string()).collect();
    prompts.extend(
        [
            "a&b", "a|b", "a<b", "a>b", "a^b", "(a)", "Vec<String>", "a>b.txt", "100%", "%PATH%", "x %USERNAME% y", "%~dp0", "%1", "%*", "a&calc", "a & b", "a > b.txt", "R&D", "50% off", "it's a&b", "a&'b", "&", "|", ">", "<",
            "^", "%", "%%", "(", ")", "a%", "%a", "a;b", "a,b=c", "!x!", "a!b", "a\\b&c", "a&b\\", "x>y z>w", "%CD%", "%cd:~,%", "^%PATH%^%",
        ]
        .map(String::from),
    );
    prompts.extend(crate::testkit::hostile::texts().into_iter().map(|(_, text)| text));
    for code in 0x20u8..0x7f {
        let c = char::from(code);
        prompts.extend([format!("{c}"), format!("a{c}b"), format!("{c}{c}"), format!("{c}'"), format!("'{c}"), format!("{c}\\"), format!("a {c}\\"), format!("a {c} b")]);
    }
    prompts.retain(|prompt| !prompt.trim().is_empty());
    prompts.sort();
    prompts.dedup();

    let (mut typed, mut refused) = (Vec::new(), Vec::new());
    for (id, prompt) in prompts.iter().enumerate() {
        let Some(line) = start_line_with(&format!("echoshim {id}"), Some(prompt), &powershell, &found) else {
            refused.push(prompt.as_str());
            continue;
        };
        let routed = through_cmd_for(&powershell, &line, found);
        assert!(routed.starts_with("cmd /c echoshim "), "{prompt:?} is typed as {line:?} and is not run through cmd: {routed:?}");
        typed.push((id, prompt.trim().to_string(), routed));
    }
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::var_os("PATH").iter().flat_map(std::env::split_paths))).expect("a PATH");
    let mut printed = String::new();
    let mut run = |script: &str| {
        let mut command = crate::os_exec::command(&powershell);
        command.args(command_args(&powershell));
        push_line(&mut command, &powershell, script);
        command.env("PATH", &path).current_dir(&work).stdin(std::process::Stdio::null());
        let said = command.output().expect("Windows PowerShell starts");
        printed.push_str(&String::from_utf8_lossy(&said.stdout));
        printed.push('\n');
    };
    let mut script = String::new();
    for (_, _, line) in &typed {
        if script.len() + line.len() > 12_000 {
            run(&script);
            script.clear();
        }
        script.push_str(line);
    }
    run(&script);

    let hex = |text: &str| text.encode_utf16().map(|unit| format!("{unit:04x}")).collect::<Vec<_>>().join(",");
    let mut wrong = Vec::new();
    for (id, prompt, line) in &typed {
        let wanted = format!("R {id} n=1 [{}]", hex(prompt));
        if !printed.lines().any(|said| said.trim_end() == wanted) {
            let got = printed.lines().find(|said| said.starts_with(&format!("R {id} "))).unwrap_or("nothing");
            wrong.push(format!("{prompt:?} typed as {line:?} arrived as {got}"));
        }
    }
    let made: Vec<String> = std::fs::read_dir(&work).expect("the folder").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert!(made.is_empty(), "cmd made files of the words of a prompt: {made:?}");
    assert!(wrong.is_empty(), "{} of {} prompts did not reach the program as written:\n{}", wrong.len(), typed.len(), wrong.join("\n"));
    // A shim is started through `cmd` whatever the prompt is, so what Windows PowerShell would hand a program changed (a `"`, a `\` at the end of a word with a space) is typed for it, and only a control character has no line.
    for prompt in CHANGED {
        assert!(!refused.contains(&prompt), "{prompt:?} is refused for a shim, which `cmd` is given right");
    }
    assert!(refused.iter().all(|prompt| prompt.chars().any(|ch| ch.is_ascii_control())), "a prompt without a control character is refused: {refused:?}");
    assert!(typed.len() > 400, "the corpus was typed: {}", typed.len());
}

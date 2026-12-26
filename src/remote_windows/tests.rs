//! What `remote_windows` says is text, and these tests read it: that a command is told apart, that every word a person wrote is one word of the
//! script, that the line for ssh is the script and nothing else, and that the scripts of an update say what `remote_update` and `win_install` say.
//! They run on every system. The scripts are run in PowerShell, over a folder, by `run_tests` (Windows only).

use super::*;
use crate::remote_update::{Platform, There, plan_update};

/// What `encoded` put in a line, as the text of the script: the reverse of what PowerShell does with `-EncodedCommand` (base64 of UTF-16LE).
pub(crate) fn decoded(line: &str) -> String {
    let word = line.strip_prefix("powershell -NoProfile -NonInteractive -EncodedCommand ").expect("the line of powershell");
    let (mut bits, mut count, mut bytes) = (0u32, 0, Vec::new());
    for ch in word.chars().take_while(|ch| *ch != '=') {
        let value = match ch {
            'A'..='Z' => ch as u32 - 'A' as u32,
            'a'..='z' => ch as u32 - 'a' as u32 + 26,
            '0'..='9' => ch as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            _ => panic!("{ch:?} is no letter of base64"),
        };
        bits = bits << 6 | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    let wide: Vec<u16> = bytes.chunks(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
    String::from_utf16(&wide).unwrap()
}

/// The words of a command line as `CommandLineToArgvW` reads them: a reference, to say that `win_arg` is read back as it was written.
fn argv(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let (mut words, mut at) = (Vec::new(), 0);
    while at < chars.len() {
        while at < chars.len() && matches!(chars[at], ' ' | '\t') {
            at += 1;
        }
        if at >= chars.len() {
            break;
        }
        let (mut word, mut quoted) = (String::new(), false);
        while at < chars.len() {
            let mut slashes = 0;
            while at < chars.len() && chars[at] == '\\' {
                slashes += 1;
                at += 1;
            }
            if at < chars.len() && chars[at] == '"' {
                word.push_str(&"\\".repeat(slashes / 2));
                if slashes % 2 == 1 {
                    word.push('"');
                } else {
                    quoted = !quoted;
                }
                at += 1;
            } else {
                word.push_str(&"\\".repeat(slashes));
                if at >= chars.len() || (!quoted && matches!(chars[at], ' ' | '\t')) {
                    break;
                }
                word.push(chars[at]);
                at += 1;
            }
        }
        words.push(word);
    }
    words
}

/// What a PowerShell string in `'` holds, as PowerShell reads it: a quote of any of the five kinds followed by one ends it, or, doubled, is one in it.
fn string_of(word: &str) -> Option<String> {
    let quote = |ch: char| matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}');
    let inner = word.strip_prefix('\'')?.strip_suffix('\'')?;
    let (mut text, mut chars) = (String::new(), inner.chars());
    while let Some(ch) = chars.next() {
        if quote(ch) && !chars.next().is_some_and(quote) {
            return None;
        }
        text.push(ch);
    }
    Some(text)
}

#[test]
fn a_command_is_a_windows_one_when_it_is_written_as_windows_writes_one() {
    for yes in [
        "cursio.exe",
        "CURSIO.EXE",
        "cursio.cmd",
        "run.bat",
        r"C:\Users\me\cursio.exe",
        "c:/tools/cursio",
        r"\\box\share\cursio",
        r"%LOCALAPPDATA%\Programs\Cursio\cursio.cmd",
        r#""C:\Program Files\Cursio\cursio.exe" --flag"#,
        r"C:\Program Files\Cursio\cursio.exe --flag",
        "  cursio.exe  ",
    ] {
        assert!(is_windows_command(yes), "{yes}");
    }
    // What a `sh` is given is none of them, and neither is a command that only has a word like one after the program.
    for no in [
        "",
        "  ",
        "cursio",
        "~/bin/cursio",
        "/opt/it's/cursio",
        "$HOME/.cursio/bin/current",
        "printf '%s\\n'",
        "sh -c 'exit 1'",
        "cursio --exe",
        "\"$HOME/bin/cursio\"",
        "%x",
        "env FOO=1 cursio",
        "cursio acp -- x.exe",
    ] {
        assert!(!is_windows_command(no), "{no:?}");
    }
}

#[test]
fn the_program_of_a_command_and_the_words_after_it_are_told_apart() {
    for (command, program, rest) in [
        ("cursio.exe", "cursio.exe", ""),
        ("cursio.exe --flag x", "cursio.exe", "--flag x"),
        (r#""C:\Program Files\Cursio\cursio.exe" --flag"#, r"C:\Program Files\Cursio\cursio.exe", "--flag"),
        (r"C:\Program Files\Cursio\cursio.exe --flag", r"C:\Program Files\Cursio\cursio.exe", "--flag"),
        (r"C:\Users\John Smith\AppData\Local\Programs\Cursio\cursio.cmd", r"C:\Users\John Smith\AppData\Local\Programs\Cursio\cursio.cmd", ""),
        (r"C:\tools\cursio --run x.exe", r"C:\tools\cursio", "--run x.exe"),
        (r"%LOCALAPPDATA%\Programs\Cursio\cursio.cmd serve", r"%LOCALAPPDATA%\Programs\Cursio\cursio.cmd", "serve"),
        (r#""C:\x y\cursio.exe"#, r"C:\x y\cursio.exe", ""),
        ("  cursio  ", "cursio", ""),
        ("", "", ""),
    ] {
        assert_eq!(split(command), (program, rest), "{command}");
    }
}

#[test]
fn cursios_own_program_is_known_by_its_name_or_by_the_launcher_of_the_folder_of_the_builds() {
    for ours in [
        "cursio.exe",
        "CURSIO.EXE",
        "cursio.cmd",
        r"%LOCALAPPDATA%\Programs\Cursio\cursio.cmd",
        r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.cmd",
        "C:/Users/me/AppData/Local/Programs/Cursio/cursio.cmd",
        r#""C:\Users\John Smith\AppData\Local\Programs\Cursio\cursio.cmd""#,
        "cursio.exe --flag",
    ] {
        assert!(is_ours(ours), "{ours}");
    }
    // The person's own program is not, and neither is the bare name that a Unix has always had (`cursio` is no Windows command).
    for theirs in ["", "cursio", r"D:\tools\cursio.exe", r"C:\x\mine.exe", "mine.exe", r"C:\Users\me\AppData\Local\Programs\Other\cursio.cmd", "~/bin/cursio", "cursio-notes.exe"] {
        assert!(!is_ours(theirs), "{theirs}");
    }
}

#[test]
fn the_folder_of_the_builds_tells_a_windows_computer_from_the_others() {
    for dir in [HOME_DIR, r"%LOCALAPPDATA%\Programs\Cursio", r"D:\builds", "D:/builds", r"\\box\share\builds"] {
        assert!(is_dir(dir), "{dir}");
    }
    for dir in ["\"$HOME/.cursio/bin\"", "'/tmp/x y'", "d", "/srv/builds", "", r"'C:\x'"] {
        assert!(!is_dir(dir), "{dir:?}");
    }
}

#[test]
fn an_argument_is_one_word_of_the_command_line_of_a_windows_program_whatever_is_in_it() {
    let args: Vec<String> = [
        "", " ", "plain", "two words", "tab\there", "quo\"te", "\"", "\"\"", "\\", "\\\\", "back\\", "back\\\\", "two words\\", "a\\\"b", "a\\\\\"b",
        "C:\\Program Files\\Cursio\\", "\\\\server\\share dir\\", "--flag=\"x y\"", "it's", "\u{e9} \u{fc}", "100%", "$(x)", "a;b|c&d",
    ]
    .map(String::from)
    .to_vec();
    for arg in &args {
        assert_eq!(argv(&win_arg(arg)), std::slice::from_ref(arg), "{arg:?} came out as {}", win_arg(arg));
    }
    let line = args.iter().map(|arg| win_arg(arg)).collect::<Vec<_>>().join(" ");
    assert_eq!(argv(&line), args, "{line}");
    // What needs no quotes has none, and the line of a person's own words (the rest of a command) is not touched.
    assert_eq!(win_arg("--stdio"), "--stdio");
    assert_eq!(win_arg(r"C:\x\y"), r"C:\x\y");
}

#[test]
fn a_text_is_one_powershell_string_whatever_is_in_it_and_a_control_character_is_refused() {
    for text in [
        "", "plain", "it's", "'", "''", "a\u{2018}b", "\u{2019}", "x\u{201a}\u{201b}", "$(Remove-Item x)", "`n", "a b; c", "%LOCALAPPDATA%", "\u{e9}", "\"quoted\"", "-flag",
        "C:\\x\\y z", "'; calc; '",
    ] {
        let word = literal(text).unwrap();
        assert!(word.starts_with('\'') && word.ends_with('\''), "{word}");
        assert_eq!(string_of(&word).as_deref(), Some(text), "{text:?} was written as {word}");
    }
    for bad in ["a\nb", "a\rb", "\0", "a\u{7f}", "\u{1b}[31m", "tab\there"] {
        assert_eq!(literal(bad), None, "{bad:?}");
    }
}

#[test]
fn the_line_for_ssh_is_one_word_that_every_shell_reads_alike_and_is_the_script() {
    let script = format!("{MARK}'it''s' + \"\u{e9}\"\n");
    let line = encoded(&script);
    let (head, word) = line.rsplit_once(' ').unwrap();
    assert_eq!(head, "powershell -NoProfile -NonInteractive -EncodedCommand");
    assert!(word.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '/' | '=')), "{word}");
    assert_eq!(decoded(&line), script);
    // A script that comes to more than a line of `cmd` takes is not sent; one that says why is sent in its place.
    let long = format!("{MARK}{}", "# x\n".repeat(3000));
    let said = decoded(&encoded(&long));
    assert!(said.contains(TOO_LONG) && said.contains("exit 2") && !said.contains("# x"), "{said}");
    assert!(encoded(&long).len() <= MOST_LINE);
}

#[test]
fn each_script_of_an_update_and_each_start_goes_whole_in_one_line_of_cmd_with_room_to_spare() {
    // With the most that a person's own text can put in them: a build as long as a build may be (and as many to take away as are kept, and more), a
    // command of 300 characters, and words of 200.
    let names: Vec<String> = (0..12).map(|at| format!("{at:x}{}", "b".repeat(39))).collect();
    let versions: Vec<&str> = names.iter().map(String::as_str).collect();
    let plan = plan_update(&kept(Some(versions[1]), Some(versions[2]), &versions), &"e".repeat(40)).unwrap();
    let command = format!(r"C:\Users\{}\Programs\Cursio\cursio.exe", "n".repeat(260));
    let words: Vec<String> = ["git", "--root", &"p".repeat(200), "status"].iter().map(|word| word.to_string()).collect();
    for (what, script) in [
        ("look", look_script(HOME_DIR)),
        ("send", send_script(HOME_DIR, &"e".repeat(40), u64::MAX)),
        ("switch", switch_script(HOME_DIR, &plan)),
        ("start", start_script(&command, &words)),
    ] {
        let line = encoded(&script);
        assert_eq!(decoded(&line), script, "{what} was not sent whole: {} of {MOST_LINE}", line.len());
        assert!(line.len() <= MOST_LINE * 8 / 10, "{what} comes to {} of {MOST_LINE}", line.len());
    }
    assert!(plan.prune.len() >= 8, "{plan:?}");
}

#[test]
fn the_start_script_runs_the_program_with_the_words_it_was_given_as_the_command_line_of_a_windows_program() {
    let args = ["gitops".to_string(), "/work/my repo".into(), "it's".into(), "quo\"te".into()];
    let script = start_script(r#""C:\Program Files\Cursio\cursio.exe" --flag"#, &args);
    assert!(script.starts_with(MARK));
    assert!(script.contains(r"[Environment]::ExpandEnvironmentVariables('C:\Program Files\Cursio\cursio.exe')"), "{script}");
    assert!(script.contains(r#"$i.Arguments = '--flag gitops "/work/my repo" it''s "quo\"te"'"#), "{script}");
    // The program has the input and the output of the script itself: what it speaks is bytes, which a pipe of PowerShell would turn into text.
    assert!(script.contains("$i.UseShellExecute = $false") && !script.contains("Redirect"), "{script}");
    assert!(script.contains("exit $p.ExitCode") && script.contains("exit 127") && script.contains(": not found"), "{script}");
    // A program that is not Cursio's own has no build looked for.
    assert!(!script.contains("current"), "{script}");
    // Cursio's own is the build that `current` names, when it names one that is there.
    let own = start_script("cursio.exe", &["--stdio".to_string()]);
    assert!(own.contains(r"'Programs\Cursio'") && own.contains("'current'") && own.contains("'cursio.exe'"), "{own}");
    assert!(own.contains("$i.Arguments = '--stdio'"), "{own}");
    assert!(own.contains("-match '^[0-9A-Za-z][0-9A-Za-z._+-]{0,39}$'"), "a pointer that names a path is not believed: {own}");
    // A word that cannot be typed there is never run.
    let refused = start_script("cursio.exe", &["a\nb".to_string()]);
    assert!(refused.contains(CANNOT_TYPE) && !refused.contains("Process") && refused.contains("exit 2"), "{refused}");
}

#[test]
fn a_hostile_command_is_a_string_in_the_script_and_never_a_statement() {
    for command in [
        "C:\\x\\a'; Remove-Item -Recurse C:\\; '.exe",
        "C:\\x\\$(calc).exe",
        "C:\\x\\`n.exe",
        "C:\\\u{2018}; calc; \u{2018}.exe",
        "C:\\x\\a.exe '; calc; '",
        "C:\\x\\a.exe \u{2019}; calc",
        "\"C:\\x y\\a'b.exe\" it's",
    ] {
        let script = start_script(command, &["it's".to_string(), "\u{2018}x".to_string()]);
        let (program, rest) = split(command);
        let of = |start: &str, end: &str| {
            let line = script.lines().find(|line| line.starts_with(start)).unwrap_or_else(|| panic!("{start}: {script}"));
            string_of(line.strip_prefix(start).unwrap().strip_suffix(end).unwrap()).unwrap_or_else(|| panic!("{line} is not one string"))
        };
        assert_eq!(of("$c = [Environment]::ExpandEnvironmentVariables(", ")"), program, "{script}");
        let words = if rest.is_empty() { "it's \u{2018}x".to_string() } else { format!("{rest} it's \u{2018}x") };
        assert_eq!(of("$i.Arguments = ", ""), words, "{script}");
        // And nothing but the lines of the script is in it: no line that a command could have made.
        assert!(script.lines().all(|line| !line.contains("calc") || line.starts_with("$c = ") || line.starts_with("$i.Arguments = ")), "{script}");
    }
}

fn kept(current: Option<&str>, previous: Option<&str>, versions: &[&str]) -> There {
    let file = |build: &&str| format!("cursio-{build}");
    There {
        platform: Platform::parse("Windows amd64"),
        current: current.map(|build| file(&build)),
        previous: previous.map(|build| file(&build)),
        versions: versions.iter().map(file).collect(),
    }
}

#[test]
fn the_scripts_of_an_update_are_for_powershell_and_say_what_win_install_keeps() {
    use crate::win_install as install;
    assert_eq!(HOME_DIR, format!(r"%LOCALAPPDATA%\{}", install::UNDER_LOCAL));
    assert!(!install::is_version(".stage-9d8b40f12"), "what is half put there has a name that is no version");
    let plan = plan_update(&kept(Some("d"), Some("c"), &["d", "c", "b", "a"]), "e").unwrap();
    let scripts = [
        look_script(HOME_DIR),
        send_script(HOME_DIR, "9d8b40f12+0f0f0f0", 1234),
        switch_script(HOME_DIR, &plan),
        start_script("cursio.exe", &["--stdio".to_string()]),
    ];
    for script in &scripts {
        assert!(script.starts_with(MARK) && script.is_ascii(), "{script}");
        assert!(!script.contains("sh -c") && !script.contains("uname") && !script.contains("readlink") && !script.contains("$HOME"), "{script}");
        assert!(script.contains(&format!("'{}'", install::EXE)), "{script}");
    }
    let [look, send, switch, _] = &scripts;
    for name in [install::CURRENT, install::PREVIOUS] {
        assert!(look.contains(&format!("'{name}'")), "{name}: {look}");
        assert!(switch.contains(&format!("Point '{name}'")), "{name}: {switch}");
    }
    assert!(look.contains(&format!("'{}'", install::STAMP)) && send.contains(&format!("'{}'", install::STAMP)), "the stamp is the order of the builds");
    assert!(look.contains("'platform Windows '") && look.contains("exit 0"), "{look}");
    // The folder of the builds is the one that `win_install` says, with its variable written out there.
    for script in [look, send, switch] {
        assert!(script.contains(r"$r = [Environment]::ExpandEnvironmentVariables('%LOCALAPPDATA%\Programs\Cursio')"), "{script}");
    }
}

#[test]
fn what_is_sent_is_counted_and_run_before_it_is_renamed_and_sending_switches_nothing() {
    let send = send_script(HOME_DIR, "9d8b40f12+0f0f0f0", 1234);
    let at = |needle: &str| send.find(needle).unwrap_or_else(|| panic!("{needle} is not in {send}"));
    // Kept in a folder of its own, counted, run, and only then made the folder of the build.
    assert!(at("OpenStandardInput") < at("$got -ne 1234") && at("$got -ne 1234") < at("Said $e") && at("Said $e") < at("[IO.Directory]::Move"), "{send}");
    assert!(at(".stage-") < at("OpenStandardInput"), "{send}");
    assert!(send.contains("only $got of 1234 bytes came") && send.contains(&format!("exit {SHORT}")) && send.contains(&format!("exit {NOT_THE_BUILD}")), "{send}");
    assert!(send.contains("$b = '9d8b40f12+0f0f0f0'") && send.contains("if ($s -cne $b)"), "{send}");
    // What is half made is taken away: what an earlier try that broke off left, before this one begins, and on each way out (short, not the build,
    // and anything else that goes wrong).
    assert_eq!(send.matches("Remove-Item -LiteralPath $stage").count(), 4, "{send}");
    assert!(!send.contains("'current'") && !send.contains("'previous'"), "sending does not switch: {send}");
}

#[test]
fn the_switch_checks_the_build_first_and_makes_each_pointer_whole_before_it_is_named() {
    let at = |script: &str, needle: &str| script.find(needle).unwrap_or_else(|| panic!("{needle} is not in {script}"));
    let plan = plan_update(&kept(Some("d"), Some("c"), &["d", "c", "b", "a"]), "e").unwrap();
    let script = switch_script(HOME_DIR, &plan);
    assert!(script.contains("$b = 'e'") && script.contains(&format!("exit {MISSING}")) && script.contains(&format!("exit {NOT_THE_BUILD}")), "{script}");
    assert!(at(&script, "Said $e") < at(&script, "Point 'previous' 'd'"), "{script}");
    assert!(at(&script, "Point 'previous' 'd'") < at(&script, "Point 'current' $b"), "{script}");
    assert!(at(&script, "Point 'current' $b") < at(&script, "Drop 'b'") && at(&script, "Drop 'b'") < at(&script, "Drop 'a'"), "what is old goes after the switch: {script}");
    // A pointer is a new file that is renamed over the old one, and what is current or previous after is never what is dropped.
    assert!(script.contains("[IO.File]::Replace($t, $f, [NullString]::Value)") && script.contains("[IO.File]::Move($t, $f)"), "{script}");
    assert!(script.contains("`r`n") && !script.contains("Set-Content") && !script.contains("Out-File"), "a pointer is one line, with no mark: {script}");
    assert!(script.contains("-eq $n)) { return }"), "{script}");
    // A running program cannot be removed: the build is kept then, and the switch has been made.
    assert!(script.contains("catch {}"), "{script}");
    // Nothing to take away, and no earlier build: no `previous`, and nothing dropped.
    let first = switch_script(HOME_DIR, &plan_update(&There::default(), "a").unwrap());
    assert!(!first.contains("Point 'previous'") && !first.contains("Drop '") && first.contains("Point 'current' $b"), "{first}");
    // A build that was kept and is chosen again is made the newest.
    let again = switch_script(HOME_DIR, &plan_update(&kept(Some("a"), Some("b"), &["b", "a"]), "b").unwrap());
    assert!(again.contains("WriteAllText((Join-Path $d '.kept')") && at(&again, "'.kept'") < at(&again, "Point 'current' $b"), "{again}");
}

#[test]
fn a_name_that_cannot_be_typed_there_is_never_in_a_script() {
    let mut plan = plan_update(&There::default(), "bbb").unwrap();
    plan.build = "b\nb".to_string();
    for script in [switch_script(HOME_DIR, &plan), send_script(HOME_DIR, "b\nb", 1), look_script("C:\\x\ny")] {
        assert!(script.contains(CANNOT_TYPE) && script.contains("exit 2") && !script.contains("Process"), "{script}");
    }
}

#[test]
fn what_look_says_is_read_by_the_planner_as_a_windows_computer() {
    // What `look_script` prints on a PC that keeps three builds, with the line ends of a PowerShell (the test that runs the script says the same).
    let said = "platform Windows amd64\r\ncurrent cursio-eeeeeeee5\r\nprevious cursio-dddddddd4\r\nversion cursio-eeeeeeee5\r\nversion cursio-dddddddd4\r\nversion cursio-cccccccc3\r\n";
    let there = There::parse(said);
    assert_eq!(there.platform, Platform::parse("Windows x86_64"));
    assert_eq!(there.current_build(), Some("eeeeeeee5"));
    assert_eq!(there.previous_build(), Some("dddddddd4"));
    assert_eq!(there.versions, ["cursio-eeeeeeee5", "cursio-dddddddd4", "cursio-cccccccc3"]);
    // One processor has one name, and Windows spells it its own way.
    assert_eq!(Platform::parse("Windows arm64"), Platform::parse("Windows aarch64"));
    assert_eq!(Platform::parse("Windows amd64").unwrap().file(), "cursio-windows-x86_64");
    // An update plans the same for it as for any computer: the third newest is taken away when a fourth is put.
    let plan = plan_update(&there, "ffffffff6").unwrap();
    assert!(plan.send && plan.previous.as_deref() == Some("cursio-eeeeeeee5") && plan.prune == ["cursio-cccccccc3"], "{plan:?}");
}

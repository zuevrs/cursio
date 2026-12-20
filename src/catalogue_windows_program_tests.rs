//! The program of an agent of one's own on a Windows: a path from a drive (`C:\tools\agent.exe`, and `C:\Program Files\Git\bin\bash.exe` with the space in it) is a program there, where a Unix has
//! no use for a `\` in a path. Every test takes the system as a parameter (`check_program_on` and the others that end in `_on`), so that the rule is tried on every system and not only on the one
//! that has it; the twin at the end runs the real shells of this system with the line that is typed.

use super::*;

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn own_agent(command: &str, args: &[&str]) -> AcpAgentConfig {
    AcpAgentConfig { name: "Spaced".to_string(), command: command.to_string(), args: strings(args), ..Default::default() }
}

const WITH_SPACES: &str = r"C:\Program Files\Git\bin\bash.exe";

#[test]
fn a_path_from_a_drive_is_a_program_where_the_system_is_a_windows_and_none_where_it_is_not() {
    for path in [
        r"C:\tools\agent.exe",
        WITH_SPACES,
        r"C:\Program Files (x86)\Agent\agent.exe",
        r"c:\Users\O'Brien\bin\agent.cmd",
        r"E:\a b\c d\agent",
        r"C:\tools/agent.exe",
        r"C:\tools\agent.exe -x",
    ] {
        assert_eq!(check_program_on(path, true), Ok(()), "{path}");
        assert!(check_program_on(path, false).is_err(), "{path}: a system that is no Windows has no use for it");
    }
    // What was a program before is one on both, and the same.
    for word in ["agent", "my-agent", "/opt/bin/agent", "~/bin/agent", "agent.py", "C:/tools/agent.exe", "D:/Tools/agent"] {
        assert_eq!(check_program_on(word, true), Ok(()), "{word}");
        assert_eq!(check_program_on(word, false), Ok(()), "{word}");
    }
}

#[test]
fn a_place_of_the_network_a_path_without_a_drive_and_a_dot_dot_are_refused_on_every_system() {
    for word in [
        r"\\server\share\agent.exe",
        r"\\?\C:\tools\agent.exe",
        r"tools\agent.exe",
        r".\agent.exe",
        r"..\agent.exe",
        r"C:\tools\..\agent.exe",
        r"C:\..\agent.exe",
        r"C:\",
        r"C:\tools\",
        "..",
        "a/../b",
    ] {
        for windows in [true, false] {
            assert!(check_program_on(word, windows).is_err(), "{word:?} on windows={windows}");
        }
    }
}

#[test]
fn nothing_for_a_shell_gets_through_a_path_from_a_drive() {
    for word in [
        r"C:\tools\agent.exe;calc",
        r"C:\tools\agent.exe & calc",
        r"C:\tools\agent.exe | more",
        r"C:\tools\agent.exe > out",
        r"C:\tools\$HOME\agent.exe",
        "C:\\tools\\`id`\\agent.exe",
        "C:\\tools\\\"agent.exe",
        r"C:\tools\%PATH%\agent.exe",
        r"C:\tools\agent!.exe",
        r"C:\tools\a^b.exe",
        r"C:\tools\a*.exe",
        r"C:\tools\a?.exe",
        r"C:\tools\a=b.exe",
        r"C:\tools\[a]\agent.exe",
        r"C:\tools\{a}\agent.exe",
        "C:\\tools\\\u{201d}agent.exe",
        "C:\\tools\\agent.exe\n",
        "C:\\tools\\a\u{0}gent.exe",
        r"C:\tools\\agent.exe",
        r"C:\tools:stream\agent.exe",
        r"C:\tools\agent.exe ",
        r" C:\tools\agent.exe",
    ] {
        for windows in [true, false] {
            assert!(check_program_on(word, windows).is_err(), "{word:?} on windows={windows}");
        }
    }
}

#[test]
fn what_a_windows_says_of_a_program_that_is_refused_is_its_own_and_every_other_refusal_is_the_same_on_both() {
    for word in ["a;b", r"tools\agent.exe", r"\\server\share\agent.exe", "$HOME/x"] {
        let on_windows = check_program_on(word, true).unwrap_err();
        let on_a_unix = check_program_on(word, false).unwrap_err();
        assert_ne!(on_windows, on_a_unix, "{word:?}: a Windows has the path from a drive to say");
    }
    let long = "x".repeat(MOST_WORD + 1);
    for word in ["", long.as_str(), "-x", "a=b"] {
        assert_eq!(check_program_on(word, true), check_program_on(word, false), "{word:?}");
    }
    // The words move with the system and not with the word: one text for every word that a system refuses for its letters.
    assert_eq!(check_program_on("a;b", true), check_program_on(r"tools\agent.exe", true));
    assert_eq!(check_program_on("a;b", false), check_program_on(r"tools\agent.exe", false));
}

#[test]
fn a_line_that_begins_with_a_path_from_a_drive_is_split_where_the_system_is_a_windows() {
    assert_eq!(split_command_line_on(r"C:\tools\agent.exe --acp", true), Ok(strings(&[r"C:\tools\agent.exe", "--acp"])));
    assert_eq!(split_command_line_on(r"D:/tools/agent.exe --acp", true), Ok(strings(&["D:/tools/agent.exe", "--acp"])));
    assert_eq!(
        split_command_line_on(r"C:\tools\agent.exe --name 'two words' --config C:\cfg\a.toml", true),
        Ok(strings(&[r"C:\tools\agent.exe", "--name", "two words", "--config", r"C:\cfg\a.toml"]))
    );
    assert_eq!(split_command_line_on(r"agent --config C:\cfg\a.toml", true), Ok(strings(&["agent", "--config", r"C:\cfg\a.toml"])), "a word that is not the first and begins with a drive is a path too");
    // Where the system is no Windows, a `\` that is not in quotes is for a shell, and the line is refused as it was.
    assert!(split_command_line_on(r"C:\tools\agent.exe --acp", false).is_err());
    // A path in quotes is read the same by both: the quotes were always the way to say it.
    for windows in [true, false] {
        assert_eq!(split_command_line_on(&format!("\"{WITH_SPACES}\" --login -i"), windows), Ok(strings(&[WITH_SPACES, "--login", "-i"])), "windows={windows}");
    }
}

#[test]
fn a_backslash_that_is_not_in_a_word_that_begins_with_a_drive_is_still_a_line_for_a_shell() {
    for line in [r"tools\agent.exe --acp", r"agent --acp a\b", r"agent C:x\y", r"a\b", r"\\server\share\agent.exe", r".\agent", r"agent \C:\x", r"agent -C:\x"] {
        assert!(split_command_line_on(line, true).is_err(), "{line:?}");
    }
    // And what a shell does with the rest of a line is as refused as it was, after a path from a drive too.
    for line in [r"C:\tools\agent.exe; calc", r"C:\tools\agent.exe | more", r"C:\tools\agent.exe $HOME", r"C:\tools\agent.exe `id`", r"C:\tools\$x\agent.exe", r"C:\tools\agent.exe > out"] {
        assert!(split_command_line_on(line, true).is_err(), "{line:?}");
    }
}

#[test]
fn the_form_the_line_of_a_program_and_the_file_of_the_config_take_the_same_path_from_a_drive() {
    let quoted = format!("\"{WITH_SPACES}\" --login -i");
    // The form of an agent of one's own.
    let form = from_form_on(true, "Git Bash", &quoted, "", &[]).expect("the form takes it");
    assert_eq!((form.command.as_str(), form.args.clone()), (WITH_SPACES, strings(&["--login", "-i"])));
    assert_eq!(from_form_on(true, "Agent", r"C:\tools\agent.exe --acp", "", &[]).map(|form| form.command), Ok(r"C:\tools\agent.exe".to_string()), "no quote is needed where there is no space");
    assert!(from_form_on(false, "Git Bash", &quoted, "", &[]).is_err());
    assert!(from_form_on(false, "Agent", r"C:\tools\agent.exe --acp", "", &[]).is_err());
    // The line of the program of an agent that Cursio knows by name.
    assert_eq!(program_words_on(true, &quoted), Ok(strings(&[WITH_SPACES, "--login", "-i"])));
    assert!(program_words_on(false, &quoted).is_err());
    // The `[[acp_agent]]` of the config file.
    let own = own_agent(WITH_SPACES, &["--login", "-i"]);
    let entry = from_config_on(true, &own).expect("the config takes it");
    assert_eq!((entry.needs.as_str(), entry.command.clone()), (WITH_SPACES, strings(&[WITH_SPACES, "--login", "-i"])));
    assert!(from_config_on(false, &own).is_err());
    // What each of the three refuses on a Windows is what `check_program_on` refuses.
    for bad in [r"\\server\share\agent.exe", r"tools\agent.exe", r"C:\x\..\agent.exe", r"C:\x\$HOME\agent.exe"] {
        assert!(from_config_on(true, &own_agent(bad, &[])).is_err(), "{bad}");
        assert!(program_words_on(true, &format!("\"{bad}\" --acp")).is_err(), "{bad}");
        assert!(from_form_on(true, "Agent", &format!("\"{bad}\" --acp"), "", &[]).is_err(), "{bad}");
    }
}

#[test]
fn a_path_from_a_drive_is_typed_in_double_quotes_on_a_windows_and_every_other_word_is_quoted_as_it_was() {
    let mut entry = from_config_on(true, &own_agent(WITH_SPACES, &["--login"])).unwrap();
    let on_windows = entry.start_line_on(true);
    assert!(on_windows.ends_with(&format!(" -- \"{WITH_SPACES}\" --login")), "{on_windows}");
    // The words after the `--` read back, as a line, as the words they were.
    let after = &on_windows[on_windows.find(" -- ").unwrap() + 4..];
    assert_eq!(split_command_line_on(after, true), Ok(strings(&[WITH_SPACES, "--login"])));
    // A system that is no Windows quotes what it always quoted, in single quotes.
    assert!(entry.start_line_on(false).contains(&format!(" -- '{WITH_SPACES}' --login")), "{}", entry.start_line_on(false));
    // A drive path with no space and a `\` is not plain either: a Git Bash would take the `\` away.
    assert_eq!(shell_word_on(r"C:\tools\agent.exe", true), "\"C:\\tools\\agent.exe\"");
    assert_eq!(shell_word_on(r"C:\Users\O'Brien\agent.exe", true), "\"C:\\Users\\O'Brien\\agent.exe\"", "an apostrophe is written one way for a POSIX shell and another for PowerShell: double quotes need none");
    assert_eq!(shell_word_on(r"C:\tools\agent.exe", false), "'C:\\tools\\agent.exe'");
    // What was plain stays plain and every word that is no path from a drive is as it was on a Windows too.
    assert_eq!(shell_word_on("C:/tools/agent.exe", true), "C:/tools/agent.exe");
    assert_eq!(shell_word_on("two words", true), "'two words'");
    assert_eq!(shell_word_on("it's", true), "'it'\\''s'");
    assert_eq!(shell_word_on("", true), "''");
    assert_eq!(shell_word_on(r"tools\agent.exe", true), "'tools\\agent.exe'");
    // A path that a double quote does not keep whole in every shell is put in single quotes, as any other word.
    for word in [r"C:\a$b\x.exe", "C:\\a`b\\x.exe", r"C:\100%\x.exe", r"C:\hi!\x.exe", r"C:\dir\", "C:\\\u{201d}x\\y.exe"] {
        assert!(shell_word_on(word, true).starts_with('\''), "{word:?}: {}", shell_word_on(word, true));
    }
    // The folder that a chat opens in is a word of the same line.
    entry.cwd = Some(r"C:\Users\me\My Projects".to_string());
    assert!(entry.start_line_on(true).contains(" --cwd \"C:\\Users\\me\\My Projects\" "), "{}", entry.start_line_on(true));
}

#[test]
fn the_folder_that_a_chat_opens_in_is_typed_without_the_backslash_that_ends_it_so_that_every_shell_hands_it_on_whole() {
    let mut entry = from_config_on(true, &own_agent(r"C:\tools\agent.exe", &[])).unwrap();
    for (folder, typed) in [
        // A `\` at the end is no part of the folder's name. Windows PowerShell 5.1 puts a word with a space in it in `"` itself and so reads that `\` as the escape of the quote that closes it
        // (`C:\My Projects"`, and the rest of the line in the same word), and `cmd` has no single quote, which is what a word that ends in a `\` was typed in.
        (r"C:\Users\me\My Projects\", "\"C:\\Users\\me\\My Projects\""),
        (r"C:\Users\me\My Projects\\", "\"C:\\Users\\me\\My Projects\""),
        (r"C:\Проекты\Мой проект\", "\"C:\\Проекты\\Мой проект\""),
        (r"C:\Проекты\Мой проект", "\"C:\\Проекты\\Мой проект\""),
        // What has no `\` at its end is as it was, and so is a `/`, which no shell reads as an escape in a quote.
        ("D:/My Projects/", "\"D:/My Projects/\""),
        (r"C:\Users\me\work", "\"C:\\Users\\me\\work\""),
        // The root of a drive keeps its `\`: `C:` is the folder that the drive was last in.
        (r"C:\", "'C:\\'"),
    ] {
        entry.cwd = Some(folder.to_string());
        let line = entry.start_line_on(true);
        assert!(line.contains(&format!(" --cwd {typed} -- ")), "{folder:?}: {line}");
    }
    // A system that is no Windows has no such folder and writes what it always wrote.
    entry.cwd = Some("/home/me/My Projects/".to_string());
    assert!(entry.start_line_on(false).contains(" --cwd '/home/me/My Projects/' -- "), "{}", entry.start_line_on(false));
}

#[test]
fn the_names_that_have_no_system_in_them_ask_the_system_that_runs_the_tests() {
    let path = r"C:\Program Files\Git\bin\bash.exe";
    assert_eq!(check_program(path).is_ok(), cfg!(windows));
    assert_eq!(split_command_line(r"C:\tools\agent.exe --acp").is_ok(), cfg!(windows));
    assert_eq!(program_words(&format!("\"{path}\" --login")).is_ok(), cfg!(windows));
    let entry = from_config_on(true, &own_agent(path, &[])).unwrap();
    assert_eq!(entry.start_line().contains(&format!("\"{path}\"")), cfg!(windows));
    assert_eq!(from_config(&own_agent(path, &[])).is_ok(), cfg!(windows));
    assert_eq!(from_form("A", &format!("\"{path}\" --acp"), "", &[]).is_ok(), cfg!(windows));
}

/// What the stand-in program says of the words it was given: each in angle brackets on a line of its own.
#[cfg(windows)]
const ARGUMENTS_SOURCE: &str = r#"fn main() { for word in std::env::args().skip(1) { println!("<{word}>"); } }"#;

/// The shells of this Windows that a pane may have, by their files: Windows PowerShell and `cmd` are in every one, and a Git Bash where there is one.
#[cfg(windows)]
fn shells_of_this_pc() -> Vec<std::path::PathBuf> {
    use crate::testkit::stage_windows::{git_bash, system_program};
    let mut shells = vec![system_program(r"WindowsPowerShell\v1.0\powershell.exe"), system_program("cmd.exe")];
    shells.extend(git_bash());
    shells.retain(|shell| shell.is_file());
    shells
}

#[cfg(windows)]
#[test]
fn on_windows_the_line_that_is_typed_hands_the_program_its_path_with_the_spaces_in_it_as_one_word_in_every_shell() {
    use crate::testkit::scratch::Scratch;
    use std::os::windows::process::CommandExt as _;
    let root = Scratch::new("drive-path-typed");
    let Some(stand_in) = crate::testkit::stage_windows::built(&root.join("bin"), "cursio-stand-in.exe", "catalogue-arguments", ARGUMENTS_SOURCE) else { return };
    let program = root.join("Program Files (x86)").join("My Agent").join("agent.exe");
    let path = program.to_string_lossy().into_owned();
    let entry = from_config_on(true, &own_agent(&path, &["--login"])).expect("the config takes a path from a drive");
    let line = entry.start_line_on(true);
    let shells = shells_of_this_pc();
    assert!(shells.len() >= 2, "PowerShell and cmd are in every Windows: {shells:?}");
    for shell in shells {
        let typed = crate::os_shell::with_bin_for(&shell, &line);
        let mut command = crate::os_exec::command(&shell);
        command.env("CURSIO_BIN", &stand_in).stdin(std::process::Stdio::null());
        if shell.file_name().is_some_and(|name| name.eq_ignore_ascii_case("cmd.exe")) {
            // As typed at its prompt: `/S` takes the quotes that are round the line and leaves the ones in it.
            command.args(["/D", "/S", "/C"]).raw_arg(format!("\"{typed}\""));
        } else {
            command.args(crate::os_shell::command_args(&shell));
            crate::os_shell::push_line(&mut command, &shell, &typed);
        }
        let said = command.output().unwrap_or_else(|error| panic!("{} did not start: {error}", shell.display()));
        let words: Vec<String> = String::from_utf8_lossy(&said.stdout).lines().map(str::to_string).collect();
        let path_word = format!("<{path}>");
        let wanted = ["<acp>", "<--name>", "<Spaced>", "<-->", path_word.as_str(), "<--login>"];
        assert_eq!(words, wanted, "{}: it said {:?} and {:?}", shell.display(), String::from_utf8_lossy(&said.stdout), String::from_utf8_lossy(&said.stderr));
    }
}

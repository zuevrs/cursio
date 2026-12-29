//! A line that starts an agent by its bare name in a pane of `cmd` (`launch_line`). `cmd` looks in the folder it is in before it looks in the PATH (`agents::shell_search_tests` watched it), so a project
//! that holds a `codex.cmd` or a `claude.exe` of its own, as a cloned repository may, is run for the agent that was asked for, and a Thread of the same agent, which starts the file that `agents::find` gave,
//! runs another. The line names the chosen file by its path and keeps every word after the program as it was; it is refused where no program was chosen or the path of the chosen one has no spelling for
//! `cmd`; a line of the person's own is as it was. Every shell is tried on every system, and the folder of the project is told by a function of the test's own: no disk is asked, and nothing is started.

use super::*;
use std::path::{Path, PathBuf};

const CMD: &str = r"C:\Windows\System32\cmd.exe";
const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

/// The file of the shim of Codex and the one of Claude Code, for a person whose name has a space and Russian letters in it.
const CODEX: &str = r"C:\Users\Иван Петров\AppData\Roaming\npm\codex.cmd";
const CLAUDE: &str = r"C:\Users\Иван Петров\.local\bin\claude.exe";

/// What a computer has: the two agents, and nothing else that a line names.
fn found(name: &str) -> Option<PathBuf> {
    match name {
        "codex" => Some(PathBuf::from(CODEX)),
        "claude" => Some(PathBuf::from(CLAUDE)),
        _ => None,
    }
}

/// A computer where no program of the PATH is chosen for any name.
fn nothing_chosen(_name: &str) -> Option<PathBuf> {
    None
}

/// A project that holds a `codex` of its own.
fn holds_codex(name: &str) -> bool {
    name == "codex"
}

/// A project that holds every name that is asked about: a name that is no agent's is the person's own all the same.
fn holds_all(_name: &str) -> bool {
    true
}

/// A project that holds none.
fn holds_nothing(_name: &str) -> bool {
    false
}

/// A path as `cmd` is typed it where it has a space or Russian letters in it: in `"`.
fn quoted(file: &str) -> String {
    format!("\"{file}\"")
}

#[test]
fn a_pane_of_cmd_runs_the_chosen_agent_by_its_path_where_the_folder_holds_a_program_of_its_name() {
    let go = |line: &str| launch_line(Path::new(CMD), line, found, holds_codex);
    let codex = quoted(CODEX);
    assert_eq!(go("codex\r"), Ok(format!("{codex}\r")));
    assert_eq!(go("codex resume abc-1\r"), Ok(format!("{codex} resume abc-1\r")));
    assert_eq!(go("codex exec a\r\n"), Ok(format!("{codex} exec a\r\n")), "what ends the line stays");
    // The space before the program, the spaces between the words and the `& exit` that ends a pane with its program are as they were.
    assert_eq!(go("  codex   exec  x  \r"), Ok(format!("  {codex}   exec  x  \r")));
    assert_eq!(go("codex exec a & exit\r"), Ok(format!("{codex} exec a & exit\r")));
    // Each command that `&&` joins is read, and the one that is the person's own is left as it is.
    assert_eq!(go("codex exec a && codex exec b\r"), Ok(format!("{codex} exec a && {codex} exec b\r")));
    assert_eq!(launch_line(Path::new(CMD), "dir && codex x & exit\r", found, holds_all), Ok(format!("dir && {codex} x & exit\r")));
    // An agent whose file is an `.exe` is named by its path as well, and a project that holds the name of another agent changes nothing for this one.
    let claude = quoted(CLAUDE);
    assert_eq!(launch_line(Path::new(CMD), "claude --resume\r", found, holds_all), Ok(format!("{claude} --resume\r")));
    assert_eq!(launch_line(Path::new(CMD), "claude --resume\r", found, holds_codex), Ok("claude --resume\r".to_string()));
    assert_eq!(launch_line(Path::new(CMD), "codex resume abc-1\r", found, holds_nothing), Ok("codex resume abc-1\r".to_string()), "a folder that holds nothing of the name is the line that was always typed");
}

#[test]
fn every_word_after_the_program_is_as_it_was_written_an_empty_one_and_a_quoted_one_among_them() {
    let codex = quoted(CODEX);
    for words in [
        r#"exec "" ''"#,
        r#"exec """#,
        "exec ''",
        r#""a b" 'c d'"#,
        r#""a & b" "x | y" "(z)" 'p > q'"#,
        r#"--cd "C:\My Projects\app" --model gpt-5"#,
        r#"--flag="a b" -p "say ""hi""""#,
        r#"'it''s' "%CD%" a=b,c"#,
    ] {
        let line = format!("codex {words}\r");
        assert_eq!(launch_line(Path::new(CMD), &line, found, holds_codex), Ok(format!("{codex} {words}\r")), "{words}");
    }
}

#[test]
fn a_path_that_cmd_reads_as_one_word_is_written_as_it_is_and_any_other_in_quotes() {
    let plain = |name: &str| Some(PathBuf::from(format!(r"C:\npm\{name}.cmd")));
    assert_eq!(launch_line(Path::new(CMD), "codex x\r", plain, holds_codex), Ok("C:\\npm\\codex.cmd x\r".to_string()));
    // A `&`, a bracket, a `^` and a `!` are `cmd`'s own outside quotes and the program's between them.
    let odd = |name: &str| Some(PathBuf::from(format!(r"C:\a&b (x)\^!\{name}.cmd")));
    assert_eq!(launch_line(Path::new(CMD), "codex x\r", odd, holds_codex), Ok("\"C:\\a&b (x)\\^!\\codex.cmd\" x\r".to_string()));
    // A program on a share.
    let share = |name: &str| Some(PathBuf::from(format!(r"\\server\tools\{name}.cmd")));
    assert_eq!(launch_line(Path::new(CMD), "codex x\r", share, holds_codex), Ok("\\\\server\\tools\\codex.cmd x\r".to_string()));
}

#[test]
fn a_line_of_the_persons_own_is_as_it_was_whatever_the_folder_holds() {
    for line in [
        // Programs that are no agent's: a script of the project, a tool, a command of `cmd`.
        "build --all\r",
        "npm install\r",
        "make\r",
        "set X=1\r",
        "echo codex\r",
        // More than one plain command, or a command that is not plain.
        "codex | more\r",
        "codex > out.txt\r",
        "codex a & dir\r",
        "dir & codex a\r",
        "(codex a)\r",
        // A program named by a quote, a way, an ending or a variable.
        "\"codex\" x\r",
        ".\\codex x\r",
        "codex.exe x\r",
        "C:\\tools\\codex.cmd x\r",
        "\"%CURSIO_BIN%\" acp --name \"x\" -- codex\r",
        "%CURSIO_BIN% acp\r",
        // No line at all.
        "\r",
        "\r\n",
        "",
    ] {
        assert_eq!(launch_line(Path::new(CMD), line, found, holds_all), Ok(line.to_string()), "{line:?}");
    }
}

#[test]
fn the_folder_is_asked_about_the_name_of_an_agent_and_about_nothing_else() {
    let asked = std::cell::RefCell::new(Vec::<String>::new());
    let held = |name: &str| {
        asked.borrow_mut().push(name.to_string());
        true
    };
    for line in ["build --all\r", "npm install && dir\r", "codex | more\r", "\"codex\" x\r", ".\\codex x\r", "codex.exe x\r"] {
        let _ = launch_line(Path::new(CMD), line, found, &held);
    }
    assert!(asked.borrow().is_empty(), "the disk of a project is read for the name of an agent only: {:?}", asked.borrow());
    let _ = launch_line(Path::new(CMD), "dir && codex x && claude y\r", found, &held);
    assert_eq!(*asked.borrow(), ["codex", "claude"]);
}

#[test]
fn a_line_is_refused_where_the_folder_holds_the_program_of_an_agent_and_none_was_chosen_or_the_chosen_one_has_no_spelling() {
    let go = |line: &str| launch_line(Path::new(CMD), line, nothing_chosen, holds_all);
    assert_eq!(go("claude --version\r"), Err(Refused::NoneChosen("claude".to_string())));
    assert_eq!(go("dir && codex x\r"), Err(Refused::NoneChosen("codex".to_string())), "any command of the line");
    // The folder holds no program of the name: `cmd` goes to the PATH, as it did, and the line is as it was.
    assert_eq!(launch_line(Path::new(CMD), "claude --version\r", nothing_chosen, holds_nothing), Ok("claude --version\r".to_string()));
    // A program of the project that is no agent's, chosen or not, is the person's own.
    assert_eq!(go("build --all\r"), Ok("build --all\r".to_string()));
    // The chosen file is at a path that `cmd` can not be given: a `%` that `cmd` reads between quotes too, a `"`, a way that is not from a drive or a share, a control character.
    for file in [r"C:\100%\codex.cmd", r#"C:\a"b\codex.cmd"#, r"npm\codex.cmd", "codex.cmd", r"C:codex.cmd", r"\codex.cmd", "C:\\tools\\co\u{7}dex.cmd"] {
        let chosen = |_: &str| Some(PathBuf::from(file));
        assert_eq!(launch_line(Path::new(CMD), "codex x\r", chosen, holds_codex), Err(Refused::NoSpelling(file.to_string())), "{file:?}");
    }
}

#[test]
fn a_refusal_says_which_program_and_which_path() {
    let why = Refused::NoneChosen("claude".to_string()).why();
    assert!(why.contains("claude") && why.contains("PATH"), "{why}");
    let why = Refused::NoSpelling(r"C:\100%\codex.cmd".to_string()).why();
    assert!(why.contains(r"C:\100%\codex.cmd"), "{why}");
}

#[test]
fn every_other_shell_has_the_line_that_start_line_in_folder_has() {
    for shell in [PWSH, WINDOWS_POWERSHELL, GIT_BASH, "/bin/zsh", "bash"] {
        for line in ["codex resume abc-1\r", "claude --resume\r", "codex | more\r", "\"C:\\Program Files\\x\\agent.exe\" --acp\r", "build --all\r"] {
            let shell = Path::new(shell);
            assert_eq!(launch_line(shell, line, found, holds_all), Ok(start_line_in_folder(shell, line, found, holds_all)), "{shell:?}: {line:?}");
        }
    }
    // PowerShell goes on to name a shim by its ending where the folder holds the name, which no refusal and no path is part of.
    assert_eq!(launch_line(Path::new(PWSH), "codex resume abc-1\r", found, holds_codex), Ok("codex.cmd resume abc-1\r".to_string()));
}

#[test]
fn a_line_that_is_given_to_cmd_as_the_argument_of_its_c_has_a_pair_of_quotes_more_where_it_begins_with_one_of_its_own() {
    let go = |line: &str| launch_line_for_c(Path::new(CMD), line, found, holds_codex);
    let codex = quoted(CODEX);
    // The path of the program in quotes and a quote among the words: `cmd /C` would take the first quote and the last off.
    assert_eq!(go("codex exec \"a b\""), Ok(format!("\"{codex} exec \"a b\"\"")));
    assert_eq!(go("codex"), Ok(format!("\"{codex}\"")));
    // A line that was given no path is as it was, one that begins with a quote of the person's own too.
    for line in ["build --all", "claude --version", "\"C:\\Program Files\\x\\agent.exe\" --acp \"a b\"", "codex | more"] {
        assert_eq!(go(line), Ok(line.to_string()), "{line:?}");
    }
    // A path that needs no quotes starts no line with one.
    let plain = |name: &str| Some(PathBuf::from(format!(r"C:\npm\{name}.cmd")));
    assert_eq!(launch_line_for_c(Path::new(CMD), "codex exec \"a b\"", plain, holds_codex), Ok("C:\\npm\\codex.cmd exec \"a b\"".to_string()));
    // Every other shell has the line of `launch_line`.
    for shell in [PWSH, GIT_BASH, "/bin/zsh"] {
        let shell = Path::new(shell);
        assert_eq!(launch_line_for_c(shell, "codex resume abc-1", found, holds_codex), launch_line(shell, "codex resume abc-1", found, holds_codex), "{shell:?}");
    }
}

#[test]
fn a_path_is_given_to_cmd_as_the_text_it_is_where_it_begins_at_a_drive_or_a_share_and_has_no_percent_and_no_quote() {
    for file in [CODEX, CLAUDE, r"C:\Program Files\nodejs\npm.cmd", r"C:/tools/codex.cmd", r"\\server\share\bin\codex.cmd"] {
        assert_eq!(path_for_cmd(Path::new(file)), Ok(file.to_string()), "{file}");
    }
    // A way from the folder that the line is run in is the lookup that the path is there to stop; a root with no file, a `%` and a `"` have no spelling, nor has a control character.
    for file in ["codex.cmd", r"bin\codex.cmd", r"\codex.cmd", "C:codex.cmd", r"C:\", r"C:\100%\codex.cmd", "C:\\a\"b\\codex.cmd", "C:\\a\u{7}b\\codex.cmd"] {
        assert_eq!(path_for_cmd(Path::new(file)), Err(Refused::NoSpelling(file.to_string())), "{file:?}");
    }
}

#[cfg(windows)]
#[test]
fn a_folder_holds_the_name_of_a_program_by_the_files_that_a_windows_runs_and_a_folder_that_is_not_there_holds_nothing() {
    let room = crate::testkit::scratch::Scratch::new("held-in-a-folder");
    let folder = room.create().to_path_buf();
    std::fs::write(folder.join("codex.cmd"), "@exit /b 0\r\n").unwrap();
    std::fs::write(folder.join("claude.exe"), "MZ").unwrap();
    std::fs::write(folder.join("notes.txt"), "text").unwrap();
    let held = held_in(Some(&folder));
    assert!(held("codex") && held("claude"), "the files that a project brings are held by the name of the program");
    assert!(!held("notes") && !held("gemini"), "a text and a program that is not there are not");
    assert!(!held_in(None)("codex"), "no folder holds nothing");
    assert!(!held_in(Some(&folder.join("missing")))("codex"), "a folder that is not there holds nothing");
}

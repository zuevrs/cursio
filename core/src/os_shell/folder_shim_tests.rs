//! The line that starts an agent that npm left a `.cmd` shim for, in a pane that starts in a project (`through_cmd_in`). `cmd` looks in the folder it is in before it looks in the PATH, and
//! PowerShell never does (`agents::shell_search_tests` watched both), so the `cmd /c codex` that a pane of PowerShell is typed would run a `codex.cmd` that the project holds, and a Thread of
//! the same agent, which starts the file that `agents::find` gave, would run the shim of npm: two programs for one agent once the project is switched, and the first of them one that a cloned
//! repository brought. Every shell is tried on every system, and the folder of the project is told by a function of the test's own: no disk is asked.

use super::*;
use std::path::{Path, PathBuf};

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

/// What a computer has: the shims of npm in the folder of a person whose name has a space and Russian letters in it, the `.exe` of Claude Code beside them, and a batch file of the person's own.
fn found(name: &str) -> Option<PathBuf> {
    let npm = r"C:\Users\Иван Петров\AppData\Roaming\npm";
    match name {
        "codex" | "opencode" => Some(PathBuf::from(format!(r"{npm}\{name}.cmd"))),
        "claude" => Some(PathBuf::from(r"C:\Users\Иван Петров\.local\bin\claude.exe")),
        "wrapper" => Some(PathBuf::from(r"C:\tools\wrapper.BAT")),
        _ => None,
    }
}

/// A project that holds a `codex` and a `wrapper` of its own.
fn holds_codex(name: &str) -> bool {
    matches!(name, "codex" | "wrapper")
}

/// A project that holds nothing of the names that `found` has.
fn holds_nothing(_name: &str) -> bool {
    false
}

#[test]
fn a_pane_of_powershell_that_starts_where_the_project_holds_the_name_of_a_shim_has_the_shim_named_by_its_ending_and_not_run_through_cmd() {
    for shell in [PWSH, WINDOWS_POWERSHELL] {
        let shell = Path::new(shell);
        let go = |line: &str| through_cmd_in(shell, line, found, holds_codex);
        // The shim is named by the ending that the disk has, and the words after it are as `cmd /c` has them: a word that `cmd` would read as more than the word is spelt for it.
        assert_eq!(go("codex\r"), "codex.cmd\r", "{shell:?}");
        assert_eq!(go("codex resume abc-1\r"), "codex.cmd resume abc-1\r", "{shell:?}");
        assert_eq!(go("codex 'a&b'\r"), "codex.cmd '\"a&b\"'\r", "{shell:?}");
        assert_eq!(go("codex 'fix the build; ship it'\r"), "codex.cmd 'fix the build; ship it'\r", "{shell:?}");
        assert_eq!(go("codex 'a>b'; exit $LASTEXITCODE\r"), "codex.cmd '\"a>b\"'; exit $LASTEXITCODE\r", "{shell:?}: the line that ends its pane");
        assert_eq!(go("wrapper --x\r"), "wrapper.BAT --x\r", "{shell:?}: a `.BAT` is named as the disk has it");
        // Of the commands that `&&` joins, the one whose name the project holds is named by its ending and the other goes through `cmd` as it did.
        assert_eq!(go("opencode 'x' && codex 'a|b'\r"), "cmd /c opencode 'x'; if ($?) { codex.cmd '\"a|b\"' }\r", "{shell:?}");
        // A shim whose name the project does not hold, a program that is an `.exe`, and one that is not found, are as they were.
        assert_eq!(go("opencode --session ses_1\r"), "cmd /c opencode --session ses_1\r", "{shell:?}");
        for line in ["claude --resume\r", "nothing-here\r"] {
            assert_eq!(go(line), line, "{shell:?}: {line:?}");
        }
    }
}

#[test]
fn the_same_line_follows_the_folder_that_the_pane_starts_in_and_names_no_folder_of_the_computer() {
    let shell = Path::new(WINDOWS_POWERSHELL);
    // One computer and one agent, and two projects: the project that holds nothing of the name has the line that was always typed, and the project that holds it has the shim named by its ending.
    let in_a = through_cmd_in(shell, "codex resume abc-1\r", found, holds_nothing);
    let in_b = through_cmd_in(shell, "codex resume abc-1\r", found, holds_codex);
    assert_eq!(in_a, "cmd /c codex resume abc-1\r");
    assert_eq!(in_b, "codex.cmd resume abc-1\r");
    assert_eq!(in_a, through_cmd_for(shell, "codex resume abc-1\r", found), "a folder that holds nothing of the name is the line that `through_cmd_for` has");
    // Neither line names the folder of npm (a space and Russian letters in it): the file that PowerShell runs for `codex.cmd` is the first one of the PATH, where `agents::find` looks too.
    for line in [&in_a, &in_b] {
        assert!(!line.contains("Иван") && !line.contains('\\'), "{line:?}");
    }
    // The line of a pane is the one of `start_line_for` where the folder holds nothing, and it still has the call operator in front of a line that begins in quotes.
    for line in ["codex resume abc-1\r", "\"C:\\Program Files\\x\\agent.exe\" --acp\r"] {
        assert_eq!(start_line_in_folder(shell, line, found, holds_nothing), start_line_for(shell, line, found), "{line:?}");
    }
    assert_eq!(start_line_in_folder(shell, "codex resume abc-1\r", found, holds_codex), "codex.cmd resume abc-1\r");
    assert_eq!(start_line_in_folder(shell, "\"C:\\Program Files\\x\\agent.exe\" --acp\r", found, holds_codex), "& \"C:\\Program Files\\x\\agent.exe\" --acp\r");
}

#[test]
fn a_folder_that_holds_a_program_changes_no_line_of_a_shell_that_is_not_started_by_cmd_for_a_shim() {
    // `cmd` takes a line as the person's, as it did, and a POSIX shell looks in no folder of its own for a name.
    for shell in [CMD, "/bin/zsh", "bash"] {
        for line in ["codex\r", "codex resume abc-1\r", "claude\r"] {
            assert_eq!(through_cmd_in(Path::new(shell), line, found, holds_codex), line, "{shell}: {line:?}");
        }
    }
    // A Git Bash names the file by its ending with or without such a folder, and looks in no folder of its own either.
    assert_eq!(through_cmd_in(Path::new(GIT_BASH), "codex resume abc-1\r", found, holds_nothing), "codex.cmd resume abc-1\r");
    assert_eq!(through_cmd_in(Path::new(GIT_BASH), "codex resume abc-1\r", found, holds_codex), "codex.cmd resume abc-1\r");
}

#[test]
fn the_folder_of_the_project_is_asked_about_the_program_of_a_shim_in_powershell_and_about_nothing_else() {
    let asked = std::cell::RefCell::new(Vec::<String>::new());
    let held = |name: &str| {
        asked.borrow_mut().push(name.to_string());
        false
    };
    let (shim, exe, not_found) = ("codex\r", "claude --resume\r", "nothing-here\r");
    for line in [exe, not_found, "codex | more\r", "\"$CURSIO_BIN\" acp -- codex\r", "& 'C:\\npm\\codex.cmd'\r"] {
        assert_eq!(through_cmd_in(Path::new(PWSH), line, found, &held), line, "{line:?}");
    }
    for shell in [CMD, "/bin/zsh"] {
        assert_eq!(through_cmd_in(Path::new(shell), shim, found, &held), shim, "{shell}");
    }
    assert!(asked.borrow().is_empty(), "the disk of a project is read for the shim of PowerShell only: {:?}", asked.borrow());
    assert_eq!(through_cmd_in(Path::new(PWSH), shim, found, &held), "cmd /c codex\r");
    assert_eq!(*asked.borrow(), ["codex"]);
}

#[test]
fn a_program_is_named_by_the_ending_of_its_file_in_the_case_that_the_disk_has_it() {
    assert_eq!(named_by_its_ending("codex a b\r", "codex", Path::new(r"C:\npm\codex.cmd")).as_deref(), Some("codex.cmd a b\r"));
    assert_eq!(named_by_its_ending("  wrapper", "wrapper", Path::new(r"C:\tools\wrapper.BAT")).as_deref(), Some("  wrapper.BAT"));
    // Russian letters in the name of the program: the place where the word is found is the start of a letter.
    assert_eq!(named_by_its_ending("агент --x", "агент", Path::new(r"C:\npm\агент.cmd")).as_deref(), Some("агент.cmd --x"));
    // A line that does not hold the word is left to the caller, which keeps the line that goes through `cmd`.
    assert_eq!(named_by_its_ending("codex", "pi", Path::new(r"C:\npm\pi.cmd")), None);
}

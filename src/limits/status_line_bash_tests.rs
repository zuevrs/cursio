//! Which bash the status line of the person goes to on Windows (`original_shell_in`, `bash_by`, `git_bash_in`), how a line that was written for bash is told from one that was not
//! (`looks_posix`), and the saved line that `cursio doctor` is made from (`posix_original`): all of it from folders and lines that a test makes, so that a Mac holds it as a Windows does.
//!
//! Nothing here asks the PATH, Git or the environment of the computer but the two tests that are `cfg(windows)` (`git_bash` and `original_bash` themselves).

use super::{
    bash_by, first_word, git_bash_in, is_wsl_launcher, looks_posix, original_shell_in, posix_original, run_line_in, ORIGINAL_FILE,
};
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// An empty file `file` (its folders made): the place of a program that is only looked for and never run.
fn touch(file: &Path) -> PathBuf {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, b"").unwrap();
    file.to_path_buf()
}

/// A `bash` in `dir` for the look along a PATH to take: on a Unix a program (a file with a mode that runs), on Windows a `bash.exe`, which is a program there by its name.
fn a_bash_in(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    #[cfg(unix)]
    {
        crate::testkit::stage::executable(&dir.join("bash"), "#!/bin/sh\n")
    }
    #[cfg(windows)]
    {
        touch(&dir.join("bash.exe"))
    }
}

/// What the stand-in of a bash on Windows is: a program that prints how it was started, the number of its arguments, the arguments and what it was given to read.
#[cfg(windows)]
const STAND_IN: &str = r#"fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut input = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut input);
    println!("bash {}|{}|{}", args.len(), args.join("|"), input.trim());
}
"#;

/// A program called `bash` in `dir` that prints how it was started, as `bash 2|-c|LINE|INPUT`: a script on a Unix, a small program on Windows (None, with a line that says so, where
/// the compiler that builds the tests cannot be started).
fn a_stand_in_bash(dir: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        std::fs::create_dir_all(dir).unwrap();
        let program = crate::testkit::stage::executable(&dir.join("bash"), "#!/bin/sh\nprintf '%s\\n' \"bash $#|$1|$2|$(cat)\"\n");
        crate::testkit::stage::first_run(&program);
        Some(program)
    }
    #[cfg(windows)]
    {
        let program = crate::testkit::stage_windows::built(dir, "bash.exe", "stand_in_bash", STAND_IN)?;
        crate::testkit::stage_windows::first_run(&program);
        Some(program)
    }
}

#[test]
fn a_line_is_told_to_be_written_for_bash_by_its_look_and_a_line_for_the_shells_of_windows_is_not() {
    let for_bash = [
        "bash ~/.claude/statusline.sh",
        "bash -c 'echo hi'",
        "sh ~/bin/status.sh",
        "/bin/bash /home/me/status.sh",
        "\"C:\\Program Files\\Git\\bin\\bash.exe\" status.sh",
        "bash.exe status.sh",
        "  bash status.sh",
        "~/.claude/statusline.sh",
        "./status.sh",
        "node ~/.claude/status.js",
        "node status.js --home=~/x",
        "echo \"~/x\"",
        "echo \"$(date +%H:%M)\"",
        "cat | jq -r .model.display_name",
        "jq -r .model.display_name",
        "JQ .x",
        "echo hi | tr a-z A-Z",
    ];
    for line in for_bash {
        assert!(looks_posix(line), "written for bash: {line:?}");
    }
    let not_for_bash = [
        "powershell -File x.ps1",
        "powershell.exe -NoProfile -File C:\\Users\\me\\status.ps1",
        "pwsh -NoProfile -Command \"Get-Date | Out-String\"",
        "\"C:\\Program Files\\PowerShell\\7\\pwsh.exe\" -File x.ps1",
        "cmd /c status.cmd",
        "C:\\tools\\status.cmd",
        "C:\\tools\\status.bat --x",
        "C:\\tools\\status.ps1",
        "& 'C:\\tools\\status.exe' | Out-String",
        "C:\\tools\\agent.exe --json",
        "node C:\\Users\\me\\status.js",
        "shellcheck x.sh",
        "bashful --x",
        "shx",
        "jqx .y",
        "C:\\tools\\jqx.exe",
        "echo ~",
        "echo a~/b",
        "echo $HOME",
        "",
        "   ",
    ];
    for line in not_for_bash {
        assert!(!looks_posix(line), "not written for bash: {line:?}");
    }
}

#[test]
fn a_hostile_line_is_no_panic_and_a_long_one_is_told_as_fast_as_a_short_one() {
    // A quote that is never closed, a line of one quote, a mark that makes a word read the other way round, a letter of two bytes before the mark, and a pipe among the letters of another script.
    let one_letter_of_two_bytes = "\u{e9}~/";
    let strange = ["\"", "'", "\"\"", "\"unclosed bash", "'unclosed ~/x", "\u{0}", "\u{202e}bash", "$", "$(", "|", "&", " & ", one_letter_of_two_bytes, "\u{65e5}\u{672c}\u{8a9e} | jq"];
    let told: Vec<bool> = strange.iter().map(|line| looks_posix(line)).collect();
    assert_eq!(told[..3], [false, false, false], "a quote and nothing in it names nothing");
    assert!(told[8], "a command substitution is the mark of a POSIX shell where it begins");
    assert!(!told[12], "a mark that follows a letter is the end of a word and no home: {one_letter_of_two_bytes:?}");
    assert!(told[13], "a pipe to jq is told among the letters of any script");
    // Half a megabyte of marks that are no home (each follows a letter) is read to its end and is none; the same with a home at its end is one.
    let long = "a~/".repeat(200_000);
    assert!(!looks_posix(&long));
    assert!(looks_posix(&format!("{long} ~/x")));
    // The first word is cut at a boundary of a letter whatever letters it has.
    assert_eq!(first_word("\u{201c}\u{e9}\u{e9}\" x"), "\u{201c}\u{e9}\u{e9}\"");
    assert_eq!(first_word("\"\u{e9}\u{e9}\" x"), "\u{e9}\u{e9}");
    assert_eq!(first_word("   "), "");
}

#[test]
fn the_bash_of_a_git_in_the_usual_place_is_found_in_a_folder_with_a_space_and_nothing_where_there_is_no_setup() {
    let root = Scratch::new("status line bash places");
    root.create();
    // The setup of Git for Windows below a folder with a space in its name, as `win_git::folders` lists its `cmd` folder.
    let git_root = root.join("Program Files").join("Git");
    let cmd = git_root.join("cmd");
    std::fs::create_dir_all(&cmd).unwrap();
    assert_eq!(git_bash_in(std::slice::from_ref(&cmd), &[]), None, "no bash below the root, no bash");
    let bash = touch(&git_root.join("bin").join("bash.exe"));
    assert_eq!(git_bash_in(std::slice::from_ref(&cmd), &[]), Some(bash.clone()), "the setup that is there is looked in without git or the PATH");
    let nowhere = root.join("Not There").join("Git").join("cmd");
    assert_eq!(git_bash_in(&[nowhere.clone(), cmd.clone()], &[]), Some(bash), "a place that has no setup is passed by");
    assert_eq!(git_bash_in(&[nowhere], &[]), None);
    assert_eq!(git_bash_in(&[], &[]), None, "no place, no bash");
}

#[test]
fn the_launcher_of_wsl_is_told_by_the_folder_it_stands_in_and_the_path_gives_the_first_bash_that_is_not_it() {
    let root = Scratch::new("status line bash wsl");
    root.create();
    // WSL's `bash.exe` is in the system's own folder (under any of its three names, and however the letters are cased) or is the alias that the Store keeps.
    let launchers: Vec<PathBuf> = [
        root.join("Windows").join("System32"),
        root.join("Win10").join("SYSTEM32"),
        root.join("Windows").join("Sysnative"),
        root.join("Windows").join("SysWOW64"),
        root.join("Users").join("me").join("AppData").join("Local").join("Microsoft").join("WindowsApps"),
    ]
    .iter()
    .map(|folder| a_bash_in(folder))
    .collect();
    for launcher in &launchers {
        assert!(is_wsl_launcher(launcher), "{}", launcher.display());
    }
    let dirs_of = |files: &[PathBuf]| -> Vec<PathBuf> { files.iter().map(|file| file.parent().unwrap().to_path_buf()).collect() };
    assert_eq!(git_bash_in(&[], &dirs_of(&launchers)), None, "a PATH that has only the launcher of WSL has no bash");
    // A folder whose name only begins like the system's is no system folder, and a bash there is a bash.
    let msys = a_bash_in(&root.join("msys64").join("usr").join("bin"));
    let tools = a_bash_in(&root.join("tools").join("system32-tools"));
    assert!(!is_wsl_launcher(&msys) && !is_wsl_launcher(&tools));
    // The first that is not the launcher, in the order of the PATH (what `where bash` lists), wherever the launcher stands in it.
    let mut path = dirs_of(&launchers);
    path.extend(dirs_of(&[msys.clone(), tools.clone()]));
    assert_eq!(git_bash_in(&[], &path), Some(msys.clone()), "the order of the PATH is the order of the choice, and the launchers before it are passed by");
    let mut swapped = dirs_of(&[tools.clone(), msys.clone()]);
    swapped.extend(dirs_of(&launchers));
    assert_eq!(git_bash_in(&[], &swapped), Some(tools), "the other way round, the other is first, and the launchers after it are not asked");
    // A setup of Git that is there comes before the PATH.
    let cmd = root.join("Program Files").join("Git").join("cmd");
    std::fs::create_dir_all(&cmd).unwrap();
    let git_bash = touch(&root.join("Program Files").join("Git").join("bin").join("bash.exe"));
    assert_eq!(git_bash_in(&[cmd], &dirs_of(&[msys])), Some(git_bash), "the usual place of Git first, then the PATH");
}

#[test]
fn the_wider_look_is_asked_only_where_the_switch_is_on_and_no_bash_was_told() {
    let told = Some(PathBuf::from("told"));
    let asked = std::cell::Cell::new(0);
    let wider = || {
        asked.set(asked.get() + 1);
        Some(PathBuf::from("wider"))
    };
    // Off: what was found before is all there is, whether it found one or not, and the wider look is not even asked.
    assert_eq!(bash_by(false, None, wider), None);
    assert_eq!(bash_by(false, told.clone(), wider), told);
    assert_eq!(asked.get(), 0, "a switch that is off asks nothing");
    // On: what was told still comes first and the wider look is not asked for it; where nothing was told it is the wider look's.
    assert_eq!(bash_by(true, told.clone(), wider), told);
    assert_eq!(asked.get(), 0);
    assert_eq!(bash_by(true, None, wider), Some(PathBuf::from("wider")));
    assert_eq!(asked.get(), 1);
}

#[test]
fn a_line_goes_to_the_bash_that_was_found_as_it_was_written_and_else_to_the_shell_of_the_pane_spelt_for_it() {
    let line = "\"C:\\Program Files\\x.exe\" --a | jq .";
    let bash = PathBuf::from("bash-that-was-found");
    let (shell, said) = original_shell_in(line, Some(bash.clone()), || panic!("the shell of the pane is asked for only where there is no bash")).expect("a bash is given the line");
    assert_eq!((shell, said.as_str()), (bash, line), "a bash reads the line as the person wrote it: no call operator, whatever it begins with");
    // No bash: PowerShell reads a line that begins in quotes as a string, and the call operator makes it the command it was meant as; sh reads it as it is.
    let pwsh = PathBuf::from("C:\\Program Files\\PowerShell\\7\\pwsh.exe");
    let (shell, said) = original_shell_in(line, None, || pwsh.clone()).expect("a line that names no agent is given to the shell");
    assert_eq!(shell, pwsh);
    assert_eq!(said, format!("& {line}"));
    let (shell, said) = original_shell_in(line, None, || PathBuf::from("/bin/sh")).expect("a line that names no agent is given to the shell");
    assert_eq!((shell, said.as_str()), (PathBuf::from("/bin/sh"), line));
}

#[test]
fn a_status_line_is_run_by_the_bash_that_the_wider_look_finds_in_a_folder_with_a_space_and_by_the_pane_shell_where_the_switch_is_off() {
    let root = Scratch::new("status line bash runs");
    root.create();
    let folder = root.join("Program Files").join("Git").join("usr").join("bin");
    let Some(stand_in) = a_stand_in_bash(&folder) else { return };
    let line = "echo '$HOME' | jq \"~/x\"; echo done";
    let input = br#"{"model":1}"#;
    let wider = || git_bash_in(&[], std::slice::from_ref(&folder));
    // On: the bash that the PATH has, from the folder that has a space in its name, is what the line is given to, whole and as it was written, with what Claude Code gave on its input.
    let on = bash_by(true, None, wider);
    assert_eq!(on.as_deref(), Some(stand_in.as_path()));
    let (shell, said) = original_shell_in(line, on, crate::os_shell::plain_shell).expect("the bash is given the line");
    let printed = run_line_in(&shell, &said, input, slack_for(Duration::from_secs(30))).expect("the stand-in prints what it was given and ends");
    assert_eq!(String::from_utf8_lossy(&printed).trim(), format!("bash 2|-c|{line}|{}", String::from_utf8_lossy(input)));
    // Off: it is not asked for, and the line goes where it went before.
    let off = bash_by(false, None, wider);
    assert_eq!(off, None);
    let (shell, _) = original_shell_in(line, off, || PathBuf::from("the-shell-of-the-pane")).expect("a line that names no agent is given to the shell");
    assert_eq!(shell, PathBuf::from("the-shell-of-the-pane"), "the stand-in does not run a line that the switch keeps from it");
}

#[test]
fn the_line_that_doctor_tells_of_is_the_saved_one_where_it_looks_written_for_bash_and_none_otherwise() {
    let usage = Scratch::new("status line posix saved");
    usage.create();
    assert_eq!(posix_original(&usage), None, "no saved line, nothing to tell");
    let save = |text: &str| std::fs::write(usage.join(ORIGINAL_FILE), text).unwrap();
    save(r#"{"type":"command","command":"bash ~/.claude/statusline.sh"}"#);
    assert_eq!(posix_original(&usage).as_deref(), Some("bash ~/.claude/statusline.sh"), "the line as the person wrote it");
    save(r#"{"command":"sh ~/status.sh"}"#);
    assert_eq!(posix_original(&usage).as_deref(), Some("sh ~/status.sh"), "a saved line that says no kind is a command");
    save(r#"{"type":"command","command":"powershell -File x.ps1"}"#);
    assert_eq!(posix_original(&usage), None, "a line for PowerShell is not told");
    save(r#"{"type":"text","command":"bash ~/x.sh"}"#);
    assert_eq!(posix_original(&usage), None, "what is no command is not run, and so is not told");
    save(r#"{"type":"command","command":"   "}"#);
    assert_eq!(posix_original(&usage), None);
    save("not json at all");
    assert_eq!(posix_original(&usage), None);
}

#[cfg(windows)]
#[test]
fn on_this_windows_the_bash_that_is_found_is_a_file_and_never_wsls_and_a_switch_that_is_off_finds_what_was_found_before() {
    if let Some(bash) = super::git_bash() {
        assert!(bash.is_file(), "{}", bash.display());
        assert!(!is_wsl_launcher(&bash), "{}", bash.display());
    }
    if !super::WIDE_BASH_LOOKUP {
        let told = super::claude_bash_in(std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH"), crate::disk::git().as_deref());
        assert_eq!(super::original_bash(), told, "Claude Code's variable, else the bash beside Git's git: what the line has always been given to");
    }
}

#[cfg(not(windows))]
#[test]
fn a_unix_runs_the_line_of_the_person_in_the_shell_of_its_pane_as_it_always_did() {
    let (shell, line) = super::original_shell("echo hello").expect("a line that names no agent is given to the shell");
    assert_eq!(shell, crate::os_shell::plain_shell());
    assert_eq!(line, "echo hello");
}

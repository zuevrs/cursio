//! What a failed file, folder or program says to a person (checks 4 and 7 of the audit): the cause in words (`io_words`), never the
//! system's `(os error N)`. The matrix found six places that were left: `completions install --dir`, `acp` and `app-server` and
//! `codex-bridge` where the program is not there, and `plugin` where a manifest cannot be read. `error_words_tests` has the places that
//! were mended before.

// `spawn_failure_events` is the window build's (the headless server has no Thread to tell), so the test of it is too.
#[cfg(feature = "gui")]
#[cfg(unix)]
use crate::acp::{parse_args as parse_acp_args, spawn_failure_events};
use crate::completions::{Plan, Shell, put_in_place};
use std::io::{Error, Write};
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-cli-words-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(plan: &Plan, out: &mut dyn Write) -> Result<(), String> {
    put_in_place(Shell::Zsh, plan, true, &mut std::io::empty(), out)
}

/// An output whose reader has gone.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(Error::from_raw_os_error(libc::EPIPE))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg_attr(windows, ignore = "reading a folder as a file is answered with access denied (error 5) on Windows, so the words say permission was denied and not that it is a folder")]
#[test]
fn a_completions_script_that_cannot_be_put_in_place_says_which_path_and_why_in_words() {
    let dir = folder("completions");
    // A file is where the folder should be (`--dir a.txt`).
    let file = dir.join("a.txt");
    std::fs::write(&file, "x").unwrap();
    let said = put(&Plan { file: file.join("_cursio"), rc: None }, &mut Vec::new()).unwrap_err();
    // The words since `night_disk_full_and_readonly` (r121): `io_words::cannot` says what was being done (`cannot make PATH: why`), and a file
    // where the folder should be is told as that (`atomic_file::folder_cause`): the system's `it is there already` named the matter the other way round.
    assert_eq!(said, format!("cannot make {}: part of the path is not a folder", file.display()));
    // A folder is where the file should be.
    let folder_in_the_way = dir.join("_cursio");
    std::fs::create_dir_all(&folder_in_the_way).unwrap();
    let said = put(&Plan { file: folder_in_the_way.clone(), rc: None }, &mut Vec::new()).unwrap_err();
    assert_eq!(said, format!("cannot write {}: it is a folder, not a file", folder_in_the_way.display()));
    // What the person's shell reads is where the line goes, and it cannot be read.
    let unreadable = dir.join("rc-as-folder");
    std::fs::create_dir_all(&unreadable).unwrap();
    let rc = crate::completions::RcLines { file: unreadable.clone(), lines: vec!["autoload -U compinit".to_string()] };
    let said = put(&Plan { file: dir.join("ok").join("_cursio"), rc: Some(rc) }, &mut Vec::new()).unwrap_err();
    assert_eq!(said, format!("cannot read {}: it is a folder, not a file", unreadable.display()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg_attr(windows, ignore = "a write to a pipe that has gone fails with the Windows error, told in the words of the system's language, not as the connection was lost")]
#[test]
fn a_completions_script_printed_to_a_pipe_that_has_gone_says_so_in_words() {
    let dir = folder("completions-pipe");
    let said = put(&Plan { file: dir.join("_cursio"), rc: None }, &mut Closed).unwrap_err();
    assert_eq!(said, "the connection was lost");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "gui")]
#[cfg(unix)]
#[test]
fn an_agent_that_is_not_there_is_told_in_words_by_the_line_that_every_pane_keeps() {
    let args: Vec<String> = ["--cwd", "/tmp", "--", "/nonexistent/agent"].iter().map(|word| word.to_string()).collect();
    let options = parse_acp_args(&args, true, true, 80).expect("valid acp arguments");
    let (code, technical, _) = spawn_failure_events(&options, "/nonexistent/agent", &Error::from_raw_os_error(libc::ENOENT));
    assert_eq!(code, 127);
    assert_eq!(technical, "cursio: acp: cannot run /nonexistent/agent: it is not there");
    let (code, technical, _) = spawn_failure_events(&options, "/nonexistent/agent", &Error::from_raw_os_error(libc::EACCES));
    assert_eq!(code, 126);
    assert_eq!(technical, "cursio: acp: cannot run /nonexistent/agent: permission was denied");
}

#[test]
fn a_plugin_whose_manifest_cannot_be_read_says_why_in_words() {
    let dir = folder("plugin");
    let found = crate::plugin_host::discover_one("empty", &dir);
    let said = found.manifest.expect_err("a folder with no manifest has no manifest");
    assert_eq!(said, "line 1: cannot read plugin.toml (it is not there)");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_two_modes_that_a_window_on_another_computer_runs_over_ssh_say_why_a_stream_failed_in_words() {
    // `cursio --stdio` and `cursio --far` end with the error of their stream: a pipe that closed said `Broken pipe (os error 32)` before.
    let main = include_str!("../main.rs");
    for mode in ["stdio::run()", "far::run()"] {
        let at = main.find(mode).unwrap_or_else(|| panic!("main.rs no longer runs {mode}"));
        let arm = &main[at..at + 160];
        assert!(arm.contains("io_words::why(&error)"), "{mode}: {arm}");
    }
    assert_eq!(crate::io_words::why(&Error::from_raw_os_error(libc::EPIPE)), "the connection was lost");
}


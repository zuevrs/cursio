//! A command that starts THIS program is Cursio's whatever its file is called (b475, fix151). A window gives a Thread only to a command that
//! starts Cursio (`acp_command_of`), and the rule of names (`remote_update::is_cursio_path`) knows `cursio`, the file of a build and the link
//! `current`. A copy of the program run under another name (`cursio_offscreen_i7`, so that two builds run side by side, which is how a scene of
//! the window is run in a lane) was a plain Terminal and said nothing: its `acp` ran in a shell with no key for the conversation, and the window
//! told `no conversation`. The program that runs knows its own path, so a command that starts it is a Thread's, and nothing else is let in: a
//! file that only looks alike, a link to a stranger, a path that is not there and a relative one (read against the window's folder, which is not
//! the pane's) are what they were.

use super::*;
use crate::vendors::power::{Level, level_by};
#[cfg(unix)]
use crate::os_fs::symlink;

/// The path of the program that runs these tests, which cargo names `cursio-<16 digits of a hash>`: the one name that the rule of names refuses
/// on purpose and that is nevertheless the program that runs.
fn this_program() -> String {
    let path = std::env::current_exe().expect("the test program has a path").to_string_lossy().into_owned();
    // MENDED to the new fact (b4837): the old pin refused to run in a folder with a blank in its name, because a path with a blank was cut into two words. It is one quoted word now
    // (`spaced_program_tests`), and every line below spells the path as a shell is told it (`quoted`), so a checkout or a TEMP with a blank in it is no reason to refuse.
    assert!(!crate::remote_update::is_cursio_path(&path), "{path}: the rule of names alone refuses a test program, as it must");
    path
}

/// A path as a line that is typed in a shell has it: bare where every letter is plain, in single quotes where it is not (a person's own folder may have a blank in its name).
fn quoted(path: &Path) -> String {
    crate::handoff::shell_word(&path.display().to_string())
}

#[test]
fn a_command_that_starts_the_program_that_runs_is_a_thread_whatever_its_file_is_called() {
    let exe = this_program();
    // The path is spelled as a line that is typed in a shell spells it (`handoff::shell_word`): bare where every letter is plain, as the path of a
    // Unix is, and in single quotes where it has a backslash, as every path of Windows has (a shell reads a backslash outside quotes as an escape).
    let word = crate::handoff::shell_word(&exe);
    let line = format!("{word} acp --name \"omp\" -- omp acp");
    assert_eq!(acp_command_of(&line), Some("omp acp"), "{line}");
    assert_eq!(form_of(&line), Form::Chat);
    // As a shell is told it, in quotes; and what is made of the line keeps it a Thread's.
    assert_eq!(acp_command_of(&format!("'{exe}' acp -- omp acp")), Some("omp acp"));
    assert_eq!(form_of(&with_chat_tools(&line, ChatTools::Panes)), Form::Chat);
    let fresh = fresh_chat_command(&format!("{word} acp --resume abc-123 -- omp acp")).expect("a Thread's line has a fresh one");
    assert_eq!(form_of(&fresh), Form::Chat, "{fresh}");
    // What the line asks for is read as a Thread's: `--approve all` of Cursio's own is not an agent's word (the power of a helper follows it).
    assert_eq!(level_by(&format!("{word} acp --approve all -- claude")), Level::Full);
    assert_eq!(level_by("cursio acp --approve all -- claude"), Level::Full);
}

#[cfg(unix)]
#[test]
fn the_same_program_by_a_link_of_another_name_is_this_program_and_a_stranger_called_alike_is_not() {
    let dir = crate::testkit::scratch::fresh("agents-this-program-links");
    let (link, chain) = (dir.join("cursio_offscreen_i7"), dir.join("cursio_offscreen_i8"));
    symlink(this_program(), &link).unwrap();
    symlink(&link, &chain).unwrap();
    for path in [&link, &chain] {
        assert_eq!(acp_command_of(&format!("{} acp -- agent", quoted(path))), Some("agent"), "{}", path.display());
    }
    // A file that is another program is not this one, however it is called; nor is a link that leads to it.
    let (stranger, to_stranger) = (dir.join("cursio_offscreen_i9"), dir.join("cursio_offscreen_i10"));
    std::fs::write(&stranger, "#!/bin/sh\nexit 0\n").unwrap();
    symlink(&stranger, &to_stranger).unwrap();
    for path in [&stranger, &to_stranger] {
        assert_eq!(acp_command_of(&format!("{} acp -- agent", quoted(path))), None, "{}", path.display());
        assert_eq!(form_of(&format!("{} acp -- agent", quoted(path))), Form::Terminal);
        assert_ne!(level_by(&format!("{} acp --approve all -- claude", quoted(path))), Level::Full, "a stranger's `--approve all` is not Cursio's");
    }
}

#[test]
fn what_only_looks_like_a_path_to_this_program_is_not_this_program() {
    let exe = this_program();
    let dir = crate::testkit::scratch::fresh("agents-this-program-looks");
    let name = Path::new(&exe).file_name().unwrap().to_string_lossy().into_owned();
    let words = [
        // Not there, a folder, past the file, a name that goes on after it, and the name alone (found by the shell's PATH, which is not a
        // fact of this program).
        dir.join("missing").to_string_lossy().into_owned(),
        dir.to_string_lossy().into_owned(),
        format!("{exe}/"),
        format!("{exe}/../{name}"),
        format!("{exe}x"),
        name.clone(),
        format!("./{name}"),
    ];
    let this = crate::os_fs::canonical(&exe).expect("the test program is there");
    for word in words {
        // The system is asked first, as `is_this_program` asks it. A word that the system ITSELF resolves to this very file is a path to the program and
        // not a word that merely looks like one, so it is not this test's to refuse: `file/../file` was, in seven shards of the gate (fix161 t6, b573),
        // though `stat` refused it with ENOTDIR every one of a million times on a quiet Mac (also while the file ran, and with a second link to it). What
        // the system said at that moment is not a fact of the program, so the test pins the words that the system does refuse, as it did.
        let resolves_to_the_file = std::fs::metadata(&word).is_ok_and(|meta| meta.is_file()) && crate::os_fs::canonical(&word).is_ok_and(|that| that == this);
        if resolves_to_the_file {
            continue;
        }
        let line = format!("{word} acp -- agent");
        assert_eq!(acp_command_of(&line), None, "{line}");
    }
    // A relative path to this very file is read against the window's folder, not the pane's, so it claims nothing.
    if let Some(relative) = std::env::current_dir().ok().and_then(|here| Path::new(&exe).strip_prefix(here).ok().map(|rest| rest.to_string_lossy().into_owned())) {
        assert_eq!(acp_command_of(&format!("{relative} acp -- agent")), None, "{relative}");
    }
}

/// The environment of the copy that the next test starts under another name: where it writes what it says of a command, and then it ends.
const ASKED: &str = "CURSIO_THIS_PROGRAM_ASKED";

/// The test that runs in both: in the program that cargo built it only starts a copy of it, and in the copy it answers.
#[test]
fn a_copy_of_the_program_that_runs_under_another_name_takes_its_own_command_for_a_thread() {
    let exe = std::env::current_exe().expect("the test program has a path");
    let line = format!("{} acp --name \"omp\" -- omp acp", quoted(&exe));
    if let Some(answer) = std::env::var_os(ASKED) {
        // The copy: what it says of the command that starts it.
        std::fs::write(answer, format!("{:?} {:?}", form_of(&line), acp_command_of(&line))).expect("the answer is written");
        return;
    }
    // A file that is the same program under another name: a hard link, so that it costs no copy of the program and `current_exe` of the
    // process that runs it is the path of the link, as it is for a program that was renamed.
    let dir = crate::testkit::scratch::fresh("agents-this-program-renamed");
    let renamed = dir.join("cursio_offscreen_i7");
    if let Err(error) = std::fs::hard_link(&exe, &renamed) {
        // Another disk than the one of the tests: a copy of the same size is the same thing.
        std::fs::copy(&exe, &renamed).unwrap_or_else(|copy| panic!("neither a link ({error}) nor a copy ({copy}) of the test program"));
    }
    let answer = dir.join("answer.txt");
    let status = std::process::Command::new(&renamed)
        .args(["--exact", "agents::this_program_tests::a_copy_of_the_program_that_runs_under_another_name_takes_its_own_command_for_a_thread", "--test-threads=1"])
        .env(ASKED, &answer)
        .env("CURSIO_CONFIG", "/nonexistent")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("the renamed program starts");
    assert!(status.success(), "the renamed program failed: {status}");
    let said = std::fs::read_to_string(&answer).expect("the renamed program answered");
    assert_eq!(said, format!("{:?} {:?}", Form::Chat, Some("omp acp")), "a program run as {} said: {said}", renamed.display());
}

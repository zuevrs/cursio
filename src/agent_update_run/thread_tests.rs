//! An update is told as one only where the next Thread runs what the line changed. The copies are stand-ins in folders of the test's own (`testkit::fake_update`) and the line is a few lines of shell that
//! the test wrote: no agent, no adapter, no account and no program of the person's is started, the person's environment is made up (`Way::with_words`: none is read), and every place of the person's
//! own is a folder of the test's.

use super::in_place::tied_to_thread;
use super::*;
use crate::testkit::fake_update::{self, Computer, Install};
use crate::vendors::VendorId;
use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;

/// A time that an update that must end by itself is given, so that a busy machine does not make it a failure of the test.
const AMPLE: Duration = Duration::from_secs(60);

/// The word of the person's environment that names the program of a Thread of Claude Code.
const NAMES: &str = "CLAUDE_CODE_EXECUTABLE";

/// The press of `Update` when these copies stand on the PATH in this order, the row showed `2.1.2` and the person's environment holds `words`.
fn press(installs: &[&Install], words: &[(&str, &OsStr)]) -> State {
    let folders: Vec<&Path> = installs.iter().map(|install| install.folder()).collect();
    let dirs: Vec<PathBuf> = folders.iter().map(|folder| folder.to_path_buf()).collect();
    let line = VendorId::Claude.spec().update_line.expect("Claude Code has a line that updates it");
    in_place(&fake_update::way(&folders, AMPLE).with_words(words), VendorId::Claude, line, &dirs, Some("2.1.2"))
}

/// What a Thread of Claude Code is handed to run when the person's environment holds `words`: what the person named where the word names a place (the adapter runs it as it is), and else what the launch
/// gives its adapter (`cli::own_program_env`). It is the launch's own rule, asked directly and not through the update.
fn thread_runs(installs: &[&Install], words: &[(&str, &OsStr)]) -> PathBuf {
    let dirs: Vec<PathBuf> = installs.iter().map(|install| install.folder().to_path_buf()).collect();
    let line: Vec<String> = VendorId::Claude.spec().default_acp_command.expect("Claude Code has a line for a Thread").split_whitespace().map(str::to_string).collect();
    let own = |name: &str| words.iter().any(|(word, _)| *word == name);
    match crate::acp::cli::own_program_env(&line, false, &own, &dirs) {
        Some((_, program)) => program,
        None => words.iter().find(|(name, value)| *name == NAMES && !value.is_empty()).map(|(_, value)| PathBuf::from(value)).expect("a Thread that is handed nothing runs the program that the person named"),
    }
}

fn says(program: &Path) -> String {
    crate::update_check::agents::read_exactly(VendorId::Claude, program).expect("a stand-in copy says its version")
}

fn same(one: &Path, other: &Path) -> bool {
    crate::agents::copies::same_file(one, other)
}

/// The one thing that the row must never be: `Done` for a version that the program that the next Thread runs does not say.
fn assert_tied(came: &State, installs: &[&Install], words: &[(&str, &OsStr)]) {
    if let State::Done { now } = came {
        assert_eq!(&says(&thread_runs(installs, words)), now, "the row said it updated to {now}, and the next Thread runs a program that says another");
    }
}

#[test]
fn a_program_that_the_person_named_and_the_line_did_not_change_is_where_the_agent_stayed() {
    let computer = Computer::new("thread-named");
    let (old, named) = (computer.install("old", "2.1.2"), computer.install("kept-private", "2.1.2"));
    old.on_update("echo 2.1.9 > \"$here/version\"");
    let words = [(NAMES, named.program().as_os_str())];
    let came = press(&[&old], &words);
    assert_eq!(came, State::Stayed { still: "2.1.2".into(), elsewhere: None }, "the line changed a copy that no Thread runs");
    assert_eq!(says(old.program()), "2.1.9", "the line did change the copy that it was run for");
    assert_eq!(says(named.program()), "2.1.2", "and nothing of the person's own program was changed");
    assert!(!format!("{came:?}").contains("kept-private"), "the place that the person named is in no word of the result: {came:?}");
    assert_tied(&came, &[&old], &words);
}

#[test]
fn a_word_that_names_the_copy_that_changed_leaves_the_update_done() {
    let computer = Computer::new("thread-named-same");
    let old = computer.install("old", "2.1.2");
    old.on_update("echo 2.1.9 > \"$here/version\"");
    let words = [(NAMES, old.program().as_os_str())];
    let came = press(&[&old], &words);
    assert_eq!(came, State::Done { now: "2.1.9".into() });
    assert_tied(&came, &[&old], &words);
}

#[test]
// The named adapter already reported the target before the PATH installation caught up.
fn an_unchanged_named_program_cannot_prove_an_upgrade_by_matching_the_other_copy() {
    let computer = Computer::new("thread-named-new");
    let (old, named) = (computer.install("old", "2.1.2"), computer.install("named", "2.1.9"));
    old.on_update("echo 2.1.9 > \"$here/version\"");
    let words = [(NAMES, named.program().as_os_str())];
    let came = press(&[&old], &words);
    assert_eq!(came, State::Stayed { still: "2.1.9".into(), elsewhere: None });
    assert_eq!(says(old.program()), "2.1.9");
    assert_tied(&came, &[&old], &words);
}

#[test]
fn a_word_that_names_no_program_leaves_the_update_done_as_the_adapter_runs_what_it_finds_itself() {
    // An empty word is none to the adapter (`claudeCliPath` asks `if (process.env.CLAUDE_CODE_EXECUTABLE)`), and a bare name or a relative place is found by its own rules: the launch hands nothing for
    // the variable that is set, and Cursio does not guess what the adapter runs then.
    let computer = Computer::new("thread-named-none");
    let (old, other) = (computer.install("old", "2.1.2"), computer.install("other", "2.1.2"));
    for word in ["", "claude", "bin/claude"] {
        old.says("2.1.2");
        old.on_update("echo 2.1.9 > \"$here/version\"");
        let came = press(&[&old, &other], &[(NAMES, OsStr::new(word))]);
        assert_eq!(came, State::Done { now: "2.1.9".into() }, "the word {word:?} names no program that Cursio can tell the version of");
    }
}

#[test]
fn a_word_that_names_a_file_that_is_not_there_is_a_version_that_could_not_be_read() {
    let computer = Computer::new("thread-named-gone");
    let old = computer.install("old", "2.1.2");
    old.on_update("echo 2.1.9 > \"$here/version\"");
    let gone = computer.root().join("kept-private").join("claude");
    let came = press(&[&old], &[(NAMES, gone.as_os_str())]);
    assert!(matches!(came, State::Failed { .. }), "a Thread would not start from a program that is not there, and the update is not told of: {came:?}");
    assert!(!format!("{came:?}").contains("kept-private"), "the place that the person named is in no word of the result: {came:?}");
}

#[test]
fn a_line_that_put_another_copy_ahead_leaves_the_agent_where_the_next_thread_starts_it() {
    // The copy `ahead` has no way to run when `Update` is pressed, so the copy that is found is `old`, and the line changes `old` and makes `ahead` runnable: the next Thread starts the first copy that the places
    // have, which is `ahead`, as the shell of a person finds another copy first once it has been asked.
    let computer = Computer::new("thread-ahead");
    let (ahead, old) = (computer.install("ahead", "2.1.2"), computer.install("old", "2.1.2"));
    std::fs::set_permissions(ahead.program(), std::fs::Permissions::from_mode(0o644)).expect("a copy that cannot run yet");
    old.on_update(&format!("echo 2.1.9 > \"$here/version\"\nchmod 755 \"{}\"", ahead.program().display()));
    let came = press(&[&ahead, &old], &[]);
    let other = match &came {
        State::Stayed { still, elsewhere: Some(other) } if still == "2.1.2" => other,
        came => panic!("the next Thread starts a copy that the line did not change: {came:?}"),
    };
    assert!(same(&other.first, ahead.program()), "the row names as the copy that runs the one that the next Thread is handed");
    assert!(same(&other.at, old.program()) && other.now == "2.1.9", "and as the copy that changed the one that the line was run for");
    assert!(same(&thread_runs(&[&ahead, &old], &[]), ahead.program()));
    assert_tied(&came, &[&ahead, &old], &[]);
}

#[test]
fn a_line_that_failed_or_changed_nothing_is_told_so_whatever_a_thread_would_run() {
    let computer = Computer::new("thread-not-done");
    let (old, named) = (computer.install("old", "2.1.2"), computer.install("named", "2.1.2"));
    old.on_update("exit 3");
    let words = [(NAMES, named.program().as_os_str())];
    let came = press(&[&old], &words);
    assert!(matches!(came, State::Failed { .. }), "a line that failed stays a failure whatever a Thread would run: {came:?}");
    old.on_update("");
    let came = press(&[&old], &words);
    assert_eq!(came, State::Stayed { still: "2.1.2".into(), elsewhere: None }, "a line that changed nothing is told as it was, and the program that was named adds no word to it");
}

#[test]
fn the_word_is_asked_at_the_end_of_each_press_and_none_is_kept() {
    // Two presses in a row with another word each: the second is told by the word that is there when it ends, so what was named for the first is not remembered.
    let computer = Computer::new("thread-no-memory");
    let (old, named) = (computer.install("old", "2.1.2"), computer.install("named", "2.1.2"));
    old.on_update("echo 2.1.9 > \"$here/version\"");
    let first = press(&[&old], &[(NAMES, named.program().as_os_str())]);
    assert_eq!(first, State::Stayed { still: "2.1.2".into(), elsewhere: None });
    old.says("2.1.2");
    let second = press(&[&old], &[]);
    assert_eq!(second, State::Done { now: "2.1.9".into() }, "with no word the next Thread runs the copy that was changed");
    assert_tied(&second, &[&old], &[]);
}

#[test]
fn a_shell_that_says_after_the_press_which_copy_it_runs_decides_which_copy_the_row_is_told_for() {
    // When `Update` is pressed no shell has been asked, so the copy that is found is the first by the order of the folders, and the line changes it. The shell may say later which copy it runs (the Agents page
    // and the palette ask it), and the next Thread starts that one: the row is told for the copy that the Thread starts at the end, and not for the one that was found at the press.
    let computer = Computer::new("thread-shell-later");
    let (first, second) = (computer.install("first", "2.1.2"), computer.install("second", "2.1.2"));
    let dirs = [first.folder().to_path_buf(), second.folder().to_path_buf()];
    first.on_update("echo 2.1.9 > \"$here/version\"");
    let way = fake_update::way(&[first.folder(), second.folder()], AMPLE);
    let line = VendorId::Claude.spec().update_line.expect("Claude Code has a line that updates it");
    let came = in_place(&way, VendorId::Claude, line, &dirs, Some("2.1.2"));
    assert_eq!(came, State::Done { now: "2.1.9".into() }, "the copy that the press found was changed, and the next Thread starts it");
    // The shell says that it runs the second copy.
    let said = fake_update::shell_runs(&[("claude", second.program())]);
    match tied_to_thread(came.clone(), &way, VendorId::Claude, Some(first.program()), &dirs) {
        State::Stayed { still, elsewhere: Some(other) } => {
            assert_eq!(still, "2.1.2");
            assert!(same(&other.first, second.program()), "the copy that runs is the one that the shell said");
            assert!(same(&other.at, first.program()) && other.now == "2.1.9", "and the copy that changed is the one that the press found");
        }
        told => panic!("the next Thread starts a copy that the line did not change: {told:?}"),
    }
    drop(said);
    // The shell says that it runs the first copy, which is the one that was changed.
    let _said = fake_update::shell_runs(&[("claude", first.program())]);
    assert_eq!(tied_to_thread(came, &way, VendorId::Claude, Some(first.program()), &dirs), State::Done { now: "2.1.9".into() });
}

#[test]
fn the_version_of_a_file_is_never_answered_with_the_version_of_another_copy() {
    // `read_at` looks the places over again where the program is gone, which is right for an update that moved it; a program that the person named is read where it stands or not at all.
    let computer = Computer::new("thread-exactly");
    let (gone, other) = (computer.install("gone", "2.1.2"), computer.install("other", "2.1.9"));
    gone.remove();
    let dirs = [gone.folder().to_path_buf(), other.folder().to_path_buf()];
    assert_eq!(crate::update_check::agents::read_at(VendorId::Claude, gone.program(), &dirs), Ok("2.1.9".to_string()), "the places are looked in again");
    assert!(crate::update_check::agents::read_exactly(VendorId::Claude, gone.program()).is_err(), "a file that is not there says no version");
    assert_eq!(says(other.program()), "2.1.9");
}

#[test]
fn a_way_of_a_test_reads_no_word_of_the_environment_of_whoever_runs_it() {
    // `PATH` is set in every process that runs a test: a way that read the environment would say it.
    assert_eq!(Way::system().says("PATH"), None);
    assert_eq!(fake_update::way(&[Path::new("/var/empty")], AMPLE).says("PATH"), None);
    let named = Way::system().with_words(&[(NAMES, OsStr::new("/made/up"))]);
    assert_eq!(named.says(NAMES), Some(OsString::from("/made/up")));
    assert_eq!(named.says("PATH"), None);
}

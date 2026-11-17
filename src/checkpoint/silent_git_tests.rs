//! A call of git that fails without a word says how it ended and what it was asked, never an empty line: an engine test once ended with `for-each-ref: ` and nothing more, and the first line
//! of an error is what a person is shown of it ("Undo off", `git said: ...`). A call that git answers with words says them, as it always did.

use super::*;
use crate::testkit::scratch::Scratch;

/// A repository with no commit in a folder of its own, taken away when the test is done. None where there is no git.
fn repository(name: &str) -> Option<(Scratch, PathBuf)> {
    let git = crate::disk::git()?;
    let place = Scratch::new(name);
    let dir = crate::os_fs::canonical(place.create()).unwrap();
    let mut command = std::process::Command::new(git);
    command.args(["init", "-q"]).current_dir(&dir).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE");
    let made = crate::testkit::git::hermetic(&mut command).output().expect("git ran");
    assert!(made.status.success(), "git init: {}", String::from_utf8_lossy(&made.stderr));
    Some((place, dir))
}

const FOR_EACH_REF: [&str; 3] = ["for-each-ref", "--format=%(refname)", "refs/cursio/chat-turn-starts"];

#[test]
fn a_call_that_git_ends_with_a_code_and_no_word_says_the_code_and_the_call() {
    let Some((_place, dir)) = repository("silent-git-code") else {
        println!("SKIPPED: git is not here");
        return;
    };
    let repo = Repo::open(&dir, &Limits::default()).unwrap();
    // `--verify --quiet` of a name that is no ref ends with 1 and prints nothing at all: the question that git itself asks whether a ref is there.
    let error = repo.git().text(&["rev-parse", "--verify", "--quiet", "refs/cursio/nothing"]).unwrap_err();
    assert_eq!(
        error,
        Error::Git("rev-parse: it ended with exit code 1 and said nothing; the call was git rev-parse --verify --quiet refs/cursio/nothing".to_string())
    );
    assert_eq!(error.to_string(), "git: rev-parse: it ended with exit code 1 and said nothing; the call was git rev-parse --verify --quiet refs/cursio/nothing", "what a person reads");
    // The same question without `--quiet` is answered with words, and those are what the error says, as they were.
    let error = repo.git().text(&["rev-parse", "--verify", "refs/cursio/nothing"]).unwrap_err();
    assert!(
        matches!(&error, Error::Git(words) if words.starts_with("rev-parse: ") && !words.contains("said nothing") && !words.contains("the call was")),
        "git's own words and no more: {error:?}"
    );
}

#[test]
fn what_git_said_is_what_the_error_says_and_the_call_is_told_only_where_it_said_none() {
    assert_eq!(failure_words(&FOR_EACH_REF, 128, None, "fatal: bad ref"), "fatal: bad ref");
    assert_eq!(failure(&FOR_EACH_REF, 128, None, "fatal: bad ref"), Error::Git("for-each-ref: fatal: bad ref".to_string()));
    assert_eq!(
        failure(&FOR_EACH_REF, 128, None, ""),
        Error::Git("for-each-ref: it ended with exit code 128 and said nothing; the call was git for-each-ref --format=%(refname) refs/cursio/chat-turn-starts".to_string())
    );
}

#[cfg(unix)]
#[test]
fn a_git_that_a_signal_ended_says_which_signal_and_the_call() {
    assert_eq!(
        failure(&FOR_EACH_REF, -1, Some(libc::SIGKILL), ""),
        Error::Git(
            "for-each-ref: it was ended by signal 9 (SIGKILL) before it said anything; the call was git for-each-ref --format=%(refname) refs/cursio/chat-turn-starts".to_string()
        )
    );
    // A signal that left words says them: they are what went wrong.
    assert_eq!(failure(&FOR_EACH_REF, -1, Some(libc::SIGPIPE), "error: write failed"), Error::Git("for-each-ref: error: write failed".to_string()));
}

#[test]
fn an_argument_that_is_empty_or_has_a_space_is_quoted_so_that_the_call_reads_as_it_was_made() {
    // `update-ref NAME COMMIT ""` asks for a ref that is not there yet: with the empty word left out it would ask for another thing.
    let words = failure_words(&["update-ref", "refs/cursio/a/1", "abc123", ""], 1, None, "");
    assert_eq!(words, "it ended with exit code 1 and said nothing; the call was git update-ref refs/cursio/a/1 abc123 \"\"");
    let words = failure_words(&["hash-object", "--path=my notes.txt"], 1, None, "");
    assert_eq!(words, "it ended with exit code 1 and said nothing; the call was git hash-object \"--path=my notes.txt\"");
}

#[test]
fn a_call_with_a_very_long_line_is_told_cut_at_a_whole_cluster_with_a_mark_that_it_was_cut() {
    // The arguments of a call can hold a person's file names, so the cut keeps whole letters and clusters (a flag, a family of emoji, a letter with its accent, a key cap) at the place it falls.
    crate::testkit::hostile::each_cluster_at_the_cut(160, "tail", |what, line, kept| {
        let words = failure_words(&[line], 1, None, "");
        assert_eq!(words, format!("it ended with exit code 1 and said nothing; the call was git {kept}\u{2026}"), "{what} at the cut");
    });
    // A line that fits is told whole, with no mark.
    let words = failure_words(&["x".repeat(160).as_str()], 1, None, "");
    assert_eq!(words, format!("it ended with exit code 1 and said nothing; the call was git {}", "x".repeat(160)));
}

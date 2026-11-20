//! A call that only looks, and that a signal ended before git said a word, is asked once more: `for-each-ref` was ended by signal 9 in a test that
//! makes some hundreds of calls, in a run of that test alone, and nothing of ours sends one to a git that is not over its time (`Git::say` ends a git that was
//! given up on, and then says that it did not answer, which is another line). The system ends a program now and then, and a look that is asked again costs
//! nothing and changes nothing. A call that writes is not asked again: a signal may have come half way through it.
//!
//! The git of the parts is a stand-in on the PATH that ends itself with signal 9 for the first calls that name a word, and runs the real git for all the rest. A
//! process has its PATH before it starts, so the one test below starts this test binary again for each part (`home_walk_tests.rs` does the same) and counts how
//! many times the stand-in was asked for the call, when the part has ended.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;

/// Which part of the test the process that was started again runs; not set in the process of the test run itself.
#[cfg(unix)]
const PART: &str = "CURSIO_SIGNALLED_LOOK_PART";

/// The folder that holds the world of a part: the repository, the stand-in git and the count of the calls that it ended.
#[cfg(unix)]
const WORLD: &str = "CURSIO_SIGNALLED_LOOK_WORLD";

/// This test, as the test binary names it, so that the process started again runs it and nothing else.
#[cfg(unix)]
const TEST: &str = "checkpoint::signalled_look_tests::a_look_that_a_signal_ended_is_asked_once_more_and_no_more_and_a_call_that_writes_is_not_asked_again";

const FOR_EACH_REF: [&str; 3] = ["for-each-ref", "--format=%(refname)", "refs/cursio/chat-turn-starts"];

/// The stand-in: a call that has `victim` in it is written down, and ended by signal 9 while no more than `kills` have been written down; every other call, and
/// that one after them, is the real git's. Run with no word at all it does nothing: that is the run that pays the system's first look at it, and it is no call.
#[cfg(unix)]
fn stand_in(real: &Path, victim: &str, kills: u32, count: &Path) -> String {
    format!(
        "#!/bin/sh\n[ \"$#\" -gt 0 ] || exit 0\ncase \"$*\" in\n*{victim}*)\n  echo x >> '{count}'\n  [ \"$(wc -l < '{count}' | tr -d ' ')\" -le {kills} ] && kill -9 $$;;\nesac\nexec '{real}' \"$@\"\n",
        count = count.display(),
        real = real.display()
    )
}

/// Starts this test binary again for `part`, in a world of its own, and says how many times the stand-in was asked for its call, or what went wrong.
#[cfg(unix)]
fn run_part(real: &Path, part: &str, victim: &str, kills: u32) -> std::result::Result<usize, String> {
    let scratch = Scratch::new(&format!("signalled-look-{part}"));
    let base = scratch.create().to_path_buf();
    let (repo, bin, count) = (base.join("repo"), base.join("bin"), base.join("count"));
    for folder in [&repo, &bin] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let mut init = std::process::Command::new(real);
    init.args(["init", "-q"]).current_dir(&repo).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE");
    let made = crate::testkit::git::hermetic(&mut init).output().expect("git ran");
    assert!(made.status.success(), "git init: {}", String::from_utf8_lossy(&made.stderr));
    let git = crate::testkit::stage::executable(&bin.join("git"), stand_in(real, victim, kills, &count));
    // The system holds back the first run of a program that it has not seen; it is paid here, in the time of the test, and not out of the time of a call.
    crate::testkit::stage::first_run(&git);
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let search = std::iter::once(bin.clone()).chain(std::env::split_paths(&old_path));
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args(["--test-threads", "1", "--exact", TEST])
        .env(PART, part)
        .env(WORLD, &base)
        .env("PATH", std::env::join_paths(search).unwrap())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    crate::testkit::git::hermetic(&mut command);
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10)))
        .map_err(|error| format!("this test binary does not start again: {error}"))?;
    let out = child.wait_with_output().unwrap();
    let told = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if !out.status.success() {
        return Err(format!("the part failed:\n{}", crate::graphemes::tail(&told, 3000)));
    }
    if !told.contains("1 passed; 0 failed") {
        return Err(format!("the process started again ran no test of this name, so it checked nothing:\n{}", crate::graphemes::head(&told, 2000)));
    }
    Ok(std::fs::read_to_string(&count).unwrap_or_default().lines().count())
}

/// What the process that is started again does: `world/repo` is a repository with nothing in it, and the git on its PATH is the stand-in.
#[cfg(unix)]
fn the_part(world: &Path, part: &str) {
    let dir = crate::os_fs::canonical(world.join("repo")).unwrap();
    let repo = Repo::open(&dir, &Limits::default()).expect("a repository that is opened with the calls that the stand-in lets through");
    let ended_by_signal = |said: &Result<String>| matches!(said, Err(Error::Git(words)) if words.contains("it was ended by signal 9 (SIGKILL) before it said anything"));
    match part {
        "once" => {
            let said = repo.git().text(&FOR_EACH_REF);
            assert_eq!(said.as_ref().ok().map(String::as_str), Some(""), "a look that a signal ended once is asked again and answered: {said:?}");
        }
        "always" => {
            let said = repo.git().text(&FOR_EACH_REF);
            assert!(ended_by_signal(&said), "a look that a signal ends every time says so, with the words of a signal: {said:?}");
        }
        "write" => {
            let said = repo.git().text(&["update-ref", "refs/cursio/never", "HEAD"]);
            assert!(ended_by_signal(&said), "a write that a signal ended says so and is not asked again: {said:?}");
        }
        other => panic!("no such part: {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn a_look_that_a_signal_ended_is_asked_once_more_and_no_more_and_a_call_that_writes_is_not_asked_again() {
    if let Some(part) = std::env::var_os(PART) {
        the_part(Path::new(&std::env::var_os(WORLD).expect("the folder of the world of the part")), part.to_str().expect("the part"));
        return;
    }
    let Some(real) = crate::disk::git() else {
        return println!("SKIPPED: git is not here");
    };
    // (part, the word that the stand-in ends itself for, how many calls it ends, how many times it is asked for it).
    let parts = [("once", "for-each-ref", 1, 2), ("always", "for-each-ref", 1000, 2), ("write", "update-ref", 1, 1)];
    let failed: Vec<String> = parts
        .iter()
        .filter_map(|(part, victim, kills, asked)| match run_part(&real, part, victim, *kills) {
            Ok(times) if times == *asked => None,
            Ok(times) => Some(format!("{part}: git was asked for the call {times} times, and it is to be {asked}")),
            Err(why) => Some(format!("{part}: {why}")),
        })
        .collect();
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

#[test]
fn what_only_looks_is_known_by_its_first_word_and_not_by_a_setting_that_goes_before_it() {
    assert!(is_a_look(&FOR_EACH_REF));
    assert!(is_a_look(&["-c", "core.quotepath=false", "ls-files", "-z"]), "a setting that goes before the word is skipped, with its value");
    for writes in [["update-ref", "refs/cursio/a", "abc"], ["write-tree", "", ""], ["read-tree", "HEAD", ""], ["gc", "--auto", ""]] {
        assert!(!is_a_look(&writes), "{writes:?} writes");
    }
    assert!(!is_a_look(&[]), "a call with no word is no look");
    assert!(!is_a_look(&["-c"]), "a setting that is cut short has no word after it");
}

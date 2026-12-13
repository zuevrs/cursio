//! What a window does for an adapter before a Thread of its agent asks for it (`adapters::ahead`). No real npm and no real agent runs: a stand-in `claude` prints a version and writes a line
//! to a file each time it is run, so that a test counts how many times it was run and never how long anything took.

use super::ahead::*;
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

#[cfg(unix)]
fn claude() -> Adapter {
    known().into_iter().find(|adapter| adapter.name == "claude").unwrap()
}

/// A computer whose one program is the person's own `claude` of this `version`: it prints the version and writes a line to `runs` beside it each time it is run.
#[cfg(unix)]
fn with_claude(scratch: &Scratch, version: &str) -> (Where, PathBuf) {
    let root = scratch.create().to_path_buf();
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    stage::executable(&bin.join("claude"), format!("#!/bin/sh\necho x >> \"$(dirname \"$0\")/runs\"\necho '{version}'\n"));
    (Where { home: root.join("adapters"), path: bin.clone().into_os_string() }, bin)
}

#[cfg(unix)]
fn runs(bin: &Path) -> usize {
    fs::read_to_string(bin.join("runs")).unwrap_or_default().lines().count()
}

#[cfg(unix)]
#[test]
fn the_persons_own_program_is_asked_its_version_by_the_window_and_a_thread_finds_the_answer_written() {
    let scratch = Scratch::new("ahead-own-version");
    let (w, bin) = with_claude(&scratch, "2.1.331 (Claude Code)");
    ask_own_versions(&w);
    assert_eq!(runs(&bin), 1, "the window asked the program once");
    // The check that a Thread makes before its adapter starts finds the answer in `claude.own` and runs nothing: its seconds were the window's.
    assert!(own::too_old(&w, &claude()).is_none());
    assert_eq!(runs(&bin), 1, "a Thread that starts after the window's look runs nothing");
    // A second window start, for a file that did not change, asks nothing either.
    ask_own_versions(&w);
    assert_eq!(runs(&bin), 1);
    // The agent is updated (another file of another size): the window's next look asks again, and the Thread after it does not.
    stage::executable(&bin.join("claude"), "#!/bin/sh\necho x >> \"$(dirname \"$0\")/runs\"\necho '2.1.332 (Claude Code, build 17)'\n");
    ask_own_versions(&w);
    assert_eq!(runs(&bin), 2);
    assert!(own::too_old(&w, &claude()).is_none());
    assert_eq!(runs(&bin), 2);
}

#[cfg(unix)]
#[test]
fn the_look_at_the_persons_programs_says_nothing_of_an_old_one_and_asks_none_that_is_not_there() {
    let scratch = Scratch::new("ahead-own-old");
    let (w, bin) = with_claude(&scratch, "1.0.88 (Claude Code)");
    ask_own_versions(&w);
    assert_eq!(runs(&bin), 1);
    // The Thread that needs it is the one that tells that it is too old, from the written answer.
    let told = own::too_old(&w, &claude()).expect("a program older than the card's floor is told by the Thread");
    assert_eq!(told.reason, Some(Reason::OldProgram));
    assert_eq!(runs(&bin), 1, "from what the window wrote");
    // A computer with no program of the agent: nothing is run and nothing is made.
    let empty = Scratch::new("ahead-own-none");
    let root = empty.create().to_path_buf();
    fs::create_dir_all(root.join("bin")).unwrap();
    let nobody = Where { home: root.join("adapters"), path: root.join("bin").into_os_string() };
    ask_own_versions(&nobody);
    assert!(!nobody.home.join("claude.own").exists());
}

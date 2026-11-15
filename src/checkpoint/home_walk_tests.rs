//! A walk that cannot end well is not made (fix430). The person's home folder is refused by what it is, and so is the root of a disk:
//! everything the person has is "in" one of them, git reads all of it for most of a minute before it says how many files there are, and
//! the answer is always "too many" (a Thread that was opened in a home of more than 50,000 files held its first turn of every hour for
//! 40 to 50 seconds, and the footer said that the folder was slow to read). And the walk of any folder that has more files than the
//! limit ends at the first name past the limit: git is told to stop, it is not read to its end.
//!
//! Both need a git that the test made, first on the PATH, and a HOME of its own. A process has those only before it starts (a test
//! thread that changed them would change them for every other test), so the one test below starts this test binary again for each part
//! (`gitops/unhappy_repos_tests.rs` does the same) and reads what the stand-in git wrote down when the part has ended.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;

/// Which part of the test the process that was started again runs; not set in the process of the test run itself.
#[cfg(unix)]
const PART: &str = "CURSIO_HOME_WALK_PART";

/// The folder that holds the world of a part: the home, the big folder, the stand-in git and what it wrote down.
#[cfg(unix)]
const WORLD: &str = "CURSIO_HOME_WALK_WORLD";

/// This test, as the test binary names it, so that the process started again runs it and nothing else.
#[cfg(unix)]
const TEST: &str = "checkpoint::home_walk_tests::the_home_folder_is_refused_by_its_place_and_a_walk_over_the_limit_ends_at_the_limit";

/// The git of the part. In `home` every call is written down and refused: nothing may be asked of git for a home folder. In `flood` git says
/// that the folder is a repository of its own, and then prints a hundred thousand names and goes on waiting for a minute, as git does in a
/// folder that is slow to read; in `quiet` it says nothing and waits. Its number is written down so that the test can see whether it, and
/// what it started, is left running.
#[cfg(unix)]
fn stand_in(part: &str, calls: &Path, pids: &Path) -> String {
    let record = format!("echo \"$*\" >> '{}'\n", calls.display());
    let names = if part == "flood" { "seq 1 100000 | tr '\\n' '\\000'; " } else { "" };
    match part {
        "home" => format!("#!/bin/sh\n{record}echo 'fatal: no git was meant to be asked' >&2\nexit 128\n"),
        _ => format!(
            "#!/bin/sh\n{record}\
             case \"$*\" in\n\
             *rev-parse*) printf '%s\\n%s\\n' \"$PWD\" \"$PWD/.git\"; exit 0;;\n\
             *\"ls-files -z --cached --others\"*) echo $$ >> '{pids}'; {names}exec sleep 60;;\n\
             esac\n\
             echo 'fatal: nothing else was meant to be asked' >&2\n\
             exit 128\n",
            pids = pids.display()
        ),
    }
}

/// Starts this test binary again for `part`, in a world of its own, and says what went wrong, if anything did. (`Result` here is the one of
/// this module's parent, which takes one type: the error of a part is told in words.)
#[cfg(unix)]
fn run_part(part: &str) -> std::result::Result<(), String> {
    let scratch = Scratch::new(&format!("home-walk-{part}"));
    let base = scratch.create().to_path_buf();
    let (home, big, bin) = (base.join("home"), base.join("big"), base.join("bin"));
    for folder in [&home, &big, &bin] {
        std::fs::create_dir_all(folder).unwrap();
    }
    for name in ["a.txt", "b.txt", "c.txt"] {
        std::fs::write(home.join(name), "x\n").unwrap();
    }
    std::fs::write(big.join("x.txt"), "x\n").unwrap();
    let (calls, pids) = (base.join("calls"), base.join("pids"));
    crate::testkit::stage::executable(&bin.join("git"), stand_in(part, &calls, &pids));
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let search = std::iter::once(bin.clone()).chain(std::env::split_paths(&old_path));
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--test-threads", "1", "--exact", TEST])
        .env(PART, part)
        .env(WORLD, &base)
        .env("HOME", &home)
        .env("PATH", std::env::join_paths(search).unwrap())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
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
    let asked = std::fs::read_to_string(&calls).unwrap_or_default();
    if part == "home" {
        return if asked.is_empty() { Ok(()) } else { Err(format!("git was asked something for the home folder:\n{asked}")) };
    }
    let started = std::fs::read_to_string(&pids).map_err(|_| "git was never asked for the list of files".to_string())?;
    let leader: i32 = started.lines().next().and_then(|line| line.trim().parse().ok()).ok_or_else(|| format!("no number of git in {started:?}"))?;
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while crate::os_process::is_group_alive(leader) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    if crate::os_process::is_group_alive(leader) {
        return Err("git, or a program that it started, is still running after the walk".to_string());
    }
    Ok(())
}

/// What the process that is started again for `home` does: its HOME is the folder `world/home`, which holds three files.
#[cfg(unix)]
fn the_home_folder_is_refused_without_git(world: &Path) {
    let home = world.join("home");
    assert_eq!(crate::os_paths::home_dir(), home, "the process was started with the home of its world");
    let limits = Limits::default();
    match on_turn_start_with("pane-1", &home, &limits) {
        Err(Error::TooBig { what, .. }) => assert_eq!(what, "more than 50000 files"),
        other => panic!("the start of a turn in the home folder was not refused for its size: {other:?}"),
    }
    assert_eq!(why_off(&home).as_deref(), Some("more than 50000 files"), "the refusal is told in the words of a folder over the limit");
    // It is noted where a refusal is noted for a folder with no repository, with the time and the words.
    let real = crate::os_fs::canonical(&home).unwrap();
    let note = shadow_git_dir_in(&shadows_dir(), &real).join("cursio-checkpoints-off");
    let text = std::fs::read_to_string(&note).unwrap_or_else(|error| panic!("no note at {}: {error}", note.display()));
    let (when, why) = text.split_once('\n').expect("the time, then the words");
    assert!((now() - when.trim().parse::<i64>().unwrap()).abs() < 60, "the note says when: {text:?}");
    assert_eq!(why.trim(), "more than 50000 files");
    // Said once: the same folder by another name (a link, the real path) is the same folder, and the hour after is quiet.
    let link = world.join("link-to-home");
    std::os::unix::fs::symlink(&home, &link).unwrap();
    for root in [&home, &link, &real] {
        let start = on_turn_start_with("pane-1", root, &limits);
        assert!(matches!(start, Ok(None)), "the start in {}: {start:?}", root.display());
        let end = on_turn_end_with("pane-1", root, &limits);
        assert!(matches!(end, Ok(None)), "the end in {}: {end:?}", root.display());
    }
}

/// What the process that is started again for `flood` does: `world/big` is a folder whose git prints a hundred thousand names and then waits.
#[cfg(unix)]
fn a_walk_over_the_limit_ends_git(world: &Path) {
    let big = crate::os_fs::canonical(world.join("big")).unwrap();
    let limits = Limits { max_files: 5, timeout: Duration::from_secs(20), ..Limits::default() };
    let began = Instant::now();
    let made = snapshot_with(&big, "pane-1", "1-start", &limits);
    let took = began.elapsed();
    match &made {
        Err(Error::TooBig { what, files, bytes }) => {
            assert_eq!(what, "more than 5 files");
            assert_eq!((*files, *bytes), (6, 0), "the walk ended at the first name past the limit");
        }
        other => panic!("a folder of a hundred thousand names was not refused for its size: {other:?}"),
    }
    // Not the wait of git for a minute, and not the limit that the call was given: the walk ended when it had seen enough. (Git waits and
    // so uses no time of the processor: the clock of the thread cannot tell this, the wall clock can.)
    let bound = crate::testkit::slack_below(Duration::from_secs(5), limits.timeout);
    assert!(took < bound, "the refusal took {took:?}, which is not within {bound:?}");
}

/// What the process that is started again for `quiet` does: git says that the folder is a repository, and then nothing, for a minute. The call
/// waits for the time it was given, no less (it was not told to stop by anything), and then says that git did not answer, and ends it.
#[cfg(unix)]
fn a_git_that_says_nothing_is_waited_for_no_longer_than_the_call_was_given(world: &Path) {
    let big = crate::os_fs::canonical(world.join("big")).unwrap();
    // The first run of a program that was never run is held back by the system for a moment, and the first call of the list (`rev-parse`) has
    // this time too, so it is the stretched one.
    let limits = Limits { max_files: 5, timeout: crate::testkit::slack_for(Duration::from_secs(2)), ..Limits::default() };
    let began = Instant::now();
    let made = snapshot_with(&big, "pane-1", "1-start", &limits);
    let took = began.elapsed();
    match &made {
        Err(Error::Git(said)) => assert_eq!(*said, format!("git ls-files did not answer in {:?}", limits.timeout)),
        other => panic!("a git that said nothing was not given up on: {other:?}"),
    }
    assert!(took >= limits.timeout, "the call gave up after {took:?}, before the time it was given");
    let bound = crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(60));
    assert!(took < bound, "the call took {took:?}, which is not within {bound:?}");
}

#[cfg(unix)]
#[test]
fn the_home_folder_is_refused_by_its_place_and_a_walk_over_the_limit_ends_at_the_limit() {
    if let Some(part) = std::env::var_os(PART) {
        let world = PathBuf::from(std::env::var_os(WORLD).expect("the folder of the world of the part"));
        match part.to_str() {
            Some("home") => the_home_folder_is_refused_without_git(&world),
            Some("flood") => a_walk_over_the_limit_ends_git(&world),
            Some("quiet") => a_git_that_says_nothing_is_waited_for_no_longer_than_the_call_was_given(&world),
            other => panic!("no such part: {other:?}"),
        }
        return;
    }
    let failed: Vec<String> = ["home", "flood", "quiet"].iter().filter_map(|part| run_part(part).err().map(|why| format!("{part}: {why}"))).collect();
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

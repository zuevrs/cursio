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
/// what it started, is left running. Run with no word at all it does nothing and writes nothing down: that is the run that pays the system's first
/// look at it (`run_part`), and it is not a call of git.
#[cfg(unix)]
fn stand_in(part: &str, calls: &Path, pids: &Path) -> String {
    let record = format!("[ \"$#\" -gt 0 ] || exit 0\necho \"$*\" >> '{}'\n", calls.display());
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
    let git = crate::testkit::stage::executable(&bin.join("git"), stand_in(part, &calls, &pids));
    // The system holds back the first run of a program that it has not seen, one at a time over the whole Mac, and a gate that runs its shards together has
    // that line seconds deep: a stand-in git that was written a moment ago was not yet running when the first call of the part (`rev-parse`, given two seconds)
    // had its time out, and the part told that git did not answer to `rev-parse` where it was meant to say that it did not answer to `ls-files`. The look is
    // paid here, in the time of the test, so that the times of the part are for what git says.
    crate::testkit::stage::first_run(&git);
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
    assert!(took < crate::testkit::slack_below(Duration::from_secs(5), limits.timeout), "the refusal took {took:?}, which is not within 5 s stretched by the slack but under the {:?} that the call was given", limits.timeout);
}

/// What the process that is started again for `quiet` does: git says that the folder is a repository, and then nothing, for a minute. The call
/// waits for the time it was given, no less (it was not told to stop by anything), and then says that git did not answer, and ends it.
#[cfg(unix)]
fn a_git_that_says_nothing_is_waited_for_no_longer_than_the_call_was_given(world: &Path) {
    let big = crate::os_fs::canonical(world.join("big")).unwrap();
    // The system's first look at the stand-in git was paid before this part began (`run_part`), so the first call of the list (`rev-parse`) is not
    // held back out of this time, and it is the answer of `ls-files` that is told when the time is out.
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

// ---- the pieces --------------------------------------------------------------------------------------------------------------------

/// A list as git prints it with `-z`: each name ends with a NUL.
fn listed(names: &[&str]) -> Vec<u8> {
    names.iter().flat_map(|name| name.bytes().chain(std::iter::once(0))).collect()
}

#[test]
fn a_name_that_comes_in_two_pieces_is_one_name_and_all_that_came_is_held() {
    let mut tally = Tally::new(3, &[], &[]);
    let whole = listed(&["alpha", "beta", "gamma"]);
    for piece in whole.chunks(4) {
        assert!(!tally.take(piece), "three names are not more than three");
    }
    assert_eq!(tally.over(), None);
    assert_eq!(tally.into_bytes(), whole);
}

#[test]
fn the_walk_ends_at_the_first_name_past_the_limit_however_much_more_is_in_the_piece() {
    let names: Vec<String> = (0..10_000).map(|number| format!("file-{number}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut tally = Tally::new(3, &[], &[]);
    assert!(tally.take(&listed(&names)), "ten thousand names are more than three");
    assert_eq!(tally.over(), Some(4), "the fourth name was the one that told");
    // The same where the names come one at a time: it is the name that ends it, not the piece.
    let mut tally = Tally::new(3, &[], &[]);
    let one_each = listed(&names[..6]);
    let ended_at = one_each.chunks("file-0\0".len()).position(|piece| tally.take(piece));
    assert_eq!(ended_at, Some(3), "the fourth piece, which holds the fourth name");
    assert_eq!(tally.over(), Some(4));
}

#[test]
fn a_folder_of_exactly_the_limit_is_not_over_and_a_limit_of_nothing_is_over_at_the_first_file() {
    let whole = listed(&["a", "b", "c"]);
    let mut tally = Tally::new(3, &[], &[]);
    assert!(!tally.take(&whole));
    assert_eq!(tally.over(), None);
    assert_eq!(tally.into_bytes(), whole);
    let mut none = Tally::new(0, &[], &[]);
    assert!(none.take(&listed(&["a"])));
    assert_eq!(none.over(), Some(1));
    assert!(!Tally::new(0, &[], &[]).take(b""), "a folder with no file is not over a limit of nothing");
    assert!(!Tally::new(usize::MAX, &[], &[]).take(&listed(&["a", "b"])), "a limit that no count reaches");
}

#[test]
fn a_name_that_is_listed_twice_is_one_file() {
    // The path of a merge that is not settled has an entry for each side of it.
    let mut tally = Tally::new(4, &[], &[]);
    assert!(!tally.take(&listed(&["a", "a", "a", "b", "b", "b", "c", "c", "c"])), "three files in nine entries are not more than four");
    assert_eq!(tally.over(), None);
    let more: Vec<String> = (0..20).map(|number| format!("d{number}")).collect();
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    assert!(tally.take(&listed(&more)), "twenty files more are");
    let files = tally.over().unwrap();
    assert!((5..=23).contains(&files), "{files}");
}

#[test]
fn a_place_of_an_agent_and_a_name_that_the_store_ignores_are_not_files_of_the_folder() {
    let own = [PathBuf::from(".claude")];
    let ignored: [&[u8]; 2] = [b"build/out.o", b"cache.db"];
    let mut tally = Tally::new(2, &own, &ignored);
    let names = [".claude/plans/one.md", ".claude/settings.json", "build/out.o", "cache.db", "a.txt", "b.txt"];
    assert!(!tally.take(&listed(&names)), "two files and four names that are not the folder's are not more than two");
    assert_eq!(tally.over(), None);
    assert!(tally.take(&listed(&["c.txt"])));
    assert_eq!(tally.over(), Some(3));
}

#[cfg(unix)]
#[test]
fn the_home_folder_and_the_root_of_a_disk_are_refused_by_their_place_and_no_other_folder_is() {
    let scratch = Scratch::new("refused-place");
    let base = scratch.create().to_path_buf();
    let (home, project) = (base.join("home"), base.join("home/project"));
    std::fs::create_dir_all(&project).unwrap();
    let real = crate::os_fs::canonical(&home).unwrap();
    assert_eq!(refused_place(&home, &home), Some(real.clone()));
    // A link to it and a way that goes up and down lead to the same folder, whichever of the two is spelled so.
    let link = base.join("link");
    std::os::unix::fs::symlink(&home, &link).unwrap();
    assert_eq!(refused_place(&link, &home), Some(real.clone()));
    assert_eq!(refused_place(&project.join(".."), &home), Some(real.clone()));
    assert_eq!(refused_place(&home, &link), Some(real));
    // A folder in it, beside it and above it is no home, and a folder that is not there is refused for nothing.
    assert_eq!(refused_place(&project, &home), None);
    assert_eq!(refused_place(&base, &home), None);
    assert_eq!(refused_place(&base.join("not-there"), &home), None);
    // The root of a disk is refused whatever the home is, and a home that is not there refuses nothing else.
    assert_eq!(refused_place(Path::new("/"), &home), Some(PathBuf::from("/")));
    assert_eq!(refused_place(&project, &base.join("no-home")), None);
}

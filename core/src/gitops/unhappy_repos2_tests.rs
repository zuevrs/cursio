//! The odd states of a person's repository, second pass of the audit `night_git_unhappy_repos`: what is new since the first, and the states that only
//! Windows has. The first pass ran on a Unix only (every test of `unhappy_repos_tests` is `cfg(unix)`), so what git for Windows and NTFS do to a project
//! (a hook with no executable bit to go by, a file that a program holds open, names that the system keeps for devices, line ends that `core.autocrlf`
//! turns, a path longer than 260, a link that a plain account may not make) was never asked of these calls.
//!
//! Each state is a small repository made with the real `git` in a folder of the test's own (`Place`: the home, the global config and the hooks are the
//! test's, never the person's). What a cell must keep is what the first pass keeps: no panic; an end within the bound of the call, with what the call
//! started ended too; nothing of the person's lost (the status and the index as git says them, the files); words that are one line and are not git's raw
//! `fatal:` or an `(os error N)`; a failure that is a stated one for `--json` (the error says the same after it has been written and read).
//! Every test prints the `CELL` lines of the report's table; run one with `--nocapture` to see them.

#[cfg(windows)]
mod on_windows {
    use super::super::tests::Place;
    use super::super::*;
    use crate::{checkpoint, worktree};
    use std::fs;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::PathBuf;

    // ---- the states ----------------------------------------------------------------------------------------------------------------

    /// A project with a commit that has `a.txt` (three lines) and `dir/b.txt`.
    fn project(place: &Place, name: &str) -> PathBuf {
        let repo = place.repo(name);
        place.write(&repo, "a.txt", "one\ntwo\nthree\n");
        place.write(&repo, "dir/b.txt", "bee\n");
        place.save(&repo, "first");
        repo
    }

    /// A hook of the person's, for every project, as a person writes one on Windows: a script whose first line names a shell. Git for Windows runs it by
    /// that line and takes no notice of a mode (a Windows file has no executable bit).
    fn hook(place: &Place, name: &str, script: &str) -> PathBuf {
        let path = place.dir.join("hooks").join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        path
    }

    /// What git says of a folder, for the test to compare: `-z` porcelain of the status, and the index.
    fn say(place: &Place, repo: &Path, args: &[&str]) -> String {
        String::from_utf8_lossy(&place.raw(repo, args).stdout).into_owned()
    }

    /// What a person would lose if a call went wrong: the status of the folder and the index, as git says them.
    fn stands(place: &Place, repo: &Path) -> (String, String) {
        (say(place, repo, &["status", "--porcelain=v2", "-z", "--untracked-files=all"]), say(place, repo, &["ls-files", "-s", "-z"]))
    }

    /// An error as a window says it: one line, in words, and the same after `--json` has written it and read it.
    fn said_right(error: &Error) -> String {
        let words = error.to_string();
        assert!(!words.trim().is_empty(), "{error:?} says nothing");
        assert!(!words.contains(['\n', '\r']), "one line: {words:?}");
        assert!(!words.contains("fatal:") && !words.contains("(os error") && !words.contains("\u{1b}["), "in words: {words:?}");
        assert!(words.chars().count() <= 300, "a line of the window, not {} characters: {words:?}", words.chars().count());
        let json = serde_json::to_string(error).unwrap();
        assert_eq!(&serde_json::from_str::<Error>(&json).unwrap(), error, "a stated failure for --json");
        words
    }

    /// One line of the report's table.
    fn cell(state: &str, call: &str, said: &str) {
        println!("CELL {state} | {call} | {said}");
    }

    fn paths(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    /// A file that is held open so that no other program may open it, as an editor, a build or a scanner holds one for a while.
    fn hold(path: &Path) -> fs::File {
        fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap()
    }

    fn lock_files_in(repo: &Path) -> Vec<String> {
        let mut found = Vec::new();
        let mut stack = vec![repo.join(".git")];
        while let Some(folder) = stack.pop() {
            for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|ext| ext == "lock") {
                    found.push(path.display().to_string());
                }
            }
        }
        found
    }

    // ---- a hook with no executable bit -----------------------------------------------------------------------------------------------

    /// A refused commit is told as the hook that stopped it where git has no mode to run a hook by: `has_hook` asked for an executable bit, which a
    /// Windows file never has, so the same refusal was `git said: ...` there and the window's own way of showing a hook's words was never reached.
    #[test]
    fn a_hook_that_refuses_a_commit_is_told_as_the_hook_that_stopped_it_where_a_file_has_no_executable_bit() {
        let Some(place) = Place::new("unhappy2-hook-commit") else { return };
        let repo = project(&place, "p");
        let first = head_oid(&repo).unwrap();
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        stage(&repo, &paths(&["a.txt"])).unwrap();
        hook(&place, "pre-commit", "echo 'lint failed: a.txt' >&2\nexit 1");
        let before = stands(&place, &repo);

        for (call, found) in [
            ("commit", commit(&repo, "change a", false)),
            ("commit --amend", commit(&repo, "change a", true)),
            ("commit_paths", commit_paths(&repo, "change a", &paths(&["a.txt"]))),
        ] {
            let error = found.unwrap_err();
            let words = said_right(&error);
            cell("hook_fails_no_exec_bit", call, &words);
            assert!(matches!(error, Error::Hook { .. }), "{call}: {error:?}");
            assert!(words.starts_with("a git hook stopped it: ") && words.contains("lint failed"), "{call}: {words}");
        }
        assert_eq!(stands(&place, &repo), before, "a refused commit leaves the folder and the index as they were");
        assert_eq!(head_oid(&repo).unwrap(), first, "and the branch where it was");
    }

    /// The same for a push that a `pre-push` hook refuses.
    #[test]
    fn a_hook_that_refuses_a_push_is_told_as_the_hook_that_stopped_it_where_a_file_has_no_executable_bit() {
        let Some(place) = Place::new("unhappy2-hook-push") else { return };
        let remote = place.bare("remote.git");
        let repo = project(&place, "p");
        place.git(&repo, &["remote", "add", "origin", &remote.display().to_string()]);
        hook(&place, "pre-push", "echo 'no pushes today' >&2\nexit 1");
        let before = stands(&place, &repo);

        let error = push(&repo, true).unwrap_err();
        let words = said_right(&error);
        cell("hook_fails_no_exec_bit", "push", &words);
        assert!(matches!(error, Error::Hook { .. }), "{error:?}");
        assert!(words.contains("no pushes today"), "{words}");
        assert_eq!(stands(&place, &repo), before);
        assert!(place.raw(&remote, &["for-each-ref"]).stdout.is_empty(), "nothing went to the remote");
    }

    // ---- a hook that never ends ----------------------------------------------------------------------------------------------------

    /// What a call that a hook hangs in is given before it is ended: git has to start, read the repository and run the hook (a shell of the MSYS kind
    /// that starts its own sleeper and asks the system for its number) inside that time, which is seconds on a machine that scans every program that
    /// starts and is building something. What the tests pin is that the call is ended for ITS time and takes the hook's sleeper with it, not that the
    /// time is eight seconds: the slack of the machine (`CURSIO_TEST_SLACK`) stretches it.
    fn hang_time() -> Duration {
        crate::testkit::slack_for(Duration::from_secs(8))
    }

    /// A hook that starts a sleeper, says the number that Windows has for it (what the shell calls `$!` is the shell's own number, and `winpid` is the
    /// system's; the system has no entry for a process in the first moments of it, so the hook asks until it has one) and waits for it. The file that
    /// has the number is returned: it is there whole or not at all.
    fn hangs(place: &Place, name: &str) -> PathBuf {
        let pidfile = place.dir.join("sleeper.pid");
        let said = pidfile.display().to_string().replace('\\', "/");
        let script = format!(
            "sleep 600 &\nsleeper=$!\ntries=0\nwhile [ $tries -lt 300 ]; do\n  cat /proc/$sleeper/winpid > '{said}.part' 2>/dev/null\n  if [ -s '{said}.part' ]; then mv '{said}.part' '{said}'; break; fi\n  tries=$((tries + 1))\ndone\nwait"
        );
        hook(place, name, &script);
        pidfile
    }

    /// The repository's own `core.hooksPath` (a task's folder and a checkpoint are not given the test's global config, a project's own is what they see).
    fn hooks_of_the_project(place: &Place, repo: &Path) {
        place.git(repo, &["config", "core.hooksPath", &place.dir.join("hooks").display().to_string()]);
    }

    /// Whether the sleeper that the hook started is gone within `within` of the call that ended. One that is not gone is ended, so that the test
    /// leaves nothing running.
    fn sleeper_is_gone(pidfile: &Path, within: Duration) -> bool {
        let said = fs::read_to_string(pidfile).expect("the hook ran and said its sleeper's number: the call was ended before the hook got that far");
        let pid: crate::os_process::Pid = said.trim().parse().expect("a number");
        let began = Instant::now();
        loop {
            if !crate::os_process::is_alive(pid) {
                return true;
            }
            if began.elapsed() > within {
                let _ = crate::os_process::kill_hard(pid);
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// A commit with a hook that never ends, by the git of `gitops` and its bound: what the call does, and the file that has the number of the hook's sleeper.
    /// `whose` is the test that asks, and the place is its own: two tests ask for these at once, and a place that both made and removed was one that the commit
    /// of the one found gone under it.
    fn ended_in_gitops(whose: &str) -> Option<(Place, PathBuf)> {
        let place = Place::new(&format!("unhappy2-hang-gitops-{whose}"))?;
        let repo = project(&place, "p");
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        let pidfile = hangs(&place, "pre-commit");
        let program = disk::git().unwrap();
        let began = Instant::now();
        let found = run(&program, &repo, &["commit", "-q", "-a", "-m", "a hook that hangs"], &[], None, hang_time());
        cell("hook_hangs", "commit", &format!("{:?} in {:?}", found.as_ref().map(|ran| ran.code), began.elapsed()));
        assert!(matches!(found, Err(Trouble::Timeout)), "a commit with a hook that never ends is ended for its time, not {:?}", found.map(|ran| ran.code));
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(40)), "it took {:?}", began.elapsed());
        Some((place, pidfile))
    }

    /// The same by the git of a task's folder (`worktree`).
    fn ended_in_worktree(whose: &str) -> Option<(Place, PathBuf)> {
        let place = Place::new(&format!("unhappy2-hang-worktree-{whose}"))?;
        let repo = project(&place, "p");
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        hooks_of_the_project(&place, &repo);
        let pidfile = hangs(&place, "pre-commit");
        let began = Instant::now();
        let found = worktree::ask_within(
            &repo,
            &["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-a", "-m", "a hook that hangs"],
            hang_time(),
        );
        cell("hook_hangs", "worktree git", &format!("{found:?} in {:?}", began.elapsed()));
        assert!(found.as_ref().is_err_and(|words| words.contains("did not answer")), "a git whose hook never ends is ended for its time, not {found:?}");
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(40)), "it took {:?}", began.elapsed());
        Some((place, pidfile))
    }

    /// The same by the git of a checkpoint.
    fn ended_in_checkpoint(whose: &str) -> Option<(Place, PathBuf)> {
        let place = Place::new(&format!("unhappy2-hang-checkpoint-{whose}"))?;
        let repo = project(&place, "p");
        hooks_of_the_project(&place, &repo);
        let pidfile = hangs(&place, "reference-transaction");
        let limits = checkpoint::Limits { timeout: hang_time(), ..checkpoint::Limits::default() };
        let began = Instant::now();
        let found = checkpoint::snapshot_with(&repo, "audit", "1-start", &limits);
        cell("hook_hangs", "checkpoint", &format!("{:?} in {:?}", found.as_ref().map(|_| ()).map_err(|error| error.to_string()), began.elapsed()));
        assert!(found.as_ref().is_err_and(|error| error.to_string().contains("did not answer")), "a checkpoint whose hook never ends is ended for its time, not {found:?}");
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(60)), "it took {:?}", began.elapsed());
        Some((place, pidfile))
    }

    /// `attempt` again while `good` says that it did not come to what it was made for, until it does or `for_how_long` is out: what the last attempt gave, and how
    /// many were made. An attempt that gives nothing (a place that cannot be used) is the end of it.
    fn tried_until<T>(for_how_long: Duration, mut attempt: impl FnMut() -> Option<T>, good: impl Fn(&T) -> bool) -> Option<(T, usize)> {
        let until = Instant::now() + for_how_long;
        let mut tries = 0;
        loop {
            tries += 1;
            let found = attempt()?;
            if good(&found) || Instant::now() >= until {
                return Some((found, tries));
            }
        }
    }

    /// One of the three `ended_in_*`, made again while the hook did not get to run before the call was ended. Git has to start, and so has the shell of the hook and
    /// its sleeper, inside `hang_time()`, and on a laptop that is busy with other tests the start of git alone has taken the whole of it (`commit: Err(Timeout) in
    /// 10.1 s`, and no file with a number: the hook never ran). What the tests below pin is what a call does that gave up on a hook that ran, and a try in which the
    /// hook did not run says nothing of it: it is made again, in a place of its own, until one does or the time is out.
    fn ended_by(ended: fn(&str) -> Option<(Place, PathBuf)>, whose: &str) -> Option<(Place, PathBuf)> {
        let (found, tries) = tried_until(crate::testkit::slack_for(Duration::from_secs(120)), || ended(whose), |(_, pidfile)| pidfile.is_file())?;
        if tries > 1 {
            println!("NOTE: the hook ran at the try {tries} of the call and not before: git was late in starting");
        }
        Some(found)
    }

    #[test]
    fn a_try_that_did_not_come_to_what_it_was_made_for_is_made_again_in_the_time_there_is_and_the_last_try_is_what_is_given() {
        let mut gave = vec![Some(0), Some(0), Some(7)].into_iter();
        assert_eq!(tried_until(Duration::from_secs(30), || gave.next().expect("no try after the one that came to it"), |found| *found > 0), Some((7, 3)));
        let mut made = 0;
        let found = tried_until(
            Duration::from_secs(30),
            || {
                made += 1;
                Some(5)
            },
            |found| *found > 0,
        );
        assert_eq!((found, made), (Some((5, 1)), 1), "a try that came to it is not made again");
        assert_eq!(tried_until(Duration::from_secs(30), || None::<i32>, |_| false), None, "a place that cannot be used is the end of it");
        let began = Instant::now();
        let (last, tries) = tried_until(Duration::from_millis(150), || Some(0), |found| *found > 0).unwrap();
        assert!(last == 0 && tries >= 2 && began.elapsed() >= Duration::from_millis(150), "{last} {tries} {:?}", began.elapsed());
    }

    /// A call that a hook hangs in ends for its own time, in words, by each of the three gits; the sleeper that the hook started is looked at, and ended by the test
    /// when the call did not take it (the next test is about that).
    #[test]
    fn a_git_that_a_hook_never_lets_go_of_is_ended_for_its_time_by_each_of_the_three_on_windows() {
        for (name, ended) in [("gitops", ended_in_gitops as fn(&str) -> Option<(Place, PathBuf)>), ("worktree", ended_in_worktree), ("checkpoint", ended_in_checkpoint)] {
            let Some((place, pidfile)) = ended_by(ended, "bound") else { return };
            let gone = sleeper_is_gone(&pidfile, Duration::from_secs(2));
            cell("hook_hangs", &format!("{name}: the hook's sleeper"), if gone { "ended with the call" } else { "STILL RUNNING after the call (ended by the test)" });
            drop(place);
        }
    }

    /// The programs that a hook runs are started by the shell of git for Windows (a shell of the MSYS kind, which starts a program by `fork` and `exec`), and the
    /// system does not list one of them under any program that is still there, so a walk of the parents (the walk of `taskkill /T /F`, which leaves the sleeper
    /// running too) never reaches it. A call that gave up on a hook ends git, the hook's shell and what the hook ran, by each of the three gits: each holds the group
    /// of its git from the start of it (`gitops::follow_group`).
    #[test]
    fn the_programs_that_a_hook_started_are_ended_with_the_call_that_gave_up_on_it_on_windows() {
        for (name, ended) in [("gitops", ended_in_gitops as fn(&str) -> Option<(Place, PathBuf)>), ("worktree", ended_in_worktree), ("checkpoint", ended_in_checkpoint)] {
            let Some((place, pidfile)) = ended_by(ended, "sleeper") else { return };
            assert!(sleeper_is_gone(&pidfile, crate::testkit::slack_for(Duration::from_secs(10))), "{name}: the hook's sleeper is still running after the call was ended");
            drop(place);
        }
    }

    // ---- a file that a program holds open ------------------------------------------------------------------------------------------

    /// A file that an editor, a build or a virus scanner has open, so that git cannot open it (a sharing violation, which git calls `Permission denied` or
    /// `Invalid argument`): every call that has to read or replace it fails and says so, and the person's file and the index are what they were.
    #[test]
    fn a_file_that_another_program_holds_is_told_by_every_call_that_needs_it_and_nothing_is_lost() {
        let Some(place) = Place::new("unhappy2-held") else { return };
        let repo = project(&place, "p");
        let first = head_oid(&repo).unwrap();
        place.write(&repo, "a.txt", "one\nTWO\nthree\n");
        place.write(&repo, "dir/b.txt", "bee, changed\n");
        place.write(&repo, "new.txt", "new\n");
        let index = say(&place, &repo, &["ls-files", "-s", "-z"]);

        let held = hold(&repo.join("a.txt"));
        let held_new = hold(&repo.join("new.txt"));

        // What only looks: it answers, and the held file is among the changed.
        let found = status(&repo).expect("the Changes panel is asked");
        let names: Vec<&str> = found.files.iter().map(|file| file.path.as_str()).collect();
        cell("file_held_open", "status", &format!("{names:?}"));
        assert!(names.contains(&"a.txt") && names.contains(&"new.txt") && names.contains(&"dir/b.txt"), "{names:?}");

        // What has to read it says why, or reads it as git can: either is an answer.
        let results = [
            ("diff_in", diff_in(&repo, Some("a.txt"), Scope::Unstaged, 3).map(|_| ())),
            ("hunks", hunks(&repo, "a.txt", Scope::Unstaged).map(|_| ())),
            ("stage", stage(&repo, &paths(&["a.txt"]))),
            ("stage (new)", stage(&repo, &paths(&["new.txt"]))),
            ("discard", discard(&repo, &paths(&["a.txt"]), true)),
            ("discard (new)", discard(&repo, &paths(&["new.txt"]), true)),
            ("commit_paths", commit_paths(&repo, "change a", &paths(&["a.txt"])).map(|_| ())),
        ];
        for (call, result) in results {
            match result {
                Ok(()) => cell("file_held_open", call, "it was done, the file was not needed"),
                Err(error) => cell("file_held_open", call, &said_right(&error)),
            }
        }
        // A checkpoint is made without the file that it cannot read, and says so.
        let made = checkpoint::snapshot(&repo, "audit", "1-start");
        cell("file_held_open", "checkpoint", &format!("{:?}", made.as_ref().map(|one| (&one.left_out, &one.notes)).map_err(|error| error.to_string())));
        assert!(made.is_ok(), "a checkpoint is made of what can be read: {made:?}");

        drop((held, held_new));
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "one\nTWO\nthree\n", "the person's file is as they left it");
        assert_eq!(fs::read_to_string(repo.join("new.txt")).unwrap(), "new\n", "and so is the new one");
        assert_eq!(fs::read_to_string(repo.join("dir/b.txt")).unwrap(), "bee, changed\n");
        assert_eq!(head_oid(&repo).unwrap(), first, "no commit was made of what was not read");
        assert_eq!(say(&place, &repo, &["ls-files", "-s", "-z"]), index, "nothing went into the index that was not read");
        assert!(lock_files_in(&repo).is_empty(), "no lock is left behind: {:?}", lock_files_in(&repo));
    }

    /// The undo of a turn that began while another program held two files of the person's: git could not read them, so the start does not have the new
    /// one and has what the index had of the tracked one (without the person's edit), and the end, made after the program let go, has both as they are.
    /// The undo must not take the difference for the turn's work: it would delete the person's new file and put the index's version over the person's edit.
    #[test]
    fn the_undo_of_a_turn_leaves_a_file_that_could_not_be_read_at_its_start_as_the_person_had_it() {
        let Some(place) = Place::new("unhappy2-undo-held") else { return };
        let repo = project(&place, "p");
        place.write(&repo, "a.txt", "one\nTWO, the person's\nthree\n");
        place.write(&repo, "new.txt", "the person's new file\n");
        let (held, held_new) = (hold(&repo.join("a.txt")), hold(&repo.join("new.txt")));
        let start = checkpoint::snapshot(&repo, "audit", "1-start").unwrap();
        cell("file_held_open", "checkpoint at the start of a turn", &format!("{:?}", start.notes));
        drop((held, held_new));
        // The turn: the agent makes a file of its own, and the program has let go of the others.
        place.write(&repo, "agent.txt", "the agent's file\n");
        let end = checkpoint::snapshot(&repo, "audit", "1-end").unwrap();
        let report = checkpoint::undo(&repo, &start, &end, &[]).unwrap();
        cell("file_held_open", "undo of that turn", &format!("deleted {:?}, restored {:?}, skipped {:?}", report.deleted, report.restored, report.skipped));
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "one\nTWO, the person's\nthree\n", "the person's edit is not put back to what the index had");
        assert_eq!(fs::read_to_string(repo.join("new.txt")).unwrap(), "the person's new file\n", "the person's new file is not taken for the agent's");
        assert!(!repo.join("agent.txt").exists(), "what the agent made is taken away");
    }

    // ---- a name that the system keeps ----------------------------------------------------------------------------------------------

    /// A branch with the name of a device (`aux`, `con`, `nul.txt`, `com1`): git has to make a file of that name (and `NAME.lock` first) in the folder of the
    /// refs, which Windows does not allow, so the branch is not made. Nothing is made, nothing is left, and the call says so in one line.
    #[test]
    fn a_branch_named_for_a_device_is_not_made_and_the_call_says_so_and_leaves_nothing() {
        let Some(place) = Place::new("unhappy2-device-branch") else { return };
        let repo = project(&place, "p");
        let before = stands(&place, &repo);
        for name in ["aux", "con", "nul.txt", "feature/aux", "com1", "LPT9"] {
            for (call, result) in [("create_branch", create_branch(&repo, name)), ("switch", switch(&repo, name))] {
                let error = result.unwrap_err();
                let words = said_right(&error);
                cell("branch_named_for_a_device", &format!("{call} {name}"), &words);
                assert!(!matches!(error, Error::Halfway { .. }), "{call} {name}: nothing was written to be halfway: {error:?}");
            }
            let names: Vec<String> = branches(&repo).unwrap().into_iter().map(|branch| branch.name).collect();
            assert_eq!(names, ["main"], "no branch was made for {name}");
        }
        assert_eq!(stands(&place, &repo), before);
        assert!(lock_files_in(&repo).is_empty(), "{:?}", lock_files_in(&repo));
        assert_eq!(status(&repo).unwrap().branch.name.as_deref(), Some("main"));
    }

    /// Names that Windows makes of what a Unix would: spaces, marks of a shell, the same letter whole and as a letter and its accent, other scripts, an
    /// emoji, a folder with a space. Each is a file that the Changes panel lists by its name, that is staged, committed with its message, shown in a
    /// diff and thrown away as that name and no other.
    #[test]
    fn files_with_the_names_that_windows_makes_are_listed_staged_committed_shown_and_discarded_by_those_names() {
        let Some(place) = Place::new("unhappy2-names") else { return };
        let repo = project(&place, "p");
        let names = [
            "a b.txt",
            "it's.txt",
            "hash#.txt",
            "100%.txt",
            "dollar$.txt",
            "amp&.txt",
            "semi;colon.txt",
            "paren(1).txt",
            "brace{1}.txt",
            "bang!.txt",
            "at@.txt",
            "caf\u{e9}.txt",
            "cafe\u{301}.txt",
            "日本語.txt",
            "Привет.txt",
            "😀.txt",
            "dir with space/inner file.txt",
            "UPPER.TXT",
        ];
        for name in names {
            place.write(&repo, name, "first\nsecond\nthird\n");
        }
        let found = status(&repo).unwrap();
        let listed: Vec<&str> = found.files.iter().filter(|file| file.untracked).map(|file| file.path.as_str()).collect();
        for name in names {
            // A folder that is all new is one entry, as git says it.
            let there = listed.iter().any(|path| *path == name || (name.contains('/') && path.trim_end_matches('/') == name.split('/').next().unwrap()));
            cell("windows_file_names", &format!("status {name}"), if there { "listed" } else { "MISSING" });
            assert!(there, "{name:?} is not in {listed:?}");
        }
        stage_all(&repo).unwrap();
        let oid = commit(&repo, "the names", false).unwrap();
        let tree = say(&place, &repo, &["ls-tree", "-r", "--name-only", "-z", &oid]);
        for name in names {
            assert!(tree.split('\0').any(|line| line == name), "{name:?} is in the commit as it was written: {tree:?}");
        }
        for name in names {
            place.write(&repo, name, "first\nsecond, changed\nthird\n");
        }
        for name in names {
            let shown = diff_in(&repo, Some(name), Scope::Unstaged, 3).unwrap_or_else(|error| panic!("{name:?}: {error}"));
            assert!(shown.contains("second, changed"), "{name:?}: {shown}");
            let found = hunks(&repo, name, Scope::Unstaged).unwrap_or_else(|error| panic!("{name:?}: {error}"));
            assert_eq!(found.len(), 1, "{name:?}");
        }
        // One hunk staged and unstaged by its name, one file reverted by its name: the others are not touched.
        let one = names[0];
        let hunk = hunks(&repo, one, Scope::Unstaged).unwrap().remove(0);
        stage_hunk(&repo, one, &hunk.head).unwrap();
        assert_eq!(hunks(&repo, one, Scope::Staged).unwrap().len(), 1);
        unstage_hunk(&repo, one, &hunk.head).unwrap();
        discard(&repo, &paths(&[names[12]]), true).unwrap();
        assert_eq!(fs::read_to_string(repo.join(names[12])).unwrap(), "first\nsecond\nthird\n", "the accent's file went back");
        assert_eq!(fs::read_to_string(repo.join(names[11])).unwrap(), "first\nsecond, changed\nthird\n", "its twin did not");
        let status_after = status(&repo).unwrap();
        assert_eq!(status_after.files.iter().filter(|file| file.worktree.is_some()).count(), names.len() - 1);
    }

    // ---- line ends ----------------------------------------------------------------------------------------------------------------

    fn crlf(text: &str) -> String {
        text.replace('\n', "\r\n")
    }

    /// A file that the person's editor writes with CRLF, in a project with `core.autocrlf=true` (what git for Windows is installed with): its blob has
    /// LF, so a hunk is staged and unstaged in LF and reverted in the folder, where the file is CRLF.
    #[test]
    fn hunks_of_a_file_with_crlf_line_ends_are_staged_unstaged_and_reverted_where_autocrlf_is_true() {
        let Some(place) = Place::new("unhappy2-crlf") else { return };
        let repo = place.repo("p");
        place.git(&repo, &["config", "core.autocrlf", "true"]);
        let lines: Vec<String> = (1..=10).map(|number| format!("line {number}")).collect();
        let text = |lines: &[String]| crlf(&(lines.join("\n") + "\n"));
        fs::write(repo.join("crlf.txt"), text(&lines)).unwrap();
        place.save(&repo, "first");
        let mut changed = lines.clone();
        changed[1] = "line 2 changed".to_string();
        changed[9] = "line 10 changed".to_string();
        fs::write(repo.join("crlf.txt"), text(&changed)).unwrap();

        let found = hunks(&repo, "crlf.txt", Scope::Unstaged).unwrap();
        cell("autocrlf_true_crlf_file", "hunks", &format!("{} hunks", found.len()));
        assert_eq!(found.len(), 2, "two changes far apart are two hunks: {found:?}");
        stage_hunk(&repo, "crlf.txt", &found[0].head).unwrap();
        let staged = hunks(&repo, "crlf.txt", Scope::Staged).unwrap();
        assert_eq!(staged.len(), 1, "one hunk is in the index");
        assert!(say(&place, &repo, &["show", ":crlf.txt"]).contains("line 2 changed") && !say(&place, &repo, &["show", ":crlf.txt"]).contains("line 10 changed"));
        unstage_hunk(&repo, "crlf.txt", &staged[0].head).unwrap();
        assert!(hunks(&repo, "crlf.txt", Scope::Staged).unwrap().is_empty(), "and out of it again");
        assert_eq!(fs::read_to_string(repo.join("crlf.txt")).unwrap(), text(&changed), "staging a hunk does not touch the file");

        let unstaged = hunks(&repo, "crlf.txt", Scope::Unstaged).unwrap();
        revert_hunk(&repo, "crlf.txt", &unstaged[1].head).unwrap();
        let mut expected = changed.clone();
        expected[9] = "line 10".to_string();
        let now = fs::read_to_string(repo.join("crlf.txt")).unwrap();
        cell("autocrlf_true_crlf_file", "revert_hunk", &format!("{} CRs of {} lines", now.matches('\r').count(), now.lines().count()));
        assert_eq!(now, text(&expected), "the hunk went back and the file is still CRLF all through (shown with its returns)");
    }

    /// The text of a commit that a text box of Windows wrote, with CRLF between its lines: git keeps it without the returns, and the box that is given back
    /// after the commit is taken back has none either.
    #[test]
    fn a_message_that_a_text_box_wrote_with_crlf_is_committed_without_the_returns_and_given_back_without_them() {
        let Some(place) = Place::new("unhappy2-crlf-message") else { return };
        let repo = project(&place, "p");
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        stage_all(&repo).unwrap();
        let oid = commit(&repo, "subject line\r\n\r\nbody one\r\nbody two\r\n", false).unwrap();
        let raw = place.raw(&repo, &["log", "-1", "--format=%B", &oid]).stdout;
        cell("crlf_commit_message", "commit", &format!("{:?}", String::from_utf8_lossy(&raw)));
        assert!(!raw.contains(&b'\r'), "no return is in the message: {:?}", String::from_utf8_lossy(&raw));
        assert_eq!(String::from_utf8_lossy(&raw).trim_end(), "subject line\n\nbody one\nbody two");
        let undone = undo_last_commit(&repo).unwrap();
        assert_eq!(undone.message, "subject line\n\nbody one\nbody two");
    }

    // ---- a path longer than the system reads --------------------------------------------------------------------------------------

    /// A file whose path is longer than 260 (the length that most of Windows reads): git is not asked to have `core.longpaths`, and what it makes of the
    /// file is told, or the file is taken as any other. The person's file is there after every call.
    #[test]
    fn a_file_whose_path_is_longer_than_260_is_taken_or_refused_in_words_and_is_never_lost() {
        let Some(place) = Place::new("unhappy2-long-path") else { return };
        let repo = project(&place, "p");
        let deep = format!("d1/d2/d3/{}.txt", "x".repeat(200));
        place.write(&repo, &deep, "long\n");
        let full = repo.join(&deep);
        assert!(full.display().to_string().len() > 260, "the path is long: {}", full.display().to_string().len());

        match status(&repo) {
            Ok(found) => {
                let there = found.files.iter().any(|file| file.path.starts_with("d1"));
                cell("path_longer_than_260", "status", if there { "listed" } else { "answered, and the file is not in it" });
            }
            Err(error) => cell("path_longer_than_260", "status", &said_right(&error)),
        }
        for (call, result) in [
            ("stage", stage(&repo, &paths(&[deep.as_str()]))),
            ("commit_paths", commit_paths(&repo, "long", &paths(&[deep.as_str()])).map(|_| ())),
            ("discard", discard(&repo, &paths(&[deep.as_str()]), true)),
        ] {
            match result {
                Ok(()) => cell("path_longer_than_260", call, "done"),
                Err(error) => cell("path_longer_than_260", call, &said_right(&error)),
            }
            assert!(full.is_file() || call == "discard", "{call}: the person's file is there");
        }
        assert!(lock_files_in(&repo).is_empty(), "{:?}", lock_files_in(&repo));
    }

    // ---- a link that a plain account may not make ----------------------------------------------------------------------------------

    /// A project that has a link in it (a Unix made it), on a Windows where git has `core.symlinks=false` and wrote the link as a file with the name of its
    /// target: an agent deletes the link, and the undo of the turn has to put it back. A link is not made without Developer Mode or an administrator, so the
    /// undo does what it can and says so in words: the file is put back (as a link where links are made), or told as skipped, and nothing is half written.
    #[test]
    fn the_undo_of_a_turn_that_deleted_a_link_puts_it_back_or_says_why_it_could_not_and_leaves_nothing_half_written() {
        let Some(place) = Place::new("unhappy2-link-undo") else { return };
        let repo = place.repo("p");
        place.git(&repo, &["config", "core.symlinks", "false"]);
        place.write(&repo, "target.txt", "the target\n");
        let blob = place.dir.join("link.blob");
        fs::write(&blob, "target.txt").unwrap();
        let oid = place.git(&repo, &["hash-object", "-w", &blob.display().to_string()]);
        place.git(&repo, &["add", "target.txt"]);
        place.git(&repo, &["update-index", "--add", "--cacheinfo", &format!("120000,{oid},link")]);
        place.git(&repo, &["commit", "-q", "-m", "a link"]);
        // As git on this Windows writes it: a file that has the target's name in it.
        fs::write(repo.join("link"), "target.txt").unwrap();
        assert!(say(&place, &repo, &["status", "--porcelain"]).trim().is_empty(), "the link as a file is clean: {}", say(&place, &repo, &["status", "--porcelain"]));

        let start = checkpoint::snapshot(&repo, "audit", "1-start").unwrap();
        fs::remove_file(repo.join("link")).unwrap();
        let end = checkpoint::snapshot(&repo, "audit", "1-end").unwrap();
        let report = checkpoint::undo(&repo, &start, &end, &[]).unwrap();
        let said = format!("restored {:?}, skipped {:?}", report.restored, report.skipped);
        cell("link_with_symlinks_false", "undo", &said);
        match fs::symlink_metadata(repo.join("link")) {
            Ok(_) => assert!(report.restored.iter().any(|path| path == "link"), "it is there, and it is said: {said}"),
            Err(_) => {
                let skipped = report.skipped.iter().find(|one| one.path == "link").unwrap_or_else(|| panic!("it is not there, and that is told: {said}"));
                if let checkpoint::Why::Failed(words) = &skipped.why {
                    assert!(!words.contains("(os error") && !words.contains('\n'), "in words: {words}");
                }
            }
        }
        let left: Vec<String> = fs::read_dir(&repo).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with(".cursio-undo")).collect();
        assert!(left.is_empty(), "no half-written file is left: {left:?}");
    }

    // ---- a merge that is asked about before it is made -----------------------------------------------------------------------------

    /// What a probe takes on this kind of machine: it asks git more than five times, each a program that Windows starts slowly, and a card waits `DEADLINE`
    /// for all of them. The test is given the time of a test, so that it says what the answer is; the time it took is the line of the table.
    #[test]
    fn a_probe_of_two_branches_that_clash_answers_with_the_files_and_says_how_long_it_took() {
        let Some(place) = Place::new("unhappy2-probe") else { return };
        let repo = place.repo("p");
        place.write(&repo, "a.txt", "one\ntwo\nthree\n");
        place.save(&repo, "first");
        place.git(&repo, &["checkout", "-q", "-b", "side"]);
        place.write(&repo, "a.txt", "one\nside\nthree\n");
        place.save(&repo, "side");
        place.git(&repo, &["checkout", "-q", "main"]);
        place.write(&repo, "a.txt", "one\nmain\nthree\n");
        place.save(&repo, "main");
        place.git(&repo, &["checkout", "-q", "side"]);

        // What one start of git costs here, now: the probe is a number of them, and a machine that is busy makes each one dear.
        let one_start = (0..3)
            .map(|_| {
                let began = Instant::now();
                place.git(&repo, &["rev-parse", "--git-dir"]);
                began.elapsed()
            })
            .min()
            .unwrap();
        let began = Instant::now();
        let found = probe(&repo, "main").unwrap();
        let took = began.elapsed();
        cell(
            "probe_on_windows",
            "probe",
            &format!("{} in {took:?}: {:.1} starts of git ({one_start:?} each, a card waits {:?})", found.line(), took.as_secs_f64() / one_start.as_secs_f64(), probe::DEADLINE),
        );
        match found {
            Probe::Conflicts { files, hunks, .. } => assert_eq!((files.len(), hunks), (1, 1), "{files:?}"),
            other => panic!("the two branches clash: {other:?}"),
        }
    }

    // ---- a folder that git says is of another account ------------------------------------------------------------------------------

    const OF_ANOTHER: &str = "CURSIO_UNHAPPY2_OF_ANOTHER_ACCOUNT";
    const OWNER_TEST: &str = "gitops::unhappy_repos2_tests::on_windows::a_folder_that_git_says_is_of_another_account_is_met_in_words_by_every_call";

    /// Every file of a project, and what git keeps of its state (but not its objects, which are only added to), as bytes: what a call that is refused must
    /// leave exactly as it was.
    fn all_of(repo: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
        fn walk(folder: &Path, top: &Path, into: &mut std::collections::BTreeMap<String, Vec<u8>>) {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                let name = path.strip_prefix(top).unwrap().display().to_string().replace('\\', "/");
                if name == ".git/objects" {
                    continue;
                }
                if path.is_dir() {
                    walk(&path, top, into);
                } else {
                    into.insert(name, fs::read(&path).unwrap_or_default());
                }
            }
        }
        let mut found = std::collections::BTreeMap::new();
        walk(repo, repo, &mut found);
        found
    }

    /// The child: the project is made, and then git is told (as git's own tests tell it, `GIT_TEST_ASSUME_DIFFERENT_OWNER`) that its folder is of another
    /// account: it says `detected dubious ownership` to every call, as it does to a person whose project was made by another user or by the system.
    /// Every call of the window, of a task and of a checkpoint is asked, and each says no and does nothing to the folder.
    fn in_a_folder_of_another_account() {
        let Some(place) = Place::new("unhappy2-owner") else { return };
        let repo = project(&place, "p");
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        place.write(&repo, "new.txt", "new\n");
        let remote = place.bare("remote.git");
        place.git(&repo, &["remote", "add", "origin", &remote.display().to_string()]);
        let head = hunks(&repo, "a.txt", Scope::Unstaged).unwrap().remove(0).head;
        let before = all_of(&repo);
        // SAFETY: this process was started for this one test and nothing else runs in it, so nothing reads the environment while it changes.
        unsafe { std::env::set_var("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1") };
        let said = |found: Result<(), Error>| found.map_err(|error| error.to_string());
        let began = Instant::now();
        let results: Vec<(&str, Result<(), String>)> = vec![
            ("status", said(status(&repo).map(|_| ()))),
            ("diff_in", said(diff_in(&repo, Some("a.txt"), Scope::Unstaged, 3).map(|_| ()))),
            ("hunks", said(hunks(&repo, "a.txt", Scope::Unstaged).map(|_| ()))),
            ("stage", said(stage(&repo, &paths(&["a.txt"])))),
            ("unstage", said(unstage(&repo, &paths(&["a.txt"])))),
            ("stage_all", said(stage_all(&repo))),
            ("stage_hunk", said(stage_hunk(&repo, "a.txt", &head))),
            ("unstage_hunk", said(unstage_hunk(&repo, "a.txt", &head))),
            ("revert_hunk", said(revert_hunk(&repo, "a.txt", &head))),
            ("discard", said(discard(&repo, &paths(&["a.txt", "new.txt"]), true))),
            ("commit", said(commit(&repo, "a message", false).map(|_| ()))),
            ("commit_paths", said(commit_paths(&repo, "a message", &paths(&["a.txt"])).map(|_| ()))),
            ("undo_last_commit", said(undo_last_commit(&repo).map(|_| ()))),
            ("switch", said(switch(&repo, "main"))),
            ("create_branch", said(create_branch(&repo, "other"))),
            ("branches", said(branches(&repo).map(|_| ()))),
            ("log", said(log(&repo, 5).map(|_| ()))),
            ("head_oid", said(head_oid(&repo).map(|_| ()))),
            ("branch_changes", said(branch_changes(&repo).map(|_| ()))),
            ("push", said(push(&repo, true).map(|_| ()))),
            ("pull_ff_only", said(pull_ff_only(&repo).map(|_| ()))),
            ("probe", said(probe(&repo, "main").map(|_| ()))),
            ("graph", said(graph(&repo, "main").map(|_| ()))),
            ("worktree look", worktree::look(&repo).map(|_| ())),
            ("checkpoint save", checkpoint::snapshot(&repo, "audit", "1-start").map(|_| ()).map_err(|error| error.to_string())),
        ];
        let took = began.elapsed();
        let mut faults = Vec::new();
        for (call, found) in &results {
            match found {
                Ok(()) => {
                    cell("dubious_ownership", call, "ANSWERED, as if the folder were the person's");
                    faults.push(format!("{call} answered where git refuses the folder"));
                }
                Err(words) => {
                    let one_line = !words.contains(['\n', '\r']);
                    let plain = !words.contains("fatal:") && !words.contains("(os error");
                    let names_it = words.contains("dubious ownership");
                    cell("dubious_ownership", call, &format!("{words:?} [one line: {one_line}, no raw fatal: {plain}, names the cause: {names_it}]"));
                }
            }
        }
        assert_eq!(all_of(&repo), before, "not one call of them changed a file of the project or what git keeps of it");
        assert!(took < crate::testkit::slack_for(Duration::from_secs(120)), "the calls took {took:?}");
        assert!(faults.is_empty(), "{faults:?}");
    }

    #[test]
    fn a_folder_that_git_says_is_of_another_account_is_met_in_words_by_every_call() {
        if std::env::var_os(OF_ANOTHER).is_some() {
            in_a_folder_of_another_account();
            return;
        }
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--test-threads", "1", "--nocapture", "--exact", OWNER_TEST])
            .env(OF_ANOTHER, "1")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
        let out = child.wait_with_output().unwrap();
        let told = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        // The first of them is on the line of the harness's `test ... `, which has no end of line when nothing is captured.
        for line in told.lines().filter_map(|line| line.find("CELL dubious_ownership").map(|at| &line[at..])) {
            println!("{line}");
        }
        assert!(out.status.success(), "the child process failed:\n{}", crate::graphemes::tail(&told, 4000));
        assert!(told.contains("1 passed; 0 failed"), "the child ran no test of this name, so it checked nothing:\n{}", crate::graphemes::head(&told, 3000));
    }

    // ---- a hook that says a great deal, and one that waits for input ---------------------------------------------------------------

    /// A hook that says five megabytes (a build's whole log) and then refuses, and one that waits for what a terminal would give it: each ends its call and is
    /// told in one line of the window, and what the call keeps of what the first said is what a call keeps and no more.
    #[test]
    fn a_hook_that_says_five_megabytes_or_waits_for_input_is_told_in_one_line_and_what_is_kept_of_it_is_bounded() {
        let Some(place) = Place::new("unhappy2-hook-loud") else { return };
        let repo = project(&place, "p");
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        stage(&repo, &paths(&["a.txt"])).unwrap();
        let before = stands(&place, &repo);
        for (what, script) in [
            ("says 5 MB and refuses", "head -c 5242880 /dev/zero | tr '\\0' 'x' >&2\necho >&2\necho 'the hook says no' >&2\nexit 1"),
            ("waits for input and refuses", "cat > /dev/null\necho 'read to the end of its input' >&2\nexit 1"),
        ] {
            hook(&place, "pre-commit", script);
            let began = Instant::now();
            let error = commit(&repo, "change a", false).unwrap_err();
            let took = began.elapsed();
            let words = said_right(&error);
            cell("hook_loud_or_waiting", what, &format!("{} bytes kept, {} chars of words, in {took:?}: {words}", error.output().map_or(0, str::len), words.chars().count()));
            assert!(matches!(error, Error::Hook { .. }), "{what}: {error:?}");
            assert!(error.output().is_some_and(|output| output.len() <= MOST + 1024), "{what}: what is kept is bounded");
            assert!(took < crate::testkit::slack_for(Duration::from_secs(100)), "{what}: it took {took:?}");
            assert_eq!(stands(&place, &repo), before, "{what}: a refused commit leaves the folder and the index as they were");
        }
    }

    // ---- line ends that git turns, and says it will --------------------------------------------------------------------------------

    /// A file that has both kinds of line end, in a project with `core.autocrlf=true`: git says that it will turn them, and the person's `core.safecrlf` says
    /// what it does about that: `warn` goes on (a warning is not a failure), and `true` may refuse the file, which is told in words and leaves the folder and
    /// the index as they were.
    #[test]
    fn a_file_with_both_kinds_of_line_end_is_staged_where_safecrlf_warns_and_is_told_in_words_where_it_refuses() {
        let Some(place) = Place::new("unhappy2-safecrlf") else { return };
        let repo = place.repo("p");
        place.git(&repo, &["config", "core.autocrlf", "true"]);
        place.git(&repo, &["config", "core.safecrlf", "warn"]);
        fs::write(repo.join("mixed.txt"), "one\r\ntwo\nthree\r\n").unwrap();
        place.save(&repo, "first");
        fs::write(repo.join("mixed.txt"), "one\r\nTWO\nthree\r\n").unwrap();
        let found = hunks(&repo, "mixed.txt", Scope::Unstaged).expect("a diff with a warning is a diff");
        cell("safecrlf_warn", "hunks", &format!("{} hunks", found.len()));
        stage(&repo, &paths(&["mixed.txt"])).expect("a warning of git is not a failure of the call");
        let oid = commit(&repo, "two", false).expect("nor is it a failure of the commit");
        cell("safecrlf_warn", "stage and commit", &oid);

        place.git(&repo, &["config", "core.safecrlf", "true"]);
        fs::write(repo.join("mixed.txt"), "one\r\nTWO again\nthree\r\n").unwrap();
        let before = stands(&place, &repo);
        let files_before = fs::read(repo.join("mixed.txt")).unwrap();
        for (call, found) in [
            ("stage", stage(&repo, &paths(&["mixed.txt"]))),
            ("commit_paths", commit_paths(&repo, "three", &paths(&["mixed.txt"])).map(|_| ())),
        ] {
            match found {
                Ok(()) => cell("safecrlf_true", call, "done"),
                Err(error) => {
                    cell("safecrlf_true", call, &said_right(&error));
                    assert_eq!(stands(&place, &repo), before, "{call}: a refused call leaves the folder and the index as they were");
                    assert_eq!(fs::read(repo.join("mixed.txt")).unwrap(), files_before, "{call}: and the file");
                }
            }
        }
    }

    // ---- a path past 260, and a checkpoint --------------------------------------------------------------------------------------------

    /// A checkpoint of a project that has a file whose path is past 260, where git is not told that it may take such paths (a Windows that was not set up
    /// for them): what the call says, and that the person's file is there. Then with `core.longpaths` on: the file is kept, and the undo of a turn that deleted it
    /// puts it back.
    #[test]
    fn a_checkpoint_of_a_project_with_a_path_past_260_is_made_or_refused_in_words_and_the_undo_puts_the_file_back_where_git_takes_it() {
        let Some(place) = Place::new("unhappy2-long-checkpoint") else { return };
        let repo = project(&place, "p");
        let deep = format!("d1/d2/d3/{}.txt", "x".repeat(200));
        place.write(&repo, &deep, "long, the person's\n");
        let first = checkpoint::snapshot(&repo, "audit", "1-start");
        let said = match &first {
            Ok(made) => format!("made, left out {:?}, notes {:?}", made.left_out, made.notes),
            Err(error) => {
                let words = error.to_string();
                format!("REFUSED: {words} [one line: {}, no raw fatal: {}, {} chars]", !words.contains('\n'), !words.contains("fatal:"), words.chars().count())
            }
        };
        cell("path_longer_than_260", "checkpoint, git has no long paths", &said);
        assert!(repo.join(&deep).is_file(), "the person's file is there");

        place.git(&repo, &["config", "core.longpaths", "true"]);
        let start = checkpoint::snapshot(&repo, "audit", "2-start").expect("with long paths on, the checkpoint is made");
        cell("path_longer_than_260", "checkpoint, git has long paths", &format!("left out {:?}, notes {:?}", start.left_out, start.notes));
        fs::remove_file(repo.join(&deep)).unwrap();
        let end = checkpoint::snapshot(&repo, "audit", "2-end").unwrap();
        let report = checkpoint::undo(&repo, &start, &end, &[]).unwrap();
        cell("path_longer_than_260", "undo of a turn that deleted it", &format!("restored {:?}, skipped {:?}", report.restored.len(), report.skipped));
        assert_eq!(fs::read_to_string(repo.join(&deep)).unwrap(), "long, the person's\n", "the file is put back, whole: {report:?}");
    }

    // ---- a folder with a space and Cyrillic in its name -----------------------------------------------------------------------------

    /// A company laptop has a space and Cyrillic in the folder of the project (`C:\Users\Иван Петров\Проекты\Мой проект`), and the person writes the message of a
    /// commit in Russian: the window's calls, a checkpoint and its undo, and a task that is made beside the project and archived, all by real git in that folder.
    #[test]
    fn a_project_in_a_folder_with_a_space_and_cyrillic_is_worked_on_by_the_window_a_checkpoint_and_a_task() {
        let Some(place) = Place::new("unhappy2-cyrillic") else { return };
        let repo = project(&place, "Проекты и ещё/Мой проект");
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        place.write(&repo, "новый файл.txt", "новый\n");
        let found = status(&repo).unwrap();
        assert!(found.files.iter().any(|file| file.path == "новый файл.txt" && file.untracked), "{found:?}");
        stage(&repo, &paths(&["a.txt", "новый файл.txt"])).unwrap();
        let oid = commit(&repo, "по-русски: изменил a.txt\n\nи добавил новый файл", false).unwrap();
        let subject = place.git(&repo, &["log", "-1", "--format=%s", &oid]);
        cell("cyrillic_project", "commit", &subject);
        assert_eq!(subject, "по-русски: изменил a.txt", "a message in Russian reaches git as it was written");
        assert_eq!(log(&repo, 3).unwrap()[0].subject, "по-русски: изменил a.txt", "and comes back as it was");

        let start = checkpoint::snapshot(&repo, "audit", "1-start").unwrap();
        place.write(&repo, "агент.txt", "агент\n");
        let end = checkpoint::snapshot(&repo, "audit", "1-end").unwrap();
        let report = checkpoint::undo(&repo, &start, &end, &[]).unwrap();
        cell("cyrillic_project", "checkpoint undo", &format!("deleted {:?}", report.deleted));
        assert!(!repo.join("агент.txt").exists(), "what the agent made is taken away: {report:?}");

        let project_of = worktree::look(&repo).unwrap();
        let plan = worktree::plan(&project_of, "fix-login", None, &worktree::Options::default()).unwrap();
        cell("cyrillic_project", "task: where", &plan.path.display().to_string());
        let made = worktree::make_files(&plan).unwrap();
        assert!(made.path.join(".git").exists(), "the task is a worktree: {made:?}");
        assert_eq!(status(&made.path).unwrap().branch.name.as_deref(), Some(plan.branch.as_str()));
        let listed = worktree::list(&repo).unwrap();
        assert_eq!(listed.len(), 2, "the project and its task");
        let archived = worktree::archive(&repo, &made.path, worktree::Mode::Remove).unwrap();
        cell("cyrillic_project", "task: archive", &format!("{archived:?}"));
        assert!(archived.removed && !made.path.exists(), "{archived:?}");
    }

    // ---- a task whose .git file says its folder in the long spelling -------------------------------------------------------------------

    /// A task's folder has a `.git` that is a file, and git wrote in it where its own folder for the task is (a drive letter, slashes). A program that was given
    /// a path of the long spelling writes `\\?\C:\...` there: the same folder, and what git itself says of it is what the window says of it.
    #[test]
    fn a_task_whose_dot_git_file_names_its_folder_in_the_long_spelling_is_looked_at_as_git_looks_at_it() {
        let Some(place) = Place::new("unhappy2-gitdir-long") else { return };
        let repo = project(&place, "p");
        let task = place.dir.join("task");
        place.git(&repo, &["worktree", "add", "-q", "-b", "task", &task.display().to_string()]);
        let text = fs::read_to_string(task.join(".git")).unwrap();
        cell("dot_git_file", "as git wrote it", text.trim());
        let admin = text.trim().strip_prefix("gitdir:").unwrap().trim().replace('/', "\\");
        fs::write(task.join(".git"), format!("gitdir: \\\\?\\{admin}\n")).unwrap();

        let by_git = place.raw(&task, &["rev-parse", "--abbrev-ref", "HEAD"]);
        let git_says = String::from_utf8_lossy(if by_git.status.success() { &by_git.stdout } else { &by_git.stderr }).trim().to_string();
        cell("dot_git_file", "git itself, in the long spelling", &git_says);
        let found = status(&task);
        cell("dot_git_file", "status", &match &found {
            Ok(found) => format!("{:?}", found.branch.name),
            Err(error) => error.to_string(),
        });
        match &found {
            Ok(found) => {
                assert!(by_git.status.success(), "the window reads a folder that git refuses");
                assert_eq!(found.branch.name.as_deref(), Some("task"));
            }
            Err(error) => {
                said_right(error);
                assert!(!by_git.status.success(), "git reads the folder and the window does not: {error}");
            }
        }
        let listed = worktree::list(&task);
        cell("dot_git_file", "worktree list", &match &listed {
            Ok(entries) => format!("{} entries", entries.len()),
            Err(words) => words.clone(),
        });
    }

    // ---- an undo that meets a file that a program holds --------------------------------------------------------------------------------

    /// The undo of a turn, made while another program holds the file that the agent changed and the file that it made (they cannot be replaced or taken away
    /// while they are open): the call does not panic, says for each why it was left, and what was held is there whole, as the agent left it or as it was.
    #[test]
    fn an_undo_that_meets_a_file_that_another_program_holds_leaves_it_whole_and_says_so() {
        let Some(place) = Place::new("unhappy2-undo-while-held") else { return };
        let repo = project(&place, "p");
        let start = checkpoint::snapshot(&repo, "audit", "1-start").unwrap();
        place.write(&repo, "a.txt", "one\nthe agent's\nthree\n");
        place.write(&repo, "agent.txt", "the agent's file\n");
        let end = checkpoint::snapshot(&repo, "audit", "1-end").unwrap();
        let held = (hold(&repo.join("a.txt")), hold(&repo.join("agent.txt")));
        let report = checkpoint::undo(&repo, &start, &end, &[]).unwrap();
        cell("file_held_open", "undo while they are held", &format!("restored {:?}, deleted {:?}, skipped {:?}", report.restored, report.deleted, report.skipped));
        drop(held);
        let now = fs::read_to_string(repo.join("a.txt")).unwrap();
        assert!(now == "one\nthe agent's\nthree\n" || now == "one\ntwo\nthree\n", "whole, as it was or as the agent left it: {now:?}");
        let said_for = |path: &str| report.skipped.iter().any(|one| one.path == path) || report.restored.iter().any(|one| one == path) || report.deleted.iter().any(|one| one == path);
        assert!(said_for("a.txt") && said_for("agent.txt"), "each of them is told: {report:?}");
        let left: Vec<String> = fs::read_dir(&repo).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with(".cursio-undo")).collect();
        assert!(left.is_empty(), "no half-written file is left: {left:?}");
    }

    // ---- a junction in the project ----------------------------------------------------------------------------------------------------

    /// A folder outside the project, with a file in it, and a junction to it inside the project (`mklink /J`, which asks for no right: what a package manager
    /// makes, or a person who shares a folder). Git for Windows reads through a junction as through a folder.
    fn project_with_a_junction(place: &Place) -> (PathBuf, PathBuf) {
        let repo = project(place, "p");
        let outside = place.dir.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("shared.txt"), "shared\n").unwrap();
        crate::os_fs::link_folder(&outside, &repo.join("link")).expect("a junction needs no right");
        (repo, outside)
    }

    /// Once the files behind a junction are in the index (a Stage all does it, as it does for every file that git lists), they are files of the project to
    /// git, and `checkout` puts one back and `clean` deletes one where it really is: outside the project, where what the person wrote since, or the file
    /// that is in no commit, is lost. A discard never reaches a file that is not in the project's own folder.
    #[test]
    fn a_file_behind_a_junction_is_not_put_back_or_deleted_where_it_is_by_a_discard_of_the_project() {
        let Some(place) = Place::new("unhappy2-junction-discard") else { return };
        let (repo, outside) = project_with_a_junction(&place);
        stage_all(&repo).unwrap();
        let known: Vec<String> = say(&place, &repo, &["ls-files", "-z"]).split('\0').filter(|name| name.starts_with("link")).map(str::to_owned).collect();
        cell("junction_to_outside", "stage_all", &format!("the index has {known:?}"));
        fs::write(repo.join("link").join("shared.txt"), "shared, and what the person wrote since\n").unwrap();
        fs::write(repo.join("link").join("new.txt"), "new, and in no commit\n").unwrap();
        let listed: Vec<String> = status(&repo).unwrap().files.iter().map(|file| file.path.clone()).collect();
        cell("junction_to_outside", "status", &format!("{listed:?}"));
        let before = stands(&place, &repo);
        for path in ["link/shared.txt", "link/new.txt"] {
            let result = discard(&repo, &paths(&[path]), true);
            cell("junction_to_outside", &format!("discard {path}"), &match &result {
                Ok(()) => "thrown away".to_string(),
                Err(error) => said_right(error),
            });
        }
        assert_eq!(fs::read_to_string(outside.join("shared.txt")).unwrap(), "shared, and what the person wrote since\n", "a file outside the project is not put back by it");
        assert_eq!(fs::read_to_string(outside.join("new.txt")).unwrap(), "new, and in no commit\n", "a file outside the project is not deleted by it");
        assert_eq!(stands(&place, &repo), before, "and nothing of the project changed");
    }

    /// A junction that is the whole of what is thrown away (it is untracked, and git lists it as a folder) is taken away as the link, and what it leads to stays.
    #[test]
    fn a_junction_that_is_discarded_is_taken_away_and_what_it_leads_to_is_kept() {
        let Some(place) = Place::new("unhappy2-junction-itself") else { return };
        let (repo, outside) = project_with_a_junction(&place);
        let listed: Vec<String> = status(&repo).unwrap().files.iter().map(|file| file.path.clone()).collect();
        cell("junction_to_outside", "status of an untracked junction", &format!("{listed:?}"));
        let result = discard(&repo, &paths(&["link/"]), true);
        cell("junction_to_outside", "discard link/", &match &result {
            Ok(()) => "done".to_string(),
            Err(error) => said_right(error),
        });
        assert_eq!(fs::read_to_string(outside.join("shared.txt")).unwrap(), "shared\n", "what a junction leads to is not the project's to delete");
    }

    /// The undo of a turn in which the agent wrote behind a junction: git reads through it, but a snapshot leaves out what git lists behind one (`checkpoint::junction_tests`), so the
    /// checkpoints have none of those files, and what is behind a link may be anywhere: the undo writes and deletes nothing there, and has nothing of it to tell as left (it did tell it while a
    /// snapshot still held those files).
    #[test]
    fn the_undo_of_a_turn_that_wrote_behind_a_junction_leaves_what_is_behind_it_and_has_no_record_of_it() {
        let Some(place) = Place::new("unhappy2-junction-undo") else { return };
        let (repo, outside) = project_with_a_junction(&place);
        let start = checkpoint::snapshot(&repo, "audit", "1-start").unwrap();
        fs::write(repo.join("link").join("shared.txt"), "shared, as the agent left it\n").unwrap();
        fs::write(repo.join("link").join("agent.txt"), "the agent's\n").unwrap();
        place.write(&repo, "inside.txt", "the agent's, inside\n");
        let end = checkpoint::snapshot(&repo, "audit", "1-end").unwrap();
        let report = checkpoint::undo(&repo, &start, &end, &[]).unwrap();
        cell("junction_to_outside", "checkpoint undo", &format!("restored {:?}, deleted {:?}, skipped {:?}", report.restored, report.deleted, report.skipped));
        assert!(!repo.join("inside.txt").exists(), "what is inside the project is undone: {report:?}");
        assert_eq!(fs::read_to_string(outside.join("shared.txt")).unwrap(), "shared, as the agent left it\n", "what is behind a link is not written: {report:?}");
        assert!(outside.join("agent.txt").is_file(), "what is behind a link is not deleted: {report:?}");
        for path in ["link/shared.txt", "link/agent.txt"] {
            assert!(report.skipped.iter().all(|one| one.path != path), "{path} is in no checkpoint, so it is not told as left: {report:?}");
        }
    }

    /// A task that has a junction in its folder (a package manager's, to a store that other projects use): the archive that git makes leaves the store as it
    /// is, whatever it does with the link, and what the window is told is what is so.
    #[test]
    fn a_task_with_a_junction_in_its_folder_is_archived_and_what_the_junction_leads_to_is_kept() {
        let Some(place) = Place::new("unhappy2-junction-archive") else { return };
        let repo = project(&place, "p");
        let store = place.dir.join("store");
        fs::create_dir_all(store.join("sub")).unwrap();
        fs::write(store.join("keep.txt"), "the store\n").unwrap();
        fs::write(store.join("sub").join("deep.txt"), "deep\n").unwrap();
        let project_of = worktree::look(&repo).unwrap();
        let plan = worktree::plan(&project_of, "with-a-store", None, &worktree::Options::default()).unwrap();
        let made = worktree::make_files(&plan).unwrap();
        crate::os_fs::link_folder(&store, &made.path.join("node_modules")).expect("a junction needs no right");
        let checked = worktree::archive(&repo, &made.path, worktree::Mode::Check).unwrap();
        cell("junction_in_task", "archive (check)", &format!("{checked:?}"));
        let archived = worktree::archive(&repo, &made.path, worktree::Mode::Force).unwrap();
        cell("junction_in_task", "archive (force)", &format!("{archived:?}; the folder is {}", if made.path.exists() { "still there" } else { "gone" }));
        assert!(store.join("keep.txt").is_file() && store.join("sub").join("deep.txt").is_file(), "what a link leads to is kept: {archived:?}");
        if archived.removed {
            let listed = worktree::list(&repo).unwrap();
            assert_eq!(listed.len(), 1, "a task that is archived is not listed: {listed:?}");
        }
    }

    // ---- a repository that is not at rest ---------------------------------------------------------------------------------------------

    /// Words that are no line of the window's: none, more than a line, git's raw `fatal:` or an `(os error N)`, a terminal's escape, or more than a line can
    /// hold. What is to be said instead is for the person who owns the words, so a call that has such words is told in the report (`HIS`) and is not a failure
    /// of its cell.
    fn words_trouble(words: &str) -> Option<&'static str> {
        if words.trim().is_empty() {
            Some("it says nothing")
        } else if words.contains(['\n', '\r']) {
            Some("more than a line")
        } else if words.contains("fatal:") || words.contains("(os error") || words.contains("\u{1b}[") {
            Some("git's own words")
        } else if words.chars().count() > 300 {
            Some("more than a line can hold")
        } else {
            None
        }
    }

    fn words(error: Error) -> String {
        error.to_string()
    }

    /// The files of a folder with what is in them, but for the git data of a project that has them: what a person would find missing or changed.
    fn files_of(folder: &Path) -> Vec<(String, Vec<u8>)> {
        fn walk(top: &Path, at: &Path, found: &mut Vec<(String, Vec<u8>)>) {
            for entry in fs::read_dir(at).into_iter().flatten().flatten() {
                let path = entry.path();
                let name = path.strip_prefix(top).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                if name == ".git" {
                    continue;
                }
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    walk(top, &path, found);
                } else {
                    found.push((name, fs::read(&path).unwrap_or_default()));
                }
            }
        }
        let mut found = Vec::new();
        walk(folder, folder, &mut found);
        found.sort();
        found
    }

    /// A copy of a folder, so that each call is asked of the state as it was made and not of what the call before it left.
    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().flatten() {
            let (source, target) = (entry.path(), to.join(entry.file_name()));
            if entry.file_type().unwrap().is_dir() {
                copy_tree(&source, &target);
            } else {
                fs::copy(&source, &target).unwrap();
            }
        }
    }

    type Call = Box<dyn Fn(&Path) -> Result<(), String>>;

    /// What a window of the person asks of a project, call by call: each answers or refuses, in a time, and a call that refuses has left the status and the
    /// index of the project as they were, its files as they were, and a lock that was not its own where it was. Each is asked of its own copy of the state.
    fn every_call_in(place: &Place, state: &str, repo: &Path) {
        let calls: Vec<(&str, Call)> = vec![
            ("status", Box::new(|root: &Path| status(root).map(|_| ()).map_err(words))),
            ("diff_in", Box::new(|root: &Path| diff_in(root, Some("a.txt"), Scope::Unstaged, 3).map(|_| ()).map_err(words))),
            ("hunks", Box::new(|root: &Path| hunks(root, "a.txt", Scope::Unstaged).map(|_| ()).map_err(words))),
            ("branches", Box::new(|root: &Path| branches(root).map(|_| ()).map_err(words))),
            ("log", Box::new(|root: &Path| log(root, 5).map(|_| ()).map_err(words))),
            ("head_oid", Box::new(|root: &Path| head_oid(root).map(|_| ()).map_err(words))),
            ("graph", Box::new(|root: &Path| graph(root, "main").map(|_| ()).map_err(words))),
            ("branch_changes", Box::new(|root: &Path| branch_changes(root).map(|_| ()).map_err(words))),
            ("probe", Box::new(|root: &Path| probe(root, "main").map(|_| ()).map_err(words))),
            ("worktree look", Box::new(|root: &Path| worktree::look(root).map(|_| ()))),
            ("checkpoint save", Box::new(|root: &Path| checkpoint::snapshot(root, "audit", "1-start").map(|_| ()).map_err(|error| error.to_string()))),
            ("stage", Box::new(|root: &Path| stage(root, &paths(&["a.txt"])).map_err(words))),
            ("unstage", Box::new(|root: &Path| unstage(root, &paths(&["a.txt"])).map_err(words))),
            ("stage_all", Box::new(|root: &Path| stage_all(root).map_err(words))),
            ("commit_paths", Box::new(|root: &Path| commit_paths(root, "a message", &paths(&["a.txt"])).map(|_| ()).map_err(words))),
            ("commit", Box::new(|root: &Path| commit(root, "a message", false).map(|_| ()).map_err(words))),
            ("create_branch", Box::new(|root: &Path| create_branch(root, "fresh").map_err(words))),
            ("switch", Box::new(|root: &Path| switch(root, "other").map_err(words))),
            ("discard", Box::new(|root: &Path| discard(root, &paths(&["a.txt"]), true).map_err(words))),
            ("undo_last_commit", Box::new(|root: &Path| undo_last_commit(root).map(|_| ()).map_err(words))),
            ("push", Box::new(|root: &Path| push(root, true).map(|_| ()).map_err(words))),
            ("pull_ff_only", Box::new(|root: &Path| pull_ff_only(root).map(|_| ()).map_err(words))),
        ];
        let began = Instant::now();
        let answered = calls.iter().filter(|(call, ask)| ask_of_a_copy(place, state, call, repo, ask)).count();
        cell(state, "all of them", &format!("{answered} answered, {} refused, in {:.1?}", calls.len() - answered, began.elapsed()));
    }

    /// One call, asked of its own copy of a state: it answers or refuses, in a time. A refusal has left the status and the index, the files, and a lock that
    /// was not its own as they were. Says whether it answered.
    fn ask_of_a_copy(place: &Place, state: &str, call: &str, repo: &Path, ask: &dyn Fn(&Path) -> Result<(), String>) -> bool {
        let copy = place.dir.join(format!("{state}-{call}")).join(repo.file_name().unwrap());
        copy_tree(repo, &copy);
        let (stood, files, locks) = (stands(place, &copy), files_of(&copy), lock_files_in(&copy));
        let told = Instant::now();
        let found = ask(&copy);
        let took = told.elapsed();
        match &found {
            Ok(()) => cell(state, call, &format!("answered in {took:.1?}")),
            Err(said) => {
                let trouble = words_trouble(said).map(|why| format!(" [HIS: {why}]")).unwrap_or_default();
                // `commit_paths` puts its paths in the index before it commits them, and a commit that is refused leaves them there: what to do about that is
                // his (the first pass of this audit, `For him`), so what it leaves staged is told in the line and is no failure of the cell.
                let staged_first = call.starts_with("commit_paths") && stands(place, &copy) != stood;
                cell(state, call, &format!("refused in {took:.1?}: {said}{trouble}{}", if staged_first { " [it staged its path first: his]" } else { "" }));
                if !call.starts_with("commit_paths") {
                    assert_eq!(stands(place, &copy), stood, "{state} x {call}: it said no ({said}) and the status or the index is not as it was");
                }
                assert_eq!(files_of(&copy), files, "{state} x {call}: it said no ({said}) and the files are not as they were");
            }
        }
        let after = lock_files_in(&copy);
        for lock in &locks {
            assert!(after.contains(lock), "{state} x {call}: a lock that is not the call's own was taken away: {lock}");
        }
        assert!(took < crate::testkit::slack_for(Duration::from_secs(70)), "{state} x {call}: it took {took:?}");
        found.is_ok()
    }

    /// `main` (checked out) and `other`, each of which has changed the second line of `a.txt` in its own way.
    fn forked(place: &Place) -> (PathBuf, String) {
        let repo = project(place, "p");
        place.git(&repo, &["switch", "-q", "-c", "other"]);
        place.write(&repo, "a.txt", "one\nother\nthree\n");
        let other = place.save(&repo, "other changes the second line");
        place.git(&repo, &["switch", "-q", "main"]);
        place.write(&repo, "a.txt", "one\nmain\nthree\n");
        place.save(&repo, "main changes the second line");
        (repo, other)
    }

    /// A project that has a second branch, `other`, and a change of `a.txt` that is not yet staged.
    fn changed_project(place: &Place) -> PathBuf {
        let repo = project(place, "p");
        place.git(&repo, &["branch", "other"]);
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        repo
    }

    #[test]
    fn every_call_is_answered_in_a_merge_that_waits_for_its_conflicts() {
        let Some(place) = Place::new("unhappy2-state-merge") else { return };
        let (repo, _) = forked(&place);
        place.raw(&repo, &["merge", "-q", "other"]);
        assert!(repo.join(".git/MERGE_HEAD").exists(), "the merge waits");
        let before = fs::read(repo.join("a.txt")).unwrap();
        assert!(discard(&repo, &paths(&["a.txt"]), true).is_err(), "a file in conflict is not thrown away");
        assert_eq!(fs::read(repo.join("a.txt")).unwrap(), before);
        every_call_in(&place, "merge_conflict", &repo);
    }

    #[test]
    fn every_call_is_answered_in_a_rebase_that_stopped_for_its_conflicts() {
        let Some(place) = Place::new("unhappy2-state-rebase") else { return };
        let (repo, _) = forked(&place);
        place.git(&repo, &["switch", "-q", "other"]);
        place.raw(&repo, &["rebase", "main"]);
        assert!(repo.join(".git/rebase-merge").exists() || repo.join(".git/rebase-apply").exists(), "the rebase stopped");
        every_call_in(&place, "rebase_conflict", &repo);
    }

    #[test]
    fn every_call_is_answered_in_a_cherry_pick_that_waits_for_its_conflicts() {
        let Some(place) = Place::new("unhappy2-state-pick") else { return };
        let (repo, other) = forked(&place);
        place.raw(&repo, &["cherry-pick", &other]);
        assert!(repo.join(".git/CHERRY_PICK_HEAD").exists(), "the cherry-pick waits");
        every_call_in(&place, "cherry_pick_conflict", &repo);
    }

    #[test]
    fn every_call_is_answered_in_a_revert_that_waits_for_its_conflicts() {
        let Some(place) = Place::new("unhappy2-state-revert") else { return };
        let (repo, _) = forked(&place);
        place.write(&repo, "a.txt", "one\nmain again\nthree\n");
        place.save(&repo, "main changes it again");
        place.raw(&repo, &["revert", "--no-edit", "HEAD~1"]);
        assert!(repo.join(".git/REVERT_HEAD").exists(), "the revert waits");
        every_call_in(&place, "revert_conflict", &repo);
    }

    #[test]
    fn every_call_is_answered_in_a_bisect_that_is_going_on() {
        let Some(place) = Place::new("unhappy2-state-bisect") else { return };
        let repo = project(&place, "p");
        place.git(&repo, &["branch", "other"]);
        let first = head_oid(&repo).unwrap();
        for text in ["second", "third", "fourth", "fifth"] {
            place.write(&repo, "a.txt", &format!("one\n{text}\nthree\n"));
            place.save(&repo, text);
        }
        place.git(&repo, &["bisect", "start"]);
        place.git(&repo, &["bisect", "bad"]);
        place.git(&repo, &["bisect", "good", &first]);
        assert!(repo.join(".git/BISECT_LOG").exists(), "the bisect goes on");
        every_call_in(&place, "bisect", &repo);
    }

    #[test]
    fn every_call_is_answered_where_head_is_on_a_commit_and_no_branch() {
        let Some(place) = Place::new("unhappy2-state-detached") else { return };
        let repo = changed_project(&place);
        place.git(&repo, &["switch", "-q", "--detach", "HEAD"]);
        every_call_in(&place, "detached_head", &repo);
    }

    #[test]
    fn every_call_is_answered_in_a_repository_that_has_no_commit() {
        let Some(place) = Place::new("unhappy2-state-unborn") else { return };
        let repo = place.repo("p");
        place.write(&repo, "a.txt", "one\ntwo\nthree\n");
        every_call_in(&place, "unborn", &repo);
    }

    #[test]
    fn every_call_is_answered_where_a_lock_of_the_index_is_left() {
        let Some(place) = Place::new("unhappy2-state-index-lock") else { return };
        let repo = changed_project(&place);
        fs::write(repo.join(".git/index.lock"), "").unwrap();
        every_call_in(&place, "index_lock", &repo);
    }

    #[test]
    fn every_call_is_answered_where_a_lock_of_head_is_left() {
        let Some(place) = Place::new("unhappy2-state-head-lock") else { return };
        let repo = changed_project(&place);
        fs::write(repo.join(".git/HEAD.lock"), "").unwrap();
        every_call_in(&place, "head_lock", &repo);
    }

    #[test]
    fn every_call_is_answered_where_a_lock_of_the_branch_is_left() {
        let Some(place) = Place::new("unhappy2-state-branch-lock") else { return };
        let repo = changed_project(&place);
        fs::write(repo.join(".git/refs/heads/main.lock"), "").unwrap();
        every_call_in(&place, "branch_lock", &repo);
    }

    #[test]
    fn every_call_is_answered_in_a_clone_that_has_only_the_last_commit() {
        let Some(place) = Place::new("unhappy2-state-shallow") else { return };
        let origin = project(&place, "origin");
        for text in ["second", "third"] {
            place.write(&origin, "a.txt", &format!("one\n{text}\nthree\n"));
            place.save(&origin, text);
        }
        let url = format!("file:///{}", origin.display().to_string().replace('\\', "/"));
        place.git(&place.dir, &["clone", "-q", "--depth", "1", &url, "shallow"]);
        let repo = place.dir.join("shallow");
        assert!(repo.join(".git/shallow").exists(), "the clone is shallow");
        place.git(&repo, &["branch", "other"]);
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        every_call_in(&place, "shallow_clone", &repo);
    }

    #[test]
    fn every_call_is_answered_in_a_task_whose_project_is_gone() {
        let Some(place) = Place::new("unhappy2-state-no-main") else { return };
        let repo = project(&place, "p");
        let task = place.dir.join("task");
        place.git(&repo, &["worktree", "add", "-q", "-b", "task", &task.display().to_string()]);
        fs::remove_dir_all(&repo).unwrap();
        every_call_in(&place, "main_repository_gone", &task);
    }

    #[test]
    fn every_call_is_answered_in_a_bare_repository_and_in_the_folder_of_git() {
        let Some(place) = Place::new("unhappy2-state-bare") else { return };
        let repo = project(&place, "p");
        place.git(&place.dir, &["clone", "-q", "--bare", &repo.display().to_string(), "bare.git"]);
        every_call_in(&place, "bare", &place.dir.join("bare.git"));
        every_call_in(&place, "inside_the_git_folder", &repo.join(".git"));
    }

    /// Two names that differ only by case, as a colleague on a system that tells the cases apart commits them: here the second name is the first file.
    #[test]
    fn every_call_is_answered_where_two_names_that_differ_only_by_case_are_one_file() {
        let Some(place) = Place::new("unhappy2-state-case-pair") else { return };
        let repo = project(&place, "p");
        let blob = place.git(&repo, &["rev-parse", "HEAD:dir/b.txt"]);
        place.git(&repo, &["update-index", "--add", "--cacheinfo", &format!("100644,{blob},A.TXT")]);
        place.git(&repo, &["commit", "-q", "-m", "a name in another case"]);
        place.git(&repo, &["branch", "other"]);
        let said = say(&place, &repo, &["status", "--porcelain=v2", "-z"]);
        cell("case_pair", "git's own status", &format!("{said:?}"));
        every_call_in(&place, "case_pair", &repo);
        let by_the_other_name: [(&str, Call); 4] = [
            ("diff_in A.TXT", Box::new(|root: &Path| diff_in(root, Some("A.TXT"), Scope::Unstaged, 3).map(|_| ()).map_err(words))),
            ("stage A.TXT", Box::new(|root: &Path| stage(root, &paths(&["A.TXT"])).map_err(words))),
            ("discard A.TXT", Box::new(|root: &Path| discard(root, &paths(&["A.TXT"]), true).map_err(words))),
            ("commit_paths A.TXT", Box::new(|root: &Path| commit_paths(root, "a message", &paths(&["A.TXT"])).map(|_| ()).map_err(words))),
        ];
        for (call, ask) in &by_the_other_name {
            ask_of_a_copy(&place, "case_pair", call, &repo, ask);
        }
    }

    /// A remote of the person's that is not as a Unix test has it: a path with a drive letter that is not there, a bare repository with no branch yet, one whose
    /// own hook refuses what is sent, and one that has moved on. A push or a pull that cannot be done says why, in a line, and leaves the project as it was.
    #[test]
    fn a_push_and_a_pull_that_cannot_be_done_say_why_for_each_remote_that_goes_wrong() {
        let Some(place) = Place::new("unhappy2-remotes") else { return };
        // A project with two commits, whose `origin` is `remote`.
        let work = |name: &str, remote: &Path| -> PathBuf {
            let repo = project(&place, name);
            place.git(&repo, &["remote", "add", "origin", &remote.display().to_string()]);
            // A pull goes where the branch follows: this is a project as a person leaves it who has published its branch once.
            place.git(&repo, &["config", "branch.main.remote", "origin"]);
            place.git(&repo, &["config", "branch.main.merge", "refs/heads/main"]);
            place.write(&repo, "a.txt", "one\ntwo\nthree\nfour\n");
            place.save(&repo, "second");
            repo
        };
        let mut states: Vec<(&str, PathBuf)> = vec![("remote_not_there", work("w1", &place.dir.join("not-there.git")))];
        states.push(("remote_without_branches", work("w2", &place.bare("empty.git"))));
        // The hooks of the test's own config are for every repository, a bare one's too: this one names its own folder.
        let refusing = place.bare("refusing.git");
        let folder = refusing.join("hooks");
        fs::create_dir_all(&folder).unwrap();
        place.git(&refusing, &["config", "core.hooksPath", &folder.display().to_string()]);
        fs::write(folder.join("pre-receive"), "#!/bin/sh\necho 'no pushes from here' >&2\nexit 1\n").unwrap();
        states.push(("remote_refuses", work("w3", &refusing)));
        let moved = place.bare("moved.git");
        let mine = work("w4", &moved);
        place.git(&mine, &["push", "-q", "-u", "origin", "main"]);
        let theirs = place.clone_of(&moved, "w4-theirs");
        place.write(&theirs, "a.txt", "one\ntwo\nthree\nfive\n");
        place.save(&theirs, "someone else's");
        place.git(&theirs, &["push", "-q", "origin", "main"]);
        place.write(&mine, "a.txt", "one\ntwo\nthree\nsix\n");
        place.save(&mine, "mine");
        states.push(("remote_moved_on", mine));
        // The pull is asked first: a push that is taken changes what the remote has.
        for (state, repo) in &states {
            ask_of_a_copy(&place, state, "pull_ff_only", repo, &|root| pull_ff_only(root).map(|_| ()).map_err(words));
            ask_of_a_copy(&place, state, "push", repo, &|root| push(root, true).map(|_| ()).map_err(words));
        }
    }

    /// A task that has a file in it which a program holds open (an editor, a dev server, a scanner), and what `Force` is asked of it.
    fn task_with_a_file_held(place: &Place) -> (PathBuf, worktree::Made, fs::File) {
        let repo = project(place, "p");
        let plan = worktree::plan(&worktree::look(&repo).unwrap(), "with-an-editor", None, &worktree::Options::default()).unwrap();
        let made = worktree::make_files(&plan).unwrap();
        fs::write(made.path.join("notes.txt"), "work that is not committed\n").unwrap();
        let held = hold(&made.path.join("notes.txt"));
        (repo, made, held)
    }

    /// An archive that git cannot finish, because a program holds a file of the task, says that it did not, in words, and what the program holds is whole.
    #[test]
    fn a_task_that_has_a_file_held_open_is_kept_with_words_and_the_file_is_whole() {
        let Some(place) = Place::new("unhappy2-archive-held") else { return };
        let (repo, made, held) = task_with_a_file_held(&place);
        let first = worktree::archive(&repo, &made.path, worktree::Mode::Force);
        cell("task_with_a_file_held", "archive (force)", &format!("{first:?}; the folder is {}", if made.path.exists() { "still there" } else { "gone" }));
        match &first {
            Ok(done) if done.removed => assert!(!made.path.exists(), "it says the folder is gone: {done:?}"),
            Ok(done) => assert!(done.kept.is_some(), "it kept the task and does not say why: {done:?}"),
            Err(said) => assert!(!said.contains("fatal:") && !said.contains("(os error"), "in words: {said}"),
        }
        let listed = worktree::list(&repo).unwrap();
        cell("task_with_a_file_held", "list after", &format!("{} entries: {:?}", listed.len(), listed.iter().map(|entry| entry.path.display().to_string()).collect::<Vec<_>>()));
        drop(held);
        assert_eq!(fs::read_to_string(made.path.join("notes.txt")).unwrap(), "work that is not committed\n", "what the program held is whole");
    }

    /// What the person does next, when the program has let go: the task is archived by the same call. Git takes its registration away before it has deleted
    /// the folder, so a folder that it could not delete is left with no task for Cursio to archive: the archive that stops puts back what git keeps for the task
    /// (`worktree::Registration`), and the task is the task that it was.
    #[test]
    fn a_task_whose_archive_stopped_at_a_held_file_is_archived_when_the_file_is_let_go() {
        let Some(place) = Place::new("unhappy2-archive-held-again") else { return };
        let (repo, made, held) = task_with_a_file_held(&place);
        let _ = worktree::archive(&repo, &made.path, worktree::Mode::Force);
        drop(held);
        if made.path.exists() {
            let second = worktree::archive(&repo, &made.path, worktree::Mode::Force);
            cell("task_with_a_file_held", "archive again, the file let go", &format!("{second:?}; the folder is {}", if made.path.exists() { "still there" } else { "gone" }));
            assert!(second.as_ref().is_ok_and(|done| done.removed) && !made.path.exists(), "when the file is let go the task goes: {second:?}");
        }
    }

    /// A branch named in another script: made, listed as the one that is checked out, said by the status, and left for.
    #[test]
    fn a_branch_named_in_another_script_is_made_listed_and_left_for() {
        let Some(place) = Place::new("unhappy2-branch-names") else { return };
        let repo = project(&place, "p");
        for name in ["ветка", "feature/ветка-2", "日本語", "ünï-çødé"] {
            create_branch(&repo, name).unwrap_or_else(|error| panic!("{name}: {error}"));
            let found = status(&repo).unwrap();
            assert_eq!(found.branch.name.as_deref(), Some(name), "the status says which branch it is");
            let listed = branches(&repo).unwrap();
            assert!(listed.iter().any(|one| one.name == name && one.current), "{name} is listed as the one that is checked out: {listed:?}");
            graph(&repo, name).unwrap_or_else(|error| panic!("graph of {name}: {error}"));
            probe(&repo, name).unwrap_or_else(|error| panic!("probe of {name}: {error}"));
            switch(&repo, "main").unwrap();
            switch(&repo, name).unwrap();
            assert_eq!(status(&repo).unwrap().branch.name.as_deref(), Some(name), "left for and come back to");
            switch(&repo, "main").unwrap();
            cell("branch_in_another_script", name, "made, listed, said by the status, left for and come back to");
        }
    }
}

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
        assert!(!words.contains("fatal:") && !words.contains("(os error"), "in words: {words:?}");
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
    /// that starts its own sleeper) inside that time, which is a good part of a second on this kind of machine. What the tests pin is that the call is
    /// ended for ITS time and takes the hook's sleeper with it, not that the time is eight seconds.
    const HANG: Duration = Duration::from_secs(8);

    /// A hook that starts a sleeper, says the number that Windows has for it (what the shell calls `$!` is the shell's own number, and `winpid` is the
    /// system's) and waits for it. The file that has the number is returned.
    fn hangs(place: &Place, name: &str) -> PathBuf {
        let pidfile = place.dir.join("sleeper.pid");
        let said = pidfile.display().to_string().replace('\\', "/");
        hook(place, name, &format!("sleep 600 &\ncat /proc/$!/winpid > '{said}'\nwait"));
        pidfile
    }

    /// Whether the sleeper that the hook started is gone within a few seconds of the call that ended. One that is not gone is ended, so that the test
    /// leaves nothing running.
    fn sleeper_is_gone(pidfile: &Path) -> bool {
        let said = fs::read_to_string(pidfile).expect("the hook ran and said its sleeper's number");
        let pid: crate::os_process::Pid = said.trim().parse().expect("a number");
        let began = Instant::now();
        loop {
            if !crate::os_process::is_alive(pid) {
                return true;
            }
            if began.elapsed() > Duration::from_secs(10) {
                let _ = crate::os_process::kill_hard(pid);
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn a_git_of_gitops_that_is_ended_for_its_time_takes_the_hook_that_it_started_with_it_on_windows() {
        let Some(place) = Place::new("unhappy2-hang-gitops") else { return };
        let repo = project(&place, "p");
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        let pidfile = hangs(&place, "pre-commit");
        let program = disk::git().unwrap();
        let began = Instant::now();
        let found = run(&program, &repo, &["commit", "-q", "-a", "-m", "a hook that hangs"], &[], None, HANG);
        cell("hook_hangs", "commit", &format!("{:?} in {:?}", found.as_ref().map(|ran| ran.code), began.elapsed()));
        assert!(matches!(found, Err(Trouble::Timeout)), "a commit with a hook that never ends is ended for its time, not {:?}", found.map(|ran| ran.code));
        assert!(began.elapsed() < Duration::from_secs(40), "it took {:?}", began.elapsed());
        assert!(sleeper_is_gone(&pidfile), "the hook's sleeper is still running after the call was ended");
    }

    #[test]
    fn a_git_of_the_worktrees_that_is_ended_for_its_time_takes_the_hook_that_it_started_with_it_on_windows() {
        let Some(place) = Place::new("unhappy2-hang-worktree") else { return };
        let repo = project(&place, "p");
        place.write(&repo, "a.txt", "one\nchanged\nthree\n");
        let pidfile = hangs(&place, "pre-commit");
        let began = Instant::now();
        let found = worktree::ask_within(
            &repo,
            &["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-a", "-m", "a hook that hangs"],
            HANG,
        );
        cell("hook_hangs", "worktree git", &format!("{found:?} in {:?}", began.elapsed()));
        assert!(found.as_ref().is_err_and(|words| words.contains("did not answer")), "a git whose hook never ends is ended for its time, not {found:?}");
        assert!(began.elapsed() < Duration::from_secs(40), "it took {:?}", began.elapsed());
        assert!(sleeper_is_gone(&pidfile), "the hook's sleeper is still running after the call was ended");
    }

    #[test]
    fn a_git_of_a_checkpoint_that_is_ended_for_its_time_takes_the_hook_that_it_started_with_it_on_windows() {
        let Some(place) = Place::new("unhappy2-hang-checkpoint") else { return };
        let repo = project(&place, "p");
        let pidfile = hangs(&place, "reference-transaction");
        let limits = checkpoint::Limits { timeout: HANG, ..checkpoint::Limits::default() };
        let began = Instant::now();
        let found = checkpoint::snapshot_with(&repo, "audit", "1-start", &limits);
        cell("hook_hangs", "checkpoint", &format!("{:?} in {:?}", found.as_ref().map(|_| ()).map_err(|error| error.to_string()), began.elapsed()));
        assert!(found.as_ref().is_err_and(|error| error.to_string().contains("did not answer")), "a checkpoint whose hook never ends is ended for its time, not {found:?}");
        assert!(began.elapsed() < Duration::from_secs(60), "it took {:?}", began.elapsed());
        assert!(sleeper_is_gone(&pidfile), "the hook's sleeper is still running after the call was ended");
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
        let before = stands(&place, &repo);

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
        let _ = before;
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

        let began = Instant::now();
        let found = probe(&repo, "main").unwrap();
        let took = began.elapsed();
        cell("probe_on_windows", "probe", &format!("{} in {took:?} (a card waits {:?})", found.line(), probe::DEADLINE));
        match found {
            Probe::Conflicts { files, hunks, .. } => assert_eq!((files.len(), hunks), (1, 1), "{files:?}"),
            other => panic!("the two branches clash: {other:?}"),
        }
    }
}

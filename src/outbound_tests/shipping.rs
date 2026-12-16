//! `t5` of the audit: what a checkpoint takes, what a push carries, and the names and the removal of a task's folder.
//!
//! Every test makes its own repositories in temporary folders (with none of the person's git config, `testkit::git::hermetic`, where it
//! sets one up) and a bare repository in another as the remote. No test reaches a network, `gh` or a real agent.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::programs::{git_in, repo, sources};
use crate::testkit::scratch::Scratch;

/// What git says to a question about a repository (its output), for what a test looks at.
fn git_out(dir: &Path, args: &[&str]) -> String {
    let git = crate::disk::git().expect("a repository was made, so git is there");
    let mut command = Command::new(git);
    crate::testkit::git::hermetic(&mut command);
    let out = command.args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A commit of what is in the folder, for the setup of a test.
fn commit_all(root: &Path, message: &str) {
    git_in(root, &["add", "-A"]);
    git_in(root, &["-c", "user.name=Cursio", "-c", "user.email=c@example.invalid", "commit", "-q", "-m", message]);
}

/// A bare repository for a remote, in a folder of its own.
fn bare(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let path = scratch.create().to_path_buf();
    git_in(&path, &["init", "-q", "--bare", "-b", "main"]);
    (scratch, path)
}

/// The refs that a repository has, one by one.
fn refs_of(dir: &Path) -> Vec<String> {
    git_out(dir, &["for-each-ref", "--format=%(refname)"]).lines().map(str::to_string).collect()
}

// ---- what a checkpoint takes -------------------------------------------------------------------------------------------

/// A checkpoint is what git would show of the folder: tracked files and untracked ones that nothing ignores. A file that a rule of the project
/// ignores and that was never tracked (`.env`, a folder of keys, `*.pem`) is never in it: so the commit that keeps a turn, which stands in the
/// project's own `.git` under `refs/cursio/checkpoints`, holds no secret that the project keeps out of git.
#[test]
fn a_checkpoint_takes_what_git_would_show_and_never_a_file_that_is_ignored() {
    let Some((_scratch, root)) = repo("t5-checkpoint", &["old-secret.txt"]) else { return };
    std::fs::write(root.join(".gitignore"), ".env\nsecrets/\n*.pem\nold-secret.txt\n").unwrap();
    std::fs::create_dir_all(root.join("secrets")).unwrap();
    for (name, text) in [(".env", "KEY=not-a-real-key\n"), ("secrets/key.txt", "not a real key\n"), ("deploy.pem", "not a real pem\n"), ("notes.txt", "plain\n")] {
        std::fs::write(root.join(name), text).unwrap();
    }
    let made = crate::checkpoint::snapshot_with(&root, "chat-outbound", "t5", &crate::checkpoint::Limits::default()).expect("a checkpoint");
    let names = git_out(&root, &["ls-tree", "-r", "--name-only", &made.commit]);
    let names: Vec<&str> = names.lines().collect();
    // `old-secret.txt` was committed and is ignored since: a tracked file is git's own, ignored or not, and is as much in the repository as in the checkpoint.
    for taken in ["a.txt", "notes.txt", ".gitignore", "old-secret.txt"] {
        assert!(names.contains(&taken), "{taken} is what git would show, so it is in the checkpoint: {names:?}");
    }
    for kept_out in [".env", "secrets/key.txt", "deploy.pem"] {
        assert!(!names.contains(&kept_out), "{kept_out} is ignored by the project, so it is never in a checkpoint: {names:?}");
    }
    // The object of an ignored file is not in the repository at all, whatever a ref names.
    let all = git_out(&root, &["rev-list", "--objects", "--all"]);
    assert!(!all.contains("key.txt") && !all.contains("deploy.pem"), "an ignored file went into the repository's objects: {all}");
}

// ---- what a push carries ---------------------------------------------------------------------------------------------

/// The branch goes, as `HEAD:refs/heads/NAME`, and nothing else with it: not the refs that Cursio keeps (`refs/cursio/checkpoints/...`, which hold
/// whatever a project does not ignore), not a tag, not another branch. So a checkpoint cannot leave with a push of Cursio's.
#[test]
fn a_push_names_the_branch_alone_and_a_checkpoint_a_tag_or_another_branch_never_goes_with_it() {
    let Some((_scratch, root)) = repo("t5-push", &[]) else { return };
    let (_remote_scratch, remote) = bare("t5-remote");
    git_in(&root, &["remote", "add", "origin", &remote.display().to_string()]);
    git_in(&root, &["tag", "v1"]);
    git_in(&root, &["branch", "other"]);
    std::fs::write(root.join("notes.txt"), "work in a turn\n").unwrap();
    crate::checkpoint::snapshot_with(&root, "chat-outbound", "t5", &crate::checkpoint::Limits::default()).expect("a checkpoint");
    assert!(refs_of(&root).iter().any(|name| name.starts_with("refs/cursio/checkpoints/")), "the checkpoint is a ref of the project: {:?}", refs_of(&root));

    let pushed = crate::gitops::push(&root, true).expect("the first push of a branch");
    assert_eq!((pushed.remote.as_str(), pushed.branch.as_str()), ("origin", "main"));
    assert_eq!(refs_of(&remote), ["refs/heads/main"], "only the branch is on the remote");

    commit_all(&root, "second");
    crate::gitops::push(&root, false).expect("the next push");
    assert_eq!(refs_of(&remote), ["refs/heads/main"]);
    assert_eq!(git_out(&remote, &["rev-parse", "refs/heads/main"]), git_out(&root, &["rev-parse", "HEAD"]), "the branch is what moved");
}

/// `cursio git push` takes two switches, and no remote, no refspec, no word at all and no other switch that could widen what is sent. A word is refused,
/// as an option that is not known is: both are a usage error (a 2) that sends nothing. MENDED to the new fact (a verb of `cursio git` that takes no word
/// refuses one now): the word used to be left unread, and `push origin main` pushed the branch that the folder is on, to where it follows, and said nothing of main.
#[test]
fn the_command_line_of_a_push_cannot_widen_what_is_sent() {
    let Some((_scratch, root)) = repo("t5-cli-push", &[]) else { return };
    let (_remote_scratch, remote) = bare("t5-cli-remote");
    git_in(&root, &["remote", "add", "origin", &remote.display().to_string()]);
    git_in(&root, &["tag", "v1"]);
    git_in(&root, &["branch", "other"]);
    let root_word = root.display().to_string();
    // `--root` comes first: after a `--` it would be a word and the command would work on the folder it runs in.
    let args = |words: &[&str]| -> Vec<String> { ["--root".to_string(), root_word.clone()].into_iter().chain(words.iter().map(|word| word.to_string())).collect() };
    for hostile in [
        vec!["push", "--mirror"],
        vec!["push", "--all"],
        vec!["push", "--tags"],
        vec!["push", "--follow-tags"],
        vec!["push", "--delete", "main"],
        vec!["push", "--force"],
        vec!["push", "-f"],
        vec!["push", "--receive-pack=sh"],
        vec!["push", "--repo=/elsewhere"],
        vec!["push", "--prune"],
        vec!["push", "--set-upstream", "--force-with-lease"],
    ] {
        let code = crate::gitops::command(&args(&hostile));
        assert_eq!(code, 2, "{hostile:?} is a usage error");
        assert!(refs_of(&remote).is_empty(), "{hostile:?} sent something: {:?}", refs_of(&remote));
    }
    // Words that are no options are refused too, and nothing is sent (MENDED to the new fact: they were left unread, and the push of the branch went through):
    // each one alone, each after the two dashes, and all of them together with the switch.
    for words in [
        vec!["push", "origin"],
        vec!["push", "+refs/*:refs/*"],
        vec!["push", "refs/cursio/checkpoints/x"],
        vec!["push", "HEAD:refs/heads/other"],
        vec!["push", "--", "origin"],
        vec!["push", "--", "--mirror"],
        vec!["push", "--set-upstream", "origin", "+refs/*:refs/*", "refs/cursio/checkpoints/x", "--", "--mirror"],
    ] {
        let code = crate::gitops::command(&args(&words));
        assert_eq!(code, 2, "{words:?} is a usage error");
        assert!(refs_of(&remote).is_empty(), "{words:?} sent something: {:?}", refs_of(&remote));
    }
    // The push of the branch itself is as it was: with no word it goes where the branch is made to follow, and nothing else goes with it.
    let code = crate::gitops::command(&args(&["push", "--set-upstream"]));
    assert_eq!(code, 0, "the push of the branch ended with {code}");
    assert_eq!(refs_of(&remote), ["refs/heads/main"]);
    // A word that names another ref does not turn the push of the branch that the folder is on into a push of that ref: it is refused, and the work stays here.
    let main_tip = git_out(&remote, &["rev-parse", "refs/heads/main"]);
    git_in(&root, &["switch", "-q", "-c", "work"]);
    std::fs::write(root.join("work.txt"), "work\n").unwrap();
    commit_all(&root, "work");
    let code = crate::gitops::command(&args(&["push", "origin", "main"]));
    assert_eq!(code, 2, "`push origin main` is a usage error: it is not a push of the branch that the folder is on, nor of main");
    assert_eq!(refs_of(&remote), ["refs/heads/main"], "the words sent nothing");
    assert_eq!(git_out(&remote, &["rev-parse", "refs/heads/main"]), main_tip, "main on the remote did not move");
    // Without the words the same branch goes under its own name, and main is still where it was.
    let code = crate::gitops::command(&args(&["push", "--set-upstream"]));
    assert_eq!(code, 0, "the push of the branch ended with {code}");
    assert_eq!(refs_of(&remote), ["refs/heads/main", "refs/heads/work"]);
    assert_eq!(git_out(&remote, &["rev-parse", "refs/heads/main"]), main_tip, "main on the remote is where it was");
}

/// The product never adds a remote, never rewrites a remote's address, and never says a push that is wider than `HEAD:refs/heads/BRANCH`: none of
/// the words is in its code, so no text of an agent can reach them. The places that say `push` at all are the ones that were read on the day of the audit.
/// A merge is the pull request's squash on GitHub and nothing else: no `git merge`, no rebase, no merge commit, no `--admin`, no `--auto`.
#[test]
fn no_product_code_adds_a_remote_or_widens_what_a_push_sends() {
    let mut found = Vec::new();
    let mut pushers = Vec::new();
    let mut mergers = Vec::new();
    for (rel, text) in sources() {
        // The tables of the shell completion (`complete.rs`) are git's own words with their descriptions, offered at a prompt and never run.
        if rel == "complete.rs" {
            continue;
        }
        for (number, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            let compact = code.replace(' ', "");
            for word in [
                "\"--mirror\"", "\"--follow-tags\"", "\"--tags\"", "\"--prune\"", "\"set-url\"", "\"remote\",\"add\"", "\"+refs/", "\":refs/", "\"--rebase\"",
                "\"--merge\"", "\"--admin\"", "\"--auto\"", "\"rebase\"", "\"cherry-pick\"",
            ] {
                // The cards of the agents name the agents' OWN flags (read to tell how much power a start line has, never run by Cursio), and
                // `git gc --auto` is what a checkpoint's own pruning asks of git, once, over the refs that it removed itself.
                let own = rel.starts_with("vendors/") || (rel == "checkpoint.rs" && compact.contains("\"gc\",\"--auto\""));
                if compact.contains(word) && !own {
                    found.push(format!("{rel}:{}: {}", number + 1, line.trim()));
                }
            }
            if compact.contains("\"push\"") && !pushers.contains(&rel) {
                pushers.push(rel.clone());
            }
            if compact.contains("\"merge\"") && !mergers.contains(&rel) {
                mergers.push(rel.clone());
                if (rel == "gitops/gh.rs" || rel == "gitops/gh/merge_line.rs") && !compact.contains("\"--squash\"") {
                    found.push(format!("{rel}:{}: a merge that is not the squash: {}", number + 1, line.trim()));
                }
            }
        }
        // The push, the task flow and the board never name the refs of the checkpoints. MENDED to the new fact (build85, r115): `gitops/branches.rs`
        // keeps the tip of a branch that it deletes under `refs/cursio/undo/` so that `restore` brings it back; those are refs of its own, never pushed
        // (it says no `push`: `pushers` below), and it names no other ref of Cursio's, so the file is let through only while every mention is `refs/cursio/undo`.
        let own_undo = rel == "gitops/branches.rs" && text.matches("refs/cursio").count() == text.matches("refs/cursio/undo").count();
        if (rel.starts_with("gitops") || rel.starts_with("worktree") || rel == "workspace/tasks.rs" || rel == "workspace/ship.rs") && text.contains("refs/cursio") && !own_undo {
            found.push(format!("{rel} names refs/cursio"));
        }
    }
    assert!(found.is_empty(), "a remote is added or a push is widened:\n{}", found.join("\n"));
    // `gitops/cli.rs` is the word `merge` of `cursio git pr merge`, which calls the one in `gh/merge_line.rs` (MENDED to the new fact: the arguments of `gh pr merge --squash`
    // are made there since the switch that leaves the agent's line out, and `gh.rs` no longer says the word); `vendors/cursor.rs` reads the parameter of an agent's tool.
    // `gitops/stash.rs` says `push` for `git stash push` (MENDED to the new fact): it puts changes aside in the repository's own `refs/stash` and sends nothing anywhere.
    mergers.sort();
    assert_eq!(mergers, ["gitops/cli.rs", "gitops/gh/merge_line.rs", "vendors/cursor.rs"], "a new place says `merge`: read it, a merge is the pull request's squash only");
    pushers.sort();
    assert_eq!(pushers, ["completions.rs", "gitops.rs", "gitops/cli.rs", "gitops/stash.rs", "mcp.rs", "workspace/ship.rs"], "a new place says `push`: read what it sends, then add it here");
}

// ---- a task's name and its removal ---------------------------------------------------------------------------------------

/// A task's name is ONE plain folder: whatever an agent gives to `cursio worktree new`, or a prompt is made into, it has no `/`, no `..`, no dash or
/// dot at its head, no dot at its end, no NUL and no character that makes text run the other way round.
#[test]
fn the_name_of_a_task_is_one_plain_folder_whatever_it_is_given() {
    for bad in [
        "", "   ", "..", "../x", "a..b", "a/b", "/etc/passwd", "a\\b", "-rf", "--force", "-", ".hidden", ".", "trail.", "x.lock", "a\0b", "a:b", "a~b", "a^b", "a?b",
        "a*b", "a[b", "a@{1}", "a$(x)", "a;b", "a`b`", "evil\u{202e}gpj.exe", "zero\u{200b}width", "tab\u{feff}bom",
    ] {
        assert!(crate::worktree::tidy_name(bad).is_err(), "{bad:?} was taken as the name of a task: {:?}", crate::worktree::tidy_name(bad));
    }
    assert_eq!(crate::worktree::tidy_name("  fix login  ").as_deref(), Ok("fix-login"));
    assert_eq!(crate::worktree::tidy_name("fix-login_2.1").as_deref(), Ok("fix-login_2.1"));
    assert!(crate::worktree::tidy_name(&"x".repeat(500)).is_err(), "a name that is too long");
}

/// A task is never put where something already stands, a link included: a link at the task's place (left by anyone) is "there already", and the
/// folder it points at is not made into a worktree.
#[cfg(unix)]
#[test]
fn a_task_is_not_made_where_a_link_or_a_folder_already_stands() {
    let Some((_scratch, root)) = repo("t5-task-place", &[]) else { return };
    let tasks = Scratch::new("t5-task-place-dir");
    let tasks_dir = tasks.create().to_path_buf();
    let elsewhere = Scratch::new("t5-task-elsewhere");
    let elsewhere_dir = elsewhere.create().to_path_buf();
    std::fs::write(elsewhere_dir.join("mine.txt"), "mine\n").unwrap();
    let project = crate::worktree::look(&root).expect("a project");
    let options = crate::worktree::Options { dir: Some(tasks_dir.clone()), cow: Some(false), ..Default::default() };
    let planned = crate::worktree::plan(&project, "linked", None, &options).expect("a plan");
    std::fs::create_dir_all(planned.path.parent().unwrap()).unwrap();
    crate::os_fs::symlink(&elsewhere_dir, &planned.path).unwrap();
    let again = crate::worktree::plan(&project, "linked", None, &options);
    assert!(again.as_ref().is_err_and(|why| why.contains("there already")), "a link at the place is refused: {again:?}");
    assert!(elsewhere_dir.join("mine.txt").exists() && !elsewhere_dir.join(".git").exists(), "the folder the link points at was not touched");
}

/// Archiving takes away ONLY the folder of a task that Cursio made in THIS repository, and through git (`git worktree remove`): the project itself,
/// a plain folder, a link to either, a task of another repository and a worktree that a person made by hand are all refused and stay as they were.
#[cfg(unix)]
#[test]
fn archiving_takes_away_only_a_task_that_cursio_made_in_this_repository_and_through_git() {
    let Some((_scratch, root)) = repo("t5-archive", &[]) else { return };
    let Some((_other_scratch, other_root)) = repo("t5-archive-other", &[]) else { return };
    let tasks = Scratch::new("t5-archive-tasks");
    let tasks_dir = tasks.create().to_path_buf();
    let options = crate::worktree::Options { dir: Some(tasks_dir.clone()), cow: Some(false), ..Default::default() };
    let make = |repo_root: &Path, name: &str| -> PathBuf {
        let project = crate::worktree::look(repo_root).expect("a project");
        let plan = crate::worktree::plan(&project, name, None, &options).expect("a plan");
        crate::worktree::create(&plan).expect("a task");
        plan.path
    };
    let mine = make(&root, "mine");
    let theirs = make(&other_root, "theirs");
    // A worktree that a person made by hand: git lists it, Cursio did not make it.
    let by_hand = tasks_dir.join("by-hand");
    git_in(&root, &["worktree", "add", "-q", "-b", "by-hand", &by_hand.display().to_string()]);

    let plain = Scratch::new("t5-archive-plain");
    let plain_dir = plain.create().to_path_buf();
    std::fs::write(plain_dir.join("precious.txt"), "precious\n").unwrap();
    let links = Scratch::new("t5-archive-links");
    let links_dir = links.create().to_path_buf();
    crate::os_fs::symlink(&root, links_dir.join("to-project")).unwrap();
    crate::os_fs::symlink(&plain_dir, links_dir.join("to-plain")).unwrap();
    crate::os_fs::symlink(&theirs, links_dir.join("to-theirs")).unwrap();

    use crate::worktree::{Mode, archive};
    for (what, path) in [
        ("the project itself", root.clone()),
        ("a link to the project", links_dir.join("to-project")),
        ("a plain folder", plain_dir.clone()),
        ("a link to a plain folder", links_dir.join("to-plain")),
        ("a task of another repository", theirs.clone()),
        ("a link to a task of another repository", links_dir.join("to-theirs")),
        ("a worktree that a person made by hand", by_hand.clone()),
        ("a folder that is not there", tasks_dir.join("nothing-here")),
    ] {
        for mode in [Mode::Remove, Mode::Force] {
            let said = archive(&root, &path, mode);
            assert!(said.as_ref().is_err() || said.as_ref().is_ok_and(|done| !done.removed), "{what} was archived with {mode:?}: {said:?}");
        }
    }
    assert!(root.join("a.txt").exists() && root.join(".git").exists(), "the project is whole");
    assert!(plain_dir.join("precious.txt").exists(), "a plain folder is whole");
    assert!(theirs.join("a.txt").exists(), "a task of another repository is whole");
    assert!(by_hand.join("a.txt").exists(), "a worktree made by hand is whole");

    // A link inside the task that leads out of it: the removal takes the link away, and never what it points at.
    crate::os_fs::symlink(&plain_dir, mine.join("escape")).unwrap();
    crate::os_fs::symlink(plain_dir.join("precious.txt"), mine.join("escape-file")).unwrap();
    let done = archive(&root, &mine, Mode::Force).expect("its own task is archived");
    assert!(done.removed && !mine.exists(), "the task is gone: {done:?}");
    assert!(plain_dir.join("precious.txt").exists(), "what a link of the task pointed at is whole");
    assert!(root.join("a.txt").exists() && tasks_dir.join("by-hand").exists() && tasks_dir.exists(), "and nothing beside it");
}

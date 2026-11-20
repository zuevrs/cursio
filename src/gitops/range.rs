//! What a branch adds to the one it goes into, as a pull request shows it: the diff from where the two parted to the branch's tip, the
//! subjects of the commits that are the branch's own, and the newest subjects of the base. A read only: the folder, the index and the refs
//! are not touched, and a name is looked at before git is given it.
//!
//! "Write it for me" (the ship sheet) is what asks: an agent that is to word a pull request is told what the pull request would hold.

use super::*;

/// The most subjects of the branch's own commits that one call gives; how many there are in all is counted apart.
const MOST_SUBJECTS: usize = 100;

/// The commits that a branch adds to its base: how many there are, and the subjects of the newest of them, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub count: usize,
    pub subjects: Vec<String>,
}

/// What a pull request into `base` is compared with. The remote's own branch where the project has it, because that is what GitHub
/// compares with, and the local branch of the same name may be behind it or ahead of it; else the branch by the name it has here, else a
/// name that already says where it is (`origin/main`). A name that is not one a branch can have, and one that no branch has, is refused
/// before git is given it. What is given back is the branch's WHOLE name (`refs/heads/dev`): a tag of the same name would be read first
/// for the short one (b439, `base_ref`).
fn against(root: &Path, base: &str) -> Result<String, Error> {
    // A refusal tells the first of the letters of the name, as the other readers do: the name may be as long as a book.
    if !branch_name(base) {
        return Err(Error::BadName { name: crate::graphemes::head(base, 200).to_string() });
    }
    for full in [format!("refs/remotes/origin/{base}"), format!("refs/heads/{base}"), format!("refs/remotes/{base}")] {
        if git(root, &["rev-parse", "--verify", "--quiet", &full], QUICK, true, None)?.ok() {
            return Ok(full);
        }
    }
    Err(Error::BadName { name: crate::graphemes::head(base, 200).to_string() })
}

/// The change that a pull request from the branch that is checked out into `base` would show: `BASE...HEAD`, from the commit where the
/// two parted to the tip, in the form `diff_all` gives. A branch that adds nothing gives nothing.
pub fn branch_diff(root: &Path, base: &str) -> Result<String, Error> {
    let range = format!("{}...HEAD", against(root, base)?);
    git_ok(root, &["diff", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", PREFIXES[0], PREFIXES[1], "--unified=3", &range, "--"], QUICK, true, None).map(|ran| ran.out())
}

/// How many commits the branch that is checked out has that `base` has not, and the subjects of the newest `n` of them. A merge of the
/// base into the branch says nothing of what the branch does, so it is not one of them.
pub fn branch_commits(root: &Path, base: &str, n: usize) -> Result<Added, Error> {
    let range = format!("{}..HEAD", against(root, base)?);
    let count = git_ok(root, &["rev-list", "--count", "--no-merges", &range, "--"], QUICK, true, None)?;
    let count = count.out().trim().parse().unwrap_or(0);
    let most = format!("-n{}", n.clamp(1, MOST_SUBJECTS));
    // `--no-show-signature`: the check of a signature that a person's `log.showSignature` would print is no subject of a commit.
    let ran = git_ok(root, &["log", &most, "--no-color", "--no-show-signature", "--no-merges", "--format=%s", &range, "--"], QUICK, true, None)?;
    Ok(Added { count, subjects: ran.out().lines().map(str::to_string).collect() })
}

/// The newest `n` subjects of `base`, newest first: how the project words what it takes in.
pub fn base_subjects(root: &Path, base: &str, n: usize) -> Result<Vec<String>, Error> {
    let tip = against(root, base)?;
    let most = format!("-n{}", n.clamp(1, MOST_SUBJECTS));
    let ran = git_ok(root, &["log", &most, "--no-color", "--no-show-signature", "--format=%s", &tip, "--"], QUICK, true, None)?;
    Ok(ran.out().lines().map(str::to_string).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn run(dir: &Path, args: &[&str]) {
        let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
        crate::testkit::git::hermetic(&mut command);
        let ran = command
            .current_dir(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    }

    /// `main` with two commits, a remote's copy of it that is one commit behind (`origin/main`), and `feature` with two commits of its own and a
    /// merge of main into it.
    fn project(name: &str) -> Scratch {
        let scratch = Scratch::new(name);
        let dir = scratch.create();
        run(dir, &["init", "-q"]);
        for (file, text, subject) in [("a.txt", "one\n", "Add a"), ("b.txt", "b\n", "Add b")] {
            std::fs::write(dir.join(file), text).unwrap();
            run(dir, &["add", file]);
            run(dir, &["commit", "-q", "-m", subject]);
        }
        // The remote has `main` as it was before "Add b".
        run(dir, &["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
        run(dir, &["checkout", "-q", "-b", "feature"]);
        std::fs::write(dir.join("c.txt"), "c\n").unwrap();
        run(dir, &["add", "c.txt"]);
        run(dir, &["commit", "-q", "-m", "Add c"]);
        std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
        run(dir, &["add", "a.txt"]);
        run(dir, &["commit", "-q", "-m", "Give a a second line"]);
        scratch
    }

    #[test]
    fn the_diff_of_a_branch_is_what_it_adds_to_the_remotes_base_and_not_to_a_local_one_that_is_ahead() {
        if crate::disk::git().is_none() {
            return;
        }
        let project = project("range-diff");
        let diff = branch_diff(&project, "main").unwrap();
        // Against `origin/main`, which is a commit behind the local `main`: b.txt is the branch's own as far as the pull request goes.
        for file in ["a.txt", "b.txt", "c.txt"] {
            assert!(diff.contains(&format!("diff --git a/{file} b/{file}")), "{file} is in the pull request: {diff}");
        }
        assert!(diff.contains("+two\n") && diff.contains("+c\n"), "{diff}");
        // And only the branch's side of it: nothing that main gained is taken out.
        std::fs::write(project.join("d.txt"), "d\n").unwrap();
        run(&project, &["checkout", "-q", "main"]);
        run(&project, &["add", "d.txt"]);
        run(&project, &["commit", "-q", "-m", "Add d to main"]);
        run(&project, &["checkout", "-q", "feature"]);
        let again = branch_diff(&project, "main").unwrap();
        assert!(!again.contains("d.txt"), "what main gained since is not the branch's: {again}");
    }

    #[test]
    fn the_commits_of_a_branch_are_counted_and_the_newest_are_named() {
        if crate::disk::git().is_none() {
            return;
        }
        let project = project("range-commits");
        let added = branch_commits(&project, "main", 10).unwrap();
        assert_eq!(added.count, 3, "the remote's base lacks Add b too: three commits");
        assert_eq!(added.subjects, ["Give a a second line", "Add c", "Add b"]);
        let few = branch_commits(&project, "main", 1).unwrap();
        assert_eq!((few.count, few.subjects), (3, vec!["Give a a second line".to_string()]), "the count is of all, the subjects are of the newest");
        assert_eq!(base_subjects(&project, "main", 5).unwrap(), ["Add a"], "the base is the remote's: its newest subject is Add a");
    }

    #[test]
    fn a_merge_of_the_base_into_the_branch_is_not_one_of_its_commits() {
        if crate::disk::git().is_none() {
            return;
        }
        let project = project("range-merge");
        run(&project, &["checkout", "-q", "main"]);
        std::fs::write(project.join("d.txt"), "d\n").unwrap();
        run(&project, &["add", "d.txt"]);
        run(&project, &["commit", "-q", "-m", "Add d to main"]);
        run(&project, &["checkout", "-q", "feature"]);
        run(&project, &["merge", "-q", "--no-ff", "-m", "Merge main into feature", "main"]);
        let added = branch_commits(&project, "main", 10).unwrap();
        assert!(!added.subjects.iter().any(|subject| subject.starts_with("Merge")), "{:?}", added.subjects);
    }

    #[test]
    fn a_base_that_is_not_a_branch_is_refused_before_git_is_given_it() {
        if crate::disk::git().is_none() {
            return;
        }
        let project = project("range-names");
        for base in ["", "-p", "--output=x", "a..b", "x y", "main\nfeature", "no-such-branch", "main^", "@{u}", "HEAD~1", "a:b", "origin/nope"] {
            assert!(matches!(branch_diff(&project, base), Err(Error::BadName { .. })), "{base:?}");
            assert!(matches!(branch_commits(&project, base, 5), Err(Error::BadName { .. })), "{base:?}");
            assert!(matches!(base_subjects(&project, base, 5), Err(Error::BadName { .. })), "{base:?}");
        }
        // A name that already says where it is works too, and nothing was written by any of this.
        assert!(branch_diff(&project, "origin/main").is_ok());
        assert!(!project.join("x").exists() && !project.join("--output=x").exists());
    }

    #[test]
    fn a_branch_that_adds_nothing_gives_nothing() {
        if crate::disk::git().is_none() {
            return;
        }
        let project = project("range-nothing");
        run(&project, &["checkout", "-q", "main"]);
        run(&project, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        assert_eq!(branch_diff(&project, "main").unwrap(), "");
        assert_eq!(branch_commits(&project, "main", 5).unwrap(), Added::default());
    }
}

#[cfg(test)]
mod hostile_tests;

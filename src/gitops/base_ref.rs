//! What the NAME of a base branch is to git (b439). Git reads a short name through `refs/tags` before `refs/heads` (`git help revisions`, and
//! it warns that the name is ambiguous), so in a project with a branch `dev` and a tag `dev` on another commit, `dev...HEAD`, `dev^{commit}`
//! and `merge-base dev HEAD` are all the TAG's: the Branch view drew, probed and worded a base that the pull request does not go into
//! (T3 Code #24258, Orca #34997). A base is a branch, so it is given to git by the whole name of the branch (`refs/heads/dev`, or a remote's
//! `refs/remotes/origin/dev`) where there is one, and by the name it was asked for where there is none: it may be a commit, `HEAD`, or a tag
//! that is the base on purpose, and git is left to say what it is.

use super::*;

/// What `git for-each-ref` said of the branches that have the names that were asked about: the project's own (`refs/heads/NAME`) and a
/// remote's (`refs/remotes/NAME`). One call for as many names as there are.
pub(super) struct Branches(String);

impl Branches {
    /// The branches of these names. `ask` runs git with the arguments it is given and says what it printed, or nothing when it could not: a
    /// call that gave no answer leaves every name as it was, and the call that follows is the one that tells what is wrong.
    pub(super) fn find(names: &[&str], ask: impl FnOnce(&[&str]) -> Option<String>) -> Branches {
        let refs: Vec<String> = names.iter().flat_map(|name| [format!("refs/heads/{name}"), format!("refs/remotes/{name}")]).collect();
        let mut args = vec!["for-each-ref", "--format=%(refname)"];
        args.extend(refs.iter().map(String::as_str));
        Branches(ask(&args).unwrap_or_default())
    }

    /// What to give git for `name`: the whole name of the project's branch of it, else of a remote's, else `name` as it is. The order is git's own
    /// (`refs/heads` before `refs/remotes`), without the tags that it would read first.
    pub(super) fn full(&self, name: &str) -> String {
        [format!("refs/heads/{name}"), format!("refs/remotes/{name}")]
            .into_iter()
            .find(|full| self.0.lines().any(|line| line.trim() == full))
            .unwrap_or_else(|| name.to_string())
    }
}

/// The same for one name, asked of the git of `root`.
pub(super) fn full(root: &Path, name: &str) -> String {
    Branches::find(&[name], |args| git(root, args, QUICK, true, None).ok().filter(Ran::ok).map(|ran| ran.out())).full(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_a_branch_is_given_whole_and_the_projects_own_branch_comes_before_a_remotes() {
        let said = "refs/remotes/origin/dev\nrefs/heads/dev\nrefs/heads/dev/x\nrefs/remotes/origin/main\n";
        let branches = Branches(said.to_string());
        assert_eq!(branches.full("dev"), "refs/heads/dev");
        assert_eq!(branches.full("origin/dev"), "refs/remotes/origin/dev");
        assert_eq!(branches.full("origin/main"), "refs/remotes/origin/main");
        // What lies under a name is not the name.
        assert_eq!(branches.full("dev/x"), "refs/heads/dev/x");
        assert_eq!(branches.full("dev/y"), "dev/y");
    }

    #[test]
    fn a_name_that_is_no_branch_is_left_as_it_was_asked_for_and_so_is_every_name_when_git_said_nothing() {
        let branches = Branches("refs/heads/main\n".to_string());
        for name in ["v1.0", "HEAD", "0123456789abcdef0123456789abcdef01234567", "master", "origin/main"] {
            assert_eq!(branches.full(name), name);
        }
        let none = Branches::find(&["main"], |_| None);
        assert_eq!(none.full("main"), "main");
        assert_eq!(Branches::find(&["main"], |_| Some(String::new())).full("main"), "main");
    }

    #[test]
    fn the_call_asks_for_the_whole_names_of_each_name_in_one_go_and_has_no_pattern_that_git_could_take_for_an_option() {
        let mut asked: Vec<String> = Vec::new();
        Branches::find(&["main", "-odd", "origin/main"], |args| {
            asked = args.iter().map(|arg| arg.to_string()).collect();
            None
        });
        assert_eq!(
            asked,
            ["for-each-ref", "--format=%(refname)", "refs/heads/main", "refs/remotes/main", "refs/heads/-odd", "refs/remotes/-odd", "refs/heads/origin/main", "refs/remotes/origin/main"]
        );
    }
}

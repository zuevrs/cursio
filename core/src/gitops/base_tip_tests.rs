//! The commit that the base of a pull request stands at in a folder (build143 t5): what the loop of a pull request tells a conflict with its base
//! by, beside the pull request's own head, and which remote's branches stand for the base of the Branch view. Every test runs real git on a throwaway
//! repository.

use super::tests::Place;
use super::*;

#[test]
fn the_base_is_the_remotes_branch_before_the_projects_own_and_a_tag_of_its_name_is_never_read_for_it() {
    let Some(place) = Place::new("base_tip_order") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let start = place.save(&repo, "Start");
    // A tag with the base's name on the first commit: git reads a short name through the tags first.
    place.git(&repo, &["tag", "main"]);
    place.write(&repo, "a.txt", "two\n");
    let second = place.save(&repo, "Second");
    assert_ne!(start, second);

    assert_eq!(base_tip(&repo, "main"), Some(second.clone()), "the branch's own commit, not the tag's");

    // The remote's branch of that name is the base a pull request goes into: it is read first, and it moves when the folder fetches.
    place.git(&repo, &["update-ref", "refs/remotes/origin/main", &start]);
    assert_eq!(base_tip(&repo, "main"), Some(start.clone()));
    place.git(&repo, &["update-ref", "refs/remotes/origin/main", &second]);
    assert_eq!(base_tip(&repo, "main"), Some(second));
}

#[test]
fn a_name_that_is_no_branch_here_or_not_a_branch_name_or_a_folder_that_is_no_repository_has_no_tip() {
    let Some(place) = Place::new("base_tip_none") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Start");
    place.git(&repo, &["tag", "only-a-tag"]);

    assert_eq!(base_tip(&repo, "develop"), None, "no such branch");
    assert_eq!(base_tip(&repo, "only-a-tag"), None, "a tag is never the base, whatever it is called");
    for bad in ["", "-x", "a..b", "a b", "a@{1}", "main/", "ma~in"] {
        assert_eq!(base_tip(&repo, bad), None, "{bad:?}");
    }
    assert_eq!(base_tip(&place.dir.join("not-there"), "main"), None);
}

#[test]
fn the_base_is_read_from_the_only_remote_whatever_it_is_called() {
    let Some(place) = Place::new("base_tip_up") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let start = place.save(&repo, "Start");
    place.write(&repo, "a.txt", "two\n");
    let second = place.save(&repo, "Second");
    let remote = place.init("up.git", true);
    place.git(&repo, &["remote", "add", "up", &remote.display().to_string()]);
    // What the last fetch left of the remote's `main`: a commit before the project's own.
    place.git(&repo, &["update-ref", "refs/remotes/up/main", &start]);
    assert_eq!(base_tip(&repo, "main"), Some(start), "the one remote's branch, though the remote is not called origin");
    // With two remotes and neither of them `origin`, nothing says which is the project's own: the project's branch is the base.
    let other = place.init("other.git", true);
    place.git(&repo, &["remote", "add", "other", &other.display().to_string()]);
    assert_eq!(base_tip(&repo, "main"), Some(second));
}

#[test]
fn the_base_of_the_branch_view_is_found_on_the_only_remote_whatever_it_is_called() {
    let Some(place) = Place::new("base_found_up") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let start = place.save(&repo, "Start");
    // The folder has no branch of the usual names, only its work branch: the base is what the last fetch left of the remote's `main`.
    place.git(&repo, &["switch", "-q", "-c", "work"]);
    place.git(&repo, &["branch", "-q", "-D", "main"]);
    place.write(&repo, "a.txt", "two\n");
    place.save(&repo, "On the work branch");
    let remote = place.init("up.git", true);
    place.git(&repo, &["remote", "add", "up", &remote.display().to_string()]);
    place.git(&repo, &["update-ref", "refs/remotes/up/main", &start]);
    assert_eq!(base_merge_oid(&repo).unwrap(), ("up/main".to_string(), start.clone()), "the one remote's branch, though the remote is not called origin");
    // With two remotes and neither of them `origin`, nothing says which is the project's own: there is no base to name, and the folder is its own.
    let other = place.init("other.git", true);
    place.git(&repo, &["remote", "add", "other", &other.display().to_string()]);
    assert_eq!(base_merge_oid(&repo).unwrap().0, "HEAD");
    // Where one of several is `origin`, it is the project's own.
    place.git(&repo, &["remote", "add", "origin", &other.display().to_string()]);
    place.git(&repo, &["update-ref", "refs/remotes/origin/main", &start]);
    assert_eq!(base_merge_oid(&repo).unwrap(), ("origin/main".to_string(), start));
}

//! The address of a file on its project's site (`remote_url`). The writing of the address is a table of what a remote can look like, with the hostile ones that a
//! person's `.git/config` may hold (a user that is a site's name, a port, a path that climbs); the reading of the project's git runs real git on a throwaway
//! repository that the test makes.

use super::tests::Place;
use super::*;
use remote_url::{NoUrl, remote_url_of, web_url};

#[test]
fn the_ways_a_remote_is_written_give_one_address_and_what_else_they_carry_is_left_behind() {
    let want = Some("https://github.com/acme/widgets/blob/main/src/a.rs".to_string());
    for remote in [
        "https://github.com/acme/widgets.git",
        "https://github.com/acme/widgets",
        "https://github.com/acme/widgets/",
        "http://github.com/acme/widgets.git",
        "git@github.com:acme/widgets.git",
        "ssh://git@github.com/acme/widgets.git",
        "ssh://git@github.com:22/acme/widgets",
        "git://github.com/acme/widgets.git",
        "HTTPS://GitHub.com/acme/widgets.git",
        "https://user:ghp_secretsecret@github.com/acme/widgets.git",
        "https://user:ghp_secretsecret@github.com:443/acme/widgets.git",
    ] {
        assert_eq!(web_url(remote, "main", "src/a.rs"), want, "{remote}");
    }
    let given = web_url("https://user:ghp_secretsecret@github.com/acme/widgets.git", "main", "a.rs").unwrap();
    assert!(!given.contains("ghp_") && !given.contains("user"), "nothing of the credentials is in the address: {given}");
}

#[test]
fn each_site_has_its_own_way_of_putting_the_branch_and_the_file_after_the_repository() {
    assert_eq!(web_url("git@gitlab.com:group/sub/proj.git", "main", "a.rs").as_deref(), Some("https://gitlab.com/group/sub/proj/-/blob/main/a.rs"), "GitLab keeps groups");
    assert_eq!(web_url("https://gitlab.com/proj/x.git", "main", "a.rs").as_deref(), Some("https://gitlab.com/proj/x/-/blob/main/a.rs"));
    assert_eq!(web_url("git@bitbucket.org:acme/widgets.git", "main", "a.rs").as_deref(), Some("https://bitbucket.org/acme/widgets/src/main/a.rs"));
    // GitHub and Bitbucket have an owner and a name and no groups.
    assert_eq!(web_url("https://github.com/acme/widgets/extra.git", "main", "a.rs"), None);
    assert_eq!(web_url("https://github.com/acme", "main", "a.rs"), None);
}

#[test]
fn a_branch_and_a_path_are_written_as_the_parts_of_an_address_they_are() {
    let given = web_url("https://github.com/acme/widgets.git", "feature/x y", "dir/a b#c?.rs").unwrap();
    assert_eq!(given, "https://github.com/acme/widgets/blob/feature/x%20y/dir/a%20b%23c%3F.rs", "a slash divides, anything else that is not plain is escaped");
    let given = web_url("https://github.com/acme/widgets.git", "main", "\u{e9}t\u{e9}/%41.rs").unwrap();
    assert_eq!(given, "https://github.com/acme/widgets/blob/main/%C3%A9t%C3%A9/%2541.rs", "a letter is its UTF-8 bytes, and a percent is a percent");
    assert_eq!(web_url("https://github.com/acme/widgets.git", "", "a.rs"), None, "no branch is no address");
    assert_eq!(web_url("https://github.com/acme/widgets.git", "main", ""), None, "no file is no address");
    assert_eq!(web_url("https://github.com/acme/widgets.git", "main", "a//b.rs"), None, "a name that is empty is no name");
}

#[test]
fn a_remote_that_is_not_a_known_site_or_holds_more_than_names_gives_no_address() {
    for remote in [
        "https://example.com/acme/widgets.git",
        "git@git.example.org:acme/widgets.git",
        "/srv/git/widgets.git",
        "../widgets",
        "file:///srv/git/widgets.git",
        "C:\\repos\\widgets",
        "widgets",
        "",
        "https://github.com",
        // A host that only looks like a known one.
        "https://github.com.evil.example/acme/widgets.git",
        "https://evil.example/github.com/acme/widgets.git",
        "https://github.com@evil.example/acme/widgets.git",
        "ssh://github.com:acme@evil.example/acme/widgets.git",
        "ftp://github.com/acme/widgets.git",
        // Names that are not plain.
        "https://github.com/ac me/widgets.git",
        "https://github.com/../widgets.git",
        "https://github.com/acme/./widgets.git",
        "https://github.com/acme/widgets?x=1",
        "https://github.com/acme/wid%67ets.git",
        "https://github.com/acme/widgets.git#frag",
    ] {
        assert_eq!(web_url(remote, "main", "a.rs"), None, "{remote:?}");
    }
}

#[test]
fn the_address_of_a_file_is_read_from_the_remote_and_the_branch_of_the_project() {
    let Some(place) = Place::new("remote_url_read") else { return };
    let repo = place.repo("p");
    place.write(&repo, "src/a b.rs", "one\n");
    place.write(&repo, "top.txt", "two\n");
    place.save(&repo, "Add two files");
    place.git(&repo, &["remote", "add", "origin", "https://user:tok@github.com/acme/widgets.git"]);

    let want = "https://github.com/acme/widgets/blob/main/src/a%20b.rs";
    assert_eq!(remote_url_of(&repo.join("src/a b.rs")), Ok(want.to_string()), "the branch the project is on, the path from the top");
    assert_eq!(remote_url_of(&repo.join("top.txt")), Ok("https://github.com/acme/widgets/blob/main/top.txt".to_string()), "a file at the top has no folder before it");

    // A branch has the name that the remote gave it where the config says so.
    place.git(&repo, &["checkout", "-q", "-b", "work"]);
    place.git(&repo, &["config", "branch.work.remote", "origin"]);
    place.git(&repo, &["config", "branch.work.merge", "refs/heads/release"]);
    assert_eq!(remote_url_of(&repo.join("top.txt")), Ok("https://github.com/acme/widgets/blob/release/top.txt".to_string()));

    // On a commit and no branch, the page is that of the commit.
    let oid = place.git(&repo, &["rev-parse", "HEAD"]);
    place.git(&repo, &["checkout", "-q", "--detach"]);
    assert_eq!(remote_url_of(&repo.join("top.txt")), Ok(format!("https://github.com/acme/widgets/blob/{oid}/top.txt")));
}

#[test]
fn a_file_that_git_does_not_keep_a_project_with_no_remote_and_a_remote_of_no_known_site_each_say_so() {
    let Some(place) = Place::new("remote_url_none") else { return };
    let repo = place.repo("p");
    place.write(&repo, "kept.txt", "one\n");
    place.save(&repo, "Add one file");
    assert_eq!(remote_url_of(&repo.join("kept.txt")), Err(NoUrl::Git(Error::NoRemote)), "a project with no remote has no site");

    place.git(&repo, &["remote", "add", "origin", "/srv/git/widgets.git"]);
    assert_eq!(remote_url_of(&repo.join("kept.txt")), Err(NoUrl::UnknownSite), "a remote that is a folder is no site");

    place.git(&repo, &["remote", "set-url", "origin", "git@github.com:acme/widgets.git"]);
    place.write(&repo, "new.txt", "two\n");
    assert_eq!(remote_url_of(&repo.join("new.txt")), Err(NoUrl::NotKept), "a file that git has not been given has no page");
    assert!(remote_url_of(&repo.join("kept.txt")).is_ok());
    // A name that is a pattern is read as a name: the file that is called like one is not the files that it would take.
    let starred = if cfg!(windows) { "[k].txt" } else { "*.txt" };
    place.write(&repo, starred, "three\n");
    assert_eq!(remote_url_of(&repo.join(starred)), Err(NoUrl::NotKept));
}

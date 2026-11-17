//! A remote that is written with the name of a host of the person's ssh configuration (`git@work:org/repo.git`, where `work` stands for github.com there) is
//! a GitHub repository too, so that a link to an issue or a pull request of it is the project's own. The configuration says which host a name stands for
//! (`ssh -G NAME` prints it, and makes no connection): what it prints is read as text, and no test starts an ssh, the real one or another: a test says what
//! `ssh -G` printed for a name (`say`) and what was asked of it (`asked`).

use super::*;
use crate::testkit::scratch::Scratch;
use std::cell::RefCell;

/// What this thread's test made `ssh -G NAME` come to, by the NAME, and the names that it was asked for, in order.
#[derive(Default)]
struct Stand {
    says: HashMap<String, Asked>,
    asked: Vec<String>,
}

thread_local! {
    static STAND: RefCell<Stand> = RefCell::new(Stand::default());
}

/// What the code under test is given in place of `ssh -G NAME`: what the test said for the name, and `Failed` for a name it did not say anything of.
pub(super) fn printed(alias: &str) -> Asked {
    STAND.with(|stand| {
        let mut stand = stand.borrow_mut();
        stand.asked.push(alias.to_string());
        stand.says.get(alias).cloned().unwrap_or(Asked::Failed)
    })
}

fn say(name: &str, answer: Asked) {
    STAND.with(|stand| {
        stand.borrow_mut().says.insert(name.to_string(), answer);
    });
}

fn asked() -> Vec<String> {
    STAND.with(|stand| stand.borrow().asked.clone())
}

fn printing(text: &str) -> Asked {
    Asked::Printed(text.to_string())
}

fn git_in(dir: &Path, args: &[&str]) {
    let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
    crate::testkit::git::hermetic(&mut command);
    let ran = command.current_dir(dir).args(args).output().unwrap();
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
}

/// A folder that is a repository with these remotes, `(name, address)`.
fn repo_with(scratch: &Scratch, remotes: &[(&str, &str)]) -> PathBuf {
    let dir = scratch.create().to_path_buf();
    git_in(&dir, &["init", "-q"]);
    for (name, address) in remotes {
        git_in(&dir, &["remote", "add", name, address]);
    }
    dir
}

fn repos(found: Vec<(String, String)>) -> Vec<String> {
    found.into_iter().map(|(owner, repo)| format!("{owner}/{repo}")).collect()
}

#[test]
fn what_ssh_prints_of_a_name_says_which_host_it_stands_for_or_nothing() {
    let table: [(&str, &str, Option<&str>); 11] = [
        ("an alias for github.com", "user git\nhostname github.com\nport 22\nidentityfile ~/.ssh/work\n", Some("github.com")),
        ("a name that has no entry stands for itself", "user me\nhostname github.example.com\nport 22\n", Some("github.example.com")),
        ("a host in capitals is read in lower case", "hostname GitHub.COM\n", Some("github.com")),
        ("the first of two lines", "hostname github.com\nhostname other.example\n", Some("github.com")),
        ("lines that end as a Windows line ends", "user git\r\nhostname github.com\r\nport 22\r\n", Some("github.com")),
        ("the key in capitals, and a tab for the blank", "HostName\tgithub.com\n", Some("github.com")),
        ("what ssh says when it refuses", "usage: ssh [-46AaCfGgKkMNnqsTtVvXxYy] [-B bind_interface]\n           [-b bind_address] destination [command [argument ...]]\n", None),
        ("an empty answer", "", None),
        ("an answer of blanks", "  \n\n\t\n", None),
        ("a line that is the key and nothing else", "hostname\nport 22\n", None),
        ("keys that only begin with it", "hostnamex github.com\nhostkeyalias github.com\nhostbasedauthentication no\n", None),
    ];
    for (what, text, host) in table {
        assert_eq!(hostname_of(text).as_deref(), host, "{what}: {text:?}");
    }
}

#[test]
fn a_remote_that_names_an_ssh_host_says_the_name_and_the_path_after_it() {
    for (address, said) in [
        ("git@work:org/repo.git", Some(("work", "org/repo.git"))),
        ("work:org/repo.git", Some(("work", "org/repo.git"))),
        ("git@work.example:org/repo", Some(("work.example", "org/repo"))),
        ("  git@work:org/repo.git \n", Some(("work", "org/repo.git"))),
        ("ssh://git@work/org/repo.git", Some(("work", "org/repo.git"))),
        ("ssh://work/org/repo.git", Some(("work", "org/repo.git"))),
        ("ssh://git@work:2222/org/repo.git", Some(("work", "org/repo.git"))),
    ] {
        assert_eq!(ssh_host_and_path(address), said, "{address:?}");
    }
    // Not an address for ssh, or no name that ssh could be asked about (and none that it could take for an option or for two words).
    for address in [
        "",
        "https://github.com/org/repo.git",
        "git://work/org/repo.git",
        "file:///tmp/repo.git",
        "/srv/git/repo.git",
        "../repo",
        "./a:b",
        r"C:\work\repo",
        "C:/work/repo",
        "c:repo",
        "git@work:",
        "git@:org/repo.git",
        "ssh://",
        "ssh:///org/repo.git",
        "-oProxyCommand=x:org/repo.git",
        "git@-work:org/repo.git",
        "ssh://-work/org/repo.git",
        "git@wo rk:org/repo.git",
        "git@work;x:org/repo.git",
        "git@work\n:org/repo",
    ] {
        assert_eq!(ssh_host_and_path(address), None, "{address:?}");
    }
}

#[test]
fn a_remote_that_is_a_name_for_github_in_the_ssh_configuration_is_that_repository_and_ssh_is_asked_once_for_each_name() {
    if crate::disk::git().is_none() {
        return;
    }
    let scratch = Scratch::new("ssh-alias");
    let repo = repo_with(
        &scratch,
        &[
            ("origin", "git@work:Acme/Widgets.git"),
            ("plain", "https://github.com/me/widgets.git"),
            ("lab", "git@lab:acme/widgets.git"),
            ("again", "ssh://git@work/acme/widgets"),
            ("gone", "git@broken:acme/widgets.git"),
            ("direct", "git@github.com:me/direct.git"),
            ("copy", "git@work:Acme/Other.git"),
        ],
    );
    say("work", printing("user git\nhostname github.com\nport 22\n"));
    say("lab", printing("user git\nhostname gitlab.example\nport 22\n"));
    say("broken", Asked::Refused);
    let expected = ["acme/widgets", "me/widgets", "me/direct", "acme/other"];
    assert_eq!(repos(github_repos(&repo)), expected, "the name for github.com is its repository, the others are none, and each repository is there once");
    assert_eq!(asked(), ["work", "lab", "broken"], "each name once, and none for a host that is written out");
    assert_eq!(repos(github_repos(&repo)), expected);
    assert_eq!(asked(), ["work", "lab", "broken"], "what ssh said is kept for the project, a refusal too");
    // Another project is asked for itself: the configuration may tell by the folder it is asked from.
    let other = Scratch::new("ssh-alias-other");
    let second = repo_with(&other, &[("origin", "git@work:acme/second.git")]);
    assert_eq!(repos(github_repos(&second)), ["acme/second"]);
    assert_eq!(asked(), ["work", "lab", "broken", "work"]);
}

#[test]
fn an_answer_that_could_not_be_had_is_not_kept_and_is_asked_for_again() {
    if crate::disk::git().is_none() {
        return;
    }
    let scratch = Scratch::new("ssh-alias-failed");
    let repo = repo_with(&scratch, &[("origin", "git@flaky:acme/flaky.git")]);
    say("flaky", Asked::Failed);
    assert!(github_repos(&repo).is_empty(), "nothing is known of it");
    assert!(github_repos(&repo).is_empty());
    assert_eq!(asked(), ["flaky", "flaky"], "ssh could not say, so the next look asks it again");
    say("flaky", printing("hostname github.com\n"));
    assert_eq!(repos(github_repos(&repo)), ["acme/flaky"], "and when it can say, that is read");
    assert_eq!(asked().len(), 3);
    assert_eq!(repos(github_repos(&repo)), ["acme/flaky"]);
    assert_eq!(asked().len(), 3, "and kept");
}

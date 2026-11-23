//! What the branch of a Task begins with: the prefix that the config gives (`worktree_branch_prefix`) in place of `cursio/`, an empty one for no prefix, and which prefixes git
//! could not take in a branch name (the settings say so before a Task does). What the config says is in `config::branch_prefix_tests`; the plan that uses it is in `worktree::tests`.
use super::*;

#[test]
fn a_branch_begins_with_cursio_unless_the_config_gives_another_prefix_and_an_empty_one_is_no_prefix() {
    assert_eq!(branch_for(None, "fix-login"), "cursio/fix-login", "what every Task was called before there was a key");
    assert_eq!(branch_for(Some("rz/"), "fix-login"), "rz/fix-login");
    assert_eq!(branch_for(Some("feature-"), "fix-login"), "feature-fix-login", "the prefix is put before the name as it is: it need not end in a slash");
    assert_eq!(branch_for(Some(""), "fix-login"), "fix-login", "no prefix: the name alone");
    assert_eq!(prefix_of(None), BRANCH_PREFIX);
    assert_eq!(prefix_of(Some("")), "");
    assert_eq!(prefix_of(Some("rz/")), "rz/");
}

/// Whether git takes `branch` as the name of a branch and the plan would pass it on to git (`plan` asks both).
fn git_takes(at: &Path, branch: &str) -> bool {
    plain(branch) && yes(at, &["check-ref-format", &format!("refs/heads/{branch}")])
}

#[test]
fn a_prefix_that_git_takes_has_no_fault_and_makes_a_branch_that_git_takes() {
    let at = std::env::temp_dir();
    let git_is_here = ask(&at, &["--version"]).is_ok();
    for prefix in ["", "cursio/", "rz/", "feature/team-", "fix-", "a.b/", "team_a/", "\u{43a}/", "v1.2/", "x.lockfile/", "a/b/", "name", "@x/", "a@/"] {
        assert_eq!(prefix_fault(prefix), None, "{prefix:?}");
        if git_is_here {
            assert!(git_takes(&at, &branch_for(Some(prefix), "fix-login")), "git takes a branch that begins with {prefix:?}");
        }
    }
}

#[test]
fn a_prefix_that_git_would_refuse_has_a_fault_and_the_plan_would_refuse_the_branch_it_makes() {
    let at = std::env::temp_dir();
    let git_is_here = ask(&at, &["--version"]).is_ok();
    let faults = [
        // begins with a dash: it would be taken for an option of git
        ("-x/", PrefixFault::Dash),
        ("--force", PrefixFault::Dash),
        // begins with a slash or a dot, or has a part that does
        ("/x", PrefixFault::Edge),
        (".x/", PrefixFault::Edge),
        ("a/.b/", PrefixFault::Edge),
        ("a/.b", PrefixFault::Edge),
        // marks that a name cannot have, `..`, `@{`, a part that ends in `.lock`
        ("a b/", PrefixFault::Characters),
        (" x", PrefixFault::Characters),
        ("a\tb/", PrefixFault::Characters),
        ("a~/", PrefixFault::Characters),
        ("a^/", PrefixFault::Characters),
        ("a:/", PrefixFault::Characters),
        ("a?/", PrefixFault::Characters),
        ("a*/", PrefixFault::Characters),
        ("a[/", PrefixFault::Characters),
        ("a\\b/", PrefixFault::Characters),
        ("a..b/", PrefixFault::Characters),
        ("a@{/", PrefixFault::Characters),
        ("a//b/", PrefixFault::Characters),
        ("a.lock/", PrefixFault::Characters),
        ("a/b.lock/c/", PrefixFault::Characters),
    ];
    for (prefix, fault) in faults {
        assert_eq!(prefix_fault(prefix), Some(fault), "{prefix:?}");
        if git_is_here {
            assert!(!git_takes(&at, &branch_for(Some(prefix), "fix-login")), "git refuses a branch that begins with {prefix:?}");
        }
    }
}

fn git_of(dir: &Path, args: &[&str]) -> std::process::Output {
    std::process::Command::new(disk::git().expect("git"))
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap()
}

fn git_ok(dir: &Path, args: &[&str]) -> String {
    let said = git_of(dir, args);
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A repository `app` with `main` at one commit, in a folder of its own. Where there is no git, or it is refused its hooks folder (the sandbox
/// of an agent), the test is told so, as `SKIPPED`, and the answer is `None`.
fn repository(name: &str) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-worktree-prefix-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let top = dir.join("app");
    fs::create_dir_all(&top).unwrap();
    fs::write(top.join("file.txt"), "hello\n").unwrap();
    let init = git_of(&top, &["init", "-q"]);
    if !init.status.success() {
        let said = String::from_utf8_lossy(&init.stderr);
        if said.contains(".git/hooks") && said.contains("Operation not permitted") {
            println!("SKIPPED: {name}: git is refused its hooks folder here (Operation not permitted)");
            let _ = fs::remove_dir_all(&dir);
            return None;
        }
        panic!("init: {said}");
    }
    git_ok(&top, &["add", "."]);
    git_ok(&top, &["commit", "-q", "-m", "first"]);
    Some((crate::os_fs::canonical(&dir).unwrap(), crate::os_fs::canonical(&top).unwrap()))
}

#[test]
fn the_plan_of_a_task_names_its_branch_with_the_prefix_of_the_options_and_cursio_when_there_is_none() {
    let Some((dir, top)) = repository("plan") else { return };
    let project = look(&top).unwrap();
    let with = |prefix: Option<&str>| plan(&project, "fix login", None, &Options { prefix: prefix.map(str::to_string), ..Options::default() });
    assert_eq!(with(None).unwrap().branch, "cursio/fix-login", "no prefix set: what every Task was called before there was a key");
    assert_eq!(with(Some("rz/")).unwrap().branch, "rz/fix-login");
    assert_eq!(with(Some("feature-")).unwrap().branch, "feature-fix-login", "the prefix goes before the name as it is written");
    assert_eq!(with(Some("")).unwrap().branch, "fix-login", "an empty prefix is no prefix: the name alone");
    assert_eq!(with(Some("rz/")).unwrap().name, "fix-login", "the folder of the Task is its name, and has no prefix");
    // A prefix that git would refuse is refused by the plan as any branch is, and with the branch that it would have made.
    let refused = with(Some("a b/")).unwrap_err();
    assert!(refused.contains("a b/fix-login") && refused.contains("branch"), "{refused}");
    // A branch of the person's own is taken as it is: no prefix goes before it.
    let own = Options { branch: Some("feature/login".into()), prefix: Some("rz/".into()), ..Options::default() };
    assert_eq!(plan(&project, "mine", None, &own).unwrap().branch, "feature/login");
    // A branch that is there already is told as it is called with the prefix, and not as `cursio/` would have called it.
    git_ok(&top, &["branch", "rz/taken"]);
    let again = plan(&project, "taken", None, &Options { prefix: Some("rz/".into()), ..Options::default() }).unwrap_err();
    assert!(again.contains("rz/taken") && again.contains("there already"), "{again}");
    assert!(plan(&project, "taken", None, &Options::default()).is_ok(), "the same name has no branch of its own under `cursio/`");
    let _ = fs::remove_dir_all(&dir);
}

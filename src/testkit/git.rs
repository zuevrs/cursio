//! A git that reads nothing of the person who runs the tests: their global settings may sign every commit with a key that is not
//! loaded (a fixture's commit then fails, and nothing says so), name a hooks folder, a template or a file of ignored names.

use std::process::Command;

/// Makes `command`, a `git` or a program that runs one, read none of the settings of whoever runs the tests: neither their global
/// files (`~/.gitconfig`, `~/.config/git/config`) nor the system's, and no signing of commits. The identity is the test's to give
/// (`-c user.name=...`), as it always was.
pub fn hermetic(command: &mut Command) -> &mut Command {
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "commit.gpgsign")
        .env("GIT_CONFIG_VALUE_0", "false")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hermetic_git_commits_in_a_home_that_signs_every_commit_with_a_key_that_is_not_there() {
        let Some(git) = crate::disk::git() else {
            println!("SKIPPED: git is not here");
            return;
        };
        let home = std::env::temp_dir().join(format!("cursio-hermetic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".config/git")).unwrap();
        std::fs::create_dir_all(home.join("work")).unwrap();
        // What the owner of a machine has when every commit of theirs is signed by an ssh key that the agent has not been given.
        let poison = "[commit]\n\tgpgsign = true\n[gpg]\n\tformat = ssh\n[user]\n\tsigningkey = /nonexistent/key\n";
        std::fs::write(home.join(".gitconfig"), poison).unwrap();
        std::fs::write(home.join(".config/git/config"), poison).unwrap();
        let ran = |hermetically: bool, args: &[&str]| {
            let mut command = Command::new(&git);
            command
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "init.defaultBranch=main"])
                .args(args)
                .current_dir(home.join("work"))
                .env("HOME", &home)
                .env("XDG_CONFIG_HOME", home.join(".config"))
                // What the shell that runs the tests may have set against signing (a worker's does) is not what is tried here.
                .env_remove("GIT_CONFIG_GLOBAL")
                .env_remove("GIT_CONFIG_SYSTEM")
                .env_remove("GIT_CONFIG_NOSYSTEM")
                .env_remove("GIT_CONFIG_COUNT");
            if hermetically {
                hermetic(&mut command);
            }
            command.output().unwrap()
        };
        assert!(ran(false, &["init", "-q"]).status.success());
        // Without the helper the commit fails, so that what follows is a proof and not a pass that would have come anyway.
        let plain = ran(false, &["commit", "-q", "--allow-empty", "-m", "first"]);
        assert!(!plain.status.success(), "the poisoned home does not stop a commit: {}", String::from_utf8_lossy(&plain.stderr));
        let clean = ran(true, &["commit", "-q", "--allow-empty", "-m", "first"]);
        assert!(clean.status.success(), "{}", String::from_utf8_lossy(&clean.stderr));
        let said = ran(true, &["config", "--get-all", "commit.gpgsign"]);
        assert_eq!(String::from_utf8_lossy(&said.stdout).trim(), "false");
        let _ = std::fs::remove_dir_all(&home);
    }
}

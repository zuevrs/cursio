//! A git that reads nothing of the person who runs the tests: their global settings may sign every commit with a key that is not
//! loaded (a fixture's commit then fails, and nothing says so), name a hooks folder, a template or a file of ignored names.

use std::process::Command;

/// Makes `command`, a `git` or a program that runs one, read none of the settings of whoever runs the tests: neither their global
/// files (`~/.gitconfig`, `~/.config/git/config`) nor the system's, and no signing of commits. The identity is the test's to give
/// (`-c user.name=...`), as it always was.
pub fn hermetic(command: &mut Command) -> &mut Command {
    command
        .env("GIT_CONFIG_GLOBAL", crate::os_paths::null_device())
        .env("GIT_CONFIG_SYSTEM", crate::os_paths::null_device())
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
                // What the shell that runs the tests may have set against signing (an automated job's does) is not what is tried here.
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

    /// The full names of tests that make a commit or a tag in a repository that they build, one for each fixture that gave no signing of its own before b988 (the
    /// chat's keep tests, the two files of the task sheet, the group of a turn in the Changes panel, the tag of the branch view). A name that is no more in the binary
    /// fails the test below, which says so: a rename is mended here. None of them needs a pseudo-terminal: this child does not skip such a test as a gate does.
    fn committers() -> Vec<&'static str> {
        let mut names = vec!["acp::tests::first_snapshot_wait::an_end_that_is_slower_than_its_time_says_that_undo_is_off_for_this_turn_once"];
        // The window's tests are in the build that has a window (`offscreen`), the headless one has none.
        if cfg!(feature = "offscreen") {
            names.extend([
                "workspace::tasks::stay_tests::start_task_in_a_folder_with_no_git_opens_the_tab_in_the_folder_and_keeps_it_as_a_project",
                "workspace::tasks::sheet_look_tests::the_sheet_still_fits_a_window_of_560_by_360_with_its_head_and_what_scrolls_under_it",
                "workspace::card::turn_group::tests::pressing_stage_all_on_the_group_of_the_turn_stages_the_turn_and_leaves_the_other_changes_as_they_are",
            ]);
            // The tag of the branch view is a test of a Unix build alone, so a build for Windows has no test of that name to run.
            if cfg!(unix) {
                names.push("workspace::ship::branch::window_tests::git_bar_window_tests::a_tag_that_is_named_like_the_branch_does_not_stop_the_push_or_the_offer_that_comes_after_it");
            }
        }
        names
    }

    /// Before b988 thirty-eight tests of the suite failed for a person whose global git settings sign every commit and every tag with a program that is not there (a
    /// key that is not loaded, a gpg that is not installed): their fixtures gave an identity and said nothing of signing. The tests that were mended are run again in a
    /// process that has such settings (the other way round from `hermetic`: nothing here keeps them out of the child, a fixture that does not keep them out for itself
    /// fails). The settings are given to the child alone, so no other test of this process meets them.
    #[test]
    fn a_test_run_by_a_person_whose_commits_and_tags_are_all_signed_by_a_program_that_is_not_there_still_passes() {
        let settings = crate::testkit::scratch::Scratch::new("signing-settings");
        let file = settings.create().join("gitconfig");
        std::fs::write(&file, "[commit]\n\tgpgsign = true\n[tag]\n\tgpgsign = true\n[gpg]\n\tprogram = /nonexistent/gpg\n").unwrap();
        let names = committers();
        let ran = Command::new(std::env::current_exe().expect("the test binary"))
            .args(&names)
            .args(["--exact", "--test-threads=1"])
            .env("GIT_CONFIG_GLOBAL", &file)
            // What the shell that runs the tests may have set against signing (an automated job's does) is not what is tried here.
            .env_remove("GIT_CONFIG_SYSTEM")
            .env_remove("GIT_CONFIG_NOSYSTEM")
            .env_remove("GIT_CONFIG_COUNT")
            .output()
            .expect("the test binary runs");
        let (said, told) = (String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
        assert!(
            ran.status.success() && said.contains(&format!("{} passed; 0 failed", names.len())),
            "with every commit and tag signed by a program that is not there, the tests {names:?} did not all pass (a test that was renamed is not run):\n{said}\n{told}"
        );
    }
}

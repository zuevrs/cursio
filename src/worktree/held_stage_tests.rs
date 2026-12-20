//! The stage that fails, run for real on Windows, beside a project of the same name on another root (`held_roots_tests`). The project's setup is a line of PowerShell that fails in the folder of one
//! Worktree; what is asked is that it fails there and says so in git's folder for that Worktree, that the record that is kept of it is read back by a window that is opened again and runs nothing,
//! that the step is run again only when it is asked, in the folder it failed in and with the line it failed with (the record's own), and that nothing of the other project is made, run or taken away.
//! The step is run by the function that a Retry runs it with; what a Retry asks of git first is not asked here (no git runs), and the refusals that come before it are in `held_roots_tests`.

use super::halt::held::{Held, Message};
use super::halt::{OUTPUT_LINES, OUTPUT_WIDTH, Stage, output_of, same_place};
use super::held_roots_tests::{project_at, root_of, snapshot, text, trees};
use super::*;
use crate::testkit::odd::Odd;
use std::time::Duration;

/// A setup that appends a line to `ran.txt` where it runs, ends well where `fixed.txt` is, and else says what is wrong and ends with 3.
const STAGE: &str = "Add-Content -LiteralPath ran.txt -Value ran; if (Test-Path -LiteralPath fixed.txt) { exit 0 }; Write-Output 'the install failed'; exit 3";

#[test]
fn a_setup_that_fails_in_one_worktree_is_kept_with_its_words_and_run_again_only_there_and_only_when_asked() {
    let odd = Odd::new("held-stage");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let namesake = snapshot(&root.join("two"));
    let stop = Stop::default();
    let powershell = crate::testkit::stage_windows::system_program(r"WindowsPowerShell\v1.0\powershell.exe");
    let flags = crate::os_shell::command_args(&powershell);
    let patience = crate::testkit::slack_for(Duration::from_secs(60));
    let ran_lines = || fs::read_to_string(one.folder.join("ran.txt")).map_or(0, |said| said.lines().count());

    // The stage fails in the folder of the first Worktree and says what is wrong, and its words are kept in git's folder for that Worktree.
    let first = run_setup(&powershell, &flags, &one.folder, &one.main, "fix", STAGE, patience, &stop);
    let Setup::Failed { why, log, .. } = &first else { panic!("{first:?}") };
    assert_eq!(why, "exited with code 3");
    assert!(same_place(log, &one.admin.join("cursio-setup.log")), "its words are in git's folder for that Worktree: {}", log.display());
    assert_eq!(output_of(log, OUTPUT_LINES, OUTPUT_WIDTH), ["the install failed"]);
    assert_eq!(ran_lines(), 1);

    // The making is held with its words, as the window keeps it when a step stops it.
    let plan = Plan {
        project: project_at(&one.main),
        name: "fix".to_string(),
        branch: "cursio/fix".to_string(),
        start: Start::New,
        base: "main".to_string(),
        base_commit: "1111111".to_string(),
        path: one.folder.clone(),
        cow: false,
    };
    let made = Made { path: one.folder.clone(), branch: plan.branch.clone(), carried: Carried::default(), setup: first.clone(), own: Setup::Nothing, notes: Vec::new() };
    let message = Message { said: "fix the build".to_string(), raw: "fix the build".to_string(), files: Vec::new() };
    Held::after_steps(&plan, &made, "2222222", &message, Duration::from_secs(3)).store(&one.admin).unwrap();

    // A window that is opened again reads the record, shows the stage and what it said, and runs nothing.
    let held = Held::read(&one.admin).expect("the record is kept in git's folder for the Worktree");
    assert_eq!((held.said.as_str(), held.name.as_str(), held.steps.len()), ("fix the build", "fix", 1));
    assert_eq!(held.steps[0].command, STAGE);
    assert_eq!(output_of(&held.steps[0].log(), OUTPUT_LINES, OUTPUT_WIDTH), ["the install failed"]);
    let seal = held.seal_of(&one.admin, &held.steps[0].command);
    assert_eq!(ran_lines(), 1, "reading the record ran nothing");

    // The person puts the trouble right in the folder and presses Retry: the step is run again in the folder it failed in and with the line it failed with, as the record has them.
    fs::write(seal.path.join("fixed.txt"), "yes\n").unwrap();
    let again = run_setup(&powershell, &flags, &seal.path, &seal.top, &seal.name, &seal.command, patience, &stop);
    assert!(matches!(again, Setup::Done { .. }), "{again:?}");
    assert_eq!(ran_lines(), 2, "it ran once more, in that folder");
    Held::after_retry(&one.admin, Stage::Setup, &again, Duration::from_secs(4));
    let done = Held::read(&one.admin).expect("held until the Thread goes on in the Worktree");
    assert!(done.steps.is_empty(), "the step that ended well is no more among those that failed");
    let folder = text(&one.folder);
    assert_eq!((done.said.as_str(), done.branch.as_str(), done.path.as_str()), ("fix the build", "cursio/fix", folder.as_str()));

    // Nothing of the other project was made, run or taken away, and the one `ran.txt` is the one in the folder of the first Worktree.
    assert_eq!(snapshot(&root.join("two")), namesake);
    let ran: Vec<String> = snapshot(&root).into_keys().filter(|name| name.ends_with("ran.txt")).collect();
    assert_eq!(ran.len(), 1, "{ran:?}");
    assert!(two.folder.is_dir());
}

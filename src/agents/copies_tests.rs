//! Two copies of one agent's program in two folders, and which of them each part of Cursio takes beside the one that the person's own shell runs. A Mac that has OpenCode 1 in a place of the home
//! that Cursio looks in first and OpenCode 2 where only the shell's PATH has it ran the first in the Thread, read the first for the Updates card and updated the first, while a Terminal pane ran the
//! second: the card said `1.19.6 -> 2.5.1` for a program that was on 2.5.1. Every program here is a stand-in that the test makes (`opencode` prints a version, the shell is a script that sets a PATH
//! and runs the last word it is given); no real agent and no real shell is started, and what the shell says is asked of the stand-in and handed to the rule as the answer that Cursio keeps (`copies::say`).
#![cfg(unix)]

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::{programs_first, stage};
use crate::vendors::VendorId;

const OLD: &str = "1.19.6";
const NEW: &str = "2.5.1";

/// The two folders, F1 in front of F2 among the folders that `agents::search_dirs` hands this test's thread: F1 stands where a home place or a folder of the system does and says `OLD`, F2 stands where
/// only the shell's PATH names it and says `NEW`. Each has an `opencode` that prints its version for any word it is given and was run once, so that the system's first look at it is not paid inside
/// a read that is given five seconds.
fn two_folders() -> (programs_first::First, programs_first::First) {
    let behind = programs_first::with(&[]);
    let first = programs_first::with(&[]);
    for (folder, version) in [(&first, OLD), (&behind, NEW)] {
        let program = stage::executable(&folder.folder().join("opencode"), format!("#!/bin/sh\necho {version}\n"));
        stage::first_run(&program);
    }
    (first, behind)
}

/// A login shell of the test's own, called `sh` so that it is asked as a POSIX shell is (`ask_shell_once`): its PATH is `path`, in that order, and it runs the last word it is given, as a shell does after `-c`.
fn shell_with_path(dir: &Path, name: &str, path: &[&Path]) -> PathBuf {
    let home = dir.join(name);
    std::fs::create_dir_all(&home).unwrap();
    let path: Vec<String> = path.iter().map(|folder| folder.display().to_string()).collect();
    let body = format!("#!/bin/sh\nPATH='{}':/usr/bin:/bin\nexport PATH\nfor script; do :; done\neval \"$script\"\n", path.join(":"));
    let shell = stage::executable(&home.join("sh"), body);
    stage::first_run(&shell);
    shell
}

/// What the shell says `command -v opencode` is: the first copy in ITS order.
fn shell_runs(shell: &Path) -> PathBuf {
    let has = ask_shell_patiently(shell, &["opencode".to_string()], Duration::from_secs(20), Duration::from_secs(30));
    assert!(has.complete(), "{has:?}");
    has.ways.get("opencode").cloned().expect("the stand-in shell has an opencode on its PATH")
}

/// The copy that each part of Cursio that reads, starts or updates an agent's program takes, by what it is called here and by the call that it makes (the same call, over the folders that the thread of
/// this test has): the card's look (`update_check::agents::candidates`), the line of OpenCode that is on the computer for a thread that may wait (`Line::asked`, which asks `opencode::here::program`; the
/// window's own `Line::here` reads where the program is from the kept answer of the folders, which takes the same copy: `kept_programs::asked_in`), the start of a Thread's adapter
/// (`acp/cli.rs` `agent_command`, which takes `on_path(&argv[0])`) and the update that Cursio runs (`workspace/agent_update.rs` `agent_update_in_place`, which takes `find(tui_binary, &dirs)`).
fn takes(dirs: &[PathBuf]) -> Vec<(&'static str, PathBuf)> {
    let card = VendorId::OpenCode.spec().tui_binary;
    vec![
        ("the card's look", crate::update_check::agents::candidates(dirs).into_iter().find(|found| found.vendor == VendorId::OpenCode).expect("the card finds a program").program),
        ("Line::asked", crate::vendors::opencode::program_here().expect("Line::asked finds a program")),
        ("the Thread's start", on_path(card)),
        ("the update run", find(card, dirs).expect("the update finds a program")),
    ]
}

/// The version that the card reads from the copy that it takes (`update_check::agents::read_again`), which is what the Updates page and the notice show as installed.
fn card_reads(dirs: &[PathBuf]) -> String {
    crate::update_check::agents::read_again(VendorId::OpenCode, dirs).expect("the stand-in says a version")
}

/// The table: for each order of the shell's PATH, what the shell runs and what each part of Cursio takes. `agents::installed` takes no copy (it says that one is there), so it has no cell in the
/// columns of the copies; it is listed so that the table is of every part that the task names.
///
/// This pin was of the order that Cursio had before the rule of `copies.rs`: every part took the first copy of its own folders and the card read `1.19.6` whatever the shell ran. It is mended to the new
/// fact: every part takes the copy that the shell runs, where it has said, and the card reads that copy's version; where it has said nothing, the order of the folders stands.
#[test]
fn every_part_of_cursio_takes_the_copy_the_shell_runs_and_the_first_of_its_own_folders_where_the_shell_has_said_nothing() {
    let scratch = Scratch::new("copies");
    let dir = scratch.create().to_path_buf();
    let (f1, f2) = two_folders();
    let (one, two) = (f1.folder().join("opencode"), f2.folder().join("opencode"));
    let dirs = search_dirs();
    assert_eq!(find("opencode", &dirs), Some(one.clone()), "F1 is in front of F2 among the folders of this thread");
    // The shell has not said: the order of Cursio's own folders stands, and a copy that the shell lacks is the one that is taken.
    for (who, took) in takes(&dirs) {
        assert_eq!(took, one, "nothing said: {who} takes the first of Cursio's folders");
    }
    assert_eq!(card_reads(&dirs), OLD, "nothing said: the card reads the first copy");
    let cases: [(&str, Vec<&Path>, &PathBuf); 3] = [
        ("the shell has only F2 on its PATH", vec![f2.folder()], &two),
        ("the shell has F2 before F1", vec![f2.folder(), f1.folder()], &two),
        ("the shell has F1 before F2", vec![f1.folder(), f2.folder()], &one),
    ];
    println!("case\tconsumer\ttakes\tshell_runs\tagree");
    for (case, path, expected) in cases {
        let shell = shell_with_path(&dir, &case.replace(' ', "-"), &path);
        let runs = shell_runs(&shell);
        assert_eq!(&runs, expected, "{case}: what the shell runs is the first copy of its own PATH");
        // What Cursio keeps of the shell's answer is the way that it gave for the program.
        let _said = copies::say(&[("opencode", runs.as_path())]);
        for (who, took) in takes(&dirs) {
            let (shows, copy) = (if took == one { "F1" } else { "F2" }, if runs == one { "F1" } else { "F2" });
            println!("{case}\t{who}\t{shows}\t{copy}\t{}", took == runs);
            assert_eq!(took, runs, "{case}: {who} takes the copy that the shell runs");
        }
        assert_eq!(card_reads(&dirs), if runs == two { NEW } else { OLD }, "{case}: the card reads the version of the copy that the shell runs");
        assert!(installed(&["opencode"], &dirs).contains("opencode"), "{case}: a copy is there, and `installed` says no more");
    }
}

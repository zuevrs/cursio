//! What the listening to a folder leaves behind when it is let go of: nothing. A listening is a handle on the folder, the thread of the system that reads what the folder
//! says, and the thread that sorts it (`start` for a project, `start_schemes` for the looks written by hand, `start_plugin` for a plugin's folder): all of them end with the
//! `Watch` that is dropped, and what the process holds comes back to what it was. A handle or a thread that stays for each project that is opened and closed is thousands in a
//! day of them. The work is done in a process of its own (the test runs itself with `--exact` and a variable that says it is the work), so that the counts, which only say how many (`testkit::process_counts`), are the work's.

use super::{start, start_plugin, start_schemes};
use crate::testkit::process_counts::counts;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// How many listenings of each kind the work makes and lets go of: a handle or a thread left for each of them is far more than the few that a process keeps for itself.
const ROUNDS: usize = 12;

/// How many more than before the counts may be once the work is over: what the system and the allocator keep for themselves, which is up to three handles more from one run to the next.
/// A listening that is not let go of is three handles and a thread, so the work's twelve of one kind that are not let go of are far over this.
const ROOM: usize = 8;

/// A folder of this test, as the system names it, with the folders of a clone in it.
fn a_clone() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-watch-leak-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".git/info")).unwrap();
    fs::create_dir_all(dir.join(".git/refs/heads")).unwrap();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    crate::os_fs::canonical(&dir).unwrap()
}

/// A listening of each kind, with a change written in the folder while it is on, and then let go of.
fn listenings_that_are_let_go_of(root: &Path) {
    for round in 0..ROUNDS {
        let (watch, woken) = start(root).expect("a clone can be listened to");
        fs::write(root.join("src").join(format!("a{round}.rs")), "fn main() {}\n").unwrap();
        std::thread::sleep(Duration::from_millis(30));
        drop(watch);
        drop(woken);
        let schemes = root.join("schemes");
        let (watch, woken, _) = start_schemes(&schemes).expect("the folder above the looks can be listened to");
        fs::write(root.join("note.txt"), format!("{round}")).unwrap();
        drop(watch);
        drop(woken);
        let (watch, woken) = start_plugin(root).expect("a plugin's folder can be listened to");
        fs::write(root.join("plugin.toml"), format!("{round}")).unwrap();
        drop(watch);
        drop(woken);
    }
}

/// The counts once the threads that the work started have had their moment to end: the turns that are waited are stretched with the machine's slack.
fn settled(files: usize, threads: usize) -> (usize, usize) {
    for _ in 0..150 * crate::testkit::slack() {
        let now = counts();
        if now.0 <= files + ROOM && now.1 <= threads + ROOM {
            return now;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    counts()
}

/// The variable that says that a process of the test below is the one that does the work.
const CHILD: &str = "CURSIO_WATCH_LEAK_CHILD";

/// The work of the test below, in a process of its own: it says `COUNTS files before after threads before after` for the work that it did.
fn the_work() {
    let root = a_clone();
    // One of each kind first, so that what a process keeps for good (the first of everything, the threads of the system's pool) is counted before and not after.
    listenings_that_are_let_go_of(&root);
    std::thread::sleep(Duration::from_millis(300));
    let (files_before, threads_before) = counts();
    listenings_that_are_let_go_of(&root);
    let (files_after, threads_after) = settled(files_before, threads_before);
    println!("COUNTS listenings {files_before} {files_after} {threads_before} {threads_after}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn listenings_that_are_let_go_of_leave_no_handle_and_no_thread() {
    if std::env::var_os(CHILD).is_some() {
        return the_work();
    }
    let module = module_path!().split_once("::").map_or(module_path!(), |(_, rest)| rest);
    let program = std::env::current_exe().expect("the test program's own path");
    let output = Command::new(program)
        .env(CHILD, "1")
        .args(["--exact", &format!("{module}::listenings_that_are_let_go_of_leave_no_handle_and_no_thread"), "--nocapture", "--test-threads=1"])
        .output()
        .expect("the test program runs itself");
    let said = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "the child failed:\n{said}\n{}", String::from_utf8_lossy(&output.stderr));
    let line = said.lines().find_map(|line| line.find("COUNTS ").map(|at| &line[at..])).unwrap_or_else(|| panic!("no counts in:\n{said}"));
    println!("{line}");
    let numbers: Vec<usize> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
    let [files_before, files_after, threads_before, threads_after] = numbers[..] else { panic!("{line}") };
    assert!(files_after <= files_before + ROOM, "{line}: handles were left by {ROUNDS} listenings of each kind that were let go of");
    assert!(threads_after <= threads_before + ROOM, "{line}: threads were left by {ROUNDS} listenings of each kind that were let go of");
}

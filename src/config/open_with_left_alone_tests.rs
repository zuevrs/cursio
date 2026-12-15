//! What the program that opens a file leaves of itself once it has ended (`open_with`): nothing. It is started and nobody asks after it, and a start that drops its `Child` leaves the
//! program as a dead entry in the system's list for as long as the window lives, one for each file that a person opens.
//!
//! The count is made in a program of its own, this test program started again, where nothing else starts programs (`--exact`): in a run of many tests at once the children of the program
//! are the work of all of them.

use super::*;

/// Set in the child: the folder that it opens its files in.
const CHILD: &str = "CURSIO_OPEN_WITH_CHILD";
const CHILD_TEST: &str = "config::open_with_left_alone_tests::a_child_opens_files_when_the_test_that_started_it_asks";

/// What a child that is this test program does when `CURSIO_OPEN_WITH_CHILD` is set: opens twenty files with a program that ends at once, waits, and says how many of the programs that it
/// started are dead entries. It does nothing in a plain run of the tests.
#[test]
fn a_child_opens_files_when_the_test_that_started_it_asks() {
    let Some(folder) = std::env::var_os(CHILD) else { return };
    let path = std::path::Path::new(&folder).join("settings.toml");
    for _ in 0..20 {
        open_with(std::path::Path::new("/usr/bin/true"), &path).expect("the program that opens the file is started");
    }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let me = std::process::id() as crate::os_process::Pid;
    let dead = crate::procinfo::children_of(me).into_iter().filter(|number| crate::procinfo::is_zombie(*number)).count();
    println!("DEAD_ENTRIES\t{dead}");
}

#[test]
fn the_program_that_opens_a_file_does_not_stay_as_a_dead_entry_when_it_has_ended() {
    let folder = crate::testkit::scratch::fresh("open-with");
    let output = std::process::Command::new(std::env::current_exe().expect("this program has a path"))
        .args(["--exact", CHILD_TEST, "--nocapture", "--test-threads=1"])
        .env(CHILD, &folder)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("this test program starts again");
    let said = String::from_utf8_lossy(&output.stdout);
    // The harness writes `test NAME ... ` on the line before what the test says, so the mark is looked for within the line.
    let dead: usize = said
        .lines()
        .find_map(|line| line.split_once("DEAD_ENTRIES\t")?.1.trim().parse().ok())
        .unwrap_or_else(|| panic!("the child said how many; it said:\n{said}{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(dead, 0, "{dead} of the twenty programs that opened a file are still in the list as dead entries");
}

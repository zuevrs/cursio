//! Where `ssh_hosts` looks for the files of ssh (b839): in the home of the test's thread, never in the `HOME` of the process.
//!
//! A window test runs in a home of its own (`probe::lock_window` pins an empty one, b644), and the names that ssh knows are read out of the way of
//! the window into what is kept for the whole process. They were read from the `HOME` of the process, so the first test of a gate's process that
//! let the read finish put the names of the Mac that runs the gate (a developer's Mac has dozens in `~/.ssh`) where every later page of the
//! computers took them from: two rows of chips more, and `a_page_whose_rows_all_fit_has_nothing_to_scroll_at_640_900_and_1000_points` went 112
//! points down in the gates of r178 to r181 and passed alone, where nothing had been read.

use super::*;
use crate::testkit::home::ThrowawayHome;

#[test]
fn the_names_ssh_knows_are_read_from_the_home_of_the_test_and_not_from_the_home_of_the_process() {
    let home = ThrowawayHome::new("ssh-names");
    let ssh = home.path().join(".ssh");
    std::fs::create_dir_all(&ssh).expect("a .ssh folder in the home");
    std::fs::write(ssh.join("config"), "Host pinned-box\n  HostName 10.9.9.9\n").expect("a config");
    std::fs::write(ssh.join("known_hosts"), "pinned.example.org ssh-ed25519 AAAA\n").expect("a known_hosts");
    let found = ssh_hosts();
    let names: Vec<&str> = found.iter().map(|host| host.name.as_str()).collect();
    assert_eq!(names, ["pinned-box", "pinned.example.org"], "the names of the home that the test runs in, and no others");
}

#[test]
fn a_home_that_holds_no_ssh_files_gives_no_names_whatever_the_process_home_holds() {
    let _home = ThrowawayHome::new("ssh-none");
    assert!(ssh_hosts().is_empty(), "an empty home has no names: {:?}", ssh_hosts());
}

//! The names that the page of the computers offers from ssh are those of the home the test runs in, never those of the Mac that runs it (b839).
//!
//! What is kept of them is one for the whole process: a page that fits at 640 points went 112 points down in a gate when an earlier test of its
//! process had let the read of the Mac's own `~/.ssh` finish. `machines::ssh_hosts` asks `procinfo::home()` now, which a window test pins.

use super::welcome_settings::narrow;
use super::*;
use crate::testkit::home::ThrowawayHome;

/// A test is given no names of ssh's by default (b877: `machines::set_test_ssh_hosts`, so that a page that the names lay out is the same on every Mac),
/// and these two tests are about the names that the files of a HOME give: they ask the home, as a person's window does (`None`), and give the thread
/// its default back when they end, pass or fail, as `machines::ssh_seam_tests` does.
struct AsksTheHome;

impl AsksTheHome {
    fn new() -> Self {
        crate::machines::set_test_ssh_hosts(None);
        Self
    }
}

impl Drop for AsksTheHome {
    fn drop(&mut self) {
        crate::machines::set_test_ssh_hosts(Some(Vec::new()));
    }
}

#[gpui_kit::test]
fn the_computers_page_offers_the_names_of_the_home_it_runs_in_and_not_those_of_the_mac(cx: &mut TestAppContext) {
    let _asks = AsksTheHome::new();
    // A home of the test's own, taken before the window is opened, is the one that `lock_window` keeps.
    let home = ThrowawayHome::new("ssh-page");
    let ssh = home.path().join(".ssh");
    std::fs::create_dir_all(&ssh).expect("a .ssh folder in the home");
    std::fs::write(ssh.join("config"), "Host pinned-box\n  HostName 10.9.9.9\n").expect("a config");
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    // The read that the window asks for when it opens is done, as another test of the process would leave it.
    cx.run_until_parked();
    // MENDED to the new fact: the names stand in the form that adds a computer, and the form is behind the button under the list, so the button is pressed first.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.machine_form_open(window, cx))).expect("the window is open");
    let boxes = narrow(cx, handle, 1000.0, 900.0);
    assert!(boxes.has("ssh-host-pinned-box"), "the name of the config of the test's home is offered; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

/// The test above leaves its name in what the process keeps, and so does any test that opens a settings window and lets the read finish: the
/// next window test must not begin with it, so `probe::lock_window` lets go of what was kept (the one place where a window test starts).
#[test]
fn a_window_test_begins_with_no_names_kept_by_a_window_test_before_it() {
    let _asks = AsksTheHome::new();
    {
        let _before = crate::probe::lock_window();
        let ssh = crate::procinfo::home().expect("the home that the lock pins").join(".ssh");
        std::fs::create_dir_all(&ssh).expect("a .ssh folder in the home");
        std::fs::write(ssh.join("config"), "Host kept-box\n").expect("a config");
        assert_eq!(crate::machines::read_ssh_hosts().len(), 1, "the read keeps the name of the home it ran in");
        assert_eq!(crate::machines::ssh_hosts_kept().len(), 1);
    }
    let _after = crate::probe::lock_window();
    assert!(crate::machines::ssh_hosts_kept().is_empty(), "what a test before it read is not what this one starts with");
}

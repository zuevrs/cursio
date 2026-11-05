//! What the window is told of ssh's names in a test: none unless the test says some, so that a page or a list that the names lay out is the same on every
//! Mac and in every run (b877 was the Settings page; the palette has a row for each name once its line says `ssh`).

use super::*;

/// Gives the test thread back its default (no names) when the test ends, pass or fail: the next test that runs on the thread starts as every one does.
struct NamesBack;

impl Drop for NamesBack {
    fn drop(&mut self) {
        set_test_ssh_hosts(Some(Vec::new()));
    }
}

#[test]
fn a_test_is_given_no_names_and_so_is_the_palette_that_is_made_of_them() {
    let _back = NamesBack;
    assert_eq!(test_ssh_hosts(), Some(Vec::new()), "a test that said nothing has no names");
    assert!(ssh_hosts_kept().is_empty(), "the names in ~/.ssh of the Mac that runs the test are not the test's");
    assert!(crate::palette::ssh_rows(&ssh_hosts_kept(), &[]).is_empty(), "so the palette has no row of the computers that the Mac knows");
}

#[test]
fn names_that_a_test_gives_come_back_and_the_palette_has_a_row_for_each() {
    let _back = NamesBack;
    set_test_ssh_hosts(Some(vec![SshHost::named("stand-in-box", Found::Config), SshHost::named("other-box", Found::KnownHosts)]));
    let names: Vec<String> = ssh_hosts_kept().into_iter().map(|host| host.name).collect();
    assert_eq!(names, ["stand-in-box", "other-box"]);
    let rows = crate::palette::ssh_rows(&ssh_hosts_kept(), &[]);
    let titles: Vec<&str> = rows.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(titles, ["Connect to stand-in-box", "Connect to other-box"]);
}

#[test]
fn a_thread_that_no_test_has_touched_starts_with_none_and_a_test_may_ask_the_mac() {
    let _back = NamesBack;
    std::thread::spawn(|| assert_eq!(test_ssh_hosts(), Some(Vec::new()), "the thread of a background read has none either")).join().unwrap();
    set_test_ssh_hosts(None);
    assert_eq!(test_ssh_hosts(), None, "None is how a test asks the Mac, as a person's window does");
}

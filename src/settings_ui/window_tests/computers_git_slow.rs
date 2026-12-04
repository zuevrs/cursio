//! The one quiet line at the end of the page of the computers when git has been much slower than the size of the projects needs (`git_pace`): it is an `Item::About` that a PC draws last and only
//! while git is slow, that a Mac does not draw, and that is not a setting (nothing in it writes anything). What counts as slow is the tests of `git_pace`.

use super::mac_only_rows::PretendWindows;
use super::*;
use crate::settings_ui::page_words::GIT_SLOW;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// How many of the items of the page are the line about git, and whether the page ends with it.
fn about_git(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (usize, bool) {
    let line = tr!(GIT_SLOW);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.computers_items(window, cx);
            (items.iter().filter(|item| matches!(item, Item::About(words) if *words == line)).count(), matches!(items.last(), Some(Item::About(words)) if *words == line))
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn on_a_pc_the_page_of_the_computers_ends_with_one_line_about_git_while_git_is_slow_and_has_none_otherwise(cx: &mut TestAppContext) {
    for config in [Config::default(), Config { machines: vec![machine("devbox", "me@devbox")], ..Config::default() }] {
        let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
        let _windows = PretendWindows::on();
        crate::testkit::git_pace::tell(None);
        assert_eq!(about_git(cx, handle, &view), (0, false), "git is not slow: the page of {} computers has no line", config.machines.len());
        crate::testkit::git_pace::tell(Some(4.5));
        assert_eq!(about_git(cx, handle, &view), (1, true), "git is slow: one line, last, on the page of {} computers", config.machines.len());
        crate::testkit::git_pace::tell(None);
        assert_eq!(about_git(cx, handle, &view), (0, false), "git is quick again: the line is gone");
    }
}

#[gpui_kit::test]
fn a_mac_has_no_line_about_git_however_slow_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    crate::testkit::git_pace::tell(Some(9.0));
    assert_eq!(about_git(cx, handle, &view), (0, false));
    crate::testkit::git_pace::tell(None);
}

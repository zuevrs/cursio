//! The Terminal tab that `Set up in a Terminal tab` opens is followed to the end of its command, and the Computer it was opened for is asked again (`SettingsView::computer_set_up_ended`,
//! told by the shell when the tab says so: `WorkspaceEvent::SetUpEnded`). Until then the row went on saying what had sent the person to the tab, after the login was made, until `Check`
//! was found. The ask is the one that `Check` makes (`try_machine`). Nothing is reached: ssh is a stand-in of the test's own, which says the same thing it said before.

use super::*;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// How the Computer of this name stands in the window now, if it stands at all.
fn standing_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> Option<Standing> {
    cx.update(|cx| view.read(cx).standing.get(name).cloned())
}

/// What the shell tells the page when the command typed into the tab that sets the Computer `name` up has ended.
fn set_up_ended(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.computer_set_up_ended(name, cx))).expect("the window is open");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_end_of_the_set_up_command_asks_that_computer_again_once_and_its_row_says_what_came_back(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("denied", "me@denied"), machine("other", "me@other")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    // The row says what sent the person to the tab: a login that ssh could not make by itself.
    let sent_to_the_tab = Standing::Failed(remote::explain("me@denied: Permission denied (publickey).", "me@denied"));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert("denied".into(), sent_to_the_tab.clone());
            cx.notify();
        });
    })
    .expect("the window is open");
    let before = cx.update(|cx| view.read(cx).describe_computer_lines().unwrap_or_default());

    // Ssh is what the test says it is, and says something else now: the host does not answer at all.
    let programs = crate::testkit::computers::Stand::new("computers-set-up-ends");
    let ssh = programs.ssh_looked_at("ssh", "echo 'ssh: connect to host denied port 22: Connection refused' >&2\nexit 255");
    let _in_the_place_of_ssh = crate::testkit::remote::program_in_test(&ssh);

    set_up_ended(cx, handle, &view, "denied");
    assert_eq!(standing_of(cx, &view, "denied"), Some(Standing::Trying), "the Computer is being asked at once, as the press of Check asks it");
    assert_eq!(standing_of(cx, &view, "other"), None, "and a Computer that no tab was opened for is not asked");
    let asking = cx.update(|cx| view.read(cx).describe_computer_lines().unwrap_or_default());
    assert_ne!(asking, before, "the row no longer says what sent the person to the tab while the answer is awaited");

    cx.run_until_parked();
    let after = standing_of(cx, &view, "denied");
    assert!(matches!(after, Some(Standing::Failed(_))), "the answer is what stands: {after:?}");
    assert_ne!(after, Some(sent_to_the_tab), "and it is what ssh said now, not what it said before");
    assert_eq!(standing_of(cx, &view, "other"), None, "the other Computer was never asked");
}

#[gpui_kit::test]
fn a_set_up_that_ends_for_a_computer_that_is_not_on_the_list_or_is_being_asked_asks_nothing(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    // A name that is not on the list: the Computer was removed while the tab was open.
    set_up_ended(cx, handle, &view, "nobody");
    assert_eq!(standing_of(cx, &view, "nobody"), None, "a Computer that is not on the list is not asked");
    // A Computer that is being asked already is not asked a second time.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert("studio".into(), Standing::Installing);
            cx.notify();
        });
    })
    .expect("the window is open");
    set_up_ended(cx, handle, &view, "studio");
    assert_eq!(standing_of(cx, &view, "studio"), Some(Standing::Installing), "what is being done to it is left to end first");
}

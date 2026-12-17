//! The shells of a PC as lines of the menu of the `+` (b2507): a line for each under the profiles and over the other kind of tab, and a press on one opens a Terminal tab that
//! runs the shell (`shell_tab_tests.rs` has the palette's side). A PC that has none has the menu it had, and a window on another computer lists none of this PC's.
use super::plus_door_tests::{right_press, top_of, two_tabs};
use super::popover_kit::{click, drawn};
use super::profile_tab::NoProgramsOnPath;
use super::shell_tab::ShellsOnThisPc;
use super::shell_tab_tests::{four, front, tabs};
use super::*;
use crate::config::{NewTabOpens, TabsLayout};
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_shells_stand_in_the_menu_of_the_plus_under_the_profiles_and_over_the_other_kind_of_tab(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let root = Scratch::new("shell-tab-menu");
    root.create();
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    let profiles = Config::parse("[[profile]]\nname = \"Review\"\nagent = \"claude\"\n").expect("a profile that is right").profiles;
    workspace.update(cx, |ws, _| ws.config.profiles = profiles);
    let shells = four(&root);
    let _on = ShellsOnThisPc::new(shells.clone());
    right_press(cx, handle, "new-tab");
    assert_eq!(
        drawn(cx, handle, "closed-menu"),
        [
            "closed-menu",
            "closed-menu-assistant",
            "closed-menu-customize",
            "closed-menu-join",
            "closed-menu-none",
            "closed-menu-profile-0",
            "closed-menu-shell-0",
            "closed-menu-shell-1",
            "closed-menu-shell-2",
            "closed-menu-shell-3",
            "closed-menu-terminal"
        ],
        "a line for each shell"
    );
    assert!(top_of("closed-menu-profile-0") < top_of("closed-menu-shell-0"), "under the profiles");
    for (before, after) in [(0, 1), (1, 2), (2, 3)] {
        assert!(top_of(&format!("closed-menu-shell-{before}")) < top_of(&format!("closed-menu-shell-{after}")), "in the order of the list");
    }
    assert!(top_of("closed-menu-shell-3") < top_of("closed-menu-terminal"), "over the other kind of tab");
    assert!(top_of("closed-menu-terminal") < top_of("closed-menu-join") && top_of("closed-menu-join") < top_of("closed-menu-customize"), "Join and Customize view are still under them");
    // A press on the line of Git Bash opens a tab that runs it, and the menu goes.
    click(cx, handle, "closed-menu", "closed-menu-shell-3");
    cx.run_until_parked();
    assert_eq!(tabs(cx, &workspace), 3, "the line opens a tab");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "and the menu is gone");
    assert_eq!(front(cx, &workspace), Some(Some(shells[3].words())), "it runs Git Bash with its login words");
}

#[gpui_kit::test]
fn a_pc_with_no_shell_to_list_has_the_menu_of_the_plus_it_had(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    right_press(cx, handle, "new-tab");
    assert_eq!(drawn(cx, handle, "closed-menu"), ["closed-menu", "closed-menu-assistant", "closed-menu-customize", "closed-menu-join", "closed-menu-none", "closed-menu-terminal"]);
}

#[gpui_kit::test]
fn a_window_on_another_computer_has_no_line_for_the_shells_of_this_pc(cx: &mut TestAppContext) {
    let root = Scratch::new("shell-tab-menu-far");
    root.create();
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    let _on = ShellsOnThisPc::new(four(&root));
    workspace.update(cx, |ws, _| ws.machine = Some("far".to_string()));
    right_press(cx, handle, "new-tab");
    let lines = drawn(cx, handle, "closed-menu");
    assert!(lines.contains(&"closed-menu-terminal".to_string()), "the menu is open: {lines:?}");
    assert!(lines.iter().all(|line| !line.starts_with("closed-menu-shell-")), "the shells there are that computer's: {lines:?}");
}

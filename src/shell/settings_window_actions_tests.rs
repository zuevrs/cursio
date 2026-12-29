//! What the actions of the settings window do to the windows (his A1148c; the table of the twelve in the pack's `zone.md`). The settings are a window beside the first one, so an action
//! that shows its result there leaves the settings window where it is and brings the first window forward (`Shell::show_in_main`); asked from the sheet of Customize, which covers the first
//! window, it puts the sheet away first. Where each of the twelve is tried:
//! - `CustomizeButtons`, `OpenMachine`, `StartChat`, `TypeInNewTab`, `SetUpComputer`, `SetUpForward` and `OpenAgentSheet`: here, in the windows, with stand-ins that start nothing;
//! - `OpenCustomize` and `OpenCustomizeFor`: `workspace::customize_doors_tests`; `ChooseScene`: `shell::scene_tests`; `EditLook`, `NewLook` and `ReviewLook`: `shell::theme_editor_tests`;
//! - `PointAtScreen`, `OpenPath`, `Plugin(New)` and `Import` would frame the screen, open a file, start a chat or read the files of other terminals: they are tried by the source of their arms
//!   (`the_arms_that_show_something_in_the_first_window_bring_it_forward_first`);
//! - `QuitAndEnd` and `EndAndOpenAgain` would quit the program. They are the yes of a question that a row of the settings put, so nothing is said in the first window and it does not come forward
//!   (MENDED to the new fact: `QuitAndEnd` used to bring it forward for the window's own second question): the source of their arms says so (`the_arms_that_answer_a_row_leave_the_front_with_the_settings_window`);
//! - `UpdateAgent` runs the update in place, so the first window comes forward only where the row sends the person to a Terminal (`the_update_arm_brings_the_first_window_forward_only_for_the_terminal_way`).
//!
//! The shell is GPUI's test platform over a session that is closed; no agent runs.

use super::settings_window_tests::{Opened, ask, bring_the_first_window_forward, in_front, open_the_settings, open_view, opened, settle, tell, the_window, windows};
use super::*;
use crate::chrome_buttons::Place;
use crate::settings_ui::{CustomizeStand, SettingsEvent};
use crate::vendors::VendorId;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// How many tabs the first window has.
fn tabs(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).tab_count_for_test())
}

/// Whether the sheet of Customize is open.
fn sheet_open(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.customize_view().is_some())
}

/// What the sheet of Customize tells the shell.
fn tell_from_the_sheet(cx: &mut TestAppContext, o: &Opened, event: SettingsEvent) {
    let sheet = o.shell.read_with(cx, |shell, _| shell.customize_view()).expect("the sheet is open");
    cx.update(|cx| sheet.update(cx, |_, cx| cx.emit(event)));
    settle(cx, o);
}

/// Whether a control of this name is drawn by the first window now, as a script finds it: the frame is drawn, what was noted is dropped, and the frame is drawn again (only the first window draws
/// the lists that these tests look for, and a window test opens no frame of the harness, so the names carry no window).
fn drawn_in_the_first_window(cx: &mut TestAppContext, o: &Opened, name: &str) -> bool {
    cx.update_window(o.handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget_named(name);
        window.render_frame(cx);
    })
    .expect("the window is open");
    crate::probe::centre(name).is_some()
}

/// The settings are open in their window, which is in front, and the first window is behind it.
fn settings_in_front(cx: &mut TestAppContext, o: &Opened) -> (gpui_kit::AnyWindowHandle, gpui_kit::EntityId) {
    open_the_settings(cx, o);
    let window = the_window(cx).expect("the settings have a window");
    assert_eq!(in_front(cx), Some(window), "the settings window is in front");
    (window, open_view(cx, o).expect("the settings are open").entity_id())
}

/// What an action that shows its result in the first window leaves: the settings window is the very one that was open, with the same view and no second window, and the first window is the
/// one in front.
fn stayed_open_and_the_first_window_is_in_front(cx: &mut TestAppContext, o: &Opened, was: (gpui_kit::AnyWindowHandle, gpui_kit::EntityId), what: &str) {
    assert_eq!(the_window(cx), Some(was.0), "{what}: the settings window is the one that was open");
    assert_eq!(open_view(cx, o).map(|view| view.entity_id()), Some(was.1), "{what}: with the same view");
    assert_eq!(windows(cx), 2, "{what}: and there is no other window");
    assert_eq!(in_front(cx), Some(o.handle), "{what}: the first window came forward to show it");
}

#[gpui_kit::test]
fn an_action_that_starts_a_tab_shows_it_in_the_first_window_and_leaves_the_settings_open(cx: &mut TestAppContext) {
    let o = opened(cx);
    let was = settings_in_front(cx, &o);
    let events = [
        ("StartChat", SettingsEvent::StartChat("echo from-the-settings".into())),
        ("TypeInNewTab", SettingsEvent::TypeInNewTab("echo typed-in-a-tab".into())),
        ("SetUpComputer", SettingsEvent::SetUpComputer { name: "studio".into(), line: "echo typed-for-a-computer".into() }),
        ("SetUpForward", SettingsEvent::SetUpForward { name: "studio".into(), line: "echo typed-for-a-forward".into(), local: 4981, remote: 3000 }),
        ("OpenAgentSheet", SettingsEvent::OpenAgentSheet(VendorId::Omp, "echo the-sheet-of-an-agent".into())),
    ];
    for (name, event) in events {
        let before = tabs(cx, &o);
        tell(cx, &o, event);
        assert_eq!(tabs(cx, &o), before + 1, "{name} opens a tab in the first window");
        stayed_open_and_the_first_window_is_in_front(cx, &o, was, name);
        // The window is put behind again, as a click on the settings window does it, for the next one.
        let settings = was.0;
        cx.update_window(settings, |_, window, _| window.activate_window()).expect("the window is open");
        settle(cx, &o);
        assert_eq!(in_front(cx), Some(settings), "{name}: the settings window is in front again");
    }
}

#[gpui_kit::test]
fn the_row_of_buttons_opens_its_list_over_the_first_window_and_leaves_the_settings_open(cx: &mut TestAppContext) {
    let o = opened(cx);
    let was = settings_in_front(cx, &o);
    for (place, line) in [(Place::Bar, "customize-reset-bar"), (Place::Pane, "customize-reset-pane")] {
        assert!(!drawn_in_the_first_window(cx, &o, line), "{line}: the list is not drawn before the row is pressed");
        tell(cx, &o, SettingsEvent::CustomizeButtons(place));
        assert!(drawn_in_the_first_window(cx, &o, line), "the list of the {place:?} buttons is drawn in the first window");
        stayed_open_and_the_first_window_is_in_front(cx, &o, was, line);
        let settings = was.0;
        cx.update_window(settings, |_, window, _| window.activate_window()).expect("the window is open");
        settle(cx, &o);
    }
}

#[gpui_kit::test]
fn a_computer_that_is_not_known_opens_nothing_and_still_brings_the_first_window_forward_and_leaves_the_settings_open(cx: &mut TestAppContext) {
    let o = opened(cx);
    let was = settings_in_front(cx, &o);
    tell(cx, &o, SettingsEvent::OpenMachine("a computer that is not on the list".into()));
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.list.len()), 1, "nothing was connected: the list has only this Mac");
    stayed_open_and_the_first_window_is_in_front(cx, &o, was, "OpenMachine");
}

#[gpui_kit::test]
fn an_action_asked_by_the_sheet_puts_the_sheet_away_and_shows_its_result_in_the_first_window(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("actions-from-the-sheet");
    let o = opened(cx);
    // The sheet is over the first window, which is the one in front while a person works in the sheet (a test window has to be told: nothing is in front of a platform that has only
    // been opened).
    bring_the_first_window_forward(cx, &o);
    let events = [
        ("StartChat", SettingsEvent::StartChat("echo from-the-sheet".into())),
        ("OpenAgentSheet", SettingsEvent::OpenAgentSheet(VendorId::Omp, "echo the-sheet-of-an-agent".into())),
        ("CustomizeButtons", SettingsEvent::CustomizeButtons(Place::Bar)),
        ("OpenMachine", SettingsEvent::OpenMachine("a computer that is not on the list".into())),
    ];
    for (name, event) in events {
        ask(cx, &o, |shell, window, cx| shell.open_customize(None, None, window, cx));
        assert!(sheet_open(cx, &o), "{name}: the sheet is open");
        assert!(the_window(cx).is_none(), "{name}: and there is no window of the settings: the sheet is not one");
        tell_from_the_sheet(cx, &o, event);
        assert!(!sheet_open(cx, &o), "{name}: the sheet covers the window that shows the result, so it is put away");
        assert_eq!(in_front(cx), Some(o.handle), "{name}: the first window is in front");
        assert_eq!(windows(cx), 1, "{name}: and no window was made for it");
    }
}

#[gpui_kit::test]
fn an_action_asked_by_the_settings_window_leaves_the_sheet_alone_when_it_is_open_too(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("actions-beside-the-sheet");
    let o = opened(cx);
    let was = settings_in_front(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.open_customize(None, None, window, cx));
    assert!(sheet_open(cx, &o) && the_window(cx) == Some(was.0), "the sheet over the first window and the settings window beside it");
    bring_the_first_window_forward(cx, &o);
    let before = tabs(cx, &o);
    tell(cx, &o, SettingsEvent::StartChat("echo from-the-settings".into()));
    assert_eq!(tabs(cx, &o), before + 1, "the settings window's action still opens its tab");
    assert!(the_window(cx) == Some(was.0) && open_view(cx, &o).is_some(), "the settings window stays open");
}

/// The text of the arm of `SettingsEvent::NAME` in `Shell::on_settings`: from its first line up to the next arm.
fn arm_of(source: &str, name: &str) -> String {
    let start = source.find("fn on_settings(").expect("`on_settings` is in shell.rs");
    let end = source[start..].find("fn show_in_main(").expect("`show_in_main` follows it") + start;
    let body = &source[start..end];
    let at = body.find(&format!("SettingsEvent::{name}")).unwrap_or_else(|| panic!("`on_settings` has no arm for `{name}`"));
    let rest = &body[at..];
    // The next arm begins at the indent of this one: a line of its own that starts `SettingsEvent::`.
    let next = rest.match_indices("\n            SettingsEvent::").map(|(ix, _)| ix).find(|ix| *ix > 0).unwrap_or(rest.len());
    rest[..next].to_string()
}

#[test]
fn the_arms_that_show_something_in_the_first_window_bring_it_forward_first() {
    let source = crate::testkit::tree::read("src/shell.rs");
    for name in [
        "ChooseScene",
        "PointAtScreen",
        "CustomizeButtons",
        "OpenMachine",
        "StartChat",
        "SetUpComputer",
        "SetUpForward",
        "OpenAgentSheet",
        "OpenPath",
        "Import",
        "EditLook",
        "NewLook",
        "ReviewLook",
        "Plugin",
    ] {
        let arm = arm_of(source, name);
        assert!(arm.contains("show_in_main(from_sheet"), "`{name}` shows its result in the first window, so it brings it forward and puts the sheet away: {arm}");
    }
}

/// MENDED to the new fact: `QuitAndEnd` used to be in the list above, because the first window said its own second question (`Do it again to confirm`) and had to be where it could be read. The yes of
/// a row of the settings is the answer, the window asks nothing more (`EndAsked`), and what is happening is said by the row, where the person is looking: so the first window stays as it is, and the
/// two arms end in the one function, once the row has drawn.
#[test]
fn the_arms_that_answer_a_row_leave_the_front_with_the_settings_window() {
    let source = crate::testkit::tree::read("src/shell.rs");
    for (name, how) in [("QuitAndEnd", "EndAsked::Answered"), ("EndAndOpenAgain", "EndAsked::AnsweredToOpenAgain")] {
        let arm = arm_of(source, name);
        assert!(!arm.contains("show_in_main") && !arm.contains("activate_window"), "`{name}` is answered where the row is: the settings window keeps the front: {arm}");
        assert!(arm.contains(&format!("end_once_the_row_drew({how}, window, cx)")), "`{name}` does not end in the one function with its answered mode: {arm}");
    }
}

/// The Agents page's `Update` runs the line where it is pressed and the row says how it goes: a window that came forward for it would take the front from the page for nothing. Only
/// the Terminal's way (the row says that the update needs the person) shows a tab, so only there does the first window come forward.
#[test]
fn the_update_arm_brings_the_first_window_forward_only_for_the_terminal_way() {
    let arm = arm_of(crate::testkit::tree::read("src/shell.rs"), "UpdateAgent");
    let at = |needle: &str| arm.find(needle).unwrap_or_else(|| panic!("the `UpdateAgent` arm has no `{needle}`: {arm}"));
    assert!(at("agent_update_opens_a_tab") < at("show_in_main(from_sheet"), "the first window comes forward only after the arm has asked whether a tab is to be shown: {arm}");
}

#[test]
fn an_arm_that_changes_the_settings_only_does_not_take_the_front_from_the_settings_window() {
    let source = crate::testkit::tree::read("src/shell.rs");
    for name in [
        "OpenFile",
        "Pick",
        "PickForProject",
        "ResetForProject",
        "Recording",
        "RailMiddle",
        "AllowVoice",
        "ReconnectMachine",
        "TrustedLinksChanged",
        "CheckForUpdates",
        "UsageMonth",
        "TryLook",
        "TestNotification",
        "PlayTone",
        "ForgetAllowed",
    ] {
        let arm = arm_of(source, name);
        assert!(!arm.contains("show_in_main") && !arm.contains("activate_window"), "`{name}` changes things where they are changed: the settings window keeps the front: {arm}");
    }
}

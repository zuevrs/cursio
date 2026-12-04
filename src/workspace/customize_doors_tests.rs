//! The doors to Customize that the window itself has (`build172_customize_one_place`, C6): the action of the app's menu, the palette's five rows,
//! the settings' own door at the head of the Agents page, and the sheet that they open: put away by the same door once more or by Escape, and leading on to a page of the settings
//! when a row's door asks for one. The sheet is over the first window and the settings are a window beside it (his A1148c), so the two may be open together, and the settings' own door
//! brings the first window forward to show the sheet. The shell is GPUI's test platform over a session that is closed (as in `settings_toggle_tests`); the files that the sheet reads
//! are a throwaway home's, never the home of the person who runs the test, and no agent runs.

use super::settings_toggle_tests::{Opened, opened, press, settings_open, settle};
use super::*;
use crate::actions::OpenCustomize;
use crate::settings_ui::{CustomizeStand, Place, SettingsEvent};
use gpui_kit::TestAppContext;

/// What the settings window says of itself.
fn says(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().map(|view| view.read(cx).describe(cx)).unwrap_or_default())
}

/// What the sheet of Customize says of itself.
fn sheet_says(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.customize_view().map(|view| view.read(cx).describe(cx)).unwrap_or_default())
}

fn is_the_sheet(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, cx| shell.customize_view().is_some_and(|view| view.read(cx).is_sheet()))
}

/// A command of the palette, run in the window in front, as its row does: the first window is the one that is in front when a person uses the palette.
fn run(cx: &mut TestAppContext, o: &Opened, command: Command) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle
        .update(cx, |_, window, cx| {
            window.activate_window();
            local.update(cx, |workspace, cx| workspace.run_command(command, window, cx))
        })
        .expect("the window is open");
    settle(cx, o);
}

/// What the settings window tells the window, as the view's own events do.
fn tell(cx: &mut TestAppContext, o: &Opened, event: SettingsEvent) {
    let view = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    cx.update(|cx| view.update(cx, |_, cx| cx.emit(event)));
    settle(cx, o);
}

/// What the sheet of Customize tells the window.
fn tell_from_the_sheet(cx: &mut TestAppContext, o: &Opened, event: SettingsEvent) {
    let view = o.shell.read_with(cx, |shell, _| shell.customize_view()).expect("the sheet is open");
    cx.update(|cx| view.update(cx, |_, cx| cx.emit(event)));
    settle(cx, o);
}

/// Whether the first window is the one in front.
fn first_is_in_front(cx: &mut TestAppContext, o: &Opened) -> bool {
    cx.read(|cx| cx.active_window()) == Some(o.handle)
}

#[gpui_kit::test]
fn the_action_of_the_menu_opens_the_sheet_and_the_same_door_once_more_puts_it_away(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("doors-action");
    let o = opened(cx);
    cx.dispatch_action(o.handle, OpenCustomize);
    settle(cx, &o);
    assert!(is_the_sheet(cx, &o) && !settings_open(cx, &o), "the action opens the sheet, and no window of the settings");
    let seen = sheet_says(cx, &o);
    assert!(seen.contains("page: customize") && seen.contains("customize sheet: yes"), "{seen}");
    cx.dispatch_action(o.handle, OpenCustomize);
    settle(cx, &o);
    assert!(!is_the_sheet(cx, &o), "the same door once more puts it away, as the settings' key does");
    cx.dispatch_action(o.handle, OpenCustomize);
    settle(cx, &o);
    assert!(is_the_sheet(cx, &o), "and once more opens it");
    press(cx, &o, "escape");
    assert!(!is_the_sheet(cx, &o), "Escape puts it away when nothing in it is nearer");
}

#[gpui_kit::test]
fn each_row_of_the_palette_opens_the_sheet_on_its_pill_and_the_one_with_none_on_the_first_that_was_left_open(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("doors-palette");
    let o = opened(cx);
    // The four that name a pill: the sheet is opened on it, and a second one, with the sheet open, moves it (it does not shut it).
    for (command, pill) in [(Command::CustomizeSkills, "skills"), (Command::CustomizeServers, "servers"), (Command::CustomizeRules, "rules"), (Command::CustomizeHooks, "hooks")] {
        run(cx, &o, command);
        assert!(is_the_sheet(cx, &o), "{command:?} opens the sheet");
        let seen = sheet_says(cx, &o);
        assert!(seen.contains(&format!("customize pill: {pill}")), "{command:?}: {seen}");
    }
    // `Customize agents...` names none: with the keyboard in the sheet it is the door once more.
    run(cx, &o, Command::OpenCustomize);
    assert!(!is_the_sheet(cx, &o), "the row with no pill is the same door as the action");
    run(cx, &o, Command::OpenCustomize);
    assert!(is_the_sheet(cx, &o) && sheet_says(cx, &o).contains("customize pill: skills"), "and it opens on the first pill");
    // The titles are the ones that were asked for.
    let titles: Vec<&str> = [Command::OpenCustomize, Command::CustomizeSkills, Command::CustomizeServers, Command::CustomizeRules, Command::CustomizeHooks]
        .iter()
        .map(|command| command.title())
        .collect();
    assert_eq!(titles, ["Customize agents\u{2026}", "Customize: skills", "Customize: MCP", "Customize: rules", "Customize: hooks"]);
}

// Changed with A1148c (the settings are a window of their own): the sheet stays a sheet over the first window and the settings are a window beside it, so they are no longer "in one place,
// never beside each other" and the key of the settings no longer "swaps" them: each is open or not by its own door, and the settings' own door to the sheet brings the first window forward.
#[gpui_kit::test]
fn the_sheet_is_over_the_first_window_and_the_settings_are_a_window_beside_it_so_both_can_be_open(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("doors-place");
    let o = opened(cx);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o), "the settings");
    run(cx, &o, Command::CustomizeRules);
    assert!(is_the_sheet(cx, &o) && settings_open(cx, &o), "the sheet is open over the first window, and the settings window stays open beside it");
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o) && is_the_sheet(cx, &o), "the key of the settings brings their window forward and leaves the sheet where it is");
    // Put the sheet away: the button at the head of the Agents page asks for it, and the first window comes forward to show it.
    tell_from_the_sheet(cx, &o, SettingsEvent::Close);
    assert!(!is_the_sheet(cx, &o) && settings_open(cx, &o), "the sheet's own Close puts away the sheet only");
    assert!(!first_is_in_front(cx, &o), "the settings window is in front now");
    tell(cx, &o, SettingsEvent::OpenCustomize);
    assert!(is_the_sheet(cx, &o), "the settings' own door opens the sheet");
    assert!(first_is_in_front(cx, &o), "over the first window, which came forward to show it");
    assert!(settings_open(cx, &o), "and the settings window stayed open");
}

#[gpui_kit::test]
fn a_door_of_the_sheet_that_leads_to_a_page_of_the_settings_opens_them_there_and_puts_the_sheet_away(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("doors-pages");
    let o = opened(cx);
    run(cx, &o, Command::CustomizeServers);
    assert!(is_the_sheet(cx, &o));
    tell_from_the_sheet(cx, &o, SettingsEvent::Show(Place::Tools));
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o) && says(cx, &o).contains("page: tools"), "Open Tools: {}", says(cx, &o));
    run(cx, &o, Command::CustomizeHooks);
    assert!(is_the_sheet(cx, &o));
    tell_from_the_sheet(cx, &o, SettingsEvent::Show(Place::Teach));
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o) && says(cx, &o).contains("page: agents"), "Set up agents: {}", says(cx, &o));
}

#[gpui_kit::test]
fn a_line_of_what_an_agent_has_opens_the_sheet_on_that_kind_narrowed_to_that_agent(cx: &mut TestAppContext) {
    use crate::vendors::VendorId;
    use crate::vendors::customize::Kind;
    let _stand = CustomizeStand::new("doors-has");
    let o = opened(cx);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o), "the settings with their pages are open");
    // The line of hooks on the page of Codex: the sheet is opened over the first window, on the pill of hooks and for Codex alone, and the settings window stays open.
    tell(cx, &o, SettingsEvent::OpenCustomizeFor(Kind::Hooks, VendorId::Codex));
    assert!(is_the_sheet(cx, &o) && settings_open(cx, &o), "the sheet is open beside the settings window");
    let seen = sheet_says(cx, &o);
    assert!(seen.contains("customize pill: hooks") && seen.contains("customize agent: codex"), "{seen}");
    // With the sheet open, another line of the sheet moves it to that kind and that agent and does not shut it.
    tell_from_the_sheet(cx, &o, SettingsEvent::OpenCustomizeFor(Kind::Skills, VendorId::Claude));
    let seen = sheet_says(cx, &o);
    assert!(is_the_sheet(cx, &o) && seen.contains("customize pill: skills") && seen.contains("customize agent: claude"), "{seen}");
}

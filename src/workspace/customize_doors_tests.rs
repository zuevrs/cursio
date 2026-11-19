//! The doors to Customize that the window itself has (`build172_customize_one_place`, C6): the action of the app's menu, the palette's five rows,
//! the settings' own door at the head of the Agents page, and the sheet that they open: one at a time, in the place of the settings when those were
//! open, put away by the same door once more or by Escape, and leading on to a page of the settings when a row's door asks for one. The shell is
//! GPUI's test platform over a session that is closed (as in `settings_toggle_tests`); the files that the sheet reads are a throwaway home's,
//! never the home of the person who runs the test, and no agent runs.

use super::settings_toggle_tests::{opened, press, settings_open, settle, Opened};
use super::*;
use crate::actions::OpenCustomize;
use crate::settings_ui::{CustomizeStand, Place, SettingsEvent};
use gpui_kit::TestAppContext;

/// What the settings or the sheet say of themselves.
fn says(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().map(|view| view.read(cx).describe(cx)).unwrap_or_default())
}

fn is_the_sheet(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().is_some_and(|view| view.read(cx).is_sheet()))
}

/// A command of the palette, run in the window in front, as its row does.
fn run(cx: &mut TestAppContext, o: &Opened, command: Command) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| local.update(cx, |workspace, cx| workspace.run_command(command, window, cx))).expect("the window is open");
    settle(cx, o);
}

/// What the settings or the sheet tell the window, as the view's own events do.
fn tell(cx: &mut TestAppContext, o: &Opened, event: SettingsEvent) {
    let view = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    o.handle.update(cx, |_, _, cx| view.update(cx, |_, cx| cx.emit(event))).expect("the window is open");
    settle(cx, o);
}

#[gpui_kit::test]
fn the_action_of_the_menu_opens_the_sheet_and_the_same_door_once_more_puts_it_away(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("doors-action");
    let o = opened(cx);
    cx.dispatch_action(o.handle, OpenCustomize);
    settle(cx, &o);
    assert!(settings_open(cx, &o) && is_the_sheet(cx, &o), "the action opens the sheet");
    let seen = says(cx, &o);
    assert!(seen.contains("page: customize") && seen.contains("customize sheet: yes"), "{seen}");
    cx.dispatch_action(o.handle, OpenCustomize);
    settle(cx, &o);
    assert!(!settings_open(cx, &o), "the same door once more puts it away, as the settings' key does");
    cx.dispatch_action(o.handle, OpenCustomize);
    settle(cx, &o);
    assert!(is_the_sheet(cx, &o), "and once more opens it");
    press(cx, &o, "escape");
    assert!(!settings_open(cx, &o), "Escape puts it away when nothing in it is nearer");
}

#[gpui_kit::test]
fn each_row_of_the_palette_opens_the_sheet_on_its_pill_and_the_one_with_none_on_the_first_that_was_left_open(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("doors-palette");
    let o = opened(cx);
    // The four that name a pill: the sheet is opened on it, and a second one, with the sheet open, moves it (it does not shut it).
    for (command, pill) in [(Command::CustomizeSkills, "skills"), (Command::CustomizeServers, "servers"), (Command::CustomizeRules, "rules"), (Command::CustomizeHooks, "hooks")] {
        run(cx, &o, command);
        assert!(is_the_sheet(cx, &o), "{command:?} opens the sheet");
        let seen = says(cx, &o);
        assert!(seen.contains(&format!("customize pill: {pill}")), "{command:?}: {seen}");
    }
    // `Customize agents...` names none: with the keyboard in the sheet it is the door once more.
    run(cx, &o, Command::OpenCustomize);
    assert!(!settings_open(cx, &o), "the row with no pill is the same door as the action");
    run(cx, &o, Command::OpenCustomize);
    assert!(is_the_sheet(cx, &o) && says(cx, &o).contains("customize pill: skills"), "and it opens on the first pill");
    // The titles are the ones that were asked for.
    let titles: Vec<&str> = [Command::OpenCustomize, Command::CustomizeSkills, Command::CustomizeServers, Command::CustomizeRules, Command::CustomizeHooks]
        .iter()
        .map(|command| command.title())
        .collect();
    assert_eq!(titles, ["Customize agents...", "Customize: skills", "Customize: MCP", "Customize: rules", "Customize: hooks"]);
}

#[gpui_kit::test]
fn the_sheet_and_the_settings_stand_in_one_place_and_the_key_of_the_settings_swaps_them(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("doors-place");
    let o = opened(cx);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o), "the settings");
    run(cx, &o, Command::CustomizeRules);
    assert!(is_the_sheet(cx, &o), "the sheet is open in the place of the settings, never beside them");
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o), "the key of the settings puts the sheet away and opens them");
    // The button at the head of the Agents page asks, and the window opens the sheet and puts the settings away.
    tell(cx, &o, SettingsEvent::OpenCustomize);
    assert!(is_the_sheet(cx, &o), "the settings' own door opens the sheet");
}

#[gpui_kit::test]
fn a_door_of_the_sheet_that_leads_to_a_page_of_the_settings_opens_them_there_and_puts_the_sheet_away(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("doors-pages");
    let o = opened(cx);
    run(cx, &o, Command::CustomizeServers);
    assert!(is_the_sheet(cx, &o));
    tell(cx, &o, SettingsEvent::Show(Place::Tools));
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o) && says(cx, &o).contains("page: tools"), "Open Tools: {}", says(cx, &o));
    run(cx, &o, Command::CustomizeHooks);
    assert!(is_the_sheet(cx, &o));
    tell(cx, &o, SettingsEvent::Show(Place::Teach));
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o) && says(cx, &o).contains("page: agents"), "Set up agents: {}", says(cx, &o));
}

#[gpui_kit::test]
fn a_line_of_what_an_agent_has_opens_the_sheet_on_that_kind_narrowed_to_that_agent(cx: &mut TestAppContext) {
    use crate::vendors::customize::Kind;
    use crate::vendors::VendorId;
    let _stand = CustomizeStand::new("doors-has");
    let o = opened(cx);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o), "the settings with their pages are open");
    // The line of hooks on the page of Codex: the settings are put away and the sheet is what is open, on the pill of hooks and for Codex alone.
    tell(cx, &o, SettingsEvent::OpenCustomizeFor(Kind::Hooks, VendorId::Codex));
    assert!(is_the_sheet(cx, &o), "the sheet is open in the place of the settings");
    let seen = says(cx, &o);
    assert!(seen.contains("customize pill: hooks") && seen.contains("customize agent: codex"), "{seen}");
    // With the sheet open, another line moves it to that kind and that agent and does not shut it.
    tell(cx, &o, SettingsEvent::OpenCustomizeFor(Kind::Skills, VendorId::Claude));
    let seen = says(cx, &o);
    assert!(is_the_sheet(cx, &o) && seen.contains("customize pill: skills") && seen.contains("customize agent: claude"), "{seen}");
}

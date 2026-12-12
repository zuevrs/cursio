//! The sheet that brings Cursio into every agent that is here (`bring_in_sheet.rs`), in GPUI's test platform: its row in More, what it says before it writes, what a press writes and to which
//! agents, a second press, and the window that keeps its data apart. Every window has the files of the agents in a home of the test's own (`Places::under`): no test edits a real agent's file
//! or starts an agent.

use super::agent_list::{entries_named, home_of, put_in};
use super::agents_calm::{open_more, press_into};
use super::*;
use crate::catalogue::State;
use crate::settings_ui::leave::stand_in_tests::tree;
use crate::vendors::VendorId;
use agents_page::Places;

/// A window on the Agents page with these agents in its list, each in the state given, and the files of the agents in a home that the test made.
struct Room {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<SettingsView>,
    home: std::path::PathBuf,
}

fn the_room(cx: &mut TestAppContext, name: &str, agents: &[(&str, State)]) -> Room {
    let home = home_of(name);
    Places::under(&home).library.ensure_builtin_skill("cursio").expect("the built-in skill");
    for folder in [".claude", ".gemini"] {
        std::fs::create_dir_all(home.join(folder)).unwrap();
    }
    let (guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let listed = agents.iter().map(|(name, state)| (entries_named(&[*name]).remove(0), state.clone())).collect();
    put_in(cx, handle, &view, listed, &home);
    Room { _guard: guard, handle, view, home }
}

/// The sheet opened by its button, which stands in the fold More, as a hand does it.
fn open_sheet(cx: &mut TestAppContext, room: &Room) {
    open_more(cx, room.handle, &room.view);
    press_into(cx, room.handle, &room.view, "bring-in-open");
    cx.run_until_parked();
    drawn(cx, room.handle);
}

/// A press on a button of the sheet, and what the sheet does as a result run to its end.
fn press(cx: &mut TestAppContext, room: &Room, name: &str) {
    click(cx, room.handle, name);
    cx.run_until_parked();
    drawn(cx, room.handle);
}

fn hit_key(cx: &mut TestAppContext, room: &Room, name: &'static str) {
    cx.update_window(room.handle, move |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    drawn(cx, room.handle);
}

fn said_of(cx: &mut TestAppContext, room: &Room) -> String {
    said(cx, &room.view)
}

fn key(agent: VendorId) -> &'static str {
    agent.spec().key
}

fn settings_of(room: &Room, folder: &str) -> std::path::PathBuf {
    room.home.join(folder).join("settings.json")
}

#[gpui_kit::test]
fn the_row_stands_in_the_fold_more_just_above_the_row_that_takes_cursio_out_and_a_search_finds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    let at = |title: &str| rows.iter().position(|row| row.0 == title).unwrap_or_else(|| panic!("the page lists {title:?} for a search"));
    let mine = at(crate::settings_ui::bring_in_sheet::TITLE);
    assert_eq!(rows[mine].3, Some(ADVANCED_AGENTS), "behind the fold More, which a search opens on the hit");
    assert_eq!(mine + 1, at(leave::AGENTS_TITLE), "just above the row that takes Cursio out");
    assert!(!drawn(cx, handle).has("bring-in-open"), "the button of the row is behind More, shut at rest");
    open_more(cx, handle, &view);
    assert!(drawn(cx, handle).has("bring-in-open"), "and on the page once More is open");
}

#[gpui_kit::test]
fn the_sheet_says_what_each_agent_lacks_and_where_before_it_writes_and_writes_nothing_until_it_is_pressed(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, "bring-in-asks", &[("Claude Code", State::Ready), ("Gemini CLI", State::Found)]);
    let before = tree(&room.home);
    open_sheet(cx, &room);
    let seen = said_of(cx, &room);
    assert!(seen.contains("bring-in sheet: asking"), "{seen}");
    for agent in [VendorId::Claude, VendorId::Gemini] {
        assert!(seen.contains(&format!("{}: ticked; status: ", key(agent))), "{} is offered its hooks, ticked, with the place they go to: {seen}", key(agent));
    }
    assert!(seen.contains("skill: "), "Claude Code is offered its skill link too: {seen}");
    let boxes = drawn(cx, room.handle);
    for name in ["bring-in-sheet", "bring-in-go", "bring-in-cancel", "bring-in-tick-claude", "bring-in-tick-gemini"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert_eq!(tree(&room.home), before, "nothing is written while the sheet asks");
    // Cancel puts it away and writes nothing.
    press(cx, &room, "bring-in-cancel");
    assert!(!said_of(cx, &room).contains("bring-in sheet"), "{}", said_of(cx, &room));
    assert_eq!(tree(&room.home), before);
    // Escape does the same from a sheet that is opened again.
    open_sheet(cx, &room);
    assert!(said_of(cx, &room).contains("bring-in sheet: asking"));
    hit_key(cx, &room, "escape");
    assert!(!said_of(cx, &room).contains("bring-in sheet"));
    assert_eq!(tree(&room.home), before);
}

#[gpui_kit::test]
fn a_press_brings_cursio_into_the_agents_that_are_ticked_only_and_a_second_look_finds_nothing_left_to_do(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, "bring-in-writes", &[("Claude Code", State::Ready), ("Gemini CLI", State::Found)]);
    std::fs::write(settings_of(&room, ".claude"), r#"{"theme":"dark"}"#).unwrap();
    open_sheet(cx, &room);
    // Gemini CLI is left out.
    press(cx, &room, "bring-in-tick-gemini");
    assert!(said_of(cx, &room).contains(&format!("{}: unticked; ", key(VendorId::Gemini))), "{}", said_of(cx, &room));
    press(cx, &room, "bring-in-go");
    let seen = said_of(cx, &room);
    assert!(seen.contains("bring-in sheet: done"), "{seen}");
    assert!(seen.contains(&format!("{}: in", key(VendorId::Claude))), "{seen}");
    assert!(!seen.contains(&format!("{}: in", key(VendorId::Gemini))), "an agent that was not ticked is not told of: {seen}");
    let claude = std::fs::read_to_string(settings_of(&room, ".claude")).unwrap();
    assert!(claude.contains("cursio") && claude.contains("\"theme\""), "Cursio's hooks are in, and the person's own setting is as it was: {claude}");
    assert!(!settings_of(&room, ".gemini").exists(), "the agent that was left out was not touched");
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("bring-in-close") && !boxes.has("bring-in-go"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    press(cx, &room, "bring-in-close");
    assert!(!said_of(cx, &room).contains("bring-in sheet"));
    // Opened again, the sheet lists the agent that was left out and not the one that is in.
    open_sheet(cx, &room);
    let seen = said_of(cx, &room);
    assert!(seen.contains(&format!("{}: ticked; ", key(VendorId::Gemini))) && !seen.contains(&format!("{}:", key(VendorId::Claude))), "{seen}");
    press(cx, &room, "bring-in-go");
    assert!(said_of(cx, &room).contains(&format!("{}: in", key(VendorId::Gemini))), "{}", said_of(cx, &room));
    press(cx, &room, "bring-in-close");
    // With every agent in, a third look has nothing to write, says so, and has no button that writes.
    let before = tree(&room.home);
    open_sheet(cx, &room);
    let boxes = drawn(cx, room.handle);
    assert!(said_of(cx, &room).contains("nothing to bring in"), "{}", said_of(cx, &room));
    assert!(boxes.has("bring-in-close") && !boxes.has("bring-in-go"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    press(cx, &room, "bring-in-close");
    assert_eq!(tree(&room.home), before, "a second press has nothing to change");
}

#[gpui_kit::test]
fn an_agent_that_is_known_to_be_signed_out_or_is_not_here_is_not_offered(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, "bring-in-signed-out", &[("Claude Code", State::Ready), ("Gemini CLI", State::NeedsSignIn), ("Codex", State::NotFound)]);
    open_sheet(cx, &room);
    let seen = said_of(cx, &room);
    assert!(seen.contains(&format!("{}: ticked; ", key(VendorId::Claude))), "{seen}");
    // Mended to the new fact: the dump of the window says an agent's key in other lines too (`catalogue codex: not found`), so what is looked for is the sheet's own line for an agent: its key at the
    // head of a line that is indented by four spaces.
    for agent in [VendorId::Gemini, VendorId::Codex] {
        assert!(!seen.contains(&format!("\n    {}: ", key(agent))), "{} is not offered: {seen}", key(agent));
    }
}

#[gpui_kit::test]
fn a_window_that_keeps_its_data_apart_refuses_and_writes_nothing(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, "bring-in-trial", &[("Claude Code", State::Ready)]);
    let data = home_of("bring-in-trial-data");
    cx.update(|cx| {
        let trial = Places::trial_under(&data, &room.home);
        room.view.update(cx, |view, _| view.setup.places = Some(trial));
    });
    let before = tree(&room.home);
    open_sheet(cx, &room);
    assert!(said_of(cx, &room).contains("bring-in sheet: refused"), "{}", said_of(cx, &room));
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("bring-in-close") && !boxes.has("bring-in-go"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    press(cx, &room, "bring-in-close");
    assert_eq!(tree(&room.home), before, "nothing was written");
}

#[gpui_kit::test]
fn escape_does_not_put_the_sheet_away_while_the_files_are_written_and_does_when_they_are_done(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, "bring-in-escape", &[("Claude Code", State::Ready)]);
    open_sheet(cx, &room);
    // The press begins the job, which has not run yet: the sheet is running, and Escape leaves it as it is.
    click(cx, room.handle, "bring-in-go");
    assert!(said_of(cx, &room).contains("bring-in sheet: running"), "{}", said_of(cx, &room));
    hit_key(cx, &room, "escape");
    assert!(said_of(cx, &room).contains("bring-in sheet: running"), "a job that is cut off half way leaves a file half done");
    assert!(!drawn(cx, room.handle).has("bring-in-go"), "no second press while it runs");
    cx.run_until_parked();
    assert!(said_of(cx, &room).contains("bring-in sheet: done"), "{}", said_of(cx, &room));
    hit_key(cx, &room, "escape");
    assert!(!said_of(cx, &room).contains("bring-in sheet"), "once the files are written, Escape puts the sheet away");
}

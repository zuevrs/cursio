//! The sheet that brings Cursio into every agent that is here (`bring_in_sheet.rs`), in GPUI's test platform: its line at the top of the list, what it says before it writes, what a press writes and
//! to which agents, each agent's own step, an agent that fails, the way out that its last line opens, a second press, and the window that keeps its data apart. Every window has the files of
//! the agents in a home of the test's own (`Places::under`) and the sheets that take Cursio out run on a stand-in machine: no test edits a real agent's file or starts an agent.

use super::agent_list::{entries_named, home_of, put_in};
use super::agents_calm::press_into;
use super::*;
use crate::catalogue::State;
use crate::settings_ui::leave::stand_in_tests::{Stand, tree};
use crate::vendors::VendorId;
use agents_page::Places;
use std::sync::Arc;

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
    // The sheet that takes Cursio out runs on a stand-in, so that the line at the foot of this one never reaches the real server, login item or lists of this computer.
    cx.update(|cx| view.update(cx, |view, _| view.leave_machine(Arc::new(Stand::new(&home)))));
    Room { _guard: guard, handle, view, home }
}

/// The sheet opened by its button, which stands at the top of the list, as a hand does it.
fn open_sheet(cx: &mut TestAppContext, room: &Room) {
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

// Mended to the new fact: the row stood in the fold More, just above the one that takes Cursio out; it is the first line of the card of the list of agents now, a line of the list and not a row of the page
// (the page may list seven rows before More, and the list is one of them), so a search for what it says finds the list, on the page at rest, and only the way out stays behind More.
#[gpui_kit::test]
fn the_first_line_of_the_list_opens_the_sheet_and_a_search_for_it_finds_the_list_and_the_way_out_stays_behind_more(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, "bring-in-row", &[("Claude Code", State::Ready)]);
    let rows = cx.update(|cx| room.view.read(cx).searchable_of(Page::Agents));
    let at = |title: &str| rows.iter().position(|row| row.0 == title).unwrap_or_else(|| panic!("the page lists {title:?} for a search"));
    let list = at(crate::settings_ui::catalogue_page::AGENT_LIST);
    assert_eq!(rows[list].3, None, "on the page itself, not behind the fold More");
    assert_eq!(rows[at(leave::AGENTS_TITLE)].3, Some(ADVANCED_AGENTS), "the way out is behind More still");
    assert!(list < at(leave::AGENTS_TITLE));
    for typed in ["set up all agents", "bring in my agents", "put cursio into every agent"] {
        let hits = super::agent_list::found(cx, room.handle, &room.view, typed);
        assert!(hits.iter().any(|hit| *hit == format!("agents/{}", crate::settings_ui::catalogue_page::AGENT_LIST)), "{typed:?} finds the list that has the line: {hits:?}");
    }
    // The search is put away again: what is drawn now is the page at rest.
    cx.update_window(room.handle, |_, window, cx| room.view.update(cx, |view, cx| view.search.update(cx, |field, cx| field.clear(window, cx)))).expect("the window is open");
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("bring-in-open"), "the button of the line is on the page at rest, with More shut: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("agent-page-list"), "in the card of the list");
    assert!(!boxes.has("leave-agents-open"), "and the way out is not");
}

#[gpui_kit::test]
fn the_first_line_of_the_list_is_drawn_only_while_an_agent_is_here_for_it_to_set_up(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    // A person with no agent yet: the sheet that the line opens could only say that none was found, so the line is not drawn, and an agent that failed its check is no agent that is here.
    let room = the_room(cx, "bring-in-newcomer", &[("Claude Code", State::NotFound), ("Gemini CLI", State::Failed("it did not answer".into()))]);
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("agent-page-list"), "the list is there: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("bring-in-open"), "with no agent here the line that sets them up is not: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // One of them is found, and the line is back; an agent that wants signing in is here too, and is listed for the sheet.
    let listed = |claude: State, gemini: State| vec![(entries_named(&["Claude Code"]).remove(0), claude), (entries_named(&["Gemini CLI"]).remove(0), gemini)];
    put_in(cx, room.handle, &room.view, listed(State::Found, State::NotFound), &room.home);
    assert!(drawn(cx, room.handle).has("bring-in-open"), "an agent is here, and the line is");
    put_in(cx, room.handle, &room.view, listed(State::NotFound, State::NeedsSignIn), &room.home);
    assert!(drawn(cx, room.handle).has("bring-in-open"), "an agent that wants signing in is here too");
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

// Mended to the new fact: an agent that said it wants signing in is listed (unticked, so that the person chooses); only an agent that is not here is left out.
#[gpui_kit::test]
fn an_agent_that_wants_signing_in_is_listed_unticked_and_one_that_is_not_here_is_not_listed(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, "bring-in-signed-out", &[("Claude Code", State::Ready), ("Gemini CLI", State::NeedsSignIn), ("Codex", State::NotFound)]);
    open_sheet(cx, &room);
    let seen = said_of(cx, &room);
    assert!(seen.contains(&format!("{}: ticked; ", key(VendorId::Claude))), "{seen}");
    assert!(seen.contains(&format!("{}: unticked; needs sign-in; ", key(VendorId::Gemini))), "{seen}");
    // The dump of the window says an agent's key in other lines too (`catalogue codex: not found`), so what is looked for is the sheet's own line for an agent: its key at the head of a line
    // that is indented by four spaces.
    assert!(!seen.contains(&format!("\n    {}: ", key(VendorId::Codex))), "{} is not here, so it is not listed: {seen}", key(VendorId::Codex));
    assert!(seen.contains("sets up: 1"), "the press goes to the one agent that is ticked: {seen}");
    // The person may tick it, and the count follows the ticks.
    press(cx, &room, "bring-in-tick-gemini");
    assert!(said_of(cx, &room).contains("sets up: 2"), "{}", said_of(cx, &room));
    press(cx, &room, "bring-in-tick-gemini");
    assert!(said_of(cx, &room).contains("sets up: 1"), "{}", said_of(cx, &room));
    // Pressed as it stands, the press leaves the agent that wants signing in alone.
    press(cx, &room, "bring-in-go");
    let seen = said_of(cx, &room);
    assert!(seen.contains(&format!("{}: in", key(VendorId::Claude))) && !seen.contains(&format!("{}: in", key(VendorId::Gemini))), "{seen}");
    assert!(!settings_of(&room, ".gemini").exists(), "the agent that wants signing in was not touched");
    // Opened again, it is still listed for the person to tick, and it is written once ticked.
    press(cx, &room, "bring-in-close");
    open_sheet(cx, &room);
    assert!(said_of(cx, &room).contains(&format!("{}: unticked; needs sign-in; ", key(VendorId::Gemini))), "{}", said_of(cx, &room));
    press(cx, &room, "bring-in-tick-gemini");
    press(cx, &room, "bring-in-go");
    assert!(said_of(cx, &room).contains(&format!("{}: in", key(VendorId::Gemini))), "{}", said_of(cx, &room));
    assert!(settings_of(&room, ".gemini").exists());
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

/// A folder that nobody may write in while the guard lives, so that a step that writes there fails the way a locked folder does. None where the user may write there all the same (a superuser),
/// for no step can fail this way then.
#[cfg(unix)]
struct Locked(std::path::PathBuf);

#[cfg(unix)]
impl Locked {
    fn new(folder: &std::path::Path) -> Option<Locked> {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o555)).unwrap();
        let held = Locked(folder.to_path_buf());
        let probe = folder.join(".probe");
        if std::fs::write(&probe, "x").is_ok() {
            let _ = std::fs::remove_file(&probe);
            return None;
        }
        Some(held)
    }
}

#[cfg(unix)]
impl Drop for Locked {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_whose_step_fails_says_why_under_its_own_name_and_the_others_are_in(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, "bring-in-one-fails", &[("Claude Code", State::Ready), ("Gemini CLI", State::Ready)]);
    let Some(_locked) = Locked::new(&room.home.join(".gemini")) else { return };
    open_sheet(cx, &room);
    assert!(said_of(cx, &room).contains("sets up: 2"), "{}", said_of(cx, &room));
    press(cx, &room, "bring-in-go");
    let seen = said_of(cx, &room);
    assert!(seen.contains("bring-in sheet: done") && seen.contains("steps ended: 2 of 2"), "both steps ended, the second after the first: {seen}");
    assert!(seen.contains(&format!("{}: in", key(VendorId::Claude))), "the agent whose step went well is in: {seen}");
    assert!(seen.contains(&format!("{}: not in: ", key(VendorId::Gemini))), "the agent whose step failed says so under its own name: {seen}");
    let boxes = drawn(cx, room.handle);
    for name in ["bring-in-step-claude", "bring-in-step-gemini", "bring-in-verdict-claude", "bring-in-verdict-gemini"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let claude = std::fs::read_to_string(settings_of(&room, ".claude")).unwrap();
    assert!(claude.contains("cursio"), "a step that failed does not undo the one before it: {claude}");
}

#[gpui_kit::test]
fn the_last_line_names_the_way_out_and_opens_its_sheet_in_the_place_of_this_one_and_writes_nothing(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, "bring-in-way-out", &[("Claude Code", State::Ready)]);
    let before = tree(&room.home);
    open_sheet(cx, &room);
    assert!(drawn(cx, room.handle).has("bring-in-way-out"), "the sheet that asks has the line that opens the way out");
    press(cx, &room, "bring-in-way-out");
    let seen = said_of(cx, &room);
    assert!(!seen.contains("bring-in sheet"), "this sheet is put away: {seen}");
    assert!(seen.contains("leave sheet: agents"), "and the sheet that takes Cursio out of the agents is open: {seen}");
    assert_eq!(tree(&room.home), before, "nothing was written, and nothing was taken out");
    press(cx, &room, "leave-close");
    assert!(!said_of(cx, &room).contains("leave sheet"), "{}", said_of(cx, &room));
    // After a press that wrote, the sheet that says what came of it has the same line.
    open_sheet(cx, &room);
    press(cx, &room, "bring-in-go");
    assert!(drawn(cx, room.handle).has("bring-in-way-out"), "the sheet that is done keeps the line");
}

#[gpui_kit::test]
fn the_sheet_says_that_it_turns_on_the_start_note_while_an_agent_that_carries_it_is_ticked_and_the_note_is_off(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    // Claude Code takes the note in its skill; Gemini CLI has no skill, so a press that goes to it alone turns nothing of Cursio's own on.
    let room = the_room(cx, "bring-in-note", &[("Claude Code", State::Ready), ("Gemini CLI", State::Found)]);
    assert!(!cx.update(|cx| room.view.read(cx).config.tell_agents), "the note is off to begin with");
    open_sheet(cx, &room);
    assert!(drawn(cx, room.handle).has("bring-in-note"), "the press would turn the note on, so the sheet says so");
    press(cx, &room, "bring-in-tick-claude");
    assert!(!drawn(cx, room.handle).has("bring-in-note"), "with the agent that carries it left out, nothing is turned on");
    press(cx, &room, "bring-in-tick-claude");
    assert!(drawn(cx, room.handle).has("bring-in-note"));
    let picked = Rc::new(RefCell::new(Vec::<String>::new()));
    let heard = picked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&room.view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::Pick(pick) = event {
                heard.borrow_mut().push(format!("{pick:?}"));
            }
        })
    });
    press(cx, &room, "bring-in-go");
    assert!(picked.borrow().iter().any(|pick| pick.contains("TellAgents(true)")), "and the press turned it on, as the sheet said: {:?}", picked.borrow());
}

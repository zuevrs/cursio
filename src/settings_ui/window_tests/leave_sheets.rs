//! The two sheets that take Cursio out (`leave.rs`, b4685), in GPUI's test platform: `Take Cursio out of all my agents` at the foot of More on the Agents page, and `Remove Cursio from
//! this Mac…` in the first card of About. They are asked what they say before they begin, what they do when pressed, in which order, what they say after each step and for each agent, and
//! what the last button does. Every window has the files of the agents in a home of the test's own (`Places::under`), and the machine under the sheet is a stand-in that records what it
//! was asked (`leave::stand_in_tests`): no test ends a real server, switches a real login item off, moves a real app, runs an agent's program or edits a real agent's file.

use super::agent_list::{entries_named, home_of, put_in};
use super::agents_calm::{open_more, press_into};
use super::*;
use crate::catalogue::State;
use crate::vendors::VendorId;
use agents_page::Places;
use leave::stand_in_tests::{Machinery, Record, Stand, ToolsState, tree};
use std::sync::{Arc, Mutex};

/// A window on a home of the test's own, with the stand-in under its sheets and what the stand-in is asked.
pub(super) struct Room {
    _guard: WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) view: Entity<SettingsView>,
    pub(super) home: std::path::PathBuf,
    pub(super) record: Record,
    pub(super) tools: Arc<Mutex<ToolsState>>,
    pub(super) machinery: Arc<Mutex<Machinery>>,
}

/// A window on `page`, with these agents set up in a home that the test made (hooks and the skill link, as the page sets them up), and the stand-in as it comes; `tune` changes it first.
pub(super) fn the_room(cx: &mut TestAppContext, page: Page, name: &str, agents: &[&str], tune: impl FnOnce(&mut Stand)) -> Room {
    let home = home_of(name);
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    for entry in entries_named(agents) {
        let agent = agents_page::follows(&entry).expect("an agent that Cursio sets up");
        assert!(agents_page::change(&places, agent, false).is_empty(), "{} is set up in the test's own home", entry.name);
    }
    let (guard, handle, view) = settings_window(cx, page, &Config::default());
    put_in(cx, handle, &view, entries_named(agents).into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    let mut stand = Stand::new(&home);
    tune(&mut stand);
    let (record, tools, machinery) = (stand.record.clone(), stand.tools.clone(), stand.machinery.clone());
    cx.update(|cx| view.update(cx, |view, _| view.leave_machine(Arc::new(stand))));
    Room { _guard: guard, handle, view, home, record, tools, machinery }
}

/// The sheet opened by its door, as a hand does it, and what it reads of the agents read.
pub(super) fn open_sheet(cx: &mut TestAppContext, room: &Room, page: Page, door: &str) {
    if page == Page::Agents {
        open_more(cx, room.handle, &room.view);
    }
    // The row of this Mac is behind `More` of About: a hand opens it first.
    if page == Page::About {
        super::agent_list::scrolled_to(cx, room.handle, &room.view, "settings-advanced-about-more");
        click(cx, room.handle, "settings-advanced-about-more");
        drawn(cx, room.handle);
    }
    press_into(cx, room.handle, &room.view, door);
    cx.run_until_parked();
    drawn(cx, room.handle);
}

/// A press on a button of the sheet, and what the sheet does as a result run to its end.
pub(super) fn press_button(cx: &mut TestAppContext, room: &Room, name: &str) {
    click(cx, room.handle, name);
    cx.run_until_parked();
    drawn(cx, room.handle);
}

pub(super) fn hit_key(cx: &mut TestAppContext, room: &Room, name: &'static str) {
    cx.update_window(room.handle, move |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    drawn(cx, room.handle);
}

pub(super) fn said_of(cx: &mut TestAppContext, room: &Room) -> String {
    said(cx, &room.view)
}

/// What an agent has of Cursio's in the home of the test, as the page reads it: whether its hooks are in, and whether its skill link is.
pub(super) fn standing(room: &Room, agent: VendorId) -> (bool, bool) {
    let look = Places::under(&room.home).look(welcome::Agent::from(agent));
    (matches!(look.hooks, Some(welcome::Standing::Done | welcome::Standing::Some(..) | welcome::Standing::Untrusted | welcome::Standing::Old | welcome::Standing::Trouble(_))), look.skill == Some(crate::library::State::Installed))
}

/// What the window is asked to do by the page, counted as it comes: the stand-in for `Shell::quit_and_end`.
pub(super) fn count_quit_and_end(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<RefCell<u32>> {
    let asked = Rc::new(RefCell::new(0));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::QuitAndEnd) {
                *heard.borrow_mut() += 1;
            }
        })
        .detach();
    });
    asked
}

/// The step of the completions reads where `XDG_DATA_HOME` and `XDG_CONFIG_HOME` say the scripts are, so a test that runs every step runs only where they say nothing: it could not be put in a
/// home of its own otherwise.
pub(super) fn the_environment_says_where_scripts_are() -> bool {
    let says = std::env::var_os("XDG_DATA_HOME").is_some() || std::env::var_os("XDG_CONFIG_HOME").is_some();
    if says {
        eprintln!("SKIPPED: the environment says where completion scripts are, and the step of the completions would look there and not in the home of the test");
    }
    says
}

pub(super) fn the_key(agent: VendorId) -> &'static str {
    agent.spec().key
}

pub(super) const THREE: [&str; 3] = ["Claude Code", "Codex", "Cursor Agent"];
pub(super) const THREE_IDS: [VendorId; 3] = [VendorId::Claude, VendorId::Codex, VendorId::Cursor];

// ---- the rows ------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_row_of_the_agents_stands_in_the_fold_more_and_the_row_of_this_mac_in_about_and_a_search_finds_both(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let about = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    assert!(about.iter().any(|row| row.0 == leave::MAC_TITLE && row.3 == Some(about_page::MORE_ID)), "the page lists the row of this Mac for a search, behind `More`");
    assert!(!drawn(cx, handle).has("leave-mac-open"), "the button of the row is behind `More`, shut at rest");
    super::agent_list::scrolled_to(cx, handle, &view, "settings-advanced-about-more");
    click(cx, handle, "settings-advanced-about-more");
    assert!(drawn(cx, handle).has("leave-mac-open"), "and on the page once `More` is open");
    let agents = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    let row = agents.iter().find(|row| row.0 == leave::AGENTS_TITLE).expect("the page lists the row of the agents for a search");
    assert_eq!(row.3, Some(ADVANCED_AGENTS), "it is behind the fold More, which a search opens on the hit");
    // Mended to the NEW fact: a Windows page draws this row too, in the words of a PC (its sheet ends with the Recycle Bin or the uninstaller of Setup, not with the Trash), so it is left out nowhere.
    assert!(!mac_only::absent_on(true, Page::About, leave::MAC_TITLE));
    assert!(!mac_only::absent_on(false, Page::About, leave::MAC_TITLE));
    assert!(!mac_only::absent_on(true, Page::Agents, leave::AGENTS_TITLE));
}

// ---- the sheet of the agents -----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_sheet_of_the_agents_says_which_agents_change_before_it_begins_and_changes_nothing_until_it_is_pressed(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, Page::Agents, "leave-asks", &THREE, |_| {});
    {
        let mut tools = room.tools.lock().unwrap();
        tools.listed.insert(VendorId::Codex);
        tools.status_line = true;
    }
    let before = tree(&room.home);
    open_sheet(cx, &room, Page::Agents, "leave-agents-open");
    let seen = said_of(cx, &room);
    assert!(seen.contains("leave sheet: agents, asking"), "{seen}");
    for agent in THREE_IDS {
        assert!(seen.contains(&format!("has {}:", the_key(agent))), "{} is told as an agent that has something: {seen}", the_key(agent));
    }
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("leave-sheet") && boxes.has("leave-go") && boxes.has("leave-cancel"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(tree(&room.home), before, "nothing is changed while the sheet asks");
    assert!(room.record.lines().is_empty(), "nothing was asked of the lists or the settings: {:?}", room.record.lines());
    // Cancel puts it away and changes nothing.
    press_button(cx, &room, "leave-cancel");
    assert!(!said_of(cx, &room).contains("leave sheet"), "{}", said_of(cx, &room));
    assert_eq!(tree(&room.home), before);
    assert!(room.record.lines().is_empty());
    // Escape does the same from a sheet that is opened again.
    open_sheet(cx, &room, Page::Agents, "leave-agents-open");
    assert!(said_of(cx, &room).contains("leave sheet: agents, asking"));
    hit_key(cx, &room, "escape");
    assert!(!said_of(cx, &room).contains("leave sheet"));
    assert_eq!(tree(&room.home), before);
}

#[gpui_kit::test]
fn the_sheet_of_the_agents_takes_cursio_out_of_every_agent_that_has_something_and_says_of_each_that_it_is_out(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, Page::Agents, "leave-takes", &THREE, |_| {});
    {
        let mut tools = room.tools.lock().unwrap();
        tools.listed.extend([VendorId::Claude, VendorId::Codex]);
        tools.status_line = true;
    }
    for agent in THREE_IDS {
        assert!(standing(&room, agent).0, "{agent:?} has its hooks before the sheet");
    }
    open_sheet(cx, &room, Page::Agents, "leave-agents-open");
    press_button(cx, &room, "leave-go");
    let seen = said_of(cx, &room);
    assert!(seen.contains("leave sheet: agents, done"), "{seen}");
    // Four steps ticked, in the order of the command, each done or with nothing to do.
    let steps: Vec<&str> = seen.lines().map(str::trim_start).filter(|line| line.starts_with("step ")).collect();
    assert_eq!(steps.len(), crate::uninstall::AGENT_STEPS, "{seen}");
    for (at, line) in steps.iter().enumerate() {
        assert!(line.starts_with(&format!("step {}:", at + 1)), "{line}");
        assert!(line.ends_with("done"), "{line}");
    }
    // Each agent is told to be out, by its key, and what was in it is gone: the hooks, the skill link, the tools, the status line.
    for agent in THREE_IDS {
        assert!(seen.contains(&format!("{}: out", the_key(agent))), "{} is out: {seen}", the_key(agent));
        assert_eq!(standing(&room, agent), (false, false), "{agent:?}");
    }
    assert!(room.tools.lock().unwrap().listed.is_empty() && !room.tools.lock().unwrap().status_line);
    // Only the agents' steps ran: no verb of the command line, no zsh, no login item, no server.
    assert_eq!(room.record.lines(), ["tools off claude", "tools off codex", "status line back"].map(|line| line.replace("claude", the_key(VendorId::Claude)).replace("codex", the_key(VendorId::Codex))), "{:?}", room.record.lines());
    assert!(room.machinery.lock().unwrap().server == crate::uninstall::Server::Running { panes: 3 }, "the session server was not ended");
    // The sheet has a button to put it away, and the page behind it is what it was.
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("leave-close") && !boxes.has("leave-go"));
    press_button(cx, &room, "leave-close");
    assert!(!said_of(cx, &room).contains("leave sheet"));
}

#[gpui_kit::test]
fn an_agent_that_could_not_be_taken_out_is_told_by_name_with_its_cause_and_the_others_are_out(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, Page::Agents, "leave-fails", &THREE, |_| {});
    {
        let mut tools = room.tools.lock().unwrap();
        tools.listed.extend([VendorId::Claude, VendorId::Codex]);
        tools.refuse.insert(VendorId::Codex);
    }
    open_sheet(cx, &room, Page::Agents, "leave-agents-open");
    press_button(cx, &room, "leave-go");
    let seen = said_of(cx, &room);
    assert!(seen.contains("leave sheet: agents, done"), "{seen}");
    assert!(seen.contains(&format!("{}: not out: ", the_key(VendorId::Codex))), "Codex still has its tools on its list: {seen}");
    assert!(seen.contains("its list cannot be edited"), "the cause is the one that the step gave: {seen}");
    for agent in [VendorId::Claude, VendorId::Cursor] {
        assert!(seen.contains(&format!("{}: out", the_key(agent))), "{agent:?}: {seen}");
    }
    // The tools step is the one that was not done, and the others were.
    let steps: Vec<&str> = seen.lines().map(str::trim_start).filter(|line| line.starts_with("step ")).collect();
    assert!(steps[2].contains("failed"), "{steps:?}");
    assert!(steps[0].ends_with("done") && steps[1].ends_with("done"), "{steps:?}");
    for agent in THREE_IDS {
        assert_eq!(standing(&room, agent), (false, false), "{agent:?}: what the step could not do for one agent does not keep it from the others");
    }
}

#[gpui_kit::test]
fn with_no_agent_that_has_anything_the_sheet_says_so_and_has_nothing_to_press_but_close(cx: &mut TestAppContext) {
    let room = the_room(cx, Page::Agents, "leave-none", &[], |_| {});
    let before = tree(&room.home);
    open_sheet(cx, &room, Page::Agents, "leave-agents-open");
    let seen = said_of(cx, &room);
    assert!(seen.contains("leave sheet: agents, asking") && !seen.contains("  has "), "{seen}");
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("leave-close") && !boxes.has("leave-go"), "there is nothing to take out, so no button that takes it out: {:?}", boxes.0.keys().collect::<Vec<_>>());
    press_button(cx, &room, "leave-close");
    assert!(!said_of(cx, &room).contains("leave sheet"));
    assert_eq!(tree(&room.home), before);
    assert!(room.record.lines().is_empty());
}

#[gpui_kit::test]
fn a_window_that_keeps_its_data_apart_refuses_both_sheets_and_changes_nothing(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, Page::Agents, "leave-trial", &THREE, |_| {});
    room.tools.lock().unwrap().listed.insert(VendorId::Codex);
    let data = home_of("leave-trial-data");
    cx.update(|cx| {
        let trial = Places::trial_under(&data, &room.home);
        room.view.update(cx, |view, _| view.setup.places = Some(trial));
    });
    let before = tree(&room.home);
    open_sheet(cx, &room, Page::Agents, "leave-agents-open");
    assert!(said_of(cx, &room).contains("leave sheet: agents, refused"), "{}", said_of(cx, &room));
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("leave-close") && !boxes.has("leave-go"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    press_button(cx, &room, "leave-close");
    assert_eq!(tree(&room.home), before, "nothing was taken out");
    assert!(room.record.lines().is_empty(), "no list and no setting was asked: {:?}", room.record.lines());
}

#[gpui_kit::test]
fn escape_does_not_put_the_sheet_away_while_the_steps_run_and_does_when_they_are_done(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, Page::Agents, "leave-escape", &THREE, |_| {});
    open_sheet(cx, &room, Page::Agents, "leave-agents-open");
    // The press begins the steps, and they have not run yet: the sheet is running, and Escape leaves it as it is.
    click(cx, room.handle, "leave-go");
    assert!(said_of(cx, &room).contains("leave sheet: agents, running"), "{}", said_of(cx, &room));
    hit_key(cx, &room, "escape");
    assert!(said_of(cx, &room).contains("leave sheet: agents, running"), "a step that is cut off half way leaves what it was doing");
    assert!(!drawn(cx, room.handle).has("leave-go"), "no second press while it runs");
    cx.run_until_parked();
    assert!(said_of(cx, &room).contains("leave sheet: agents, done"), "{}", said_of(cx, &room));
    hit_key(cx, &room, "escape");
    assert!(!said_of(cx, &room).contains("leave sheet"), "once the steps are done, Escape puts the sheet away");
}

// ---- the sheet of this Mac -------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_sheet_of_this_mac_runs_every_step_in_order_ticks_each_and_ends_with_one_button_that_moves_the_app_and_quits(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let room = the_room(cx, Page::About, "leave-mac", &["Claude Code", "Codex"], |_| {});
    room.tools.lock().unwrap().listed.insert(VendorId::Codex);
    let quits = count_quit_and_end(cx, &room.view);
    let before = tree(&room.home);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    assert!(said_of(cx, &room).contains("leave sheet: mac, asking"), "{}", said_of(cx, &room));
    assert_eq!(tree(&room.home), before, "nothing is changed while the sheet asks");
    assert!(room.record.lines().is_empty());
    press_button(cx, &room, "leave-go");
    let seen = said_of(cx, &room);
    assert!(seen.contains("leave sheet: mac, done"), "{seen}");
    // Every step of the command, in its order, ticked with how it ended.
    let steps: Vec<&str> = seen.lines().map(str::trim_start).filter(|line| line.starts_with("step ")).collect();
    assert_eq!(steps.len(), crate::uninstall::titles().len(), "{seen}");
    for (at, line) in steps.iter().enumerate() {
        assert!(line.starts_with(&format!("step {}:", at + 1)), "{line}");
    }
    let ended = |at: usize| steps[at].split_once(": ").map(|(_, how)| how).unwrap_or_default();
    assert_eq!([ended(0), ended(1), ended(2), ended(3)], ["done", "done", "done", "nothing"], "the hooks, the skill link and Codex's tools; Claude Code's status line was not Cursio's: {steps:?}");
    assert_eq!([ended(4), ended(5)], ["nothing", "nothing"], "no completions and no link of the command in this home");
    assert_eq!([ended(6), ended(7)], ["done", "done"], "the login item and the session server");
    // What was asked of the machine, in order: the list of Codex, then zsh (the completions), then the login item and, last of all, the server, which ends the panes.
    assert_eq!(room.record.lines(), [format!("tools off {}", the_key(VendorId::Codex)), "zsh asked".to_string(), "login item off".to_string(), "end server".to_string()]);
    assert!(room.record.of("verb").is_empty(), "no step was run as the command line runs it");
    for agent in [VendorId::Claude, VendorId::Codex] {
        assert_eq!(standing(&room, agent), (false, false), "{agent:?}");
    }
    // What stays is read when the sheet opens and again after the steps, and the one button says what it does with the app.
    assert!(seen.contains("stays: ") && !seen.contains("stays: 0 places"), "{seen}");
    let app = room.home.join("Applications").join("Cursio.app");
    assert!(seen.contains(&format!("last: move {} to the Trash", app.display())), "{seen}");
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("leave-finish") && !boxes.has("leave-go"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(*quits.borrow(), 0, "the window is still open: the person has the last word");
    press_button(cx, &room, "leave-finish");
    assert_eq!(room.record.of("trash"), [app.display().to_string()], "the app is moved by the one seam, and only here");
    assert_eq!(*quits.borrow(), 1, "the window is asked to quit and end the panes once");
}

#[gpui_kit::test]
fn when_the_move_to_the_trash_fails_the_sheet_says_why_quits_nothing_and_offers_the_app_in_finder(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let room = the_room(cx, Page::About, "leave-trash-fails", &["Claude Code"], |stand| stand.trash_fails = Some("it is in use"));
    let quits = count_quit_and_end(cx, &room.view);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    press_button(cx, &room, "leave-go");
    press_button(cx, &room, "leave-finish");
    let app = room.home.join("Applications").join("Cursio.app");
    let seen = said_of(cx, &room);
    assert!(seen.contains("trash failed: it is in use"), "{seen}");
    assert!(seen.contains(&format!("last: show {} in Finder", app.display())), "the app is shown where the move could not be made: {seen}");
    assert_eq!(*quits.borrow(), 0, "the window does not quit with the app still there");
    press_button(cx, &room, "leave-finish");
    assert_eq!(room.record.of("show"), [app.display().to_string()]);
    assert_eq!(room.record.of("trash").len(), 1, "the move is not tried a second time by the button that now shows the app");
    assert_eq!(*quits.borrow(), 0);
}

#[gpui_kit::test]
fn an_app_that_is_not_in_applications_is_shown_in_finder_and_never_moved_and_a_program_that_is_no_app_has_nothing_to_move(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    // In the Downloads folder: nothing here moves it, the one button shows it.
    let room = the_room(cx, Page::About, "leave-downloads", &["Claude Code"], |stand| {
        let app = stand.home.join("Downloads").join("Cursio.app");
        std::fs::create_dir_all(&app).unwrap();
        stand.app = Some(app);
    });
    let quits = count_quit_and_end(cx, &room.view);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    press_button(cx, &room, "leave-go");
    let app = room.home.join("Downloads").join("Cursio.app");
    assert!(said_of(cx, &room).contains(&format!("last: show {} in Finder", app.display())), "{}", said_of(cx, &room));
    press_button(cx, &room, "leave-finish");
    assert_eq!(room.record.of("show"), [app.display().to_string()]);
    assert!(room.record.of("trash").is_empty(), "an app that is not in Applications is never moved from here");
    assert_eq!(*quits.borrow(), 0);
    assert!(said_of(cx, &room).contains("leave sheet: mac, done"), "the sheet stays, for the person to put away");
    // The one button at the foot is the act; the sheet is put away with Escape, as it is where the app is moved.
    hit_key(cx, &room, "escape");
    assert!(!said_of(cx, &room).contains("leave sheet"));

    // A program that is not an app at all. The first window's lock is let go first: a window test holds the lock of the windows, and a second `lock_window` in the same thread waits for
    // the first for ever (it stood on this line, and every other window test of the process stood behind it).
    drop(room);
    let room = the_room(cx, Page::About, "leave-no-app", &["Claude Code"], |stand| stand.app = None);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    press_button(cx, &room, "leave-go");
    assert!(said_of(cx, &room).contains("last: no app"), "{}", said_of(cx, &room));
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("leave-close") && !boxes.has("leave-finish"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(room.record.of("trash").is_empty() && room.record.of("show").is_empty());
}

#[gpui_kit::test]
fn the_sheet_of_this_mac_may_be_pressed_with_no_agent_that_has_anything_and_still_ends_the_server_and_the_login_item(cx: &mut TestAppContext) {
    if the_environment_says_where_scripts_are() {
        return;
    }
    let room = the_room(cx, Page::About, "leave-mac-bare", &[], |_| {});
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    assert!(drawn(cx, room.handle).has("leave-go"), "the steps after the agents are the sheet's whether or not an agent has anything");
    press_button(cx, &room, "leave-go");
    assert!(said_of(cx, &room).contains("leave sheet: mac, done"));
    assert_eq!(room.record.of("login item off").len() + room.record.of("end server").len(), 2);
    assert!(room.record.of("tools off").is_empty() && room.record.of("status line back").is_empty());
}

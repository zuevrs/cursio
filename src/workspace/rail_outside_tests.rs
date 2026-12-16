//! The agents that run outside Cursio are on the rail only when `[rail] outside` is on (his A1107a, the form `rail_outside`, `hide_default`): it is off until a person turns it on, so a chat of
//! Cursor, a session in iTerm or one over ssh that tells Cursio about itself through hooks is no tile, no number among the tiles, no count on the chip of the computer (which the Dock and the
//! menu bar read) and no banner or tone, until the switch is turned on. Turned on, what the window was last told is there at once, with no banner for it; turned off again, it goes at once, and
//! a card that was open for such an agent goes with it.
//!
//! The window is the shell over a session that is closed, the way `settings_toggle_tests` has it, and what the server says is handed to the workspace as the session would hand it over
//! (`Workspace::on_elsewhere`); the key is changed as `Shell::apply_config` changes it for the workspace (`Workspace::apply_config`). What the system is told is read where the workspace says
//! it (`WorkspaceEvent::Notify` and `Tone`): nothing that is not said there reaches a banner. The server's own gate on the same key is tested in `server.rs`.

use super::elsewhere::FIRST;
use super::settings_toggle_tests::{Opened, opened_with, settle};
use super::*;
use crate::config::Config;
use crate::notify::Kind;
use crate::wire::{AgentState, Elsewhere};
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// What the workspace said to the shell to be told to the user: a banner or a tone, with the kind and the words, which are the title, a new line and the body.
type Said = Rc<RefCell<Vec<(&'static str, Kind, String)>>>;

/// The window is said to be away for as long as this lives, so that what is told of an agent is told to the user and not held back because the window is in front.
struct Away;

impl Away {
    fn now() -> Away {
        crate::notify::pretend_active(Some(false));
        Away
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// The program's own settings with the switch as the test says it.
fn with(outside: bool) -> Config {
    let mut config = Config::default();
    config.rail.outside = outside;
    config
}

/// A chat of Cursor that tells Cursio of itself through the hooks it shares with Claude Code, as the server hands it to a window.
fn cursor_chat(state: AgentState) -> Elsewhere {
    Elsewhere {
        key: "cursor:chat-7".into(),
        agent: "Cursor Agent".into(),
        host: "Cursor".into(),
        cwd: Some("/work/app".into()),
        state,
        message: (state == AgentState::Waiting).then(|| "Wants to run ls".to_string()),
        task: None,
        activity: None,
        session: Some("chat-7".into()),
        serial: 1,
        for_secs: 3,
        quiet_ms: 0,
        stale_after_ms: 90_000,
    }
}

/// A window with its config as the test says it, away, and what its workspace says to be told to the user written down.
fn scene(cx: &mut TestAppContext, config: Config) -> (Opened, Said, Away) {
    let away = Away::now();
    let o = opened_with(cx, config);
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    let said: Said = Rc::default();
    let log = said.clone();
    cx.update(|cx| {
        cx.subscribe(&local, move |_, event: &WorkspaceEvent, _| match event {
            WorkspaceEvent::Notify(note) => log.borrow_mut().push(("banner", note.kind, format!("{}\n{}", note.title, note.body))),
            WorkspaceEvent::Tone(note) => log.borrow_mut().push(("tone", note.kind, format!("{}\n{}", note.title, note.body))),
            _ => {}
        })
        .detach();
    });
    (o, said, away)
}

/// The server says which agents run outside Cursio, as the session hands it to the window.
fn the_server_says(cx: &mut TestAppContext, o: &Opened, rows: Vec<Elsewhere>) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| local.update(cx, |ws, cx| ws.on_elsewhere(rows, window, cx))).expect("the window is open");
    settle(cx, o);
}

/// The key is changed, as the shell changes it for every workspace when the file or the switch of Settings says so.
fn turn(cx: &mut TestAppContext, o: &Opened, on: bool) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    cx.update(|cx| local.update(cx, |ws, cx| ws.apply_config(&with(on), cx)));
    settle(cx, o);
}

/// What the rail shows, as a script's `rail` step writes it.
fn rail(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.rail_report(cx))
}

/// What the workspace asks for now, and what the chip of this computer carries: the number that the tabs, the menu bar and the Dock are drawn from.
fn counts(cx: &mut TestAppContext, o: &Opened) -> (usize, usize) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    local.read_with(cx, |ws, cx| (ws.attention(), ws.machines.read(cx).waiting()))
}

#[gpui_kit::test]
fn with_the_switch_off_an_agent_outside_cursio_is_no_tile_no_count_and_no_banner(cx: &mut TestAppContext) {
    // A window of the program's own settings: the switch is off until it is turned on.
    let (o, said, _away) = scene(cx, Config::default());
    the_server_says(cx, &o, vec![cursor_chat(AgentState::Waiting)]);
    let report = rail(cx, &o);
    assert!(report.contains("\nagents: 0\n"), "no tile: {report}");
    assert!(!report.contains("Cursor Agent") && !report.contains("outside:"), "nothing of it is drawn: {report}");
    assert_eq!(counts(cx, &o), (0, 0), "no count on the computer's chip");
    assert!(said.borrow().is_empty(), "no banner and no tone, though the agent asks and the window is away: {:?}", said.borrow());
    // The workspace keeps what it was told and hands out none of it.
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    assert!(local.read_with(cx, |ws, _| ws.elsewhere_agents().is_empty()), "the list that the rail is made from is empty");
    // What comes next is as hidden: an agent that fails, and a second one.
    let mut failed = cursor_chat(AgentState::Error);
    failed.serial = 2;
    let mut other = cursor_chat(AgentState::Working);
    other.key = "cursor:chat-8".into();
    the_server_says(cx, &o, vec![failed, other]);
    assert!(rail(cx, &o).contains("\nagents: 0\n"));
    assert_eq!((counts(cx, &o), said.borrow().len()), ((0, 0), 0));
}

#[gpui_kit::test]
fn with_the_switch_on_the_same_agent_is_one_tile_named_cursor_agent_with_its_count_and_one_banner(cx: &mut TestAppContext) {
    let (o, said, _away) = scene(cx, with(true));
    the_server_says(cx, &o, vec![cursor_chat(AgentState::Waiting)]);
    let report = rail(cx, &o);
    assert!(report.contains("\nagents: 1\n"), "one tile: {report}");
    assert!(report.contains("\n1: Cursor Agent | "), "named for what it is: {report}");
    assert!(report.contains("   outside: Cursor | folder /work/app |"), "with the app it runs in: {report}");
    assert_eq!(counts(cx, &o), (1, 1), "it asks, and the chip of the computer counts it");
    let said = said.borrow();
    assert_eq!(said.iter().filter(|(way, ..)| *way == "banner").count(), 1, "one banner while the window is away: {said:?}");
    // Mended to the new fact: the title says where the agent is (the folder it runs in, then the app that holds it) and the body says who asks.
    let (folder_first, who_asks) = (
        |title: &str| matches!((title.find("app"), title.find("Cursor")), (Some(folder), Some(host)) if folder < host),
        |body: &str| body.starts_with("Cursor Agent"),
    );
    assert!(
        said.iter().all(|(_, kind, words)| {
            let (title, body) = words.split_once('\n').unwrap_or_default();
            *kind == Kind::Waiting && folder_first(title) && who_asks(body)
        }),
        "it says where it is and who asks: {said:?}"
    );
}

#[gpui_kit::test]
fn turning_the_switch_on_shows_what_the_window_was_told_and_turning_it_off_takes_it_away_with_no_banner_either_way(cx: &mut TestAppContext) {
    let (o, said, _away) = scene(cx, Config::default());
    the_server_says(cx, &o, vec![cursor_chat(AgentState::Waiting)]);
    assert!(rail(cx, &o).contains("\nagents: 0\n") && counts(cx, &o) == (0, 0), "off: nothing");
    // On: what the window holds is there at once, drawn and counted, with nothing said again by the server and no banner for what was already asked.
    turn(cx, &o, true);
    let report = rail(cx, &o);
    assert!(report.contains("\nagents: 1\n") && report.contains("\n1: Cursor Agent | "), "on: the tile, at once: {report}");
    assert_eq!(counts(cx, &o), (1, 1), "on: the count follows, though no word came from the server");
    // Off again: the tile and the count go at once.
    turn(cx, &o, false);
    let report = rail(cx, &o);
    assert!(report.contains("\nagents: 0\n") && !report.contains("Cursor Agent"), "off: no tile is left: {report}");
    assert_eq!(counts(cx, &o), (0, 0), "off: the chip of the computer says nothing is asked");
    // And on once more, and the same agent is back as it was.
    turn(cx, &o, true);
    assert!(rail(cx, &o).contains("\n1: Cursor Agent | ") && counts(cx, &o) == (1, 1));
    assert!(said.borrow().is_empty(), "the switch is no news of an agent: {:?}", said.borrow());
}

#[gpui_kit::test]
fn a_card_that_is_open_when_the_switch_is_turned_off_is_shut_and_no_tile_stays(cx: &mut TestAppContext) {
    let (o, _said, _away) = scene(cx, with(true));
    the_server_says(cx, &o, vec![cursor_chat(AgentState::Waiting)]);
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.rail_do("pick", "1", window, cx))).expect("the window is open");
    settle(cx, &o);
    let open = rail(cx, &o);
    assert!(open.contains(&format!("card: Cursor Agent (pane {FIRST})\n")), "the card of the agent is open: {open}");
    // The switch is turned off with the card up: the card goes with its agent, and nothing of it is left on the rail.
    turn(cx, &o, false);
    let shut = rail(cx, &o);
    assert!(shut.contains("card: none\n"), "the card is shut: {shut}");
    assert!(shut.contains("\nagents: 0\n") && !shut.contains("Cursor Agent"), "no stale tile: {shut}");
    // Turned on again, the tile is back and no card is brought up by itself.
    turn(cx, &o, true);
    let back = rail(cx, &o);
    assert!(back.contains("\nagents: 1\n") && back.contains("card: none\n"), "the tile is back and the card is not: {back}");
}

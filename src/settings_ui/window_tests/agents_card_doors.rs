//! The doors of an OPEN card on the Agents page, one agent after another: the names that a script presses by (`ctl catalogue-check-codex`) and
//! that a window test draws, for each of the nine agents of the first screen. They are read from the card as it was drawn before the card
//! was laid out in four groups (the same names from the scenes that open each card in a home of their own): a control may move inside the
//! card or into a fold that a script opens first, and it never loses its name. A new card draws every one of these.

use super::agent_list::{entries_named, home_of, the_list};
use super::agents_calm::open_panel;
use super::*;
use crate::catalogue::State;
use agents_page::Places;

/// One agent of the first screen: its name in the catalogue, the id that its card's controls are named by, the short key that its account and
/// small-job controls are named by, whether the card has the account chip and `Add account`, and whether it has an address to open and a
/// line to install it by (where this system has the line: `has_a_line`).
struct Agent {
    name: &'static str,
    id: &'static str,
    key: &'static str,
    chip: bool,
    add: bool,
    links: bool,
}

const NINE: [Agent; 9] = [
    Agent { name: "Claude Code", id: "claude-code", key: "claude", chip: true, add: true, links: true },
    Agent { name: "Codex", id: "codex", key: "codex", chip: true, add: true, links: true },
    Agent { name: "Gemini CLI", id: "gemini-cli", key: "gemini", chip: true, add: false, links: true },
    Agent { name: "Cursor Agent", id: "cursor-agent", key: "cursor", chip: true, add: true, links: true },
    Agent { name: "OpenCode", id: "opencode", key: "opencode", chip: true, add: true, links: true },
    Agent { name: "omp", id: "omp", key: "omp", chip: true, add: true, links: true },
    Agent { name: "pi", id: "pi", key: "pi", chip: true, add: false, links: true },
    Agent { name: "Grok", id: "grok", key: "grok", chip: false, add: false, links: false },
    Agent { name: "dsh", id: "dsh", key: "dsh", chip: true, add: false, links: false },
];

/// What the card of every agent that is here draws, by the name of its control (`ID` and `KEY` stand for the two names above).
const HERE: [&str; 8] = [
    "catalogue-start-ID",
    "catalogue-check-ID",
    "catalogue-default-ID",
    "opens-ID-thread",
    "opens-ID-terminal",
    "settings-small-job-KEY",
    "settings-small-job-KEY-same",
    "settings-small-job-note-KEY",
];

fn named(door: &str, agent: &Agent) -> String {
    door.replace("ID", agent.id).replace("KEY", agent.key)
}

/// Whether the catalogue has a line to install `agent` by on this system: the card draws `Install…` for an agent that has one and for no other. Codex and
/// OpenCode have none on Windows, where their card says that they have no native way there (`vendors::windows`), and a door that is not drawn is not lost.
fn has_a_line(agent: &Agent) -> bool {
    !entries_named(&[agent.name])[0].how_to_install.is_empty()
}

/// The names that the open card of `agent` drew, as it stands in `state` (`here` for an agent that is installed).
fn doors_of(agent: &Agent, here: bool) -> Vec<String> {
    let mut doors: Vec<String> = Vec::new();
    if here {
        doors.extend(HERE.iter().map(|door| named(door, agent)));
        if agent.add {
            doors.push(format!("agent-account-add-{}", agent.key));
        }
    } else {
        doors.extend(["opens-ID-thread", "opens-ID-terminal"].iter().map(|door| named(door, agent)));
    }
    if agent.chip {
        doors.push(format!("account-switch-{}", agent.key));
    }
    if agent.links {
        doors.push(format!("catalogue-homepage-{}", agent.id));
        if has_a_line(agent) {
            doors.push(format!("catalogue-install-{}", agent.id));
        }
    }
    doors
}

#[gpui_kit::test]
fn the_open_card_of_each_agent_that_is_here_draws_the_doors_it_had(cx: &mut TestAppContext) {
    let home = home_of("doors-here");
    let agents = entries_named(&NINE.map(|agent| agent.name));
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    let mut missing = Vec::new();
    for agent in &NINE {
        let boxes = open_panel(cx, handle, &view, agent.id);
        missing.extend(doors_of(agent, true).into_iter().filter(|door| !boxes.has(door)).map(|door| format!("{}: {door}", agent.id)));
        // What the card of an agent that is here does not draw: no step to install it, as its row says it is ready.
        assert!(!boxes.has(&format!("setup-out-{}", agent.id)), "{}: nothing of Cursio's is in it to take out", agent.id);
    }
    assert!(missing.is_empty(), "doors that an open card no longer draws: {missing:?}");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_open_card_of_each_agent_that_is_not_installed_draws_the_doors_it_had_and_no_start_or_check(cx: &mut TestAppContext) {
    let home = home_of("doors-not-here");
    let agents = entries_named(&NINE.map(|agent| agent.name));
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::NotFound)).collect(), &home);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.catalogue.all = true;
            cx.notify();
        })
    })
    .unwrap();
    let mut missing = Vec::new();
    for agent in &NINE {
        let boxes = open_panel(cx, handle, &view, agent.id);
        missing.extend(doors_of(agent, false).into_iter().filter(|door| !boxes.has(door)).map(|door| format!("{}: {door}", agent.id)));
        for door in ["catalogue-start-ID", "catalogue-check-ID"] {
            assert!(!boxes.has(&named(door, agent)), "{}: {door} is not on the card of an agent that is not installed", agent.id);
        }
    }
    assert!(missing.is_empty(), "doors that an open card no longer draws: {missing:?}");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_open_card_of_an_agent_that_cursio_is_in_draws_take_cursio_out(cx: &mut TestAppContext) {
    let home = home_of("doors-set-up");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    assert!(agents_page::change(&places, welcome::Agent::Codex, false).is_empty(), "Codex is set up whole");
    let agents = entries_named(&["Codex"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    let boxes = open_panel(cx, handle, &view, "codex");
    assert!(boxes.has("setup-out-codex"), "Take Cursio out of it is a door of the card: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&home);
}

//! What may move (A829: "the work of an agent is told in too many places that move, and the rail's is a circle"). The window tells the work of ONE Thread by ONE thing
//! that moves, the live line at the end of the Thread (`work_motion`); the marks of its tab and head and the dot of its pill stand still while it does, a tab that is
//! not in front keeps its creature alive, and the rail shows the tab's own. That stays true only if a new thing that moves is looked at when it is made, so every
//! place of the program that puts something in motion for as long as it is drawn is a row below:
//!
//! - what MOVES: a `spinner(` (the arc), a `Shimmer::new(` (a word with a band that sweeps), a `breathing(` (a dot that pulses) or a `.repeat()` (an animation that
//!   begins again for as long as it is on the screen), counted in the program of each file;
//! - what ASKS: a call of `work_motion::dots`, `work_motion::moves_for` or `work_motion::rail_dots`, which says which place of the window it is (`Place::Tab`,
//!   `Head`, `Pill`, `Line`, `Rail`, `Elsewhere`, `Review`): those are the places that tell an agent's work and that take the one rule, `moves_for`;
//! - and the REASON that the thing may move: it asks the rule, or it is no agent's work (a load, a connection, a save), or it is inside the rows of a Thread and is
//!   listed here for the next look.
//!
//! A new mover with no row fails here until its file has one, and a row that says more than its file has fails too: the table only changes with the code. The
//! unit tests of a file are not read (`programs`), and the tests of this table are not part of the program.

use super::*;
use std::collections::BTreeMap;

/// The places of the window that tell an agent's work, in the words of `work_motion::Place::slug`: said here too because this table is read in the build that has no
/// window (`work_motion` is not there), and the test at the end says that the two lists are one.
const PLACES: &[&str] = &["tab", "head", "pill", "line", "rail", "elsewhere", "review"];

/// The kinds of a thing that moves, and the text that makes each: counted as calls (`is_a_call`: not a method, not a longer name, not a definition, not a comment).
const MOVERS: &[(&str, &[&str])] = &[
    ("spinner", &["spinner("]),
    ("shimmer", &["Shimmer::new("]),
    ("breathing", &["breathing("]),
];

/// An animation that begins again when it ends: counted as the text, in a line that is not a comment.
const REPEAT: &str = ".repeat()";

/// Every file that moves: its path, what moves in it ("spinner 2, shimmer 1"; `-` for nothing), what it asks of `work_motion` by the place it names
/// ("tab 3"; `-` for nothing) and the reason.
const MOVES: &[(&str, &str, &str, &str)] = &[
    ("src/chat_states.rs", "spinner 1", "-", "the wait of a session that loads, which says that it loads: no agent is at work in it"),
    // The panel of a side question (`/btw` in an omp Thread) pulses as the side Thread's card does: its waiting line while omp has not begun to write, and the agent's mark in its head while an answer is on its way.
    ("src/chat_ui/btw_panel/card.rs", "breathing 2", "-", "the panel of a side question is asked on the side of a Thread, as the side Thread's card is: its waiting line and its agent mark pulse while an answer is on its way"),
    // MENDED to the new fact: the eye under a turn that is being reviewed carries the creature that tells work (it asks the rule as the card of that review does), so the file asks for the place of a review.
    ("src/chat_ui/cards.rs", "spinner 1", "review 1", "the card of an agent that is on its way up: a start, with no live line yet, and the pill's own start is the other; the eye under a turn that a review is reading carries the creature of that review"),
    ("src/chat_ui/isolation.rs", "spinner 1", "-", "a worktree that is being made for the Thread: a job of the machine and not the agent's work"),
    // MENDED to the new fact: the creature that stood before the live line's words is gone (Cursor's live row is the swept word alone), so the line is its verb's shimmer again.
    ("src/chat_ui/live_line.rs", "shimmer 1", "line 1", "the live line: the one thing that moves for the Thread in front, its verb swept"),
    // MENDED to the new fact (build322): the first menu's tab of an agent whose models are being read draws the arc once, in the line `Reading the models`.
    ("src/chat_ui/model_menu/tabs_view.rs", "spinner 1", "-", "the wait of a read of another agent's models for its tab of the first menu: a job of the machine that ends by itself, and no agent is at work in a Thread"),
    // The status line of the card of a subagent (his A1061a, Cursor's `shimmer` of an active status) is a `Rolling` that sweeps its words while it rests: one more mover for each subagent at work.
    ("src/chat_ui/motion.rs", "shimmer 1", "-", "inside the rows of a Thread: the status of a subagent that an agent runs by itself, swept while it works, as the verb of a tool that runs is"),
    ("src/chat_ui/omp_settings/sheet.rs", "spinner 1", "-", "a setting of omp that is being saved: a write, not the agent's work"),
    // A new row: the card of a review that is being read has the creature in its head, with the seconds since the press. A review has no live line of its own, so the card asks the rule for its own place (`Place::Review`), which always moves.
    ("src/chat_ui/reviewer/card.rs", "-", "review 1", "the card of a review that an agent is reading draws the one mark that tells work, in its head: a review is no turn of the Thread in front and has no live line, so the card is its own place"),
    // MENDED to the new fact: the arc of the old roster's row went with that row; the list of the helpers (`subagent_list`) marks one at work by a dot that stands still, so the file has one arc less.
    ("src/chat_ui/rich.rs", "spinner 1, shimmer 1", "-", "inside the rows of a Thread: the verb of a tool that runs and the step of a plan that is doing, named for the next look"),
    // MENDED to the new fact (b2489): the line of a batch that is still open says its present verb swept, as the verb of a call that runs is (`Running 69 commands`), so the file has a second shimmer.
    ("src/chat_ui/rows.rs", "shimmer 2", "-", "inside the rows of a Thread: the words of a thought that goes on and the action of the line of a batch that is open, named for the next look"),
    ("src/chat_ui/side/card.rs", "breathing 2", "-", "the side Thread is a Thread of its own, asked on the side of another: its own mark pulses while it works"),
    ("src/chat_ui/side/live.rs", "shimmer 1", "-", "the live line of the side Thread: a second Thread, so a second line that moves is right"),
    ("src/chat_ui/sign_in_way.rs", "spinner 1", "-", "the arc of an agent that signs itself in over the pill, as the arc of one that starts: the person is at the agent's page in a browser, so no live line stands and no agent is at work in a Thread"),
    // His A1061a: a subagent that an agent runs by itself is a card with the dots of Cursor's own card; it is another agent's work and not the Thread's own, so it asks as the marks of other agents do.
    // The arc in the corner of his message while the turn that it starts runs (b3262, Cursor's own): there at rest, and Stop takes its place under the pointer. A second thing that moves in the Thread beside the live line, as the arc of a call that runs is.
    ("src/chat_ui/user_state.rs", "spinner 1", "-", "inside the rows of a Thread: the arc in the corner of the message that the running turn answers, which gives way to Stop under the pointer, named for the next look"),
    ("src/chat_ui/view_strips.rs", "spinner 2, shimmer 2", "pill 2", "the pill asks the rule (still while the live line stands); the arcs are a computer that reconnects and an agent that starts, which have no live line"),
    ("src/controls.rs", "spinner 1", "-", "the waiting state of a block of settings that is not ready: not an agent's work"),
    ("src/design/gallery.rs", "spinner 1", "-", "the page of the design shows the loader beside the other marks of a state"),
    ("src/files_list.rs", "spinner 1", "-", "the ring in a folder's own place while what is in the folder is being read: a job of the machine that ends by itself, and no agent is at work in a Thread"),
    ("src/machines.rs", "breathing 2", "-", "a computer that connects or reconnects: a link, not an agent's work"),
    ("src/mark.rs", "-", "elsewhere 1, tab 1", "the tile of a mark asks for a helper, a card or a chip, and the lone mark of a line asks for a tab"),
    // A new row (the table is mended to the new fact): the row of a tab at work in the one search says so with the same sign as the tab list at the side, before how long it has worked.
    ("src/palette/rows.rs", "-", "tab 1", "the row of a tab at work in the one search asks the rule for the sign of its work, as the tab bar does, and the lit row's sign turns only where motion is wanted"),
    // MENDED to the new fact (design58_rail_modern_look): the corner mark of the strip's tile (`corner::view`) is asked for the same dots, a call more.
    ("src/rail_ui.rs", "-", "rail 3", "the rail's tile, its open tile and the corner mark of its tile turn the same dots as the tab's mark; the sliver it rests as has no mark of an agent and draws nothing that moves"),
    // b4156, a new row (the table is mended to the new fact): the strip of three sample tabs over the tab switches of Settings has one tab at work, and draws its sign as the bar does.
    ("src/settings_ui/tab_icons_preview.rs", "-", "tab 1", "the sample tab at work in the strip over the tab switches asks the rule for the sign of its work, as the tab bar does, and is in front, where the rule keeps it still"),
    ("src/shell.rs", "breathing 1", "-", "the dot of a computer that is connecting: a link, not an agent's work"),
    ("src/tsp_view.rs", "breathing 1", "-", "the dot that omp's own screen draws for a document it shows: the program tells its work there, in its own surface"),
    // The first card's line that says the agents are being looked for has the ring that turns (2026-11-22): the person is told that it is being done and that nothing is stuck.
    ("src/welcome_ui.rs", "spinner 1", "-", "the ring of the first card while the agents of this computer are looked for: a look that ends by itself, and no agent is at work in a Thread"),
    // MENDED to the new fact: the dotted loader is gone (the creature of `work_motion` is the one mark of work), so the file has the beat of the arc and of the dot alone.
    ("src/widgets.rs", "repeat 1", "-", "the beat of the arc and of the breathing dot: what every mover above is made of"),
    ("src/widgets/shimmer.rs", "repeat 1", "-", "the sweep of a shimmer: what every shimmer above is made of"),
    // MENDED to the new fact: the creature that is the mark of work (what the heads, the pill, the rail and the card of a review ask for; the live line has none now) has one loop of under two seconds, so the file has a repeat.
    // MENDED to the new fact (b3316): `sign` draws the three dots that light one after the other for a tab at work, a turn in 1.2 s, a second repeat.
    ("src/work_motion.rs", "repeat 2", "-", "the one place that draws the creature that the heads, the pill, the rail and the card of a review ask for, and the sign of a tab at work"),
    ("src/workspace/browser_view.rs", "breathing 2", "-", "the dot of a page that the agent drives: the browser pane has no live line"),
    // b3420 (his A1065a, a new row, the table is mended to the new fact): the line along the foot of the address has a lit part that crosses it again and again for as long as a page loads.
    ("src/workspace/browser_view/loading_bar.rs", "repeat 1", "-", "the lit part of the line under the address while a page loads: a load, not an agent's work; where motion is not wanted the line is one steady bar"),
    ("src/workspace/empty_window.rs", "repeat 1", "-", "the ripple of the window that has no tab: no agent in it"),
    ("src/workspace/float/frame.rs", "-", "head 1", "the head of a floating pane asks the rule"),
    ("src/workspace/float/morph.rs", "-", "elsewhere 1, head 1", "the tile of a card on its way is the head's while it is nearer the head and the chip's while it is nearer the chip, so it asks the rule as each of them does"),
    ("src/workspace/files_view.rs", "spinner 1", "-", "the ring over the words of the Files tab while the files are being read: a job of the machine that ends by itself, and no agent is at work in a Thread"),
    ("src/workspace/pane_view.rs", "-", "head 1", "the head of a pane asks the rule"),
    // A new row (the table is mended to the new fact): the heading of a computer in the list of the vertical tabs has the dot of a computer that is being reached breathe as its chip in the bar does.
    ("src/workspace/sidebar.rs", "breathing 1", "-", "the dot at the end of the heading of a computer that is being reached: a link, not an agent's work, and still where motion is not wanted"),
    // b3330 (his A1065a, a new row): the head of the card of a tab at work has the dots of that work before its line where no program says a number, so it asks the rule too.
    ("src/workspace/tab_facts.rs", "-", "tab 1", "the head of the card of a tab at work has the dots of its work before the line that says how it stands, and asks the rule for them"),
    // b3316 (his A1065a, the table is mended to the new fact): the plate of a tab does not breathe any more, the one thing that moves on its card is the sign of its work.
    ("src/workspace/tab_pulse.rs", "-", "tab 1", "the card of a tab asks the rule for the sign of its work (or the pie of a number a program says): the plate under it stands as it is"),
    // A new row (the table is mended to the new fact): an update that runs where its button was pressed has the quiet arc in its row, and the line of the list's head has it while Update all goes.
    ("src/workspace/update_notice.rs", "spinner 2", "-", "the quiet arc of a row whose update runs and the one before the head's line while Update all goes: a job of the machine that ends by itself, and no agent is at work in a Thread"),
];

/// How many times a call named `name` stands in a program.
fn calls_of(text: &str, name: &str) -> usize {
    text.match_indices(name).filter(|(at, _)| is_a_call(text, *at)).count()
}

/// What moves in a program, by kind.
fn movers_in(text: &str) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for (kind, names) in MOVERS {
        let count: usize = names.iter().map(|name| calls_of(text, name)).sum();
        if count > 0 {
            found.insert((*kind).to_string(), count);
        }
    }
    let repeats: usize = text.lines().filter(|line| !line.trim_start().starts_with("//")).map(|line| line.matches(REPEAT).count()).sum();
    if repeats > 0 {
        found.insert("repeat".to_string(), repeats);
    }
    found
}

/// What a program asks of `work_motion`, by the place that the call names (`Place::Tab` is `tab`); `rail_dots` is always the rail's.
fn asks_in(text: &str) -> BTreeMap<String, usize> {
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for name in ["work_motion::dots(", "work_motion::moves_for("] {
        for (at, _) in text.match_indices(name) {
            if !is_a_call(text, at) {
                continue;
            }
            let rest = text[at + name.len()..].trim_start();
            let rest = rest.strip_prefix("crate::work_motion::").unwrap_or(rest);
            if let Some(place) = rest.strip_prefix("Place::") {
                let word: String = place.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                *found.entry(word.to_lowercase()).or_default() += 1;
            }
        }
    }
    let rail = calls_of(text, "work_motion::rail_dots(");
    if rail > 0 {
        *found.entry("rail".to_string()).or_default() += rail;
    }
    found
}

/// The words of a row's count as a map: "spinner 2, shimmer 1" is `{spinner: 2, shimmer: 1}`, and `-` is none. A word that is no key of `known`, or a number
/// that is not one, gives `Err` with what was read.
fn counts_of(row: &str, known: &[&str]) -> Result<BTreeMap<String, usize>, String> {
    let mut found = BTreeMap::new();
    if row.trim() == "-" {
        return Ok(found);
    }
    for part in row.split(',') {
        let (word, number) = part.trim().split_once(' ').ok_or_else(|| format!("`{part}` is not `word number`"))?;
        let number = number.trim().parse::<usize>().map_err(|_| format!("`{number}` is not a number"))?;
        if !known.contains(&word) || number == 0 {
            return Err(format!("`{word} {number}` is no kind of a thing that moves here, or none of it"));
        }
        if found.insert(word.to_string(), number).is_some() {
            return Err(format!("`{word}` is said twice"));
        }
    }
    Ok(found)
}

fn kinds() -> Vec<&'static str> {
    MOVERS.iter().map(|(kind, _)| *kind).chain(["repeat"]).collect()
}

fn places() -> Vec<&'static str> {
    PLACES.to_vec()
}

#[test]
fn every_thing_that_moves_is_a_row_with_its_reason_and_the_table_follows_the_code() {
    let kinds = kinds();
    let places = places();
    let mut wrong = Vec::new();
    let mut seen_files = Vec::new();
    for (file, text) in programs() {
        let (moves, asks) = (movers_in(&text), asks_in(&text));
        let row = MOVES.iter().find(|(name, ..)| *name == file);
        match (row, moves.is_empty() && asks.is_empty()) {
            (None, true) => {}
            (None, false) => wrong.push(format!(
                "{file}: moves {moves:?} and asks {asks:?} and has no row: a new moving thing needs a row and a reason, and a place of the window that tells an agent's work asks `work_motion`"
            )),
            (Some(_), true) => wrong.push(format!("{file}: has a row and nothing moves in it any more: take the row out")),
            (Some((_, said_moves, said_asks, _)), false) => {
                seen_files.push(file.clone());
                match (counts_of(said_moves, &kinds), counts_of(said_asks, &places)) {
                    (Ok(said_moves), Ok(said_asks)) => {
                        if said_moves != moves {
                            wrong.push(format!("{file}: moves {moves:?} and the row says {said_moves:?}"));
                        }
                        if said_asks != asks {
                            wrong.push(format!("{file}: asks {asks:?} and the row says {said_asks:?}"));
                        }
                    }
                    (Err(why), _) | (_, Err(why)) => wrong.push(format!("{file}: the row is wrong: {why}")),
                }
            }
        }
    }
    for (file, _, _, reason) in MOVES {
        if !seen_files.iter().any(|seen| seen == file) {
            wrong.push(format!("{file}: has a row and is no file of the program that moves: take the row out"));
        }
        if reason.split_whitespace().count() < 6 {
            wrong.push(format!("{file}: the reason `{reason}` is too short to say why it may move"));
        }
    }
    let mut files: Vec<&str> = MOVES.iter().map(|(file, ..)| *file).collect();
    files.sort_unstable();
    if files.windows(2).any(|pair| pair[0] == pair[1]) {
        wrong.push("a file has two rows".to_string());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_place_that_tells_an_agents_work_is_asked_by_the_code_that_draws_it() {
    // A place that the code never asks about is a rule that nothing follows: the table says where each is asked.
    for place in places() {
        let asked_by: Vec<&str> = MOVES
            .iter()
            .filter(|(_, _, asks, _)| counts_of(asks, &places()).is_ok_and(|asks| asks.contains_key(place)))
            .map(|(file, ..)| *file)
            .collect();
        assert!(!asked_by.is_empty(), "the place `{place}` of `work_motion` is asked by no file of the program");
    }
}

#[test]
fn the_rows_say_only_kinds_and_places_that_exist() {
    let (kinds, places) = (kinds(), places());
    for (file, moves, asks, _) in MOVES {
        assert!(counts_of(moves, &kinds).is_ok(), "{file}: {moves}");
        assert!(counts_of(asks, &places).is_ok(), "{file}: {asks}");
    }
    assert!(counts_of("spinner 1, tab 1", &["spinner"]).is_err(), "a word that is no kind is refused");
    assert!(counts_of("spinner 0", &["spinner"]).is_err(), "none of a kind is no row");
    assert!(counts_of("spinner 1, spinner 2", &["spinner"]).is_err(), "a kind is said once");
    assert_eq!(counts_of("-", &["spinner"]), Ok(BTreeMap::new()));
}

#[cfg(feature = "gui")]
#[test]
fn the_places_of_the_table_are_the_places_of_the_code() {
    let in_code: Vec<&str> = crate::work_motion::Place::ALL.iter().map(|place| place.slug()).collect();
    assert_eq!(in_code, PLACES, "a place that `work_motion` has and this table has not (or the other way) is a rule that one of them does not know");
}

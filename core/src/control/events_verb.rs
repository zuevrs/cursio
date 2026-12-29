//! `cursio events [--json] [--pane N]... [--kind NAME]...`: what happens in the panes, a line each, for a script that listens (`server_events`). The session server tells a connection that says `Request::Events`
//! each pane that appears or goes, each change of an agent's state, each bell, title and folder, and each program that ends (and, from a server that says `events_more`, each name, parent, Manager mark and new tab, and a gap
//! mark where a listener that fell behind lost some), and this prints them as they come until the person stops it (Ctrl-C, or the reader of
//! the pipe goes) or the server ends. `--pane` and `--kind` ask the server for some panes and some kinds only.
//!
//! What a line says (`json_line`, `words_line`) is pure, so a test can hold the keys and the words without a server. The JSON of every line has the same keys, whatever happened: the ones that `cursio ps --json` has
//! for the same things, and `title`, so that a script reads the pane as it stood just after without asking again.

use super::*;
use crate::wire::{EventKind, PaneEvent, READS_EVENTS, READS_EVENTS_MORE};

/// What `events` says to a server that was started by a build before it: that server cannot read the word and would hang up (it said no `events` in its welcome). That is told in words, the server is not
/// broken: it is old.
const OLDER_SERVER_FOR_EVENTS: &str = "the session server was started by an older Cursio that does not know `events`. \
     Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again";

/// What one line of `cursio events` asked: whether the lines are JSON, and which panes and kinds are wanted (none named is all).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    json: bool,
    panes: Vec<u32>,
    kinds: Vec<EventKind>,
}

/// What the words after `events` ask.
fn read(rest: &[String]) -> Result<Asked, String> {
    let args = Args::read(rest, &["--json"], &["--pane", "--kind"])?;
    if let Some(word) = args.words.first() {
        return Err(format!("events takes no words: it tells what happens in every pane (cursio events [--json] [--pane N]... [--kind NAME]...); `{word}`?"));
    }
    Ok(Asked { json: args.flag(&["--json"]), panes: panes_named(&args.options(&["--pane"]))?, kinds: kinds_named(&args.options(&["--kind"]))? })
}

/// The panes that `--pane` named, each once, in the order given: the numbers that `cursio ps` says, one for each `--pane` or several with commas.
fn panes_named(given: &[&str]) -> Result<Vec<u32>, String> {
    let mut panes = Vec::new();
    for text in given.iter().flat_map(|text| text.split(',')) {
        let text = text.trim();
        let pane: u32 = text.parse().map_err(|_| format!("--pane takes the number of a pane (`cursio ps` says them), not `{text}`"))?;
        if !panes.contains(&pane) {
            panes.push(pane);
        }
    }
    Ok(panes)
}

/// The kinds, as the words that name them, for the line that refuses a word that is none.
fn kind_list() -> String {
    EventKind::ALL.iter().chain(EventKind::MORE.iter()).map(|kind| kind.word()).collect::<Vec<_>>().join(", ")
}

/// The kinds that `--kind` named, each once, in the order given: one for each `--kind` or several with commas. A word that names none is refused with the kinds there are.
fn kinds_named(given: &[&str]) -> Result<Vec<EventKind>, String> {
    let mut kinds = Vec::new();
    for word in given.iter().flat_map(|text| text.split(',')) {
        let kind = EventKind::parse(word).ok_or_else(|| format!("--kind takes one of the kinds of event, not `{}`: the kinds are {}", word.trim(), kind_list()))?;
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    Ok(kinds)
}

/// One event as the line of JSON that `--json` prints: the same keys for every kind, in this order.
fn json_line(event: &PaneEvent) -> String {
    serde_json::to_string(&json!({
        "kind": event.kind.word(),
        "pane": event.pane,
        "name": event.name,
        "program": event.program,
        "folder": event.folder,
        "title": event.title,
        "state": event.state.map(AgentState::word),
        "message": event.message,
        "exited": event.exited,
        "parent": event.parent,
        "manager": event.manager,
        "tab": event.tab,
        "lost": event.lost,
    }))
    .unwrap_or_default()
}

/// One event as a line of words, for a person: who it is and what happened, on one line.
fn words_line(event: &PaneEvent) -> String {
    let number = pane_number(u64::from(event.pane));
    let who = match event.name.as_deref().map(|name| clip(name, 40)).filter(|name| !name.is_empty()) {
        Some(name) => format!("pane {number} ({name})"),
        None => format!("pane {number}"),
    };
    let said = |text: &Option<String>| text.as_deref().map(|text| clip(text, 100)).filter(|text| !text.is_empty());
    match event.kind {
        EventKind::Appeared => {
            let program = Some(clip(&event.program, 60)).filter(|program| !program.is_empty()).map(|program| format!(": {program}")).unwrap_or_default();
            let place = event.folder.as_deref().map(|folder| clip(&shorten(folder), 100)).filter(|folder| !folder.is_empty()).map(|folder| format!(" in {folder}")).unwrap_or_default();
            format!("{who} appeared{program}{place}")
        }
        EventKind::Gone => format!("{who} is gone"),
        EventKind::State => match (event.state, said(&event.message)) {
            (None, _) => format!("{who} has no state now"),
            (Some(AgentState::Error), Some(message)) => format!("{who} has an error: {message}"),
            (Some(AgentState::Error), None) => format!("{who} has an error"),
            (Some(state), Some(message)) => format!("{who} is {}: {message}", state.word()),
            (Some(state), None) => format!("{who} is {}", state.word()),
        },
        EventKind::Bell => format!("{who} rang the bell"),
        EventKind::Title => match said(&event.title) {
            Some(title) => format!("{who} title: {title}"),
            None => format!("{who} has no title now"),
        },
        EventKind::Cwd => match event.folder.as_deref().map(|folder| clip(&shorten(folder), 100)).filter(|folder| !folder.is_empty()) {
            Some(folder) => format!("{who} moved to {folder}"),
            None => format!("{who} is in no folder now"),
        },
        EventKind::Exited => format!("{who} exited {}", event.exited.unwrap_or(0)),
        EventKind::Named => match said(&event.name) {
            Some(name) => format!("pane {number} is now called {name}"),
            None => format!("pane {number} has no name now"),
        },
        EventKind::Parent => match event.parent {
            Some(parent) => format!("{who} now belongs to pane {}", pane_number(u64::from(parent))),
            None => format!("{who} has no parent now"),
        },
        EventKind::Manager if event.manager => format!("{who} is a Manager now"),
        EventKind::Manager => format!("{who} is no Manager now"),
        EventKind::Tab => match event.tab {
            Some(tab) => format!("tab {tab} opened with {who} in front"),
            None => format!("a tab opened with {who} in front"),
        },
        EventKind::Gap => match event.lost {
            Some(1) => "1 event was lost: this listener did not keep up".to_string(),
            Some(lost) => format!("{lost} events were lost: this listener did not keep up"),
            None => "events were lost: this listener did not keep up".to_string(),
        },
    }
}

/// What one event is printed as.
fn printed(event: &PaneEvent, json: bool) -> String {
    if json { json_line(event) } else { words_line(event) }
}

/// The one plain line that says the stream is over, on the error stream so that the lines of a script stay lines of events. A stream ends for one of two reasons that the command cannot tell apart from
/// its end: the server ended (it was told to quit, or it went), or it dropped this listener because its line was full (the server never waits for a listener, `server_events.rs`). The line says both, so that a
/// program that read too slowly is not told that a healthy server went.
fn ended_words() -> String {
    match machine() {
        Some(machine) => format!("the session server of {} ended, or dropped this listener for not keeping up: no more events", remote::one_line(&machine.name)),
        None => "the session server ended, or dropped this listener for not keeping up: no more events".to_string(),
    }
}

/// The kinds to ask a server for, from the kinds that the line named. A server that says `events_more` tells the first seven when no kind is sent and the news only to a listener that names them, so a line that names
/// none names all twelve, and one that names some gets the gap mark with them (once, whether or not it said `gap`): a listener that read too slowly is told how many events it lost and is not cut at once. A server
/// from before the news cannot tell them and would not know the words: a kind of them is refused in words and nothing is sent, and else what was named (none: the first seven) goes as it always did.
fn kinds_to_ask(newer: bool, named: &[EventKind]) -> Result<Vec<EventKind>, String> {
    if newer {
        if named.is_empty() {
            return Ok(EventKind::ALL.iter().chain(EventKind::MORE.iter()).copied().collect());
        }
        let mut kinds = named.to_vec();
        if !kinds.contains(&EventKind::Gap) {
            kinds.push(EventKind::Gap);
        }
        return Ok(kinds);
    }
    match named.iter().find(|kind| !kind.is_first()) {
        Some(kind) => Err(format!(
            "the session server was started by an older Cursio that does not know the event `{}`. Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again",
            kind.word()
        )),
        None => Ok(named.to_vec()),
    }
}

/// The conversation of `events` over a line that is made: a server that did not say `events` is refused in words and sent nothing, and else each event that the server tells, as the text of its line, goes to `out`
/// until the server ends, which is the code 1 with one plain line on the error stream, or until `out` says that nobody reads any more (the pipe of `cursio events | head -n 1` is shut), which is the code 0 and no
/// line, for nobody is there to read it. The server's refusal, or a line that breaks, is the error.
fn listen_on(line: &mut Line, asked: &Asked, mut out: impl FnMut(String) -> bool) -> Done {
    if !line.serves(READS_EVENTS) {
        return Err(OLDER_SERVER_FOR_EVENTS.into());
    }
    let kinds = kinds_to_ask(line.serves(READS_EVENTS_MORE), &asked.kinds)?;
    let mut read = true;
    line.listen(&asked.panes, &kinds, |event| {
        read = out(printed(&event, asked.json));
        read
    })
    .map_err(io)?;
    if !read {
        return Ok(0);
    }
    eprintln!("cursio: {}", ended_words());
    Ok(1)
}

/// `cursio events [--json] [--pane N]... [--kind NAME]...`: prints what happens in the panes of the session server, a line each, as it happens, and nothing of what happened before (`cursio ps` says what is
/// there). It ends when the server does, with the code 1 and one plain line on the error stream; a person ends it with Ctrl-C. Where no server runs it is a fault, as for every command about panes.
pub(super) fn events(rest: &[String]) -> Done {
    let asked = read(rest)?;
    let mut line = connect(false)?;
    // A write that fails, as to a pipe that was shut, is a reader that has gone; `println!` would panic on it.
    listen_on(&mut line, &asked, |text| {
        use std::io::Write as _;
        writeln!(std::io::stdout().lock(), "{text}").is_ok()
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod more_tests;

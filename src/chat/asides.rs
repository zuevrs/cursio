//! What an agent says at its start of the tool servers it was given is the window's notice and no row of the Thread (build240, his A710: "the line `Connected to MCP
//! servers...` leaves the Thread for the Notices list", and a server that did not start gets one quiet sentence there). This is the reading of those words, where the
//! window hears them (`Terminal::hear_chat` hands each one to the window instead of the log) and what the window keeps of them, as data, so that every rule is a test.
//!
//! Two things are said: omp's device facts, `xd://: mounted mcp__docs_query, ...` (`mounts`, build225), which become ONE fact for the Thread that says which servers are
//! there and keeps what each brought for `Details`; and a tool server that was left out, in the engine's words `MCP server docs could not start and was left out.` (and
//! `... could not start (npx was not found) and was left out.` for a library server whose program is not here), which become ONE problem for the Thread that names the
//! servers and keeps the reasons for `Details`. A Thread that is not in a window (the server's log, a test of the log) still has them as notes, as it did.

use super::mounts::{self, Mounts};
use super::Event;

/// One thing that an agent said at its start that the window keeps and the Thread does not show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aside {
    /// The tools that omp's servers mounted, as `mounts::read` found them (what the device says besides is machine speech, `quiet`, and is no aside).
    Mounted(Vec<String>),
    /// A tool server that was left out: its name, and the reason where the words gave one (`npx was not found`).
    LeftOut { server: String, why: Option<String> },
}

/// What `event` says, when it is one of the two: a note that is not a complaint, or a thought in brackets (the way omp's extensions say a status), in the words of
/// either. Anything else, and words that only begin like these, are the Thread's.
pub fn of(event: &Event) -> Option<Aside> {
    match event {
        Event::Note { text, bad: false } => mounts::read(text).map(Aside::Mounted).or_else(|| left_out(text)),
        Event::Thought { text } => mounts::read(text).map(Aside::Mounted),
        _ => None,
    }
}

/// The server named by the engine's note of a server that was left out, with the reason when the words have one in brackets.
fn left_out(text: &str) -> Option<Aside> {
    let rest = text.trim().strip_prefix("MCP server ")?;
    let rest = rest.strip_suffix('.').unwrap_or(rest).strip_suffix(" and was left out")?;
    let (server, tail) = rest.split_once(" could not start")?;
    let tail = tail.trim();
    let why = tail.strip_prefix('(').and_then(|inner| inner.strip_suffix(')')).map(str::trim).filter(|why| !why.is_empty()).map(str::to_string);
    // What follows the name is nothing or a reason in brackets: other words are not this note's.
    let server = server.trim();
    (!server.is_empty() && (tail.is_empty() || why.is_some())).then(|| Aside::LeftOut { server: server.to_string(), why })
}

/// What the window says of a Thread's servers: one notice, in its own words, that is told again (in place) when something new was said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// Which of the two notices of a Thread it is (`mcp` the servers that are there, `mcp-left` the ones that were left out): the window keys the notice by it and
    /// the Thread, so that a Thread has one of each.
    pub key: &'static str,
    /// One sentence.
    pub words: String,
    /// What each server brought, or why it was left out; behind `Details`.
    pub details: Option<String>,
    /// A server that was left out went wrong; the servers that are there are a fact.
    pub problem: bool,
}

/// What a window has been told of one Thread's servers: the facts of every start and every load of its session, put together, so that a fact that comes again
/// changes nothing and the words are always of everything that was said.
#[derive(Default)]
pub struct Told {
    mounts: Mounts,
    left_out: Vec<(String, Option<String>)>,
}

impl Told {
    /// One more thing was said. The notice to tell for it, or none when it was said already.
    pub fn take(&mut self, aside: Aside) -> Option<Said> {
        match aside {
            Aside::Mounted(tools) => {
                if !self.mounts.take(&tools) {
                    return None;
                }
                let note = self.mounts.note()?;
                // The first line is said in the window's words, and what each server brought is the tools' own names.
                let details = note.split_once('\n').map(|(_, rest)| rest.to_string());
                Some(Said { key: "mcp", words: self.mounts.head_words()?, details, problem: false })
            }
            Aside::LeftOut { server, why } => {
                match self.left_out.iter_mut().find(|(known, _)| *known == server) {
                    // Said again, with a reason that was not said before, is new; said again as it was is not.
                    Some((_, kept)) if kept.is_none() && why.is_some() => *kept = why,
                    Some(_) => return None,
                    None => self.left_out.push((server, why)),
                }
                Some(self.left_out_said())
            }
        }
    }

    /// The sentence for the servers that were left out so far: their names, then that the Thread goes on without them.
    fn left_out_said(&self) -> Said {
        let names = self.left_out.iter().map(|(server, _)| server.as_str()).collect::<Vec<_>>().join(", ");
        let words = if self.left_out.len() == 1 {
            tr_f!("{names} did not start. Continuing without it.", names = names)
        } else {
            tr_f!("{names} did not start. Continuing without them.", names = names)
        };
        let reasons: Vec<String> = self.left_out.iter().filter_map(|(server, why)| why.as_ref().map(|why| format!("{server}: {why}"))).collect();
        Said { key: "mcp-left", words, details: (!reasons.is_empty()).then(|| reasons.join("\n")), problem: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(text: &str) -> Event {
        Event::Note { text: text.to_string(), bad: false }
    }

    const HINDSIGHT: &str = "xd://: mounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose";
    const CONTEXT7: &str = "xd://: mounted mcp__context7_query_docs, mcp__context7_resolve_library_id";

    #[test]
    fn the_facts_of_the_device_are_an_aside_as_a_note_and_as_a_thought_and_other_words_are_not() {
        let tools = vec!["mcp__hindsight_capture_initiative".to_string(), "mcp__hindsight_diagnose".to_string()];
        assert_eq!(of(&note(HINDSIGHT)), Some(Aside::Mounted(tools.clone())));
        assert_eq!(of(&Event::Thought { text: format!("\n[{HINDSIGHT}]\n") }), Some(Aside::Mounted(tools)));
        assert_eq!(of(&note("Connected to MCP servers: node_repl, context7, hindsight.")), None, "words that only begin like the note are the Thread's");
        assert_eq!(of(&Event::Note { text: HINDSIGHT.to_string(), bad: true }), None, "a complaint is never put aside");
        assert_eq!(of(&Event::Thought { text: "thinking about it".to_string() }), None);
        // The device taking the tools back is a fact of it too, and never a notice of servers that are there.
        let taken = "xd://: unmounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose";
        assert_eq!(of(&note(taken)), None);
        assert_eq!(of(&Event::Thought { text: format!("\n[{taken}]\n") }), None);
    }

    #[test]
    fn a_server_that_was_left_out_is_read_with_the_reason_where_the_words_have_one() {
        let said = |text: &str| of(&note(text));
        assert_eq!(said("MCP server docs could not start and was left out."), Some(Aside::LeftOut { server: "docs".into(), why: None }));
        assert_eq!(
            said("MCP server docs could not start (npx was not found) and was left out."),
            Some(Aside::LeftOut { server: "docs".into(), why: Some("npx was not found".into()) })
        );
        assert_eq!(said("MCP server docs could not start and was left out"), Some(Aside::LeftOut { server: "docs".into(), why: None }), "the full stop is not needed");
        assert_eq!(said("MCP server docs could not start because it is Tuesday and was left out."), None, "other words after the name are not this note's");
        assert_eq!(said("MCP server  could not start and was left out."), None, "no name");
        assert_eq!(said("MCP server docs is slow."), None);
    }

    #[test]
    fn the_servers_that_are_there_are_one_fact_with_each_server_behind_details_and_a_fact_that_comes_again_changes_nothing() {
        let mut told = Told::default();
        let first = told.take(of(&note(HINDSIGHT)).unwrap()).expect("the first fact is news");
        assert_eq!((first.key, first.problem), ("mcp", false));
        assert_eq!(first.words, "Connected to MCP server: hindsight");
        assert_eq!(first.details.as_deref(), Some("hindsight: capture_initiative, diagnose"));
        assert_eq!(told.take(of(&note(HINDSIGHT)).unwrap()), None, "a load of the same session says it again");
        let both = told.take(of(&note(CONTEXT7)).unwrap()).expect("another server is news");
        assert_eq!(both.words, "Connected to MCP servers: hindsight, context7");
        assert!(both.details.as_deref().is_some_and(|details| details.contains("context7: query_docs, resolve_library_id")), "{both:?}");
    }

    #[test]
    fn the_first_line_of_each_notice_is_said_in_the_words_of_the_window_and_what_a_server_brought_is_not() {
        let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
        let mut told = Told::default();
        let first = told.take(of(&note(HINDSIGHT)).unwrap()).expect("the first fact is news");
        assert_eq!(first.words, "Подключён MCP-сервер: hindsight");
        assert_eq!(first.details.as_deref(), Some("hindsight: capture_initiative, diagnose"), "the tools keep the names the server gave them");
        let both = told.take(of(&note(CONTEXT7)).unwrap()).expect("another server is news");
        assert_eq!(both.words, "Подключены MCP-серверы: hindsight, context7");

        let mut told = Told::default();
        let one = told.take(Aside::LeftOut { server: "docs".into(), why: None }).expect("news");
        assert_eq!(one.words, "Сервер docs не запустился. Продолжаем без него.");
        let two = told.take(Aside::LeftOut { server: "node_repl".into(), why: None }).expect("news");
        assert_eq!(two.words, "Серверы docs, node_repl не запустились. Продолжаем без них.");
    }

    #[test]
    fn the_servers_that_were_left_out_are_one_problem_that_names_them_all_and_says_the_thread_goes_on() {
        let mut told = Told::default();
        let one = told.take(Aside::LeftOut { server: "docs".into(), why: None }).expect("news");
        assert_eq!((one.key, one.problem), ("mcp-left", true));
        assert_eq!(one.words, "docs did not start. Continuing without it.");
        assert_eq!(one.details, None, "the words had no reason");
        assert_eq!(told.take(Aside::LeftOut { server: "docs".into(), why: None }), None, "once for a Thread");
        let two = told.take(Aside::LeftOut { server: "node_repl".into(), why: Some("npx was not found".into()) }).expect("news");
        assert_eq!(two.words, "docs, node_repl did not start. Continuing without them.");
        assert_eq!(two.details.as_deref(), Some("node_repl: npx was not found"));
        let again = told.take(Aside::LeftOut { server: "docs".into(), why: Some("it exited".into()) }).expect("a reason that was not known is news");
        assert_eq!(again.details.as_deref(), Some("docs: it exited\nnode_repl: npx was not found"));
    }
}

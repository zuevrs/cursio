//! The lines of the start note that a person's switches keep, and `cursio hint`, which prints the note.
//!
//! The words are not here: what an agent is told about Cursio is built once in `briefing`, for every surface (the hook's note, the Thread, the tool server's `instructions`,
//! the skill). This file is the terminal's side of it: which of the briefing's facts the person's switches (`tell_where` to `tell_sender`, `agents_name_tabs`) keep, and the
//! command that prints them.

use crate::briefing::{Fact, Inputs, Surface, briefing};

/// The line that the Manager's brief puts under its own words when its Thread has no Cursio tools (`workspace::managers`): the rule for acting on other agents, as the briefing says it.
pub const ACT_LINE: &str = crate::briefing::ACT;

/// A line of the note, for the switch that keeps it (`build105`, t4): the five that were always said, each under a key of its own
/// (`tell_where` to `tell_sender`), and the one that asks for a name, which `agents_name_tabs` keeps. A line holds the facts of the briefing that its switch keeps
/// (`Fact::line`): the line for acting says the commands that Cursio has (`Fact::Manual`) and when to act (`Fact::Act`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Where,
    Act,
    Plugins,
    Pictures,
    Sender,
    Name,
}

impl Line {
    /// The lines in the order the note says them.
    pub const IN_ORDER: [Line; 6] = [Line::Where, Line::Act, Line::Plugins, Line::Pictures, Line::Sender, Line::Name];

    /// The five that have a key of their own (the sixth has `agents_name_tabs`). No row of Settings writes them any more: they are set in the file.
    #[cfg(any(test, test_support))]
    pub const SWITCHED: [Line; 5] = [Line::Where, Line::Act, Line::Plugins, Line::Pictures, Line::Sender];

    /// The facts of the briefing that this line's switch keeps.
    #[cfg(any(test, test_support))]
    pub fn facts(self) -> Vec<Fact> {
        Fact::IN_ORDER.into_iter().filter(|fact| fact.line() == Some(self)).collect()
    }

    /// What the line says on an agent's own screen: the words of each of its facts, one under the other.
    #[cfg(any(test, test_support))]
    pub fn text(self) -> String {
        let said = briefing(Surface::Terminal, &Inputs::of_lines(Kept::NONE.with(self, true)));
        said.text()
    }

    /// The key of the config that keeps it.
    #[cfg(any(test, test_support))]
    pub fn key(self) -> &'static str {
        match self {
            Line::Where => "tell_where",
            Line::Act => "tell_act",
            Line::Plugins => "tell_plugins",
            Line::Pictures => "tell_pictures",
            Line::Sender => "tell_sender",
            Line::Name => "agents_name_tabs",
        }
    }
}

/// Which lines of the note are said: a switch for each line. `TODAY` is the note as it was before the switches: the five, and not the one
/// that asks for a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept([bool; 6]);

impl Kept {
    /// The five lines on and the naming line off: the note that every session has always been given.
    pub const TODAY: Kept = Kept([true, true, true, true, true, false]);

    /// No line at all.
    pub const NONE: Kept = Kept([false; 6]);

    /// Whether this line is said.
    pub fn has(self, line: Line) -> bool {
        self.0[line as usize]
    }

    /// The same, with this line said or not.
    pub fn with(mut self, line: Line, on: bool) -> Kept {
        self.0[line as usize] = on;
        self
    }
}

/// The lines of a note, in order, one for each fact the person keeps, for the tests that count them. The note itself is `note_of`, and both ask `briefing`, the one place where the words are put together.
#[cfg(any(test, test_support))]
pub fn lines_of(kept: Kept) -> Vec<String> {
    briefing(Surface::Terminal, &Inputs::of_lines(kept)).lines()
}

/// The note: its lines, one under the other; nothing when no line is kept.
pub fn note_of(kept: Kept) -> String {
    briefing(Surface::Terminal, &Inputs::of_lines(kept)).text()
}

/// The note as the start of a session says it: with the line for naming off it is the note that every session has always been given.
#[cfg(any(test, test_support))]
pub fn note(name_tabs: bool) -> String {
    note_of(Kept::TODAY.with(Line::Name, name_tabs))
}

const USAGE: &str = "\
usage: cursio hint [--json | --start]

Prints the short start-of-session hint when run inside a Cursio pane
(where CURSIO_PANE is set); prints nothing and exits 0 outside Cursio.
With --start it prints what a session that starts there is told: nothing
until the person lets agents be told (tell_agents), and then the words of
the start hook and of the file that Cursio's own start line names.
";

/// The pane number from `CURSIO_PANE`, when this process was started inside a Cursio pane.
pub fn pane_from_env() -> Option<u32> {
    std::env::var("CURSIO_PANE").ok()?.trim().parse().ok()
}

/// What `cursio hint` prints for `pane`, with the lines that the person's switches keep (`Config::note_kept`): the note, or with `--json` the pane, the note, its lines and the
/// names of the facts they carry, so that a script can count facts and need not match a sentence.
pub fn output_of(pane: Option<u32>, json: bool, kept: Kept) -> Option<String> {
    let pane = pane?;
    let said = briefing(Surface::Terminal, &Inputs::of_lines(kept));
    if json {
        Some(
            serde_json::json!({
                "pane": pane,
                "hint": said.text(),
                "lines": said.lines(),
                "facts": said.facts().into_iter().map(Fact::name).collect::<Vec<_>>(),
            })
            .to_string(),
        )
    } else {
        Some(said.text())
    }
}

/// What `cursio hint --start` prints for `pane`: the note that a session which starts there is told (`Config::session_note`), none until the person lets agents be told. It is the one
/// command that the extension of an agent asks for the words, so that the same switches give it the same bytes as the start hook and the file of the start line (`vendors::briefing_flag`).
pub fn start_output_of(pane: Option<u32>, note: Option<String>) -> Option<String> {
    pane?;
    note
}

/// `cursio hint [--json | --start]`.
pub fn command(args: &[String]) -> i32 {
    let (mut json, mut start) = (false, false);
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--start" => start = true,
            "-h" | "--help" | "help" => {
                print!("{USAGE}");
                return 0;
            }
            other => {
                eprintln!("cursio hint: unknown argument `{other}`\n{USAGE}");
                return 2;
            }
        }
    }
    if json && start {
        eprintln!("cursio hint: --json and --start do not go together\n{USAGE}");
        return 2;
    }
    let config = crate::config::Config::load().0;
    let out = if start { start_output_of(pane_from_env(), config.session_note()) } else { output_of(pane_from_env(), json, config.note_kept()) };
    if let Some(out) = out {
        println!("{out}");
    }
    0
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod start_tests;

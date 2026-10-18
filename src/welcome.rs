//! The first run: what Cursio can set up for the agents that are on this Mac,
//! and whether the user has been shown it.
//!
//! Nothing here changes an agent's files by itself. `set_up` is what a click
//! comes to, and it is what `cursio hooks install <agent>` does: the file as
//! it was is kept beside it the first time, and what was done is said.

use crate::agents;
use crate::config;
use crate::install::{self, Hooked};
use crate::plugins;
use std::path::{Path, PathBuf};

/// The agents that Cursio follows through something it is given in their
/// folders (or, for omp, that follows Cursio by itself).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Agent {
    Claude,
    Codex,
    Gemini,
    Cursor,
    Grok,
    Pi,
    OpenCode,
    Omp,
    Dsh,
}

impl From<Agent> for crate::vendors::VendorId {
    fn from(agent: Agent) -> Self {
        match agent {
            Agent::Claude => crate::vendors::VendorId::Claude,
            Agent::Codex => crate::vendors::VendorId::Codex,
            Agent::Gemini => crate::vendors::VendorId::Gemini,
            Agent::Cursor => crate::vendors::VendorId::Cursor,
            Agent::Grok => crate::vendors::VendorId::Grok,
            Agent::Pi => crate::vendors::VendorId::Pi,
            Agent::OpenCode => crate::vendors::VendorId::OpenCode,
            Agent::Omp => crate::vendors::VendorId::Omp,
            Agent::Dsh => crate::vendors::VendorId::Dsh,
        }
    }
}

impl From<crate::vendors::VendorId> for Agent {
    fn from(vendor: crate::vendors::VendorId) -> Self {
        match vendor {
            crate::vendors::VendorId::Claude => Agent::Claude,
            crate::vendors::VendorId::Codex => Agent::Codex,
            crate::vendors::VendorId::Gemini => Agent::Gemini,
            crate::vendors::VendorId::Cursor => Agent::Cursor,
            crate::vendors::VendorId::Grok => Agent::Grok,
            crate::vendors::VendorId::Pi => Agent::Pi,
            crate::vendors::VendorId::OpenCode => Agent::OpenCode,
            crate::vendors::VendorId::Omp => Agent::Omp,
            crate::vendors::VendorId::Dsh => Agent::Dsh,
        }
    }
}

impl Agent {
    pub const ALL: [Agent; 9] = [
        Agent::Claude,
        Agent::Codex,
        Agent::Gemini,
        Agent::Cursor,
        Agent::Grok,
        Agent::Pi,
        Agent::OpenCode,
        Agent::Omp,
        Agent::Dsh,
    ];

    /// All welcome agents in their onboarding display order.
    pub const fn all() -> &'static [Agent] {
        &Self::ALL
    }

    /// The vendor specification for this agent.
    pub const fn spec(self) -> &'static crate::vendors::VendorSpec {
        match self {
            Agent::Claude => &crate::vendors::claude::SPEC,
            Agent::Codex => &crate::vendors::codex::SPEC,
            Agent::Gemini => &crate::vendors::gemini::SPEC,
            Agent::Cursor => &crate::vendors::cursor::SPEC,
            Agent::Grok => &crate::vendors::grok::SPEC,
            Agent::Pi => &crate::vendors::pi::SPEC,
            Agent::OpenCode => &crate::vendors::opencode::SPEC,
            Agent::Omp => &crate::vendors::omp::SPEC,
            Agent::Dsh => &crate::vendors::dsh::SPEC,
        }
    }

    /// The agent that a program is, by what it is called on the command line.
    pub fn of_program(program: &str) -> Option<Agent> {
        Agent::ALL.into_iter().find(|agent| agent.word() == program)
    }

    /// What it is called on the command line.
    pub fn word(self) -> &'static str {
        self.spec().tui_binary
    }

    pub fn title(self) -> &'static str {
        self.spec().display_name
    }

    /// What setting it up gives.
    pub fn gives(self) -> &'static str {
        match self {
            Agent::Claude => "Shows when it works, waits for you or asks",
            Agent::Codex => "Shows when it works, waits for you or asks. Cursio tells it to trust the setup",
            Agent::Gemini => "Shows when it works, waits for you or asks, and what it answered",
            Agent::Cursor => "Shows when it works and when it is done. When it asks you, Cursio reads that off its screen; as a thread it asks exactly",
            Agent::Grok => "Shows when it works, waits for you or asks",
            Agent::Pi | Agent::OpenCode => "Shows when it works, waits for you or asks",
            Agent::Omp => "Nothing to set up: it tells Cursio how it is by itself",
            Agent::Dsh => "Shows when it works, waits for you or asks, and what it answered",
        }
    }

    /// Whether what it tells says when it asks the user. Cursor has no event
    /// for that, so what its screen shows of a question is believed over what
    /// it says of working.
    pub fn tells_when_it_asks(self) -> bool {
        self != Agent::Cursor
    }

    /// Which library agent this is, if it reads skills and can be taught.
    #[cfg(any(feature = "gui", test))]
    pub fn library_agent(self) -> Option<crate::library::Agent> {
        match self {
            Agent::Claude => Some(crate::library::Agent::Claude),
            Agent::Codex => Some(crate::library::Agent::Codex),
            Agent::Cursor => Some(crate::library::Agent::Cursor),
            Agent::Pi => Some(crate::library::Agent::Pi),
            Agent::Omp => Some(crate::library::Agent::Omp),
            Agent::Gemini | Agent::Grok | Agent::OpenCode | Agent::Dsh => None,
        }
    }

    /// Whether its folder is not enough to say it is here: Cursor's is the
    /// editor's, which people have without the agent.
    fn needs_its_program(self) -> bool {
        self == Agent::Cursor
    }
}

/// How an agent stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It is not on this Mac: no program, and no folder it would have used.
    Absent,
    /// It is here, and none of Cursio's hooks are in its settings.
    Open,
    /// Some are: so many of so many.
    Some(usize, usize),
    /// Codex has them, and has not been told to trust some of them.
    Untrusted,
    /// What is there is an older Cursio's extension.
    Old,
    Done,
    /// It needs nothing.
    Itself,
    /// What is there cannot be read; what is wrong.
    Trouble(String),
}

impl Standing {
    /// Whether a click could set it up (or finish setting it up).
    pub fn can_set_up(&self) -> bool {
        matches!(self, Standing::Open | Standing::Some(..) | Standing::Untrusted | Standing::Old)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub agent: Agent,
    pub standing: Standing,
    /// The file that is changed, as it is shown.
    pub place: String,
}

/// How an agent stands, from what its folder says and whether its program is
/// here.
pub fn standing_of(hooked: &Hooked, program_here: bool) -> Standing {
    match hooked {
        Hooked::NotHere if program_here => Standing::Open,
        Hooked::NotHere => Standing::Absent,
        Hooked::No => Standing::Open,
        Hooked::Partly(have, all) => Standing::Some(*have, *all),
        Hooked::Untrusted(_) => Standing::Untrusted,
        Hooked::Yes => Standing::Done,
        Hooked::Old => Standing::Old,
        Hooked::Unreadable(problem) => Standing::Trouble(problem.clone()),
    }
}

/// What an agent's folder says of Cursio, and the file that says it.
fn hooked_of(agent: Agent) -> (Hooked, String) {
    match agent {
        Agent::Claude => install::hooked("claude"),
        Agent::Codex => install::hooked("codex"),
        Agent::Gemini => install::hooked("gemini"),
        Agent::Cursor => install::hooked("cursor"),
        Agent::Grok => install::hooked("grok"),
        Agent::Pi => plugins::hooked(plugins::Which::Pi),
        Agent::OpenCode => plugins::hooked(plugins::Which::OpenCode),
        Agent::Omp => (Hooked::NotHere, String::new()),
        Agent::Dsh => install::hooked("dsh"),
    }
}

/// How an agent that is running stands: its program is here, so only its
/// folder is looked at. Changes nothing.
pub fn standing_running(agent: Agent) -> Standing {
    match agent {
        Agent::Omp => Standing::Itself,
        _ => standing_of(&hooked_of(agent).0, true),
    }
}

/// How each of the agents stands on this Mac now. Changes nothing.
pub fn look() -> Vec<Entry> {
    look_with(&[])
}

/// The same, with some agents known to be here, as the ones that are running
/// are, whether or not their programs are where programs are looked for.
pub fn look_with(running: &[&str]) -> Vec<Entry> {
    let words = Agent::ALL.map(Agent::word);
    let programs = agents::installed(&words, &agents::search_dirs());
    Agent::ALL
        .into_iter()
        .map(|agent| {
            let here = programs.contains(agent.word()) || running.contains(&agent.word());
            let (hooked, place) = hooked_of(agent);
            let standing = if agent == Agent::Omp {
                // It has a folder of its own where it has been used.
                let used = crate::procinfo::home().is_some_and(|home| home.join(".omp").exists());
                if here || used { Standing::Itself } else { Standing::Absent }
            } else if agent.needs_its_program() && !here {
                Standing::Absent
            } else {
                standing_of(&hooked, here)
            };
            Entry { agent, standing, place }
        })
        .collect()
}

/// How the agents stand, as lines for a window on another computer to read
/// (`cursio hooks look`): the program of the agent, how it stands in a word
/// (`open`, `some 2 7`, `done`), and the file that is changed, with a tab
/// between them. What is not a thing a line can hold is left out of a problem.
pub fn look_lines(entries: &[Entry]) -> String {
    let mut text = String::new();
    for entry in entries {
        let standing = match &entry.standing {
            Standing::Absent => "absent".to_string(),
            Standing::Open => "open".to_string(),
            Standing::Some(have, all) => format!("some {have} {all}"),
            Standing::Untrusted => "untrusted".to_string(),
            Standing::Old => "old".to_string(),
            Standing::Done => "done".to_string(),
            Standing::Itself => "itself".to_string(),
            Standing::Trouble(problem) => format!("trouble {}", one_line(problem)),
        };
        text.push_str(&format!("{}\t{standing}\t{}\n", entry.agent.word(), one_line(&entry.place)));
    }
    text
}

fn one_line(text: &str) -> String {
    text.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect::<String>().trim().to_string()
}

/// The agents as a computer said how they stand there (see `look_lines`).
/// A line that is not understood is left out, so that a newer one that says
/// more does not spoil what an older window reads.
pub fn parse_lines(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            let agent = Agent::of_program(fields.next()?)?;
            let standing = fields.next()?;
            let place = fields.next().unwrap_or("").to_string();
            let mut words = standing.split(' ');
            let standing = match words.next()? {
                "absent" => Standing::Absent,
                "open" => Standing::Open,
                "some" => Standing::Some(words.next()?.parse().ok()?, words.next()?.parse().ok()?),
                "untrusted" => Standing::Untrusted,
                "old" => Standing::Old,
                "done" => Standing::Done,
                "itself" => Standing::Itself,
                "trouble" => Standing::Trouble(words.collect::<Vec<_>>().join(" ")),
                _ => return None,
            };
            Some(Entry { agent, standing, place })
        })
        .collect()
}

/// Sets the agent up, as a click asks: what was said of it, and what went
/// wrong if something did.
pub fn set_up(agent: Agent) -> (Vec<String>, Option<String>) {
    change(agent, "install", false)
}

/// What setting the agent up would change, said and not done (`cursio hooks install NAME --dry-run`): what a click shows before
/// it goes on.
pub fn would_set_up(agent: Agent) -> (Vec<String>, Option<String>) {
    change(agent, "install", true)
}

/// Takes what was set up out again.
pub fn take_out(agent: Agent) -> (Vec<String>, Option<String>) {
    change(agent, "uninstall", false)
}

fn change(agent: Agent, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    if agent == Agent::Omp {
        return (Vec::new(), Some("omp has nothing to set up: it tells Cursio how it is by itself".to_string()));
    }
    if dry {
        return install::would_change_for(verb, agent.word());
    }
    install::change_for(verb, agent.word())
}

/// The file whose presence says that the user has been shown the welcome.
fn marker_in(folder: &Path) -> PathBuf {
    folder.join("welcomed")
}

/// Whether the welcome has been shown (and is not to be shown again by
/// itself).
pub fn seen() -> bool {
    seen_in(&config::data_dir())
}

fn seen_in(folder: &Path) -> bool {
    marker_in(folder).exists()
}

/// Notes that it was shown.
pub fn mark_seen() {
    mark_seen_in(&config::data_dir());
}

fn mark_seen_in(folder: &Path) {
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(marker_in(folder), "1\n");
}

/// The file whose presence says that the user chose "not now" when asked to
/// let agents know they are in Cursio.
#[cfg(any(feature = "gui", test))]
fn teach_dismissed_marker_in(folder: &Path) -> PathBuf {
    folder.join("teach-dismissed")
}

/// Whether the user chose "not now" on the welcome teach offer.
#[cfg(any(feature = "gui", test))]
pub fn teach_dismissed_in(folder: &Path) -> bool {
    teach_dismissed_marker_in(folder).exists()
}

/// Remembers that the user chose "not now" on the welcome teach offer.
#[cfg(any(feature = "gui", test))]
pub fn dismiss_teach_in(folder: &Path) {
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(teach_dismissed_marker_in(folder), "1\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_folder_says_is_how_the_agent_stands() {
        assert_eq!(standing_of(&Hooked::NotHere, false), Standing::Absent);
        // A program that was never run has no folder yet: it can be set up.
        assert_eq!(standing_of(&Hooked::NotHere, true), Standing::Open);
        assert_eq!(standing_of(&Hooked::No, false), Standing::Open);
        assert_eq!(standing_of(&Hooked::Partly(2, 7), true), Standing::Some(2, 7));
        assert_eq!(standing_of(&Hooked::Untrusted(3), true), Standing::Untrusted);
        assert_eq!(standing_of(&Hooked::Old, true), Standing::Old);
        assert_eq!(standing_of(&Hooked::Yes, true), Standing::Done);
        assert_eq!(standing_of(&Hooked::Unreadable("a problem".into()), true), Standing::Trouble("a problem".into()));
    }

    #[test]
    fn only_what_can_be_finished_has_a_button() {
        for open in [Standing::Open, Standing::Some(1, 7), Standing::Untrusted, Standing::Old] {
            assert!(open.can_set_up(), "{open:?}");
        }
        for shut in [Standing::Absent, Standing::Done, Standing::Itself, Standing::Trouble("x".into())] {
            assert!(!shut.can_set_up(), "{shut:?}");
        }
    }

    #[test]
    fn every_agent_has_words_for_what_it_gives() {
        for agent in Agent::ALL {
            assert!(!agent.title().is_empty() && !agent.gives().is_empty());
        }
        // The words are what `cursio hooks install` is given.
        assert_eq!(
            Agent::ALL.map(Agent::word),
            ["claude", "codex", "gemini", "cursor-agent", "grok", "pi", "opencode", "omp", "dsh"]
        );
        for agent in Agent::ALL {
            assert_eq!(Agent::of_program(agent.word()), Some(agent));
        }
    }

    #[test]
    fn only_cursor_has_no_word_for_when_it_asks_and_needs_its_program_to_be_here() {
        for agent in Agent::ALL {
            assert_eq!(agent.tells_when_it_asks(), agent != Agent::Cursor, "{agent:?}");
            assert_eq!(agent.needs_its_program(), agent == Agent::Cursor, "{agent:?}");
        }
    }

    #[test]
    fn omp_has_nothing_to_set_up() {
        let (lines, problem) = set_up(Agent::Omp);
        assert!(lines.is_empty());
        assert!(problem.unwrap().contains("nothing to set up"));
        assert!(take_out(Agent::Omp).1.is_some());
    }

    #[test]
    fn the_welcome_is_shown_once() {
        let dir = std::env::temp_dir().join(format!("cursio-welcome-{}", std::process::id())).join("not-made-yet");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!seen_in(&dir));
        mark_seen_in(&dir);
        assert!(seen_in(&dir), "the folder is made for it");
        // Saying it twice is no harm.
        mark_seen_in(&dir);
        assert!(seen_in(&dir));
        assert!(!teach_dismissed_in(&dir));
        dismiss_teach_in(&dir);
        assert!(teach_dismissed_in(&dir), "the not-now choice is remembered");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn how_the_agents_stand_is_told_to_a_window_on_another_computer_and_read_back() {
        let entries = vec![
            Entry { agent: Agent::Claude, standing: Standing::Done, place: "~/.claude/settings.json".into() },
            Entry { agent: Agent::Codex, standing: Standing::Some(2, 7), place: "~/.codex/hooks.json".into() },
            Entry { agent: Agent::Gemini, standing: Standing::Open, place: "~/.gemini/settings.json".into() },
            Entry { agent: Agent::Cursor, standing: Standing::Absent, place: String::new() },
            Entry { agent: Agent::Grok, standing: Standing::Trouble("not json:\nline 2\tcolumn 3".into()), place: "~/.grok/hooks/cursio.json".into() },
            Entry { agent: Agent::Pi, standing: Standing::Old, place: "~/.pi/agent/extensions/cursio.ts".into() },
            Entry { agent: Agent::OpenCode, standing: Standing::Untrusted, place: "x".into() },
            Entry { agent: Agent::Omp, standing: Standing::Itself, place: String::new() },
            Entry { agent: Agent::Dsh, standing: Standing::Some(1, 2), place: "~/.dsh/cordis.patch.yml".into() },
        ];
        let text = look_lines(&entries);
        assert_eq!(text.lines().count(), 9, "a line each: {text}");
        assert!(text.contains("dsh\tsome 1 2\t~/.dsh/cordis.patch.yml\n"), "{text}");
        assert!(text.contains("codex\tsome 2 7\t~/.codex/hooks.json\n"), "{text}");
        let back = parse_lines(&text);
        assert_eq!(back.len(), 9);
        for (said, read) in entries.iter().zip(&back) {
            assert_eq!((said.agent, said.place.as_str()), (read.agent, read.place.as_str()));
        }
        assert_eq!(back[1].standing, Standing::Some(2, 7));
        assert_eq!(back[4].standing, Standing::Trouble("not json: line 2 column 3".into()), "what is not for a line is a space");
        // What is not understood is left out, and what a newer one says more of does not matter.
        let odd = "claude\tdone\tp\nmystery\tdone\tp\ncodex\tsome x y\tp\ngemini\tnewstate 1\tp\npi\topen\n";
        let got = parse_lines(odd);
        assert_eq!(got.iter().map(|entry| entry.agent).collect::<Vec<_>>(), [Agent::Claude, Agent::Pi]);
        assert_eq!(got[1].place, "");
        assert!(parse_lines("usage: cursio hooks [claude]\n").is_empty());
    }
}

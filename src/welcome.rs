//! The first run: what Cursio can set up for the agents that are on this Mac,
//! and whether the user has been shown it.
//!
//! Nothing here changes an agent's files by itself. `set_up` is what a click
//! comes to, and it is what `cursio hooks install <agent>` does: the file as
//! it was is kept beside it the first time, and what was done is said.

use crate::agents;
use crate::config;
use crate::install::{self, Hooked};
use crate::vendors::VendorId;
use crate::vendors::views::{Derived, ordered};
use std::path::{Path, PathBuf};

pub mod choice;
// The page of folders reads the sessions of every folder, which only a build with a window has (`sessions::earlier_everywhere`).
pub mod folders;
pub mod plan;
pub mod pointer;
pub mod stand;

crate::vendors::views::card_view! {
    /// The agents that Cursio follows through something it is given in their folders (or, for omp, that follows Cursio by itself): every card
    /// there is, in the order of the first screen. It is a card, and what is said of it here is read from the card (`VendorSpec::first_screen`).
    Agent { Claude, Codex, Gemini, Cursor, Grok, Pi, OpenCode, Omp, Dsh }
}

impl From<VendorId> for Agent {
    fn from(vendor: VendorId) -> Self {
        Agent(vendor)
    }
}

/// The order of the first screen: the cards that this names come first, as the first screen has always shown them, and a card that it does not
/// name comes after them in the order of the registry.
const ORDER: &[&str] = &["claude", "codex", "gemini", "cursor", "grok", "pi", "opencode", "omp", "dsh"];

static LIST: Derived<Agent> = Derived::new();

impl Agent {
    /// All welcome agents in their onboarding display order: one for every card.
    pub fn all() -> &'static [Agent] {
        LIST.get(|cards| ordered(cards, ORDER, |_| true, Agent))
    }

    /// The agent that a program is, by what it is called on the command line.
    pub fn of_program(program: &str) -> Option<Agent> {
        Agent::all().iter().copied().find(|agent| agent.word() == program)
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
        self.spec().first_screen.gives
    }

    /// Whether what it tells says when it asks the user. Cursor has no event
    /// for that, so what its screen shows of a question is believed over what
    /// it says of working.
    pub fn tells_when_it_asks(self) -> bool {
        self.spec().first_screen.tells_when_it_asks
    }

    /// Whether its folder is not enough to say it is here: Cursor's is the
    /// editor's, which people have without the agent, and Devin's, which a
    /// program that was taken off leaves behind. Read first for every card
    /// (`standing_found`), also for one that tells by itself.
    fn needs_its_program(self) -> bool {
        self.spec().first_screen.needs_its_program
    }

    /// Whether it tells Cursio how it is by itself (omp), so that there is nothing to set up.
    fn tells_by_itself(self) -> bool {
        self.spec().first_screen.tells_by_itself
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

/// What an agent's folder says of Cursio, and the file that says it: its card's hooks say, and a card that has none (omp) says nothing.
fn hooked_of(agent: Agent) -> (Hooked, String) {
    agent.spec().hooks.map_or((Hooked::NotHere, String::new()), |hooks| hooks.is_installed())
}

/// How an agent that is running stands: its program is here, so only its
/// folder is looked at. Changes nothing.
pub fn standing_running(agent: Agent) -> Standing {
    if agent.tells_by_itself() {
        return Standing::Itself;
    }
    standing_of(&hooked_of(agent).0, true)
}

/// How each of the agents stands on this Mac now, as the window asks it, over the folders that are given: the first screen gives the ones of the PATH that answered within a moment
/// (`agents::search_dirs_within`), so that it is never held by one that does not. `running` are agents known to be here by their programs' names, and `gone` are agents known not to be, though a
/// program of that name is on the PATH: the first screen knows both of the agents whose program the person said (`firstrun::rows`). Changes nothing.
pub fn look(running: &[&str], gone: &[&str], dirs: &[std::path::PathBuf]) -> Vec<Entry> {
    look_among(running, gone, dirs)
}

/// The same, with some agents known to be here, as the ones that are running
/// are, whether or not their programs are where programs are looked for.
pub fn look_with(running: &[&str]) -> Vec<Entry> {
    look_among(running, &[], &agents::search_dirs())
}

fn look_among(running: &[&str], gone: &[&str], dirs: &[std::path::PathBuf]) -> Vec<Entry> {
    let words: Vec<&str> = Agent::all().iter().map(|agent| agent.word()).collect();
    let programs = agents::installed(&words, dirs);
    Agent::all()
        .iter()
        .copied()
        .map(|agent| {
            let here = (programs.contains(agent.word()) && !gone.contains(&agent.word())) || running.contains(&agent.word());
            let (hooked, place) = hooked_of(agent);
            // A card that tells by itself has a folder of its own where it has been used.
            let used = agent.tells_by_itself() && agent.spec().current_home().exists();
            Entry { agent, standing: standing_found(agent, here, used, &hooked), place }
        })
        .collect()
}

/// How an agent stands from what was found of it: whether its program is here, whether a card that tells by itself has its folder (`used`), and what its folder says
/// of Cursio's hooks. Nothing is looked at here, so a test gives the facts.
fn standing_found(agent: Agent, here: bool, used: bool, hooked: &Hooked) -> Standing {
    standing_found_where(agent.spec().hooks.is_some_and(|hooks| hooks.refusal_here().is_some()), agent, here, used, hooked)
}

/// `standing_found` for a system where the card's hooks are refused (`refused`, `VendorHooks::refusal_here`) or not: a test gives it.
fn standing_found_where(refused: bool, agent: Agent, here: bool, used: bool, hooked: &Hooked) -> Standing {
    // First, for every card: a folder that is no proof of the agent (Cursor's is the editor's, Devin's is left behind by a program that was taken off) says nothing, whatever else the card says (b2807).
    if agent.needs_its_program() && !here {
        Standing::Absent
    } else if agent.tells_by_itself() {
        if here || used { Standing::Itself } else { Standing::Absent }
    } else if refused && !here {
        // Where Cursio sets nothing of the agent up, an agent that is not here has no line in a list; one that is here says why in what its card answered (`hooked`: no setup offered).
        Standing::Absent
    } else {
        standing_of(hooked, here)
    }
}

/// How the agents stand, as lines for a window on another computer to read
/// (`cursio hooks look`): the program of the agent, how it stands in a word
/// (`open`, `some 2 7`, `done`), and the file that is changed, with a tab
/// between them. What is not a thing a line can hold is left out of a problem. On Windows the file is told by the folder it is in (`C:\Users\Ann\.claude\settings.json`,
/// not `%USERPROFILE%\.claude\settings.json`), and so is the file that a problem begins with (`{place} is not valid JSON`): the one who reads the line, at a prompt or in a
/// window of another computer, has no shell to turn the variable into a folder, and nothing reads the place back as a path (`parse_lines` keeps the text, and the window shows it).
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
            Standing::Trouble(problem) => format!("trouble {}", one_line(&crate::os_paths::shown_in_full(problem))),
        };
        text.push_str(&format!("{}\t{standing}\t{}\n", entry.agent.word(), one_line(&crate::os_paths::shown_in_full(&entry.place))));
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
    change(agent, "install")
}

/// Takes what was set up out again.
pub fn take_out(agent: Agent) -> (Vec<String>, Option<String>) {
    change(agent, "uninstall")
}

/// What `set_up` would change, said and not done: the same file in the same place, and nothing written. An agent that tells Cursio how it is by itself has nothing to set up and nothing to say.
pub fn would_set_up(agent: Agent) -> (Vec<String>, Option<String>) {
    would(agent, "install")
}

/// What `take_out` would change, said and not done.
pub fn would_take_out(agent: Agent) -> (Vec<String>, Option<String>) {
    would(agent, "uninstall")
}

fn would(agent: Agent, verb: &str) -> (Vec<String>, Option<String>) {
    if agent.tells_by_itself() {
        return (Vec::new(), None);
    }
    install::would_change_for(verb, agent.word())
}

fn change(agent: Agent, verb: &str) -> (Vec<String>, Option<String>) {
    if agent.tells_by_itself() {
        return (Vec::new(), Some(tr_f!("{agent} has nothing to set up: it tells Cursio how it is by itself", agent = agent.word())));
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

/// Notes in `folder` that it was shown (a start with a data folder of its own is told so by the one that made it).
pub(crate) fn mark_seen_in(folder: &Path) {
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(marker_in(folder), "1\n");
}

#[cfg(all(test, feature = "gui"))]
mod choice_disk_tests;
#[cfg(test)]
mod choice_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod broken_tests;
#[cfg(test)]
mod one_source_tests;
#[cfg(test)]
mod refused_hooks_tests;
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
        for &agent in Agent::all() {
            assert!(!agent.title().is_empty() && !agent.gives().is_empty());
        }
        // The words are what `cursio hooks install` is given.
        assert_eq!(
            Agent::all().iter().copied().map(Agent::word).collect::<Vec<_>>(),
            // Mended to the new fact (the card of Droid): its word is the last, as its card is.
            // Mended to the new fact: the eleventh card, Hermes Agent, follows Droid in the order of the registry, and its word is its program's name.
            // Mended to the new fact: the twelfth card, Antigravity, follows Hermes Agent, and its word is its program's name, `agy`.
            // Mended to the new fact: the thirteenth card, Devin, follows Antigravity, and its word is its program's name.
            ["claude", "codex", "gemini", "cursor-agent", "grok", "pi", "opencode", "omp", "dsh", "droid", "hermes", "agy", "devin"]
        );
        for &agent in Agent::all() {
            assert_eq!(Agent::of_program(agent.word()), Some(agent));
        }
    }

    #[test]
    fn only_cursor_has_no_word_for_when_it_asks_and_needs_its_program_to_be_here() {
        // Mended to the new fact (the real Droid 1.17.0, 2026-11-21, `droid_hooks_tests`): Droid's card has hooks now, and its `Notification` event says when it asks the person (`permission_prompt`,
        // `elicitation_dialog`: from Factory's page, not yet seen to fire), so Cursor Agent, which has no event for it, is the one agent with no word for when it asks again, as the name of the test says.
        // The line before said that Droid was another, whose card had no hooks and told nothing of itself.
        // Mended to the new fact (a real `agy` 1.5.11, 2026-11-21, `antigravity_hooks_tests`): the six hook events of Antigravity say that it works and that it stopped, and none says that it asks the
        // person (its first ask of the run came over ACP, as a request of the protocol), so it too has no word for when it asks, as Cursor Agent has none: a pane reads a question off its screen.
        // Mended to the new fact (the real Hermes 0.23.2, 2026-11-21, `hermes_hooks_tests`): the four events that Cursio sets up for Hermes Agent say that it works and that it stopped, and none says that it
        // asks the person, so it has no word for when it asks either: a pane reads a question off its screen, and a Thread of it asks exactly over its protocol.
        let antigravity = Agent::of_program("agy").expect("Antigravity has a card");
        let hermes = Agent::of_program("hermes").expect("Hermes Agent has a card");
        for &agent in Agent::all() {
            assert_eq!(agent.tells_when_it_asks(), agent != Agent::Cursor && agent != antigravity && agent != hermes, "{agent:?}");
            // Mended to the new fact (the card of Devin CLI): the one folder of Devin's that a page names is a project folder, and its folder at home (`~/.config/devin`, seen) stays when
            // the program is taken off, so its program has to be here, as Cursor's has (the editor's folder is not the agent's).
            assert_eq!(agent.needs_its_program(), agent == Agent::Cursor || agent == Agent::from(crate::vendors::VendorId::Devin), "{agent:?}");
        }
    }

    /// b2807: a card whose folder is no proof that it is here (`needs_its_program`: Cursor's is the editor's, Devin's is left behind by a program that was taken off) is absent without its
    /// program, whatever else its card says. omp tells by itself and its folder is its own: there the folder is proof.
    /// Mended to the new fact (the real look of Devin's card): Devin has hooks now and no longer tells by itself, so a Devin that is here stands as any card with hooks does (open, or
    /// what its file says), and the first lines of this test, which asked for the pair "needs its program and tells by itself", ask for the first half of it.
    #[test]
    fn a_card_that_needs_its_program_is_absent_without_it_though_its_folder_is_there() {
        let devin = Agent::from(crate::vendors::VendorId::Devin);
        assert!(devin.needs_its_program() && !devin.tells_by_itself(), "Devin's card needs its program and has hooks: it is told by them");
        assert_eq!(standing_found(devin, false, true, &Hooked::NotHere), Standing::Absent, "a folder `~/.config/devin` at home and no `devin` program");
        assert_eq!(standing_found(devin, false, false, &Hooked::NotHere), Standing::Absent, "neither");
        assert_eq!(standing_found(devin, true, false, &Hooked::NotHere), Standing::Open, "the program and no folder yet: it can be set up once it has made its file");
        assert_eq!(standing_found(devin, true, true, &Hooked::NotHere), Standing::Open, "both");
        assert_eq!(standing_found(devin, true, true, &Hooked::No), Standing::Open, "its file has no hook of Cursio's");
        assert_eq!(standing_found(devin, true, true, &Hooked::Yes), Standing::Done, "its file has them all");
        // Every card that says it needs its program is absent without it, whatever its folder says: the next card that says it needs no line here.
        for &agent in Agent::all().iter().filter(|agent| agent.needs_its_program()) {
            for used in [false, true] {
                for hooked in [Hooked::NotHere, Hooked::No, Hooked::Yes] {
                    assert_eq!(standing_found(agent, false, used, &hooked), Standing::Absent, "{agent:?}, folder {used}, {hooked:?}");
                }
            }
        }
        // omp tells by itself and has no need of its program: the folder that it keeps says that it has been used.
        assert_eq!(standing_found(Agent::Omp, false, true, &Hooked::NotHere), Standing::Itself);
        assert_eq!(standing_found(Agent::Omp, false, false, &Hooked::NotHere), Standing::Absent);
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

    #[cfg(windows)]
    #[test]
    fn a_file_of_windows_is_printed_by_the_folder_it_is_in_and_not_by_the_variable_that_names_it() {
        let home = crate::procinfo::home().unwrap_or_else(crate::os_paths::home_dir);
        let file = home.join(".claude").join("settings.json");
        let place = crate::os_paths::shown(&file);
        assert_eq!(place, r"%USERPROFILE%\.claude\settings.json", "a window of this computer shows the place by the variable");
        // A file that cannot be read is said with its place first (`{place} is not valid JSON`), which is the same place.
        let trouble = format!("{place} is not valid JSON");
        let line = look_lines(&[
            Entry { agent: Agent::Claude, standing: Standing::Done, place: place.clone() },
            Entry { agent: Agent::Claude, standing: Standing::Trouble(trouble), place },
        ]);
        let file = file.display().to_string();
        assert_eq!(
            line,
            format!("claude\tdone\t{file}\nclaude\ttrouble {file} is not valid JSON\t{file}\n"),
            "`cursio hooks look` says the folder: no prompt turns a variable into one"
        );
        // What reads the line back keeps the text, which the window shows as the place.
        let back = parse_lines(&line);
        assert_eq!(back[0].place, file);
        assert_eq!(back[1].standing, Standing::Trouble(format!("{file} is not valid JSON")));
    }
}

//! What the first screen says of each agent, and what its one button does for the agents that are ready or only found.
//!
//! The screen shows a row of marks with one dot each (ready, found, needs to sign in, not installed), one sentence, one switch and
//! Continue. A mark says only what Cursio knows: found, signed in, or cannot tell. This is the decision behind it, as plain values: which agents Continue is for, what each of them is given (that
//! Cursio is told when it works or waits, that it is taught what Cursio can do, that it gets a note at the start of a session), and
//! why an agent is given less than the sentence says. Nothing here reads or writes a file. What Continue writes is what the Set up
//! switch of Settings, Agents writes for the same agent (`settings_ui::agents_page::change`); this says it first, from the agent's
//! card in `vendors`, and a test of the window puts the two side by side.

use super::Agent;
use crate::agents_health::{self, Found, Grade, Health, Kind};
use crate::firstrun::{self, Row};

/// What the screen says once, under the switch. It is true of every agent that can be in the plan: an agent that Cursio cannot teach is
/// still watched, one that tells Cursio by itself is still taught, and what is written is in the agent's own folder (`Plan::not_taught_line` says
/// who is not taught yet, in one line, and the table of "What exactly?" says why of each and how each is watched).
pub const ONE_SENTENCE: &str = tr_const!(
    "Cursio watches your agents to tell you when one needs you, and teaches them to use it. \
    It changes only their own settings folders, and you can undo it in Settings."
);

/// The one dim line under the sentence: Cursio looks once a day, at start, for a newer Cursio and for newer agents (`update_check.rs`), and
/// this is where that is said and where it is turned off. The Welcome has no switch for it: the look is on from the start, and `Settings,
/// General` has its switch. It says what the request is (what is newest), of whom it is asked (GitHub, npm and the download page
/// of each agent: where an agent publishes its newest is in its card) and how often, and nothing of the person. It is about 115 characters,
/// so that in the roomy card it is two lines with a second line of several words, and beside Continue in a short window it is still two
/// (`update_line.rs` measures both).
pub const UPDATE_LINE: &str =
    tr_const!("Once a day Cursio asks GitHub, npm and your agents' download pages what is newest. Settings, General turns that off.");

/// The words of the one switch.
pub const SWITCH_WORDS: &str = tr_const!("Let Cursio watch and teach my agents");

/// The line under the marks when no program of an agent is on this computer: a PC says PC where a Mac says Mac (`os_words`). Only the window says it
/// (`os_words` is the window's), so the session server, which has no first screen, has no such line.
pub fn none_found() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("No agent found on this Mac")))
}

/// What the card says when it comes back from the install of `agent` and the agent is still not on this computer (b5344): that the install did not finish, in place of `none_found`, which is the
/// line of a person who has tried nothing. The agent is named, since the card's marks are many and this is the one line that says whose install it was.
pub fn install_did_not_finish(agent: Agent) -> String {
    tr_f!("The install of {name} did not finish.", name = agent.title())
}

/// The dot under an agent's mark: green when it is ready (it is here and it said, or its files say, that it is signed in), none when it is only found (it is
/// here and nothing says whether it is signed in), amber when it has to sign in first, grey when it is not installed. A mark says only what Cursio knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    Ready,
    Found,
    NeedsSignIn,
    NotInstalled,
}

impl Dot {
    /// How the model of how an agent is (`agents_health`) reads as a dot: not installed where its program is not here, needs to sign in where it
    /// said it is signed out, ready where it said, or its files say, that it is signed in (or that none is needed), found otherwise. Eleven of the thirteen
    /// cards have no command that says whether the agent is signed in, and not finding a sign-in is not finding that one is signed out, so an agent
    /// that is here and has said nothing is FOUND and never ready: the green dot was told of `pi` beside a line that said it was not signed in. The first
    /// screen keeps no set of facts of its own: this is the one place that turns them into its four dots, and the page of Settings, Agents says the same
    /// facts in its own words (`Stand`).
    pub fn of(health: &Health) -> Dot {
        match (&health.fact(Kind::Installed).grade, &health.fact(Kind::SignedIn).grade) {
            (Grade::Missing(_), _) => Dot::NotInstalled,
            (_, Grade::Missing(_)) => Dot::NeedsSignIn,
            (_, Grade::Ok) => Dot::Ready,
            _ => Dot::Found,
        }
    }

    /// Whether Continue writes for an agent that stands so: one that is here and has not said it is signed out. What is written (the hooks, the skill, the note)
    /// is the same whether or not the agent is signed in, so a found agent is served as a ready one is; one that has to sign in first is never written to.
    pub fn serves(self) -> bool {
        matches!(self, Dot::Ready | Dot::Found)
    }

    /// The dot of a row of the first run: the model is given what the first run found (`Found::of_row`).
    pub fn of_row(row: &Row) -> Dot {
        Dot::of(&agents_health::judge(row.agent.spec(), &Found::of_row(row), false))
    }
}

/// How Cursio is told what an agent is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watching {
    /// Hooks, or an extension, are written in the agent's own folder.
    Writes,
    /// The agent tells Cursio by itself: nothing is written to watch it.
    Itself,
}

/// Why an agent is given less than the sentence says. The three reasons for no skill are the three standings of the card's skills cell (`Gets::less`), so that the screen says of an
/// agent what the card says and not one sentence for them all: the cell is what the Customize view and the page of the agent in Settings read too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Less {
    /// The card says it has no folder of skills that Cursio knows (the skills cell is `Not`): it is watched and not taught.
    NoSkillsFolder,
    /// It tells Cursio by itself: there is nothing to write to watch it.
    TellsItself,
    /// Cursio does not read where it keeps its skills (the cell is `Unknown`): it is watched and not taught.
    SkillsNotRead,
    /// Cursio reads the folders of its skills (the cell is `Has`) and has not seen it follow a link into them, so the card has no `skills_subdir` and no skill is put there: it is watched and
    /// not taught.
    SkillsNotLinked,
}

/// What Continue gives one agent that is ready, read from the agent's card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gets {
    pub agent: Agent,
    pub watching: Watching,
    /// The skill that tells the agent how to use Cursio, linked in its own folder of skills.
    pub skill: bool,
    /// The note at the start of each session, said by the hook that starts it, while the note is on in Settings.
    pub note: bool,
    /// The place that is changed, as it is shown: the file of its hooks, and for an agent with none the folder its skill goes in.
    pub place: String,
}

impl Gets {
    /// What an agent is given, without saying where.
    pub fn of(agent: Agent) -> Gets {
        let spec = agent.spec();
        let skill = spec.skills_subdir.is_some();
        Gets {
            agent,
            watching: if agents_health::tells_itself(spec) { Watching::Itself } else { Watching::Writes },
            skill,
            // The note is switched on only for an agent that has a skill, whatever its card says it could take (the Set up switch of
            // Settings does the same).
            note: skill && spec.can_take_session_start_hint,
            place: String::new(),
        }
    }

    /// Each reason that this agent is given less, in the order they are said. Whether the skill is written is what the card gives (`skills_subdir`, which the writers use); WHY it is not is
    /// read from the card's skills cell, and a test of the cards (`customize_tests`) holds the two to each other, so a card that changes one without the other is a red test.
    pub fn less(&self) -> Vec<Less> {
        use crate::vendors::customize::Cell;
        let mut less = Vec::new();
        if self.watching == Watching::Itself {
            less.push(Less::TellsItself);
        }
        if !self.skill {
            less.push(match self.agent.spec().customize.skills {
                Cell::Not(_) => Less::NoSkillsFolder,
                Cell::Unknown => Less::SkillsNotRead,
                Cell::Has(_) => Less::SkillsNotLinked,
            });
        }
        less
    }

    /// Why no skill is written for this agent, as one sentence for its row of the table of "What exactly?": one of the three standings of the card's skills cell (`Less`), each true of the
    /// agents it is said of and of no others (the one line that said "there is no skills folder to teach in" of all of them was not true of an agent that has such a folder and is only not given a
    /// skill in it). None where the agent is taught. The text is English, as the cell gives it, and the place that draws it asks `tr!` for it.
    pub fn why_not_taught(&self) -> Option<&'static str> {
        if self.skill {
            return None;
        }
        let less = self.less();
        Some(if less.contains(&Less::NoSkillsFolder) {
            tr!("It has no skills folder that Cursio knows of.")
        } else if less.contains(&Less::SkillsNotRead) {
            tr!("Cursio does not read its skills.")
        } else {
            tr!("Cursio has not seen it load a linked skill.")
        })
    }
}

/// Which agents Continue is for and what each is given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    gets: Vec<Gets>,
}

/// What Continue does for these agents when the switch is `on`: for each that is ready or only found, what its card says it is given; for one that
/// is not installed or has to sign in first, nothing (it is never written to); with the switch off, nothing at all. The order is the
/// order of the rows.
pub fn plan(rows: &[Row], on: bool) -> Plan {
    if !on {
        return Plan::default();
    }
    let gets = rows
        .iter()
        .filter(|row| Dot::of_row(row).serves())
        .filter(|row| continue_can_write_for(row.agent.spec()))
        .map(|row| {
            let mut gets = Gets::of(row.agent);
            gets.place = place_of(row, &gets);
            gets
        })
        .collect();
    Plan { gets }
}

/// Whether there is anything that Continue could write for the agent of this card: the hooks that its card says how to install, or the link of the
/// skill of an agent that tells Cursio by itself. An agent whose card has neither (Droid was one until the real Droid 1.17.0 of 2026-11-21 gave it its hooks) is
/// watched from its screen and in a Thread, and is not in the plan, so that the screen never says of it that something is written.
pub(super) fn continue_can_write_for(card: &crate::vendors::VendorSpec) -> bool {
    card.hooks.is_some() || agents_health::tells_itself(card)
}

/// The place an agent is changed at, as the table of "What exactly?" shows it.
fn place_of(row: &Row, gets: &Gets) -> String {
    if !row.place.is_empty() {
        return row.place.clone();
    }
    // An agent that tells Cursio by itself has no file of hooks: what it is given is the link of the skill.
    let spec = row.agent.spec();
    match spec.skills_subdir.filter(|_| gets.skill) {
        Some(skills) => format!("~/{}/{skills}", spec.default_home_rel),
        None => String::new(),
    }
}

impl Plan {
    pub fn gets(&self) -> &[Gets] {
        &self.gets
    }

    pub fn agents(&self) -> Vec<Agent> {
        self.gets.iter().map(|gets| gets.agent).collect()
    }

    /// The cards' keys of the agents of this plan whose Thread goes through an npm package (`adapters::known`): Continue puts the adapter of each on
    /// this computer in the background, so that the first Thread does not wait for the registry (fix105).
    pub fn adapters(&self) -> Vec<&'static str> {
        self.gets.iter().map(|gets| gets.agent.spec()).filter(|card| agents_health::adapter_of(card).is_some()).map(|card| card.key).collect()
    }

    /// Whether some agent of the plan is given the note, which is when the note is turned on in the config.
    pub fn note(&self) -> bool {
        self.gets.iter().any(|gets| gets.note)
    }

    /// The part of the plan that is for these agents: what was done is what was planned for the agents it was done to.
    pub fn only(&self, agents: &[Agent]) -> Plan {
        Plan { gets: self.gets.iter().filter(|gets| agents.contains(&gets.agent)).cloned().collect() }
    }

    /// The agents of this plan that are given no skill, in the order of the rows: Cursio watches them (or they tell it by themselves) and cannot teach them yet. Each has its own reason in the table of
    /// "What exactly?" (`Gets::why_not_taught`).
    pub fn untaught(&self) -> Vec<&'static str> {
        self.gets.iter().filter(|gets| !gets.skill).map(|gets| gets.agent.title()).collect()
    }

    /// The ONE line under the sentence of the switch, for what the sentence does not say: who is not taught yet. It names the agents and gives no reasons: the box had five lines of them (one for each
    /// standing of the card's skills cell, one for each thing that is written for an agent that tells Cursio by itself, and the update line after them), and with every agent here `What exactly?` stood
    /// under the fold of a window 900 high. The table says why of each agent and how it is watched. None where every agent of the plan is given its skill, so that Claude Code alone has no line.
    pub fn not_taught_line(&self) -> Option<String> {
        let names = self.untaught();
        (!names.is_empty()).then(|| tr_f!("Not taught yet: {names}.", names = firstrun::and_list(&names)))
    }
}

/// Who is ready, who is only found and who has to sign in, in the order of the marks; and who is not here, which none of the first three is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Readiness {
    pub ready: Vec<Agent>,
    pub found: Vec<Agent>,
    pub needs_sign_in: Vec<Agent>,
    /// The agents whose program is not here: what the line under the rows names where some other agent is (`not_here_line`).
    pub not_here: Vec<Agent>,
}

pub fn readiness(rows: &[Row]) -> Readiness {
    let mut readiness = Readiness::default();
    for row in rows {
        match Dot::of_row(row) {
            Dot::Ready => readiness.ready.push(row.agent),
            Dot::Found => readiness.found.push(row.agent),
            Dot::NeedsSignIn => readiness.needs_sign_in.push(row.agent),
            Dot::NotInstalled => readiness.not_here.push(row.agent),
        }
    }
    readiness
}

/// The agents that are here and not known to be signed out, in the order of the rows: those that are ready and those that are only found (`Dot::serves`). What `Review with…` lists
/// and what Continue can write for start from these: neither needs the agent to have said that it is signed in.
pub fn served(rows: &[Row]) -> Vec<Agent> {
    rows.iter().filter(|row| Dot::of_row(row).serves()).map(|row| row.agent).collect()
}

impl Readiness {
    /// Whether no program of an agent is here. Whether the looking is over is the window's to say.
    pub fn none_found(&self) -> bool {
        self.ready.is_empty() && self.found.is_empty() && self.needs_sign_in.is_empty()
    }

    /// Whether Continue has an agent to write for: one that is ready or only found (`Dot::serves`). The switch, its sentence and "What exactly?" are there for them.
    pub fn serves(&self) -> bool {
        !self.ready.is_empty() || !self.found.is_empty()
    }

    /// Whether `agent` is here, however it stands: ready, found or having to sign in.
    pub fn has(&self, agent: &Agent) -> bool {
        self.ready.contains(agent) || self.found.contains(agent) || self.needs_sign_in.contains(agent)
    }

    /// Whether some agent is here and some other is not: the case of the line under the rows that names the missing ones and has the way to install them (b4742). With none here the screen has
    /// its one action that shows how to install every agent (`none_found`), and with every agent here there is nothing to say.
    pub fn some_are_not_here(&self) -> bool {
        !self.not_here.is_empty() && !self.none_found()
    }
}

/// The line under the rows of the agents that are here, which names the agents that are not: `Not found: Codex, pi and Droid`, in the order of the marks and with the `and` of the window's
/// language. One form for one name and for many, as the words of the line are an impersonal `not found` (a Russian window says `Не найдено: ...`). None when none is missing.
pub fn not_here_line(not_here: &[Agent]) -> Option<String> {
    let names: Vec<&str> = not_here.iter().map(|agent| agent.title()).collect();
    (!names.is_empty()).then(|| tr_f!("Not found: {names}", names = firstrun::and_list(&names)))
}

/// The line that names the agents that are ready: `Claude Code is ready`, `Claude Code and Codex are ready`, and in a Russian window `Claude Code готов`, `Claude Code и Codex
/// готовы` (one word for one and another for many, as the language has them). None when none is. The English is the word of `Stand::Ready` in a sentence
/// (`the_two_lines_say_the_words_of_stand_in_english` pins that the two say the same), written out here so that a language has the text of the whole line to put its own words to,
/// and not a word to glue.
pub fn ready_line(ready: &[Agent]) -> Option<String> {
    let names: Vec<&str> = ready.iter().map(|agent| agent.title()).collect();
    match names.as_slice() {
        [] => None,
        [one] => Some(tr_f!("{name} is ready", name = one)),
        many => Some(tr_f!("{names} are ready", names = firstrun::and_list(many))),
    }
}

/// The line of an agent that has to sign in first: `Claude Code needs sign-in`, in the language of the window (`Stand::SignIn` in a sentence, as above).
pub fn sign_in_line(agent: Agent) -> String {
    tr_f!("{name} needs sign-in", name = agent.title())
}

/// The line of an agent that is here and that nothing says anything of: `Gemini CLI is found` (`Stand::Found` in a sentence, as above). It is a row of its own, with a quiet
/// `Sign in`, because an agent that is not ready carries its one next step on its own row.
pub fn found_line(agent: Agent) -> String {
    tr_f!("{name} is found", name = agent.title())
}

/// What is said once, under the rows of the agents that are only found, of why they are not ready: Cursio cannot see whether they are signed in, and the first message of a Thread
/// says it where it is not. A whole sentence for one agent and another for many, as a language has them.
pub fn found_note(count: usize) -> String {
    if count == 1 {
        tr!("Cursio cannot see whether it is signed in. If it is not, its first message will say so.").to_string()
    } else {
        tr!("Cursio cannot see whether they are signed in. If one is not, its first message will say so.").to_string()
    }
}

/// Where Node.js is got, for the line below (`node_line`). The address is SHOWN, never fetched or opened by Cursio (`outbound_tests::hosts`).
pub const NODE_GET_IT: &str = "https://nodejs.org";

/// The line that says Node.js was not found, on a PC where a Thread is offered: the Thread of Claude Code, Codex and pi goes through an npm adapter that is started with `node`
/// (`adapters`), and nothing in the app puts Node.js on a computer. It names the agents of `here` whose Thread goes that way, in the order of the marks, and gives the place to get
/// Node.js, as the line of a missing Git does (`win_git::missing_words`). None where the system is not Windows (`windows`, given and not read, so that a test asks for both), where
/// `node` was found (`node_found`: `firstrun::node_is_here`) and where no agent that is here has such a Thread.
pub fn node_line(here: &Readiness, windows: bool, node_found: bool) -> Option<String> {
    if !windows || node_found {
        return None;
    }
    let titles: Vec<&str> = Agent::all()
        .iter()
        .filter(|agent| here.has(agent))
        .filter(|agent| agents_health::adapter_of(agent.spec()).is_some())
        .map(|agent| agent.title())
        .collect();
    if titles.is_empty() {
        return None;
    }
    Some(node_words(&titles))
}

/// The sentence of `node_line` for the agents named in `titles`, which is one sentence for the first screen and for the Thread of an agent whose launcher (`npx`) is not there
/// (`chat_states::not_installed_reason`): a resumed Thread says what the first screen says, in its words, and not that the agent is not installed.
pub fn node_words(titles: &[&str]) -> String {
    let names = firstrun::and_list(titles);
    if titles.len() == 1 {
        tr_f!("Node.js was not found, and the Thread of {names} needs it: get it at {url}, then start Cursio again.", names = names, url = NODE_GET_IT)
    } else {
        tr_f!("Node.js was not found, and the Threads of {names} need it: get it at {url}, then start Cursio again.", names = names, url = NODE_GET_IT)
    }
}

/// What is said once, as a quiet line, when Continue is over: which agents were set up, which could not be, and where each is undone or
/// tried again. Nothing when nothing was done and nothing failed (the switch was off, or no agent was ready).
pub fn told(done: &[Agent], failed: &[Agent]) -> Option<String> {
    let names = |agents: &[Agent]| -> String {
        let titles: Vec<&str> = agents.iter().map(|agent| agent.title()).collect();
        if titles.len() > 3 { tr_n!(titles.len(), "{n} agent", "{n} agents") } else { firstrun::and_list(&titles) }
    };
    match (done.is_empty(), failed.is_empty()) {
        (true, true) => None,
        (false, true) => Some(tr_f!("Cursio is set up for {done}. You can undo it in Settings, Agents.", done = names(done))),
        (false, false) => Some(tr_f!(
            "Cursio is set up for {done}. {failed} could not be set up: you can try again in Settings, Agents.",
            done = names(done),
            failed = names(failed)
        )),
        (true, false) => Some(tr_f!("{failed} could not be set up: you can try again in Settings, Agents.", failed = names(failed))),
    }
}

#[cfg(test)]
mod tests {

    /// The agents by their names, for the tables below (`use Agent::*` was a glob of the variants of an enum, and `Agent` is a card now). Antigravity, the twelfth card,
    /// is named by its card, as a card that no list of names knows is.
    #[allow(non_upper_case_globals)]
    mod named {
        use crate::welcome::Agent;
        pub const Antigravity: Agent = Agent(crate::vendors::VendorId::Antigravity);
        pub const Claude: Agent = Agent::Claude;
        pub const Codex: Agent = Agent::Codex;
        pub const Gemini: Agent = Agent::Gemini;
        pub const Cursor: Agent = Agent::Cursor;
        pub const Grok: Agent = Agent::Grok;
        pub const Pi: Agent = Agent::Pi;
        pub const OpenCode: Agent = Agent::OpenCode;
        pub const Omp: Agent = Agent::Omp;
        pub const Dsh: Agent = Agent::Dsh;
        /// Hermes Agent has no name of its own here (`welcome::Agent` names the nine that were variants, and a card that comes later needs none): it is made from its card.
        pub fn hermes() -> Agent {
            Agent::from(crate::vendors::VendorId::Hermes)
        }
    }
    use super::*;
    use crate::firstrun::Probe;
    use crate::welcome::Standing as Hooks;
    use crate::welcome::stand::Stand;
    use std::path::PathBuf;

    /// An agent as the first run found it: `here` or not, and what it said of being signed in (`None`: it cannot say).
    fn row(agent: Agent, here: bool, signed_in: Option<bool>) -> Row {
        Row {
            agent,
            here,
            program: here.then(|| PathBuf::from("/stand-in")),
            probe: Probe::Answered { version: Some("1.0".into()), signed_in },
            hooks: if here { Hooks::Open } else { Hooks::Absent },
            place: String::new(),
        }
    }

    fn all_ready() -> Vec<Row> {
        Agent::all().iter().map(|agent| row(*agent, true, Some(true))).collect()
    }

    #[test]
    fn each_of_the_nine_gets_what_its_card_says_and_each_reason_for_less_is_named() {
        use named::*;
        use Less::*;
        use Watching::*;
        // (agent, how it is watched, skill, note, why it gets less)
        // Mended to the new fact: Hermes Agent is the eleventh card, so the table has ten rows, for it is in the plan (it tells Cursio by itself) and Droid, which has nothing for Continue to write, is not (the name of the test keeps the nine that it began with).
        // Mended to the new fact (the card of Devin CLI): Devin is in the plan too (it tells Cursio by itself), so the table has twelve rows.
        // Mended to the new fact (the real Droid 1.17.0, 2026-11-21, `droid_hooks_tests`): Droid has hooks now, so Continue has something to write for it, it is in the plan and the table has thirteen rows.
        let table: [(Agent, Watching, bool, bool, Vec<Less>); 13] = [
            (Claude, Writes, true, true, vec![]),
            (Codex, Writes, true, true, vec![]),
            (Cursor, Writes, true, true, vec![]),
            (Pi, Writes, true, false, vec![]),
            (OpenCode, Writes, true, false, vec![]),
            // omp tells Cursio by itself: nothing is written to watch it, and it is still taught.
            (Omp, Itself, true, false, vec![TellsItself]),
            // These two are watched and not taught, and get no note either. Mended to the new fact (2026-12-01, the first screen reads the card's skills cell): the reason is the cell's and no longer one
            // for all: Gemini CLI's cell is `Not` (its own command manages its skills, and Cursio has not read where it keeps them), Grok's is `Unknown`. The rows said `NoSkillsFolder` for both.
            // Mended to the NEW fact (2026-12-02, b4756): Gemini CLI's cell is `Unknown` too now, for that is what its card says (Cursio has not read where it keeps its skills; it does not say that it has none),
            // so its reason is `SkillsNotRead`; the row said `NoSkillsFolder`, which says that Cursio knows of no folder for them.
            // Mended to the NEW fact (the skill folders of Gemini CLI and Grok, `gemini_grok_skills_tests`): both cells are `Has` now (their folders are read and no skill is linked in, for no page says that either
            // follows a link out of `skills/`), so the reason is `SkillsNotLinked` for both. The rows said `SkillsNotRead`.
            (Gemini, Writes, false, false, vec![SkillsNotLinked]),
            (Grok, Writes, false, false, vec![SkillsNotLinked]),
            // Droid is watched by the hooks that are written for it (its folder's `hooks.json`) and is not taught: no skill is put in its skills folder, which its page names and Cursio reads now, because no page
            // says that it follows a link out of `skills/`; so no note either. Mended to the new fact (2026-12-01): its cell is `Has`, so the reason is `SkillsNotLinked` (the row said `NoSkillsFolder`).
            (Agent::from(crate::vendors::VendorId::Droid), Writes, false, false, vec![SkillsNotLinked]),
            // dsh reads `~/.dsh/skills` (its own docs, `p3_11_dsh_skills`; this row was `false, false, [NoSkillsFolder]`), so it is taught, and its
            // hook takes the note at the start of a session.
            (Dsh, Writes, true, true, vec![]),
            // Hermes Agent had no hooks (what its Thread says comes over its protocol) and no folder of skills that was read from its pages, so it told Cursio by itself and was neither written for
            // nor taught: both reasons for less were named. Mended to the new fact (its hooks, 2026-11-22, `hermes_hooks_tests`): it has hooks of Cursio's now (the block of its `config.yaml` and the pairs of its
            // allowlist), so it is watched by what is written for it; no folder of skills is read from its pages, so it is not taught. The row said `Itself` with both reasons for less.
            // Mended again to the new fact (2026-12-01): its cell is `Unknown` (its page puts a skill below a category folder, which the view cannot read), so the reason is `SkillsNotRead`.
            // Mended to the NEW fact (its skills, 2026-12-06): the view reads that level now (`Shape::SkillCategories`), so its cell is `Has` and the reason is `SkillsNotLinked`, as for the others that read and give none.
            (hermes(), Writes, false, false, vec![SkillsNotLinked]),
            // Mended to the new fact (a real `agy` 1.5.11, 2026-11-21, `antigravity_hooks_tests`): Antigravity has hooks of Cursio's now (its named hook `cursio` in `config/hooks.json`), so it is watched
            // by what is written for it and is no longer told by its Thread alone; its skills are in a root that is not under its folder, so it is not taught, and the note of the skills has nothing to ride on.
            // The row said `Itself` with both reasons for less. Mended again to the new fact (2026-12-01): Cursio reads those skills (the cell is `Has`) and puts none there, so the reason is `SkillsNotLinked`.
            (Antigravity, Writes, false, false, vec![SkillsNotLinked]),
            // Mended to the new fact (the real look of Devin's card): Devin has hooks that Cursio sets up now (six events of a run were seen), so it is watched, and it has no folder of
            // skills that is known, so it is not taught. The card has no name in `named`: it is one card of the registry like any other.
            // Mended again to the new fact (2026-12-01): its pages name the folders of its skills and Cursio reads them (the cell is `Has`), and no skill is linked in, so the reason is `SkillsNotLinked`.
            (Agent::from(crate::vendors::VendorId::Devin), Writes, false, false, vec![SkillsNotLinked]),
        ];
        let mut seen = Vec::new();
        for (agent, watching, skill, note, less) in table {
            let gets = Gets::of(agent);
            assert_eq!((gets.watching, gets.skill, gets.note), (watching, skill, note), "{}", agent.title());
            assert_eq!(gets.less(), less, "{}", agent.title());
            // The reason is the standing of the card's skills cell: an agent that is given the skill reads its skills, and one that is not has the cause that its cell says (the table above) and no other.
            let cell = agent.spec().customize.skills;
            assert_eq!(gets.skill, skill && matches!(cell, crate::vendors::customize::Cell::Has(_)), "{}: given a skill, it reads its skills", agent.title());
            let causes = [Less::NoSkillsFolder, Less::SkillsNotRead, Less::SkillsNotLinked];
            assert_eq!(gets.less().iter().filter(|reason| causes.contains(reason)).count(), usize::from(!gets.skill), "{}: one cause for no skill, none for a skill", agent.title());
            seen.push(agent);
        }
        for &agent in Agent::all() {
            // Mended to the new fact (the card of Droid): a card with no hooks that tells nothing of itself has nothing for Continue to write, so it is not in the plan
            // and has no row here (Droid was such a card, and has its row since its hooks were seen; `vendors/droid_first_hour_tests.rs`).
            assert!(seen.contains(&agent) || !continue_can_write_for(agent.spec()), "{} is in the table", agent.title());
        }
    }

    #[test]
    fn devin_is_found_where_it_is_and_has_not_said_it_is_signed_out_and_continue_writes_its_hooks_and_no_skill() {
        let devin = Agent::from(crate::vendors::VendorId::Devin);
        // Nothing that a page says tells Cursio whether Devin is signed in (the exit code of `devin auth status` is on no page), so one that is here and has not said it is
        // signed out is FOUND, as most programs are, and is served all the same (what Continue writes does not depend on it); one that says it is signed in is ready, one that says
        // so is asked to sign in first, and one that is not here is grey. Mended to the new fact (b4738): `Found` was `Ready`, a green dot told of what nothing had said.
        assert_eq!(Dot::of_row(&row(devin, true, None)), Dot::Found);
        assert_eq!(Dot::of_row(&row(devin, true, Some(true))), Dot::Ready);
        assert_eq!(Dot::of_row(&row(devin, true, Some(false))), Dot::NeedsSignIn);
        assert_eq!(Dot::of_row(&row(devin, false, None)), Dot::NotInstalled);
        let rows = [row(devin, true, Some(false)), row(Agent::Claude, true, Some(true)), row(Agent::Pi, true, None)];
        let who = readiness(&rows);
        assert_eq!((who.ready, who.found, who.needs_sign_in), (vec![Agent::Claude], vec![Agent::Pi], vec![devin]));
        assert_eq!(sign_in_line(devin), "Devin needs sign-in");
        // Mended to the new fact (the real look of Devin's card): it is watched by hooks that Continue writes, and it is not taught, which is said in a line of its own (it used to be told by its
        // Thread alone, with nothing written for it). Mended again to the new fact (2026-12-01): the line is the one for an agent whose skills Cursio reads and puts none in, and the test pins that it is
        // ONE line that names Devin (a pin of the sentence's words is a pin of look: the reason itself, `Less::SkillsNotLinked`, is pinned in the table of `each_of_the_nine_gets_what_its_card_says_and_each_reason_for_less_is_named`).
        let plan = plan(&[row(devin, true, None)], true);
        assert_eq!(plan.agents(), [devin]);
        // Mended to the NEW fact (b4943): the line is ONE for every agent that is not taught, and it names Devin; the reason is Devin's own, in the table (`why_not_taught`).
        assert!(plan.not_taught_line().is_some_and(|line| line.contains("Devin")), "{:?}", plan.not_taught_line());
        assert!(plan.gets()[0].why_not_taught().is_some(), "Devin is given no skill, and the table says why");
    }

    /// b4742: the agents that are not here are named in the order of the marks, by a line that exists only where some other agent is here: with none here the screen has its one action
    /// that shows how to install every agent, and with every agent here there is nothing to say.
    #[test]
    fn the_agents_that_are_not_here_are_named_in_the_order_of_the_marks_and_only_where_some_other_is_here() {
        let rows = [row(Agent::Claude, true, Some(true)), row(Agent::Codex, false, None), row(Agent::Pi, true, None), row(Agent::Gemini, false, None)];
        let who = readiness(&rows);
        assert_eq!(who.not_here, vec![Agent::Codex, Agent::Gemini]);
        assert!(who.some_are_not_here());
        let line = not_here_line(&who.not_here).expect("two are missing, so there is a line");
        assert!(line.contains("Codex") && line.contains("Gemini CLI") && !line.contains("Claude Code"), "{line}");
        assert!(line.find("Codex") < line.find("Gemini CLI"), "the order of the marks: {line}");
        // One missing is the same line with one name.
        assert!(not_here_line(&[Agent::Dsh]).is_some_and(|line| line.contains("dsh")));
        // None here: not the case of this line. All here: nothing is missing.
        let none = readiness(&[row(Agent::Claude, false, None), row(Agent::Codex, false, None)]);
        assert!(none.none_found() && !none.some_are_not_here() && none.not_here.len() == 2);
        let all = readiness(&[row(Agent::Claude, true, Some(true)), row(Agent::Codex, true, Some(false))]);
        assert!(!all.some_are_not_here() && not_here_line(&all.not_here).is_none());
        // An agent that has to sign in is here, and is not one of the missing.
        assert!(!readiness(&[row(Agent::Codex, true, Some(false)), row(Agent::Claude, false, None)]).not_here.contains(&Agent::Codex));
    }

    #[test]
    fn a_switch_that_is_off_applies_nothing_to_any_agent() {
        let rows = all_ready();
        assert!(plan(&rows, false).agents().is_empty() && !plan(&rows, false).note());
        // Mended to the new fact (the cards of Droid, Hermes Agent and Antigravity): Droid has nothing for Continue to write (no hooks, and it tells nothing of itself), so it is not in the plan, and the nine that were there and the two that tell Cursio by themselves (Hermes Agent and Antigravity) are: eleven of the twelve.
        // Mended to the new fact (the card of Devin CLI): Devin tells Cursio by itself too, so it is in the plan: twelve of the thirteen.
        // Mended to the new fact (the real Droid 1.17.0, 2026-11-21): Droid has hooks to write now, so it is in the plan too: all thirteen.
        assert_eq!(plan(&rows, true).agents().len(), 13, "and on, it is for the thirteen that Continue can write for: Droid has its hooks since the real Droid 1.17.0 was seen");
    }

    #[test]
    fn an_agent_that_is_not_ready_is_never_in_the_plan() {
        let rows = vec![
            row(Agent::Claude, true, Some(true)),
            // Signed out: its mark is amber and nothing is written for it.
            row(Agent::Codex, true, Some(false)),
            // Not on this Mac.
            row(Agent::Cursor, false, None),
            // Here, and no way to say whether it is signed in: it is found (a mark says only what Cursio knows), and served all the same, for what Continue writes does not depend on it.
            row(Agent::Pi, true, None),
            row(Agent::Gemini, false, None),
        ];
        let plan = plan(&rows, true);
        assert_eq!(plan.agents(), [Agent::Claude, Agent::Pi]);
        for left_out in [Agent::Codex, Agent::Cursor, Agent::Gemini] {
            assert!(!plan.agents().contains(&left_out), "{left_out:?} is not ready");
        }
        let dots: Vec<Dot> = rows.iter().map(Dot::of_row).collect();
        assert_eq!(dots, [Dot::Ready, Dot::NeedsSignIn, Dot::NotInstalled, Dot::Found, Dot::NotInstalled]);
    }

    #[test]
    fn the_plan_names_the_agents_that_get_the_note_so_that_it_is_turned_on_for_them_only() {
        let rows = vec![row(Agent::Pi, true, None), row(Agent::Gemini, true, None), row(Agent::Omp, true, None)];
        assert!(!plan(&rows, true).note(), "pi, Gemini CLI and omp take no note");
        let rows = vec![row(Agent::Pi, true, None), row(Agent::Codex, true, Some(true))];
        assert!(plan(&rows, true).note(), "Codex does");
        assert!(!plan(&rows, false).note());
        // Only what was done counts: Codex did not get it when it was only planned.
        assert!(!plan(&rows, true).only(&[Agent::Pi]).note());
        assert!(plan(&rows, true).only(&[Agent::Pi, Agent::Codex]).note());
    }

    #[test]
    fn a_plan_with_gemini_cli_says_it_is_not_taught_in_one_line_and_claude_code_alone_says_nothing_of_the_kind() {
        // Mended to the NEW fact (b4943): there is ONE line, which names the agents that are not taught and gives no reason (the table of `What exactly?` gives each its own, `why_not_taught`). The line is not pinned word
        // for word (a pin of look): which agents it names is.
        let with_gemini = plan(&[row(Agent::Claude, true, Some(true)), row(Agent::Gemini, true, None)], true);
        let said = with_gemini.not_taught_line().expect("Gemini CLI is not taught");
        assert!(said.contains("Gemini CLI") && !said.contains("Claude Code"), "{said:?}");
        // dsh stands among them on purpose: it was one of the three until `p3_11_dsh_skills` (it reads `~/.dsh/skills`), and is given all of it now. Gemini CLI and Grok stand in the one line.
        let several = plan(&[row(Agent::Gemini, true, None), row(Agent::Grok, true, None), row(Agent::Dsh, true, None)], true);
        let said = several.not_taught_line().expect("two of them are not taught");
        assert!(said.contains("Gemini CLI") && said.contains("Grok") && !said.contains("dsh"), "dsh is given all of it: {said:?}");
        assert_eq!(said.lines().count(), 1, "one line: {said:?}");
        assert_eq!(plan(&[row(Agent::Claude, true, Some(true))], true).not_taught_line(), None);
        // One that is not ready is not watched at all, so the line is not said of it.
        assert_eq!(plan(&[row(Agent::Claude, true, Some(true)), row(Agent::Gemini, true, Some(false))], true).not_taught_line(), None);
    }

    #[test]
    fn with_every_agent_ready_the_agents_that_are_not_taught_are_one_line_in_the_order_of_the_marks_and_each_has_its_own_reason_in_the_table() {
        // All thirteen are ready. Mended to the NEW fact (b4943): the lines were one for each standing of the card's skills cell and one for omp, five sentences in the box of the switch; they are ONE line that names
        // the six agents that are given no skill, in the order of the marks (the cards that the first screen names, then the others in the order of the registry, where Droid stands before Hermes Agent), and the reason is each agent's own, in the table (`Gets::why_not_taught`, the standing of the cell, which the table of
        // `each_of_the_nine_gets_what_its_card_says_and_each_reason_for_less_is_named` pins). This pins which agents stand in the line, never the words.
        let all = plan(&all_ready(), true);
        let said = all.not_taught_line().expect("six agents are not taught");
        assert_eq!(said.lines().count(), 1, "{said:?}");
        // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
        let names = ["Gemini CLI", "Grok Build", "Droid", "Hermes Agent", "Antigravity", "Devin"];
        let at: Vec<usize> = names.iter().map(|name| said.find(name).unwrap_or_else(|| panic!("{said:?} should name {name:?}"))).collect();
        assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "the order of the marks: {said:?}");
        // No agent that is given the skill is named, omp, which tells Cursio by itself, among them.
        for given in ["Claude Code", "Codex", "Cursor Agent", "dsh", "OpenCode", "omp", "pi"] {
            assert!(!said.contains(given), "{given} is taught: {said:?}");
        }
        assert_eq!(all.untaught(), names);
        // Each agent that is not taught has a reason of its own for its row of the table, and each that is taught has none.
        for gets in all.gets() {
            assert_eq!(gets.why_not_taught().is_some(), !gets.skill, "{}", gets.agent.title());
        }
        // The reasons are the standings of the cell: the pin said that Gemini CLI, Grok and Hermes Agent share one and Droid, Antigravity and Devin another.
        // Mended to the NEW fact (the skill folders of Gemini CLI, Grok and Hermes Agent): their cells are `Has` now, so the six agents that are not taught have the one reason that their folders are read and no skill is
        // linked in. The other two standings stay the reasons of a card whose cell has them (the table of
        // `each_of_the_nine_gets_what_its_card_says_and_each_reason_for_less_is_named` pins what each card has).
        let why = |title: &str| all.gets().iter().find(|gets| gets.agent.title() == title).and_then(Gets::why_not_taught);
        // The card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
        for title in ["Grok Build", "Droid", "Hermes Agent", "Antigravity", "Devin"] {
            assert_eq!(why("Gemini CLI"), why(title), "{title}");
        }
        for gets in all.gets().iter().filter(|gets| !gets.skill) {
            assert_eq!(gets.less(), [Less::SkillsNotLinked], "{}: its folders are read and no skill is linked in", gets.agent.title());
        }
    }

    #[test]
    fn omp_is_not_named_while_its_plan_gives_it_its_skill_and_the_line_follows_the_plan_when_the_plan_changes() {
        // omp as its card has it: it tells Cursio by itself, it is given its skill, and it takes no note. Mended to the NEW fact (b4943): it has no sentence of its own any more ("omp tells Cursio by itself: only its
        // skill is written for it" was one of five lines in the box of the switch); the table says `itself` in its Watching cell, and the line of who is not taught names it only when its plan gives it no skill.
        let omp = plan(&[row(Agent::Omp, true, None)], true);
        let gets = omp.gets()[0].clone();
        assert_eq!((gets.watching, gets.skill, gets.note), (Watching::Itself, true, false));
        assert_eq!(omp.not_taught_line(), None);
        assert_eq!(gets.why_not_taught(), None);

        // The line is read from the plan and not kept beside it: it names an agent exactly when its plan gives it no skill, whatever else it is given.
        for (skill, note) in [(false, false), (true, false), (true, true)] {
            let changed = Plan { gets: vec![Gets { skill, note, ..gets.clone() }] };
            assert_eq!(changed.not_taught_line().is_some_and(|line| line.contains("omp")), !skill, "skill {skill}, note {note}");
            assert_eq!(changed.gets()[0].why_not_taught().is_some(), !skill);
        }

        // Agents that are not given a skill are one line, said of them all, whatever each is told by.
        let like_omp = |agent: Agent, skill: bool| Gets { agent, skill, ..gets.clone() };
        let apart = Plan { gets: vec![like_omp(Agent::Omp, true), like_omp(Agent::Dsh, false), like_omp(Agent::Pi, false)] };
        let said = apart.not_taught_line().expect("two are not taught");
        assert!(said.contains("dsh") && said.contains("pi") && !said.contains("omp"), "{said:?}");
        assert_eq!(said.lines().count(), 1, "{said:?}");
        // An agent that is watched by what is written for it and one that tells Cursio by itself are the same to this line: it says who is not taught, and the table says how each is watched.
        let mixed = plan(&[row(Agent::Gemini, true, None), row(Agent::Omp, true, None)], true);
        assert!(mixed.not_taught_line().is_some_and(|line| line.contains("Gemini CLI") && !line.contains("omp")), "{:?}", mixed.not_taught_line());
    }

    #[test]
    fn the_table_shows_the_file_of_the_hooks_and_for_omp_the_folder_of_its_skills() {
        let mut claude = row(Agent::Claude, true, Some(true));
        claude.place = "~/.claude/settings.json".into();
        // A row with no file of hooks shows the folder its skill goes in, and none when the agent has none: dsh was the one with none here
        // (`""`) until `p3_11_dsh_skills` (it reads `~/.dsh/skills`), so Gemini CLI is now.
        let plan = plan(&[claude, row(Agent::Omp, true, None), row(Agent::Dsh, true, None), row(Agent::Gemini, true, None)], true);
        let places: Vec<&str> = plan.gets().iter().map(|gets| gets.place.as_str()).collect();
        assert_eq!(places, ["~/.claude/settings.json", "~/.omp/agent/skills", "~/.dsh/skills", ""]);
    }

    #[test]
    fn the_line_under_the_marks_names_who_is_ready_and_who_has_to_sign_in_in_the_order_of_the_rows() {
        assert_eq!(ready_line(&[]), None);
        assert_eq!(ready_line(&[Agent::Claude]).as_deref(), Some("Claude Code is ready"));
        assert_eq!(ready_line(&[Agent::Claude, Agent::Codex]).as_deref(), Some("Claude Code and Codex are ready"));
        assert_eq!(
            ready_line(&[Agent::Claude, Agent::Codex, Agent::Pi]).as_deref(),
            Some("Claude Code, Codex and pi are ready")
        );
        assert_eq!(sign_in_line(Agent::Claude), "Claude Code needs sign-in");
        let rows = vec![
            row(Agent::Claude, true, Some(true)),
            row(Agent::Codex, true, Some(false)),
            row(Agent::Pi, true, None),
            row(Agent::Gemini, false, None),
        ];
        let here = readiness(&rows);
        // Mended to the new fact (b4738): pi is here and says nothing of being signed in, so it is found and no longer in the line of who is ready.
        assert_eq!((here.ready.clone(), here.found.clone(), here.needs_sign_in.clone()), (vec![Agent::Claude], vec![Agent::Pi], vec![Agent::Codex]));
        assert!(here.serves() && here.has(&Agent::Pi) && here.has(&Agent::Codex) && !here.has(&Agent::Gemini));
        assert!(readiness(&[row(Agent::Claude, false, None)]).none_found());
        assert!(!readiness(&[row(Agent::Claude, true, Some(false))]).none_found(), "one that has to sign in is found");
        assert!(!readiness(&[row(Agent::Pi, true, None)]).none_found(), "one that is only found is found");
        assert!(readiness(&[row(Agent::Pi, true, None)]).serves(), "and is served");
        assert!(!readiness(&[row(Agent::Codex, true, Some(false))]).serves(), "one that has to sign in first is not");
    }

    /// The line of an agent that is only found and the one sentence under such rows: the line names the agent and is none of the other lines of an agent, and the sentence is one for one agent
    /// and one for many (the words are not pinned, a pin of look; that the lines differ, and that neither sentence is empty, is).
    #[test]
    fn an_agent_that_is_only_found_has_a_line_of_its_own_and_one_sentence_says_why_it_is_not_ready() {
        for agent in [Agent::Pi, Agent::Gemini] {
            let line = found_line(agent);
            assert!(line.contains(agent.title()), "{line}");
            assert!(line != sign_in_line(agent) && Some(&line) != ready_line(&[agent]).as_ref(), "a found agent is neither ready nor asked to sign in: {line}");
        }
        let (one, many) = (found_note(1), found_note(2));
        assert!(!one.is_empty() && !many.is_empty() && one != many, "{one:?} {many:?}");
        assert_eq!(found_note(3), many);
    }

    /// The two lines are written out whole so that a language has a text to put its words to; the words of `Stand` are what they say in English, and a change of one is a change of the
    /// other (`the_words_are_spelled_out_in_this_file_alone` keeps the single words out of this file, and cannot see these).
    #[test]
    fn the_two_lines_say_the_words_of_stand_in_english() {
        let (claude, codex) = (Agent::Claude.title(), Agent::Codex.title());
        assert_eq!(ready_line(&[Agent::Claude]).unwrap(), format!("{claude} is {}", Stand::Ready.plain()));
        assert_eq!(ready_line(&[Agent::Claude, Agent::Codex]).unwrap(), format!("{claude} and {codex} are {}", Stand::Ready.plain()));
        assert_eq!(sign_in_line(Agent::Claude), format!("{claude} {}", Stand::SignIn.plain()));
    }

    /// With Russian the line has its own word for one and for many, and the `and` of a list is the language's (`firstrun::and_list`); with English nothing moved.
    #[test]
    fn the_ready_line_and_the_sign_in_line_have_the_words_of_the_language_for_one_and_for_many() {
        use crate::i18n::{self, Lang};
        let said = |lang: Lang, ready: &[Agent]| {
            let _speaking = i18n::forced::speak(lang);
            ready_line(ready).unwrap()
        };
        assert_eq!(said(Lang::Ru, &[Agent::Claude]), "Claude Code готов");
        assert_eq!(said(Lang::Ru, &[Agent::Claude, Agent::Codex]), "Claude Code и Codex готовы");
        assert_eq!(said(Lang::Ru, &[Agent::Claude, Agent::Codex, Agent::Pi]), "Claude Code, Codex и pi готовы");
        assert_eq!(said(Lang::En, &[Agent::Claude, Agent::Codex, Agent::Pi]), "Claude Code, Codex and pi are ready");
        {
            let _speaking = i18n::forced::speak(Lang::Ru);
            assert_eq!(sign_in_line(Agent::Codex), "Codex: нужно войти");
            assert_eq!(firstrun::and_list(&["a", "b"]), "a и b");
            assert_eq!(firstrun::and_list(&["a"]), "a", "one name has no `and`");
        }
        assert_eq!(sign_in_line(Agent::Codex), "Codex needs sign-in");
    }

    /// The row of an agent that is only found and its one sentence are said in the language of the window (b4738): the words of a row that is new have a Russian line, and the sentence has
    /// one for one agent and one for many. What the Russian words are is not pinned (a pin of look); that there are some, and that each keeps the agent's name, is.
    #[test]
    fn the_row_of_an_agent_that_is_found_and_its_sentence_have_the_words_of_the_language() {
        use crate::i18n::{self, Lang};
        let (english_line, english_one, english_many) = (found_line(Agent::Gemini), found_note(1), found_note(2));
        let _speaking = i18n::forced::speak(Lang::Ru);
        let line = found_line(Agent::Gemini);
        assert!(line != english_line && line.contains(Agent::Gemini.title()), "{line:?}");
        let (one, many) = (found_note(1), found_note(2));
        assert!(one != english_one && many != english_many && one != many, "a Russian window says them in Russian: {one:?} {many:?}");
        assert!(one.contains("Cursio") && many.contains("Cursio"), "{one:?} {many:?}");
    }

    #[test]
    fn what_is_said_when_continue_is_over_names_what_was_done_and_what_was_not_and_where_it_is_undone() {
        use named::*;
        assert_eq!(told(&[], &[]), None, "nothing was done and nothing failed");
        assert_eq!(
            told(&[Claude, Codex], &[]).as_deref(),
            Some("Cursio is set up for Claude Code and Codex. You can undo it in Settings, Agents.")
        );
        assert_eq!(
            told(&[Claude, Codex, Pi, Cursor], &[]).as_deref(),
            Some("Cursio is set up for 4 agents. You can undo it in Settings, Agents."),
            "a long list is a count, so that the line stays one line"
        );
        assert_eq!(
            told(&[Claude], &[Codex]).as_deref(),
            Some("Cursio is set up for Claude Code. Codex could not be set up: you can try again in Settings, Agents.")
        );
        assert_eq!(
            told(&[], &[Codex]).as_deref(),
            Some("Codex could not be set up: you can try again in Settings, Agents.")
        );
    }

    #[test]
    fn continue_puts_the_adapter_of_each_agent_it_gives_a_thread_to_on_this_computer() {
        let mut keys = plan(&all_ready(), true).adapters();
        keys.sort();
        assert_eq!(keys, ["claude", "codex", "pi"], "the three whose Thread goes through an npm package");
        assert!(plan(&all_ready(), false).adapters().is_empty(), "a switch that is off does nothing");
        // An agent that is not installed is not given one, and one that starts its own program has none.
        let some = vec![row(Agent::Claude, true, Some(true)), row(Agent::Codex, false, None), row(Agent::Cursor, true, Some(true))];
        assert_eq!(plan(&some, true).adapters(), ["claude"]);
    }

    /// The first screen about Node.js (build264, item 2): the Thread of Claude Code, Codex and pi starts an npm adapter with `node`, and nothing in the app puts Node.js on a
    /// PC. Where a Thread is offered on Windows and `node` was not found, ONE line says so, names the agents whose Thread needs it, and shows where to get it.
    #[test]
    fn a_pc_where_node_was_not_found_is_told_so_once_by_the_names_of_the_agents_whose_thread_starts_with_it() {
        let rows = vec![
            row(Agent::Claude, true, Some(true)),
            // An agent that has to sign in first is offered a Thread too.
            row(Agent::Codex, true, Some(false)),
            // Here, and its Thread has no adapter.
            row(Agent::Cursor, true, None),
            // Not here: not offered.
            row(Agent::Pi, false, None),
        ];
        let line = node_line(&readiness(&rows), true, false).expect("a PC where node was not found is told");
        assert_eq!(
            line,
            format!("Node.js was not found, and the Threads of Claude Code and Codex need it: get it at {NODE_GET_IT}, then start Cursio again.")
        );
        assert_eq!(line.matches(NODE_GET_IT).count(), 1, "the address once: {line}");
        assert!(!line.contains("Cursor Agent") && !line.contains(" pi "), "an agent with no adapter, or one that is not here, is not named: {line}");
        let one = node_line(&readiness(&[row(Agent::Pi, true, None)]), true, false).expect("one agent");
        assert!(one.contains("the Thread of pi needs it"), "{one}");
        let signing = node_line(&readiness(&[row(Agent::Codex, true, Some(false))]), true, false).expect("an agent that signs in first");
        assert!(signing.contains("the Thread of Codex needs it"), "{signing}");
        // Said nowhere else: another system, a PC where node was found, a PC where no Thread that needs it is offered.
        assert_eq!(node_line(&readiness(&rows), false, false), None, "another system");
        assert_eq!(node_line(&readiness(&rows), true, true), None, "node was found");
        assert_eq!(node_line(&readiness(&[row(Agent::Claude, false, None)]), true, false), None, "no agent is here");
        assert_eq!(node_line(&readiness(&[row(Agent::Cursor, true, None), row(Agent::Gemini, true, None)]), true, false), None, "no adapter");
    }

    /// The card that comes back from an install that left the agent not found is not the card of a person who tried nothing (b5344): its line names the agent whose install it was.
    #[test]
    fn the_line_of_an_install_that_did_not_finish_names_the_agent_and_is_not_the_line_of_no_agent_found() {
        for agent in Agent::all().iter() {
            let line = install_did_not_finish(*agent);
            assert!(line.contains(agent.title()), "{line}");
            assert_ne!(line, none_found(), "{}", agent.title());
        }
    }
}

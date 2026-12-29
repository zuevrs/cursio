//! What the first screen says of each agent, and what its one button does for the agents that are ready or only found.
//!
//! The screen shows a row of marks with one dot each (ready, found, needs to sign in, not installed, or a program that cannot be run), one sentence, one switch and
//! Continue. A mark says only what Cursio knows: found, signed in, or cannot tell. This is the decision behind it, as plain values: which agents Continue is for, what each of them is given (that
//! Cursio is told when it works or waits, that it is taught what Cursio can do, that it gets a note at the start of a session), and,
//! for the tests that hold the plan to the cards, why an agent is given less. Nothing here reads or writes a file. What Continue writes is what the Set up
//! switch of Settings, Agents writes for the same agent (`settings_ui::agents_page::change`); this says it first, from the agent's
//! card in `vendors`, and a test of the window puts the two side by side.

use super::pointer;
use super::stand::Stand;
use super::Agent;
use crate::agents_health::{self, Found, Grade, Health, Kind};
use crate::firstrun::{self, Probe, Row};

/// The one sentence of the screen, which is also the label of its one switch: it says what Cursio is for, in the person's words, and nothing of how (no adapter, no protocol, no
/// folder). What the switch changes, and where it is undone, is the line under it (`switch_note`), and what each agent is given is `Gets`.
pub const SWITCH_WORDS: &str = tr_const!("Set up my agents so Cursio can tell me when one needs me");

/// The line under the one switch: what pressing Continue edits, and where it is undone. A person who is asked to let a program write into other programs' settings reads this before he
/// presses, so it stands on the screen and is no tooltip. Where the switch is drawn at all (`Readiness::serves`) the line is. The words of the page are marked (`pointer`): the window draws
/// them as a press, and `switch_note` is the same line plain.
pub fn switch_note_marked() -> &'static str {
    tr!("Changes only your agents' own settings; undo any time in [Settings, Agents]")
}

/// `switch_note_marked` as it is said where nothing is pressed.
pub fn switch_note() -> String {
    pointer::plain(switch_note_marked())
}

/// The words of the switch where the first run is for ONE agent (the review of the first run): the agent is named, and there is no plural.
pub fn switch_words_of(agent: Agent) -> String {
    tr_f!("Enable {name} status alerts", name = agent.title())
}

/// The line under that switch, with the words of the page marked: what it edits, and where it is taken out again.
pub fn switch_note_marked_of(agent: Agent) -> String {
    tr_f!("Edits {name} settings. Undo in [Settings, Agents]", name = agent.title())
}

/// The sentence of the screen that is no agent's: no program of an agent is on this computer. A PC says PC where a Mac says Mac (`os_words`). Only the window says it
/// (`os_words` is the window's), so the session server, which has no first screen, has no such line. Every other place that says that no agent was found says it with these words
/// (`controls::no_agent_found`), so that the first screen, the list of a Thread's agents, the palette and the field of a Thread say one thing.
pub fn none_found() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("No agent found on this Mac")))
}

/// Where to go when no agent is here, marked (`pointer`): Settings, Agents lists every agent that is not here and shows how to get its program (Cursio runs none of it). It follows
/// `none_found` after a colon where the two are one line (here, and in the palette: `controls::no_agent_found_line`), and stands alone under it in the field of a Thread.
pub fn install_way() -> &'static str {
    tr!("[Settings, Agents] shows how to install one")
}

/// The same where ONE agent that was chosen is not here: the line before it names the agent, so the way says `it` where `install_way` says `one`.
pub fn install_way_of_chosen() -> &'static str {
    tr!("[Settings, Agents] shows how to install it")
}

/// `none_found` and where to go next, in one line with the words of the page marked, for the window that draws them as a press.
pub fn none_found_marked() -> String {
    format!("{}: {}", none_found(), install_way())
}

/// `none_found_marked` as it is said where nothing is pressed.
pub fn none_found_line() -> String {
    pointer::plain(&none_found_marked())
}

pub mod review;

/// The dot under an agent's mark: green when its program is here (`Ready`: its status check confirmed sign-in; `Found`: nothing says whether it is, which the mark's
/// own words say when it is rested on), amber when it has to sign in first, grey when it is not installed, red when it is here and cannot be run (`Broken`: the program did not
/// start, or ended as no program that runs does; its mark says why when it is rested on). A mark says only what Cursio knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    Ready,
    Found,
    NeedsSignIn,
    NotInstalled,
    Broken,
}

impl Dot {
    /// How the model of how an agent is (`agents_health`) reads as a dot: not installed where its program is not here, needs to sign in where it
    /// said it is signed out, broken where it is here and cannot be run, ready on a positive status answer, found otherwise. Eleven of the thirteen
    /// cards have no command that says whether the agent is signed in, and not finding a sign-in is not finding that one is signed out, so an agent
    /// that is here and has said nothing is FOUND and never ready: the green dot was told of `pi` beside a line that said it was not signed in. The first
    /// screen keeps no set of facts of its own: this is the one place that turns them into its four dots, and the page of Settings, Agents says the same
    /// facts in its own words (`Stand`).
    pub fn of(health: &Health) -> Dot {
        match (&health.fact(Kind::Installed).grade, &health.fact(Kind::SignedIn).grade) {
            (Grade::Missing(_), _) => Dot::NotInstalled,
            (Grade::Attention(_), _) => Dot::Broken,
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

/// Why an agent is given less than a full set-up. The three reasons for no skill are the three standings of the card's skills cell (`Gets::less`): the cell is what the Customize view and
/// the page of the agent in Settings read too, and the tests hold what Continue writes to it. The first screen does not say it, so only the tests ask.
#[cfg(any(test, test_support))]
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
}

impl Gets {
    /// What an agent is given.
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
        }
    }

    /// Each reason that this agent is given less, in the order they are said. Whether the skill is written is what the card gives (`skills_subdir`, which the writers use); WHY it is not is
    /// read from the card's skills cell, and a test of the cards (`customize_tests`) holds the two to each other, so a card that changes one without the other is a red test.
    #[cfg(any(test, test_support))]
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
        .map(|row| Gets::of(row.agent))
        .collect();
    Plan { gets }
}

/// Whether there is anything that Continue could write for the agent of this card: the hooks that its card says how to install, or the link of the
/// skill of an agent that tells Cursio by itself. An agent whose card has neither (Droid was one until the real Droid 1.17.0 of 2026-11-21 gave it its hooks) is
/// watched from its screen and in a Thread, and is not in the plan, so that the screen never says of it that something is written.
pub(super) fn continue_can_write_for(card: &crate::vendors::VendorSpec) -> bool {
    card.hooks.is_some() || agents_health::tells_itself(card)
}

impl Plan {
    /// What each agent of the plan is given: what the card says Continue will change for the choice (`choice::changes`) and what the tests that read the plan hold it to.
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

}

/// Who is ready, who is only found, who has to sign in and whose program cannot be run, in the order of the marks; an agent that is not here is none of the four.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Readiness {
    pub ready: Vec<Agent>,
    pub found: Vec<Agent>,
    pub needs_sign_in: Vec<Agent>,
    pub broken: Vec<Agent>,
}

pub fn readiness(rows: &[Row]) -> Readiness {
    let mut readiness = Readiness::default();
    for row in rows {
        match Dot::of_row(row) {
            Dot::Ready => readiness.ready.push(row.agent),
            Dot::Found => readiness.found.push(row.agent),
            Dot::NeedsSignIn => readiness.needs_sign_in.push(row.agent),
            Dot::Broken => readiness.broken.push(row.agent),
            Dot::NotInstalled => {}
        }
    }
    readiness
}

/// The agents that are here and not known to be signed out, in the order of the rows: those that are ready and those that are only found (`Dot::serves`). What `Ask an agent to review…` lists
/// and what Continue can write for start from these: neither needs the agent to have said that it is signed in.
pub fn served(rows: &[Row]) -> Vec<Agent> {
    rows.iter().filter(|row| Dot::of_row(row).serves()).map(|row| row.agent).collect()
}

/// The colour of a dot of the first screen. Ready and found are one colour: the program is here, and the dot says no more than that of its sign-in (the mark says the rest when it is rested on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Green,
    Amber,
    Grey,
    Red,
}

impl Colour {
    /// The colour as a dump says it, for the tests and the scripts that read what the window shows.
    pub fn name(self) -> &'static str {
        match self {
            Colour::Green => "green",
            Colour::Amber => "amber",
            Colour::Grey => "grey",
            Colour::Red => "red",
        }
    }

    /// The colour of the dot of an agent that stands as `dot`: red where setting it up failed, whatever it stood as before, and where its program cannot be run.
    pub fn of(dot: Dot, failed: bool) -> Colour {
        match (failed, dot) {
            (true, _) => Colour::Red,
            (false, Dot::Ready | Dot::Found) => Colour::Green,
            (false, Dot::NeedsSignIn) => Colour::Amber,
            (false, Dot::NotInstalled) => Colour::Grey,
            (false, Dot::Broken) => Colour::Red,
        }
    }
}

/// One entry of the line under the marks that names the dots: a colour and what it says, in the words of `Stand` (the page of Settings, Agents says the same ones).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub colour: Colour,
    pub words: String,
}

/// The dots that stand on the screen, each colour named once, in the order green, amber, grey, red; a colour that no mark has is not named. Ready and found, which are one colour, are one entry
/// that says both words where both stand and the one that stands where only one does, and so are the two reds: setting up that failed (`failed` are the agents that Continue could not set up) and
/// a program that cannot be run.
pub fn legend(rows: &[Row], failed: &[Agent]) -> Vec<Entry> {
    let (mut ready, mut found, mut amber, mut grey, mut setup_failed, mut cannot_run) = (false, false, false, false, false, false);
    for row in rows {
        let dot = Dot::of_row(row);
        let set_up_failed = failed.contains(&row.agent);
        match Colour::of(dot, set_up_failed) {
            Colour::Green if dot == Dot::Ready => ready = true,
            Colour::Green => found = true,
            Colour::Amber => amber = true,
            Colour::Grey => grey = true,
            Colour::Red if dot == Dot::Broken && !set_up_failed => cannot_run = true,
            Colour::Red => setup_failed = true,
        }
    }
    let green = match (ready, found) {
        (true, true) => Some(tr_f!("{ready} or {found}", ready = Stand::Ready.word(), found = Stand::Found.plain())),
        (true, false) => Some(Stand::Ready.word().to_string()),
        (false, true) => Some(Stand::Found.word().to_string()),
        (false, false) => None,
    };
    let red = match (setup_failed, cannot_run) {
        (true, true) => Some(tr_f!("{ready} or {found}", ready = tr!("Setup failed"), found = Stand::Failed.plain())),
        (true, false) => Some(tr!("Setup failed").to_string()),
        (false, true) => Some(Stand::Failed.word().to_string()),
        (false, false) => None,
    };
    [
        green.map(|words| Entry { colour: Colour::Green, words }),
        amber.then(|| Entry { colour: Colour::Amber, words: Stand::SignIn.word().to_string() }),
        grey.then(|| Entry { colour: Colour::Grey, words: Stand::NotInstalled.word().to_string() }),
        red.map(|words| Entry { colour: Colour::Red, words }),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl Readiness {
    /// Whether no program of an agent is here. Whether the looking is over is the window's to say. A program that is here and cannot be run is here: the line that says that none was found
    /// would be false of it.
    pub fn none_found(&self) -> bool {
        self.ready.is_empty() && self.found.is_empty() && self.needs_sign_in.is_empty() && self.broken.is_empty()
    }

    /// Whether Continue has an agent to write for: one that is ready or only found (`Dot::serves`). The switch and its sentence are there for them.
    pub fn serves(&self) -> bool {
        !self.ready.is_empty() || !self.found.is_empty()
    }

    /// The agents that are here and have to sign in, when no agent is here that Continue can write for: the line under the marks says it, in the words of their rows, and where to go
    /// next (`sign_in_line_of`). Where another is ready or found the switch has that place and the dots say it. (Only a lone one had the line before: with two or more that had to sign
    /// in the screen said nothing but the dots, and a person with two amber dots had no way on.)
    pub fn sign_in_only(&self) -> Option<&[Agent]> {
        (!self.serves() && !self.needs_sign_in.is_empty()).then_some(self.needs_sign_in.as_slice())
    }

}

/// The line of an agent that has to sign in first, and where to go next: `Claude Code needs sign-in. Sign in from Settings, Agents.`, in the language of the window
/// (`Stand::SignIn` in a sentence, as above). Settings, Agents has the agent's own `Sign in`, which opens its screen in a tab, where it signs the person in. The window asks
/// `sign_in_line_of`, which names one or several; this is the one-agent form that the tests say it by.
#[cfg(any(test, test_support))]
pub fn sign_in_line(agent: Agent) -> String {
    sign_in_line_of(&[agent])
}

/// `sign_in_line` for the agents that have to sign in, one or more: several are named as `told` names them (`names`), and the way on is the same one line.
pub fn sign_in_line_of(agents: &[Agent]) -> String {
    pointer::plain(&sign_in_marked_of(agents))
}

/// `sign_in_line_of` with the words of the page marked (`pointer`), for the window that draws them as a press.
pub fn sign_in_marked_of(agents: &[Agent]) -> String {
    let first = match agents {
        [one] => tr_f!("{name} needs sign-in", name = one.title()),
        _ => tr_f!("{names} need sign-in", names = names(agents)),
    };
    format!("{first}. {}", tr!("Sign in from [Settings, Agents]."))
}

/// The agents whose program is here and cannot be run (`Dot::Broken`), gathered by the reason that asking it gave (`firstrun::Probe::Broken`), in the order each reason first came, so that a
/// reason that several share is said once. The screen says each reason under the marks in every state: where another agent is ready the switch has the last place and the red dot was all that
/// said it, and a reason that is only a tooltip is one that a person who does not rest the pointer on a mark never reads.
pub fn cannot_run(rows: &[Row]) -> Vec<(Vec<Agent>, String)> {
    let mut groups: Vec<(Vec<Agent>, String)> = Vec::new();
    for row in rows {
        let (Probe::Broken(why), Dot::Broken) = (&row.probe, Dot::of_row(row)) else { continue };
        match groups.iter_mut().find(|(_, said)| said == why) {
            Some((agents, _)) => agents.push(row.agent),
            None => groups.push((vec![row.agent], why.clone())),
        }
    }
    groups
}

/// What the screen says first of the agents that share one reason why their program cannot be run: that it cannot be, and whose it is. One agent or several are named as `told` names them (`names`).
/// The reason that asking the program gave stands under it on a line of its own, in the program's own words (`it ended with exit code 127: a program that it needs was not found`).
pub fn cannot_run_what(agents: &[Agent]) -> String {
    tr_f!("{names} cannot be run", names = names(agents))
}

/// `cannot_run_what` and the reason as one line, for the dump of the window that a script reads.
pub fn cannot_run_line(agents: &[Agent], why: &str) -> String {
    format!("{}: {why}", cannot_run_what(agents))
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

/// Where Node.js is got, for the sentence below (`node_words`). The address is SHOWN, and a Thread that has no Homebrew to type the line of has a button that opens it in the person's browser
/// (`Way::OpenNodePage`); Cursio never fetches it (`outbound_tests::hosts`).
pub const NODE_GET_IT: &str = "https://nodejs.org";

/// The sentence for the agents named in `titles` whose launcher (`npx`) is not there, which is the Thread's to say (`chat_states::not_installed_reason`): it says that Node.js is what
/// is missing, and not that the agent is not installed. The first screen says nothing of it.
pub fn node_words(titles: &[&str]) -> String {
    let names = firstrun::and_list(titles);
    if titles.len() == 1 {
        tr_f!("The Thread of {names} needs Node.js: get it at {url}, then start Cursio again.", names = names, url = NODE_GET_IT)
    } else {
        tr_f!("The Threads of {names} need Node.js: get it at {url}, then start Cursio again.", names = names, url = NODE_GET_IT)
    }
}

/// The line that puts Node.js on this computer where Homebrew is, for the card of a Thread whose launcher (`npx`) is missing to type into a new tab and never run (`Way::TypeInstall`), as the lines
/// of the agents are: the one way to get it that is a line of a shell and not a page to read (`NODE_GET_IT`). None where Homebrew is not (a Mac without it, a PC): the card names the address only.
pub fn node_install_line() -> Option<&'static str> {
    node_install_line_known().flatten()
}

/// `node_install_line` as the window last heard of Homebrew (`agents::kept_find`: a draw never waits for a disk), or none where that is not known yet: a Thread that ended offers the page of Node.js only
/// where it is known that Homebrew is not here, so that the page is not offered for the moment that nobody has looked.
pub fn node_install_line_known() -> Option<Option<&'static str>> {
    #[cfg(any(test, test_support))]
    if let Some(here) = HOMEBREW_IN_TEST.with(|slot| slot.get()) {
        return Some(here.then_some(NODE_BREW_LINE));
    }
    match crate::agents::kept_find("brew") {
        crate::agents::Seen::At(_) => Some(Some(NODE_BREW_LINE)),
        crate::agents::Seen::Missing => Some(None),
        crate::agents::Seen::NotKnownYet => None,
    }
}

/// `node_install_line` looking in the folders it is given, so that a test is one computer's and not the one it runs on.
#[cfg(any(test, test_support))]
pub fn node_install_line_in(dirs: &[std::path::PathBuf]) -> Option<&'static str> {
    if let Some(here) = HOMEBREW_IN_TEST.with(|slot| slot.get()) {
        return here.then_some(NODE_BREW_LINE);
    }
    crate::agents::installed(&["brew"], dirs).contains("brew").then_some(NODE_BREW_LINE)
}

/// What Homebrew is asked to do to put Node.js on a computer.
const NODE_BREW_LINE: &str = "brew install node";

#[cfg(any(test, test_support))]
std::thread_local! {
    /// What a test has said of Homebrew for this thread (`homebrew_in_test`); none: the folders are looked in, as in a run.
    static HOMEBREW_IN_TEST: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Says that Homebrew is on this computer (`here`) or is not, for the lines of Node.js that this test thread is given until the guard is dropped. A window that draws the way on of a Thread
/// whose Node.js is missing draws what the computer has, and a test of both ways must not be the one that the computer it runs on has.
#[cfg(any(test, test_support))]
pub fn homebrew_in_test(here: bool) -> impl Drop {
    struct Guard(Option<bool>);
    impl Drop for Guard {
        fn drop(&mut self) {
            HOMEBREW_IN_TEST.with(|slot| slot.set(self.0));
        }
    }
    Guard(HOMEBREW_IN_TEST.with(|slot| slot.replace(Some(here))))
}

/// The sentence for the agent `agent` whose program is a script that Bun runs (omp) and whose Bun is not there, which the Thread says (`thread_states::ended::stopped_line`): that Bun is what is missing, and not
/// that the agent is not installed. No address is given: a host that Cursio shows is a line of the table of hosts (`outbound_tests::hosts`), and the page of Bun is not in it yet.
pub fn bun_words(agent: &str) -> String {
    tr_f!("The Thread of {agent} needs Bun, which was not found: install it, then start Cursio again.", agent = agent)
}

/// The agents as a sentence names them: up to three by their names (`Claude Code, Codex and pi`), more by their number (`5 agents`), so that a line about a dozen of them is no list.
pub fn names(agents: &[Agent]) -> String {
    let titles: Vec<&str> = agents.iter().map(|agent| agent.title()).collect();
    if titles.len() > 3 { tr_n!(titles.len(), "{n} agent", "{n} agents") } else { firstrun::and_list(&titles) }
}

/// What is said once, as a quiet line, when Continue is over: which agents were set up, which could not be, and where each is undone or
/// tried again. Nothing when nothing was done and nothing failed (the switch was off, or no agent was ready).
pub fn told(done: &[Agent], failed: &[Agent]) -> Option<String> {
    match (done.is_empty(), failed.is_empty()) {
        (true, true) => None,
        (false, true) => Some(tr_f!("Cursio is set up for {done}. Undo it in Settings, Agents.", done = names(done))),
        (false, false) => Some(tr_f!(
            "Cursio is set up for {done}. {failed} could not be set up: try again in Settings, Agents.",
            done = names(done),
            failed = names(failed)
        )),
        (true, false) => Some(tr_f!("{failed} could not be set up: try again in Settings, Agents.", failed = names(failed))),
    }
}

/// What the review of the first run says once it has set an agent up (or failed to): the same as `told`, except that it does not promise to undo what was done. A write is shown first and
/// made once, and what the person is told afterwards is where to see it, not that it can be taken back.
pub fn told_after_review(done: &[Agent], failed: &[Agent]) -> Option<String> {
    if failed.is_empty() && !done.is_empty() {
        return Some(tr_f!("Cursio is set up for {done}. Settings, Agents shows what was changed.", done = names(done)));
    }
    told(done, failed)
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
        // It is watched by hooks that Continue writes, and it is not taught: the reason is the card's own, and it is pinned in the table of `each_of_the_nine_gets_what_its_card_says_and_each_reason_for_less_is_named`.
        let plan = plan(&[row(devin, true, None)], true);
        assert_eq!(plan.agents(), [devin]);
        assert_eq!(plan.gets()[0].less(), [Less::SkillsNotLinked]);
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
    fn the_rows_are_split_into_ready_found_and_signed_out_in_the_order_of_the_marks_and_one_signed_out_agent_alone_is_named() {
        let rows = vec![
            row(Agent::Claude, true, Some(true)),
            row(Agent::Codex, true, Some(false)),
            row(Agent::Pi, true, None),
            row(Agent::Gemini, false, None),
        ];
        let here = readiness(&rows);
        // pi is here and says nothing of being signed in, so it is found and not ready.
        assert_eq!((here.ready.clone(), here.found.clone(), here.needs_sign_in.clone()), (vec![Agent::Claude], vec![Agent::Pi], vec![Agent::Codex]));
        assert!(here.serves());
        assert!(readiness(&[row(Agent::Claude, false, None)]).none_found());
        assert!(!readiness(&[row(Agent::Claude, true, Some(false))]).none_found(), "one that has to sign in is found");
        assert!(!readiness(&[row(Agent::Pi, true, None)]).none_found(), "one that is only found is found");
        assert!(readiness(&[row(Agent::Pi, true, None)]).serves(), "and is served");
        assert!(!readiness(&[row(Agent::Codex, true, Some(false))]).serves(), "one that has to sign in first is not");
        // The one line under the marks names the signed-out agents only where it is the only thing to say: no other agent is here to be set up. Mended to the new fact: it was only a LONE one that
        // the line named, so two that had to sign in had two amber dots and no line at all; the line now names both and says where to go (`sign_in_line_of`).
        assert_eq!(readiness(&[row(Agent::Codex, true, Some(false)), row(Agent::Claude, false, None)]).sign_in_only(), Some(&[Agent::Codex][..]));
        assert_eq!(readiness(&[row(Agent::Codex, true, Some(false)), row(Agent::Claude, true, Some(true))]).sign_in_only(), None, "another is ready: the switch has the place, and the dots say it");
        assert_eq!(readiness(&[row(Agent::Codex, true, Some(false)), row(Agent::Claude, true, None)]).sign_in_only(), None, "another is found: the switch has the place, and the dots say it");
        assert_eq!(
            readiness(&[row(Agent::Codex, true, Some(false)), row(Agent::Claude, true, Some(false))]).sign_in_only(),
            Some(&[Agent::Codex, Agent::Claude][..]),
            "two have to: the line names them both, in the order of the marks"
        );
        assert_eq!(readiness(&[row(Agent::Codex, false, None)]).sign_in_only(), None, "none is here: that is the other line");
    }

    /// What the first screen says in each state, as which of its parts stand and not in what words: where no program is here, only the line that says none was found; where an agent can be set
    /// up, the switch and the note under it (and no line of a sign-in); where only sign-ins are left, that line; and a program that cannot be run says why in every one of these, whatever else stands.
    #[test]
    fn the_screen_says_one_thing_in_each_state_and_the_reason_of_a_program_that_cannot_be_run_in_every_one() {
        let broken = |agent: Agent| Row {
            agent,
            here: true,
            program: Some(PathBuf::from("/stand-in")),
            probe: Probe::Broken("it ended with exit code 127".into()),
            hooks: Hooks::Open,
        };
        // (no program is here, the switch stands, the line of the sign-in stands, how many reasons of a program that cannot be run stand)
        let says = |rows: &[Row]| {
            let here = readiness(rows);
            (here.none_found(), here.serves(), here.sign_in_only().is_some(), cannot_run(rows).len())
        };
        assert_eq!(says(&[]), (true, false, false, 0), "no agent at all");
        assert_eq!(says(&[row(Agent::Claude, false, None)]), (true, false, false, 0), "one that is not here is not found");
        assert_eq!(says(&[row(Agent::Claude, true, Some(true))]), (false, true, false, 0), "one that is ready: the switch");
        assert_eq!(says(&[row(Agent::Pi, true, None)]), (false, true, false, 0), "one that is only found: the switch as well");
        assert_eq!(says(&[row(Agent::Codex, true, Some(false))]), (false, false, true, 0), "one that has to sign in: that line, and no switch");
        assert_eq!(
            says(&[row(Agent::Codex, true, Some(false)), row(Agent::Claude, true, Some(false))]),
            (false, false, true, 0),
            "two that have to sign in: one line for both"
        );
        assert_eq!(says(&[broken(Agent::Pi)]), (false, false, false, 1), "one that cannot be run is here, so none-found would be false; it says why and nothing else");
        assert_eq!(says(&[broken(Agent::Pi), row(Agent::Claude, true, Some(true))]), (false, true, false, 1), "the switch, and the reason");
        assert_eq!(says(&[broken(Agent::Pi), row(Agent::Codex, true, Some(false))]), (false, false, true, 1), "the line of the sign-in, and the reason");
        assert!(!switch_note().is_empty(), "the switch is never drawn without the line that says what it edits");
    }

    /// The line that names the dots says each colour that stands once, in the order green, amber, grey, red, and none that does not stand; ready and found are one green and say both
    /// words where both stand. The words are the ones of `Stand` (not pinned here, a pin of look): which colours are named, and in what order, is the logic.
    #[test]
    fn the_legend_names_each_colour_that_stands_once_in_order_and_ready_and_found_are_one_green() {
        let colours = |rows: &[Row], failed: &[Agent]| legend(rows, failed).into_iter().map(|entry| entry.colour).collect::<Vec<_>>();
        let all = [
            row(Agent::Claude, true, Some(true)),
            row(Agent::Pi, true, None),
            row(Agent::Codex, true, Some(false)),
            row(Agent::Cursor, false, None),
        ];
        assert_eq!(colours(&all, &[]), [Colour::Green, Colour::Amber, Colour::Grey]);
        let green = &legend(&all, &[])[0];
        assert!(green.words.contains(Stand::Ready.word()) && green.words.contains(&Stand::Found.plain()), "ready and found stand: {}", green.words);
        // Only what stands is named: nothing is said of a colour that no mark has.
        assert_eq!(colours(&[row(Agent::Claude, true, Some(true))], &[]), [Colour::Green]);
        assert_eq!(legend(&[row(Agent::Claude, true, Some(true))], &[])[0].words, Stand::Ready.word(), "ready alone says ready");
        assert_eq!(legend(&[row(Agent::Pi, true, None)], &[])[0].words, Stand::Found.word(), "found alone says found");
        assert_eq!(colours(&[row(Agent::Cursor, false, None), row(Agent::Codex, false, None)], &[]), [Colour::Grey], "none here: one grey, said once");
        assert!(colours(&[], &[]).is_empty());
        // Where setting an agent up failed its dot is red whatever it was, so the green that only it had is not named, and the red is.
        assert_eq!(colours(&all, &[Agent::Claude]), [Colour::Green, Colour::Amber, Colour::Grey, Colour::Red], "the found one still stands green");
        assert_eq!(colours(&[row(Agent::Claude, true, Some(true))], &[Agent::Claude]), [Colour::Red]);
    }

    /// The colour of a dot: ready and found are one green, and a failure is red over any of the four.
    #[test]
    fn a_dot_is_green_for_ready_and_found_amber_for_a_sign_in_grey_for_none_and_red_where_it_failed() {
        assert_eq!(Colour::of(Dot::Ready, false), Colour::Green);
        assert_eq!(Colour::of(Dot::Found, false), Colour::Green);
        assert_eq!(Colour::of(Dot::NeedsSignIn, false), Colour::Amber);
        assert_eq!(Colour::of(Dot::NotInstalled, false), Colour::Grey);
        for dot in [Dot::Ready, Dot::Found, Dot::NeedsSignIn, Dot::NotInstalled] {
            assert_eq!(Colour::of(dot, true), Colour::Red, "{dot:?}");
        }
    }

    /// The agents that have to sign in are named by their number past three, as `told` names them, so that the one line stays a line.
    #[test]
    fn several_agents_that_have_to_sign_in_are_one_line_and_a_crowd_of_them_is_a_count() {
        let two = sign_in_line_of(&[Agent::Codex, Agent::Claude]);
        assert!(two.contains(Agent::Codex.title()) && two.contains(Agent::Claude.title()), "{two}");
        let five = sign_in_line_of(&[Agent::Codex, Agent::Claude, Agent::Pi, Agent::Cursor, Agent::Gemini]);
        assert!(five.contains('5') && !five.contains(Agent::Codex.title()), "{five}");
        assert_eq!(sign_in_line(Agent::Pi), sign_in_line_of(&[Agent::Pi]));
    }

    /// The one sentence that says why an agent that is only found is not ready: one for one agent and one for many (the words are not pinned, a pin of look; that the two differ, and that neither is empty, is).
    #[test]
    fn the_sentence_of_an_agent_that_is_only_found_is_one_for_one_and_one_for_many() {
        let (one, many) = (found_note(1), found_note(2));
        assert!(!one.is_empty() && !many.is_empty() && one != many, "{one:?} {many:?}");
        assert_eq!(found_note(3), many);
    }
    /// The line is written out whole so that a language has a text to put its words to; the words of `Stand` are what it says in English, and a change of one is a change of the
    /// other (`the_words_are_spelled_out_in_this_file_alone` keeps the single words out of this file, and cannot see this). Mended to the new fact: the line goes on after that sentence
    /// to say where to go, so it is the start of the line that is the words of `Stand`.
    #[test]
    fn the_sign_in_line_says_the_words_of_stand_in_english() {
        let line = sign_in_line(Agent::Claude);
        assert!(line.starts_with(&format!("{} {}.", Agent::Claude.title(), Stand::SignIn.plain())), "{line}");
        assert!(line.len() > format!("{} {}.", Agent::Claude.title(), Stand::SignIn.plain()).len(), "and it says where to go next: {line}");
    }
    /// With Russian the line has its own words, and the `and` of a list is the language's (`firstrun::and_list`); with English nothing moved.
    #[test]
    fn the_sign_in_line_has_the_words_of_the_language() {
        use crate::i18n::{self, Lang};
        {
            let _speaking = i18n::forced::speak(Lang::Ru);
            let line = sign_in_line(Agent::Codex);
            assert!(line.starts_with("Codex: нужно войти."), "the first sentence is as it was: {line}");
            assert!(!line.contains("Settings") && !line.contains("sign in"), "and where to go next has its Russian words: {line}");
            assert_eq!(firstrun::and_list(&["a", "b"]), "a и b");
            assert_eq!(firstrun::and_list(&["a"]), "a", "one name has no `and`");
        }
        assert!(sign_in_line(Agent::Codex).starts_with("Codex needs sign-in."), "{}", sign_in_line(Agent::Codex));
    }
    /// The sentence of an agent that is only found is said in the language of the window: one for one agent and one for many. What the Russian words are is not pinned (a pin of look); that there are some is.
    #[test]
    fn the_sentence_of_an_agent_that_is_found_has_the_words_of_the_language() {
        use crate::i18n::{self, Lang};
        let (english_one, english_many) = (found_note(1), found_note(2));
        let _speaking = i18n::forced::speak(Lang::Ru);
        let (one, many) = (found_note(1), found_note(2));
        assert!(one != english_one && many != english_many && one != many, "a Russian window says them in Russian: {one:?} {many:?}");
        assert!(one.contains("Cursio") && many.contains("Cursio"), "{one:?} {many:?}");
    }
    /// Mended to the new words: the line says `Undo it in Settings, Agents.` and `try again in Settings, Agents.` (it said `You can undo it` and `you can try again` before the update card and the
    /// failure notices were put in plainer words).
    #[test]
    fn what_is_said_when_continue_is_over_names_what_was_done_and_what_was_not_and_where_it_is_undone() {
        use named::*;
        assert_eq!(told(&[], &[]), None, "nothing was done and nothing failed");
        assert_eq!(
            told(&[Claude, Codex], &[]).as_deref(),
            Some("Cursio is set up for Claude Code and Codex. Undo it in Settings, Agents.")
        );
        assert_eq!(
            told(&[Claude, Codex, Pi, Cursor], &[]).as_deref(),
            Some("Cursio is set up for 4 agents. Undo it in Settings, Agents."),
            "a long list is a count, so that the line stays one line"
        );
        assert_eq!(
            told(&[Claude], &[Codex]).as_deref(),
            Some("Cursio is set up for Claude Code. Codex could not be set up: try again in Settings, Agents.")
        );
        assert_eq!(
            told(&[], &[Codex]).as_deref(),
            Some("Codex could not be set up: try again in Settings, Agents.")
        );
    }

    /// What the review of the first run says once it has written: where the changes are shown, and no promise that they can be taken back (the review showed them first and wrote them once). A
    /// failure, whole or partial, is said as `told` says it.
    #[test]
    fn what_the_review_says_after_a_write_names_the_agents_and_promises_no_undo_and_a_failure_is_said_as_it_always_was() {
        use named::*;
        assert_eq!(told_after_review(&[], &[]), None, "nothing was done and nothing failed");
        let said = told_after_review(&[Claude, Codex], &[]).expect("a line");
        assert!(said.contains("Claude Code") && said.contains("Codex") && said.contains("Settings, Agents"), "{said}");
        assert_ne!(Some(said), told(&[Claude, Codex], &[]), "the line of the old card promises an undo that the review does not");
        let both: [(&[Agent], &[Agent]); 3] = [(&[Claude], &[Codex]), (&[], &[Codex]), (&[Claude, Codex], &[Pi])];
        for (done, failed) in both {
            assert_eq!(told_after_review(done, failed), told(done, failed), "{done:?} {failed:?}");
        }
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

}

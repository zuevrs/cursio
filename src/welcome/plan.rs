//! What the first screen says of each agent, and what its one button does for the agents that are ready.
//!
//! The screen shows a row of marks with one dot each (ready, needs to sign in, not installed), one sentence, one switch and
//! Continue. This is the decision behind it, as plain values: which agents Continue is for, what each of them is given (that
//! Cursio is told when it works or waits, that it is taught what Cursio can do, that it gets a note at the start of a session), and
//! why an agent is given less than the sentence says. Nothing here reads or writes a file. What Continue writes is what the Set up
//! switch of Settings, Agents writes for the same agent (`settings_ui::agents_page::change`); this says it first, from the agent's
//! card in `vendors`, and a test of the window puts the two side by side.

use super::Agent;
use super::stand::Stand;
use crate::firstrun::{self, Phase, Row};

/// What the screen says once, under the switch. It is true of every agent that can be in the plan: an agent that Cursio cannot teach is
/// still watched, one that tells Cursio by itself is still taught, and what is written is in the agent's own folder (`exceptions` says
/// the rest of each of those two, in a line of its own).
pub const ONE_SENTENCE: &str = "Cursio watches your agents to tell you when one needs you, and teaches them to use it. \
    It changes only their own settings folders, and you can undo it in Settings.";

/// The words of the one switch.
pub const SWITCH_WORDS: &str = "Let Cursio watch and teach my agents";

/// The line under the marks when no program of an agent is on this Mac.
pub const NONE_FOUND: &str = "No agent found on this Mac";

/// The dot under an agent's mark: green when it is ready, amber when it has to sign in first, grey when it is not installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    Ready,
    NeedsSignIn,
    NotInstalled,
}

impl Dot {
    /// An agent that is here and has not said it is signed out is ready: most programs cannot say whether they are signed in, and
    /// whether one is does not matter to what is written for it.
    pub fn of(phase: Phase) -> Dot {
        match phase {
            Phase::NotFound => Dot::NotInstalled,
            Phase::NeedsSignIn => Dot::NeedsSignIn,
            Phase::Found | Phase::Ready => Dot::Ready,
        }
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

/// Why an agent is given less than the sentence says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Less {
    /// It has no folder of skills that Cursio knows: it is watched and not taught.
    NoSkillsFolder,
    /// It tells Cursio by itself: there is nothing to write to watch it.
    TellsItself,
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
            watching: if spec.hooks.is_some() { Watching::Writes } else { Watching::Itself },
            skill,
            // The note is switched on only for an agent that has a skill, whatever its card says it could take (the Set up switch of
            // Settings does the same).
            note: skill && spec.can_take_session_start_hint,
            place: String::new(),
        }
    }

    /// Each reason that this agent is given less, in the order they are said.
    pub fn less(&self) -> Vec<Less> {
        let mut less = Vec::new();
        if self.watching == Watching::Itself {
            less.push(Less::TellsItself);
        }
        if !self.skill {
            less.push(Less::NoSkillsFolder);
        }
        less
    }
}

/// Which agents Continue is for and what each is given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    gets: Vec<Gets>,
}

/// What Continue does for these agents when the switch is `on`: for each that is ready, what its card says it is given; for one that
/// is not installed or has to sign in first, nothing (it is never written to); with the switch off, nothing at all. The order is the
/// order of the rows.
pub fn plan(rows: &[Row], on: bool) -> Plan {
    if !on {
        return Plan::default();
    }
    let gets = rows
        .iter()
        .filter(|row| Dot::of(row.phase()) == Dot::Ready)
        .map(|row| {
            let mut gets = Gets::of(row.agent);
            gets.place = place_of(row, &gets);
            gets
        })
        .collect();
    Plan { gets }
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

    /// Whether some agent of the plan is given the note, which is when the note is turned on in the config.
    pub fn note(&self) -> bool {
        self.gets.iter().any(|gets| gets.note)
    }

    /// The part of the plan that is for these agents: what was done is what was planned for the agents it was done to.
    pub fn only(&self, agents: &[Agent]) -> Plan {
        Plan { gets: self.gets.iter().filter(|gets| agents.contains(&gets.agent)).cloned().collect() }
    }

    /// What the one sentence does not say of the agents of this plan, a line for each thing: the ones that are watched and not taught,
    /// and the one that tells Cursio by itself. None for an agent that is given all of it, so that Claude Code alone has no line.
    pub fn exceptions(&self) -> Vec<String> {
        let named = |keep: &dyn Fn(&Gets) -> bool| -> Vec<&'static str> {
            self.gets.iter().filter(|gets| keep(gets)).map(|gets| gets.agent.title()).collect()
        };
        let untaught = named(&|gets| gets.less().contains(&Less::NoSkillsFolder) && gets.watching == Watching::Writes);
        let itself = named(&|gets| gets.less().contains(&Less::TellsItself));
        let mut lines = Vec::new();
        match untaught.as_slice() {
            [] => {}
            [one] => lines.push(format!("{one} is watched and not taught: there is no skills folder to teach in.")),
            many => lines.push(format!("{} are watched and not taught: there is no skills folder to teach in.", firstrun::and_list(many))),
        }
        match itself.as_slice() {
            [] => {}
            [one] => lines.push(format!("{one} tells Cursio by itself, so nothing is written to watch it.")),
            many => lines.push(format!("{} tell Cursio by themselves, so nothing is written to watch them.", firstrun::and_list(many))),
        }
        lines
    }
}

/// Who is ready and who has to sign in, in the order of the marks. An agent that is not installed is neither.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Readiness {
    pub ready: Vec<Agent>,
    pub needs_sign_in: Vec<Agent>,
}

pub fn readiness(rows: &[Row]) -> Readiness {
    let mut readiness = Readiness::default();
    for row in rows {
        match Dot::of(row.phase()) {
            Dot::Ready => readiness.ready.push(row.agent),
            Dot::NeedsSignIn => readiness.needs_sign_in.push(row.agent),
            Dot::NotInstalled => {}
        }
    }
    readiness
}

impl Readiness {
    /// Whether no program of an agent is here. Whether the looking is over is the window's to say.
    pub fn none_found(&self) -> bool {
        self.ready.is_empty() && self.needs_sign_in.is_empty()
    }
}

/// The line that names the agents that are ready: `Claude Code is ready`, `Claude Code and Codex are ready`. None when none is.
pub fn ready_line(ready: &[Agent]) -> Option<String> {
    let names: Vec<&str> = ready.iter().map(|agent| agent.title()).collect();
    match names.as_slice() {
        [] => None,
        [one] => Some(format!("{one} is {}", Stand::Ready.plain())),
        many => Some(format!("{} are {}", firstrun::and_list(many), Stand::Ready.plain())),
    }
}

/// The line of an agent that has to sign in first.
pub fn sign_in_line(agent: Agent) -> String {
    format!("{} {}", agent.title(), Stand::SignIn.plain())
}

/// What is said once, as a quiet line, when Continue is over: which agents were set up, which could not be, and where each is undone or
/// tried again. Nothing when nothing was done and nothing failed (the switch was off, or no agent was ready).
pub fn told(done: &[Agent], failed: &[Agent]) -> Option<String> {
    let names = |agents: &[Agent]| -> String {
        let titles: Vec<&str> = agents.iter().map(|agent| agent.title()).collect();
        if titles.len() > 3 { format!("{} agents", titles.len()) } else { firstrun::and_list(&titles) }
    };
    match (done.is_empty(), failed.is_empty()) {
        (true, true) => None,
        (false, true) => Some(format!("Cursio is set up for {}. You can undo it in Settings, Agents.", names(done))),
        (false, false) => Some(format!(
            "Cursio is set up for {}. {} could not be set up: you can try again in Settings, Agents.",
            names(done),
            names(failed)
        )),
        (true, false) => Some(format!("{} could not be set up: you can try again in Settings, Agents.", names(failed))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firstrun::Probe;
    use crate::welcome::Standing as Hooks;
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
        Agent::ALL.iter().map(|agent| row(*agent, true, Some(true))).collect()
    }

    #[test]
    fn each_of_the_nine_gets_what_its_card_says_and_each_reason_for_less_is_named() {
        use Agent::*;
        use Less::*;
        use Watching::*;
        // (agent, how it is watched, skill, note, why it gets less)
        let table: [(Agent, Watching, bool, bool, Vec<Less>); 9] = [
            (Claude, Writes, true, true, vec![]),
            (Codex, Writes, true, true, vec![]),
            (Cursor, Writes, true, true, vec![]),
            (Pi, Writes, true, false, vec![]),
            (OpenCode, Writes, true, false, vec![]),
            // omp tells Cursio by itself: nothing is written to watch it, and it is still taught.
            (Omp, Itself, true, false, vec![TellsItself]),
            // These three are watched and not taught: no folder of skills is known for any of them, so they get no note either.
            (Gemini, Writes, false, false, vec![NoSkillsFolder]),
            (Grok, Writes, false, false, vec![NoSkillsFolder]),
            (Dsh, Writes, false, false, vec![NoSkillsFolder]),
        ];
        let mut seen = Vec::new();
        for (agent, watching, skill, note, less) in table {
            let gets = Gets::of(agent);
            assert_eq!((gets.watching, gets.skill, gets.note), (watching, skill, note), "{}", agent.title());
            assert_eq!(gets.less(), less, "{}", agent.title());
            seen.push(agent);
        }
        for agent in Agent::ALL {
            assert!(seen.contains(&agent), "{} is in the table", agent.title());
        }
    }

    #[test]
    fn a_switch_that_is_off_applies_nothing_to_any_agent() {
        let rows = all_ready();
        assert!(plan(&rows, false).agents().is_empty() && !plan(&rows, false).note());
        assert_eq!(plan(&rows, true).agents().len(), 9, "and on, it is for all nine");
    }

    #[test]
    fn an_agent_that_is_not_ready_is_never_in_the_plan() {
        let rows = vec![
            row(Agent::Claude, true, Some(true)),
            // Signed out: its mark is amber and nothing is written for it.
            row(Agent::Codex, true, Some(false)),
            // Not on this Mac.
            row(Agent::Cursor, false, None),
            // Here, and no way to say whether it is signed in: that is ready.
            row(Agent::Pi, true, None),
            row(Agent::Gemini, false, None),
        ];
        let plan = plan(&rows, true);
        assert_eq!(plan.agents(), [Agent::Claude, Agent::Pi]);
        for left_out in [Agent::Codex, Agent::Cursor, Agent::Gemini] {
            assert!(!plan.agents().contains(&left_out), "{left_out:?} is not ready");
        }
        let dots: Vec<Dot> = rows.iter().map(|row| Dot::of(row.phase())).collect();
        assert_eq!(dots, [Dot::Ready, Dot::NeedsSignIn, Dot::NotInstalled, Dot::Ready, Dot::NotInstalled]);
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
    fn a_plan_with_gemini_cli_says_it_is_watched_and_not_taught_and_claude_code_alone_says_nothing_of_the_kind() {
        let with_gemini = plan(&[row(Agent::Claude, true, Some(true)), row(Agent::Gemini, true, None)], true);
        assert_eq!(
            with_gemini.exceptions(),
            ["Gemini CLI is watched and not taught: there is no skills folder to teach in."]
        );
        let several = plan(&[row(Agent::Gemini, true, None), row(Agent::Grok, true, None), row(Agent::Dsh, true, None)], true);
        assert_eq!(
            several.exceptions(),
            ["Gemini CLI, Grok and dsh are watched and not taught: there is no skills folder to teach in."]
        );
        assert!(plan(&[row(Agent::Claude, true, Some(true))], true).exceptions().is_empty());
        // One that is not ready is not watched at all, so the line is not said of it.
        assert!(plan(&[row(Agent::Claude, true, Some(true)), row(Agent::Gemini, true, Some(false))], true).exceptions().is_empty());
    }

    #[test]
    fn omp_says_it_tells_cursio_by_itself_and_that_nothing_is_written_to_watch_it_not_that_nothing_is_written() {
        let lines = plan(&[row(Agent::Omp, true, None)], true).exceptions();
        assert_eq!(lines, ["omp tells Cursio by itself, so nothing is written to watch it."]);
        // The skill is written in its folder, so the line must not say that nothing is written for it.
        assert!(Gets::of(Agent::Omp).skill);
        let both = plan(&[row(Agent::Dsh, true, None), row(Agent::Omp, true, None)], true).exceptions();
        assert_eq!(both.len(), 2, "{both:?}");
    }

    #[test]
    fn the_table_shows_the_file_of_the_hooks_and_for_omp_the_folder_of_its_skills() {
        let mut claude = row(Agent::Claude, true, Some(true));
        claude.place = "~/.claude/settings.json".into();
        let plan = plan(&[claude, row(Agent::Omp, true, None), row(Agent::Dsh, true, None)], true);
        let places: Vec<&str> = plan.gets().iter().map(|gets| gets.place.as_str()).collect();
        assert_eq!(places, ["~/.claude/settings.json", "~/.omp/agent/skills", ""]);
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
        let found = readiness(&rows);
        assert_eq!((found.ready, found.needs_sign_in), (vec![Agent::Claude, Agent::Pi], vec![Agent::Codex]));
        assert!(readiness(&[row(Agent::Claude, false, None)]).none_found());
        assert!(!readiness(&[row(Agent::Claude, true, Some(false))]).none_found(), "one that has to sign in is found");
    }

    #[test]
    fn what_is_said_when_continue_is_over_names_what_was_done_and_what_was_not_and_where_it_is_undone() {
        use Agent::*;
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
}

//! What bringing Cursio into every agent that is here would write, and where, said before a file is touched; and the one job that writes it for the agents a person left ticked.
//!
//! The switch of the first screen, the sheet of Settings and the palette are three doors to ONE thing, and that thing is `change` of the page: the skill linked and the hooks put in (for pi
//! and OpenCode the extension that they load), each only as far as they are Cursio's. This file adds nothing to what is written. `list` reads the files as they stand and says, for each agent,
//! what is missing in it and the place it would be written at; `run` is `change` for one agent, with what the Set up of a row does besides. The files are the agent's own, so an agent is
//! brought in the same way whether it opens in a Thread or in the Terminal: what reads them is the agent.
//!
//! Taking Cursio out again is the other sheet (`leave.rs`), which removes only what Cursio put, by the same two halves of `change` (`take_out_skill`, `take_out_hooks`).

use super::*;

/// What Cursio puts into an agent, as a person says it: the three words of a row that says how far an agent is set up (`setup_of`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum What {
    /// The hooks that tell Cursio when the agent works, waits or asks.
    Status,
    /// What pi and OpenCode load in the place of hooks.
    Extension,
    /// The `cursio` skill, linked in the agent's folder of skills.
    Skill,
}

impl What {
    pub(in crate::settings_ui) fn word(self) -> &'static str {
        match self {
            What::Status => tr!("status"),
            What::Extension => tr!("extension"),
            What::Skill => tr!("skill"),
        }
    }
}

/// One thing that would be written, and the place of it as a person is told it (`~/.claude/settings.json`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Part {
    pub what: What,
    pub place: String,
}

impl Part {
    /// The line a sheet says it in: the word and, after it, the place.
    pub(in crate::settings_ui) fn line(&self) -> String {
        if self.place.is_empty() { self.what.word().to_string() } else { format!("{}: {}", self.what.word(), self.place) }
    }
}

/// An agent that is here, and what is still missing in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Missing {
    pub agent: welcome::Agent,
    /// What would be written: nothing where all that the agent can have is in already.
    pub parts: Vec<Part>,
    /// Why nothing is written to the agent: a settings file that cannot be read, or a skill of the agent's own where Cursio's would go. None where something is written or all is in.
    pub left: Option<String>,
}

impl Missing {
    /// Whether all that Cursio can put into this agent is in it (what the tests ask; the sheet asks `writes`).
    #[cfg(test)]
    pub(in crate::settings_ui) fn is_in(&self) -> bool {
        self.parts.is_empty() && self.left.is_none()
    }

    /// Whether bringing the agent in writes anything.
    pub(in crate::settings_ui) fn writes(&self) -> bool {
        !self.parts.is_empty()
    }

    /// What is missing, in a few words: `status, skill`.
    pub(in crate::settings_ui) fn words(&self) -> String {
        self.parts.iter().map(|part| part.what.word()).collect::<Vec<_>>().join(", ")
    }
}

impl Places {
    /// Where the hooks of this agent (for pi and OpenCode their extension) are written, as a person is told it. None where the card names no place.
    pub(in crate::settings_ui) fn hooks_place(&self, agent: welcome::Agent) -> Option<String> {
        let place = if self.throwaway {
            let folder = match self.kept_other(agent) {
                Some(folder) => folder.to_path_buf(),
                None => self.folders.folder(Who::try_from(VendorId::from(agent)).ok()?).to_path_buf(),
            };
            match plugins::Which::from_word(agent.spec().key) {
                Some(which) => plugins::hooked_in(which, &folder).1,
                None => crate::install::hooked_in_folder(agent.spec().key, &folder).1,
            }
        } else {
            agent.spec().hooks?.is_installed().1
        };
        (!place.is_empty()).then_some(place)
    }

    /// Where the link of the `cursio` skill is made, as a person is told it. None where the agent has no folder of skills.
    pub(in crate::settings_ui) fn skill_place(&self, agent: welcome::Agent) -> Option<String> {
        let dir = self.folders.skills_dir(skill_agent(agent)?)?;
        Some(crate::os_paths::shown(&dir.join(SKILL)))
    }
}

/// Whether the hooks of an agent that stand so, with the project's own file as it is (`beside`), are not all in the person's own settings, where Set up puts them.
fn hooks_missing(look: &Look) -> bool {
    match &look.hooks {
        // The project's own file has the hooks and the agent runs them: Cursio hears it, and nothing is left for the person's own settings (`setup_of`).
        Some(Hooks::Open) => !look.beside.is_some_and(Hearing::is_beside),
        Some(hooks) => hooks.can_set_up(),
        None => false,
    }
}

/// What is missing in each of these agents, in the order given. An agent that Cursio has nothing to give (its card has no hooks and no folder of skills) is left out; an agent that has all of
/// it already is in, with nothing missing, so that a list can say so. Nothing is written, and the files are read as the rows of the page read them.
pub(in crate::settings_ui) fn list(places: &Places, agents: &[welcome::Agent]) -> Vec<Missing> {
    agents.iter().filter_map(|agent| missing_in(places, *agent)).collect()
}

fn missing_in(places: &Places, agent: welcome::Agent) -> Option<Missing> {
    let look = places.look(agent);
    let setup = setup_of(&look);
    if setup == Setup::Nothing {
        return None;
    }
    // Settings that cannot be read are not written over: the Set up of a row fails on them and takes back what it wrote, so nothing is promised for such an agent.
    if let Some(Hooks::Trouble(why)) = &look.hooks {
        return Some(Missing { agent, parts: Vec::new(), left: Some(why.clone()) });
    }
    let mut parts = Vec::new();
    if hooks_missing(&look) {
        parts.push(hooks_part(places, agent));
    }
    if look.skill == Some(Has::Not) {
        parts.push(skill_part(places, agent));
    }
    // A skill of the agent's own where Cursio's link would go is left as it is, which is no failure: the hooks go in all the same.
    let left = match setup {
        Setup::Left(why) if parts.is_empty() => Some(why),
        _ => None,
    };
    Some(Missing { agent, parts, left })
}

/// The hooks of an agent (for pi and OpenCode their extension) and the place that they are written at, as a sheet says them.
pub(in crate::settings_ui) fn hooks_part(places: &Places, agent: welcome::Agent) -> Part {
    let what = if crate::agents_health::is_extension(agent.spec()) { What::Extension } else { What::Status };
    Part { what, place: places.hooks_place(agent).unwrap_or_default() }
}

/// The link of the `cursio` skill in an agent's folder of skills, as a sheet says it.
pub(in crate::settings_ui) fn skill_part(places: &Places, agent: welcome::Agent) -> Part {
    Part { what: What::Skill, place: places.skill_place(agent).unwrap_or_default() }
}

/// Whether bringing this agent in turns the note at the start of a session on, which is what the Set up of a row does for an agent whose skill can carry it.
pub(in crate::settings_ui) fn gives_the_note(agent: welcome::Agent) -> bool {
    skill_agent(agent).is_some_and(Who::can_take_hint)
}

/// What the Set up of a row does for one agent, and so what the first screen's Continue does for it: `change`, and then the skill that was put in is made to say what the person's switch
/// for naming tabs says (`name_tabs`). What went wrong, a line each; nothing where all went well.
pub(in crate::settings_ui) fn run(places: &Places, agent: welcome::Agent, name_tabs: bool) -> Vec<String> {
    let trouble = change(places, agent, false);
    if name_tabs {
        let _ = places.library.follow_name_tabs(true);
    }
    trouble
}

/// How an agent that the job went to stands after it: it has what Cursio gives it, or `why` it does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Verdict {
    pub agent: welcome::Agent,
    pub why: Option<String>,
}

/// How each agent that the job went to stands after it, read again (`after` is `list` of the same agents): in where nothing is missing now, whatever was said; otherwise the cause that `run`
/// gave (`said`, the lines of each agent, the first being the cause), and where none was given, what is still missing.
pub(in crate::settings_ui) fn verdicts(chosen: &[welcome::Agent], after: &[Missing], said: &[(welcome::Agent, Vec<String>)]) -> Vec<Verdict> {
    chosen
        .iter()
        .map(|agent| {
            let still = after.iter().find(|missing| missing.agent == *agent && missing.writes());
            let cause = said.iter().find(|(who, _)| who == agent).and_then(|(_, lines)| lines.first().cloned());
            let why = still.map(|missing| cause.unwrap_or_else(|| tr_f!("it still lacks {what}", what = missing.words())));
            Verdict { agent: *agent, why }
        })
        .collect()
}

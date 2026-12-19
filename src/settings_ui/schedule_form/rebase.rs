//! A form that was opened on an Automation which someone else changed after (a hand on the file, another window, an agent's card that was said yes to) must neither write over what the person never saw
//! nor lose what the person typed. The first Save that finds it so brings the form up to date and tells what the other change did; the next Save writes. This is the pure part of that: what the form
//! holds once the other change is in it. A thing that only the other change touched is as that change left it (a new agent stays the agent that the person is shown), and a thing that the person
//! touched stays theirs, whatever the other change did to it: it shows as a line of what changes against what the entry says now, for the person to see and keep or put back. Nothing here reads
//! or writes a file.

use super::*;

/// One thing of an Automation that the form says and that a change can touch on its own. The name is not one: an entry is found by it, so a change that gave it another name left nothing to find.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    When,
    Project,
    /// Whether it starts an agent or runs a command.
    Starts,
    /// The program that starts the agent: the chip that is lit and the start line, which together say who is asked.
    Agent,
    Prompt,
    Command,
    Check,
    About,
    Overlap,
}

impl Unit {
    const ALL: [Unit; 9] = [Unit::When, Unit::Project, Unit::Starts, Unit::Agent, Unit::Prompt, Unit::Command, Unit::Check, Unit::About, Unit::Overlap];

    /// What the draft says of this one thing, as the text that two drafts are told apart by: what a Save would write of it, so that a space at an end is no change.
    fn says(self, draft: &Draft) -> String {
        match self {
            Unit::When => draft.when.trim().to_string(),
            Unit::Project => draft.project.trim().to_string(),
            Unit::Starts => draft.starts.word().to_string(),
            Unit::Agent => draft.agent_line().trim().to_string(),
            Unit::Prompt => draft.prompt.trim().to_string(),
            Unit::Command => draft.command.trim().to_string(),
            Unit::Check => draft.only_if.trim().to_string(),
            Unit::About => draft.about.trim().to_string(),
            Unit::Overlap => draft.queue.to_string(),
        }
    }

    /// `into` says of this one thing what `from` says: the chip and the start line go together, as they are what says who is asked.
    fn take(self, from: &Draft, into: &mut Draft) {
        match self {
            Unit::When => into.when = from.when.clone(),
            Unit::Project => into.project = from.project.clone(),
            Unit::Starts => into.starts = from.starts.clone(),
            Unit::Agent => {
                into.agent = from.agent.clone();
                into.agent_pick = from.agent_pick.clone();
            }
            Unit::Prompt => into.prompt = from.prompt.clone(),
            Unit::Command => into.command = from.command.clone(),
            Unit::Check => into.only_if = from.only_if.clone(),
            Unit::About => into.about = from.about.clone(),
            Unit::Overlap => into.queue = from.queue,
        }
    }
}

/// What a form comes to when the entry that it was opened on has changed since.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Rebased {
    /// What the form says now: the person's words, and what the other change did to each thing that the person left alone.
    pub(super) draft: Draft,
    /// What the other change did, a line for each thing, as the lines of what changes say it (`Agent: claude → codex`).
    pub(super) lines: Vec<String>,
}

/// The form was opened on `was`, and `now` is the entry as it stands. `opened` is what the form said when it opened and `mine` what it says now. None where the other change did nothing that the form says
/// or writes (what it left to the file, a switch or a zone, is not the form's to ask about: Save writes none of it).
pub(super) fn rebase(was: &ScheduleConfig, opened: &Draft, mine: &Draft, now: &ScheduleConfig) -> Option<Rebased> {
    let (then, theirs) = (Draft::of(was), Draft::of(now));
    let lines = preview::changes_of(was, &theirs.fields());
    if lines.is_empty() {
        return None;
    }
    let mut draft = mine.clone();
    for unit in Unit::ALL {
        // A thing that the other change touched and the person did not is as the other change left it. One that both touched stays the person's (the same word, or another that they chose).
        if unit.says(&theirs) != unit.says(&then) && unit.says(mine) == unit.says(opened) {
            unit.take(&theirs, &mut draft);
        }
    }
    Some(Rebased { draft, lines })
}

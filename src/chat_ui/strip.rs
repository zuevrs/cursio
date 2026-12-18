//! What a Thread says of what it was given and of where it runs, and where each of it is drawn: the strip under the card is what is left when the rest has a place of its own.
//!
//! `strip_items` is the rule: a Thread that is on this computer, at the default tools level, with nothing allowed for the session and nothing off has nothing to say, so it has no item (`None`,
//! 0 pt under the field). A thread on another computer names that computer and how the link stands (`Up`, `Reconnecting…`, `Disconnected`); a local thread whose link is down says so on the
//! pane's veil and state chip (`pane_view.rs`), never a second time here. The branch is in the pane header already and never in the strip.
//!
//! `stands` is where an item is drawn (his A1109: what the Thread was given stood in a second row under the card, so the foot of a Thread was one line high and two once the agent was given
//! its first tool; and since his A1395 the line under the card is gone). What the Thread was given (what was allowed for the session, the words of what it has off) is a chip of the card's bar, and
//! a row of the overflow's list where the bar has no room for it; the Cursio tools are rows of the list of the `+` (`tools_list::plus_rows`), for a chip of them made the card two rows high where its
//! field had one line of words. A computer whose link is up is named by the pane's head, so it has no chip of its own. The strip under the card is left for a computer whose link is not up, which
//! the head cannot say, and for the line of the subscription (`limits_strip`).
//!
//! The lines OVER the field (the plan that is pinned there while the agent is at it, the offer to commit what it changed) are decided here
//! too, by `strip_wants`: each stands in for a card of the conversation, and is there only while that card cannot be seen.
//!
//! The strip over the field is one card with the goal first, when the agent has one (`GoalWords`), and the plan under it, when there is one
//! at work. The list of to-dos is drawn once (`todos_at`): where it is the plan's steps said again, the plan says it; where it says more
//! (phases, blockers), the tray at the top of the thread does, and while it is up the plan's chip is not drawn (the tray says how far the work has come); a list that an older
//! turn told is not said beside the plan of the turn that goes on.

use crate::acp::plan::{Phase, TodoStatus};
use crate::chat::{Goal, QuietKey, Step, StepStatus};

/// How the link to the session stands, read from the terminal (`lost`, `reconnecting`) and the chat log (`over`, `working`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LinkState {
    Up,
    Working,
    Reconnecting,
    Lost,
    Ended,
}

impl LinkState {
    pub(super) fn from_flags(lost: bool, reconnecting: bool, over: bool, working: bool) -> Self {
        if lost {
            Self::Lost
        } else if reconnecting {
            Self::Reconnecting
        } else if over {
            Self::Ended
        } else if working {
            Self::Working
        } else {
            Self::Up
        }
    }
}

/// The facts that decide what the Thread has to say under the message field (`strip_items`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StripFacts {
    pub(super) local: bool,
    pub(super) machine: Option<String>,
    pub(super) link: LinkState,
    pub(super) tools: Option<String>,
    pub(super) allowed: usize,
    pub(super) plain_tools: Option<String>,
    /// How many servers the agent has called a tool of in this Thread, Cursio's own among them (`tools_list::note_calls`): the tools of a Thread that has used some are worth a chip.
    pub(super) servers_called: usize,
    /// What the thread has off and says in a word (`chat::Event::Quiet`), in the order of the keys.
    pub(super) quiet: Vec<QuietKey>,
}

/// One thing that the Thread has to say under the message field, in left-to-right order (`stands` says where it is drawn).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum StripItem {
    Computer { name: String, link: LinkState },
    Tools,
    Allowing(usize),
    /// A word of what the thread has off (`No tools`), after the chips of what it has: the last place of the items. The word of undo is not one of them: it is
    /// said nowhere in the footer (fix227; it was a chip of the row over the field from b770 to then).
    Quiet(QuietKey),
    /// What started a Thread that an Automation's run made, in one muted line (`started_by_words`); the first item of the strip when there is one.
    StartedBy(String),
}

/// The one muted line that says what started a Thread that nobody began by typing in it: the trigger of the Automation whose run made it (`runs::Run::why`). A Thread that a
/// person began, and one that a run the person started by hand made, says nothing: it was theirs. Only the kind of trigger is told, never what was in the files or what a person on
/// GitHub wrote. A trigger that is not known says nothing rather than its raw word.
pub(super) fn started_by_words(why: &str) -> Option<String> {
    use crate::gitops::PrEvent;
    use crate::scheduler::github::pull_request_of;
    if let Some((event, number)) = pull_request_of(why) {
        return Some(match event {
            PrEvent::Opened => tr_f!("Started by pull request #{number} being opened", number = number),
            PrEvent::ReviewRequested => tr_f!("Started by a review being asked on pull request #{number}", number = number),
            PrEvent::ChecksFailed => tr_f!("Started by the checks of pull request #{number} failing", number = number),
        });
    }
    match why {
        "schedule" | "catch-up" => Some(tr!("Started on its time").to_string()),
        "file_changed" => Some(tr!("Started by a change in the files").to_string()),
        "agent_done" => Some(tr!("Started by an agent that finished").to_string()),
        "agent_failed" => Some(tr!("Started by an agent that failed").to_string()),
        _ => None,
    }
}

/// The strip's item for what the window says started the Thread (`started_by_words`): none where it says nothing.
pub(super) fn started_item(why: Option<&str>) -> Option<StripItem> {
    why.and_then(started_by_words).map(StripItem::StartedBy)
}

pub(super) fn computer_item_words(machine: Option<&str>, link: LinkState) -> String {
    let base = super::cursor::computer_words(machine);
    match link {
        LinkState::Reconnecting => tr_f!("{base} \u{b7} Reconnecting\u{2026}", base = base),
        LinkState::Lost => tr_f!("{base} \u{b7} Disconnected", base = base),
        LinkState::Up | LinkState::Working | LinkState::Ended => base,
    }
}

/// The words of a computer's chip taken apart: `box · Disconnected` is the name `box` and the state `Disconnected` (`computer_item_words` puts them together). A narrow strip cuts the
/// name and never the state, which is what the chip is there to say; where the link is not down there is no state and all of the words are the name. The LAST separator splits, so a
/// name that has one in it stays whole.
pub(super) fn computer_words_apart(words: &str, link: LinkState) -> (&str, Option<&str>) {
    if !matches!(link, LinkState::Reconnecting | LinkState::Lost) {
        return (words, None);
    }
    match words.rsplit_once(" \u{b7} ") {
        Some((name, state)) if !name.is_empty() && !state.trim().is_empty() => (name, Some(state)),
        _ => (words, None),
    }
}

fn norm_tools(tools: Option<&str>) -> Option<&str> {
    tools.map(str::trim).filter(|level| !level.is_empty() && !level.eq_ignore_ascii_case("none"))
}

/// Whether the tools of a Thread are worth saying: they are not the plain ones of the Tools page (tools are off while the default is on, or the other way round, or at a level other than the
/// Tools page's), or the agent has called the tools of a server (`servers_called`).
pub(super) fn tools_to_say(tools: Option<&str>, plain_tools: Option<&str>, servers_called: usize) -> bool {
    norm_tools(tools) != norm_tools(plain_tools) || servers_called > 0
}

/// The pure rule for what the Thread has to say under the message field: nothing on this Mac when nothing optional is active.
/// A `Tools` item is there only when the thread's tools are worth saying (`tools_to_say`); it stands in the list of the `+`.
pub(super) fn strip_items(facts: &StripFacts) -> Vec<StripItem> {
    let mut items = Vec::new();
    if !facts.local {
        let name = computer_item_words(facts.machine.as_deref(), facts.link);
        items.push(StripItem::Computer { name, link: facts.link });
    }
    if tools_to_say(facts.tools.as_deref(), facts.plain_tools.as_deref(), facts.servers_called) {
        items.push(StripItem::Tools);
    }
    if facts.allowed > 0 {
        items.push(StripItem::Allowing(facts.allowed));
    }
    // `Undo off` is said nowhere in the footer (fix227, the owner's A612: it was the last chip of the row over the field from b770, and a bare word under the field before that), so
    // the strip leaves its key out although the Thread still holds it: a Thread with no way back has no `Undo All`, and the reason is said where a person asks for it.
    items.extend(facts.quiet.iter().copied().filter(|key| *key != QuietKey::Undo).map(StripItem::Quiet));
    items
}

/// Where an item of the strip rule is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stands {
    /// A chip of the card's bar (`slots::Slot::Given`), and a row of the overflow's list where the bar has no room for it. The number is its place among the chips of what the Thread was
    /// given, which is the order of `strip_items`.
    FootRow(usize),
    /// The strip of its own under the card.
    Strip,
    /// Nowhere: the head says it already.
    Nowhere,
    /// Rows of the list that the `+` opens (`tools_list::plus_rows`): a thing that a person looks for there, and that no chip of the card's bar says, for a chip of it made the card two rows high.
    Plus,
}

/// Where `item` is drawn (his A1109: what the Thread was given stood in a second row under the card, and the Thread was one line higher under its field once the first of it came). What the
/// Thread was given is a chip of the card's bar. A computer whose link is up is named by the pane's head, so it has no chip of its own; the strip under the card is left to a computer whose link
/// is not up, which the head cannot say.
pub(super) fn stands(item: &StripItem) -> Stands {
    match item {
        StripItem::Tools => Stands::Plus,
        StripItem::Allowing(_) => Stands::FootRow(1),
        StripItem::Quiet(QuietKey::Tools) => Stands::FootRow(2),
        StripItem::Quiet(QuietKey::ToolsHttp) => Stands::FootRow(3),
        // The word of undo is never an item (`strip_items`): it is said nowhere in the footer.
        StripItem::Quiet(QuietKey::Undo) => Stands::Nowhere,
        StripItem::Computer { link: LinkState::Reconnecting | LinkState::Lost, .. } => Stands::Strip,
        StripItem::Computer { .. } => Stands::Nowhere,
        // The row has no word for where a Thread came from, so it has the strip's line, quietly (`started_by_words`).
        StripItem::StartedBy(_) => Stands::Strip,
    }
}

/// What the line over the field says on top of what the conversation already shows. The plan and the changes of a turn are cards in
/// the conversation; the line over the field stands in for the card only while the card cannot be seen, so that each is on screen once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wants {
    /// `Plan 2/6 · the step`, over the field.
    pub(super) plan: bool,
    /// `Create branch and commit`, over the field: the one thing to do with the changes that the card does not have.
    pub(super) commit: bool,
}

/// The pure rule for the line over the field. `card_in_view` is whether the card that it would stand in for is on screen: the card of the
/// plan while the agent is at it, the card of the changes when it has ended (the two are never wanted together, the plan is pinned only
/// while the turn runs and the commit is offered only after it). `plan` is whether a plan is at work and `changes` whether there are
/// changes that nothing was asked to commit. A card that is on screen says the numbers and the steps itself.
pub(super) fn strip_wants(card_in_view: bool, plan: bool, changes: bool) -> Wants {
    Wants { plan: plan && !card_in_view, commit: changes && !card_in_view }
}

// ---- the to-dos, drawn once ---------------------------------------------------------------------------------------------

/// Where the agent's list of to-dos is drawn, so that it is drawn once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TodosAt {
    /// The agent keeps no list, or a plan is at work in this turn and the list is an older turn's: the plan is what is said.
    Nowhere,
    /// The plan has the same list (its card in the thread, and the strip over the field while the card is away), and nothing more is drawn.
    Plan,
    /// Nothing else says it: the tray at the top of the thread does.
    Drawer,
}

/// Whether two texts are one: the same words, or one of them cut short with an ellipsis (a step is cut where a to-do is not).
fn same_words(step: &str, todo: &str) -> bool {
    let (step, todo) = (step.trim(), todo.trim());
    let (short, long) = if step.chars().count() <= todo.chars().count() { (step, todo) } else { (todo, step) };
    short == long || short.strip_suffix('\u{2026}').is_some_and(|start| !start.is_empty() && long.starts_with(start))
}

/// Whether the list of to-dos is the plan's steps said again: the same steps in the same order, each done, at work or still to take as the
/// plan has it, in one phase that has no name of its own (agents that keep a flat list give it none, or `Todos`). A list that has a phase's
/// name, a second phase, a blocker, a note, a detail, a blocked task or an abandoned one says more than the steps can.
pub(super) fn same_list(steps: &[Step], phases: &[Phase]) -> bool {
    let named = |phase: &Phase| !phase.name.trim().is_empty() && !phase.name.trim().eq_ignore_ascii_case("todos");
    if phases.len() > 1 || phases.first().is_some_and(named) {
        return false;
    }
    let todos: Vec<_> = phases.iter().flat_map(|phase| &phase.tasks).collect();
    todos.len() == steps.len()
        && todos.iter().zip(steps).all(|(todo, step)| {
            let plain = todo.blocker.is_none() && todo.notes.is_empty() && todo.details.as_deref().is_none_or(|details| details.trim().is_empty());
            let status = match todo.status {
                TodoStatus::Completed => Some(StepStatus::Done),
                TodoStatus::InProgress => Some(StepStatus::Doing),
                TodoStatus::Pending => Some(StepStatus::Pending),
                // Blocked and abandoned are marks that a step has no way to show.
                TodoStatus::Blocked | TodoStatus::Abandoned => None,
            };
            plain && status == Some(step.status) && same_words(&step.what, &todo.content)
        })
}

/// Where the list of to-dos is drawn. `steps` are the steps of the latest plan of the thread, when it has one; `live` is whether the list was told in the turn that goes on;
/// `plan_at_work` is whether a plan is pinned over the field (`chat_tools::strip`: the agent is at it and has steps to take), whether or not its card is on screen: the decision
/// does not move as the thread is scrolled. A list that an older turn told is not drawn while a plan is at work, for the plan is the list that is being worked, and two lists with
/// two counts, which are not the same work, were what was said twice.
pub(super) fn todos_at(steps: Option<&[Step]>, phases: &[Phase], live: bool, plan_at_work: bool) -> TodosAt {
    if phases.is_empty() {
        TodosAt::Nowhere
    } else if steps.is_some_and(|steps| same_list(steps, phases)) {
        TodosAt::Plan
    } else if plan_at_work && !live {
        TodosAt::Nowhere
    } else {
        TodosAt::Drawer
    }
}

// ---- the goal, the first line of the strip ----------------------------------------------------------------------------------

/// How the goal is toned: the words and the glyph of its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GoalTone {
    /// At work: as quiet as the rest of the strip.
    Active,
    /// Put aside by the person: the colour of what waits (`theme.waiting`), no accent of its own.
    Paused,
    /// Over: the colour of what is done.
    Done,
}

/// What a goal can be asked to do from its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GoalWay {
    Pause,
    Resume,
    /// Take the goal away: also what a goal that is done is given, so that its line does not stay for ever.
    Clear,
}

/// What the line of the goal says and offers, from the goal the agent told of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct GoalWords {
    /// `Goal · active`.
    pub(super) head: String,
    pub(super) objective: String,
    /// What was spent of what was given, when the agent says (`12.4k / 50k · 1m 20s`).
    pub(super) budget: Option<String>,
    pub(super) tone: GoalTone,
    /// The buttons, in the order they stand.
    pub(super) ways: Vec<GoalWay>,
    /// Whether the goal can be written again from its line (`Edit`, which stands before the buttons): only a goal that the agent keeps as a turn of its own can; one that it keeps as the state of its
    /// session has no way to be made again from here.
    pub(super) editable: bool,
}

/// The state of a goal in one word of its own: what the agent said, `done` for a goal that came to its end, `active` where it said nothing.
fn goal_state(goal: &Goal) -> String {
    let said = goal.status.trim().to_ascii_lowercase();
    match said.as_str() {
        "" => tr!("active").to_string(),
        "completed" | "complete" | "done" => tr!("done").to_string(),
        _ => said,
    }
}

impl GoalWay {
    /// The action of `_session/goal` that the way stands for: what an agent that keeps its goal as the state of its session lists, and what a button needs it to list.
    fn action(self) -> &'static str {
        match self {
            GoalWay::Pause => "pause",
            GoalWay::Resume => "resume",
            GoalWay::Clear => "clear",
        }
    }
}

impl GoalWords {
    /// A goal that is at work can be paused, one that is paused resumed, and any can be cleared; one that omp stopped because its budget is spent waits as a paused one does. A goal that an agent keeps as the state of its session (AIR) has a button
    /// only for an action that the agent listed: Claude Code lists `set` and `clear` and so has the one, `Clear`, and Codex lists all four. One that is blocked or has hit
    /// its limit is not at work and is not to be paused: it waits, in the colour of what waits, with the way to take it away.
    pub(super) fn of(goal: &Goal) -> GoalWords {
        let stuck = goal.is_session_state() && matches!(goal.status.trim().to_ascii_lowercase().as_str(), "blocked" | "limited");
        let (tone, mut ways) = if goal.is_paused() || goal.is_budget_limited() {
            (GoalTone::Paused, vec![GoalWay::Resume])
        } else if goal.is_done() {
            (GoalTone::Done, Vec::new())
        } else if stuck {
            (GoalTone::Paused, Vec::new())
        } else {
            (GoalTone::Active, vec![GoalWay::Pause])
        };
        ways.push(GoalWay::Clear);
        ways.retain(|way| goal.takes(way.action()));
        // One line: an objective that the agent wrote over several lines is read as one.
        let objective = goal.objective.split_whitespace().collect::<Vec<_>>().join(" ");
        GoalWords { head: tr_f!("Goal \u{b7} {}", goal_state(goal)), objective, budget: goal.budget_words(), tone, ways, editable: !goal.is_session_state() }
    }
}

// ---- steering a subagent ----------------------------------------------------------------------------------------------------

/// What a click on `Steer` of a subagent's row does with the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Steering {
    /// The person has not said what yet: the field is given the start of it (`Steer explore#a-1: `) with the caret after it, and nothing is
    /// sent, not to the subagent and not to the agent.
    Ask(String),
    /// What the person wrote, to be sent to the subagent as it is, without the start that a click put in the field.
    Send(String),
}

/// What `Steer` of the subagent `id` (of the kind `agent`) does with `draft`, the words in the field. The start that an earlier click put
/// there (`Steer NAME#ID:`, for this subagent or for another) is ours and is not part of what the person says.
pub(super) fn steering(draft: &str, agent: &str, id: &str) -> Steering {
    let draft = draft.trim();
    let said = draft
        .strip_prefix("Steer ")
        .and_then(|rest| {
            let (handle, words) = rest.split_once(':')?;
            (handle.contains('#') && !handle.contains(char::is_whitespace)).then_some(words.trim())
        })
        .unwrap_or(draft);
    if said.is_empty() { Steering::Ask(format!("Steer {agent}#{id}: ")) } else { Steering::Send(said.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::plan::Todo;

    fn step(what: &str, status: StepStatus) -> Step {
        Step { what: what.into(), status }
    }

    fn todo(content: &str, status: TodoStatus) -> Todo {
        Todo { content: content.into(), status, blocker: None, notes: Vec::new(), details: None }
    }

    fn phase(name: &str, tasks: Vec<Todo>) -> Phase {
        Phase { name: name.into(), tasks }
    }

    fn local_facts() -> StripFacts {
        StripFacts {
            local: true,
            machine: None,
            link: LinkState::Up,
            tools: None,
            allowed: 0,
            plain_tools: None,
            servers_called: 0,
            quiet: Vec::new(),
        }
    }

    #[test]
    fn local_chat_with_no_tools_and_nothing_allowed_is_empty() {
        assert_eq!(strip_items(&local_facts()), Vec::new());
        // Even if a machine name was left on a local pane or the link is reconnecting/lost, a local chat shows no Computer chip.
        for link in [LinkState::Up, LinkState::Working, LinkState::Reconnecting, LinkState::Lost, LinkState::Ended] {
            let facts = StripFacts {
                local: true,
                machine: Some("workstation".into()),
                link,
                ..local_facts()
            };
            assert_eq!(strip_items(&facts), Vec::new(), "local chat at {link:?} has no Computer item");
        }
    }

    #[test]
    fn remote_chat_shows_computer_and_reconnecting_and_lost_change_its_words() {
        let up = StripFacts {
            local: false,
            machine: Some("build-box".into()),
            link: LinkState::Up,
            ..local_facts()
        };
        assert_eq!(
            strip_items(&up),
            vec![StripItem::Computer {
                name: "build-box".into(),
                link: LinkState::Up,
            }]
        );

        let working = StripFacts {
            link: LinkState::Working,
            ..up.clone()
        };
        assert_eq!(
            strip_items(&working),
            vec![StripItem::Computer {
                name: "build-box".into(),
                link: LinkState::Working,
            }]
        );

        let reconnecting = StripFacts {
            link: LinkState::Reconnecting,
            ..up.clone()
        };
        assert_eq!(
            strip_items(&reconnecting),
            vec![StripItem::Computer {
                name: "build-box \u{b7} Reconnecting\u{2026}".into(),
                link: LinkState::Reconnecting,
            }]
        );

        let lost = StripFacts {
            link: LinkState::Lost,
            ..up.clone()
        };
        assert_eq!(
            strip_items(&lost),
            vec![StripItem::Computer {
                name: "build-box \u{b7} Disconnected".into(),
                link: LinkState::Lost,
            }]
        );

        let unnamed = StripFacts {
            local: false,
            machine: None,
            link: LinkState::Reconnecting,
            ..local_facts()
        };
        assert_eq!(
            strip_items(&unnamed),
            vec![StripItem::Computer {
                name: "Remote \u{b7} Reconnecting\u{2026}".into(),
                link: LinkState::Reconnecting,
            }]
        );
    }

    #[test]
    fn a_chip_with_the_link_down_says_the_name_apart_from_the_state_so_that_a_narrow_strip_cuts_the_name_and_never_the_state() {
        for (link, state) in [(LinkState::Reconnecting, "Reconnecting\u{2026}"), (LinkState::Lost, "Disconnected")] {
            for (machine, name) in [(Some("box"), "box"), (Some("build-box"), "build-box"), (Some("a \u{b7} b"), "a \u{b7} b"), (None, "Remote")] {
                let words = computer_item_words(machine, link);
                assert_eq!(computer_words_apart(&words, link), (name, Some(state)), "{words:?} at {link:?}");
            }
        }
        // Where the link is not down there is no state: all of the words are the name, whatever is in them.
        for link in [LinkState::Up, LinkState::Working, LinkState::Ended] {
            assert_eq!(computer_words_apart("a \u{b7} b", link), ("a \u{b7} b", None), "{link:?}");
        }
        // Words that have no name or no state before and after the separator are all name too.
        assert_eq!(computer_words_apart("box", LinkState::Lost), ("box", None));
        assert_eq!(computer_words_apart(" \u{b7} Lost", LinkState::Lost), (" \u{b7} Lost", None));
        assert_eq!(computer_words_apart("box \u{b7}  ", LinkState::Lost), ("box \u{b7}  ", None));
    }

    #[test]
    fn what_the_thread_was_given_stands_in_the_foot_row_in_the_order_of_the_rule_and_a_computer_is_in_the_strip_only_while_its_link_is_not_up() {
        let facts = StripFacts {
            local: false,
            machine: Some("build-box".into()),
            link: LinkState::Lost,
            servers_called: 1,
            allowed: 2,
            quiet: vec![QuietKey::Undo, QuietKey::Tools, QuietKey::ToolsHttp],
            ..local_facts()
        };
        let places: Vec<Stands> = strip_items(&facts).iter().map(stands).collect();
        // Mended to the new fact: the Cursio tools are rows of the `+` list now, so the chips of the row begin at the second place; a chip of the tools made a card of one line of words two rows high.
        assert_eq!(
            places,
            vec![Stands::Strip, Stands::Plus, Stands::FootRow(1), Stands::FootRow(2), Stands::FootRow(3)],
            "the computer whose link is gone has the strip, the tools are in the `+` list, and what else the Thread was given each a place of the row after the one before"
        );
        for link in [LinkState::Reconnecting, LinkState::Lost] {
            assert_eq!(stands(&StripItem::Computer { name: "build-box".into(), link }), Stands::Strip, "{link:?}: the row has no word for a link that is down");
        }
        for link in [LinkState::Up, LinkState::Working, LinkState::Ended] {
            assert_eq!(stands(&StripItem::Computer { name: "build-box".into(), link }), Stands::Nowhere, "{link:?}: the chain and the chip of the place name the computer");
        }
    }

    #[test]
    fn tools_item_only_when_level_is_not_none() {
        assert_eq!(strip_items(&local_facts()), Vec::new());
        assert_eq!(
            strip_items(&StripFacts {
                tools: Some("none".into()),
                ..local_facts()
            }),
            Vec::new()
        );
        assert_eq!(
            strip_items(&StripFacts {
                tools: Some(String::new()),
                ..local_facts()
            }),
            Vec::new()
        );
        for level in ["Read: panes, status.", "Panes: send, answer.", "All: panes, screen, git."] {
            assert_eq!(
                strip_items(&StripFacts {
                    tools: Some(level.into()),
                    ..local_facts()
                }),
                vec![StripItem::Tools]
            );
        }
        // A plain local thread at the default tools level has no Tools chip unless its agent has called the tools of a server,
        // or its tools were turned off or set to a level other than the Tools page's.
        let plain = Some("panes, browser, project, plugins".to_string());
        assert_eq!(
            strip_items(&StripFacts {
                tools: plain.clone(),
                plain_tools: plain.clone(),
                ..local_facts()
            }),
            Vec::new()
        );
        assert_eq!(
            strip_items(&StripFacts {
                tools: None,
                plain_tools: plain.clone(),
                ..local_facts()
            }),
            vec![StripItem::Tools],
            "tools off while default is on shows Tools chip"
        );
        assert_eq!(
            strip_items(&StripFacts {
                tools: Some("panes, browser, project, plugins (read only)".into()),
                plain_tools: plain.clone(),
                ..local_facts()
            }),
            vec![StripItem::Tools],
            "non-default tools level shows Tools chip"
        );
        assert_eq!(
            strip_items(&StripFacts {
                tools: plain.clone(),
                plain_tools: plain,
                servers_called: 1,
                ..local_facts()
            }),
            vec![StripItem::Tools],
            "a thread whose agent has called the tools of a server shows Tools chip"
        );
    }

    #[test]
    fn allowing_item_only_when_allowed_is_positive() {
        assert_eq!(
            strip_items(&StripFacts {
                allowed: 0,
                ..local_facts()
            }),
            Vec::new()
        );
        assert_eq!(
            strip_items(&StripFacts {
                allowed: 3,
                ..local_facts()
            }),
            vec![StripItem::Allowing(3)]
        );
    }

    #[test]
    fn strip_orders_computer_tools_and_allowing_with_no_branch_item_for_any_input() {
        let all = StripFacts {
            local: false,
            machine: Some("prod".into()),
            link: LinkState::Up,
            tools: Some("All".into()),
            allowed: 2,
            plain_tools: None,
            servers_called: 0,
            quiet: Vec::new(),
        };
        let items = strip_items(&all);
        assert_eq!(
            items,
            vec![
                StripItem::Computer {
                    name: "prod".into(),
                    link: LinkState::Up,
                },
                StripItem::Tools,
                StripItem::Allowing(2),
            ]
        );
    }

    #[test]
    fn link_state_prioritises_lost_then_reconnecting_then_ended_then_working() {
        assert_eq!(LinkState::from_flags(true, true, true, true), LinkState::Lost);
        assert_eq!(LinkState::from_flags(false, true, true, true), LinkState::Reconnecting);
        assert_eq!(LinkState::from_flags(false, false, true, true), LinkState::Ended);
        assert_eq!(LinkState::from_flags(false, false, false, true), LinkState::Working);
        assert_eq!(LinkState::from_flags(false, false, false, false), LinkState::Up);
    }

    #[test]
    fn the_line_over_the_field_stands_in_for_a_card_only_while_the_card_is_out_of_sight() {
        // (card in view, a plan at work, changes to commit) -> (the plan over the field, the commit over the field)
        let table = [
            (false, false, false, false, false),
            // The card of the plan is on screen: it says the steps, so the line over the field does not.
            (true, true, false, false, false),
            // It is scrolled out of sight: the line says how far the plan has come.
            (false, true, false, true, false),
            // The card of the changes is on screen: it has the files, the numbers and Review, Undo All and Keep All.
            (true, false, true, false, false),
            // It is out of sight: the one thing the card has not, the commit, is over the field.
            (false, false, true, false, true),
            // With nothing to say, a card out of sight makes nothing appear, and one in sight keeps it so.
            (true, false, false, false, false),
        ];
        for (card_in_view, plan, changes, wants_plan, wants_commit) in table {
            assert_eq!(
                strip_wants(card_in_view, plan, changes),
                Wants { plan: wants_plan, commit: wants_commit },
                "card in view {card_in_view}, plan at work {plan}, changes to commit {changes}"
            );
        }
    }
    #[test]
    fn a_list_of_to_dos_is_drawn_once_by_the_plan_where_it_is_the_steps_said_again_and_where_it_says_more_by_the_tray_or_by_nothing_while_the_plan_of_a_newer_turn_is_at_work() {
        use StepStatus::{Doing, Done, Pending};
        let steps = vec![step("Look at the code", Done), step("Change it", Doing), step("Run the tests", Pending)];
        let flat = |name: &str| {
            vec![phase(
                name,
                vec![todo("Look at the code", TodoStatus::Completed), todo("Change it", TodoStatus::InProgress), todo("Run the tests", TodoStatus::Pending)],
            )]
        };
        let with = |edit: &dyn Fn(&mut Vec<Phase>)| {
            let mut list = flat("");
            edit(&mut list);
            list
        };
        // (what the list is, the plan at work or not) -> where it is drawn, for a list that was told in the turn that goes on
        let table: Vec<(&str, Vec<Phase>, TodosAt, TodosAt)> = vec![
            // The agent keeps no list: there is nothing to draw, whatever the plan does.
            ("no list", Vec::new(), TodosAt::Nowhere, TodosAt::Nowhere),
            // Claude, Codex, Cursor and Pi keep a flat list that is the plan's steps: the plan has it and nothing is drawn twice.
            ("flat, no name", flat(""), TodosAt::Plan, TodosAt::Plan),
            ("flat, named Todos", flat("Todos"), TodosAt::Plan, TodosAt::Plan),
            // omp names its phases: that is what the plan has no place for.
            ("one phase with a name", flat("Phase 1: Setup"), TodosAt::Drawer, TodosAt::Drawer),
            (
                "two phases",
                vec![
                    phase("Setup", vec![todo("Look at the code", TodoStatus::Completed), todo("Change it", TodoStatus::InProgress)]),
                    phase("Check", vec![todo("Run the tests", TodoStatus::Pending)]),
                ],
                TodosAt::Drawer,
                TodosAt::Drawer,
            ),
            // Marks and words that a step cannot carry.
            ("a blocked task", with(&|list| list[0].tasks[2].status = TodoStatus::Blocked), TodosAt::Drawer, TodosAt::Drawer),
            ("an abandoned task", with(&|list| list[0].tasks[2].status = TodoStatus::Abandoned), TodosAt::Drawer, TodosAt::Drawer),
            ("a blocker", with(&|list| list[0].tasks[2].blocker = Some("the build".into())), TodosAt::Drawer, TodosAt::Drawer),
            ("a note", with(&|list| list[0].tasks[1].notes.push("tried tabs".into())), TodosAt::Drawer, TodosAt::Drawer),
            ("a detail", with(&|list| list[0].tasks[1].details = Some("in the parser".into())), TodosAt::Drawer, TodosAt::Drawer),
            ("an empty detail says nothing", with(&|list| list[0].tasks[1].details = Some("  ".into())), TodosAt::Plan, TodosAt::Plan),
            // The plan and the list have gone different ways: the list is not what the plan says.
            ("a task that is done in the list and not in the plan", with(&|list| list[0].tasks[2].status = TodoStatus::Completed), TodosAt::Drawer, TodosAt::Drawer),
            ("another task", with(&|list| list[0].tasks[1].content = "Change something else".into()), TodosAt::Drawer, TodosAt::Drawer),
            ("one more task", with(&|list| list[0].tasks.push(todo("Ship it", TodoStatus::Pending))), TodosAt::Drawer, TodosAt::Drawer),
            ("one task less", with(&|list| drop(list[0].tasks.pop())), TodosAt::Drawer, TodosAt::Drawer),
        ];
        for (what, phases, at_work, at_rest) in table {
            // `at_work` is where it goes while the plan is pinned over the field, `at_rest` where it goes when no plan is.
            assert_eq!(todos_at(Some(&steps), &phases, true, true), at_work, "{what}, with the plan at work");
            assert_eq!(todos_at(Some(&steps), &phases, true, false), at_rest, "{what}, with no plan at work");
            // A list of an older turn is not said beside the plan that is at work now (his A1277: `Plan 2/5` over `5 of 5 To-dos Completed`); once the plan has ended it stays where it was.
            let older_at_work = if at_work == TodosAt::Drawer { TodosAt::Nowhere } else { at_work };
            assert_eq!(todos_at(Some(&steps), &phases, false, true), older_at_work, "{what}, an older turn's list with the plan at work");
            assert_eq!(todos_at(Some(&steps), &phases, false, false), at_rest, "{what}, an older turn's list with no plan at work");
        }
        // A step is cut with an ellipsis where a to-do is not, and is still the same step.
        let cut = vec![step("Look at the code and the tests of the cards in the \u{2026}", Done), step("Change it", Doing)];
        let long = vec![phase("", vec![todo("Look at the code and the tests of the cards in the thread", TodoStatus::Completed), todo("Change it", TodoStatus::InProgress)])];
        assert_eq!(todos_at(Some(&cut), &long, true, true), TodosAt::Plan, "a cut step is the same step");
        // No plan at all (Pi keeps a list and no plan): the drawer is the one place for it.
        assert_eq!(todos_at(None, &flat(""), true, false), TodosAt::Drawer);
        assert_eq!(todos_at(None, &flat("Phase 1"), true, false), TodosAt::Drawer);
    }

    #[test]
    fn a_goal_says_its_state_in_one_word_and_offers_pause_resume_and_clear_as_its_state_allows() {
        let goal = |status: &str| Goal { objective: "Make the build\n  green\n".into(), status: status.into(), ..Goal::default() };
        // (what the agent said, what the line says, how it is toned, what it offers)
        let table = [
            ("", "Goal \u{b7} active", GoalTone::Active, vec![GoalWay::Pause, GoalWay::Clear]),
            ("active", "Goal \u{b7} active", GoalTone::Active, vec![GoalWay::Pause, GoalWay::Clear]),
            ("Paused", "Goal \u{b7} paused", GoalTone::Paused, vec![GoalWay::Resume, GoalWay::Clear]),
            ("completed", "Goal \u{b7} done", GoalTone::Done, vec![GoalWay::Clear]),
            ("done", "Goal \u{b7} done", GoalTone::Done, vec![GoalWay::Clear]),
            ("aborted", "Goal \u{b7} aborted", GoalTone::Done, vec![GoalWay::Clear]),
            ("failed", "Goal \u{b7} failed", GoalTone::Done, vec![GoalWay::Clear]),
        ];
        for (said, head, tone, ways) in table {
            let words = GoalWords::of(&goal(said));
            assert_eq!((words.head.as_str(), words.tone, words.ways.clone()), (head, tone, ways), "a goal that the agent calls {said:?}");
            assert_eq!(words.objective, "Make the build green", "the objective is one line, whatever lines the agent wrote");
            assert_eq!(words.budget, None, "an agent that says nothing of what it spent has no budget on the line");
        }
        // What was spent is the agent's own sum, in the words of the rail.
        let spent = Goal { tokens_used: Some(12_400), token_budget: Some(50_000), time_used_seconds: Some(80), ..goal("active") };
        assert_eq!(GoalWords::of(&spent).budget.as_deref(), Some("12.4k / 50k \u{b7} 1m 20s"));
    }

    #[test]
    fn a_goal_that_omp_stopped_for_what_it_spent_is_drawn_as_waiting_with_resume_and_clear() {
        let stopped = Goal { objective: "Make the build green".into(), status: "budget-limited".into(), ..Goal::default() };
        let words = GoalWords::of(&stopped);
        assert_eq!(words.head, "Goal \u{b7} budget-limited");
        assert_eq!((words.tone, words.ways.clone()), (GoalTone::Paused, vec![GoalWay::Resume, GoalWay::Clear]), "it waits for the person, as a paused goal does, and is not offered a Pause");
    }

    #[test]
    fn steer_asks_for_the_words_when_the_field_has_none_and_sends_the_words_without_the_start_that_a_click_put_there() {
        let ask = |lead: &str| Steering::Ask(lead.to_string());
        let send = |words: &str| Steering::Send(words.to_string());
        // The field is empty, or has only the start of a steer (this subagent's or another's, or twice): the person is asked for the words.
        assert_eq!(steering("", "explore", "a-1"), ask("Steer explore#a-1: "));
        assert_eq!(steering("   \n", "explore", "a-1"), ask("Steer explore#a-1: "));
        assert_eq!(steering("Steer explore#a-1: ", "explore", "a-1"), ask("Steer explore#a-1: "));
        assert_eq!(steering("Steer task#a-2:", "explore", "a-1"), ask("Steer explore#a-1: "), "the start of another subagent's steer is replaced");
        // Words are sent as they are, and a start of ours is not what the subagent is told.
        assert_eq!(steering("use tabs", "explore", "a-1"), send("use tabs"));
        assert_eq!(steering("  use tabs \n", "explore", "a-1"), send("use tabs"));
        assert_eq!(steering("Steer explore#a-1: use tabs", "explore", "a-1"), send("use tabs"));
        assert_eq!(steering("Steer task#a-2: use tabs", "explore", "a-1"), send("use tabs"), "the click decides who is steered");
        // A sentence that only starts with the word is not a start of ours: it has no name of a subagent.
        assert_eq!(steering("Steer clear of the parser: it is old", "explore", "a-1"), send("Steer clear of the parser: it is old"));
        assert_eq!(steering("Steer: use tabs", "explore", "a-1"), send("Steer: use tabs"));
    }

    // Mended to the new fact twice: fix186 t4 (b770) took the word of undo from under the field into the row over it, and fix227 (the owner's A612) took it out of the row too, so the
    // strip never has the word, alone or with others, and no chip of the row has it either: nothing in the footer says it.
    #[test]
    fn a_thread_with_nothing_off_says_no_word_and_one_with_something_off_says_it_last_but_undo_which_nothing_in_the_footer_says() {
        assert_eq!(strip_items(&local_facts()), Vec::new(), "a plain thread has an empty strip");
        let off = StripFacts { quiet: vec![QuietKey::Undo], ..local_facts() };
        assert_eq!(strip_items(&off), Vec::new(), "the word of undo is not under the field, and it has no chip over it either: it is not said in the footer");
        let tools_off = StripFacts { quiet: vec![QuietKey::Tools], ..local_facts() };
        assert_eq!(strip_items(&tools_off), vec![StripItem::Quiet(QuietKey::Tools)], "the other words are items of the rule (`stands` says where each is drawn)");
        let all = StripFacts {
            local: false,
            machine: Some("prod".into()),
            tools: Some("All".into()),
            allowed: 2,
            quiet: vec![QuietKey::Undo, QuietKey::Tools],
            ..local_facts()
        };
        let items = strip_items(&all);
        assert_eq!(items.len(), 4, "{items:?}");
        assert_eq!(items[3..], [StripItem::Quiet(QuietKey::Tools)], "the words of what is off come after the chips of what is on, and undo's is not one of them");
    }
}

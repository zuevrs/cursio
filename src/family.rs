//! Who started whom, as the window puts it in front of the person: the panes that another pane began stand under it in the
//! lists that have them (the Sessions panel, the roster over a chat's field), and say the same words. Nothing here draws or
//! asks the window: a list gives it who began whom and how each pane stands, and it says how the panes are grouped, whether a
//! family is folded, and what is written about it. The rail nests by the same rule (`rail::set_family`): one level, and a pane
//! that was begun by a pane that was begun by another stands under the head of the line.

use crate::rail::Look;
use crate::waiting::{Choice, Risk};
use crate::wire::{FeedKind, WorkflowRun};
use crate::workflow_run::{State as RunState, Step as RunStep};

/// A pane that no listed pane began, and the listed panes that stand under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// Where the head is in the list that was given.
    pub head: usize,
    /// The panes under it, in the order of the list.
    pub kids: Vec<Kid>,
}

/// A pane under a head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kid {
    /// Where it is in the list that was given.
    pub at: usize,
    /// When it was begun by another kid and not by the head itself, where that kid is: the row says `via` its name.
    pub via: Option<usize>,
}

/// Puts the panes of a list in families. `parents[at]` is where the pane that began the pane at `at` is in the same list, or
/// none when it was not begun by a pane of the list (a person began it, or its parent is not listed). The groups are in the order of
/// their heads in the list, each with its kids in the order of the list. A line that goes round has no head: nothing stands under
/// anything in it, and each of its panes is a head of its own.
pub fn groups(parents: &[Option<usize>]) -> Vec<Group> {
    let len = parents.len();
    let head_of = |at: usize| -> usize {
        let mut here = at;
        for _ in 0..len {
            match parents[here].filter(|&above| above < len && above != here) {
                Some(above) => here = above,
                None => return here,
            }
        }
        at
    };
    let heads: Vec<usize> = (0..len).map(head_of).collect();
    let mut out: Vec<Group> = (0..len).filter(|&at| heads[at] == at).map(|head| Group { head, kids: Vec::new() }).collect();
    for at in 0..len {
        let head = heads[at];
        if head == at {
            continue;
        }
        let via = parents[at].filter(|&parent| parent != head && parent < len);
        if let Some(group) = out.iter_mut().find(|group| group.head == head) {
            group.kids.push(Kid { at, via });
        }
    }
    out
}

/// Whether the panes under a head are folded away: when the person said so (`opened`), as they said; when nobody did, they are
/// folded once every one of them is at rest (done, or with nothing to say), and are in sight while one works, asks or failed.
pub fn folded(kids: &[Look], opened: Option<bool>) -> bool {
    match opened {
        Some(open) => !open,
        None => !kids.is_empty() && kids.iter().all(|look| matches!(look, Look::Done | Look::Idle)),
    }
}

/// `count` (how many panes, in the words of the place), and what of them wants the person: `2 panes · 1 needs you`. The one rule
/// of the rail's line over the panes under a slot and of the Sessions panel's row of an agent that started some.
pub fn with_standing(count: String, kids: &[Look]) -> String {
    let asking = kids.iter().filter(|look| **look == Look::Waiting).count();
    let failed = kids.iter().filter(|look| **look == Look::Error).count();
    // What asks is `needs you` whether or not something failed beside it: one way to say it, as the count of the feed does (`manager::Count`).
    match (asking, failed) {
        (0, 0) => count,
        (asking, 0) => format!("{count} \u{b7} {}", crate::manager::needs_you_words(asking)),
        (0, failed) => tr_f!("{count} \u{b7} {failed} failed", count = count, failed = failed),
        (asking, failed) => tr_f!("{count} \u{b7} {}, {failed} failed", crate::manager::needs_you_words(asking), count = count, failed = failed),
    }
}

/// What the row of a pane says of the panes it began: how many, and what of them wants the person (`2 started · 1 needs you`).
pub fn started_words(kids: &[Look]) -> String {
    with_standing(tr_f!("{} started", kids.len()), kids)
}

/// What a pane of a list is, to put it in a family.
#[derive(Clone, Copy, Debug)]
pub struct Pane {
    /// Where the pane that began it is in the list, when it is in it.
    pub parent: Option<usize>,
    pub look: Look,
    /// Whether the list is of this pane's place (the folder of the Sessions panel). A pane that is not is listed with the family
    /// of its head only.
    pub here: bool,
    /// What the person chose for the panes under it: open (true) or folded (false); none when they have not.
    pub opened: Option<bool>,
}

/// Where a line of the list stands in a family.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    /// It began none and was begun by none that is listed.
    Alone,
    /// It began panes: `kids` are all of them, listed or folded away, and `folded` says whether the list leaves them out.
    Head { kids: Vec<usize>, folded: bool },
    /// Begun by `head`, or by a pane under `head` (`via`: the pane that did).
    Kid { head: usize, via: Option<usize> },
}

/// A line of the list: which pane (where it was in the list given), and how it stands in its family.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub at: usize,
    pub role: Role,
}

/// Whether a pane that stands as `look` takes the family it is of ahead of the rest of a list, when the pane that began it stands as `parent`. A helper that finished never takes a
/// parent that is still at work out of its place: what the family is doing is the parent's work, and the helper's end waits for the parent's own. A helper that asks or failed always
/// takes it, for the person is needed. Every list that stands a family where its most pressing pane stands asks this (`lines_by`, `sidebar_nest::nested`).
pub fn pulls_family(look: Look, parent: Look) -> bool {
    !(look == Look::Done && parent == Look::Working)
}

/// The lines of a list of panes in the order they are shown: each family under its head, the families in the order of what is most
/// pressing in them (what asks, then what failed, as `Look::urgency` says; two alike as they were), and under a head the panes
/// that ask first. The panes of a head that is not `here` are not listed unless they are `here` themselves, and then each stands
/// alone. The panes under a head are left out of the list when they are folded (`folded`). Only the tests ask for it: the window asks `lines_by`, with the ranks that it holds.
#[cfg(test)]
pub fn lines(panes: &[Pane]) -> Vec<Line> {
    lines_by(panes, |at| panes[at].look.urgency())
}

/// The same with the rank of the pane at each place given by `rank` where `lines` reads what the pane's look says now: a list that holds still under the pointer ranks its panes by
/// what they said when the pointer came (`workspace::hold_still`, b2855).
pub fn lines_by(panes: &[Pane], rank: impl Fn(usize) -> u8) -> Vec<Line> {
    let parents: Vec<Option<usize>> = panes.iter().map(|pane| pane.parent).collect();
    let mut families: Vec<(u8, Vec<Line>)> = Vec::new();
    for group in groups(&parents) {
        let head = panes[group.head];
        if !head.here {
            for kid in group.kids.iter().filter(|kid| panes[kid.at].here) {
                families.push((rank(kid.at), vec![Line { at: kid.at, role: Role::Alone }]));
            }
            continue;
        }
        // A helper that only finished does not lift a parent that is at work above the rest (`pulls_family`); one that asks or failed does.
        let pulls = |kid: &Kid| pulls_family(panes[kid.at].look, kid.via.map_or(head.look, |via| panes[via].look));
        let urgency = group.kids.iter().filter(|kid| pulls(kid)).map(|kid| rank(kid.at)).chain([rank(group.head)]).min().unwrap_or(u8::MAX);
        if group.kids.is_empty() {
            families.push((urgency, vec![Line { at: group.head, role: Role::Alone }]));
            continue;
        }
        let looks: Vec<Look> = group.kids.iter().map(|kid| panes[kid.at].look).collect();
        let fold = folded(&looks, head.opened);
        let mut kids = group.kids.clone();
        kids.sort_by_key(|kid| rank(kid.at));
        let mut lines = vec![Line { at: group.head, role: Role::Head { kids: kids.iter().map(|kid| kid.at).collect(), folded: fold } }];
        if !fold {
            lines.extend(kids.iter().map(|kid| Line { at: kid.at, role: Role::Kid { head: group.head, via: kid.via } }));
        }
        families.push((urgency, lines));
    }
    families.sort_by_key(|(urgency, _)| *urgency);
    families.into_iter().flat_map(|(_, lines)| lines).collect()
}

/// What the bar over a chat's field says of the panes that the chat started: how many, with no need to say from where (the bar is over
/// the field of the thread that started them), so that the counts after it stay in sight when the bar is narrow.
pub fn chat_words(count: usize) -> String {
    tr_n!(count, "{n} worker started", "{n} workers started")
}

/// How long the start of a helper's Thread goes on before its row says `Starting`: as long as the Thread's own line of the start waits (two seconds from the beginning of the start),
/// so that a helper that comes up at once shows no word of it in the row, and the row and the Thread agree on whether the start is long.
pub const STARTING_AFTER: std::time::Duration = std::time::Duration::from_secs(2);

/// A pane that a chat started, as the roster over its field lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kin {
    pub pane: u32,
    pub name: String,
    pub look: Look,
    /// What it asks while it waits (the question itself), else what it does.
    pub said: Option<String>,
    /// What it offers to press while it asks, as its card on the Board has it: none for a pane that asks in words (it needs an answer
    /// that is written) and for a pane that asks nothing.
    pub offers: Option<Offers>,
    /// What it runs on, in the agent's own words (the model, then its level), where the Thread of the pane knows them (`how_words`): the second,
    /// quiet line of its row. None where the engine does not say, and for a pane that is no Thread: nothing is made up.
    pub how: Option<String>,
    /// The tile its pane has in its tab (the agent's colour and logo), so that the row says WHO it is as every other panel does (`agent_row`);
    /// none draws the dot that stood there before.
    pub mark: Option<(crate::widgets::Tint, crate::widgets::Face)>,
    /// For how many seconds it has stood as its look says (`rail::Agent::for_secs`): the row says it after the word, from a minute.
    pub held: Option<u64>,
}

/// What the second line of a helper's row says of the engine it runs on: the model's chip and, where the agent has levels, the level it is on,
/// both as the agent words them (the model's menu says the same). None where the agent does not say what model it runs: a Thread whose agent
/// lists no model still has a chip, and it is the agent's own name (the row says that already), which is no model and gets no line.
pub fn how_words(footer: &crate::chat_options::Footer) -> Option<String> {
    let model = footer.model.as_ref().filter(|model| !model.id.is_empty())?;
    let chip = model.chip.trim();
    if chip.is_empty() {
        return None;
    }
    Some(match model.level.as_deref().map(str::trim).filter(|level| !level.is_empty()) {
        Some(level) => format!("{chip} \u{b7} {level}"),
        None => chip.to_string(),
    })
}

// ---- what a pane that asks offers to press -------------------------------------------------------------------------------------

/// How many letters an offer has on its button before it is cut short (`widgets::tip_words`): a dialog's own offer can be a sentence
/// (`Yes, and don't ask again for psql commands in ...`). It is the Board's number for the card of the same ask (`OPTION_MOST` in
/// `workspace/overview/trays_ask.rs`), said here once more because the chat that draws the bar cannot call the Board: the window's tests
/// pin the two together (`family_decide_tests.rs`).
pub const OFFER_LETTERS: usize = 26;

/// What a pane that asks offers to press: the offers of the ask itself, in the agent's order, each with how much it costs to say yes, and
/// whether the ask is a Thread's (its own buttons can be pressed from another place of the window) or a Terminal agent's (a dialog on
/// its screen). The bar over a Manager's field draws them as the Board's card of the same ask does (`ask_buttons`), and a press of one is
/// the Board's press (`Workspace::board_choose`), so what the person reads and what is sent are the same in both. An ask that offers
/// nothing has no `Offers`: it needs words, and the bar keeps its well for it as the Board keeps its `Open`. A SET of questions is the one ask
/// whose offers are no answers: the offers it has are of its first question, one press cannot answer the set, and a button for one would look
/// like an answer and only open the Thread. It offers one door instead (`Offers::of_set`), which opens the Thread with all its questions and
/// sends nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offers {
    options: Vec<Choice>,
    thread: bool,
    /// The Thread's number of the ask that these offers are of: a press is given only to that very ask, never to the one that came after it.
    ask: Option<u64>,
    /// How many questions the ask has, where it is a set that the Thread's card pages through and sends together (`Shape::step`): the bar then
    /// draws the door to the Thread and no button of an answer.
    questions: Option<usize>,
}

/// An offer of an ask that was pressed in the bar: its place in the agent's list, how much it costs to say yes, the words it was drawn
/// with (what the window checks a Terminal agent's dialog against before it types), and whether the ask is a Thread's or a Terminal
/// agent's, and for a Thread the ask that it was drawn for. It is what the Board's card makes of the same press (`Pressed`), in plain fields, because the chat knows no panes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    pub option: usize,
    pub risk: Risk,
    pub label: String,
    pub thread: bool,
    pub ask: Option<u64>,
}

impl Offers {
    /// The offers of an ask in the agent's order, or none when it made none.
    pub fn new(options: Vec<Choice>, thread: bool) -> Option<Offers> {
        (!options.is_empty()).then_some(Offers { options, thread, ask: None, questions: None })
    }

    /// What a Thread's ask of `questions` questions offers, which is no answer: no button of an answer to press, and the door that opens the
    /// Thread with all of them (`questions`). It is for the ask `ask` of the Thread, as the offers of a single question are (`for_ask`).
    pub fn of_set(questions: usize, ask: Option<u64>) -> Offers {
        Offers { options: Vec::new(), thread: true, ask, questions: Some(questions) }
    }

    /// The same offers, drawn for the ask `ask` of a Thread (`Press::ask`).
    pub fn for_ask(self, ask: Option<u64>) -> Offers {
        Offers { ask, ..self }
    }

    /// How many questions the ask has when it is a set, which has no offer to press (`of_set`): the bar draws one door to its Thread.
    pub fn questions(&self) -> Option<usize> {
        self.questions
    }

    /// The offers, in the agent's order.
    pub fn options(&self) -> &[Choice] {
        &self.options
    }

    /// The offer that is the thing to do here, which is filled: the first that does not refuse (a refusal never is, however the agent
    /// ordered its list), as the Board's card has it.
    pub fn primary(&self) -> Option<usize> {
        self.options.iter().position(|choice| choice.risk != Risk::Deny)
    }

    /// Whether the offers go one under the other, each on a row of its own: more than two of them, one of which has a long word. Short
    /// ones stand side by side and wrap. The Board's card has the same rule (`ask_in_column`).
    pub fn in_column(&self) -> bool {
        self.options.len() > 2 && self.options.iter().any(|choice| choice.label.chars().count() > 14)
    }

    /// The press of the offer at `at`, as the card of the same ask makes it; none for a place the list does not have.
    pub fn press(&self, at: usize) -> Option<Press> {
        let choice = self.options.get(at)?;
        Some(Press { option: at, risk: choice.risk, label: choice.label.clone(), thread: self.thread, ask: self.ask })
    }
}

/// What each pane did last, from the lines that the feed of a manager has (`lines` are newest first, as `manager::lines` gives them): the first
/// line of a pane is its latest event.
pub fn latest_events(lines: &[crate::manager::Line]) -> std::collections::HashMap<u32, FeedKind> {
    let mut latest = std::collections::HashMap::new();
    for line in lines {
        latest.entry(line.pane).or_insert(line.kind);
    }
    latest
}

// ---- what a family cost ----------------------------------------------------------------------------------------------------

/// The first line of the tip of a family's sum. A Thread keeps what it cost in its own view and takes it away when its pane closes, so the
/// sum is of the agents that are open: it never claims to be what the family cost in all.
const OPEN_NOW: &str = tr_const!("Of the agents open now");

/// Nanodollars in a dollar. Money is kept as whole nanodollars in a `u64`: an amount that an agent says as a float is rounded once, when it
/// is taken in, a sum of agents is a sum of whole numbers, and a `Bar` that holds it keeps its `Eq`.
const NANO: f64 = 1e9;

/// What an agent said its session cost, as money that a family can add: dollars (the window writes `$`, and an amount in another currency
/// added to dollars is a wrong number, so that agent is `not told`) and more than nothing (an agent that does not know its prices says
/// `0`, and `$0.00` would be a claim).
fn dollars_told(said: &crate::chat::Cost) -> Option<u64> {
    let nanos = (crate::rail::dollars_of(said)? * NANO).round();
    (nanos >= 1.0).then_some(nanos as u64)
}

/// Nanodollars as the rail's badge writes dollars (`$0.31`, `<$0.01`), so that one agent's cost reads the same here as on its own card.
fn dollars_words(nanos: u64) -> String {
    crate::rail::format_cost_usd(nanos as f64 / NANO).unwrap_or_default()
}

/// An agent of a family and what it said its session cost.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Member {
    name: String,
    /// What it said, in nanodollars, when that is money to add (`dollars_told`). An agent that says nothing, or says it in another currency,
    /// is not counted, and is never priced by a guess (no tokens times a table of prices).
    told: Option<u64>,
}

/// What a family cost so far, as far as the agents that are open say: the line at the right end of the head of the roster over a chat's field
/// and of a manager's card on the Board. Only a Thread tells a cost, so a family with a Terminal agent in it is a floor (`at least`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    /// The agents of the family in the order they were started (a pane's number only goes up, so a pane is after the one that began it).
    members: Vec<Member>,
    /// Whether one of them began another: panes that no one here began are no family, and a family that began nothing has no sum.
    began: bool,
}

/// What the family under the panes `heads` cost: every pane under them (`relations` are each pane with the pane that began it), each counted
/// once, that `agent_of` knows as an agent, with its name and what it said its session cost.
pub fn cost_under(heads: &[u32], relations: &[(u32, Option<u32>)], agent_of: impl Fn(u32) -> Option<(String, Option<crate::chat::Cost>)>) -> Cost {
    let mut panes: Vec<u32> = heads.iter().flat_map(|head| crate::wire::subtree_panes(*head, relations)).collect();
    panes.sort_unstable();
    panes.dedup();
    let began = relations.iter().any(|(pane, parent)| panes.contains(pane) && parent.is_some_and(|parent| parent != *pane && panes.contains(&parent)));
    let members = panes
        .into_iter()
        .filter_map(agent_of)
        .map(|(name, said)| Member { name, told: said.as_ref().and_then(dollars_told) })
        .collect();
    Cost { members, began }
}

impl Cost {
    /// What the agents that tell add up to, when there is a sum to say: a family of more than one agent, one of which began another, and at
    /// least one that tells. A manager with no helpers has none (its own cost stays on its card in the rail), and a family where no one
    /// tells has none: never `$0.00`.
    fn sum(&self) -> Option<u64> {
        if !self.began || self.members.len() < 2 {
            return None;
        }
        self.members.iter().filter_map(|member| member.told).reduce(u64::saturating_add)
    }

    /// The one quiet line: `$1.20`, or `at least $0.54` when an agent of the family does not tell. None when there is no sum to say.
    pub fn words(&self) -> Option<String> {
        let sum = dollars_words(self.sum()?);
        Some(if self.members.iter().all(|member| member.told.is_some()) { sum } else { tr_f!("at least {sum}", sum = sum) })
    }

    /// The tip of the line: that it counts the agents that are open now, then every agent of the family in the order it was started with
    /// what it said, or `not told` (a tip keeps no line breaks, so one line runs on).
    pub fn tip(&self) -> Option<(String, String)> {
        self.sum()?;
        let said: Vec<String> = self
            .members
            .iter()
            .map(|member| match member.told {
                Some(nanos) => format!("{} {}", member.name, dollars_words(nanos)),
                None => tr_f!("{} not told", member.name),
            })
            .collect();
        Some((tr!(OPEN_NOW).to_string(), said.join(" \u{b7} ")))
    }
}

/// Where a helper's pane can go from its row: the window knows the tabs and the panes, so it says which door a helper has and the chat only draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// The helper has a tab of its own while its Manager stands in another: it can be brought beside the Manager, into the Manager's tab.
    Beside,
    /// The helper stands in a tab with other panes, beside its Manager: it can be taken out into a tab of its own.
    ToTab,
}

impl Door {
    /// The word of the door's button on a row.
    pub fn word(self) -> &'static str {
        match self {
            Door::Beside => tr!("Beside"),
            Door::ToTab => tr!("To tab"),
        }
    }

    /// What a press on the button does, as its tip says it: where the pane goes. The pane is the same one and its agent goes on.
    pub fn tip(self) -> &'static str {
        match self {
            Door::Beside => tr!("Show beside its Manager"),
            Door::ToTab => tr!("Break pane out to a tab"),
        }
    }
}

/// What the window tells a chat of the panes it started: who they are, most pressing first, and the line of a start that the caps
/// refused (`refusal_note`), which stands over the list until the next start is taken.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bar {
    pub kids: Vec<Kin>,
    pub refused: Option<String>,
    /// What the family cost so far, as far as it says (nothing to draw when it says none).
    pub cost: Cost,
    /// The helpers whose Thread is on its way up and has been for `STARTING_AFTER`, each with what the start waits for where the Thread says it (`Bar::with_starting`).
    pub starting: Vec<(u32, Option<String>)>,
    /// The helpers at work that have gone quiet (their Thread says its agent has been silent for longer than it may, or the server says the pane has printed nothing for a quarter of an hour), each with how many seconds (`Bar::with_quiet`).
    pub quiet: Vec<(u32, u64)>,
    /// The door that each helper that has one is offered (`Bar::with_doors`), by pane.
    pub doors: Vec<(u32, Door)>,
    /// The workflow runs that the agent of this chat keeps (`cursio workflow`), newest first, as the server told them (`Bar::with_runs`).
    pub runs: Vec<WorkflowRun>,
    /// The starts of this chat that are no pane yet: work that waits for a Computer that fits, work whose start is being made on one, and a start that may have been made and is held for the
    /// person (`dispatch`, `Bar::with_waiting`). The list holds each as a row of its own, and the head counts them beside the panes.
    pub waiting: Vec<Waiting>,
}

/// A start of this chat that is no pane yet, as its row says it (the words are the window's: `workspace::dispatch_rows`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// The assignment's id: what `Stop` on its row takes back.
    pub id: String,
    /// What the work is called.
    pub name: String,
    /// How it stands, in the one word of a row (`Waiting`, `Starting`, `Not sure`).
    pub word: String,
    /// Why it waits and for which Computer, or where it is being started, quiet under the name.
    pub says: Option<String>,
    /// Whether it still waits for a Computer (the head counts those).
    pub waits: bool,
}

impl Bar {
    /// The panes in the one order of every list of agents (what asks, what failed, what finished, what carries on); of two alike, the
    /// order they were given in.
    pub fn new(mut kids: Vec<Kin>, refused: Option<String>) -> Bar {
        kids.sort_by_key(|kin| kin.look.urgency());
        Bar { kids, refused, cost: Cost::default(), starting: Vec::new(), quiet: Vec::new(), doors: Vec::new(), runs: Vec::new(), waiting: Vec::new() }
    }

    /// The same bar with the starts of this chat that are no pane yet, in the order they were asked.
    pub fn with_waiting(mut self, waiting: Vec<Waiting>) -> Bar {
        self.waiting = waiting;
        self
    }

    /// How many starts wait for a Computer that fits.
    pub fn waits(&self) -> usize {
        self.waiting.iter().filter(|item| item.waits).count()
    }

    /// The same bar with the door of each helper that has one, as `(pane, door)`.
    pub fn with_doors(mut self, doors: Vec<(u32, Door)>) -> Bar {
        self.doors = doors;
        self
    }

    /// The door the row of `pane` offers, if it has one.
    pub fn door_of(&self, pane: u32) -> Option<Door> {
        self.doors.iter().find(|(helper, _)| *helper == pane).map(|(_, door)| *door)
    }

    /// The same bar with the runs of the agent of this chat, newest first. What is in them is the agent's own words (the run's name, its phases, the names of its helpers and what
    /// it said when it ended), shown to the person as the words of a pane are: a key in them is taken out.
    pub fn with_runs(mut self, runs: Vec<WorkflowRun>) -> Bar {
        self.runs = runs.into_iter().map(redacted_run).collect();
        self
    }

    /// The run that is not over: at work, or cut by a restart and waiting for the agent to take it up. An agent keeps one at a time, so it is the first of the list.
    pub fn open_run(&self) -> Option<&WorkflowRun> {
        self.runs.iter().find(|run| run.state.is_open())
    }

    /// The run the card shows: the open one; where none is open, the newest that ended, but only while the card is there for the helpers or for a refusal anyway
    /// (a run that is over does not bring a card of its own).
    pub fn shown_run(&self) -> Option<&WorkflowRun> {
        self.open_run().or_else(|| self.runs.first().filter(|_| !self.kids.is_empty() || self.refused.is_some()))
    }

    /// The same bar with what the family cost.
    pub fn with_cost(mut self, cost: Cost) -> Bar {
        self.cost = cost;
        self
    }

    /// The same bar with the helpers whose Thread has not come up yet, as `(pane, what the start waits for)`.
    pub fn with_starting(mut self, starting: Vec<(u32, Option<String>)>) -> Bar {
        self.starting = starting;
        self
    }

    /// The same bar with the helpers at work that have said nothing for longer than their agent may, as `(pane, seconds)`.
    pub fn with_quiet(mut self, quiet: Vec<(u32, u64)>) -> Bar {
        self.quiet = quiet;
        self
    }

    /// The latest thing that happened to `kin`, as its row says it: `Starting` while its Thread is on its way up and the row would otherwise stand as nothing (`Look::Idle`,
    /// which is how a Thread that has not said a word yet stands), with what the start waits for; `Quiet` for a pane at work that has said nothing for longer than its agent may,
    /// with what it last said; else what `Kin::event` says. A pane that asks, failed or finished says that, whatever else is true of its Thread.
    pub fn event_of(&self, kin: &Kin, latest: Option<FeedKind>) -> Event {
        match self.starting.iter().find(|(pane, _)| *pane == kin.pane) {
            Some((_, stage)) if kin.look == Look::Idle => Event::Starting(stage.clone()),
            _ => match (kin.event(latest), self.quiet.iter().find(|(pane, _)| *pane == kin.pane)) {
                (Event::Working(doing), Some((_, secs))) => Event::Quiet(*secs, doing),
                (event, _) => event,
            },
        }
    }

    /// Whether there is nothing to show over the field.
    pub fn is_empty(&self) -> bool {
        self.kids.is_empty() && self.refused.is_none() && self.open_run().is_none() && self.waiting.is_empty()
    }

    /// How each pane stands as its row says it, with no line of the feed to ask: a helper whose Thread is on its way up (`Event::Starting`) is at work, as
    /// the dot of its row is, though its Thread has not said a word and so stands as nothing (`Look::Idle`).
    pub(crate) fn standing(&self) -> Vec<Look> {
        self.kids.iter().map(|kin| self.event_of(kin, None).look()).collect()
    }

    /// The head of the roster: how many the chat started and how they stand (`2 working, 1 needs you`); with none started, the refusal is
    /// the head, and with no refusal either, the run (`run_head`). A roster of panes that none of which works, asks, failed or finished says only how many. A helper that is
    /// starting counts as at work.
    pub fn head(&self) -> String {
        let waits = self.waits();
        if self.kids.is_empty() {
            return match &self.refused {
                Some(note) => note.clone(),
                None => match self.shown_run().map(run_head) {
                    Some(words) => words,
                    None if waits > 0 => waits_words(waits),
                    None => String::new(),
                },
            };
        }
        let looks = self.standing();
        // Where work waits for a Computer, the head says so after what the panes say: the words that tell the panes are the same as ever.
        let with_waits = |words: String| if waits > 0 { format!("{words} \u{b7} {}", waits_words(waits)) } else { words };
        if let Some(words) = self.over_words() {
            return with_waits(words);
        }
        let count = counted(&looks);
        with_waits(if count.panes() == 0 { chat_words(looks.len()) } else { format!("{} \u{b7} {}", chat_words(looks.len()), count.words()) })
    }

    /// What the head says once every pane it lists has ended, for two panes or more: `All 3 done`, `All 2 failed`, `All 2 stopped` or `2 done, 1 failed, 1 stopped`, in place of the
    /// count of how many were started, since nothing is left to wait for and what the person does next is to look at what they did (the head's `Review`). A helper that was stopped
    /// has ended and is not done, so the words never count it among those that are. None while any pane works, asks, or stands as nothing (`Look::Idle`), and for one pane, whose row
    /// says it all.
    pub fn over_words(&self) -> Option<String> {
        let events: Vec<Event> = self.kids.iter().map(|kin| self.event_of(kin, None)).collect();
        let count = counted(&events.iter().map(Event::look).collect::<Vec<_>>());
        let stopped = events.iter().filter(|event| matches!(event, Event::Halted(_))).count();
        let ended = count.done + count.failed + stopped;
        if self.kids.len() < 2 || ended != self.kids.len() {
            return None;
        }
        Some(match (count.done, count.failed, stopped) {
            (_, 0, 0) => tr_f!("All {ended} done", ended = ended),
            (0, _, 0) => tr_f!("All {ended} failed", ended = ended),
            (done, failed, 0) => tr_f!("{done} done, {failed} failed", done = done, failed = failed),
            (0, 0, _) => tr_f!("All {ended} stopped", ended = ended),
            (done, failed, stopped) => {
                let mut parts = Vec::new();
                if done > 0 {
                    parts.push(tr_f!("{count} done", count = done));
                }
                if failed > 0 {
                    parts.push(tr_f!("{count} failed", count = failed));
                }
                parts.push(tr_f!("{count} stopped", count = stopped));
                parts.join(", ")
            }
        })
    }

    /// The panes that are done (`Look::Done`: finished and said so, not failed and not stopped), in the order the roster has them: what `Close done` closes.
    pub fn done_panes(&self) -> Vec<u32> {
        self.kids.iter().filter(|kin| kin.look == Look::Done).map(|kin| kin.pane).collect()
    }

    /// How many of the panes ask the person something.
    pub fn asking(&self) -> usize {
        self.kids.iter().filter(|kin| kin.look == Look::Waiting).count()
    }

    /// The pane that asked last, of those that ask in words the person can read: the one that has stood as asking for the least time (`Kin::held`), and of
    /// two that are alike, or that are not told how long, the one later in the roster. A pane that asks and has no words for it is not here: there is
    /// nothing to say of it but that it needs the person, which the counts say.
    pub fn newest_question(&self) -> Option<&Kin> {
        let words = |kin: &&Kin| kin.look == Look::Waiting && kin.said.as_deref().is_some_and(|said| !said.trim().is_empty());
        self.kids.iter().filter(words).enumerate().min_by_key(|(at, kin)| (kin.held.unwrap_or(u64::MAX), std::cmp::Reverse(*at))).map(|(_, kin)| kin)
    }

    /// The head of the roster while the list under it is shut: where a pane asks, who asks and what (`3 workers started · reviewer asks: Run the tests?`, and
    /// `(+1)` for each other that asks), so that a person reads it without opening the list; as `head` says it where none does. The question is its first line,
    /// cut at `QUESTION_CUT` letters (a cut never goes inside a cluster of letters).
    pub fn folded_head(&self) -> String {
        let Some(kin) = self.newest_question() else { return self.head() };
        let said = kin.said.as_deref().unwrap_or_default().lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
        let question = if said.chars().count() > QUESTION_CUT { format!("{}\u{2026}", crate::graphemes::head(said, QUESTION_CUT - 1).trim_end()) } else { said.to_string() };
        let others = self.asking() - 1;
        let more = if others > 0 { format!(" (+{others})") } else { String::new() };
        tr_f!("{} \u{b7} {} asks: {question}{more}", chat_words(self.kids.len()), kin.name, question = question, more = more)
    }
}

/// What the head says of the starts that wait for a Computer: `1 waiting for a Computer`.
pub fn waits_words(count: usize) -> String {
    tr_n!(count, "{n} start waiting for a Computer", "{n} starts waiting for a Computer")
}

/// What the window says after `Close done` closed `count` helpers: how many, and where to find them (the Board keeps each, with Bring back).
pub fn closed_words(count: usize) -> String {
    tr_n!(count, "Closed {n} worker. Bring them back on the Board.", "Closed {n} workers. Bring them back on the Board.")
}

/// A run with a key taken out of every word of the agent's own that it holds.
fn redacted_run(mut run: WorkflowRun) -> WorkflowRun {
    run.title = crate::report::redact(&run.title);
    run.said = run.said.map(|said| crate::report::redact(&said));
    for phase in &mut run.phases {
        phase.title = crate::report::redact(&phase.title);
    }
    for call in &mut run.calls {
        call.name = crate::report::redact(&call.name);
        call.said = call.said.take().map(|said| crate::report::redact(&said));
    }
    run
}

/// How a workflow run stands, in a word (the state of its row in the card of the agents).
pub fn run_state_words(state: RunState) -> String {
    let words = match state {
        RunState::Running => tr!("Running"),
        RunState::Interrupted => tr!("Interrupted"),
        RunState::Done => tr!("Done"),
        RunState::Failed => tr!("Failed"),
        RunState::Stopped => tr!("Stopped"),
    };
    words.to_string()
}

/// The look of a workflow run, which is the look of an agent that stands the same way: at work, waiting for the person to take it up again, done, failed, or with
/// nothing to say (what the person stopped).
pub fn run_look(state: RunState) -> Look {
    match state {
        RunState::Running => Look::Working,
        RunState::Interrupted => Look::Waiting,
        RunState::Done => Look::Done,
        RunState::Failed => Look::Error,
        RunState::Stopped => Look::Idle,
    }
}

/// What the head of the card says of a run where there are no helpers to count: its name and how it stands, `Release 0.2 · Interrupted`.
pub fn run_head(run: &WorkflowRun) -> String {
    format!("{} \u{b7} {}", run.title, run_state_words(run.state))
}

/// What the second line of a run's row says: the phase that it is at (`Build 2 of 3`) and how many workers it started (`3 workers started`), the two with a dot between them.
/// None where it has neither (a run that named no phase and started no worker).
pub fn run_says(run: &WorkflowRun) -> Option<String> {
    let at = run.phases.iter().position(|phase| phase.step == RunStep::Running);
    let phase = at.map(|at| tr_f!("{phase} {n} of {of}", phase = run.phases[at].title, n = at + 1, of = run.phases.len()));
    let helpers = (!run.calls.is_empty()).then(|| tr_f!("{count} started", count = crate::worker_word::counted(run.calls.len() as u64)));
    let parts: Vec<String> = phase.into_iter().chain(helpers).collect();
    (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
}

/// How many letters of a question the folded head says before it cuts it with an ellipsis: the head is one line of a card of 300 points and more, and
/// what is cut here the layout would cut anyway, but a wide pane would otherwise read a paragraph in a line made for a count.
pub const QUESTION_CUT: usize = 64;

/// What the window gives a chat, so that the chat can ask at each drawing who it started: the chat knows no panes.
pub type Source = std::rc::Rc<dyn Fn(&gpui_kit::App) -> Bar>;

/// What the window gives the chat of a manager, so that the chat can ask at each drawing what the panes under it did lately.
pub type FeedSource = std::rc::Rc<dyn Fn(&gpui_kit::App) -> crate::manager::Feed>;

/// How a line of the feed looks: the look of what the pane became, so that its dot has the colour that the same state has in every list
/// of agents. A pane that began, or that ended, is no state of its own: the one is at work, and the other has nothing to say.
pub fn feed_look(kind: FeedKind) -> Look {
    match kind {
        FeedKind::Started => Look::Working,
        FeedKind::Finished => Look::Done,
        FeedKind::Waiting => Look::Waiting,
        FeedKind::Failed => Look::Error,
        FeedKind::Ended => Look::Idle,
    }
}

/// How the panes with these looks stand, counted as the feed of a manager says it (`manager::Count`): a pane that said nothing is not at
/// work and has finished nothing, so it is not counted.
pub fn counted(looks: &[Look]) -> crate::manager::Count {
    let of = |wanted: Look| looks.iter().filter(|look| **look == wanted).count();
    crate::manager::Count { working: of(Look::Working), asking: of(Look::Waiting), failed: of(Look::Error), done: of(Look::Done) }
}

/// The latest thing that happened to a child of a chat, as its row says it next to its name. A row says one of these and nothing else, so a
/// person reads the state of each child down one column; what it asks, and what it did when it finished, is for the line under it or for
/// the tip that it is rested on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// It asks the person something: the question stands under its row, with the place to answer it.
    Asking,
    /// It failed, and said why when it did.
    Failed(Option<String>),
    Finished,
    /// It is at work, and says at what when it does.
    Working(Option<String>),
    /// It was begun and has said nothing since.
    Started,
    /// Its program ended and the pane is still there.
    Stopped,
    /// It has said nothing, and nothing is known of it.
    Idle,
    /// A start of the chat that the caps refused (`refusal_note`), which is no child's: it has no name.
    Refused(String),
    /// Its Thread is on its way up and has not come to say it is ready (`Bar::event_of`), with what the start waits for where the Thread says it (the first
    /// install of the agent's adapter): a row that said `Started` or `Idle` for the whole time of a slow start told a person nothing of what was going on.
    Starting(Option<String>),
    /// It was stopped, by the person or by a limit of its own, and did not finish: `Stopped` in the quiet colour of what is not at work, and no green. The words are the reason after
    /// `Stopped` where the agent ended with one (`out of tokens`), and none for the plain stop (`Cancelled`): what a stopped agent ended with is no answer to show.
    Halted(Option<String>),
    /// It is at work and has said nothing for that many seconds, longer than its agent may (`Bar::event_of`, from what its own Thread was told or what the server counted): the row says for how long where it would
    /// say `Working`, with what it last said under its name, so that a child that is stuck does not stand among those that are at work.
    Quiet(u64, Option<String>),
}

/// How a helper that is at work and has said nothing is told, wherever it is told (the row of the roster and the card of the Board): its whole minutes of silence, as the server counts them. Under a
/// minute there is no number to say. One place makes these words, so that the two lists never tell one silence two ways.
pub fn quiet_words(minutes: u64) -> String {
    if minutes == 0 {
        tr!("Quiet").to_string()
    } else {
        tr_f!("Quiet {minutes} min", minutes = minutes) // words-allow: the owner's own words, `Quiet 15 min`: whole minutes of silence the server measured, not an `elapsed` span
    }
}

impl Event {
    /// What the row says: `Needs you`, `Failed: Build failed: missing semicolon`, `Done`, what it is at (`Writing the settings page`)
    /// or `Working`, `Started`, `Ended`, `Idle`, and the refusal as it was put. A state is the word that every list of agents says it in
    /// (`Look::word`); `Started` and `Ended` are what happened to a pane that stands as nothing, and the feed says them the same way.
    pub fn words(&self) -> String {
        match self {
            Event::Asking => Look::Waiting.word().to_string(),
            // A reason that begins with the word already (`Failed to build`) is not said after it a second time.
            Event::Failed(Some(why)) if why.to_ascii_lowercase().starts_with("failed") => why.clone(),
            Event::Failed(Some(why)) => format!("{}: {why}", Look::Error.word()),
            Event::Failed(None) => Look::Error.word().to_string(),
            Event::Finished => Look::Done.word().to_string(),
            Event::Working(Some(doing)) => doing.clone(),
            Event::Working(None) => Look::Working.word().to_string(),
            Event::Started => tr!("Started").to_string(),
            Event::Stopped => tr!("Ended").to_string(),
            Event::Idle => Look::Idle.word().to_string(),
            Event::Refused(note) => note.clone(),
            Event::Starting(None) => tr!("Starting").to_string(),
            Event::Starting(Some(stage)) => tr_f!("Starting: {stage}", stage = stage),
            Event::Halted(None) => tr!("Stopped").to_string(),
            Event::Halted(Some(why)) => format!("{}: {why}", tr!("Stopped")),
            Event::Quiet(secs, _) => quiet_words(*secs / 60),
        }
    }

    /// What a row of the one anatomy (`agent_row`) says of this event, apart: the state word that every list of agents says (`Needs you`, `Failed`,
    /// `Done`, `Working`; `Started`, `Ended` and `Idle` for a pane that stands as nothing), and the line under the name, which is what it does, why
    /// it failed or what it said when it finished. A pane that asks has none (its question stands under its row, with the place to answer it), and
    /// neither has what happened to a pane that stands as nothing. `said` is what the pane said (`Kin::said`). `words` is the two put in one.
    pub fn row_words(&self, said: Option<&str>) -> (String, Option<String>) {
        let said = said.map(str::trim).filter(|said| !said.is_empty()).map(str::to_string);
        match self {
            Event::Asking => (self.words(), None),
            Event::Failed(why) => (Look::Error.word().to_string(), why.clone()),
            Event::Finished => (self.words(), said),
            Event::Working(doing) => (Look::Working.word().to_string(), doing.clone()),
            Event::Starting(stage) => (tr!("Starting").to_string(), stage.clone()),
            Event::Halted(why) => (tr!("Stopped").to_string(), why.clone()),
            Event::Quiet(_, doing) => (self.words(), doing.clone()),
            Event::Started | Event::Stopped | Event::Idle | Event::Refused(_) => (self.words(), None),
        }
    }

    /// How the dot and the ink of its row stand: the look of what it became, so that it has the colour that the same state has in every
    /// list of agents. A refusal is the colour of what went wrong.
    pub fn look(&self) -> Look {
        match self {
            Event::Asking => Look::Waiting,
            Event::Failed(_) | Event::Refused(_) => Look::Error,
            Event::Finished => Look::Done,
            Event::Working(_) | Event::Started | Event::Starting(_) | Event::Quiet(..) => Look::Working,
            Event::Stopped | Event::Idle | Event::Halted(_) => Look::Idle,
        }
    }
}

impl Kin {
    /// The latest thing that happened to this child: how it stands now says it (what asks, failed, finished or works, as every list of agents
    /// does), and when it stands as nothing, the newest line of the feed of its manager says why (`latest`: it began, or its program ended).
    pub fn event(&self, latest: Option<FeedKind>) -> Event {
        let said = self.said.as_deref().map(str::trim).filter(|said| !said.is_empty()).map(str::to_string);
        match (self.look, latest) {
            (Look::Waiting, _) => Event::Asking,
            (Look::Error, _) => Event::Failed(said),
            (Look::Done, _) if said.as_deref().is_some_and(crate::activity::is_stop_words) => Event::Halted(said.as_deref().and_then(crate::activity::stop_reason)),
            (Look::Done, _) => Event::Finished,
            (Look::Working, _) => Event::Working(said),
            (Look::Idle, Some(FeedKind::Started)) => Event::Started,
            (Look::Idle, Some(FeedKind::Ended)) => Event::Stopped,
            (Look::Idle, _) => Event::Idle,
        }
    }
}

/// What the tooltip of a row of the roster says when there is more to say than the row does, as a title and a line under it: what the pane
/// said when it finished or why it failed under what the row says, and, for a pane at work, what it is at as the whole of the title, since the
/// row cuts it short (`Writing the settings page and the…`). A pane that asks has none (its question stands under its row), and a row
/// that has nothing more to say has none.
pub fn row_tip(event: &Event, said: Option<&str>) -> Option<(String, Option<String>)> {
    let said = said.map(str::trim).filter(|said| !said.is_empty() && *event != Event::Asking)?;
    let words = event.words();
    // The protocol's `Cancelled` is read as `Stopped` wherever the words of an agent are read (`activity::said_words`), so that a stop is not two things.
    let said = crate::activity::said_words(said);
    let more = (said != words).then(|| said.to_string());
    Some((words, more))
}

/// What a row says when it is a pane that stands under another one that is not its head: `via` the name of the one that began it.
pub fn via_words(name: &str) -> String {
    tr_f!("via {name}", name = name)
}

/// What a row says for the panes under it when the person is asked to end all of them with it: `End this and the 2 workers it started`
/// (`2 it started` left the person to supply what the 2 are).
pub fn end_words(kids: usize) -> String {
    match kids {
        0 => tr!("End this").to_string(),
        kids => tr_n!(kids, "End this and the worker it started", "End this and the {n} workers it started"),
    }
}

/// The two ways along the family from the pane in front: the pane that began it (when that pane is among `panes`), and the panes of `panes`
/// that it began, in the order they are given. `parent_of` is what the window knows of who began whom. A pane is never kin of itself.
pub fn ways_from(front: u32, panes: &[u32], parent_of: impl Fn(u32) -> Option<u32>) -> (Option<u32>, Vec<u32>) {
    let up = parent_of(front).filter(|parent| *parent != front && panes.contains(parent));
    let down = panes.iter().copied().filter(|pane| *pane != front && parent_of(*pane) == Some(front)).collect();
    (up, down)
}

/// Whether `pane` is under `head` in the family as the window has it: `head` began it, or began one that began it, and so on up. A pane is
/// not under itself. `parent_of` may be wrong or say a circle (two panes that each say the other began it): the walk is cut short.
pub fn is_under(pane: u32, head: u32, parent_of: impl Fn(u32) -> Option<u32>) -> bool {
    let mut at = pane;
    for _ in 0..64 {
        match parent_of(at) {
            Some(parent) if parent == head && parent != pane => return true,
            Some(parent) if parent != at => at = parent,
            _ => return false,
        }
    }
    false
}

pub use crate::refusal_words::{refusal_hint, refusal_note};

#[cfg(test)]
mod cost_tests;
#[cfg(test)]
mod head_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod how_tests;
#[cfg(test)]
mod question_tests;
#[cfg(test)]
mod starting_tests;
#[cfg(test)]
mod quiet_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod door_tests;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod done_helper_tests;
#[cfg(test)]
mod stopped_tests;
#[cfg(test)]
mod zero_tests;
#[cfg(test)]
mod waiting_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn kid(at: usize) -> Kid {
        Kid { at, via: None }
    }

    #[test]
    fn the_ways_along_a_family_go_up_to_the_pane_that_began_one_and_down_to_the_panes_it_began() {
        let parents = |pane: u32| match pane {
            11 | 12 => Some(1),
            21 => Some(11),
            // Two panes that say each other began them, and a pane that says it began itself: kin of nobody.
            31 => Some(32),
            32 => Some(31),
            41 => Some(41),
            _ => None,
        };
        let panes = [1, 11, 12, 21, 31, 32, 41, 99];
        assert_eq!(ways_from(1, &panes, parents), (None, vec![11, 12]));
        assert_eq!(ways_from(11, &panes, parents), (Some(1), vec![21]));
        // A pane that began none has the way up only, and one that nobody began has the way down only.
        assert_eq!(ways_from(12, &panes, parents), (Some(1), vec![]));
        assert_eq!(ways_from(99, &panes, parents), (None, vec![]));
        assert_eq!(ways_from(41, &panes, parents), (None, vec![]));
        assert_eq!(ways_from(31, &panes, parents), (Some(32), vec![32]));
        // A parent that is not among the panes (it was closed) is no way up.
        assert_eq!(ways_from(12, &[12], parents), (None, vec![]));
    }

    #[test]
    fn a_list_of_panes_that_nobody_began_is_a_group_of_a_head_each() {
        assert_eq!(groups(&[]), vec![]);
        assert_eq!(
            groups(&[None, None, None]),
            vec![Group { head: 0, kids: vec![] }, Group { head: 1, kids: vec![] }, Group { head: 2, kids: vec![] }]
        );
    }

    #[test]
    fn the_panes_a_pane_began_stand_under_it_wherever_they_are_in_the_list() {
        // 0 began 2 and 3; 1 is alone; 4 was begun by 1.
        let parents = [None, None, Some(0), Some(0), Some(1)];
        assert_eq!(
            groups(&parents),
            vec![Group { head: 0, kids: vec![kid(2), kid(3)] }, Group { head: 1, kids: vec![kid(4)] }]
        );
    }

    #[test]
    fn a_pane_begun_by_a_kid_is_flattened_under_the_head_and_says_who_began_it() {
        // 0 began 1, which began 2, which began 3: one level, the rest under the head with the one that began each.
        let parents = [None, Some(0), Some(1), Some(2)];
        assert_eq!(
            groups(&parents),
            vec![Group { head: 0, kids: vec![kid(1), Kid { at: 2, via: Some(1) }, Kid { at: 3, via: Some(2) }] }]
        );
    }

    #[test]
    fn a_parent_that_is_not_in_the_list_makes_a_head_of_its_child() {
        // The pane that began 0 is somewhere else (another folder, ended): it has no place here.
        assert_eq!(groups(&[Some(9), None]), vec![Group { head: 0, kids: vec![] }, Group { head: 1, kids: vec![] }]);
    }

    #[test]
    fn a_line_that_goes_round_has_no_head_and_a_pane_is_not_its_own_parent() {
        assert_eq!(groups(&[Some(1), Some(0)]), vec![Group { head: 0, kids: vec![] }, Group { head: 1, kids: vec![] }]);
        assert_eq!(groups(&[Some(0)]), vec![Group { head: 0, kids: vec![] }]);
        // A pane that leads into the circle without being in it is a head of its own as well.
        assert_eq!(
            groups(&[Some(1), Some(0), Some(0)]),
            vec![Group { head: 0, kids: vec![] }, Group { head: 1, kids: vec![] }, Group { head: 2, kids: vec![] }]
        );
    }

    #[test]
    fn every_pane_is_in_one_group_once() {
        let parents = [None, Some(0), Some(0), None, Some(3), Some(4), Some(2), Some(5), None];
        let mut seen: Vec<usize> = groups(&parents).iter().flat_map(|group| std::iter::once(group.head).chain(group.kids.iter().map(|kid| kid.at))).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..parents.len()).collect::<Vec<_>>());
    }

    #[test]
    fn the_panes_are_folded_when_all_are_at_rest_unless_the_person_said_otherwise() {
        use Look::{Done, Error, Idle, Waiting, Working};
        assert!(!folded(&[], None), "nothing under it, nothing to fold");
        assert!(folded(&[Done, Done], None));
        assert!(folded(&[Done, Idle], None));
        assert!(!folded(&[Done, Working], None));
        assert!(!folded(&[Done, Waiting], None), "one that asks is in sight");
        assert!(!folded(&[Error], None), "one that failed is in sight");
        assert!(!folded(&[Done, Done], Some(true)), "opened by the person stays open");
        assert!(folded(&[Working, Waiting], Some(false)), "folded by the person stays folded");
    }

    fn pane(parent: Option<usize>, look: Look) -> Pane {
        Pane { parent, look, here: true, opened: None }
    }

    fn ats(lines: &[Line]) -> Vec<usize> {
        lines.iter().map(|line| line.at).collect()
    }

    #[test]
    fn a_head_is_followed_by_its_panes_and_the_one_that_asks_comes_first() {
        // 0 began 1 (at work) and 2 (asks); 3 is alone and done.
        let panes = [pane(None, Look::Working), pane(Some(0), Look::Working), pane(Some(0), Look::Waiting), pane(None, Look::Done)];
        let listed = lines(&panes);
        assert_eq!(ats(&listed), [0, 2, 1, 3]);
        assert_eq!(listed[0].role, Role::Head { kids: vec![2, 1], folded: false });
        assert_eq!(listed[1].role, Role::Kid { head: 0, via: None });
        assert_eq!(listed[3].role, Role::Alone);
        assert!(lines(&[]).is_empty());
    }

    #[test]
    fn a_family_goes_where_its_most_pressing_member_would() {
        // 0 is quiet and began 1 which asks; 2 is at work alone: the family of 0 asks, so it is first.
        let panes = [pane(None, Look::Idle), pane(Some(0), Look::Waiting), pane(None, Look::Working)];
        assert_eq!(ats(&lines(&panes)), [0, 1, 2]);
        // The other way about: 0 is at work alone, and a family that asks comes after it in the list but goes before it.
        let panes = [pane(None, Look::Working), pane(None, Look::Idle), pane(Some(1), Look::Waiting)];
        assert_eq!(ats(&lines(&panes)), [1, 2, 0]);
        // Two alike keep the order they had.
        let panes = [pane(None, Look::Working), pane(None, Look::Working), pane(Some(1), Look::Working)];
        assert_eq!(ats(&lines(&panes)), [0, 1, 2]);
    }

    #[test]
    fn the_panes_under_a_head_are_folded_when_all_are_done_and_the_person_can_open_or_fold_them() {
        let mut panes = [pane(None, Look::Working), pane(Some(0), Look::Done), pane(Some(0), Look::Done)];
        let listed = lines(&panes);
        assert_eq!(ats(&listed), [0]);
        assert_eq!(listed[0].role, Role::Head { kids: vec![1, 2], folded: true });
        panes[0].opened = Some(true);
        assert_eq!(ats(&lines(&panes)), [0, 1, 2]);
        panes[0].opened = Some(false);
        panes[1].look = Look::Working;
        assert_eq!(ats(&lines(&panes)), [0], "folded by the person, whatever stands under it");
    }

    #[test]
    fn a_pane_begun_by_a_pane_under_the_head_is_listed_under_the_head_with_who_began_it() {
        let panes = [pane(None, Look::Working), pane(Some(0), Look::Working), pane(Some(1), Look::Working)];
        let listed = lines(&panes);
        assert_eq!(ats(&listed), [0, 1, 2]);
        assert_eq!(listed[2].role, Role::Kid { head: 0, via: Some(1) });
        assert_eq!(listed[0].role, Role::Head { kids: vec![1, 2], folded: false });
    }

    #[test]
    fn the_panes_of_a_head_from_another_place_are_listed_only_when_they_are_of_this_one() {
        let mut panes = [pane(None, Look::Working), pane(Some(0), Look::Working), pane(Some(0), Look::Waiting)];
        panes[0].here = false;
        panes[2].here = false;
        // 1 is of the folder, and stands alone; its head and its sister are not listed.
        let listed = lines(&panes);
        assert_eq!(ats(&listed), [1]);
        assert_eq!(listed[0].role, Role::Alone);
        // A head of the folder lists all its panes, whichever folder they work in.
        let mut panes = [pane(None, Look::Working), pane(Some(0), Look::Working)];
        panes[1].here = false;
        assert_eq!(ats(&lines(&panes)), [0, 1]);
    }

    #[test]
    fn every_pane_of_the_list_is_in_it_at_most_once() {
        let looks = [Look::Working, Look::Waiting, Look::Done, Look::Error, Look::Idle];
        let parents = [None, Some(0), Some(0), None, Some(3), Some(4), Some(2), Some(5), None, Some(8)];
        let panes: Vec<Pane> = parents.iter().enumerate().map(|(at, parent)| pane(*parent, looks[at % looks.len()])).collect();
        let listed = ats(&lines(&panes));
        let mut once = listed.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), listed.len());
    }

    #[test]
    fn a_row_says_how_many_it_started_and_what_of_them_wants_the_person() {
        use Look::{Done, Error, Waiting, Working};
        assert_eq!(started_words(&[Working]), "1 started");
        assert_eq!(started_words(&[Working, Done]), "2 started");
        assert_eq!(started_words(&[Working, Waiting]), "2 started \u{b7} 1 needs you");
        assert_eq!(started_words(&[Waiting, Waiting, Done]), "3 started \u{b7} 2 need you");
        assert_eq!(started_words(&[Error, Done]), "2 started \u{b7} 1 failed");
        // What asks is `needs you` whether or not a pane failed beside it: this said `1 asking` only when both were there.
        assert_eq!(started_words(&[Error, Waiting]), "2 started \u{b7} 1 needs you, 1 failed");
        assert_eq!(started_words(&[Waiting, Waiting, Error]), "3 started \u{b7} 2 need you, 1 failed");
    }

    #[test]
    fn the_bar_of_a_chat_says_how_many_agents_it_started() {
        // MENDED to the new fact: the bar calls an agent that a Thread started a worker (`worker_word`), as the rail, the Board and the menus do.
        assert_eq!(chat_words(1), "1 worker started");
        assert_eq!(chat_words(2), "2 workers started");
    }

    #[test]
    fn the_words_of_the_row_menu_count_the_panes_that_end_with_it() {
        assert_eq!(end_words(0), "End this");
        // MENDED to the new fact: the menu says worker for what the pane started (`worker_word`).
        assert_eq!(end_words(1), "End this and the worker it started");
        assert_eq!(end_words(3), "End this and the 3 workers it started");
        assert_eq!(via_words("builder"), "via builder");
    }

    #[test]
    fn a_pane_is_under_the_panes_that_began_it_and_the_ones_that_began_those_and_never_under_itself() {
        let parents = |pane: u32| match pane {
            11 | 12 => Some(1),
            21 => Some(11),
            // Two panes that say each other began them, and a pane that says it began itself.
            31 => Some(32),
            32 => Some(31),
            41 => Some(41),
            _ => None,
        };
        assert!(is_under(11, 1, parents) && is_under(21, 11, parents) && is_under(21, 1, parents));
        assert!(!is_under(1, 11, parents) && !is_under(12, 11, parents) && !is_under(21, 12, parents));
        assert!(!is_under(1, 1, parents) && !is_under(99, 1, parents));
        assert!(!is_under(41, 41, parents) && !is_under(41, 1, parents));
        // A circle in what the window was told ends the walk; it does not go round for ever.
        assert!(is_under(31, 32, parents));
        assert!(!is_under(31, 1, parents) && !is_under(32, 1, parents));
    }

    #[test]
    fn a_refusal_of_the_caps_is_one_line_that_says_where_to_change_it() {
        // The sentences are the ones `server::check_orchestration_caps` writes.
        assert_eq!(
            refusal_note("refused: pane 3 already started 6 agents; raise `orchestration.max_children` in config.toml or Settings"),
            "refused: 6 agents already; Settings, Agents"
        );
        assert_eq!(
            refusal_note("refused: pane 3 already started 1 agent; raise `orchestration.max_children` in config.toml or Settings"),
            "refused: 1 agent already; Settings, Agents"
        );
        assert_eq!(
            refusal_note("refused: pane 5 is at worker depth 1 (max_depth = 1); raise `orchestration.max_depth` in config.toml or Settings"),
            "refused: one level only; Settings, Agents"
        );
        assert_eq!(
            refusal_note("refused: pane 5 is at worker depth 2 (max_depth = 2); raise `orchestration.max_depth` in config.toml or Settings"),
            "refused: 2 levels only; Settings, Agents"
        );
        assert_eq!(
            refusal_note("refused: worker orchestration is disabled; set `orchestration.enabled = true` in config.toml or Settings"),
            "refused: agents may not start agents; Settings, Agents"
        );
    }

    #[test]
    fn a_refusal_of_the_caps_has_a_sentence_for_its_tooltip_and_any_other_has_none() {
        for (message, hint) in [
            ("refused: worker orchestration is disabled; set `orchestration.enabled = true`", "Starting agents from an agent is turned off."),
            ("refused: pane 5 is at worker depth 1 (max_depth = 1)", "An agent that another agent started may not start agents of its own."),
            ("refused: pane 5 is at worker depth 3 (max_depth = 3)", "Agents may start agents 3 levels down, no further."),
            // MENDED for fix95 p2 (b317): since fix92 the number is not how many agents the parent STARTED but how many it has at work, or still open
            // for the second ceiling, so the words say what it counts (the note itself, `refused: N agents already`, is the one that fix92 pinned).
            ("refused: pane 3 already started 1 agent (max_children = 1)", "This agent has 1 worker at work or still open, as many as it may."),
            ("refused: pane 3 already started 6 agents (max_children = 6)", "This agent has 6 workers at work or still open, as many as it may."),
            ("refused: max_depth", "This agent is too far down a chain of agents to start another."),
            ("refused: max_children", "This agent has as many workers at work or still open as it may."),
        ] {
            assert_eq!(refusal_hint(&refusal_note(message)).as_deref(), Some(hint), "{message}");
        }
        // A note that says what the server said is already words, and a text that is not a note is none.
        assert_eq!(refusal_hint(&refusal_note("refused: the agent is waiting for you")), None);
        assert_eq!(refusal_hint("one level only"), None);
    }

    #[test]
    fn the_hint_of_a_full_cap_counts_what_the_server_counts_in_both_of_its_refusals_and_never_says_started() {
        // The two sentences of `server::check_orchestration_caps` that carry the number: the helpers AT WORK have filled `max_children`, or the helpers
        // that are open, finished or idle ones too, have filled the second ceiling. One note says both, so the hint is true of both.
        let at_work = "refused: pane 3 already started 6 agents that are still at work (starting, working or waiting for you); workers that are finished do not count, so wait for one to finish, or raise `orchestration.max_children` in config.toml or Settings";
        let kept_open = "refused: pane 3 already started 24 agents and keeps all of them open (19 finished or idle); at most 24 may stay open (four times `orchestration.max_children`, up to 64), so close the finished ones with `pane_close` (`cursio close`), or raise `orchestration.max_children` in config.toml or Settings";
        let one = "refused: pane 3 already started 1 agent that is still at work (starting, working or waiting for you); workers that are finished do not count, so wait for one to finish, or raise `orchestration.max_children` in config.toml or Settings";
        for (message, want) in [
            (at_work, "This agent has 6 workers at work or still open, as many as it may."),
            (kept_open, "This agent has 24 workers at work or still open, as many as it may."),
            (one, "This agent has 1 worker at work or still open, as many as it may."),
        ] {
            let hint = refusal_hint(&refusal_note(message)).expect("the cap has a hint");
            assert_eq!(hint, want, "{message}");
            assert!(!hint.contains("started"), "a count of workers at work is not a count of starts: {hint}");
        }
        // The two short forms of the note have their words as well: the singular, and the one that has no number to say.
        assert_eq!(refusal_hint("refused: 1 agent already; Settings, Agents").as_deref(), Some("This agent has 1 worker at work or still open, as many as it may."));
        assert_eq!(refusal_hint("refused: too many agents; Settings, Agents").as_deref(), Some("This agent has as many workers at work or still open as it may."));
    }

    #[test]
    fn a_refusal_that_is_not_one_of_the_caps_is_said_as_it_was_in_one_line() {
        assert_eq!(refusal_note("refused: the agent is waiting for you\nanswer it first"), "refused: the agent is waiting for you");
        let long = format!("refused: {}", "x".repeat(200));
        let note = refusal_note(&long);
        assert!(note.starts_with("refused: xxx") && note.chars().count() <= "refused: ".len() + 91, "{note}");
        assert!(note.ends_with('\u{2026}'));
    }

    fn kin(pane: u32, look: Look, said: Option<&str>) -> Kin {
        Kin { pane, name: format!("agent {pane}"), look, said: said.map(str::to_string), offers: None, how: None, mark: None, held: None }
    }

    fn offers(labels: &[&str], thread: bool) -> Option<Offers> {
        Offers::new(crate::waiting::choices(labels), thread)
    }

    #[test]
    fn an_ask_that_offers_nothing_has_no_offers_and_any_other_keeps_the_agents_order() {
        assert_eq!(offers(&[], true), None, "a question that needs words has a well, not buttons");
        let three = offers(&["Allow once", "Allow always", "Reject"], true).expect("three offers");
        let words: Vec<&str> = three.options().iter().map(|choice| choice.label.as_str()).collect();
        assert_eq!(words, ["Allow once", "Allow always", "Reject"]);
        assert!(three.press(0).is_some_and(|press| press.thread), "a Thread's ask says so in each press");
        assert!(offers(&["Yes"], false).expect("one offer").press(0).is_some_and(|press| !press.thread));
    }

    #[test]
    fn the_first_offer_that_does_not_refuse_is_the_one_to_do_and_a_refusal_never_is() {
        let primary = |labels: &[&str]| offers(labels, true).expect("offers").primary();
        assert_eq!(primary(&["Allow once", "Allow always", "Reject"]), Some(0));
        // An agent that lists its refusal first still has the first thing that lets it go on filled.
        assert_eq!(primary(&["Reject", "Allow once"]), Some(1));
        assert_eq!(primary(&["No", "Cancel"]), None, "when every offer refuses none is the thing to do");
        // An offer that says nothing of what it does is not a refusal.
        assert_eq!(primary(&["Maybe", "No"]), Some(0));
    }

    #[test]
    fn offers_go_in_a_column_when_there_are_more_than_two_and_one_has_a_long_word() {
        let column = |labels: &[&str]| offers(labels, true).expect("offers").in_column();
        assert!(!column(&["Allow once", "Always allow", "Reject"]), "short words stand side by side");
        assert!(!column(&["Yes, and do not ask again for this", "No"]), "two offers never go in a column");
        assert!(column(&["Yes", "Yes, and do not ask again for this", "No"]));
        // Fourteen letters is not long, fifteen is.
        assert!(!column(&["abcdefghijklmn", "a", "b"]));
        assert!(column(&["abcdefghijklmno", "a", "b"]));
    }

    #[test]
    fn a_press_says_what_the_boards_card_says_of_the_same_offer() {
        let ask = offers(&["Allow once", "Allow always", "Reject"], true).expect("offers");
        let want = [(0, Risk::Allow, "Allow once"), (1, Risk::Always, "Allow always"), (2, Risk::Deny, "Reject")];
        for (at, risk, label) in want {
            assert_eq!(ask.press(at), Some(Press { option: at, risk, label: label.to_string(), thread: true, ask: None }));
        }
        assert_eq!(ask.press(3), None, "a place the list does not have is no press");
        assert!(!offers(&["Yes"], false).expect("offers").press(0).expect("a press").thread, "a Terminal agent's ask says so");
    }

    #[test]
    fn the_roster_of_a_chat_has_what_asks_first_and_says_how_many_were_started_and_what_wants_the_person() {
        let bar = Bar::new(vec![kin(7, Look::Working, None), kin(8, Look::Waiting, Some("Run it?")), kin(9, Look::Done, None)], None);
        assert_eq!(bar.kids.iter().map(|kin| kin.pane).collect::<Vec<_>>(), vec![8, 9, 7], "asking, then done (unread), then at work");
        // MENDED to the new fact: the head counts workers, the word for an agent that a Thread started (`worker_word`).
        assert_eq!(bar.head(), "3 workers started \u{b7} 1 working, 1 needs you, 1 done");
        assert_eq!(bar.asking(), 1);
        let one = Bar::new(vec![kin(7, Look::Working, None)], None);
        assert_eq!(one.head(), "1 worker started \u{b7} 1 working");
        assert_eq!(one.asking(), 0);
        // Panes that have said nothing are counted as started and as nothing else.
        assert_eq!(Bar::new(vec![kin(7, Look::Idle, None), kin(8, Look::Idle, None)], None).head(), "2 workers started");
    }

    #[test]
    fn a_chat_that_started_nothing_has_no_roster_unless_a_start_was_refused_and_then_the_refusal_is_its_head() {
        assert!(Bar::default().is_empty());
        let refused = Bar::new(Vec::new(), Some("refused: 6 agents already; Settings, Agents".to_string()));
        assert!(!refused.is_empty());
        assert_eq!(refused.head(), "refused: 6 agents already; Settings, Agents");
        // With panes started, the head counts them: the refusal is a line of its own under it.
        let both = Bar::new(vec![kin(7, Look::Working, None)], refused.refused.clone());
        assert_eq!(both.head(), "1 worker started \u{b7} 1 working");
    }

    #[test]
    fn a_line_of_the_feed_has_the_colour_of_what_the_pane_became() {
        assert_eq!(feed_look(FeedKind::Started), Look::Working);
        assert_eq!(feed_look(FeedKind::Finished), Look::Done);
        assert_eq!(feed_look(FeedKind::Waiting), Look::Waiting);
        assert_eq!(feed_look(FeedKind::Failed), Look::Error);
        assert_eq!(feed_look(FeedKind::Ended), Look::Idle);
    }

    /// What the row of a child says for each state it can be in, as a table: the look it has now, what it said, the newest line that the feed
    /// of its manager has of it, and the words that come out. The owner's example rows are the first three.
    #[test]
    fn a_row_of_the_roster_says_the_latest_event_of_its_child_in_words_for_each_state() {
        let began = Some(FeedKind::Started);
        let ended = Some(FeedKind::Ended);
        let table = [
            // asking: only that it does (the question stands under the row)
            ("asking", Look::Waiting, Some("Run the tests first?"), None, "Needs you"),
            ("asking, nothing said", Look::Waiting, None, began, "Needs you"),
            ("failed", Look::Error, Some("Build failed: missing semicolon in settings.rs"), None, "Failed: Build failed: missing semicolon in settings.rs"),
            ("failed, no reason", Look::Error, None, None, "Failed"),
            ("failed, the reason has the word", Look::Error, Some("Failed to build the crate"), None, "Failed to build the crate"),
            // done: the word every list of agents has for it (the row said `Finished` while the feed under the manager said `finished in 4m`)
            ("done", Look::Done, Some("Settings page written"), None, "Done"),
            ("done, nothing said", Look::Done, None, None, "Done"),
            ("working, says what at", Look::Working, Some("Writing the settings page"), began, "Writing the settings page"),
            ("working, says nothing", Look::Working, None, began, "Working"),
            ("working, a blank is nothing", Look::Working, Some("   "), None, "Working"),
            // ended: its program ended and the pane is still there (the feed says `Ended` of the same fact; this row said `Stopped`)
            ("ended", Look::Idle, None, ended, "Ended"),
            ("began, said nothing yet", Look::Idle, None, began, "Started"),
            ("said nothing, nothing known", Look::Idle, None, None, "Idle"),
            // what the feed said once is not what stands now: asked, answered, at work again
            ("asked once, at work now", Look::Working, Some("Running the tests"), Some(FeedKind::Waiting), "Running the tests"),
        ];
        for (state, look, said, latest, words) in table {
            assert_eq!(kin(7, look, said).event(latest).words(), words, "{state}");
        }
        // The dot of a row is the look of its event: what began is at work, as the feed has it, and nothing else changes the colour of a pane.
        let dots = [
            (Event::Asking, Look::Waiting),
            (Event::Failed(None), Look::Error),
            (Event::Finished, Look::Done),
            (Event::Working(None), Look::Working),
            (Event::Started, Look::Working),
            (Event::Stopped, Look::Idle),
            (Event::Idle, Look::Idle),
        ];
        for (event, look) in dots {
            assert_eq!(event.look(), look, "{event:?}");
        }
        // refused: a start that the caps refused is no child's, and is said as the note was put, in the colour of what went wrong
        let refused = Event::Refused("refused: 6 agents already; Settings, Agents".to_string());
        assert_eq!(refused.words(), "refused: 6 agents already; Settings, Agents");
        assert_eq!(refused.look(), Look::Error);
    }

    #[test]
    fn a_row_that_cuts_what_a_pane_is_at_says_all_of_it_when_it_is_rested_on() {
        let tip = |event: Event, said: Option<&str>| row_tip(&event, said);
        // What a pane at work is at is the whole of the row's words: the tip is that and nothing under it (it was none at all).
        let doing = "Writing the settings page and the tests of the page";
        assert_eq!(tip(Event::Working(Some(doing.to_string())), Some(doing)), Some((doing.to_string(), None)));
        // What it said when it finished, or why it failed, stands under what the row says.
        assert_eq!(tip(Event::Finished, Some("Settings page written")), Some(("Done".to_string(), Some("Settings page written".to_string()))));
        assert_eq!(
            tip(Event::Failed(Some("Build failed".to_string())), Some("Build failed")),
            Some(("Failed: Build failed".to_string(), Some("Build failed".to_string())))
        );
        // A pane that asks has its question under its row, and a row with nothing said has nothing to add.
        assert_eq!(tip(Event::Asking, Some("Run the tests first?")), None);
        assert_eq!(tip(Event::Working(None), Some("   ")), None);
        assert_eq!(tip(Event::Idle, None), None);
    }

    #[test]
    fn a_row_of_the_roster_and_a_line_of_the_feed_say_one_fact_in_one_word() {
        // The bar over the Thread and the feed in the Sessions panel are two views of one list of agents: a state has the one word that
        // `activity::state_word` gives it, and what happened to a pane that stands as nothing is said the same in both.
        let pairs = [
            (Event::Asking, FeedKind::Waiting),
            (Event::Failed(None), FeedKind::Failed),
            (Event::Finished, FeedKind::Finished),
            (Event::Started, FeedKind::Started),
            (Event::Stopped, FeedKind::Ended),
        ];
        for (event, kind) in pairs {
            assert_eq!(event.words(), crate::manager::line_words(kind, None), "{event:?} and {kind:?}");
        }
    }

    #[test]
    fn the_panes_with_looks_are_counted_as_the_feed_of_a_manager_counts_them() {
        let count = counted(&[Look::Working, Look::Waiting, Look::Error, Look::Done, Look::Done, Look::Idle]);
        assert_eq!((count.working, count.asking, count.failed, count.done), (1, 1, 1, 2), "a pane that said nothing is not counted");
        assert_eq!(count.words(), "1 working, 1 needs you, 1 failed, 2 done");
        assert_eq!(counted(&[Look::Idle]).panes(), 0);
    }
}

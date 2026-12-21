//! While away: what the Threads did that the person has not looked at, as one short list on the rail's card (`Show what happened while away`, from the palette).
//!
//! It keeps nothing. Each time the card asks, the list is made again from what the window knows now: the roster of the rail (so its scope: the panes of Cursio and the Computers that
//! are open or watched, never an agent that runs outside), the queue of asks, and the two markers of what was seen that the panes already keep (`Pane::attention`, the ring that
//! rings while nobody looks, and the read mark of a Thread, which says how many messages came after the last look). A question that was answered somewhere else, a Computer that
//! was reconnected, an agent that was begun again on another account: each leaves the list the moment the roster stops saying it, because nothing here remembers it.
//!
//! One Thread is one row, whatever number its pane has. What it asks comes first, then what failed, then what finished. A row says which project and which agent it is of, what it
//! asks or said, and for how long; the card is drawn by `rail_ui::runs` and what its buttons do is `shell::while_away`, which asks this module again before it acts and finds a
//! row by what it was drawn with (`Item::id`): a row whose Thread has moved on since is not the row that was pressed.

use crate::rail::{self, Agent, Key, Look};
use crate::runs::Status;
use crate::runs_inbox::{self, Row};
use std::path::{Path, PathBuf};

/// The number the entry has where an agent's pane number would be: no pane has it, and it is below the entry of the runs of the schedules (`runs_inbox::ENTRY`).
pub const AWAY: u32 = rail::UNREACHABLE - 2;

/// What stands between the facts of a line, as the lists of the window have it.
const DOT: &str = " \u{b7} ";

/// The longest line of what a Thread said that is kept for a row: the card cuts it to its width, this only keeps a line of a megabyte out of it.
const LONGEST_LINE: usize = 240;

/// A question that waits for the person, as the queue of asks holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    /// What the question is called by (`waiting::Id`): the same question while it is asked again, another when the Thread asks another.
    pub id: String,
    /// What kind it is, in a word (`Permission`, `Question`).
    pub kind: String,
    pub title: String,
    /// Where the queue puts it among all that wait: what it is to be met in.
    pub order: usize,
}

/// The project that the pane's folder is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// What the window calls it (`Config::project_label`).
    pub label: String,
    pub root: PathBuf,
}

/// A Thread as the window reads it now: one for each pane of the rail.
#[derive(Clone, Debug)]
pub struct Input {
    pub key: Key,
    /// The server that numbered the pane (a server that starts again numbers its panes from the start); none for what a Computer that is not open said.
    pub server: Option<u64>,
    /// Which Thread the pane is in, as its agent knows it.
    pub thread: Option<String>,
    /// The agent that it is (`Claude Code`).
    pub agent: String,
    /// What the person calls the pane or its tab, when that is not the project's name.
    pub name: Option<String>,
    pub project: Option<Project>,
    pub look: Look,
    /// The pane rang while nobody looked and has not been looked at since (`Pane::attention`); true for what a Computer that is not open reports.
    pub unseen: bool,
    /// The person is looking at the pane now.
    pub in_view: bool,
    pub ask: Option<Ask>,
    /// What it says of how it stands, in the words that the rail has for it: its last reply, or why it failed.
    pub said: String,
    /// How many messages of the agent came after the last look at the Thread.
    pub news: usize,
    /// For how many seconds it has stood as it does.
    pub secs: u64,
    /// Muted on the rail or in its tab: it is not told of anywhere, and not here.
    pub muted: bool,
}

/// How a Thread stands that the person has missed, most pressing first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Asks,
    Failed,
    Finished,
}

impl State {
    fn rank(self) -> u8 {
        match self {
            State::Asks => 0,
            State::Failed => 1,
            State::Finished => 2,
        }
    }

    fn status(self) -> Status {
        match self {
            State::Asks => Status::NeedsYou,
            State::Failed => Status::Failed,
            State::Finished => Status::Done,
        }
    }
}

/// One row of the list with what is needed to act on it: where its Thread is and which question it was drawn with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub row: Row,
    pub key: Key,
    pub state: State,
    /// The question that the row shows (`waiting::Id`), none for a row that shows no question.
    pub ask: Option<String>,
    /// Which Thread it is of (`identity`).
    pub identity: String,
    /// How long it has stood so.
    pub secs: u64,
}

impl Item {
    /// What is asked of the person, and answered on the agent's own card.
    pub fn asks(&self) -> bool {
        self.state == State::Asks
    }
}

/// The list, most pressing first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Away {
    pub items: Vec<Item>,
}

/// How the list is worded: what a folder is called under the home folder, and whether what is private is hidden (a screen that is shared).
pub struct Options<'a> {
    pub home: Option<&'a Path>,
    pub hide_private: bool,
}

/// Which Thread a pane is in, whatever number it has: the Thread that its agent names on its Computer, else the pane under the server that numbered it. Two panes that are the same
/// Thread (one that was carried to another pane) are one.
pub fn identity(input: &Input) -> String {
    let machine = input.key.0.as_deref().unwrap_or("");
    match &input.thread {
        // The digit says which of the two it is, so that a pane's number can never be taken for a Thread's name.
        Some(thread) => format!("{machine}\u{1}1\u{1}{thread}"),
        None => format!("{machine}\u{1}2\u{1}{}\u{1}{}", input.server.unwrap_or(0), input.key.1),
    }
}

/// How the Thread stands for the list, or none when there is nothing to tell the person of it: a question is told while it is asked unless the person is looking at it; what failed
/// or finished is told when nobody has looked since.
pub fn state_of(input: &Input) -> Option<State> {
    if input.muted || input.in_view {
        return None;
    }
    // What the queue says is what asks: a pane that says `waiting` and is not in it was answered somewhere, or its question was taken back.
    if input.ask.is_some() {
        return Some(State::Asks);
    }
    if !input.unseen {
        return None;
    }
    match input.look {
        Look::Error => Some(State::Failed),
        Look::Done => Some(State::Finished),
        _ => None,
    }
}

/// What a row is called by in a press: the Thread, how it stands, the question and what it said. A row that was drawn for one state of a Thread is not found once the Thread has moved on.
pub fn id_of(identity: &str, state: State, ask: Option<&str>, said: &str, news: usize) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    (identity, state, ask, said, news).hash(&mut hash);
    hash.finish()
}

/// Which of two panes that are one Thread stands for it: what asks over what failed over what finished, and then the one that has stood so for the least.
fn stands_for(input: &Input, state: State, held: &Input, held_state: State) -> bool {
    let order = |input: &Input| input.ask.as_ref().map_or(0, |ask| ask.order);
    (state.rank(), order(input), input.secs) < (held_state.rank(), order(held), held.secs)
}

/// The list: a row for each Thread that has something to tell, the questions first in the order of the queue, then what failed, then what finished, each the newest first.
pub fn list(inputs: &[Input], options: &Options<'_>) -> Away {
    let mut chosen: Vec<(String, &Input, State)> = Vec::new();
    for input in inputs {
        let Some(state) = state_of(input) else {
            continue;
        };
        let who = identity(input);
        match chosen.iter_mut().find(|(one, ..)| *one == who) {
            Some(held) => {
                if stands_for(input, state, held.1, held.2) {
                    *held = (who, input, state);
                }
            }
            None => chosen.push((who, input, state)),
        }
    }
    chosen.sort_by_key(|(_, input, state)| (state.rank(), input.ask.as_ref().map_or(0, |ask| ask.order), input.secs));
    let told = crate::projects::told_by(&chosen, options.home, |(_, input, _)| {
        input.project.as_ref().map(|project| crate::projects::Named { label: &project.label, root: &project.root, computer: input.key.0.as_deref() })
    });
    let items = chosen
        .iter()
        .zip(told)
        .map(|((identity, input, state), told)| item_of(identity, input, *state, told.as_deref(), options.hide_private))
        .collect();
    Away { items }
}

fn item_of(identity: &str, input: &Input, state: State, told: Option<&str>, hide_private: bool) -> Item {
    let ask = input.ask.as_ref().filter(|_| state == State::Asks);
    let id = id_of(identity, state, ask.map(|ask| ask.id.as_str()), &input.said, input.news);
    let words = |text: String| if hide_private { crate::privacy::hide_emails(&text).into_owned() } else { text };
    let row = Row {
        machine: input.key.0.clone(),
        run: id,
        title: words(title_of(input, told)),
        status: state.status(),
        reason: words(reason_of(input, state)),
        when: words(when_of(input, state)),
        seats: Vec::new(),
    };
    Item { row, key: input.key.clone(), state, ask: ask.map(|ask| ask.id.clone()), identity: identity.to_string(), secs: input.secs }
}

/// What the Thread is called in the list: what the person calls it and the project that it is in (told from another of the same name by `projects::told_by`), else the agent.
fn title_of(input: &Input, told: Option<&str>) -> String {
    let project = input.project.as_ref().map(|project| crate::projects::with_place(&project.label, told));
    match (input.name.as_deref().map(str::trim).filter(|name| !name.is_empty()), project) {
        (Some(name), Some(project)) => format!("{name}{DOT}{project}"),
        (Some(name), None) => name.to_string(),
        (None, Some(project)) => project,
        (None, None) => input.agent.clone(),
    }
}

/// The first line that has anything in it, cut to a length that a line of the card can be made from.
fn first_line(text: &str) -> &str {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    crate::graphemes::head(line, LONGEST_LINE)
}

/// What is asked, what went wrong or what was said, in one line.
fn reason_of(input: &Input, state: State) -> String {
    match state {
        State::Asks => match input.ask.as_ref() {
            Some(ask) if !first_line(&ask.title).is_empty() => format!("{}: {}", ask.kind, first_line(&ask.title)),
            _ => tr!("It waits for your answer").to_string(),
        },
        State::Failed => Some(first_line(&input.said)).filter(|line| !line.is_empty()).map_or_else(|| tr!("It did not finish").to_string(), str::to_string),
        State::Finished => Some(first_line(&input.said)).filter(|line| !line.is_empty()).map_or_else(|| tr!("It finished").to_string(), str::to_string),
    }
}

/// Which agent, since when, on which Computer, and what came that was not read.
fn when_of(input: &Input, state: State) -> String {
    let ago = crate::elapsed::ago(input.secs);
    let since = match state {
        State::Asks => tr_f!("asked {ago}", ago = ago),
        State::Failed => tr_f!("failed {ago}", ago = ago),
        State::Finished => tr_f!("finished {ago}", ago = ago),
    };
    let mut parts = vec![input.agent.clone(), since];
    parts.extend(input.key.0.clone());
    if input.news > 0 {
        parts.push(tr_n!(input.news, "{n} new message", "{n} new messages"));
    }
    parts.join(DOT)
}

impl Away {
    pub fn rows(&self) -> Vec<Row> {
        self.items.iter().map(|item| item.row.clone()).collect()
    }

    /// The row that a press was drawn for, if its Thread still stands as it did.
    pub fn find(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|item| item.row.run == id)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// The entry that stands for the list on the rail while its card is open. It is no agent and has no pane, and it says nothing at its corner: the list is what the card is for, and
/// the counts of the rail are of the agents.
pub fn entry(away: &Away) -> Option<Agent> {
    let rows = away.rows();
    if rows.is_empty() {
        return None;
    }
    Some(Agent {
        key: (None, AWAY),
        name: tr!("While away").to_string(),
        seat: None,
        place: None,
        look: Look::Idle,
        message: Some(runs_inbox::summary(&rows)),
        task: None,
        activity: None,
        for_secs: away.items.iter().map(|item| item.secs).min().unwrap_or(0),
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    })
}

/// What the rail says when there is nothing to tell.
pub fn nothing_words() -> String {
    tr!("Nothing happened in your Threads while you were away").to_string()
}

/// What the rail says when a press found its row changed: the list is shown as it is now.
pub fn changed_words() -> String {
    tr!("That Thread has changed since the list was shown").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(pane: u32, look: Look) -> Input {
        Input {
            key: (None, pane),
            server: Some(1),
            thread: Some(format!("thread-{pane}")),
            agent: "Claude Code".into(),
            name: None,
            project: Some(Project { label: "api".into(), root: PathBuf::from(format!("/w/{pane}/api")) }),
            look,
            unseen: true,
            in_view: false,
            ask: None,
            said: String::new(),
            news: 0,
            secs: 60,
            muted: false,
        }
    }

    fn asking(pane: u32, id: &str, title: &str, order: usize) -> Input {
        Input { ask: Some(Ask { id: id.into(), kind: "Permission".into(), title: title.into(), order }), ..input(pane, Look::Waiting) }
    }

    fn options() -> Options<'static> {
        Options { home: Some(Path::new("/Users/me")), hide_private: false }
    }

    fn panes(away: &Away) -> Vec<u32> {
        away.items.iter().map(|item| item.key.1).collect()
    }

    #[test]
    fn the_entry_has_a_number_that_no_pane_and_no_other_entry_has() {
        const { assert!(AWAY < runs_inbox::ENTRY) };
        const { assert!(AWAY > crate::wire::LAUNCHED_FROM) };
        const { assert!(AWAY < crate::workspace::elsewhere::FIRST) };
        assert!(!crate::workspace::elsewhere::is_elsewhere(AWAY));
    }

    #[test]
    fn what_asks_comes_first_then_what_failed_then_what_finished_each_the_newest_first() {
        let mut done_old = input(1, Look::Done);
        done_old.secs = 900;
        let mut done_new = input(2, Look::Done);
        done_new.secs = 30;
        let mut failed = input(3, Look::Error);
        failed.secs = 400;
        let mut late = asking(4, "4:4#1", "cargo", 1);
        late.secs = 20;
        let early = asking(5, "5:5#1", "rm", 0);
        let away = list(&[done_old, done_new, failed, late, early], &options());
        assert_eq!(panes(&away), [5, 4, 3, 2, 1], "the queue's order for the questions, then failures, then the finished ones newest first");
        // The shared run label can say “Said” for a completed reply. Check what all five cards do.
        let states: Vec<_> = away.items.iter().map(|item| (item.row.status, item.row.look(), item.asks())).collect();
        assert_eq!(states, [
            (Status::NeedsYou, Look::Waiting, true),
            (Status::NeedsYou, Look::Waiting, true),
            (Status::Failed, Look::Error, false),
            (Status::Done, Look::Done, false),
            (Status::Done, Look::Done, false),
        ]);
    }

    #[test]
    fn a_thread_that_was_looked_at_is_not_missed_but_a_question_stays_until_it_is_answered() {
        let seen = Input { unseen: false, ..input(1, Look::Done) };
        let working = input(2, Look::Working);
        let quiet = input(3, Look::Idle);
        let mut asks = asking(4, "4:4#1", "cargo", 0);
        asks.unseen = false;
        assert_eq!(panes(&list(&[seen, working, quiet, asks], &options())), [4]);
    }

    #[test]
    fn what_the_person_is_looking_at_is_not_missed() {
        let mut here = asking(1, "1:1#1", "cargo", 0);
        here.in_view = true;
        let mut done = input(2, Look::Done);
        done.in_view = true;
        assert!(list(&[here, done], &options()).is_empty());
    }

    #[test]
    fn a_pane_that_says_it_waits_but_is_not_in_the_queue_is_not_listed() {
        // The question was answered elsewhere (in the Thread, on another Computer): the queue let go of it, and so the list does.
        let stale = Input { unseen: true, ..input(1, Look::Waiting) };
        assert!(list(&[stale], &options()).is_empty());
    }

    #[test]
    fn a_muted_thread_is_left_out_even_when_it_asks() {
        let mut asks = asking(1, "1:1#1", "cargo", 0);
        asks.muted = true;
        let failed = Input { muted: true, ..input(2, Look::Error) };
        assert!(list(&[asks, failed], &options()).is_empty());
    }

    #[test]
    fn one_thread_in_two_panes_is_one_row_that_has_the_question_it_asks() {
        let mut moved = input(1, Look::Done);
        moved.thread = Some("same".into());
        moved.secs = 10;
        let mut asks = asking(2, "2:2#4", "cargo", 0);
        asks.thread = Some("same".into());
        asks.secs = 500;
        let away = list(&[moved, asks], &options());
        assert_eq!(away.items.len(), 1);
        assert_eq!((away.items[0].key.1, away.items[0].state), (2, State::Asks), "what is not answered stands for the Thread, however old");
    }

    #[test]
    fn of_two_panes_that_are_one_thread_and_both_finished_the_newer_stands_for_it() {
        let mut old = input(1, Look::Done);
        old.thread = Some("same".into());
        old.secs = 700;
        let mut new = input(2, Look::Done);
        new.thread = Some("same".into());
        new.secs = 5;
        assert_eq!(panes(&list(&[old.clone(), new.clone()], &options())), [2]);
        assert_eq!(panes(&list(&[new, old], &options())), [2], "whichever is read first");
    }

    #[test]
    fn a_pane_number_is_a_thread_only_under_the_server_that_numbered_it() {
        let first = Input { thread: None, server: Some(1), ..input(7, Look::Done) };
        let restarted = Input { thread: None, server: Some(2), ..input(7, Look::Done) };
        let same = Input { thread: None, server: Some(1), secs: 3, ..input(7, Look::Done) };
        assert_eq!(list(&[first.clone(), restarted], &options()).items.len(), 2, "the server began again: pane 7 is another pane");
        assert_eq!(list(&[first, same], &options()).items.len(), 1);
        let there = Input { key: (Some("devbox".into()), 7), thread: None, ..input(7, Look::Done) };
        let here = Input { thread: None, ..input(7, Look::Done) };
        assert_eq!(list(&[there, here], &options()).items.len(), 2, "pane 7 of another Computer is another Thread");
    }

    #[test]
    fn two_projects_called_alike_are_told_apart_and_one_that_is_alone_is_not() {
        let mut one = input(1, Look::Done);
        one.project = Some(Project { label: "app".into(), root: PathBuf::from("/Users/me/work/app") });
        let mut two = input(2, Look::Done);
        two.project = Some(Project { label: "app".into(), root: PathBuf::from("/Users/me/home/app") });
        let mut alone = input(3, Look::Done);
        alone.project = Some(Project { label: "docs".into(), root: PathBuf::from("/Users/me/work/docs") });
        let away = list(&[one, two, alone], &options());
        let titles: Vec<&str> = away.items.iter().map(|item| item.row.title.as_str()).collect();
        assert_eq!(titles.len(), 3);
        assert!(titles.contains(&"app \u{b7} work") && titles.contains(&"app \u{b7} home"), "{titles:?}");
        assert!(titles.contains(&"docs"), "{titles:?}");
    }

    #[test]
    fn two_projects_called_alike_on_two_computers_are_told_by_the_computer() {
        let here = input(1, Look::Done);
        let there = Input { key: (Some("devbox".into()), 1), ..input(1, Look::Done) };
        let away = list(&[here, there], &options());
        let titles: Vec<&str> = away.items.iter().map(|item| item.row.title.as_str()).collect();
        assert!(titles.contains(&"api") && titles.contains(&"api \u{b7} devbox"), "{titles:?}");
        assert!(away.items.iter().any(|item| item.row.when.ends_with("devbox")), "the row of the other Computer says whose it is");
    }

    #[test]
    fn a_row_says_the_name_the_project_the_agent_and_for_how_long() {
        let mut asks = asking(1, "1:1#1", "cargo test\nsecond line", 0);
        asks.name = Some("billing fix".into());
        asks.secs = 190;
        asks.news = 3;
        let row = &list(&[asks], &options()).items[0].row;
        assert_eq!(row.title, "billing fix \u{b7} api");
        assert_eq!(row.reason, "Permission: cargo test");
        assert_eq!(row.when, "Claude Code \u{b7} asked 3m ago \u{b7} 3 new messages");
        let mut done = input(2, Look::Done);
        done.said = "\n  All the tests pass.\nMore.".into();
        done.news = 1;
        let row = &list(&[done], &options()).items[0].row;
        assert_eq!((row.title.as_str(), row.reason.as_str()), ("api", "All the tests pass."));
        assert_eq!(row.when, "Claude Code \u{b7} finished 1m ago \u{b7} 1 new message");
    }

    #[test]
    fn a_thread_that_said_nothing_says_what_it_comes_to() {
        let mut bare = input(1, Look::Error);
        bare.project = None;
        let row = &list(&[bare], &options()).items[0].row;
        assert_eq!((row.title.as_str(), row.reason.as_str()), ("Claude Code", "It did not finish"), "no project and no name: the agent");
        let mut asks = asking(2, "2:2#1", "", 0);
        asks.project = None;
        assert_eq!(list(&[asks], &options()).items[0].row.reason, "It waits for your answer");
    }

    #[test]
    fn an_email_is_hidden_from_a_screen_that_is_shared_and_only_then() {
        let mut done = input(1, Look::Done);
        done.name = Some("mail ann@example.com".into());
        done.said = "Sent it to bob@example.com".into();
        let shown = list(&[done.clone()], &options()).items[0].row.clone();
        assert!(shown.title.contains("ann@example.com") && shown.reason.contains("bob@example.com"));
        let hidden = list(&[done], &Options { home: None, hide_private: true }).items[0].row.clone();
        for text in [&hidden.title, &hidden.reason, &hidden.when] {
            assert!(!text.contains("@example.com"), "{text}");
        }
    }

    #[test]
    fn a_row_is_found_by_what_it_was_drawn_with_and_not_after_its_thread_moved_on() {
        let asks = asking(1, "1:1#1", "cargo", 0);
        let drawn = list(std::slice::from_ref(&asks), &options());
        let id = drawn.items[0].row.run;
        assert!(drawn.find(id).is_some());
        assert_eq!(list(std::slice::from_ref(&asks), &options()).items[0].row.run, id, "the same Thread in the same state is the same row, drawn again");
        // It asks something else: the same pane, another question.
        let again = asking(1, "1:1#2", "cargo", 0);
        assert!(list(&[again], &options()).find(id).is_none(), "a press on the old question finds nothing");
        // It was answered and went on to finish.
        let finished = Input { thread: asks.thread.clone(), ..input(1, Look::Done) };
        assert!(list(&[finished], &options()).find(id).is_none());
        // More came after the row was drawn.
        let more = Input { news: 2, ..input(1, Look::Done) };
        let before = list(&[input(1, Look::Done)], &options()).items[0].row.run;
        assert_ne!(list(&[more], &options()).items[0].row.run, before);
    }

    #[test]
    fn a_question_is_not_one_that_can_be_marked_read() {
        let away = list(&[asking(1, "1:1#1", "cargo", 0), input(2, Look::Done)], &options());
        assert!(away.items[0].asks() && !away.items[0].row.can_be_read());
        assert!(!away.items[1].asks() && away.items[1].row.can_be_read());
    }

    #[test]
    fn the_entry_counts_what_the_list_says_and_has_no_look_of_its_own() {
        let away = list(&[asking(1, "1:1#1", "cargo", 0), input(2, Look::Error), input(3, Look::Done), input(4, Look::Done)], &options());
        let entry = entry(&away).expect("there is a list");
        assert_eq!(entry.key, (None, AWAY));
        assert_eq!(entry.look, Look::Idle, "it must not count among the agents that ask");
        assert_eq!(entry.message, Some(format!("{}, 1 failed, 2 done", crate::manager::needs_you_words(1))));
        assert!(!entry.is_gone() && entry.outside.is_none());
        assert!(super::entry(&Away::default()).is_none(), "nothing to tell, no entry");
    }

    /// Ten Threads that the rail has something to say of: two ask (the one that has stood longer is second in the queue), two failed, three finished (two of them are one Thread that was carried
    /// to another pane), and three that are nothing to tell (at work, looked at, and one that says it waits while the queue holds nothing of it).
    fn ten_notices() -> Vec<Input> {
        let mut leave = asking(1, "1:1#1", "cargo test", 0);
        leave.secs = 20;
        let mut name = Input { ask: Some(Ask { id: "2:2#2".into(), kind: "Question".into(), title: "Which name?".into(), order: 1 }), ..input(2, Look::Waiting) };
        name.secs = 500;
        let mut failed_old = input(3, Look::Error);
        failed_old.secs = 400;
        failed_old.said = "rate limited".into();
        let mut failed_new = input(4, Look::Error);
        failed_new.secs = 90;
        let mut finished_old = input(5, Look::Done);
        finished_old.secs = 900;
        let mut finished_new = input(6, Look::Done);
        finished_new.secs = 30;
        // The Thread of pane 5, carried to pane 7 and finished again there since.
        let mut carried = input(7, Look::Done);
        carried.thread = finished_old.thread.clone();
        carried.secs = 10;
        let working = input(8, Look::Working);
        let looked_at = Input { unseen: false, ..input(9, Look::Done) };
        // It says that it waits, and the queue holds nothing of it: what it asked was answered somewhere else.
        let stale = input(10, Look::Waiting);
        vec![leave, name, failed_old, failed_new, finished_old, finished_new, carried, working, looked_at, stale]
    }

    /// How many rows ask, failed and finished: what the head of the card counts (`runs_inbox::summary`).
    fn looks_of(away: &Away) -> [usize; 3] {
        let rows = away.rows();
        [Look::Waiting, Look::Error, Look::Done].map(|look| rows.iter().filter(|row| row.look() == look).count())
    }

    #[test]
    fn ten_notices_are_one_row_for_each_thread_with_the_questions_first_in_the_order_of_the_queue() {
        let away = list(&ten_notices(), &options());
        assert_eq!(panes(&away), [1, 2, 4, 3, 7, 6], "the queue's order for the questions whatever their age, then what failed and what finished, each the newest first");
        assert_eq!(
            away.items.iter().map(|item| item.state).collect::<Vec<_>>(),
            [State::Asks, State::Asks, State::Failed, State::Failed, State::Finished, State::Finished]
        );
        let threads: std::collections::HashSet<&str> = away.items.iter().map(|item| item.identity.as_str()).collect();
        let rows: std::collections::HashSet<u64> = away.items.iter().map(|item| item.row.run).collect();
        assert_eq!((threads.len(), rows.len()), (6, 6), "a row for each Thread, each called by a number of its own");
        assert!(away.items.iter().all(|item| item.key.1 != 5), "pane 5 and pane 7 are one Thread: the pane that finished the more lately stands for it and is its only row");
        // What the head of the card counts is the rows that are drawn, and not the ten panes.
        assert!(entry(&away).is_some(), "the list has its entry on the rail");
        assert_eq!(looks_of(&away), [2, 2, 2], "two ask, two failed, two finished");
        // However the rail happens to list its panes, the list is the same.
        let mut reversed = ten_notices();
        reversed.reverse();
        assert_eq!(list(&reversed, &options()), away, "the order that the panes are read in changes nothing");
    }

    #[test]
    fn a_question_that_was_answered_stays_off_the_list_through_a_late_word_and_the_next_question_is_a_row_of_its_own() {
        let drawn = list(&ten_notices(), &options());
        let first = drawn.items[0].row.run;
        assert_eq!((drawn.items[0].key.1, drawn.items[0].state), (1, State::Asks));

        // The question of pane 1 is answered in its Thread: the queue lets go of it, the Thread is at work again, and the question behind it moves up.
        let mut inputs = ten_notices();
        inputs[0] = Input { ask: None, ..input(1, Look::Working) };
        inputs[1].ask.as_mut().expect("pane 2 asks").order = 0;
        let answered = list(&inputs, &options());
        assert_eq!(panes(&answered), [2, 4, 3, 7, 6], "an answered question is not on the list");
        assert!(answered.find(first).is_none(), "and a press on the row that was drawn for it finds nothing");

        // A late word that the Thread waits (what it sent before it was answered) is no question: the queue holds nothing of it, and what the queue says is what asks.
        inputs[0] = Input { ask: None, ..input(1, Look::Waiting) };
        assert_eq!(list(&inputs, &options()), answered, "a late word changes nothing on the list");

        // Another Thread asks: its question is the last of the queue, so its row comes after the one that has waited longer.
        inputs.push(Input { secs: 5, ..asking(11, "11:11#3", "npm install", 1) });
        let next = list(&inputs, &options());
        assert_eq!(panes(&next), [2, 11, 4, 3, 7, 6]);
        assert!(next.find(first).is_none());

        // The first Thread asks again, and what it asks is a new question: one row for the Thread, and not the row that was drawn for the question before.
        inputs[0] = asking(1, "1:1#4", "cargo test", 2);
        let again = list(&inputs, &options());
        assert_eq!(panes(&again), [2, 11, 1, 4, 3, 7, 6]);
        let now = again.items.iter().find(|item| item.key.1 == 1).expect("pane 1 asks again");
        assert_eq!(now.ask.as_deref(), Some("1:1#4"), "the row knows which question it was drawn with");
        assert_ne!(now.row.run, first, "it is another row than the one that was drawn for the question before");
        assert!(again.find(first).is_none(), "so a press that was meant for the first question opens nothing");
        assert!(again.find(now.row.run).is_some());
        assert_eq!(looks_of(&again), [3, 2, 2], "three ask now, and what failed and finished is as it was");
    }
}

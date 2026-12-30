//! What the space of an assistant shows, as plain data: Today, Tasks, Memory, History and the conversations, made from what the records say and from nothing else.
//!
//! The space is where a person lands on an assistant, in place of the assistant's Thread. Every line of it is read from the records of that one assistant in that one Project (its tasks, its
//! decisions, its background runs and the ties of its conversations), and says where a press on it leads (`Go`). The window checks the tie again at the press, so a line that has gone stale
//! leads nowhere and says so. What has no record says so in words of its own (`empty_words`): nothing is filled in to make a section look full, and nothing is worded as the assistant's own
//! voice, because no model was asked for any of it.
//!
//! Nothing here draws, asks a window, reads a disk or starts an agent: the window gives the facts (`Facts`) and the Thread draws what comes back (`Space`).

use crate::assistant_memory::record::{Decision, State as Said};
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistant_tasks::record::Operation;
use crate::assistant_tasks::replaced::superseded;
use crate::assistants::agent::Part;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::Assistant;
use crate::zone::Zone;

pub mod messages;
pub(crate) mod look_around;
pub(crate) mod activity;

/// The most tasks, notes and events that a tab keeps. What is past it is not drawn, and the count of the Tasks tab is the count of what is drawn.
pub const MOST: usize = 100;
/// The most lines that Today shows.
pub const MOST_TODAY: usize = 4;
/// The most decisions that the Overview pins.
pub const MOST_PINNED: usize = 3;
/// The most conversations that the Overview lists.
pub const MOST_CHATS: usize = 4;

/// The four tabs of the space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Overview,
    Tasks,
    Memory,
    History,
}

impl Tab {
    /// In the order that the tabs stand.
    pub const ALL: [Tab; 4] = [Tab::Overview, Tab::Tasks, Tab::Memory, Tab::History];

    /// What is kept of the tab between runs, and what a name in a script says.
    pub fn key(self) -> &'static str {
        match self {
            Tab::Overview => "overview",
            Tab::Tasks => "tasks",
            Tab::Memory => "memory",
            Tab::History => "history",
        }
    }

    /// The tab that `text` is the key of; none for a key that this build does not know, which is the first tab and nothing else.
    pub fn parse(text: &str) -> Option<Tab> {
        Tab::ALL.into_iter().find(|tab| tab.key() == text.trim())
    }

    pub fn words(self) -> &'static str {
        match self {
            Tab::Overview => tr!("Overview"),
            Tab::Tasks => tr!("Tasks"),
            Tab::Memory => tr!("Memory"),
            Tab::History => tr!("History"),
        }
    }
}

/// How a person left the page of an assistant: the tab that was open, and whether they had gone on into a conversation (`away`) instead of staying on the page. The window keeps it for each assistant,
/// so that the page comes back as it was left, after another tab was in front and after Cursio was started again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub tab: Tab,
    pub away: bool,
}

impl View {
    /// What is kept of it: the tab's key, and `+away` after it where the person was in a Thread.
    pub fn kept(self) -> String {
        let key = self.tab.key();
        if self.away { format!("{key}+away") } else { key.to_string() }
    }

    /// The view that `text` was kept as: a tab that this build does not know is the first tab, and anything after the key other than `away` is nothing.
    pub fn read(text: &str) -> View {
        let mut words = text.trim().split('+');
        let tab = words.next().and_then(Tab::parse).unwrap_or_default();
        View { tab, away: words.next() == Some("away") }
    }
}

/// What a task that waits for the person waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// A yes to the work that was written down and not started: the card stands over the field of the assistant's Thread.
    Yes,
    /// An answer to a question that the Thread doing the work asked: it is asked in that Thread.
    Answer,
    /// What became of a start or a stop that cannot be proven: the card that asks it stands over the field of the assistant's Thread.
    Say,
}

/// How a task stands for the person who reads the list, in a few words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    NeedsYou(Need),
    Working,
    Blocked,
    Failed,
    Done,
    Stopped,
}

impl Stand {
    /// How `task` stands, from the place it is in and how it ended (see `assistant_tasks::phase`).
    pub fn of(task: &Operation) -> Stand {
        match (task.phase, task.outcome) {
            (Phase::Proposed, _) => Stand::NeedsYou(Need::Yes),
            (Phase::NeedsAnswer, _) => Stand::NeedsYou(Need::Answer),
            (Phase::Uncertain, _) => Stand::NeedsYou(Need::Say),
            // A refused start leaves the offer on screen for a fresh decision. No worker took it (Tasks::start_refused).
            (Phase::Waiting, _) if task.start.is_none() && task.note.is_some() => Stand::NeedsYou(Need::Yes),
            (Phase::Waiting | Phase::Running, _) => Stand::Working,
            (Phase::Interrupted, _) => Stand::Stopped,
            (Phase::Ended, Some(Outcome::Done)) => Stand::Done,
            (Phase::Ended, Some(Outcome::Blocked)) => Stand::Blocked,
            (Phase::Ended, Some(Outcome::Failed)) => Stand::Failed,
            (Phase::Ended, _) => Stand::Stopped,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Stand::NeedsYou(_) => tr!("Needs you"),
            Stand::Working => tr!("Working"),
            Stand::Blocked => tr!("Blocked"),
            Stand::Failed => tr!("Failed"),
            Stand::Done => tr!("Done"),
            Stand::Stopped => tr!("Stopped"),
        }
    }

    /// Whether the person has something to do for it.
    pub fn asks_you(self) -> bool {
        matches!(self, Stand::NeedsYou(_))
    }

    /// The order of a list of tasks: what asks something of the person comes first, then what could not go on, what goes, what failed, what is done and what was stopped.
    fn rank(self) -> u8 {
        match self {
            Stand::NeedsYou(_) => 0,
            Stand::Blocked => 1,
            Stand::Working => 2,
            Stand::Failed => 3,
            Stand::Done => 4,
            Stand::Stopped => 5,
        }
    }

    fn ink(self) -> Ink {
        match self {
            Stand::NeedsYou(_) | Stand::Blocked => Ink::Warn,
            Stand::Failed => Ink::Bad,
            Stand::Done => Ink::Good,
            Stand::Working | Stand::Stopped => Ink::Quiet,
        }
    }
}

/// How a word of the space is inked: the Thread turns it into a colour of the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Quiet,
    Good,
    Warn,
    Bad,
}

/// Where a press on a line leads. The window reads the record again at the press: a line is only a way to it, never the proof that it is still there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    /// The task, by its id: its question, its card or its result, wherever it stands now.
    Task(String),
    TaskFiles { key: String, stamp: String },
    TaskThread { key: String, stamp: String, source: bool },
    TaskReport { key: String, stamp: String, details: bool },
    Background(crate::assistant_triggers::record::TriggerId),
    /// The conversation of a binding, by its id.
    Conversation(String),
    Message(crate::assistant_space::messages::Target),
    /// The card of the decisions.
    Decisions,
    Decision { key: String, revision: u64 },
    /// A line that records something and leads nowhere: it was only told.
    Nowhere,
}

/// One task, as a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub key: String,
    pub title: String,
    pub stand: Stand,
    pub executor: String,
    pub caller: Option<String>,
    /// When it last changed, in seconds since 1970.
    pub at: u64,
    pub go: Go,
}

impl Item {
    pub fn ink(&self) -> Ink {
        self.stand.ink()
    }
}

/// One decision of the assistant in the Project: words that were put forward, or that the person said yes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub key: String,
    pub words: String,
    /// Put forward and not said yes to: it is shown and given to no work.
    pub waits: bool,
    pub required: bool,
    pub at: u64,
}

/// One conversation of the assistant, as the window found it: tied to the assistant, in a Project it may be used in, on an agent that can go back to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    /// The binding that ties it, by its id.
    pub binding: String,
    /// The live name of this Thread, or its title in Sessions when available.
    pub title: String,
    pub project: String,
    pub agent: String,
    /// When it was last written to, in seconds since 1970, where the list of Sessions says so.
    pub at: Option<u64>,
    /// It is the conversation of the Thread that the space stands in.
    pub here: bool,
    /// The tie of the conversation was ended (the assistant began another): it can still be read, as a Thread of its own.
    pub retired: bool,
}

/// One run of background work, as the window words it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    pub trigger: Option<crate::assistant_triggers::record::TriggerId>,
    pub key: String,
    pub at: i64,
    pub what: String,
    pub how: String,
    pub ink: Ink,
}

/// One line of the history: what happened, when, and where a press leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub key: String,
    pub at: u64,
    pub what: String,
    pub how: String,
    pub ink: Ink,
    pub go: Go,
}

/// The first part of the Overview: what is going on today, in the counts of the records.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Today {
    pub line: String,
    pub items: Vec<Item>,
}

/// Everything that the space draws, for one assistant in one Project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Space {
    pub assistant: String,
    pub name: String,
    /// What it is for, in the few words that its person gave it; empty where they gave none.
    pub role: String,
    /// The Project, as the window names it; empty where it is not one.
    pub project: String,
    /// Saved conversation defaults, independent of the model running in a bound Thread.
    pub talk_agent: String,
    pub talk_model: Option<String>,
    pub has_rules: bool,
    /// The picture that stands for it (`avatar_of`).
    pub avatar: &'static str,
    pub today: Today,
    pub tasks: Vec<Item>,
    pub older_tasks: Vec<Item>,
    pub(crate) stoppable: std::collections::BTreeSet<String>,
    pub(crate) quiet_tasks: std::collections::HashSet<String>,
    pub transfers: std::collections::HashMap<String, crate::chat_ui::Transfer>,
    pub reports: std::collections::HashMap<String, String>,
    pub receipts: std::collections::HashMap<String, String>,
    pub(crate) memory_hits: crate::assistant_find::history::Memory,
    pub older_activity: Vec<Event>,
    pub notes: Vec<Note>,
    pub review_status: String,
    pub review_preview: Option<String>,
    pub chats: Vec<Chat>,
    pub events: Vec<Event>,
}

impl Space {
    /// The decisions that the Overview pins: the ones that were said yes to, the newest first.
    pub fn pinned(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(|note| !note.waits).take(MOST_PINNED)
    }

    /// The count that the Tasks tab says: the tasks that it shows.
    pub fn task_count(&self) -> usize {
        self.tasks.len()
    }
}

/// What the window knows, handed over for one assistant in one Project: the records as they are now, and the words and ties that only the window has.
pub struct Facts<'a> {
    pub assistant: &'a Assistant,
    pub project: &'a ProjectId,
    /// How the window names the Project; empty where it has no name for it.
    pub project_label: String,
    pub tasks: &'a [Operation],
    pub decisions: &'a [Decision],
    /// What the background work of the assistant did, as the window words it.
    pub runs: Vec<Ran>,
    /// The conversations that the window found tied and allowed (`Workspace::assistant_chats`).
    pub chats: Vec<Chat>,
    /// Seconds since 1970.
    pub now: u64,
    pub zone: &'a Zone,
}

/// The picture of an assistant, where nobody has chosen one: one of the marks that a pane can have, taken by its id, so that the same assistant has the same picture in the list, in its own space
/// and over the field of its Thread, and another assistant most likely has another.
pub fn avatar_of(id: &AssistantId) -> &'static str {
    const FACES: [&str; 7] = ["bot", "sparkles", "brain", "ghost", "star", "heart", "flame"];
    let spread = id.as_str().bytes().rev().take(8).fold(0usize, |sum, byte| sum.wrapping_mul(31).wrapping_add(usize::from(byte)));
    let key = FACES[spread % FACES.len()];
    crate::mark::GLYPHS.iter().find(|(name, _)| *name == key).map_or(crate::mark::GLYPHS[0].1, |(_, path)| *path)
}

/// What a tab, or a part of the Overview, says when the records have nothing for it.
pub fn empty_words(tab: Tab) -> &'static str {
    match tab {
        Tab::Overview => tr!("Nothing yet. What it does for you will show here."),
        Tab::Tasks => tr!("No tasks yet. Work that it hands to another agent shows here."),
        Tab::Memory => tr!("It remembers nothing yet. The rules you approve show here."),
        Tab::History => tr!("Nothing has happened yet."),
    }
}

fn title_of(task: &Operation) -> String {
    let title = crate::chat_restart::displayed_user_text(task.title.trim()).trim();
    if title.is_empty() || title == task.id.as_str() || title == task.caller.thread || crate::acp::begins_with_the_note(title) {
        tr!("A task without a name").to_string()
    } else {
        crate::graphemes::on_one_line(title).into_owned()
    }
}

fn worker_name(task: &Operation) -> String {
    crate::vendors::by_key(&task.executor.agent).map_or_else(String::new, |id| id.spec().display_name.to_owned())
}

/// Keep the worker and the originating Thread visible when tasks share a title.
fn context(task: &Operation, names: &std::collections::HashMap<&str, &str>) -> String {
    let mut parts = Vec::new();
    if matches!(task.origin, crate::assistant_tasks::record::Origin::Scheduled { .. }) {
        parts.push(tr!("Automation").to_owned());
    }
    if let Ok(queue) = task.carry() && !queue.is_empty() {
        parts.push(format!("{} · {}", tr!("Queued"), queue.len()));
    }
    if task.access == crate::assistant_tasks::record::Access::Edit && task.is_settled() && task.place.is_some()
        && let Some(proof) = crate::assistant_tasks::evidence::saved::Proof::read(task)
        && proof.files > 0 {
        let label = if proof.returned(task) {
            tr!("Applied to Project")
        } else {
            match proof.reviewed(task) {
                Some(false) => tr!("Review declined"),
                Some(true) => tr!("Review approved"),
                None => tr!("Worktree"),
            }
        };
        parts.push(label.to_string());
    }
    let worker = worker_name(task);
    if !worker.is_empty() {
        parts.push(worker);
    }
    if let Some(name) = task.caller.binding.as_ref().and_then(|id| names.get(id.as_str())) && *name != tr!("Thread") {
        parts.push(crate::graphemes::head(name, 60).to_string());
    }
    parts.join(" · ")
}

fn status(task: &Operation) -> &'static str {
    match task.phase {
        Phase::Interrupted => tr!("Interrupted"),
        Phase::Proposed => tr!("Needs approval"),
        Phase::NeedsAnswer => {
            if task.asks.iter().any(|ask| ask.is_live() && matches!(ask.kind, crate::assistant_tasks::record::AskKind::Access)) {
                tr!("Needs approval")
            } else {
                tr!("Needs an answer")
            }
        }
        _ => Stand::of(task).words(),
    }
}

fn item_of(task: &Operation, context: &str) -> Item {
    let key = task.id.as_str().to_string();
    Item {
        executor: worker_name(task),
        caller: task.caller.binding.as_ref().map(|id| id.as_str().to_string()),
        title: contextual(title_of(task), context), stand: Stand::of(task), at: task.changed.max(task.made), go: Go::Task(key.clone()), key,
    }
}

fn note_of(one: &Decision) -> Note {
    Note { key: one.id.as_str().to_string(), words: one.text.trim().to_string(), waits: one.state == Said::Proposed, required: one.required, at: one.changed.max(one.made) }
}

/// What Today says in one line, from the counts: what was done today, what goes, what could not go on and what waits for the person, in that order, so that the line ends in what is theirs to do.
fn today_line(done: usize, working: usize, stuck: usize, asking: usize) -> String {
    let mut parts: Vec<String> = Vec::new();
    if done > 0 {
        parts.push(tr_n!(done, "{n} done today", "{n} done today"));
    }
    if working > 0 {
        parts.push(tr_n!(working, "{n} at work", "{n} at work"));
    }
    if stuck > 0 {
        parts.push(tr_n!(stuck, "{n} could not go on", "{n} could not go on"));
    }
    if asking > 0 {
        parts.push(tr_n!(asking, "{n} needs you", "{n} need you"));
    }
    if parts.is_empty() {
        return tr!("Nothing has happened today.").to_string();
    }
    format!("{}.", parts.join(", "))
}

fn contextual(title: String, context: &str) -> String {
    if context.is_empty() { title } else { format!("{title} · {context}") }
}

/// The lines of the history that tell of one task: that it was written down, and what became of it since.
fn events_of_task(task: &Operation, context: &str, out: &mut Vec<Event>) {
    let key = task.id.as_str();
    let title = contextual(title_of(task), context);
    let proposed = task.phase == Phase::Proposed;
    let how = if proposed { status(task) } else { tr!("Proposed") };
    out.push(Event {
        key: format!("made-{key}"), at: task.made, what: title.clone(), how: how.to_owned(),
        ink: if proposed { Ink::Warn } else { Ink::Quiet }, go: Go::Task(key.to_string()),
    });
    if proposed {
        return;
    }
    let stand = Stand::of(task);
    // A follow-up keeps the previous result. It cannot date a new question or interruption.
    let at = if task.phase == Phase::Ended {
        task.report.as_ref().map_or(task.changed, |report| report.at)
    } else {
        task.changed
    }.max(task.made);
    out.push(Event { key: format!("stood-{key}"), at, what: title, how: status(task).to_string(), ink: stand.ink(), go: Go::Task(key.to_string()) });
}

/// The space of `facts.assistant` in `facts.project`. Only what belongs to that assistant in that Project is read: another assistant's task, another Project's decision and a conversation that
/// is not this assistant's are never in it, whatever the lists that were handed over hold. A preview that a person changed before it began was taken back and made again, and its record says
/// what replaced it: it is not a second task, so the one that stands is the one line of that work in the list, its count, Today and the history, and the records are as they were.
#[cfg(test)]
pub fn build(facts: &Facts<'_>) -> Space {
    build_visible(facts, |_| true)
}

pub(crate) fn build_visible(facts: &Facts<'_>, mut visible: impl FnMut(&Operation) -> bool) -> Space {
    let one = facts.assistant;
    let day = |at: u64| facts.zone.local_of(i64::try_from(at).unwrap_or(i64::MAX)).div_euclid(crate::zone::DAY);
    let today = day(facts.now);

    let mut own: Vec<&Operation> = facts.tasks.iter()
        .filter(|task| task.owner == one.id && task.project == *facts.project && visible(task))
        .collect();
    let replaced = superseded(own.iter().copied());
    own.retain(|task| !replaced.contains(&task.id));

    // The current pane can precede its durable binding. Only that pane can use an empty key.
    let allowed: std::collections::HashMap<_, _> = one.bindings.iter()
        .filter(|tie| tie.part == Part::Talks && tie.project == *facts.project)
        .map(|tie| (tie.id.as_str(), tie)).collect();
    let mut chats = Vec::new();
    for row in &facts.chats {
        let binding = allowed.get(row.binding.as_str());
        if binding.is_none() && !(row.here && row.binding.is_empty()) {
            continue;
        }
        let mut chat = row.clone();
        if let Some(tie) = binding {
            chat.retired = !tie.is_active();
            chat.here &= !chat.retired;
        }
        let title = crate::chat_restart::displayed_user_text(chat.title.trim()).trim();
        chat.title = if title.is_empty() || title == chat.binding || binding.and_then(|tie| tie.conversation.as_deref()) == Some(title) || crate::acp::begins_with_the_note(title) {
            tr!("Thread").to_string()
        } else {
            crate::graphemes::on_one_line(title).into_owned()
        };
        chats.push(chat);
    }
    messages::merge_threads(&mut chats);
    messages::label_threads(&mut chats);
    let names: std::collections::HashMap<_, _> = chats.iter().map(|chat| (chat.binding.as_str(), chat.title.as_str())).collect();

    let mut events = Vec::new();
    let mut tasks = Vec::with_capacity(own.len());
    let mut stoppable = std::collections::BTreeSet::new();
    let mut quiet_tasks = std::collections::HashSet::new();
    let mut reports = std::collections::HashMap::new();
    let mut receipts = std::collections::HashMap::new();
    for task in own {
        if let Some(report) = &task.report {
            reports.insert(task.id.as_str().to_owned(), report.text.clone());
            if let Some(stamp) = crate::assistant_tasks::evidence::saved::identity(task) {
                receipts.insert(task.id.as_str().to_owned(), stamp);
            }
        }
        let detail = context(task, &names);
        let item = item_of(task, &detail);
        if crate::assistant_tasks::stop_all::can_stop(task) { stoppable.insert(item.key.clone()); }
        if look_around::quiet(&item, facts.now, task.child.is_some() || task.stopping.is_some()) {
            quiet_tasks.insert(item.key.clone());
        }
        tasks.push(item);
        events_of_task(task, &detail, &mut events);
    }
    tasks.sort_by(|a, b| a.stand.rank().cmp(&b.stand.rank()).then(b.at.cmp(&a.at)).then_with(|| a.key.cmp(&b.key)));

    let mut notes: Vec<Note> = facts.decisions.iter().filter(|one_of| one_of.state != Said::Retired && one_of.owner == one.id && one_of.project == *facts.project).map(note_of).collect();
    notes.sort_by(|a, b| b.waits.cmp(&a.waits).then(b.at.cmp(&a.at)).then_with(|| a.key.cmp(&b.key)));

    let asking: Vec<Item> = tasks.iter().filter(|item| item.stand.asks_you()).cloned().collect();
    let waiting_rules: Vec<Item> = notes
        .iter()
        .filter(|note| note.waits)
        .map(|note| Item { caller: None, executor: String::new(), key: note.key.clone(), title: note.words.clone(), stand: Stand::NeedsYou(Need::Yes), at: note.at, go: Go::Decisions })
        .collect();
    let moved: Vec<Item> = tasks.iter().filter(|item| item.stand == Stand::Working || (!item.stand.asks_you() && day(item.at) == today)).cloned().collect();
    let done = moved.iter().filter(|item| item.stand == Stand::Done).count();
    let stuck = moved.iter().filter(|item| matches!(item.stand, Stand::Blocked | Stand::Failed)).count();
    let working = tasks.iter().filter(|item| item.stand == Stand::Working).count();
    let line = today_line(done, working, stuck, asking.len() + waiting_rules.len());
    let items = asking.into_iter().chain(waiting_rules).chain(moved).take(MOST_TODAY).collect();

    for ran in &facts.runs {
        let go = ran.trigger.clone().map_or(Go::Nowhere, Go::Background);
        events.push(Event { key: format!("run-{}-{}", ran.trigger.as_ref().map_or("", |id| id.as_str()), ran.key), at: u64::try_from(ran.at).unwrap_or(0), what: ran.what.clone(), how: ran.how.clone(), ink: ran.ink, go });
    }
    for note in &notes {
        let how = if note.waits { tr!("Suggested").to_string() } else { tr!("Remembered").to_string() };
        events.push(Event { key: format!("rule-{}", note.key), at: note.at, what: note.words.clone(), how, ink: if note.waits { Ink::Warn } else { Ink::Quiet }, go: Go::Decisions });
    }
    for binding in one.bindings.iter().filter(|binding| matches!(binding.part, Part::Talks) && binding.project == *facts.project) {
        let key = binding.id.as_str();
        let go = if binding.is_active() { Go::Conversation(key.to_string()) } else { Go::Nowhere };
        let title = names.get(key).copied().unwrap_or_else(|| tr!("Thread"));
        events.push(Event { key: format!("began-{key}"), at: binding.made, what: title.to_string(), how: tr!("Began").to_string(), ink: Ink::Quiet, go });
        if let Some(over) = &binding.retired {
            events.push(Event { key: format!("ended-{key}"), at: over.at, what: title.to_string(), how: tr!("Ended").to_string(), ink: Ink::Quiet, go: Go::Nowhere });
        }
    }
    if one.made > 0 {
        events.push(Event { key: "made".to_string(), at: one.made, what: one.name.clone(), how: tr!("Made").to_string(), ink: Ink::Quiet, go: Go::Nowhere });
    }
    events.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.key.cmp(&b.key)));
    let mut seen_events = std::collections::HashSet::new();
    events.retain(|event| seen_events.insert(event.key.clone()));
    let older_activity = events.split_off(events.len().min(MOST)).into_iter()
        .filter(|event| event.key.starts_with("run-") || event.key.starts_with("rule-")).collect();

    let older_tasks = tasks.split_off(tasks.len().min(MOST));
    notes.truncate(MOST);
    Space {
        assistant: one.id.as_str().to_string(),
        name: one.name.clone(),
        role: one.role.trim().to_string(),
        project: facts.project_label.clone(),
        talk_agent: crate::assistants::lines::agent_name(&one.talks.agent),
        talk_model: one.talks.model.clone(),
        has_rules: !one.conversation_rules.trim().is_empty(),
        avatar: avatar_of(&one.id),
        today: Today { line, items },
        tasks, older_tasks, stoppable, quiet_tasks, reports, receipts, transfers: Default::default(), older_activity,
        notes,
        memory_hits: Default::default(),
        review_status: String::new(),
        review_preview: None,
        chats,
        events,
    }
}

#[cfg(test)]
mod tests;

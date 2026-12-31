//! The card of what an assistant keeps in mind and what it did: its DECISIONS (a few words that a person said yes to, for one Project, with the Thread each came from), what wakes it in the
//! BACKGROUND (`assistant_notes_background.rs`) and its HISTORY (one row for each run or event that was left). It comes down over the window as the other sheets do (`assistant_sheet.rs`):
//! Escape ends a correction and then leaves, and Return saves what is being typed. Tab goes from the views and the Projects to every button; one of them that has the keyboard is pressed by Return
//! or Space and by nothing else.
//!
//! WHAT IT TOUCHES is the file of the decisions (`assistant_memory`) and nothing else; the background work and the history are read and changed through `Wake`, which the window gives it. Looking at
//! the card starts no agent, asks no model and opens no Thread; saving a decision writes that file and the assistants' file is only read. A decision is told to work that the assistant starts, once,
//! and gives no permission: the line at the top of the list says whose the decisions are, and says the rest where it is rested on.
//!
//! WHAT IT NEVER DOES is guess. A change is made from the view that the card holds of ONE decision and is refused, in words, when the decision was changed since (another window, another
//! change): the card then reads the file again. The place a decision came from is opened only when the assistant's own bindings have that conversation (`assistant_memory::source::way`), and
//! otherwise the card says why nothing opens. A decision of a Project that was taken back is shown apart, as out of reach, and can only be removed.
//!
//! Local windows share the decisions with hand-offs. A remote window never consults this computer’s store.

#[cfg(test)]
mod memory_review_tests;
mod filter;
mod topic;

/// Only the local index is needed for the delegation card.
pub(super) fn delegation_topics(owner: &crate::assistants::id::AssistantId)
    -> Result<impl Fn(&str) -> Option<String>, crate::handoff::recall::Unread>
{
    let index = topic::Index::load(owner).map_err(|_| crate::handoff::recall::Unread {
        why: tr!("Can’t read memory topics. Reload before adding decisions.").to_string(),
    })?;
    Ok(move |key: &str| {
        let id = crate::assistant_memory::id::DecisionId::parse(key)?;
        index.group(&id).map(str::to_owned)
    })
}

/// Read labels for decisions already authorised by the caller.
pub(super) fn review_topics<'a>(owner: &crate::assistants::id::AssistantId,
    rows: impl Iterator<Item = &'a crate::assistant_memory::record::Decision>) -> Option<std::collections::BTreeMap<String, String>>
{
    let index = topic::Index::load(owner).ok()?;
    Some(rows.filter(|one| &one.owner == owner).filter_map(|one| {
        index.group(&one.id).map(|name| (one.id.as_str().to_owned(), name.to_owned()))
    }).collect())
}

#[cfg(test)]
mod personality_tests;
use filter::Filter;
use crate::assistant_memory::transfer;
use gpui_kit::component::{Sizable as _, input::{Textarea, TextareaState}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MemoryTag { Pinned, Inherited, Suppressed }

impl MemoryTag {
    fn key(self) -> &'static str {
        match self {
            Self::Pinned => "pinned",
            Self::Inherited => "inherited",
            Self::Suppressed => "suppressed",
        }
    }
}

fn memory_query(query: &str) -> (Option<MemoryTag>, &str) {
    let (first, rest) = query.split_once(char::is_whitespace).unwrap_or((query, ""));
    let Some(tag) = [MemoryTag::Pinned, MemoryTag::Inherited, MemoryTag::Suppressed].into_iter()
        .find(|tag| tag.key() == first.trim_start_matches('#')) else { return (None, query) };
    (Some(tag), rest.trim_start())
}

fn memory_match(tag: Option<MemoryTag>, pinned: bool, inherited: bool, suppressed: bool) -> bool {
    match tag {
        None => true,
        Some(MemoryTag::Pinned) => pinned,
        Some(MemoryTag::Inherited) => inherited,
        Some(MemoryTag::Suppressed) => suppressed,
    }
}

use super::assistant_notes_background::{Making, Unsent, Wake, Wakes, Whose, making_of, whose_of};
use super::delegate::wake::{Engine, Look};
use super::*;
use crate::assistant_memory::Fault;
use crate::assistant_triggers::record::TriggerId;
use crate::assistant_memory::book::Book;
use crate::assistant_memory::file::Found;
use crate::assistant_memory::history::{Kind, Outcome, Spend, Why};
use crate::assistant_memory::id::DecisionId;
use crate::assistant_memory::keeper::Decided;
use crate::assistant_memory::record::{Decision, Reach, State};
use crate::assistant_memory::scope::{Anchor, Standing};
use crate::assistant_memory::source::{Way, way};
use crate::assistant_memory::store::Memory;
use crate::assistants::agent::Part;
use crate::assistants::binding::Ended;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::lines::agent_name;
use crate::assistants::snapshot::Snapshot;
use crate::assistants::store::is_home;
use crate::controls::{self, FieldState};
use crate::design::{self, Surface as _, Tone, card as anatomy};
use crate::field::{Field, FieldEvent};
use crate::keymap::modes;

use super::assistant_sheet::Tab as BotTab;
use crate::assistant_space::{activity::{Action as TaskAction, Activity, Attempt, Board, Cadence, Group, Health, Stale, TaskControl}, look_around as look};

#[derive(Clone)]
pub(super) struct BoardStop {
    pub(super) owner: AssistantId,
    pub(super) project: ProjectId,
    pub(super) scope: String,
    pub(super) revision: u64,
    editor: gpui_kit::EntityId,
}

#[derive(Default)]
struct ActivityPanel {
    data: Activity,
    task_controls: std::collections::BTreeMap<String, TaskControl>,
    task_revision: u64,
    scope: Option<String>,
    tasks: bool,
    all: bool,
    evidence: Option<String>,
    inspecting: std::collections::HashSet<String>,
    unavailable: Option<String>,
    version: u64,
}

/// The most rows of the history that the card draws: the rest is older than anyone reads.
const MOST_HISTORY: usize = 200;

/// What stands between the things that are said of one decision.
const JOINT: &str = " \u{b7} ";

/// Keyboard stops shared with the profile tabs.
const VIEW_STOPS: [&str; 2] = ["assistant-notes-decisions", "assistant-notes-background"];

/// Which list the card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum View {
    Decisions,
    Background,
    History,
}

/// A Project that the assistant may work in, as the card names it.
struct Place {
    project: ProjectId,
    /// What the place is called: the name of the Project's folder with where it is when another Project of the assistant is called the same, and for the folder of the assistant's own what it is. That
    /// folder keeps on the disk the name that the assistant had when it was made,
    /// which says nothing of the assistant it is now once it has been renamed, so no line of the card calls it by that leaf (`own_folder_words`).
    name: String,
    /// The folder is the one that Cursio made for this assistant alone (`assistants::store::is_home`), which no Project of the person's is: it is not named by its folder.
    home: bool,
}

impl Place {
    /// What names the place on a chip.
    fn chip(&self) -> String {
        self.name.clone()
    }
}

/// What the card, the chip over a Thread (`chat_ui::newroom::folder_of`), the head of its pane (`pane_view::place_beside`) and the line over the Thread (`Workspace::addressee_of`) call the folder that Cursio made
/// for one assistant alone: what it is, and not the name it has on the disk.
pub(super) fn own_folder_words() -> String {
    tr!("Its own folder").to_string()
}

/// Even an empty list identifies the scope of a decision in the location chip.
pub(super) fn nothing_kept_words(own_folder: bool) -> &'static str {
    if own_folder { tr!("Own folder") } else { tr!("Project") }
}

#[derive(Clone, Copy)]
enum NotesMenu { Actions, Places, Filters }

#[derive(Clone, Copy)]
enum NotesAction {
    Import, Copy(bool), Personality, Tidy, Journal, Place(usize), Filter(Filter),
}

impl Filter {
    fn item(self) -> (&'static str, &'static str) {
        match self {
            Self::All => ("assistant-notes-filter-all", tr!("All")),
            Self::Proposed => ("assistant-notes-filter-proposed", tr!("Proposed")),
            Self::Saved => ("assistant-notes-filter-saved", tr!("Saved")),
            Self::Required => ("assistant-notes-filter-required", tr!("Required")),
            Self::Optional => ("assistant-notes-filter-optional", tr!("Optional")),
        }
    }
}

/// The decision that is being corrected, the revision of it that the person was looking at, and the line that the words are typed in.
pub(super) struct Edit {
    pub(super) id: DecisionId,
    pub(super) seen: u64,
    pub(super) field: Entity<Field>,
    file: Option<Rc<crate::assistant_memory::topic_files::Document>>,
    multiline: Option<Entity<TextareaState>>,
}

impl Edit {
    fn focus(&self, cx: &gpui_kit::App) -> FocusHandle {
        self.multiline.as_ref().map_or_else(|| self.field.read(cx).focus.clone(), |area| gpui_kit::Focusable::focus_handle(area, cx))
    }
}

/// The card while it is open.
pub(super) struct Card {
    activity: ActivityPanel,
    inbox: InboxPanel,
    focus_prompt: Entity<Field>,
    adding: bool,
    expanded_note: Option<DecisionId>,
    pub(super) builder: bool,
    pub(super) custom_time: bool,
    review_settings: Option<super::assistant_review::Preferences>,
    topics: topic::Topics,
    search: Entity<Field>,
    incoming: Option<Rc<Vec<String>>>,
    filter: Filter,
    removing: Option<(DecisionId, u64)>,
    recovery: Option<String>,
    recovery_row: Option<DecisionId>,
    pub(super) id: AssistantId,
    pub(super) name: String,
    /// The agents that the assistant works with (by the key of their cards): a decision can be made to hold for one of them only.
    agents: Vec<String>,
    /// The Projects it is allowed in, in the order that it keeps them.
    places: Vec<Place>,
    at: usize,
    pub(super) view: View,
    /// The decisions as the file had them at the last look, and the assistants as they were then.
    pub(super) book: Book,
    pub(super) base: Rc<Snapshot>,
    /// What wakes it, and how each stands now, as `Wake` said at the last look.
    pub(super) wakes: Vec<Wakes>,
    pub(super) up_next: super::assistant_notes_background::UpNext,
    pub(super) expanded_wake: Option<TriggerId>,
    pub(super) removing_wake: Option<(TriggerId, u64)>,
    /// Read on inspection, never from the render loop.
    pub(super) inspected_rule: Option<crate::assistant_triggers::record::Trigger>,
    /// What it did, newest first, as `Wake` said at the last look.
    pub(super) history: super::assistant_space::run_history::Journal,
    pub(super) history_scroll: gpui_kit::ScrollHandle,
    history_zone: crate::zone::Zone,
    /// The line that a new decision is typed in.
    pub(super) draft: Entity<Field>,
    /// The two lines that new background work is typed in: when it wakes, and what it should do (`assistant_notes_background.rs`).
    pub(super) when: Entity<Field>,
    pub(super) what: Entity<Field>,
    pub(super) edit: Option<Edit>,
    /// An open choice of agent, tied to the decision rather than its position in the list.
    choosing: Option<DecisionId>,
    /// Confirmation applies only to the displayed Project and its displayed revisions.
    clearing: Option<ProjectId>,
    /// What the last change was refused for, in words; gone with the next thing that is typed or pressed.
    pub(super) fault: Option<String>,
    focus: FocusHandle,
    _typing: Vec<Subscription>,
}

impl Card {
    pub(super) fn inbox_reply_field(&self) -> Option<&Entity<Field>> {
        self.inbox.reply.as_ref().map(|(_, field)| field)
    }

    fn can_manage(&self) -> bool {
        self.project().is_some() && self.clearing.is_none() && self.edit.is_none() && self.recovery.is_none()
            && self.removing.is_none() && self.choosing.is_none()
    }

    fn has_actions(&self) -> bool {
        self.view == View::Decisions && self.topics.document.is_none() && self.topics.panel.is_none()
            && self.incoming.is_none() && self.clearing.is_none() && self.edit.is_none() && self.recovery.is_none()
            && (self.can_manage() || self.base.get(&self.id).is_some_and(|owner| owner.is_active()))
    }

    /// The decisions of this assistant that are in no Project that it is allowed in now.
    fn out_of_reach(&self) -> Vec<&Decision> {
        self.book.all().iter().filter(|one| one.owner == self.id && !self.places.iter().any(|place| place.project == one.project)).collect()
    }

    /// How many Projects the card names: the ones it is allowed in, and one more for what is out of reach where there is any.
    fn count(&self) -> usize {
        self.places.len() + usize::from(!self.out_of_reach().is_empty())
    }

    /// The Project that is shown: the one that was chosen, or the last where what was chosen has gone.
    fn at(&self) -> usize {
        self.at.min(self.count().saturating_sub(1))
    }

    /// The Project that is shown, none where it is the decisions that are out of reach.
    pub(super) fn project(&self) -> Option<&ProjectId> {
        self.places.get(self.at()).map(|place| &place.project)
    }

    /// Whether the place that is shown is the folder that Cursio made for the assistant alone (`assistants::store::is_home`): the head of the card says what it is, and does not name it by its folder.
    pub(super) fn in_its_own_folder(&self) -> bool {
        self.places.get(self.at()).is_some_and(|place| place.home)
    }

    /// The names that the places have on the chips, in the order of the card.
    #[cfg(test)]
    pub(super) fn place_names(&self) -> Vec<String> {
        self.places.iter().map(Place::chip).collect()
    }

    /// The Project that background work is made in, and its name: the one that is shown, and the first that the assistant may work in where what is shown is what is out of reach.
    pub(super) fn work_place(&self) -> Option<(&ProjectId, &str)> {
        self.places.get(self.at()).or_else(|| self.places.first()).map(|place| (&place.project, place.name.as_str()))
    }

    /// Whether the place that background work is made in (`work_place`) is the folder that Cursio made for the assistant alone, which is no Project: what is said of it does not call it one.
    pub(super) fn works_in_its_own_folder(&self) -> bool {
        self.places.get(self.at()).or_else(|| self.places.first()).is_some_and(|place| place.home)
    }

    /// Whether background work can be made for this assistant now, as the assistants stood at the last look.
    pub(super) fn making(&self) -> Making {
        making_of(&self.base, &self.id, self.work_place().map(|(project, _)| project))
    }

    /// Whose the two lines of new background work are now: the assistant's, in the Project that work is made in, over the binding of its own Thread there. None where nothing can be added.
    pub(super) fn whose_lines(&self) -> Option<Whose> {
        whose_of(&self.base, &self.id, self.work_place().map(|(project, _)| project))
    }

    /// The decisions that are shown: the proposals first, then the others, the newest first.
    pub(super) fn shown(&self) -> Vec<&Decision> {
        let mut rows: Vec<&Decision> = match self.project() {
            Some(project) => self.book.of(&self.id, project).collect(),
            None => self.out_of_reach(),
        };
        rows.retain(|one| one.state != State::Retired);
        rows.sort_by(|a, b| (a.state == State::Accepted).cmp(&(b.state == State::Accepted)).then(b.changed.cmp(&a.changed)).then(a.id.as_str().cmp(b.id.as_str())));
        rows
    }
}

/// The most sets of words for a new decision that are kept at once: a person types for a few Projects, and the oldest is let go of first.
const MOST_UNSAVED: usize = 8;

/// What was typed for a new decision and not saved, for the assistant and the Project that it was typed for. The line of the card holds the words of the Project that is shown; the words of any other
/// wait here for that Project, so that a press on `Save` in one Project can never keep what was typed for another. It is kept in the memory of this window and nowhere else: a card that is left
/// (Close, Escape, a click away) drops it, and so does a window that is closed.
#[derive(Default)]
pub(super) struct Unsaved {
    kept: Vec<(AssistantId, ProjectId, String)>,
}

impl Unsaved {
    /// Keeps `words` for `assistant` in `project`, in place of what was kept for them before. Words that say nothing keep nothing, and let go of what was kept.
    pub(super) fn set_aside(&mut self, assistant: &AssistantId, project: &ProjectId, words: &str) {
        self.kept.retain(|(who, place, _)| !(who == assistant && place == project));
        if words.trim().is_empty() {
            return;
        }
        if self.kept.len() == MOST_UNSAVED {
            self.kept.remove(0);
        }
        self.kept.push((assistant.clone(), project.clone(), words.to_string()));
    }

    /// What was kept for exactly `assistant` in `project`, which is not kept after this.
    pub(super) fn take(&mut self, assistant: &AssistantId, project: &ProjectId) -> Option<String> {
        let at = self.kept.iter().position(|(who, place, _)| who == assistant && place == project)?;
        Some(self.kept.remove(at).2)
    }

    /// Lets go of all that was kept for `assistant`, in every Project: the person cancelled.
    pub(super) fn forget(&mut self, assistant: &AssistantId) {
        self.kept.retain(|(who, _, _)| who != assistant);
    }

    /// Lets go of what was kept for `assistant` in any Project that is not among `allowed`: access that was taken back takes what was typed for it along, and no other Project is given it.
    pub(super) fn keep_in(&mut self, assistant: &AssistantId, allowed: &[&ProjectId]) {
        self.kept.retain(|(who, place, _)| who != assistant || allowed.contains(&place));
    }
}

/// What the window keeps for the card between one opening and the next.
pub(super) struct Notes {
    timer: std::cell::Cell<bool>,
    scanning: std::collections::HashSet<AssistantId>,
    activity: std::collections::HashMap<AssistantId, Activity>,
    /// Where the decisions are kept: a test says another place.
    pub(super) memory: Memory,
    pub(super) reviewed: super::assistant_proposal::Reviewed,
    pub(super) turns: std::collections::HashMap<PaneId, super::assistant_proposal::Turn>,
    /// Where the card asks what wakes the assistant and what became of it: the files of the triggers and the tasks of this computer (`delegate/wake.rs`); a test says another.
    pub(super) wake: Rc<dyn Wake>,
    /// What the window tells `wake` of the agent that does the assistant's work, before the card asks.
    pub(super) look: Rc<Look>,
    pub(super) card: Option<Card>,
    /// What was typed for a new decision and not saved, for each assistant and Project, while the card showed another Project or gave way to the Thread that a decision came from: it is there again
    /// when that Project is shown for the same assistant, and in no other (`Unsaved`). It is gone with what a person ended (`leave_assistant_notes`).
    pub(super) unsaved: Unsaved,
    /// What was typed in the two lines of new background work and not added, while the card gave way to a Thread or was opened over again: it is there again for the same assistant and the same
    /// binding and for no other, and it is gone with what a person ended (`assistant_notes_background.rs`).
    pub(super) unsent: Unsent,
    /// Whether this window steps the triggers that are on (`delegate/wake.rs`): the timer is made once, and ends when no trigger is on.
    pub(super) stepping: bool,
    /// Whether a step is on its worker now: the next does not begin before it is over.
    pub(super) in_step: bool,
    /// The moment now, as the card and the steps are told it: a test says another.
    pub(super) at: Rc<dyn Fn() -> i64>,
}

impl Notes {
    pub(super) fn new() -> Notes {
        let look = Rc::new(Look::default());
        Notes {
            timer: Default::default(),
            scanning: Default::default(),
            activity: Default::default(),
            memory: Memory::here(),
            reviewed: Default::default(),
            turns: Default::default(),
            wake: Rc::new(Engine::here(look.clone())),
            look,
            card: None,
            unsaved: Unsaved::default(),
            unsent: Unsent::default(),
            stepping: false,
            in_step: false,
            at: Rc::new(now),
        }
    }
}

/// The moment now, in seconds since 1970.
pub(super) fn now() -> i64 {
    i64::try_from(crate::manager_notes::now()).unwrap_or(i64::MAX)
}

/// A sentence of the data layer's own plain English, started with a capital: for a refusal that the window has no words of its own for.
pub(super) fn sentence(said: &str) -> String {
    let mut letters = said.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// What a standing says, in the words of the window.
fn standing_words(standing: Standing) -> String {
    match standing {
        Standing::Live => sentence(standing.words()),
        Standing::AssistantGone => tr!("There is no such assistant: it may have been let go of").to_string(),
        Standing::PutAway => tr!("The assistant is put away: bring it back first").to_string(),
        Standing::ProjectTakenBack => tr!("The assistant is not allowed in that Project").to_string(),
    }
}

fn save_decision(book: &mut Book, at: &Anchor, words: &str, restore: bool, now: u64) -> Result<DecisionId, Fault> {
    if restore && book.check_proposal(at.assistant(), at.project(), &crate::assistant_memory::words::clean(words)?).is_ok() {
        return Err(Fault::Text(tr!("No removed decision matches these words in this Project.").into()));
    }
    book.save(at, words, None, now)
}

/// Read receipts only on demand. A damaged file must stay in place during review.
fn read_journal(path: &std::path::Path, at: &Anchor) -> Result<Vec<String>, Fault> {
    use crate::assistant_memory::file;
    use std::io::Read;
    let input = match std::fs::File::open(path) {
        Ok(input) => input,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Fault::Disk(crate::io_words::why(&error))),
    };
    let invalid = || Fault::Unreadable(tr!("Can’t read the change journal.").into());
    let mut bytes = Vec::new();
    input.take(file::READ_AT_MOST + 1).read_to_end(&mut bytes).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
    if bytes.len() as u64 > file::READ_AT_MOST { return Err(Fault::TooBig); }
    let doc: file::Doc = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if doc.version > file::VERSION { return Err(Fault::Newer(doc.version.into())); }
    let Some(log) = doc.other.get("memory_journal") else { return Ok(Vec::new()) };
    let current = doc.decisions.iter().filter_map(|row| serde_json::from_value::<Decision>(row.clone()).ok())
        .filter(|one| &one.owner == at.assistant() && &one.project == at.project())
        .map(|one| (one.id.clone(), one)).collect::<std::collections::BTreeMap<_, _>>();
    let now = crate::manager_notes::now();
    Ok(log.as_array().ok_or_else(invalid)?.iter().rev().take(512).filter_map(|row| {
        if row["assistant"].as_str()? != at.assistant().as_str() || row["project"].as_str()? != at.project().as_str() {
            return None;
        }
        let age = crate::elapsed::ago(now.saturating_sub(row["at"].as_u64()?));
        let kind = match row["kind"].as_str()? {
            "add" => tr!("Added"),
            "edit" => tr!("Edited"),
            "move" => tr!("Moved"),
            "remove" => tr!("Removed"),
            "tidy" => return Some(format!("{} · {} · {age}", tr!("Tidy-up"), row["decisions"].as_array()?.len())),
            _ => return None,
        };
        let id = DecisionId::parse(row["decision"].as_str()?)?;
        let mut line = format!("{kind} · {} · {age}", crate::graphemes::tail(id.as_str(), 8));
        if row["kind"] == "move" {
            let topic = |key: &str| row[key].as_str().map_or_else(|| tr!("Ungrouped").to_owned(),
                |name| crate::graphemes::head(name, 60).replace(char::is_control, " "));
            line.push_str(&format!(" · {} → {}", topic("from"), topic("to")));
        }
        if row["kind"] == "remove" || row["state"] == "retired" {
            line = format!("#{} · {line}", MemoryTag::Suppressed.key());
        } else if let Some(one) = current.get(&id) {
            if super::assistant_review::pinned(one) { line = format!("#{} · {line}", MemoryTag::Pinned.key()); }
            line.push_str(" · ");
            line.push_str(&one.text);
        }
        Some(line)
    }).collect())
}

/// The words of a refusal, in the window's words where it is a common one.
fn fault_words(fault: &Fault) -> String {
    match fault {
        Fault::Stale { .. } => tr!("It was changed somewhere else meanwhile: the list is read again, look at it and try once more").to_string(),
        Fault::Unknown(_) => tr!("That decision is not there any more: it may have been removed").to_string(),
        Fault::Full { .. } => tr!("There are as many decisions here as Cursio keeps: remove some first").to_string(),
        Fault::Disk(why) => tr_f!("The decision could not be saved: {why}", why = why),
        Fault::Newer(_) => tr!("These decisions were saved by a newer Cursio and are left as they are until it is back").to_string(),
        Fault::Unreadable(why) => tr_f!("The file of the decisions could not be read: {why}", why = why),
        Fault::TooBig => tr!("The decisions hold more than Cursio keeps: remove some first").to_string(),
        Fault::Wider => tr!("A decision can be made narrower and never wider: write it again for more").to_string(),
        Fault::NoId => tr!("A new decision could not be told from the others on this Computer").to_string(),
        Fault::Scope(words) => [Standing::AssistantGone, Standing::PutAway, Standing::ProjectTakenBack]
            .into_iter()
            .find(|standing| standing.words() == *words)
            .map_or_else(|| sentence(words), standing_words),
        Fault::Text(words) => sentence(words),
    }
}

/// The anchor of the assistant in the Project, or why a decision cannot be made there.
pub(super) fn anchor_of(snapshot: &Snapshot, who: &AssistantId, project: Option<&ProjectId>) -> Result<Anchor, Fault> {
    match project {
        Some(project) => Anchor::check(snapshot, who, project),
        None => Err(Fault::Scope(Standing::ProjectTakenBack.words())),
    }
}

/// How an outcome of the history is told, in the window's words.
pub(super) fn outcome_words(outcome: Outcome) -> String {
    match outcome {
        Outcome::Finished => tr!("Finished").to_string(),
        Outcome::Running => tr!("Running").to_string(),
        Outcome::Waiting => tr!("Waiting for you").to_string(),
        Outcome::Failed => tr!("Failed").to_string(),
        Outcome::TimedOut => tr!("Took longer than it may").to_string(),
        Outcome::Stopped => tr!("Stopped").to_string(),
        Outcome::Asleep => tr!("Not run: the Computer was off or asleep").to_string(),
        Outcome::Offline => tr!("Not run: there was no network").to_string(),
        Outcome::Unsure => tr!("It is not known whether it started, so it is not started again by itself").to_string(),
        Outcome::Unchanged => tr!("Nothing changed, so nothing was run").to_string(),
        Outcome::Left(Why::Busy) => tr!("Not run: the last run was not over").to_string(),
        Outcome::Left(Why::Limit) => tr!("Not run: a limit of runs was used").to_string(),
        Outcome::Left(Why::Coalesced) => tr!("Not run: more came than one run covers").to_string(),
        Outcome::Left(Why::Agent) => tr!("Not run: the agent could not be used").to_string(),
        Outcome::Left(Why::Budget) => tr!("Not run: the budget was spent").to_string(),
        Outcome::Left(Why::Trouble) => tr!("Not run: Cursio could not look").to_string(),
        Outcome::Left(Why::Scope) => tr!("Not run: the assistant may not work here").to_string(),
        Outcome::Left(Why::Changed) => tr!("Not run: what it runs as had changed").to_string(),
    }
}

/// Millionths of a US dollar as a person reads them: a cost under a cent is said so, and nothing is rounded up to look like more.
pub(super) fn dollars(micro: u64) -> String {
    if micro < 10_000 { tr!("under $0.01").to_string() } else { format!("${:.2}", micro as f64 / 1_000_000.0) }
}

/// What a run cost, as far as anyone said: nothing asked of a model, not known, and what was reported are three different things and are never worded alike.
pub(super) fn spend_words(spend: Spend) -> String {
    match spend {
        Spend::NoRequest => tr!("No request was made, so nothing was spent").to_string(),
        Spend::Unknown | Spend::Reported { tokens: None, micro_usd: None } => tr!("A request may have been made, and its cost was not reported").to_string(),
        Spend::Reported { tokens: Some(tokens), micro_usd: Some(micro) } => {
            tr_f!("Reported: {tokens} tokens, cost {cost}", tokens = crate::diff::thousands(tokens as usize), cost = dollars(micro))
        }
        Spend::Reported { tokens: Some(tokens), micro_usd: None } => tr_f!("Reported: {tokens} tokens; the cost was not reported", tokens = crate::diff::thousands(tokens as usize)),
        Spend::Reported { tokens: None, micro_usd: Some(micro) } => tr_f!("Reported: cost {cost}", cost = dollars(micro)),
    }
}

impl Workspace {
    /// The moment now, as the card and the steps of the triggers are told it.
    pub(super) fn notes_now(&self) -> i64 {
        (self.assistants.notes.at)()
    }

    /// What a hand-off tells the next agent is read from the decisions that this card keeps and from the assistants that this window knows, and from no second place (`assistant_memory::keeper`):
    /// the same two files, read again at every look at a hand-off and at every go.
    pub(super) fn keep_decisions_for_hand_offs(&mut self) {
        self.assistants.keeper = std::sync::Arc::new(Decided::new(self.assistants.notes.memory.clone(), self.assistants.store.clone()));
    }

    /// Opens the card of the assistant `id` on `view`. The decisions, the assistants and what wakes the assistant are read once, now; nothing is started. Where the assistant is not there (or is
    /// put away) the corner of the pane says so and no card opens.
    pub(super) fn open_assistant_notes(&mut self, id: AssistantId, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.open_assistant_notes_in(id, view, None, window, cx);
    }

    pub(super) fn open_assistant_notes_in(&mut self, id: AssistantId, view: View, project: Option<&ProjectId>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_notes_card(id, view, project, None, None, window, cx);
    }

    pub(super) fn open_background_run(&mut self, id: AssistantId, project: &ProjectId, target: TriggerId, window: &mut Window, cx: &mut Context<Self>) {
        self.open_notes_card(id, View::Background, Some(project), Some(target), None, window, cx);
    }

    pub(super) fn open_history_decision(&mut self, owner: &AssistantId, project: &ProjectId, key: &str, revision: u64,
        window: &mut Window, cx: &mut Context<Self>) {
        self.open_notes_card(owner.clone(), View::Decisions, Some(project), None, Some((key, revision)), window, cx);
    }

    fn open_notes_card(&mut self, id: AssistantId, view: View, project: Option<&ProjectId>, target: Option<TriggerId>, decision: Option<(&str, u64)>, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            self.say_here(tr!("Not available while this window shows another Computer").to_string(), true, cx);
            return;
        }
        let base = Rc::new(self.assistants.store.read());
        let Some(one) = base.get(&id).filter(|one| one.is_active()).cloned() else {
            self.say_here(tr!("That assistant is not there any more").to_string(), true, cx);
            return;
        };
        // Two Projects of one name say where each is (`names_told_apart`), so that a chip and the head of the card never name a place that a person cannot tell from another.
        let told = self.names_told_apart(one.allowed.iter().filter(|allowed| !is_home(&allowed.root)).map(|allowed| Path::new(allowed.root.as_str())));
        let places: Vec<Place> = one
            .allowed
            .iter()
            .map(|allowed| {
                let home = is_home(&allowed.root);
                let root = Path::new(allowed.root.as_str());
                let name = if home { own_folder_words() } else { told.get(root).cloned().unwrap_or_else(|| self.config.project_label(root)) };
                Place { project: allowed.project.clone(), name, home }
            })
            .collect();
        // What was typed for a Project that the assistant may not work in any more is not kept for it: access that was taken back takes the words along.
        let allowed: Vec<&ProjectId> = one.allowed.iter().map(|allowed| &allowed.project).collect();
        self.assistants.notes.unsaved.keep_in(&id, &allowed);
        // A Thread keeps its own Project even if the current folder has changed.
        let at = if let Some(project) = project {
            let Some(at) = one.allowed.iter().position(|allowed| &allowed.project == project) else {
                self.say_here(tr!("Out of reach: the assistant is not allowed in its Project any more").to_string(), true, cx);
                return;
            };
            at
        } else {
            let here = self.memory_key_of(self.current_directory(cx).as_deref());
            here.and_then(|here| one.allowed.iter().position(|allowed| Path::new(&allowed.root) == here.as_path())).unwrap_or(0)
        };
        let mut agents = vec![one.seat_for(Part::Talks).agent.clone()];
        let works = one.seat_for(Part::Works).agent.clone();
        if !agents.contains(&works) {
            agents.push(works);
        }
        let theme = self.theme;
        let search = cx.new(|cx| Field::new(tr!("Search memory"), theme, 13.0, window, cx));
        let draft = cx.new(|cx| Field::new(tr!("Add a decision…"), theme, 13.0, window, cx));
        let when = cx.new(|cx| Field::new(tr!("When, like weekdays 09:00 or every 2h"), theme, 13.0, window, cx));
        let what = cx.new(|cx| Field::new(tr_f!("What should {name} do each time?", name = one.name), theme, 13.0, window, cx));
        let typing = vec![
            cx.subscribe(&search, |this, _, _: &FieldEvent, cx| this.assistant_notes_typed(cx)),
            cx.subscribe(&draft, |this, _, _: &FieldEvent, cx| this.assistant_notes_typed(cx)),
            cx.subscribe(&when, |this, _, _: &FieldEvent, cx| {
                this.assistants.notes.unsent.selected = None;
                this.assistant_notes_typed(cx);
            }),
            cx.subscribe(&what, |this, _, _: &FieldEvent, cx| {
                this.assistants.notes.unsent.selected = None;
                this.assistant_notes_typed(cx);
            }),
        ];
        self.wake_look(&id);
        let wake = self.assistants.notes.wake.clone();
        let wakes = if let Some(trigger) = &target {
            // The page can be a second old. Only the current Project journal can vouch for a taskless run.
            let tasks = self.delegate.stores.tasks.read();
            let runs = wake.project_runs(&id, &places[at].project, tasks.all());
            let mut current = wake.inspect(&id, self.notes_now());
            let recorded = runs.iter().filter_map(|row| row.trigger.as_deref());
            let watches = current.iter().map(|wake| (wake.status.assistant == id, wake.status.id.as_str()));
            let Some(index) = history_watch(trigger.as_str(), recorded, watches) else {
                self.say_here(super::assistant_notes_background::wake_fault_words(&crate::assistant_triggers::Fault::Unknown(trigger.clone())), true, cx);
                return;
            };
            // The card opens at the top even when the list is longer than the window.
            current[..=index].rotate_right(1);
            current
        } else {
            wake.shown(&id, self.notes_now())
        };
        let history = places.get(at).map(|place| wake.journal(&id, &place.project)).unwrap_or_default();
        let book = self.assistants.notes.memory.read();
        if let Some((key, revision)) = decision {
            let Some(place) = places.get(at).filter(|place| Some(&place.project) == project) else { return };
            let prefs = super::assistant_review::Preferences::for_owner(&id);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs());
            let shown = book.of(&id, &place.project).filter(|note| !prefs.as_ref().is_some_and(|prefs| prefs.stale_offer(note, now)));
            let Some(text) = crate::assistant_find::history::current(&id, &place.project, key, revision, shown) else {
                return self.say_here(tr!("Assistant unavailable. Try again.").to_string(), true, cx);
            };
            search.update(cx, |field, cx| field.preset(text, window, cx));
        }
        let focus = cx.focus_handle();
        // The keyboard goes where the list has a place for it: the line of a new decision, and else the card itself, so that Escape still leaves from a list that has no line.
        let first = if view == View::Decisions { search.read(cx).focus.clone() } else { focus.clone() };
        // A card that is open and is made over again keeps what was typed in its lines, for the assistant and the binding it was typed for.
        self.notes_set_lines_aside(cx);
        self.nav.journal_return = None;
        let focus_prompt = cx.new(|cx| Field::new(tr!("What should I watch for?"), theme, 13.0, window, cx));
        self.assistants.notes.card = Some(Card {
            focus_prompt,
            activity: ActivityPanel::default(),
            inbox: InboxPanel::default(),
            adding: false,
            expanded_note: None,
            builder: false,
            custom_time: false,
            review_settings: super::assistant_review::Preferences::for_owner(&id),
            topics: topic::Topics::open(&id),
            id,
            search,
            incoming: None,
            filter: Filter::All,
            removing: None,
            recovery: None,
            recovery_row: None,
            name: one.name.clone(),
            agents,
            places,
            at,
            view,
            book,
            base,
            wakes,
            up_next: Default::default(),
            inspected_rule: target.as_ref().and_then(|id| wake.original(id)),
            expanded_wake: target,
            removing_wake: None,
            history,
            history_scroll: gpui_kit::ScrollHandle::new(),
            history_zone: crate::zone::Zone::local(),
            draft,
            when,
            what,
            edit: None,
            choosing: None,
            clearing: None,
            fault: None,
            focus,
            _typing: typing,
        });
        // What was typed in the two lines of new background work before is there again, for the assistant and the binding it was typed for and for no other.
        self.notes_put_lines_back(window, cx);
        // And so are the words of a new decision, for the assistant and the Project that is shown and for no other.
        self.notes_put_draft_back(window, cx);
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.adding = !card.draft.read(cx).text().is_empty();
            card.builder = !card.when.read(cx).text().is_empty() || !card.what.read(cx).text().is_empty();
        }
        self.refresh_up_next();
        if view == View::Background { self.load_activity(window, cx); }
        window.focus(&first, cx);
        cx.notify();
    }

    pub(super) fn resume_persona_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        card.base = Rc::new(self.assistants.store.read());
        card.removing = None;
        card.choosing = None;
        let focus = if card.project().is_some() { card.draft.read(cx).focus.clone() } else { card.focus.clone() };
        window.focus(&focus, cx);
    }

    /// The card goes and the keyboard goes back to where it was: the Thread that had it keeps its draft, its selection and its files. What was typed in the card is not kept, and nor is what was put
    /// aside for this assistant before: this is the person's own ending (Close, Escape, a click away), and what a card gives way for is not it (`notes_open_source`).
    pub(super) fn leave_assistant_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.take() else { return };
        self.assistants.notes.unsent.forget(&card.id);
        self.assistants.notes.unsaved.forget(&card.id);
        self.focus_current(window, cx);
        cx.notify();
    }

    /// A line of the card changed: what was refused or asked is not any more.
    fn assistant_notes_typed(&mut self, cx: &mut Context<Self>) {
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.topics.close_move();
            card.fault = None;
            card.clearing = None;
            card.removing = None;
        }
        cx.notify();
    }

    /// The decisions, the assistants, what wakes the assistant and what it did are read again, as they are now.
    pub(super) fn notes_reload(&mut self) {
        let Some(owner) = self.assistants.notes.card.as_ref().map(|card| card.id.clone()) else { return };
        self.wake_look(&owner);
        let base = Rc::new(self.assistants.store.read());
        let book = self.assistants.notes.memory.read();
        let wake = self.assistants.notes.wake.clone();
        let moment = self.notes_now();
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        card.removing_wake = None;
        card.wakes = wake.shown(&card.id, moment);
        if card.expanded_wake.as_ref().is_some_and(|id| !card.wakes.iter().any(|wake| &wake.status.id == id)) {
            card.expanded_wake = None;
        }
        card.inspected_rule = card.expanded_wake.as_ref().and_then(|id| wake.original(id));
        card.history = card.project().map(|project| wake.journal(&card.id, project)).unwrap_or_default();
        card.base = base;
        let interrupted = card.topics.retry_pending();
        card.topics.refresh(&owner);
        card.review_settings = super::assistant_review::Preferences::for_owner(&owner);
        card.book = book;
        card.removing = None;
        card.clearing = None;
        card.choosing = None;
        if interrupted && card.topics.document.is_some() {
            card.topics.invalidate_file(std::io::ErrorKind::InvalidData);
        } else {
            self.open_markdown(false);
        }
        self.refresh_up_next();
    }

    /// Makes `change` to the decisions as the file and the assistants are NOW, under the turn that two windows take, and reads everything again after it, whatever came of it. What it was refused
    /// for is in the card, in words. `change` is given the copy, the moment, the assistants, the assistant of the card and the Project that it shows (none where it is what is out of reach).
    pub(super) fn notes_change<T>(
        &mut self,
        change: impl FnOnce(&mut Book, u64, &Snapshot, &AssistantId, Option<&ProjectId>) -> Result<T, Fault>,
        cx: &mut Context<Self>,
    ) -> Result<T, Fault> {
        let Some((id, project)) = self.assistants.notes.card.as_ref().map(|card| (card.id.clone(), card.project().cloned())) else {
            return Err(Fault::Scope(tr!("The card is not open")));
        };
        let snapshot = self.assistants.store.read();
        let memory = self.assistants.notes.memory.clone();
        let made = memory.change(|book, moment| {
            use crate::handoff::recall::MOST_RECORDS;
            // Undoing a narrower scope can also restore a Project rule. Count under the file lock so two
            // windows cannot fill the last place twice. An older overfull set can still be reduced.
            let count = |book: &Book| project.as_ref().map_or(0, |place| {
                book.of(&id, place).filter(|one| one.required && one.is_accepted() && one.reach == Reach::Project).count()
            });
            let before = count(book);
            let result = change(book, moment, &snapshot, &id, project.as_ref())?;
            let after = count(book);
            if after > MOST_RECORDS && after > before {
                return Err(Fault::Text(tr_f!("A task can carry up to {n} rules. Make another rule optional first.", n = MOST_RECORDS)));
            }
            Ok(result)
        });
        // What a Thread of an assistant is told with its first words is made from what the decisions are now, not from what they were when it last looked (`assistant_told.rs`).
        self.assistants.forget_decisions();
        if made.is_ok() && let Some(card) = self.assistants.notes.card.as_mut() {
            card.topics.clear_approval();
        }
        self.notes_reload();
        self.watch_topic(cx);
        self.review_front(cx);
        // A hand-off that was made and is not read yet says what is kept now, not what was kept when it was made (`handoff_waiting.rs`).
        self.mend_waiting_hand_offs();
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.fault = made.as_ref().err().map(fault_words);
        }
        cx.notify();
        made
    }

    fn show_memory_journal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::assistant_memory::file;
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        let Ok(at) = anchor_of(&card.base, &card.id, card.project()) else { return };
        match read_journal(&file::place(), &at) {
            Ok(rows) => {
                card.topics.panel = Some(topic::Panel::Journal(rows));
                let focus = card.search.read(cx).focus.clone();
                window.focus(&focus, cx);
            }
            Err(fault) => card.fault = Some(fault_words(&fault)),
        }
        cx.notify();
    }

    /// Saves what was typed as a decision, said yes to by this press and by nothing else. A refusal keeps what was typed.
    pub(super) fn notes_save_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        if card.edit.is_some() || card.clearing.is_some() || card.topics.document.is_some() {
            return;
        }
        let restore = matches!(card.topics.panel, Some(topic::Panel::Journal(_)));
        if card.topics.panel.is_some() && !restore { return; }
        let (draft, words) = (card.draft.clone(), card.draft.read(cx).text().to_string());
        if words.trim().is_empty() {
            return;
        }
        let made = self.notes_change(
            |book, now, snapshot, who, project| {
                let at = anchor_of(snapshot, who, project)?;
                // Saving matching text would otherwise approve an unseen proposal,
                // including its original scope and provenance.
                let key = crate::assistant_memory::words::key(&crate::assistant_memory::words::clean(&words)?);
                if let Some(one) = book.of(at.assistant(), at.project()).find(|one|
                    one.state == State::Proposed && crate::assistant_memory::words::key(&one.text) == key)
                {
                    return Err(Fault::Stale { revision: one.revision });
                }
                save_decision(book, &at, &words, restore, now)
            },
            cx,
        );
        if made.is_ok() {
            draft.update(cx, |field, cx| field.clear(window, cx));
            if let Some(card) = self.assistants.notes.card.as_mut() {
                if restore { card.topics.close(); }
                card.adding = false;
                window.focus(&card.search.read(cx).focus.clone(), cx);
                card.filter = Filter::All;
                card.search.update(cx, |field, cx| field.clear(window, cx));
            }
        }
    }

    /// A press on `Keep` of a proposal: the person says yes to it.
    pub(super) fn notes_accept(&mut self, shown: &Decision, cx: &mut Context<Self>) {
        let _ = self.notes_change(
            |book, now, snapshot, who, project| {
                let at = anchor_of(snapshot, who, project)?;
                super::assistant_review::accept_offer(book, &at, shown, snapshot, now)
            },
            cx,
        );
    }

    /// Changing the rule keeps its text and source, and invalidates previews of the previous revision.
    fn notes_require(&mut self, id: DecisionId, seen: u64, required: bool, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.notes_change(
            |book, now, snapshot, who, project| {
                let at = anchor_of(snapshot, who, project)?;
                book.require(&at, &id, seen, required, now)
            },
            cx,
        );
        // When the row leaves the list, keep keyboard navigation on the active filter.
        if result.is_ok() {
            let Some(card) = self.assistants.notes.card.as_ref() else { return };
            if matches!((card.filter, required), (Filter::Optional, true) | (Filter::Required, false)) {
                window.focus(&self.assistants.stop_of(card.filter.item().0, cx), cx);
            }
        }
    }

    /// Takes a decision away (or dismisses a proposal), and says how many conversations had already been told it: what an agent was told stays in that agent's own history.
    pub(super) fn notes_remove(&mut self, id: DecisionId, seen: u64, cx: &mut Context<Self>) {
        // A delayed dismissal must still belong to the displayed assistant
        // and place. Keep explicit removal available in the unreachable list.
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(shown) = card.book.get(&id) else { return };
        if shown.owner != card.id || shown.revision != seen || !card.shown().iter().any(|one| one.id == id) {
            return;
        }
        let place = shown.project.clone();
        if let Ok(removed) = self.notes_change(|book, _, _, who, project| {
            let one = book.get(&id).ok_or_else(|| Fault::Unknown(id.clone()))?;
            if &one.owner != who || one.project != place || project.is_some_and(|active| active != &place) {
                return Err(Fault::Stale { revision: one.revision });
            }
            book.remove(&id, seen)
        }, cx) {
            let words = match (removed.was, removed.given) {
                (State::Proposed, _) => tr!("Dismissed").to_string(),
                (State::Retired, _) | (State::Accepted, 0) => tr!("Removed").to_string(),
                (State::Accepted, given) => tr_n!(
                    given,
                    "Removed. {n} earlier Thread was told it, and what an agent was told stays in its own history",
                    "Removed. {n} earlier Threads were told it, and what an agent was told stays in its own history"
                ),
            };
            self.say_plain_here(words, cx);
        }
    }

    /// Showing the possible recipients does not change the stored rule or the draft.
    fn notes_choose_agent(&mut self, choice: Option<DecisionId>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        card.removing = None;
        card.choosing = choice;
        card.clearing = None;
        window.focus(&card.focus, cx);
        cx.notify();
    }

    /// A press on `Only for {agent}`: the decision holds for that agent's work alone, and never again for more.
    pub(super) fn notes_narrow(&mut self, id: DecisionId, seen: u64, agent: String, cx: &mut Context<Self>) {
        let _ = self.notes_change(
            |book, now, snapshot, who, project| {
                let at = anchor_of(snapshot, who, project)?;
                book.narrow(&at, &id, seen, Reach::Agent { agent }, now)
            },
            cx,
        );
    }

    /// A press on `Undo`: the decision is as it was before its last change.
    pub(super) fn notes_undo(&mut self, id: DecisionId, seen: u64, cx: &mut Context<Self>) {
        let _ = self.notes_change(
            |book, now, snapshot, who, project| {
                let at = anchor_of(snapshot, who, project)?;
                book.undo(&at, &id, seen, now)
            },
            cx,
        );
    }

    /// A press on `Clear all`: the first asks again (the label says how many go), the second takes every decision of this assistant in this Project, the proposals too.
    pub(super) fn notes_clear(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        card.removing = None;
        card.choosing = None;
        let Some(project) = card.project().cloned() else { return };
        if card.view != View::Decisions || card.edit.is_some() || card.recovery.is_some() {
            return;
        }
        if card.clearing.take().as_ref() != Some(&project) {
            card.clearing = Some(project);
            cx.notify();
            return;
        }
        // Check the exact set under the write lock, including edits that leave the count unchanged.
        let revisions = |book: &Book, who: &AssistantId| {
            let mut rows: Vec<_> = book.of(who, &project).map(|one| (one.id.clone(), one.revision)).collect();
            rows.sort_unstable();
            rows
        };
        let expected = revisions(&card.book, &card.id);
        if let Ok(gone) = self.notes_change(|book, _, _, who, _| {
            if revisions(book, who) != expected {
                return Err(Fault::Text(tr!("Decisions changed. Review the list before clearing it.").to_string()));
            }
            Ok(book.clear(who, &project))
        }, cx) {
            self.say_plain_here(tr_n!(gone, "Removed {n} decision", "Removed {n} decisions"), cx);
        }
    }

    /// A press on the line that corrects a decision: its words are in the line, and nothing is changed until it is saved.
    pub(super) fn notes_begin_edit(&mut self, id: DecisionId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        if card.edit.is_some() || card.recovery.is_some() {
            return;
        }
        let Some((seen, text)) = card.book.get(&id).map(|one| (one.revision, one.text.clone())) else { return };
        let text = if card.topics.document.is_some() && card.topics.file.is_some() {
            let Some(words) = self.document_words(card, &id) else {
                self.disk_conflict(cx);
                return;
            };
            words
        } else {
            text
        };
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(tr!("What to keep"), theme, 13.0, window, cx));
        field.update(cx, |field, cx| field.preset(&text, window, cx));
        let multiline = (card.topics.document.is_none() && text.contains('\n')).then(|| {
            let area = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(2, 8).submit_on_enter(false));
            area.update(cx, |input, cx| input.set_value(text, window, cx));
            area
        });
        let focus = multiline.as_ref().map_or_else(|| field.read(cx).focus.clone(), |area| gpui_kit::Focusable::focus_handle(area, cx));
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.choosing = None;
            card.clearing = None;
            card.removing = None;
            let file = card.topics.document.as_ref()
                .and_then(|_| card.topics.file.as_ref()?.as_ref().ok().cloned());
            card.edit = Some(Edit { id, seen, field, file, multiline });
            card.fault = None;
        }
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The correction is saved from the revision that the person was looking at. Where it is refused as stale or unknown the correction ends (the list is read again, and what was changed in the
    /// meantime is what stands); another refusal keeps what was typed.
    pub(super) fn notes_save_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistants.notes.card.as_ref().is_some_and(|card| card.topics.document.is_some()) {
            self.save_document_edit(window, cx);
            return;
        }
        let Some((id, seen, words)) =
            self.assistants.notes.card.as_ref().and_then(|card| card.edit.as_ref()).map(|edit| (edit.id.clone(), edit.seen,
                edit.multiline.as_ref().map_or_else(|| edit.field.read(cx).text().to_string(), |area| area.read(cx).value().to_string())))
        else {
            return;
        };
        let made = self.notes_change(
            |book, now, snapshot, who, project| {
                let at = anchor_of(snapshot, who, project)?;
                book.edit(&at, &id, seen, &words, now)
            },
            cx,
        );
        if matches!(made, Ok(()) | Err(Fault::Stale { .. } | Fault::Unknown(_))) {
            if made.is_err() && let Some(card) = self.assistants.notes.card.as_mut() {
                card.recovery = Some(words);
            }
            self.notes_end_edit(window, cx);
        }
    }

    /// The correction ends without a change, and the keyboard goes back to the line of a new decision.
    pub(super) fn notes_end_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        card.edit = None;
        card.topics.review = None;
        if card.fault.as_deref() == Some(tr!("Save or cancel your edit before switching Projects.")) {
            card.fault = None;
        }
        let focus = if card.topics.document.is_some() { card.focus.clone() } else { card.draft.read(cx).focus.clone() };
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The list that is shown: decisions, background work or history. What was typed stays where it is. The keyboard goes where the list has a place for it (the line of the decisions, the one
    /// being corrected, else the card itself), so that Escape still leaves from a list that has no line.
    pub(super) fn notes_pick_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        let on_a_choice = self.notes_keyboard_on_a_choice(window, cx);
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        if card.topics.document.is_some() && let Some(edit) = &card.edit {
            let focus = edit.focus(cx);
            window.focus(&focus, cx);
            return;
        }
        card.incoming = None;
        card.topics.stop_watch();
        card.topics.close();
        card.topics.document = None;
        card.removing_wake = None;
        card.view = view;
        if view == View::History {
            // Another window may have recorded or removed a wake since this card opened.
            card.base = Rc::new(self.assistants.store.read());
            card.history = card.project().map(|project| self.assistants.notes.wake.journal(&card.id, project)).unwrap_or_default();
            card.history_zone = crate::zone::Zone::local();
            card.fault = None;
        }
        card.removing = None;
        card.choosing = None;
        card.clearing = None;
        let focus = match (view, card.edit.as_ref()) {
            (View::Decisions, Some(edit)) => edit.focus(cx),
            (View::Decisions, None) => card.search.read(cx).focus.clone(),
            _ => card.focus.clone(),
        };
        if !on_a_choice {
            window.focus(&focus, cx);
        }
        if view == View::Background { self.notes_reload(); self.load_activity(window, cx); }
        cx.notify();
    }

    /// Whether the keyboard is on one of the card's own choices, a view or a Project. Pressed from the keyboard it stays there, so that the next Tab goes on from it, and it is only a press of the
    /// pointer that takes the keyboard to where the list has a place for it.
    fn notes_keyboard_on_a_choice(&self, window: &Window, cx: &mut Context<Self>) -> bool {
        let Some(card) = self.assistants.notes.card.as_ref() else { return false };
        let places = (0..=card.places.len()).map(|at| format!("assistant-notes-place-{at}"));
        VIEW_STOPS.iter().map(|name| name.to_string()).chain(places).any(|name| self.assistants.stop_of(&name, cx).is_focused(window))
    }

    /// The Project whose decisions are shown. The keyboard goes to the line of a new decision, and to the card itself where the Project is one that the assistant may not work in any more and
    /// there is no line. The two lines of new background work and the line of a new decision belong to a Project: what was typed in them waits for the one it was typed for, and the Project shown now has
    /// its own. What the last press was refused for was a refusal of the Project that was shown, and is not said over the next.
    pub(super) fn notes_pick_place(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let on_a_choice = self.notes_keyboard_on_a_choice(window, cx);
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        if let Some(edit) = &card.edit {
            let focus = edit.focus(cx);
            window.focus(&focus, cx);
            if card.at() == at {
                return;
            }
            card.fault = Some(tr!("Save or cancel your edit before switching Projects.").to_string());
            cx.notify();
            return;
        }
        card.incoming = None;
        let lines_were = card.whose_lines();
        let draft_was = card.project().cloned();
        if card.recovery.is_some() {
            card.fault = Some(tr!("Restore your unsaved edit first.").to_string());
            cx.notify();
            return;
        }
        card.topics.close();
        card.topics.document = None;
        card.topics.stop_watch();
        card.at = at;
        if card.view == View::History {
            card.history_scroll = gpui_kit::ScrollHandle::new();
            card.base = Rc::new(self.assistants.store.read());
            card.history = card.project().map(|project| self.assistants.notes.wake.journal(&card.id, project)).unwrap_or_default();
        }
        card.filter = Filter::All;
        card.search.update(cx, |field, cx| field.clear(window, cx));
        card.removing = None;
        card.choosing = None;
        card.clearing = None;
        card.fault = None;
        let focus = if card.view == View::Decisions { card.search.read(cx).focus.clone() } else { card.focus.clone() };
        if !on_a_choice {
            window.focus(&focus, cx);
        }
        self.notes_follow_lines(lines_were, window, cx);
        self.notes_follow_draft(draft_was, window, cx);
        self.refresh_up_next();
        self.load_activity(window, cx);
        cx.notify();
    }

    /// Another Project is shown (`before` is the one whose words the line held until now): what was typed is put aside for the Project that it was typed for, and the line holds what was put aside for
    /// the one that is shown now. Nothing that was typed for one Project can be kept in another, and what was typed for a Project is still there when it is shown again.
    fn notes_follow_draft(&mut self, before: Option<ProjectId>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        if card.project() == before.as_ref() {
            return;
        }
        let (id, line) = (card.id.clone(), card.draft.clone());
        if let Some(before) = before {
            let words = line.read(cx).text().to_string();
            self.assistants.notes.unsaved.set_aside(&id, &before, &words);
        }
        self.notes_put_draft_back(window, cx);
    }

    /// What was put aside for the assistant in the Project that is shown is put in the line, and the line is emptied where nothing was: what stands in it is only ever what was typed for the Project it
    /// shows, and none is shown for what is out of reach (it has no line).
    fn notes_put_draft_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let (id, line, project) = (card.id.clone(), card.draft.clone(), card.project().cloned());
        match project.and_then(|project| self.assistants.notes.unsaved.take(&id, &project)) {
            Some(words) => {
                line.update(cx, |field, cx| field.preset(&words, window, cx));
            }
            None => {
                line.update(cx, |field, cx| field.clear(window, cx));
            }
        }
    }

    /// Keep both drafts when a link or a trial hands the keyboard back to the Thread.
    pub(super) fn set_notes_aside(&mut self, cx: &mut Context<Self>) {
        self.notes_set_lines_aside(cx);
        if let Some(card) = self.assistants.notes.card.take()
            && let Some(project) = card.project().cloned()
        {
            let words = card.draft.read(cx).text().to_string();
            self.assistants.notes.unsaved.set_aside(&card.id, &project, &words);
        }
    }

    /// A press on the place that a decision came from: the Thread it names is gone to, by the agent and the conversation and nothing else. What was typed for a new decision is kept for this
    /// assistant and the Project that is shown, and is in the line again when that Project is shown for it; the two lines of new background work are kept for the assistant and the binding they were
    /// typed for.
    pub(super) fn notes_open_source(&mut self, agent: String, session: String, message: Option<u32>, window: &mut Window, cx: &mut Context<Self>) {
        self.set_notes_aside(cx);
        self.focus_current(window, cx);
        self.open_thread_link(&agent, &session, message.map(|number| number as usize), window, cx);
        cx.notify();
    }

    /// A press on the place that a row of the History or a decision came from. Where it is the Thread of a task, the task is asked about again now, from the files of the assistants and the disk as they
    /// are, in the one question that a press on a file of the same task is asked (`delegate_may_read`): the assistant must still answer for it by the Project that it was made in. The list was made when
    /// the card was opened, so a place that was drawn before the Project was taken back or allowed again, or before the assistant was put away, leads nowhere then: the card says so in the words of
    /// the search, reads its lists again, and opens no other Thread in its place. A conversation of the person's own is no task's and opens as it did; the row or the decision itself stays.
    pub(super) fn notes_open_place(&mut self, task: Option<String>, agent: String, session: String, message: Option<u32>, window: &mut Window, cx: &mut Context<Self>) {
        let may = task.as_deref().is_none_or(|task| crate::assistant_tasks::id::OperationId::parse(task).is_some_and(|task| self.delegate_may_read(&task)));
        if !may {
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.fault = Some(crate::task_find::words::gone(&crate::task_find::hit::Gone::Closed));
            }
            self.notes_reload();
            cx.notify();
            return;
        }
        self.notes_open_source(agent, session, message, window, cx);
    }

    /// The keys of the card: Escape ends a correction, then a question about clearing, then leaves; Return saves what is being typed (not while a key is held down).
    fn assistant_notes_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((editing, asked, view)) = self.assistants.notes.card.as_ref().map(|card| (card.edit.is_some(), card.clearing.is_some(), card.view)) else { return };
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                if view == View::Background && let Some(card) = self.assistants.notes.card.as_mut()
                    && !card.inbox.busy && card.inbox.reply.take().is_some() {
                    window.focus(&card.focus, cx);
                    cx.notify();
                    return;
                }
                if view == View::Decisions && let Some(card) = self.assistants.notes.card.as_mut() {
                    if card.adding && !editing {
                        card.adding = false;
                        window.focus(&card.search.read(cx).focus.clone(), cx);
                        cx.notify();
                        return;
                    }
                    if card.incoming.take().is_some() {
                        window.focus(&card.focus, cx);
                        cx.notify();
                        return;
                    }
                    if card.topics.panel.is_some() {
                        card.topics.close();
                        window.focus(&card.focus, cx);
                        cx.notify();
                        return;
                    }
                    if card.removing.take().is_some() {
                        window.focus(&card.focus, cx);
                        cx.notify();
                        return;
                    }
                    if !editing && card.choosing.is_none() && card.topics.document.is_some() {
                        self.leave_topic(window, cx);
                        return;
                    }
                    if !editing && card.choosing.is_none() && (!card.search.read(cx).text().is_empty() || card.filter != Filter::All) {
                        card.filter = Filter::All;
                        card.search.update(cx, |field, cx| field.clear(window, cx));
                        window.focus(&card.focus, cx);
                        cx.notify();
                        return;
                    }
                }
                // A correction that was left open while another list was looked at is not what Escape ends there: it leaves.
                if self.assistants.notes.card.as_ref().is_some_and(|card| card.choosing.is_some()) {
                    self.notes_choose_agent(None, window, cx);
                } else if editing && view == View::Decisions {
                    self.notes_end_edit(window, cx);
                } else if asked {
                    if let Some(card) = self.assistants.notes.card.as_mut() {
                        card.clearing = None;
                    }
                    cx.notify();
                } else {
                    self.leave_assistant_notes(window, cx);
                }
            }
            "enter" => {
                if view == View::Background && self.assistants.notes.card.as_ref().and_then(Card::inbox_reply_field)
                    .is_some_and(|field| field.read(cx).focus.is_focused(window)) {
                    // Only the explicit send action can approve a reply.
                    cx.stop_propagation();
                    return;
                }
                if view == View::Decisions && self.assistants.notes.card.as_ref().is_some_and(|card| card.topics.typing(window, cx)) {
                    cx.stop_propagation();
                    if !event.is_held {
                        self.save_topic_name(window, cx);
                    }
                    return;
                }
                // Return belongs to the card only where words are typed, and it does what the line that has the keyboard is for. A button or a choice that has the keyboard is pressed by Return
                // itself (GPUI does it as the key comes up), and what is typed in a line is then neither kept nor lost by it.
                if view == View::Decisions && self.assistants.notes.card.as_ref().is_some_and(|card| card.search.read(cx).focus.is_focused(window)) {
                    cx.stop_propagation();
                    return;
                }
                let (in_correction, in_draft, in_wake) = self.assistants.notes.card.as_ref().map_or((false, false, false), |card| {
                    (
                        card.edit.as_ref().is_some_and(|edit| edit.field.read(cx).focus.is_focused(window)),
                        card.draft.read(cx).focus.is_focused(window),
                        card.when.read(cx).focus.is_focused(window) || card.what.read(cx).focus.is_focused(window),
                    )
                });
                if !in_correction && !in_draft && !in_wake {
                    return;
                }
                cx.stop_propagation();
                if event.is_held {
                    return;
                }
                if in_correction {
                    self.notes_save_edit(window, cx);
                } else if in_wake {
                    self.notes_make_wake(window, cx);
                } else {
                    self.notes_save_draft(window, cx);
                }
            }
            _ => {}
        }
    }

    /// One line in its well, with the keyboard in it when it is pressed.
    pub(super) fn notes_well(&self, field: &Entity<Field>, name: &'static str, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let focus = field.read(cx).focus.clone();
        let state = if focus.is_focused(window) { FieldState::Focused } else { FieldState::Rest };
        probe::named(
            controls::field_well(&theme, state)
                .id(name)
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, _: &MouseDownEvent, window, cx| {
                        window.focus(&focus, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(div().flex_1().min_w_0().child(field.clone())),
            || name.to_string(),
        )
        .into_any_element()
    }

    pub(super) fn notes_chip(&self, id: String, words: impl Into<SharedString>, cx: &mut Context<Self>,
        act: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let stop = self.assistants.stop_of(&id, cx);
        let chip = controls::chip(SharedString::from(id.clone()), words, theme).on(Tone::Floating)
            .track_focus(&stop).tab_stop(true).key_context(controls::stop_context(id.clone()))
            .focus_visible(move |style| style.shadow(controls::focus_ring(&theme)))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                act(this, window, cx);
            }));
        probe::named(chip, move || id).into_any_element()
    }

    /// A word on a button that does `act` when it is pressed, named for a script.
    pub(super) fn notes_button(
        &self,
        id: String,
        words: impl Into<SharedString>,
        kind: widgets::Kind,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> gpui_kit::AnyElement {
        let name = id.clone();
        let button = widgets::button(SharedString::from(id), words, kind, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            act(this, window, cx);
        }));
        probe::named(button, move || name).into_any_element()
    }

    /// A line of the second size in the ink it is given.
    pub(super) fn notes_line(words: String, ink: Hsla) -> gpui_kit::AnyElement {
        anatomy::sub(ink).child(SharedString::from(words)).into_any_element()
    }

    /// The words of a decision, each of its lines on a line of its own.
    pub(super) fn notes_words(&self, text: &str, id: String) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let lines: Vec<gpui_kit::AnyElement> =
            text.split('\n').map(|row| div().child(SharedString::from(if row.is_empty() { " ".to_string() } else { row.to_string() })).into_any_element()).collect();
        let body = div().min_w_0().flex().flex_col().text_size(px(12.5)).text_color(theme.text).children(lines);
        probe::named(body, move || id).into_any_element()
    }

    /// The agent can name its Thread after the proposal was made. Only read the open Thread of this same binding.
    fn notes_live_title(&self, card: &Card, one: &Decision, session: &str, agent: &str, cx: &gpui_kit::App) -> Option<String> {
        self.panes.iter().find_map(|(&pane, held)| {
            let log = held.terminal.read(cx).chat()?;
            if log.session.as_deref() != Some(session) { return None }
            let tie = self.tie_of_pane(pane, &card.base, cx)?;
            if tie.binding.is_none() || tie.assistant != one.owner || tie.project != one.project || tie.agent != agent { return None }
            let title = log.title.as_deref()?.trim();
            (!title.is_empty() && !title.chars().any(char::is_control) && crate::report::redact(title) == title && !crate::typeahead::looks_secret(title) && !crate::elicit::says_secret(title)).then(|| title.to_string())
        })
    }

    /// The source and its jump share one row, separate from the actions on the decision.
    fn notes_decision(&self, card: &Card, at: usize, one: &Decision, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (id, seen) = (one.id.clone(), one.revision);
        let in_reach = card.project().is_some();
        let editing = card.edit.as_ref().filter(|edit| edit.id == one.id);
        if one.is_accepted() && card.topics.document.is_none() && card.topics.panel.is_none() && editing.is_none()
            && card.expanded_note.as_ref() != Some(&id) && card.removing.as_ref().is_none_or(|(key, _)| key != &id)
        {
            let group = SharedString::from(format!("assistant-notes-row-{at}"));
            let show = id.clone();
            let text = div().id(SharedString::from(format!("assistant-notes-detail-{at}")))
                .flex_1().min_w_0().truncate().cursor_pointer().text_color(theme.text)
                .tooltip(widgets::tip_of(one.text.clone(), None, theme)).child(one.text.clone())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(card) = this.assistants.notes.card.as_mut() {
                        card.expanded_note = Some(show.clone());
                        cx.notify();
                    }
                }));
            let required = in_reach && one.required && one.is_accepted();
            let remove = controls::small_button(SharedString::from(format!("assistant-notes-remove-{at}")), assets::CLOSE, theme)
                .on(Tone::Floating).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if required {
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            card.removing = Some((id.clone(), seen));
                            window.focus(&card.focus, cx);
                        }
                        cx.notify();
                    } else {
                        this.notes_remove(id.clone(), seen, cx);
                    }
                }));
            let age = crate::elapsed::span(crate::manager_notes::now().saturating_sub(one.changed));
            let row = div().id(group.clone()).group(group.clone()).w_full().flex().min_h(px(36.0))
                .items_center().gap(px(design::MD)).px(px(design::MD)).text_size(px(13.0)).shaped(design::Form::Control)
                .lit_shaped(&theme, design::Lit::Row).child(text.font_weight(crate::theme::medium()))
                .child(anatomy::sub(theme.text_dim).child(age))
                .when(card.edit.is_none(), |row| row.child(div().invisible().group_hover(group, |style| style.visible())
                    .child(probe::named(remove, move || format!("assistant-notes-remove-{at}")))));
            return probe::named(row, move || format!("assistant-notes-row-{at}")).into_any_element();
        }
        let mut facts: Vec<String> = Vec::new();
        if card.topics.document.is_some() {
            facts.push(tr_f!("{when} UTC", when = crate::manager_notes::stamp(one.changed.max(one.made), 0)));
        }
        let now = crate::manager_notes::now();
        let review = card.review_settings.as_ref().map_or_else(|| card.book.review(one, now), |prefs| prefs.reminder(&card.book, one, now));
        let days = card.review_settings.as_ref().map_or(crate::assistant_memory::book::review::DEFAULT_DAYS, |prefs| {
            if one.state == State::Proposed { prefs.retention(one.project.as_str()).into() } else { prefs.threshold(one.project.as_str()) }
        });
        if in_reach && one.is_accepted() {
            facts.push(if review.delivered {
                tr!("Sent this version before. New Threads can receive it again.").to_string()
            } else {
                tr!("Eligible for new Threads within the context limit. No delivery recorded for this version.").to_string()
            });
            if review.due {
                facts.push(tr!("Review due. Still active.").to_string());
            }
        }
        if one.state == State::Proposed {
            facts.push(if review.due {
                tr!("Stale proposal. Renewing keeps it pending.").to_string()
            } else {
                tr!("Waiting for your yes").to_string()
            });
        } else if one.required {
            facts.push(tr!("Required").to_string());
        } else {
            facts.push(tr!("Optional").to_string());
        }
        if let Reach::Agent { agent } = &one.reach {
            facts.push(tr_f!("Only for {agent}", agent = agent_name(agent)));
        }
        if one.reach == Reach::Project && in_reach {
            facts.push(tr!("All agents in this Project").to_string());
        }
        if !in_reach {
            facts.push(tr_f!("Project {id}", id = one.project.as_str()));
            facts.push(match card.base.get(&one.owner).map(|owner| owner.is_active()) {
                Some(false) => tr!("Out of reach: the assistant is put away").to_string(),
                _ => tr!("Out of reach: the assistant is not allowed in its Project any more").to_string(),
            });
        }
        // Where it came from: a press goes to that Thread where it is the assistant's own, and otherwise the words say why nothing opens.
        let came = way(&card.base, one, "");
        facts.extend(match &came {
            Way::Nowhere => Some(tr!("Written here").to_string()),
            Way::Open { .. } => None,
            Way::Elsewhere { .. } => Some(tr!("From a Thread on another Computer: it is not opened here").to_string()),
            Way::Earlier(Ended::AgentChanged) => Some(tr!("From a Thread of the agent it had before: it is not opened as the one in use").to_string()),
            Way::Earlier(_) => Some(tr!("From a Thread of an account it had before: it is not opened as the one in use").to_string()),
            Way::NotYours => Some(tr!("Its Thread is not one of this assistant's, so nothing is opened").to_string()),
        });
        let text = match editing {
            Some(edit @ Edit { multiline: Some(area), .. }) => {
                let state = if edit.focus(cx).is_focused(window) { FieldState::Focused } else { FieldState::Rest };
                let well = controls::field_well(&theme, state)
                    .child(Textarea::new(area).xsmall().appearance(false).bordered(false).text_size(px(12.5)).line_height(px(18.0)));
                probe::named(well, || "assistant-notes-edit-line".to_string()).into_any_element()
            }
            Some(edit) => self.notes_well(&edit.field, "assistant-notes-edit-line", window, cx),
            None => self.notes_words(&one.text, format!("assistant-notes-text-{at}")),
        };
        let warn = one.state == State::Proposed || !in_reach;
        // What it is for and where it came from are said on one line, and it is the card's head that says once what is true of every decision in the list.
        let said = (!facts.is_empty())
            .then(|| anatomy::sub(if warn { theme.warn } else { theme.text_dim }).w_full().min_w_0().child(SharedString::from(facts.join(JOINT))));
        // A long Thread title used to push Keep and Dismiss beyond the card. Only the title can shrink.
        let origin = if let (Way::Open { agent, session, message }, Some(source)) = (came, one.source.as_ref()) {
            let safe_title = super::assistant_proposal::provenance::public_title;
            let live = source.task.is_none().then(|| self.notes_live_title(card, one, &session, &agent, cx)).flatten();
            let title = live.as_deref().and_then(safe_title)
                .or_else(|| safe_title(&source.title))
                .unwrap_or_else(|| tr!("a Thread")).to_string();
            let words = tr_f!("From {title}", title = title);
            let jump = match message {
                Some(number) if super::assistant_proposal::user_source(one) => tr_f!("Open message {n}", n = number),
                _ if matches!(crate::assistant_memory::source::fingerprints(one), Ok(Some(_))) => tr!("Open reply").to_string(),
                Some(number) => tr_f!("Open message {n}", n = number),
                None => tr!("Open Thread").to_string(),
            };
            let shown = one.clone();
            let button = self.notes_chip(format!("assistant-notes-source-{at}"), jump, cx, move |this, window, cx| {
                this.return_to_decision(&shown, window, cx);
            });
            let label = anatomy::sub(theme.text_dim).flex_1().min_w_0().truncate().id(SharedString::from(format!("assistant-notes-origin-{at}")))
                .tooltip(widgets::tip_of(words.clone(), None, theme)).child(SharedString::from(words));
            Some(div().w_full().min_w_0().flex().items_center().gap(px(design::SM)).child(label)
                .children((card.edit.is_none() && card.recovery.is_none()).then_some(button)))
        } else {
            None
        };
        let mut acts: Vec<gpui_kit::AnyElement> = Vec::new();
        let can_limit = in_reach && one.is_accepted() && one.reach == Reach::Project && card.agents.len() > 1;
        if editing.is_some() {
            let save = if card.topics.document.is_none() { tr!("Save") }
                else if card.topics.review.is_some() { tr!("Confirm edit") }
                else { tr!("Review edit") };
            let displayed = card.topics.review.clone();
            let editor = card.edit.as_ref().map(|one| one.field.clone());
            acts.push(self.notes_button(format!("assistant-notes-edit-save-{at}"), save, widgets::Kind::Primary, cx, move |this, window, cx| {
                if this.assistants.notes.card.as_ref().is_some_and(|card| {
                    card.edit.as_ref().map(|one| &one.field) == editor.as_ref()
                        && match (&displayed, &card.topics.review) {
                            (None, None) => true,
                            (Some(before), Some(now)) => Rc::ptr_eq(before, now),
                            _ => false,
                        }
                }) {
                    this.notes_save_edit(window, cx);
                }
            }));
            acts.push(self.notes_chip(format!("assistant-notes-edit-cancel-{at}"), tr!("Cancel"), cx, |this, window, cx| this.notes_end_edit(window, cx)));
        } else if card.edit.is_some() {
            // The open editor owns this revision until Save or Escape.
        } else if card.removing.as_ref().is_some_and(|(key, revision)| key == &id && *revision == seen) {
            let gone = id.clone();
            acts.push(self.notes_button(format!("assistant-notes-confirm-{at}"), tr!("Remove required rule"), widgets::Kind::Primary, cx,
                move |this, _, cx| this.notes_remove(gone.clone(), seen, cx)));
            acts.push(self.notes_chip(format!("assistant-notes-cancel-{at}"), tr!("Cancel"), cx, |this, window, cx| {
                if let Some(card) = this.assistants.notes.card.as_mut() {
                    card.removing = None;
                    window.focus(&card.focus, cx);
                }
                cx.notify();
            }));
        } else if can_limit && card.choosing.as_ref() == Some(&id) {
            for agent in &card.agents {
                let (narrow, key) = (id.clone(), agent.clone());
                acts.push(self.notes_chip(
                    format!("assistant-notes-narrow-{at}-{key}"),
                    tr_f!("Only for {agent}", agent = agent_name(agent)), cx,
                    move |this, _, cx| this.notes_narrow(narrow.clone(), seen, key.clone(), cx),
                ));
            }
            acts.push(self.notes_chip(format!("assistant-notes-scope-cancel-{at}"), tr!("Cancel"), cx, |this, window, cx| {
                this.notes_choose_agent(None, window, cx);
            }));
        } else {
            if in_reach && card.topics.ready() && !card.topics.index.names.is_empty() && card.recovery.is_none() {
                let key = id.clone();
                acts.push(self.notes_chip(format!("assistant-notes-topic-move-{at}"), tr!("Move to topic"), cx,
                    move |this, _, cx| {
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            card.topics.panel = Some(topic::Panel::Move(key.clone(), seen));
                            cx.notify();
                        }
                    }));
            }
            if in_reach && one.state == State::Proposed {
                if review.due {
                    let pending = id.clone();
                    acts.push(self.notes_chip(format!("assistant-notes-renew-{at}"), tr!("Renew proposal"), cx, move |this, _, cx| {
                        let _ = this.notes_change(|book, now, snapshot, who, project| {
                            let anchor = anchor_of(snapshot, who, project)?;
                            book.renew_proposal(&anchor, &pending, seen, now, days)
                        }, cx);
                    }));
                }
                let keep = one.clone();
                acts.push(self.notes_chip(format!("assistant-notes-keep-{at}"), tr!("Approve"), cx, move |this, _, cx| this.notes_accept(&keep, cx)));
            }
            if in_reach && card.recovery.is_none() && (card.topics.document.is_none() || !one.text.contains('\n')) {
                let edit = id.clone();
                acts.push(self.notes_chip(format!("assistant-notes-edit-{at}"), tr!("Edit"), cx, move |this, window, cx| this.notes_begin_edit(edit.clone(), window, cx)));
            }
            if in_reach && !one.before.is_empty() {
                let back = id.clone();
                let label = if one.before.first().is_some_and(|prior| prior.reach != one.reach) {
                    tr!("Restore Project scope")
                } else {
                    tr!("Undo")
                };
                acts.push(self.notes_chip(format!("assistant-notes-undo-{at}"), label, cx, move |this, _, cx| this.notes_undo(back.clone(), seen, cx)));
            }
            if in_reach && one.is_accepted() {
                let key = id.clone();
                let pinned = super::assistant_review::pinned(one);
                let label = if pinned { tr!("Unpin") } else { tr!("Pin") };
                acts.push(self.notes_chip(format!("assistant-notes-pin-{at}"), label, cx, move |this, _, cx| {
                    let _ = this.notes_change(|book, now, snapshot, who, project| {
                        book.set_pinned(&anchor_of(snapshot, who, project)?, &key, seen, !pinned, now)
                    }, cx);
                }));
            }
            if in_reach && one.is_accepted() && (one.reach == Reach::Project || one.required) {
                let (rule, require) = (id.clone(), !one.required);
                let words = if require { tr!("Make required") } else { tr!("Make optional") };
                acts.push(self.notes_chip(format!("assistant-notes-require-{at}"), words, cx, move |this, window, cx| {
                    this.notes_require(rule.clone(), seen, require, window, cx);
                }));
            }
            if can_limit {
                let rule = id.clone();
                acts.push(self.notes_chip(format!("assistant-notes-scope-{at}"), tr!("Scope"), cx, move |this, window, cx| {
                    this.notes_choose_agent(Some(rule.clone()), window, cx);
                }));
            }
            if in_reach && !review.due && (one.state == State::Proposed || one.is_accepted()) {
                let current = id.clone();
                acts.push(self.notes_chip(format!("assistant-notes-stale-{at}"), tr!("Mark stale"), cx, move |this, _, cx| {
                    let _ = this.notes_change(|book, _, snapshot, who, project| {
                        let anchor = anchor_of(snapshot, who, project)?;
                        book.mark_stale(&anchor, &current, seen)
                    }, cx);
                }));
            }
            if in_reach && one.is_accepted() && review.due {
                let current = id.clone();
                acts.push(self.notes_chip(format!("assistant-notes-review-{at}"), tr!("Still current"), cx, move |this, _, cx| {
                    let _ = this.notes_change(|book, now, snapshot, who, project| {
                        let anchor = anchor_of(snapshot, who, project)?;
                        book.reaffirm_after(&anchor, &current, seen, now, days)
                    }, cx);
                }));
            }
            let words = if one.state == State::Proposed { tr!("Dismiss") } else { tr!("Forget") };
            let gone = id.clone();
            let one_required = one.required && one.is_accepted();
            acts.push(self.notes_chip(format!("assistant-notes-remove-{at}"), words, cx, move |this, window, cx| {
                if in_reach && one_required {
                    if let Some(card) = this.assistants.notes.card.as_mut() {
                        card.removing = Some((gone.clone(), seen));
                        card.clearing = None;
                        card.choosing = None;
                        window.focus(&card.focus, cx);
                    }
                    cx.notify();
                } else {
                    this.notes_remove(gone.clone(), seen, cx);
                }
            }));
        }
        if card.topics.panel.is_some() {
            acts.clear();
        }
        if let Some(topic::Panel::Move(key, revision)) = &card.topics.panel
            && key == &id && *revision == seen && in_reach && card.edit.is_none()
        {
            acts = self.topic_targets(card, one, cx);
        }
        if card.expanded_note.as_ref() == Some(&id) && card.edit.is_none() && card.removing.is_none() && card.topics.panel.is_none() {
            acts.push(self.notes_chip(format!("assistant-notes-collapse-{at}"), tr!("Show less"), cx, |this, _, cx| {
                if let Some(card) = this.assistants.notes.card.as_mut() { card.expanded_note = None; }
                cx.notify();
            }));
        }
        // A delivery summary needs the full line even with just two available actions.
        let buttons = (!acts.is_empty()).then(|| div().w_full().min_w_0().flex().flex_wrap()
            .items_center().justify_end().gap(px(design::XS)).children(acts));
        let row = div()
            .id(SharedString::from(format!("assistant-notes-row-{at}")))
            .w_full()
            .flex()
            .flex_col()
            .gap(px(design::XS))
            .px(px(design::MD))
            .py(px(design::SM))
            .child(text)
            .children(origin)
            .children(said)
            .children(buttons);
        probe::named(row, move || format!("assistant-notes-row-{at}")).into_any_element()
    }

    /// One Project of the chips that choose which decisions are shown.
    fn notes_place_chip(&self, card: &Card, at: usize, name: String, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let id = format!("assistant-notes-place-{at}");
        let chip = controls::chip(SharedString::from(id.clone()), name.clone(), self.theme).on(Tone::Floating).selected(card.at() == at);
        // The press is the box round the chip's, so that Return and Space on the stop of the Tab key press it as a click does.
        let stop = self.assistants.stop_of(&id, cx);
        let boxed = div()
            .id(SharedString::from(format!("{id}-stop")))
            .max_w_full()
            .overflow_hidden()
            .tooltip(widgets::tip_of(name, None, self.theme))
            .child(chip)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.notes_pick_place(at, window, cx);
            }));
        probe::named(controls::key_stop(boxed, &stop, id.clone(), &self.theme), move || id).into_any_element()
    }

    /// The icon buttons keep the same keyboard stops as the actions they replace.
    pub(super) fn notes_icon(&self, key: &'static str, icon: &'static str, label: &'static str, cx: &mut Context<Self>) -> controls::IconButton {
        let theme = self.theme;
        let stop = self.assistants.stop_of(key, cx);
        let button = controls::icon_button(key, icon, theme).on(Tone::Floating).tip(label, None)
            .track_focus(&stop).tab_stop(true).key_context(controls::stop_context(key))
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
        probe::named(button, || key.into())
    }

    /// Each popup keeps the identity and revision the person saw when opening it.
    fn notes_menu(&mut self, kind: NotesMenu, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        use NotesAction as Act;
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let (theme, owner, project, revision) = (self.theme, card.id.clone(), card.project().cloned(), card.book.revision());
        let workspace = cx.entity().downgrade();
        let mut items = Vec::new();
        let mut add = |group, id: String, label: String, icon, action| {
            let (workspace, owner, project) = (workspace.clone(), owner.clone(), project.clone());
            let item = controls::menu_item(move |_, _| {
                let look = controls::MenuLook { icon, ..Default::default() };
                probe::named(controls::menu_line(label.clone(), look, true, theme), || id.clone())
            }).on_click(move |_, window, cx| {
                workspace.update(cx, |this, cx| {
                    this.close_tab_menu(window, cx);
                    let Some(card) = this.assistants.notes.card.as_ref() else { return };
                    if card.id != owner || card.project() != project.as_ref() || card.view != View::Decisions { return }
                    this.notes_action(action, revision, window, cx);
                }).ok();
            });
            items.push((group, item));
        };
        let layer = match kind {
            NotesMenu::Filters => {
                for choice in [Filter::All, Filter::Proposed, Filter::Saved, Filter::Required, Filter::Optional] {
                    let (key, label) = choice.item();
                    let group = u8::from(matches!(choice, Filter::Required | Filter::Optional));
                    add(group, key.into(), label.into(), (choice == card.filter).then_some(assets::CHECK), Act::Filter(choice));
                }
                "assistant-notes-filters"
            }
            NotesMenu::Places => {
                for i in 0..card.count() {
                    let label = card.places.get(i).map(Place::chip).unwrap_or_else(|| tr!("Not allowed any more").into());
                    add(0, format!("assistant-notes-place-{i}"), label, (i == card.at()).then_some(assets::CHECK), Act::Place(i));
                }
                "assistant-notes-places"
            }
            NotesMenu::Actions => {
                if !card.has_actions() { return }
                if card.can_manage() {
                    add(0, "assistant-memory-import".into(), tr!("Import from clipboard").into(), Some(assets::PASTE), Act::Import);
                }
                if card.base.get(&owner).is_some_and(|one| one.is_active()) {
                    add(0, "assistant-notes-personality".into(), tr!("Edit personality").into(), Some(assets::SPARKLES), Act::Personality);
                }
                if card.can_manage() && let Some(target) = &project {
                    if card.topics.ready() {
                        add(1, "assistant-notes-tidy".into(), tr!("Review tidy-up").into(), Some(assets::RELOAD), Act::Tidy);
                        add(1, "assistant-notes-journal".into(), tr!("Change journal").into(), Some(assets::HISTORY), Act::Journal);
                    }
                    if card.book.of(&owner, target).any(Decision::is_accepted) {
                        add(2, "assistant-memory-markdown".into(), tr!("Copy Markdown").into(), Some(assets::COPY), Act::Copy(true));
                        add(2, "assistant-memory-json".into(), tr!("Copy JSON").into(), Some(assets::COPY), Act::Copy(false));
                    }
                }
                "assistant-notes-actions"
            }
        };
        let width = if matches!(kind, NotesMenu::Filters) { 160.0 } else { 220.0 };
        let popup = controls::build_menu(window, cx, None, move |menu, _, _| controls::grouped(menu.min_w(px(width)), items));
        self.show_tab_menu(layer, None, at, popup, window, cx);
    }

    fn notes_action(&mut self, action: NotesAction, revision: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        match action {
            NotesAction::Place(at) => self.notes_pick_place(at, window, cx),
            NotesAction::Filter(choice) => {
                card.topics.close_move();
                card.filter = choice;
                card.removing = None;
                card.choosing = None;
                window.focus(&self.assistants.stop_of(choice.item().0, cx), cx);
                cx.notify();
            }
            _ if !card.has_actions() => return,
            NotesAction::Personality => {
                let profile = card.id.clone();
                self.open_persona(profile, window, cx);
            }
            _ if !card.can_manage() => return,
            NotesAction::Import => {
                let raw = cx.read_from_clipboard().and_then(|clip| clip.text()).unwrap_or_default();
                if let Some(rows) = transfer::decode(&raw) {
                    card.incoming = Some(Rc::new(rows));
                    card.fault = None;
                    window.focus(&card.focus, cx);
                } else {
                    card.fault = Some(tr!("Copy a valid Markdown or JSON memory export first.").into());
                }
                cx.notify();
            }
            NotesAction::Copy(markdown) => {
                let Some(target) = card.project() else { return };
                let book = self.assistants.notes.memory.inspect();
                let rows = book.of(&card.id, target).filter(|one| one.is_accepted()).map(|one| one.text.as_str()).collect::<Vec<_>>();
                if book.found().forbids_writing().is_none() && book.revision() == revision
                    && anchor_of(&self.assistants.store.read(), &card.id, Some(target)).is_ok()
                    && let Some(text) = transfer::encode(&rows, markdown) {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
                    let count = rows.len();
                    self.say_here(tr_f!("Saved decisions copied: {count}", count = count), false, cx);
                } else {
                    self.notes_reload();
                    self.say_here(tr!("Can’t copy decisions. Review the list and try again.").to_string(), true, cx);
                }
            }
            NotesAction::Tidy => self.review_tidy(cx),
            NotesAction::Journal => self.show_memory_journal(window, cx),
        }
    }

    fn notes_location(&self, card: &Card, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (name, explanation) = match card.places.get(card.at()) {
            Some(place) => {
                let name = if place.home || place.name.is_empty() { nothing_kept_words(place.home) } else { &place.name };
                let scope = if card.in_its_own_folder() {
                    tr!("In its own folder on this Computer, for this assistant alone").to_string()
                } else {
                    tr_f!("In {project} on this Computer, for this assistant alone", project = name)
                };
                (format!("{name}{JOINT}{}", crate::this_computer::in_a_list()), scope)
            }
            None => (tr!("Not allowed any more").into(), tr!("Not allowed any more").into()),
        };
        let chip = controls::chip("assistant-notes-location", name, theme).on(Tone::Floating).icon(assets::FOLDER)
            .tooltip(widgets::tip_of(explanation, Some(tr!("Only what you say yes to is told to its new work, and it never gives permission to do anything")), theme));
        if card.count() <= 1 {
            return div().flex().child(chip).into_any_element();
        }
        let key = "assistant-notes-location-picker";
        let picker = div().id(key).max_w_full().child(chip.chevron()).on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.notes_menu(NotesMenu::Places, event.position(), window, cx);
        }));
        let stop = self.assistants.stop_of(key, cx);
        div().flex().child(probe::named(controls::key_stop(picker, &stop, key, &theme), || key.into())).into_any_element()
    }

    fn notes_decisions_view(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let mut out: Vec<gpui_kit::AnyElement> = Vec::new();
        if let Some(name) = &card.topics.document {
            return self.topic_document(card, name, window, cx);
        }
        if let Some(fault) = card.book.found().forbids_writing() {
            out.push(Self::notes_line(fault_words(&fault), theme.danger));
        }
        if let Found::SetAside(_) = card.book.found() {
            out.push(Self::notes_line(tr!("The file of the decisions could not be read and was kept beside itself: the list starts empty").to_string(), theme.warn));
        }
        if let Some(topic::Panel::Tidy(draft, index)) = &card.topics.panel {
            out.extend(self.tidy_preview(draft, *index));
            return out;
        }
        let query = card.search.read(cx).text().trim().to_lowercase();
        let (tag, term) = memory_query(&query);
        if let Some(topic::Panel::Journal(rows)) = &card.topics.panel {
            out.push(self.notes_well(&card.search, "assistant-notes-search", window, cx));
            out.push(Self::notes_line(tr!("Change journal").into(), theme.text));
            out.push(Self::notes_line(tr!("Removed text isn’t kept. Enter the original decision below to restore it.").into(), theme.text_dim));
            if rows.is_empty() {
                out.push(Self::notes_line(tr!("No recorded changes in this Project.").into(), theme.text_dim));
            }
            let matches = rows.iter().filter(|line| {
                (tag.is_none() || memory_query(line).0 == tag) && line.to_lowercase().contains(term)
            });
            out.extend(matches.map(|line| Self::notes_line(line.clone(), theme.text)));
            return out;
        }
        let shown = card.shown();
        let manage = card.can_manage();
        if manage && card.topics.panel.is_none() && let Some(project) = card.project() {
            if let Some(rows) = &card.incoming {
                out.push(Self::notes_line(tr!("Review before saving as optional Project decisions").into(), theme.text));
                for (i, text) in rows.iter().enumerate() {
                    out.push(self.notes_words(text, format!("assistant-import-row-{i}")));
                }
                let pending = rows.clone();
                let target = project.clone();
                out.push(self.notes_button("assistant-import-save".into(), tr!("Save"), widgets::Kind::Primary, cx, move |this, _, cx| {
                    let Some(card) = this.assistants.notes.card.as_ref() else { return };
                    if card.project() != Some(&target) || !card.incoming.as_ref().is_some_and(|rows| Rc::ptr_eq(rows, &pending)) { return }
                    let result = this.notes_change(|book, now, snapshot, who, project| {
                        transfer::merge(book, &anchor_of(snapshot, who, project)?, &pending, now)
                    }, cx);
                    if let Ok(count) = result {
                        if let Some(card) = this.assistants.notes.card.as_mut() { card.incoming = None; }
                        this.say_here(tr_f!("New decisions saved: {count}", count = count), false, cx);
                    }
                }));
                out.push(self.notes_button("assistant-import-cancel".into(), tr!("Cancel"), widgets::Kind::Quiet, cx, |this, _, cx| {
                    if let Some(card) = this.assistants.notes.card.as_mut() { card.incoming = None; }
                    cx.notify();
                }));
                return out;
            }
        }
        let now = crate::manager_notes::now();
        let expired = |one: &Decision| card.review_settings.as_ref().is_some_and(|prefs| prefs.stale_offer(one, now));
        // Keep the original probe indices and revision checks even when the list is filtered.
        let mut matches: Vec<_> = shown.iter().enumerate().filter(|(_, one)| {
            let title = one.source.as_ref().filter(|source| !query.is_empty() && !source.title.chars().any(char::is_control)
                && matches!(way(&card.base, one, ""), Way::Open { .. }) && crate::report::redact(&source.title) == source.title)
                .map_or("", |source| source.title.as_str());
            if card.project().is_some() && card.filter == Filter::All && query.is_empty() && expired(one)
                && !card.edit.as_ref().is_some_and(|edit| edit.id == one.id) {
                return false;
            }
            card.edit.as_ref().is_some_and(|edit| edit.id == one.id)
                || memory_match(tag, super::assistant_review::pinned(one), false, false)
                    && card.filter.matches_topic(one.state == State::Proposed, one.required, term, &one.text, title,
                    card.project().and_then(|_| card.topics.index.group(&one.id)))
        }).collect();
        // A topic may contain both kinds. Split before grouping so a
        // proposal cannot be presented under an approved topic heading.
        let approved = matches.split_off(matches.partition_point(|(_, one)| one.state == State::Proposed));
        let waiting = matches.len();
        if card.clearing.is_none() && card.edit.is_none() && card.topics.panel.is_none() {
            let search = self.notes_well(&card.search, "assistant-notes-search", window, cx);
            let search = div().min_w_0().flex_1().child(search)
                .on_mouse_down(gpui_kit::MouseButton::Right, cx.listener(|this, event: &gpui_kit::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.notes_menu(NotesMenu::Filters, event.position, window, cx);
                }));
            let mut row = div().flex().w_full().gap(px(design::SM)).items_center().child(search);
            if manage && !card.adding {
                let add = controls::chip("assistant-notes-add", tr!("Add"), theme).icon(assets::PLUS).on(Tone::Floating)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            card.adding = true;
                            window.focus(&card.draft.read(cx).focus.clone(), cx);
                            cx.notify();
                        }
                    }));
                row = row.child(div().child(probe::named(add, || "assistant-notes-add".into()))
                    .on_mouse_down(gpui_kit::MouseButton::Right, cx.listener(|this, event: &gpui_kit::MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.notes_menu(NotesMenu::Actions, event.position, window, cx);
                    })));
            }
            out.push(row.into_any_element());
            if card.adding { out.extend(self.notes_new_decision(card, window, cx)); }
        }
        if waiting > 0 {
            let heading = anatomy::caption_with(&theme, tr!("Waiting for approval"), anatomy::count(&theme, waiting));
            let proposals = matches.into_iter().map(|(at, one)| self.notes_decision(card, at, one, window, cx));
            out.push(anatomy::section(heading, anatomy::rows(&theme, proposals)).into_any_element());
        }
        // A live reply can be saved before there are any persisted proposals.
        if manage && query.is_empty() && card.topics.panel.is_none() && let Some(project) = card.project() {
            self.answer_choices(&card.id, project, &card.book, &mut out, cx);
        }
        let mut matches = approved;
        if manage && query.is_empty() && card.topics.panel.is_none() {
            let count = shown.iter().filter(|one| expired(one)).count();
            if count > 0 {
                out.push(Self::notes_line(tr_f!("Stale proposals in Proposed: {n}", n = count), theme.warn));
            }
        }
        if manage && card.topics.panel.is_none() && card.topics.has_feedback() {
            out.push(self.topic_tools(card, window, cx));
        }
        if let Some(words) = &card.recovery {
            out.push(Self::notes_line(tr!("Your unsaved edit").to_string(), theme.warn));
            out.push(self.notes_words(words, "assistant-notes-recovery-text".into()));
            out.push(self.notes_button("assistant-notes-recover".into(), tr!("Restore to draft"), widgets::Kind::Secondary, cx, |this, window, cx| {
                let Some(card) = this.assistants.notes.card.as_mut() else { return };
                if card.project().is_none() || !card.draft.read(cx).text().is_empty() {
                    card.fault = Some(tr!("Save your draft first.").to_string());
                } else if let Some(words) = card.recovery.take() {
                    card.recovery_row = None;
                    card.draft.update(cx, |field, cx| field.preset(&words, window, cx));
                    let focus = card.draft.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                cx.notify();
            }));
        }
        if card.count() == 0 {
            out.push(Self::notes_line(tr!("It is allowed in no Project yet, so nothing can be kept for it: allow one in its settings first").to_string(), theme.text_dim));
        }
        let mut rows = Vec::new();
        if card.project().is_some() && !card.topics.index.names.is_empty() {
            let sections: Vec<_> = card.topics.index.sections(&mut matches, |(_, one)| &one.id).collect();
            for (at, (name, range)) in sections.into_iter().enumerate() {
                let count = range.len();
                if count > 0 || (name.is_some() && manage && query.is_empty() && card.filter == Filter::All) {
                    let total = if let Some(topic) = name && (!query.is_empty() || card.filter != Filter::All) {
                        shown.iter().filter(|one| card.topics.index.group(&one.id) == Some(topic)).count()
                    } else {
                        count
                    };
                    rows.push(self.topic_heading(card, name, at, total, manage && card.topics.ready(), cx));
                }
                for &(row, one) in &matches[range] {
                    rows.push(self.notes_decision(card, row, one, window, cx));
                }
            }
        } else {
            rows.extend(matches.into_iter().map(|(at, one)| self.notes_decision(card, at, one, window, cx)));
        }
        if card.filter == Filter::All && let Some(project) = card.project() {
            if tag == Some(MemoryTag::Suppressed) {
                for one in card.book.of(&card.id, project).filter(|one| one.state == State::Retired && one.text.to_lowercase().contains(term)) {
                    rows.push(Self::notes_line(format!("{} · {}", tr!("Retired"), one.text), theme.text_dim));
                }
                rows.push(self.notes_button("assistant-suppressed-journal".into(), tr!("Change journal"), widgets::Kind::Quiet, cx,
                    |this, window, cx| this.show_memory_journal(window, cx)));
            }
            if memory_match(tag, false, true, false)
                && let Some(tie) = card.base.binding_of(&card.id, Part::Talks, project)
                && tie.who.host.is_empty() && tie.conversation.is_some() {
                let target = crate::assistant_memory::context::Use { assistant: &card.id, project, host: &tie.who.host,
                    agent: &tie.who.agent, account: &tie.who.account, key: tie.id.as_str(), binding: Some(&tie.id) };
                let index = crate::assistant_memory::capture::inherited(&card.book, &card.base, &target, &[]);
                for text in index.inherited().iter().filter(|text| text.to_lowercase().contains(term)) {
                    rows.push(Self::notes_line(format!("{} · {text}", tr!("Inherited")), theme.text_dim));
                }
            }
        }
        if rows.is_empty() && card.count() > 0 && query.is_empty() && card.filter == Filter::All {
            rows.push(div().flex().flex_col().items_center().gap(px(design::XS)).py(px(design::LG))
                .child(glyph(assets::BOOK, controls::ICON, theme.text_faint))
                .child(anatomy::row_title(&theme, tr!("No decisions yet")))
                .child(anatomy::sub(theme.text_dim).child(tr!("New work follows what you add here"))).into_any_element());
        } else if rows.is_empty() && waiting == 0 && (!query.is_empty() || card.filter != Filter::All) {
            rows.push(anatomy::sub(theme.text_dim).p(px(design::MD)).child(tr!("No matching decisions")).into_any_element());
        }
        if !rows.is_empty() {
            let list = anatomy::rows(&theme, rows).id("assistant-notes-list");
            if card.filter == Filter::Proposed { out.push(list.into_any_element()); }
            else { out.push(anatomy::section(anatomy::caption(&theme, tr!("Approved memory")), list).into_any_element()); }
        }
        let mut upkeep = Vec::new();
        if manage && card.topics.panel.is_none() && card.topics.ready() && let Some(project) = card.project() {
            if let Some(prefs) = &card.review_settings {
                upkeep.push(anatomy::row(&theme, tr!("Tidy up"), Some(tr!("Nothing changes until you approve").into()),
                    self.memory_period(&card.id, project, prefs, cx)).into_any_element());
            }
            upkeep.push(anatomy::row(&theme, tr!("Review tidy-up"), Some(tr!("See what it would merge or retire").into()),
                self.notes_chip("assistant-memory-tidy".into(), tr!("Review"), cx, |this, _, cx| this.review_tidy(cx))).into_any_element());
            upkeep.push(anatomy::row(&theme, tr!("Topics"), Some(tr!("Group decisions by subject").into()),
                self.notes_chip("assistant-memory-topic".into(), tr!("New topic"), cx,
                    |this, window, cx| this.topic_editor(None, window, cx))).into_any_element());
            let journal = anatomy::navigation(&theme, "assistant-memory-journal", tr!("Change journal"), Some(tr!("Every approved change, newest first").into()))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.show_memory_journal(window, cx);
                }));
            upkeep.push(self.bot_navigation(journal, "assistant-memory-journal", cx));
        }
        if card.topics.panel.is_none() {
            upkeep.push(self.memory_suggestions(card, cx));
            out.push(anatomy::section(anatomy::caption(&theme, tr!("Upkeep")), anatomy::rows(&theme, upkeep)).into_any_element());
        }
        out
    }

    /// The line to type a new decision in, and the button that keeps it. It stands under the list, outside what scrolls, so that it is always where the keyboard is, however many decisions
    /// there are. There is none where the Project that is shown is one that the assistant may not work in any more.
    fn notes_new_decision(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        card.project()?;
        let well = self.notes_well(&card.draft, "assistant-notes-draft", window, cx);
        let save = self.notes_button("assistant-notes-save".to_string(), tr!("Add"), widgets::Kind::Primary, cx, |this, window, cx| this.notes_save_draft(window, cx));
        Some(div().flex().flex_none().items_center().gap(px(design::SM)).child(div().flex_1().min_w_0().child(well)).child(save).into_any_element())
    }

    /// The list of what it did: one row for each run or event that was left, and for each what it cost as far as anyone said.
    fn notes_history_view(&self, card: &Card, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let moment = now();
        let mut out = Vec::new();
        if card.places.len() > 1 {
            let chips: Vec<_> = card.places.iter().enumerate().map(|(at, place)| self.notes_place_chip(card, at, place.chip(), cx)).collect();
            out.push(div().flex().flex_wrap().gap(px(design::XS)).children(chips).into_any_element());
        }
        if card.history.rows.is_empty() {
            out.push(Self::notes_line(tr!("Nothing has run in the background yet").to_string(), theme.text_dim));
            return out;
        }
        let zone = &card.history_zone;
        out.push(Self::notes_line(tr!("A look that finds nothing new asks no model and costs nothing. Spend is only what the agent reported").to_string(), theme.text_dim));
        let rows: Vec<gpui_kit::AnyElement> = card
            .history
            .rows
            .iter()
            .take(MOST_HISTORY)
            .enumerate()
            .map(|(at, row)| {
                let ink = match row.outcome.kind() {
                    Kind::Worked if row.outcome == Outcome::Running => theme.text_dim,
                    Kind::Worked => theme.ok,
                    Kind::WaitingForYou => theme.warn,
                    Kind::Failed => theme.danger,
                    Kind::Unchanged | Kind::Unavailable | Kind::Stopped => theme.text_faint,
                };
                let what = if row.what.is_empty() { tr!("Background work that was removed").to_string() } else { row.what.clone() };
                let title = div()
                    .id(SharedString::from(format!("assistant-notes-history-title-{at}")))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .tooltip(widgets::tip_of(what.clone(), None, theme))
                    .child(SharedString::from(what));
                let mut lines = vec![
                    div()
                        .flex()
                        .items_center()
                        .gap(px(design::SM))
                        .child(title)
                        .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(crate::elapsed::ago(moment.saturating_sub(row.at).max(0)))))
                        .into_any_element(),
                ];
                if let Some(detail) = super::assistant_space::run_history::timing(row, zone) {
                    lines.push(Self::notes_line(detail, theme.text_dim));
                }
                lines.push(Self::notes_line(super::assistant_space::run_history::outcome(row), ink));
                if !row.because.is_empty() {
                    lines.push(Self::notes_line(row.because.clone(), theme.text_dim));
                }
                if let Some(count) = crate::assistant_triggers::history::earlier_slots(row) {
                    lines.push(Self::notes_line(tr_n!(count, "{n} earlier slot was skipped", "{n} earlier slots were skipped"), theme.text_faint));
                } else if row.repeats > 0 {
                    lines.push(Self::notes_line(tr_n!(row.repeats, "Came {n} more time and was left alone", "Came {n} more times and was left alone"), theme.text_faint));
                }
                lines.push(Self::notes_line(spend_words(row.spend), theme.text_faint));
                lines.extend(self.history_threads(card, row, at, cx));
                lines.extend(self.history_rule(card, row, at, cx));
                let boxed = div()
                    .id(SharedString::from(format!("assistant-notes-history-{at}")))
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(design::XS))
                    .px(px(design::SM))
                    .py(px(design::SM))
                    .bg(design::wash(&theme))
                    .shaped(design::Form::Control)
                    .children(lines);
                probe::named(boxed, move || format!("assistant-notes-history-{at}")).into_any_element()
            })
            .collect();
        out.push(div().id("assistant-notes-history").flex().flex_col().gap(px(design::XS)).children(rows).into_any_element());
        out
    }

    /// The card, or nothing while none is open.
    pub(super) fn render_assistant_notes(&self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        self.ensure_look_timer(cx);
        if !self.assistants.notes.unsent.captures.is_empty() {
            let owner = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = owner.update(cx, |this, cx| this.prune_memory_captures(cx));
            });
        }
        // Keep the exact project, filters and unsaved fields alive without mounting two input layers.
        if self.assistants.persona.is_some() {
            return None;
        }
        let Some(card) = &self.assistants.notes.card else {
            probe::forget_named("assistant-notes");
            return None;
        };
        let theme = self.theme;
        let active = if card.view == View::Decisions { BotTab::Memory } else { BotTab::Automations };
        let head = self.bot_heading(card.base.get(&card.id)?, active, cx);
        let body: Vec<gpui_kit::AnyElement> = match card.view {
            View::Decisions => self.notes_decisions_view(card, window, cx),
            View::Background => self.activity_view(card, window, cx),
            View::History => self.notes_history_view(card, cx),
        };
        // A refusal belongs with the controls, even when the last decision is several screens away.
        let fault = card.fault.as_ref().map(|words| div().flex_none().child(Self::notes_line(words.clone(), theme.danger)));

        let location = (card.count() > 1).then(|| self.notes_location(card, cx));
        // The list is what scrolls. The head, the line of a new decision and the foot keep their places, and the list gives way to them: the cap is a little under what is left, and the frame is
        // bounded by the window as well, so that the card is inside it however the lines of the head wrap.
        let scroll = div()
            .id(match card.view {
                View::History => "assistant-notes-history-body",
                View::Background => "assistant-notes-background-body",
                View::Decisions if card.topics.document.is_some() => "assistant-notes-document-body",
                View::Decisions => "assistant-notes-body",
            })
            .flex()
            .flex_col()
            .min_h_0()
            .gap(px(design::LG))
            .overflow_y_scroll()
            .flex_1()
            .when(card.view == View::History, |body| body.track_scroll(&card.history_scroll))
            .children(body);
        let scroll = probe::named(scroll, || "assistant-notes-body".to_string());
        let footer = if card.view == View::Decisions {
            if card.topics.panel.is_some() {
                Some(self.topic_tools(card, window, cx))
            } else if card.topics.document.is_some() {
                Some(self.topic_back(cx))
            } else {
                None
            }
        } else { None };

        let frame = self.bot_settings_frame(size)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(head.flex_none())
            .children(location)
            .child(scroll)
            .children(fault)
            .children(footer);
        Some(
            div()
                .id("assistant-notes-layer")
                // Where the keyboard is, a mode's keys are never heard (`keymap::modes::TEXT_PLACES`).
                .key_context(modes::ASSISTANT_NOTES)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .bg(super::assistant_sheet::sheet_scrim())
                .track_focus(&card.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.assistant_notes_key(event, window, cx)))
                // A click away leaves, and what was typed is not kept.
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| { window.prevent_default(); this.leave_assistant_notes(window, cx); }))
                .child(probe::named(frame, || "assistant-notes".to_string()))
                .into_any_element(),
        )
    }
}

/// Match the scoped journal against the current card by identity, even for watches with identical names.
fn history_watch<'a>(target: &str, mut runs: impl Iterator<Item = &'a str>, mut watches: impl Iterator<Item = (bool, &'a str)>) -> Option<usize> {
    if !runs.any(|id| id == target) {
        return None;
    }
    watches.position(|(owned, id)| owned && id == target)
}

#[cfg(test)]
mod history_links {
    use super::{history_watch, memory_match, memory_query, MemoryTag};

    #[test]
    fn memory_tags_narrow_the_keyword_without_matching_prefixes() {
        let (tag, term) = memory_query("#pinned  build");
        assert_eq!(term, "build");
        assert!(memory_match(tag, true, false, false));
        assert!(!memory_match(tag, false, true, true));
        assert_eq!(memory_query("pinnedness"), (None, "pinnedness"));
        assert_eq!(memory_query("suppressed"), (Some(MemoryTag::Suppressed), ""));
        assert!(memory_match(memory_query("inherited").0, false, true, false));
    }

    #[test]
    fn only_a_current_watch_with_a_run_in_this_project_can_expand() {
        let find = |runs: &[&str], watches: &[(bool, &str)]| history_watch("b", runs.iter().copied(), watches.iter().copied());
        assert_eq!(find(&["b", "a"], &[(true, "a"), (true, "b")]), Some(1));
        assert_eq!(find(&["b"], &[(true, "a")]), None);
        assert_eq!(find(&["a"], &[(true, "b")]), None);
        assert_eq!(find(&["b"], &[(false, "b")]), None);
    }
}

impl Workspace {
    fn live_workers(&self, cx: &gpui_kit::App) -> std::collections::HashSet<String> {
        self.panes.values().filter_map(|pane| {
            let term = pane.terminal.read(cx);
            matches!(super::assistants::pulse_of(pane, term), crate::assistants::lines::Pulse::Working)
                .then(|| term.session().map(str::to_owned)).flatten()
        }).collect()
    }

    /// Consent lasts only while a matching local Thread is open. Dropping its state cancels in-flight permits.
    fn prune_memory_captures(&mut self, cx: &gpui_kit::App) {
        if self.assistants.notes.unsent.captures.is_empty() { return }
        let people = self.assistants_seen().snapshot;
        let open: std::collections::HashSet<_> = self.panes.iter().filter_map(|(&pane, held)| {
            let log = held.terminal.read(cx).chat()?;
            if log.over || log.previewing() { return None }
            let tie = self.tie_of_pane(pane, &people, cx)?;
            tie.binding.filter(|_| tie.host.is_empty())
        }).collect();
        self.assistants.notes.unsent.captures.retain(|binding, _| open.contains(binding));
    }

    /// The notes layer is mounted even while Settings is shut. Arm once per
    /// local window. Scans never depend on an Automation or a running agent.
    fn ensure_look_timer(&self, cx: &mut Context<Self>) {
        if cfg!(test) || self.machine.is_some() || self.assistants.notes.timer.replace(true) { return }
        cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |ws, cx| ws.step_look_around(cx)).is_err() { break }
                cx.background_executor().timer(std::time::Duration::from_secs(60)).await;
            }
        }).detach();
    }

    /// One turn of the background Look around schedule. A bot that was never
    /// hydrated in this window loads its saved findings at once; after that a
    /// scan starts only when its cadence is on and a project is due.
    pub(in crate::workspace) fn step_look_around(&mut self, cx: &mut Context<Self>) {
        self.prune_memory_captures(cx);
        if self.machine.is_some() { return }
        let people = self.assistants_seen().snapshot;
        if !crate::assistants::opening::readable(&people) { return }
        self.assistants.notes.activity.retain(|id, _| people.get(id).is_some_and(|one| {
            one.is_active() && one.host.is_empty() && !one.allowed.is_empty()
        }));
        let now = self.notes_now();
        let starts: Vec<AssistantId> = people.active()
            .filter(|one| one.host.is_empty() && !one.allowed.is_empty())
            .filter(|one| !crate::assistant_availability::paused(one.id.as_str()))
            .filter(|one| match self.assistants.notes.activity.get(&one.id) {
                None => true,
                Some(data) => data.cadence != Cadence::Off && Self::look_due(&people, one, data, now),
            })
            .map(|one| one.id.clone())
            .collect();
        for id in starts { self.start_look(id, None, cx); }
    }

    /// Give one bot a look now when it was just resumed or its cadence is due.
    pub(in crate::workspace) fn refresh_bot_look(&mut self, id: AssistantId, cx: &mut Context<Self>) {
        if self.machine.is_some() || crate::assistant_availability::paused(id.as_str()) { return }
        let people = self.assistants_seen().snapshot;
        let Some(one) = people.get(&id).filter(|one| one.is_active() && one.host.is_empty() && !one.allowed.is_empty()) else { return };
        let now = self.notes_now();
        let due = match self.assistants.notes.activity.get(&id) {
            None => true,
            Some(data) => data.cadence != Cadence::Off && Self::look_due(&people, one, data, now),
        };
        if due { self.start_look(id, None, cx); }
    }

    /// Whether any project this bot may read is uninitialized or due now.
    fn look_due(people: &Snapshot, one: &crate::assistants::record::Assistant, data: &Activity, now: i64) -> bool {
        one.allowed.iter().filter(|p| look::grant(people, &one.id, &p.project).is_some())
            .any(|p| data.projects.get(&look::key(p)).is_none_or(|board| board.next.is_none_or(|at| at <= now)))
    }

    fn start_look(&mut self, id: AssistantId, project: Option<ProjectId>, cx: &mut Context<Self>) {
        if self.machine.is_some() || !self.assistants.notes.scanning.insert(id.clone()) { return }
        let store = self.assistants.store.clone();
        let tasks = self.delegate.stores.tasks.clone();
        let live = self.live_workers(cx);
        let now = self.notes_now();
        let owner = id.clone();
        let manual = project.is_some();
        let notify = manual || self.assistants.notes.card.as_ref().is_some_and(|c| c.view == View::Background && c.id == id);
        let work = cx.background_executor().spawn(async move {
            look::scan(store, tasks, &owner, project.as_ref(), now, &live)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |ws, cx| {
                ws.assistants.notes.scanning.remove(&id);
                if ws.machine.is_some() { return }
                let open = ws.assistants.notes.card.as_ref().is_some_and(|c| c.view == View::Background && c.id == id);
                match result {
                    Ok(value) => {
                        let changed = ws.assistants.notes.activity.get(&id) != Some(&value);
                        ws.assistants.notes.activity.insert(id, value);
                        if open { ws.refresh_activity(); }
                        if changed || manual || open { cx.notify(); }
                    }
                    Err(why) if open => ws.activity_error(why, cx),
                    _ => {}
                }
            });
        }).detach();
        if notify { cx.notify(); }
    }

    fn suggestions_enabled(id: &AssistantId, data: &Activity) -> bool {
        data.cadence != Cadence::Off && !crate::assistant_availability::paused(id.as_str())
    }

    pub(super) fn unseen_up_next_count(&self, id: &AssistantId) -> usize {
        if self.machine.is_some() { return 0 }
        let Some(data) = self.assistants.notes.activity.get(id).filter(|s| Self::suggestions_enabled(id, s)) else { return 0 };
        let people = self.assistants_seen().snapshot;
        let Some(one) = people.get(id) else { return 0 };
        one.allowed.iter().filter(|p| look::grant(&people, id, &p.project).is_some())
            .filter_map(|p| data.projects.get(&look::key(p))).map(Board::unseen).sum()
    }

    pub(super) fn open_up_next(&mut self, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        let people = self.assistants.store.inspect();
        let project = people.get(id).and_then(|one| one.allowed.iter().find(|p| {
            look::grant(&people, id, &p.project).is_some() && self.assistants.notes.activity.get(id)
                .filter(|s| Self::suggestions_enabled(id, s)).and_then(|s| s.projects.get(&look::key(p))).is_some_and(|b| b.unseen() > 0)
        })).map(|p| &p.project);
        self.open_assistant_notes_in(id.clone(), View::Background, project, window, cx);
    }

    fn activity_error(&mut self, why: String, cx: &mut Context<Self>) {
        if let Some(card) = self.assistants.notes.card.as_mut() { card.fault = Some(why); }
        cx.notify();
    }

    fn load_activity(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut().filter(|c| c.view == View::Background) else { return };
        card.activity.all = false;
        card.activity.evidence = None;
        self.refresh_inbox(InboxAction::Load, cx);
        self.load_notes_access();
        self.refresh_activity();
        if let Some(card) = self.assistants.notes.card.as_ref() {
            let text = card.activity.data.focus.clone();
            card.focus_prompt.update(cx, |field, cx| field.preset(&text, window, cx));
        }
        let now = self.notes_now();
        let due = self.assistants.notes.card.as_ref().filter(|c| c.view == View::Background).and_then(|card| {
            let board = card.activity.scope.as_ref().and_then(|scope| card.activity.data.projects.get(scope))?;
            (Self::suggestions_enabled(&card.id, &card.activity.data)
                && board.next.is_some_and(|at| at <= now)).then(|| card.id.clone())
        });
        if let Some(id) = due { self.refresh_bot_look(id, cx); }
    }

    pub(super) fn refresh_activity(&mut self) {
        let Some(card) = self.assistants.notes.card.as_mut().filter(|c| c.view == View::Background) else { return };
        let people = self.assistants.store.inspect();
        let id = &card.id;
        card.activity.scope = None;
        card.activity.unavailable = Some(look::unavailable());
        let Some(project) = card.project().cloned() else { return };
        let Some(place) = look::grant(&people, id, &project) else { return };
        let scope = look::key(place);
        let shown = if card.activity.all { 5 } else { 3 };
        let book = self.delegate.stores.tasks.read();
        if !matches!(book.found(), crate::assistant_tasks::file::Found::Read | crate::assistant_tasks::file::Found::Nothing) || !book.unread().is_empty() {
            card.activity.unavailable = Some(tr!("Bot activity did not load.").to_owned());
            return;
        }
        let current = look::rows(&people, &book, id, &project);
        card.activity.task_revision = book.revision();
        card.activity.task_controls = current.iter().filter_map(|row| {
            let op = book.get(&crate::assistant_tasks::id::OperationId::parse(&row.id)?)?;
            Some((row.id.clone(), TaskControl::of(op)))
        }).collect();
        let now = (self.assistants.notes.at)();
        let result = Activity::change(&look::path(id), |s| {
            let enabled = Self::suggestions_enabled(id, s);
            let board = s.projects.entry(scope.clone()).or_default();
            if board.next.is_none() { board.next = s.cadence.next(now, &card.history_zone); }
            board.observe_current(current, &book, now.max(0) as u64);
            if enabled { board.mark_seen(shown); }
            Ok(())
        });
        match result {
            Ok(data) => {
                self.assistants.notes.activity.insert(id.clone(), data.clone());
                card.activity.data = data;
                card.activity.scope = Some(scope);
                card.activity.version = self.delegate.task_revision.get();
                card.activity.unavailable = None;
            }
            Err(why) => card.activity.unavailable = Some(why),
        }
    }

    fn edit_activity(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Activity, &str, i64) -> Result<(), String>) {
        let Some(card) = self.assistants.notes.card.as_ref().filter(|c| c.view == View::Background) else { return };
        let people = self.assistants.store.inspect();
        let Some(place) = card.project().and_then(|project| look::grant(&people, &card.id, project))
            .filter(|p| card.activity.scope.as_ref() == Some(&look::key(p)) && self.machine.is_none()) else {
            return self.activity_error(look::unavailable(), cx);
        };
        let result = Activity::change(&look::path(&card.id), |s| edit(s, &look::key(place), self.notes_now()));
        match result {
            Ok(_) => {
                if let Some(c) = self.assistants.notes.card.as_mut() { c.fault = None; }
                self.refresh_activity();
                cx.notify();
            }
            Err(why) => self.activity_error(why, cx),
        }
    }

    /// Match the sidebar's saved and locally archived Thread checks.
    fn suggestion_home(&self, people: &Snapshot, id: &AssistantId, project: &ProjectId) -> Option<crate::assistants::id::BindingId> {
        people.get(id)?.home_binding(project, |tie| {
            let Some(session) = tie.conversation.as_deref() else { return false };
            let past = self.assistant_session_row(&tie.who.agent, session);
            past.is_some_and(|p| p.archived) || self.thread_marks(&tie.who.agent, session, past.map(|p| p.at)).1
        }).map(|tie| tie.id.clone())
    }

    fn start_suggestion(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        use super::assistants::Act;
        let Some(card) = self.assistants.notes.card.as_ref().filter(|c| c.view == View::Background) else { return };
        let (id, Some(project), Some(scope)) = (card.id.clone(), card.project().cloned(), card.activity.scope.clone()) else { return };
        let people = self.assistants.store.inspect();
        if self.machine.is_some() || !look::grant(&people, &id, &project).is_some_and(|p| look::key(p) == scope) {
            return self.activity_error(look::unavailable(), cx);
        }
        if let Err(why) = crate::assistant_availability::check(id.as_str()) { return self.activity_error(why, cx) }
        let missing = || tr!("That suggestion is no longer listed.").to_owned();
        let file = look::path(&id);
        let expected = card.activity.data.projects.get(&scope).and_then(|b| b.draft(key, false).ok()).map(str::to_owned);
        let Ok(data) = Activity::read(&file) else { return self.activity_error(missing(), cx) };
        let Some(ask) = data.projects.get(&scope).and_then(|b| b.draft(key, false).ok())
            .filter(|ask| Some(*ask) == expected.as_deref()) else { return self.activity_error(missing(), cx) };
        if !Self::suggestions_enabled(&id, &data) { return self.activity_error(missing(), cx) }
        let home = self.suggestion_home(&people, &id, &project);
        let retry = tr!("Open the assistant’s Thread again");
        if let Some(binding) = &home {
            self.open_bound_thread(&id, &project, binding.as_str(), window, cx);
        } else {
            // With no Home yet only a new, unbound conversation can receive this draft.
            let act = self.assistant_act_in(id.as_str(), Some(&project), cx);
            if !matches!(act, Act::Begin { .. } | Act::Front(_))
                || !matches!(self.assistant_do(act, window, cx), crate::open_door::Said::Went | crate::open_door::Said::Opened) {
                return self.activity_error(retry.into(), cx);
            }
        }
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let (key, ask) = (key.to_owned(), ask.to_owned());
        self.when_thread_up(pane, retry, move |this, chat, window, cx| {
            if !this.assistants.notes.card.as_ref().is_some_and(|c| c.view == View::Background && c.id == id
                && c.project() == Some(&project) && c.activity.scope.as_ref() == Some(&scope)) { return }
            let people = this.assistants.store.inspect();
            let current = this.suggestion_home(&people, &id, &project);
            if !this.tabs.get(this.active).is_some_and(|tab| tab.focused == pane)
                || home.is_some() && home != current
                || !look::grant(&people, &id, &project).is_some_and(|place| look::key(place) == scope)
                || !this.tie_of_pane(pane, &people, cx).is_some_and(|tie| tie.assistant == id && tie.project == project && tie.binding == current)
            {
                return this.activity_error(retry.into(), cx);
            }
            let saved = Activity::change(&file, |s| {
                if !Self::suggestions_enabled(&id, s) { return Err(missing()) }
                let b = s.projects.get_mut(&scope).ok_or_else(missing)?;
                let occupied = chat.read(cx).has_draft(cx) || !chat.read(cx).draft(cx).is_empty() || chat.read(cx).editing_draft(cx).is_some();
                if b.draft(&key, occupied)? != ask || ask.is_empty() { return Err(missing()) }
                chat.update(cx, |view, cx| view.add_text(&ask, window, cx));
                if chat.read(cx).draft(cx) != ask { return Err(retry.to_owned()) }
                b.hide(&key, true)
            });
            match saved {
                Ok(state) => { this.assistants.notes.activity.insert(id.clone(), state); }
                Err(why) => return this.activity_error(why, cx),
            }
            this.set_notes_aside(cx);
            this.space_conversation(pane, &id, cx);
            this.focus_pane(pane, window, cx);
            cx.notify();
        }, window, cx);
    }
}

impl Workspace {
    pub(super) fn look_cadences() -> [(Cadence, &'static str); 5] {
        [(Cadence::Off, tr!("Off")), (Cadence::Weekdays, tr!("Every 4 hours (weekdays)")),
            (Cadence::TwoHours, tr!("Every 2 hours")), (Cadence::Twice, tr!("Twice daily")),
            (Cadence::Morning, tr!("Every morning"))]
    }

    fn cadence_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let editor = card.focus_prompt.entity_id();
        let scope = card.activity.scope.clone();
        let selected = card.activity.data.cadence;
        let id = card.id.clone();
        let theme = self.theme;
        let owner = cx.weak_entity();
        let popup = controls::build_menu(window, cx, None, move |mut menu, _, _| {
            for (i, (value, label)) in Self::look_cadences().into_iter().enumerate() {
                let owner = owner.clone();
                let scope = scope.clone();
                let id = id.clone();
                let item = controls::menu_item(move |_, _| {
                    let look = controls::MenuLook { icon: (value == selected).then_some(assets::CHECK), ..Default::default() };
                    let line = controls::menu_line(label, look, true, theme);
                    probe::named(line, move || format!("bot-look-cadence-{i}"))
                }).on_click(move |_, window, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        if !this.assistants.notes.card.as_ref().is_some_and(|c| c.focus_prompt.entity_id() == editor
                            && c.activity.scope == scope && c.view == View::Background) { return }
                        this.edit_activity(cx, |s, _, now| {
                            if s.cadence != value {
                                s.cadence = value;
                                let next = value.next(now, &crate::zone::Zone::local());
                                for board in s.projects.values_mut() {
                                    let due = board.next.is_none_or(|at| at <= now);
                                    board.next = if value != Cadence::Off && due { Some(now) } else { next };
                                }
                            }
                            Ok(())
                        });
                        if value != Cadence::Off { this.refresh_bot_look(id.clone(), cx); }
                    });
                });
                menu = menu.item(item);
            }
            menu
        });
        self.show_tab_menu("bot-look-cadence-menu", None, window.mouse_position(), popup, window, cx);
    }

    fn look_next_when(paused: bool, cadence: Cadence, running: bool, next: Option<i64>, now: i64) -> String {
        if paused { return tr!("This assistant is paused").to_owned() }
        if running { return tr!("Checking…").to_owned() }
        if cadence == Cadence::Off { return tr!("Off").to_owned() }
        match next {
            Some(at) if at > now => tr_f!("Next in {time}", time = crate::elapsed::span(at - now)),
            _ => tr!("Due now").to_owned(),
        }
    }

    fn set_model_assist(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let owner = card.id.clone();
        if enabled && (look::assist::endpoint().is_none() || crate::assistant_availability::paused(owner.as_str())) { return }
        self.edit_activity(cx, |s, _, _| {
            if !enabled { look::assist::revoke(&owner); }
            s.llm_assist = enabled;
            Ok(())
        });
    }

    fn retry_model_assist(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref().filter(|c| c.view == View::Background && c.activity.data.llm_assist)
            else { return };
        if self.machine.is_some() { return }
        let people = self.assistants.store.inspect();
        let Some(place) = card.project().and_then(|p| look::grant(&people, &card.id, p)) else { return };
        if card.activity.scope.as_ref() != Some(&look::key(place)) { return }
        let Some(runner) = look::assist::Runner::configured(&card.id) else { return };
        let work = cx.background_executor().spawn(async move { runner.retry() });
        cx.spawn(async move |this, cx| {
            work.await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }).detach();
        cx.notify();
    }

    fn look_section(&self, card: &Card, board: &Board, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let data = &card.activity.data;
        let paused = crate::assistant_availability::paused(card.id.as_str());
        let running = self.assistants.notes.scanning.contains(&card.id);
        let disabled = running || !Self::suggestions_enabled(&card.id, data);
        let key = "bot-look-now";
        let look = controls::chip(key, if running { tr!("Looking…") } else { tr!("Look now") }, theme)
            .icon(assets::EYE).on(Tone::Floating)
            .when(disabled, |chip| chip.opacity(controls::DISABLED).cursor_default())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if disabled { return }
                let Some(c) = this.assistants.notes.card.as_ref() else { return };
                let Some(project) = c.project().cloned() else { return };
                this.start_look(c.id.clone(), Some(project), cx);
            }));
        let head = anatomy::caption_with(&theme, tr!("Look around"), probe::named(look, move || key.into()));
        let label = Self::look_cadences().into_iter().find(|(value, _)| *value == data.cadence).map_or(tr!("Off"), |(_, name)| name);
        let cadence = controls::select_chip("bot-look-cadence", label, false, &theme).max_w(px(200.0))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.cadence_menu(window, cx);
            }));
        let mut rows = vec![anatomy::row(&theme, tr!("Look around"), Some(tr!("Reads its folder and suggests what to do next").into()),
            probe::named(cadence, || "bot-look-cadence".into())).into_any_element()];
        let now = self.notes_now();
        let endpoint = look::assist::endpoint();
        let state = look::assist::status(&card.id);
        let mut llm = div().flex().items_center().gap(px(design::SM));
        if data.llm_assist && endpoint.is_some() && state.failure.is_some() && !state.checking && !paused {
            llm = llm.child(self.notes_chip("bot-look-llm-retry".into(), tr!("Retry"), cx,
                |this, _, cx| this.retry_model_assist(cx)));
        }
        if data.llm_assist {
            llm = llm.child(self.notes_chip("bot-look-llm-off".into(), tr!("Disable"), cx,
                |this, _, cx| this.set_model_assist(false, cx)));
        } else if endpoint.is_some() && !paused {
            llm = llm.child(self.notes_chip("bot-look-llm-on".into(), tr!("Enable"), cx,
                |this, _, cx| this.set_model_assist(true, cx)));
        } else {
            llm = llm.child(probe::named(anatomy::sub(theme.text_dim).child(tr!("Unavailable")), || "bot-look-llm-on".into()));
        }
        let hint = if endpoint.is_none() {
            tr!("Local checks and quoted memory drafts only").to_owned()
        } else if paused {
            tr!("This assistant is paused").to_owned()
        } else if !data.llm_assist {
            tr!("Off").to_owned()
        } else {
            super::assistant_notes_background::model_status(state, now)
        };
        rows.push(anatomy::row(&theme, tr!("Use small model"), Some(hint),
            probe::named(llm, || "bot-look-llm-assist".into())).into_any_element());
        if let Some(endpoint) = endpoint {
            let scope = [tr!("Prompt"), tr!("File name or relative path in this folder"), tr!("Commits"),
                tr!("Tasks"), tr!("Your messages")].join(" · ");
            rows.push(anatomy::footnote(&theme, format!("{} · {}
{scope}", endpoint.host, endpoint.model))
                .pb(px(design::SM)).into_any_element());
        }
        let mut times = Vec::new();
        if let Some(at) = board.last {
            times.push(tr_f!("Last looked {age}", age = crate::elapsed::ago(now.saturating_sub(at).max(0))));
        }
        times.push(Self::look_next_when(paused, data.cadence, running, board.next, now));
        if data.cadence != Cadence::Off {
            let prompt = self.notes_well(&card.focus_prompt, "bot-look-focus", window, cx);
            let save = self.notes_chip("bot-look-save".into(), tr!("Save focus"), cx, |this, _, cx| {
                let Some(card) = this.assistants.notes.card.as_ref() else { return };
                let focus = card.focus_prompt.read(cx).text().trim().to_owned();
                if crate::graphemes::head(&focus, 500) != focus || crate::assistant_grants::scrub::text(&focus) != focus {
                    return this.activity_error(tr!("Use up to 500 characters without private information.").into(), cx);
                }
                this.edit_activity(cx, |s, _, _| { s.focus = focus; Ok(()) });
            });
            rows.push(div().px(px(design::MD)).min_h(px(36.0)).flex().items_center().gap(px(design::SM))
                .child(div().flex_1().min_w_0().child(prompt)).child(save).into_any_element());
        }
        let block = div().flex().flex_col().child(anatomy::rows(&theme, rows))
            .when(!times.is_empty(), |block| block.child(anatomy::footnote(&theme, times.join(" · "))
                .when(paused, |note| note.text_color(theme.warn))));
        anatomy::section(head, block).into_any_element()
    }

    fn activity_view(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let panel = &card.activity;
        let board = panel.scope.as_ref().and_then(|scope| panel.data.projects.get(scope));
        let mut out = Vec::new();
        out.extend(self.inbox_section(card, window, cx));
        let mut pending = self.pending_automation_rows(card, cx);
        if let Some(board) = board {
            if panel.version != self.delegate.task_revision.get() {
                let owner = cx.weak_entity();
                cx.defer(move |cx| {
                    let _ = owner.update(cx, |this, cx| { this.refresh_activity(); this.refresh_up_next(); cx.notify(); });
                });
            }
            out.push(self.look_section(card, board, window, cx));
        } else {
            let retry = self.notes_chip("bot-activity-retry".into(), tr!("Retry"), cx,
                |this, window, cx| { this.load_activity(window, cx); cx.notify(); });
            let why = panel.unavailable.clone().unwrap_or_else(look::unavailable);
            out.push(anatomy::section(anatomy::caption(&theme, tr!("Look around")),
                anatomy::group(&theme).child(anatomy::row(&theme, why, None, retry))).into_any_element());
        }
        let suggestions = board.filter(|_| Self::suggestions_enabled(&card.id, &panel.data));
        let visible: Vec<_> = suggestions.into_iter().flat_map(|b| &b.items).filter(|s| s.visible()).collect();
        let count = pending.len() + visible.len();
        let shown = if panel.all { 5 } else { 3 };
        for (i, suggestion) in visible.iter().take(shown).enumerate() {
            let (start, dismiss, snooze) = (suggestion.id.clone(), suggestion.id.clone(), suggestion.id.clone());
            let key = format!("bot-next-dismiss-{i}");
            let close = controls::icon_button(SharedString::from(key.clone()), assets::CLOSE, theme)
                .on(Tone::Floating).tip_said(tr!("Dismiss"), None)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.edit_activity(cx, |state, scope, _| state.projects.get_mut(scope).ok_or_else(look::unavailable)?.hide(&dismiss, false));
                }));
            let actions = div().flex().items_center().gap(px(design::XS))
                .child(self.notes_chip(format!("bot-next-start-{i}"), tr!("Start"), cx,
                    move |this, window, cx| this.start_suggestion(&start, window, cx)))
                .child(self.notes_chip(format!("bot-next-snooze-{i}"), tr!("Snooze 1 day"), cx, move |this, _, cx| {
                    this.edit_activity(cx, |state, scope, now| state.projects.get_mut(scope).ok_or_else(look::unavailable)?.snooze(&snooze, now));
                }))
                .child(probe::named(close, move || key));
            let age = crate::elapsed::ago(self.notes_now().saturating_sub(suggestion.created_at).max(0));
            // The title describes the action. Show the file or commit before the age so identical actions are distinguishable.
            let source = suggestion.source.trim();
            let detail = if source.is_empty() {
                tr_f!("From Look around · {age}", age = age)
            } else {
                let tail = crate::graphemes::tail(source, 40);
                let prefix = if tail.len() < source.len() { "…" } else { "" };
                format!("{prefix}{tail} · {age}")
            };
            let row = anatomy::row(&theme, suggestion.title.clone(), Some(detail), actions)
                .id(SharedString::from(format!("bot-next-{i}")))
                .tooltip(widgets::tip_with(suggestion.reason.clone(), suggestion.source.clone(), theme));
            pending.push(row.into_any_element());
        }
        if count == 0 {
            pending.push(anatomy::row(&theme, tr!("No pending suggestions"),
                suggestions.map(|_| tr!("Look now to check its folder").into()), div()).into_any_element());
        }
        if visible.len() > 3 {
            pending.push(self.notes_chip("bot-next-more".into(), if panel.all { tr!("Show less") } else { tr!("Show all") }, cx, |this, _, cx| {
                if let Some(card) = this.assistants.notes.card.as_mut() { card.activity.all = !card.activity.all; }
                this.refresh_activity();
                cx.notify();
            }));
        }
        if visible.len() > 1 {
            let ids = visible.iter().map(|item| item.id.clone()).collect::<Vec<_>>();
            pending.push(self.notes_chip("bot-next-clear".into(), tr!("Clear all"), cx, move |this, _, cx| {
                this.edit_activity(cx, |state, scope, _| {
                    let board = state.projects.get_mut(scope).ok_or_else(look::unavailable)?;
                    for id in &ids { board.hide(id, false)?; }
                    Ok(())
                });
            }));
        }
        if suggestions.is_some_and(|b| b.unseen() > 0) {
            pending.push(self.notes_chip("bot-next-seen".into(), tr!("Mark seen"), cx, |this, _, cx| {
                this.edit_activity(cx, |s, scope, _| {
                    s.projects.get_mut(scope).ok_or_else(look::unavailable)?.mark_seen(5);
                    Ok(())
                });
            }));
        }
        let heading = anatomy::caption_with(&theme, tr!("Up next"), anatomy::count(&theme, count));
        out.push(anatomy::section(heading, anatomy::rows(&theme, pending)).into_any_element());
        out.push(self.automation_section(card, window, cx));
        out.extend(self.notes_access(cx));
        let mut tabs = controls::segmented(theme);
        for (key, label, tasks) in [("bot-activity", tr!("Activity"), false), ("bot-tasks", tr!("Tasks"), true)] {
            let button = controls::segment(key, label, tasks == panel.tasks, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(card) = this.assistants.notes.card.as_mut() {
                        card.activity.tasks = tasks;
                        if tasks { this.inspect_activity(None, cx); }
                        cx.notify();
                    }
                }));
            tabs = tabs.child(probe::named(button, move || key.into()));
        }
        let content = if panel.tasks {
            match board {
                Some(board) => self.task_board(card, board, cx),
                None => vec![anatomy::sub(theme.warn).p(px(design::MD)).child(panel.unavailable.clone().unwrap_or_else(look::unavailable)).into_any_element()],
            }
        } else { self.recent_activity(card, board) };
        out.push(anatomy::section(anatomy::caption_with(&theme, tr!("Activity"), tabs), anatomy::rows(&theme, content)).into_any_element());
        out
    }

    fn recent_activity(&self, card: &Card, board: Option<&Board>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let mut events: Vec<_> = card.history.rows.iter().map(|row| {
            let what = if row.what.is_empty() { tr!("Background work that was removed") } else { &row.what };
            (row.at, format!("{what} · {}", super::assistant_space::run_history::outcome(row)))
        }).collect();
        if let Some(board) = board {
            if let Some(at) = board.last { events.push((at, tr!("Look around").to_owned())); }
            for task in &board.tasks {
                if board.marks.get(&task.id).is_some_and(|mark| mark.cleared) { continue }
                events.extend(task.attempts.iter().map(|a| (a.at as i64, format!("{} · {}", task.title, a.outcome))));
            }
        }
        if events.is_empty() {
            return vec![anatomy::sub(theme.text_dim).p(px(design::MD)).child(tr!("Nothing yet")).into_any_element()];
        }
        events.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        let now = self.notes_now();
        events.into_iter().take(MOST_HISTORY).map(|(at, text)| {
            div().min_h(px(36.0)).px(px(design::MD)).flex().items_center().gap(px(design::SM))
                .child(anatomy::label(&theme, crate::elapsed::span(now.saturating_sub(at).max(0))).w(px(44.0)).flex_none()
                    .font_features(controls::card_kit::tabular()))
                .child(div().truncate().min_w_0().text_size(px(13.0)).text_color(theme.text).child(text)).into_any_element()
        }).collect()
    }

    /// Rebuild warnings off the drawing thread. A replacement attempt or a
    /// revoked grant invalidates the result even if the title stayed the same.
    fn inspect_activity(&mut self, only: Option<&str>, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        let (Some(scope), Some(project)) = (card.activity.scope.clone(), card.project().cloned()) else { return };
        let Some(board) = card.activity.data.projects.get(&scope) else { return };
        let owner = card.id.clone();
        let store = self.assistants.store.clone();
        let tasks = self.delegate.stores.tasks.clone();
        let mut tickets = Vec::new();
        for row in &board.tasks {
            if only.is_some_and(|key| key != row.id) || board.marks.get(&row.id).is_some_and(|m| m.cleared) { continue }
            let Some(attempt) = row.attempts.last() else { continue };
            let Some(receipt) = &attempt.evidence.receipt else { continue };
            if attempt.evidence.warnings.is_none() && !attempt.evidence.partial
                && card.activity.inspecting.insert(receipt.clone()) {
                tickets.push((row.id.clone(), receipt.clone()));
            }
            if tickets.len() == 5 { break }
        }
        if tickets.is_empty() { return }
        let target = (owner.clone(), scope.clone());
        let work = cx.background_executor().spawn(async move {
            tickets.into_iter().map(|(key, receipt)| {
                let warnings = look::inspect_attempt(&store, &tasks, &owner, &project, &scope, &key, &receipt);
                (key, receipt, warnings)
            }).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let results = work.await;
            let _ = this.update(cx, |ws, cx| {
                let Some(card) = ws.assistants.notes.card.as_mut().filter(|c| c.id == target.0
                    && c.activity.scope.as_ref() == Some(&target.1) && c.view == View::Background) else { return };
                for (_, receipt, _) in &results { card.activity.inspecting.remove(receipt); }
                if results.iter().all(|(_, _, warnings)| warnings.is_none()) { return }
                ws.refresh_activity();
                ws.edit_activity(cx, |data, scope, _| {
                    let board = data.projects.get_mut(scope).ok_or_else(look::unavailable)?;
                    for (key, receipt, warnings) in results {
                        if let Some(warnings) = warnings
                            && let Some(attempt) = board.tasks.iter_mut().find(|t| t.id == key)
                                .and_then(|t| t.attempts.last_mut()).filter(|a| a.evidence.receipt.as_ref() == Some(&receipt)) {
                            attempt.evidence.warnings = Some(warnings);
                        }
                    }
                    Ok(())
                });
            });
        }).detach();
    }

    fn activity_thread(&mut self, key: &str, changed: u64, attempt: Option<&Attempt>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref().filter(|c| c.view == View::Background) else { return };
        let Some(project) = card.project() else { return };
        let people = self.assistants.store.inspect();
        let tasks = self.delegate.stores.tasks.read();
        let mut visible = crate::assistant_find::access::history_gate(&people, &tasks, &crate::assistant_find::access::Disk, &card.id, project);
        let task = crate::assistant_tasks::id::OperationId::parse(key).and_then(|id| tasks.get(&id));
        let current = task.filter(|t| self.machine.is_none() && t.changed.max(t.made) == changed && visible(t)
            && !crate::assistant_tasks::replaced::superseded(tasks.all()).contains(&t.id)
            && look::grant(&people, &card.id, project).is_some_and(|g| card.activity.scope.as_ref() == Some(&look::key(g)))
            && attempt.is_none_or(|a| t.attempt == a.number && t.round == a.round
                && crate::assistant_tasks::evidence::saved::identity(t) == a.evidence.receipt
                && tasks.checked_worker(t).is_ok() && self.task_worker_session(t).is_some_and(|session|
                    crate::assistants::binding::valid_session(session) && a.evidence.thread.as_deref() == Some(session))));
        drop(visible);
        let Some(task) = current else { return self.activity_error(tr!("That task is not there any more").into(), cx) };
        if attempt.is_none() {
            self.set_notes_aside(cx);
            self.visit_branch_task(task, window, cx);
        } else if let Some(worker) = self.assistant_task_destination(task, false, cx) {
            self.set_notes_aside(cx);
            self.task_jump(worker, window, cx);
        } else if let Some(parent) = self.assistant_task_destination(task, true, cx)
            && (if task.phase == crate::assistant_tasks::phase::Phase::NeedsAnswer {
                self.open_task_question(parent, task, None, window, cx)
            } else {
                self.resume_activity_worker(parent, task, window, cx).is_some()
            }) {
            self.set_notes_aside(cx);
        } else {
            self.activity_error(tr!("This Thread is unavailable. Reopen it and try again.").into(), cx);
        }
    }

    /// Reopen only an unambiguous, recorded local session, with the
    /// worker's model, mode and tool restrictions. Never start a fresh task.
    fn resume_activity_worker(&mut self, parent: PaneId, task: &crate::assistant_tasks::record::Operation,
        window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId>
    {
        use super::assistant_toolbox::worker;
        use crate::assistant_grants::confine::Cards;
        let agent = &task.executor.agent;
        let session = self.task_worker_session(task)?;
        let people = self.assistants.store.inspect();
        let past = self.assistant_resume_row(agent, session).ok()??.clone();
        if !task.is_settled() || self.assistant_holder(session, agent, cx) != Ok(None)
            || !self.single_local_session(session, false, cx) || past.archived
            || self.thread_marks(agent, session, Some(past.at)).1
            || !worker::location(task, &past.cwd) || !worker::current(task, &people)
            || !worker::authorized(task, &people, &self.delegate.stores.grants, None)
            || !worker::exclusive(task, session, &people, &self.delegate.stores.tasks.read())
            || task.place.is_some() && (task.tree.is_none() || task.tree != crate::assistant_tasks::evidence::WorktreeId::of_task(task))
        { return None }
        let card = crate::vendors::by_key(agent)?;
        let mode = Cards::mode_for(agent, task.access).ok()?.id;
        let resume = self.assistant_entry(agent)?.resume_line(session)?;
        let (mut line, true) = crate::profiles::line_with(crate::agents::StartLine::Thread(resume), card,
            task.executor.model.as_deref(), None, Some(mode)).ok()? else { return None };
        if task.access == crate::assistant_tasks::record::Access::Edit && card.spec().acp_quirks.task_edit_alias(mode).is_some() {
            line = line.replacen(" -- ", " --task-edit -- ", 1);
        }
        let (line, _) = worker::prepare(task.owner.as_str(), line).ok()?;
        let pane = self.resume_found_with(&past, Some(line), true, false, window, cx)?;
        self.panes[&pane].terminal.update(cx, |terminal, _| terminal.assistant_worker = Some(task.id.clone()));
        self.session.note_parent_pane(pane, parent);
        self.delegate.forget();
        Some(pane)
    }

    fn task_warnings(attempt: &Attempt) -> Vec<String> {
        let mut lines = Vec::new();
        let evidence = &attempt.evidence;
        if let Some(checks) = evidence.checks.filter(|checks| checks.failed > 0) {
            lines.push(tr_n!(checks.failed, "{n} check failed", "{n} checks failed"));
        }
        if evidence.review_pending { lines.push(tr!("Review pending").into()); }
        for (warning, path) in evidence.warnings.iter().flatten() {
            let mut line = warning.words();
            if !path.is_empty() { line.push_str(JOINT); line.push_str(path); }
            lines.push(line);
        }
        lines
    }

    fn task_board(&self, card: &Card, board: &Board, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let now = self.notes_now().max(0) as u64;
        let stale = card.activity.data.stale;
        let mut out = Vec::new();
        let mut choices = controls::segmented(theme);
        for (i, value) in [Stale::Three, Stale::Five, Stale::Seven, Stale::Fourteen, Stale::Never].into_iter().enumerate() {
            let label = value.days().map_or_else(|| tr!("Never").to_owned(), |days| crate::elapsed::span_fine(days * 86_400));
            let key = format!("bot-stale-{i}");
            let segment = controls::segment(SharedString::from(key.clone()), label, stale == value, theme).px(px(design::SM))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.edit_activity(cx, |s, _, _| { s.stale = value; Ok(()) });
                }));
            choices = choices.child(probe::named(segment, move || key));
        }
        out.push(anatomy::row(&theme, tr!("Stale after"), None, choices).into_any_element());
        let live = self.live_workers(cx);
        let mut rows: Vec<_> = board.tasks.iter().filter_map(|task| {
            let mark = board.marks.get(&task.id).cloned().unwrap_or_default();
            if mark.cleared { return None }
            let group = mark.group(task, stale, now, task.live(&live));
            Some((group, task, mark.until))
        }).collect();
        rows.sort_by_key(|(group, task, until)| (*group, if *group == Group::Snoozed { *until } else { 0 }, std::cmp::Reverse(task.changed)));
        if rows.is_empty() {
            out.push(anatomy::sub(theme.text_dim).p(px(design::MD)).child(tr!("Nothing yet")).into_any_element());
        }
        let mut closed = Vec::new();
        let revision = card.activity.task_revision;
        let active: Vec<_> = rows.iter().filter_map(|(_, row, _)| {
            let control = *card.activity.task_controls.get(&row.id)?;
            matches!(control, TaskControl::Stop | TaskControl::Withdraw).then_some((row.id.clone(), control, row.title.clone()))
        }).collect();
        if !active.is_empty() && let (Some(scope), Some(project)) = (card.activity.scope.clone(), card.project().cloned()) {
            let board = BoardStop { owner: card.id.clone(), project, scope, revision, editor: card.focus_prompt.entity_id() };
            out.push(self.notes_chip("bot-tasks-stop".into(), tr!("Stop all"), cx, move |this, window, cx| {
                this.confirm_board_stop(board.clone(), &active, window, cx);
            }));
        }
        for (i, &(group, task, until)) in rows.iter().enumerate() {
            let name = match group {
                Group::NeedsYou => tr!("Needs you"), Group::Working => tr!("Working"), Group::Waiting => tr!("Waiting"),
                Group::Planned => tr!("Planned"), Group::Snoozed => tr!("Snoozed"), Group::Stale => tr!("Stale"), Group::Closed => tr!("Closed"),
            };
            let (dot, ink) = match group {
                Group::NeedsYou => (theme.waiting, theme.warn),
                Group::Working => (theme.working(), theme.text_dim),
                Group::Waiting => (theme.waiting, theme.text_dim),
                Group::Closed => (theme.done, theme.ok),
                Group::Stale => (theme.failed_mark(), theme.warn),
                Group::Planned | Group::Snoozed => (theme.text_faint, theme.text_dim),
            };
            let health = task.health(now, task.live(&live));
            let name = match health {
                Some(health) if group == Group::Working || group == Group::Planned => health.words().to_owned(),
                Some(health) if health.words() != name => format!("{name} · {}", health.words()),
                _ => name.to_owned(),
            };
            let (dot, ink) = match health {
                Some(Health::Failed) => (theme.failed_mark(), theme.warn),
                Some(Health::Quiet) if group == Group::Working => (theme.text_faint, theme.text_dim),
                _ => (dot, ink),
            };
            let control = card.activity.task_controls.get(&task.id).copied().unwrap_or(TaskControl::Pending);
            if group == Group::Closed && control.allows(TaskAction::Clear) { closed.push((task.id.clone(), task.changed)); }
            let key = task.id.clone();
            let changed = task.changed;
            let title = if group == Group::Snoozed { format!("{} · {}", task.title, card.history_zone.show(until as i64)) } else { task.title.clone() };
            let heading = div().flex().items_center().gap(px(design::SM))
                .child(widgets::dot(dot, 6.0)).child(anatomy::row_title(&theme, title).flex_1())
                .child(anatomy::sub(ink).flex_none().child(name));
            let mut block = div().flex().flex_col().gap(px(design::XS)).px(px(design::MD)).py(px(design::SM)).child(heading);
            let mut tools = div().flex_none().flex().flex_wrap().gap(px(design::SM));
            let attempt = task.attempts.last().filter(|a| a.evidence.thread.is_some()).cloned();
            let label = if attempt.is_some() { tr!("Open Thread") } else { tr!("Open parent") };
            tools = tools.child(self.notes_chip(format!("bot-task-thread-{i}"), label, cx,
                move |this, window, cx| this.activity_thread(&key, changed, attempt.as_ref(), window, cx)));
            let open = card.activity.evidence.as_ref() == Some(&task.id);
            if !task.attempts.is_empty() {
                let key = task.id.clone();
                tools = tools.child(self.notes_chip(format!("bot-task-evidence-{i}"),
                    if open { tr!("Show less") } else { tr!("Open evidence") }, cx, move |this, _, cx| {
                        if let Some(c) = this.assistants.notes.card.as_mut() { c.activity.evidence = (!open).then(|| key.clone()); }
                        this.refresh_activity();
                        if !open { this.inspect_activity(Some(&key), cx); }
                        cx.notify();
                    }));
            }
            if !open && let Some(attempt) = task.attempts.last() {
                let warnings = Self::task_warnings(attempt);
                if let Some(first) = warnings.first() {
                    let line = if warnings.len() == 1 { first.clone() } else { format!("{first} · +{}", warnings.len() - 1) };
                    block = block.child(Self::notes_line(line, theme.warn));
                }
            }
            if let Some(stamp) = task.attempts.last().filter(|a| !a.evidence.paths.is_empty())
                .and_then(|a| a.evidence.receipt.clone()) {
                let key = task.id.clone();
                tools = tools.child(self.notes_chip(format!("bot-task-changes-{i}"), tr!("View changes"), cx,
                    move |this, window, cx| this.activity_changes(&key, &stamp, window, cx)));
            }
            let mut actions = Vec::new();
            if matches!(control, TaskControl::Stop | TaskControl::Withdraw) {
                let key = task.id.clone();
                let title = task.title.clone();
                let scope = card.activity.scope.clone();
                let owner = card.id.clone();
                tools = tools.child(self.notes_chip(format!("bot-task-stop-{i}"), tr!("Stop"), cx, move |this, window, cx| {
                    this.confirm_task_stop(&owner, &scope, revision, &key, &title, window, cx);
                }));
            }
            if group == Group::Closed {
                // A manual close can be undone. An executor's completed task cannot be made Planned by a display mark.
                if task.status != Group::Closed && control.allows(TaskAction::Reopen) {
                    actions.push((tr!("Reopen"), TaskAction::Reopen));
                }
            } else {
                if group == Group::Snoozed { actions.push((tr!("Clear snooze"), TaskAction::Wake)); }
                else {
                    actions.push((tr!("Snooze 1 day"), TaskAction::Snooze(1)));
                    actions.push((tr!("Snooze 3 days"), TaskAction::Snooze(3)));
                }
                if control.allows(TaskAction::Close) { actions.push((tr!("Close"), TaskAction::Close)); }
            }
            for (j, (label, action)) in actions.into_iter().enumerate() {
                let ticket = [(task.id.clone(), task.changed)];
                tools = tools.child(self.notes_chip(format!("bot-task-{i}-{j}"), label, cx,
                    move |this, _, cx| this.task_marks(&ticket, action, cx)));
            }
            block = block.child(tools);
            if open {
                block = block.child(Self::notes_line(format!("{} · {}", tr!("Goal"), task.goal), theme.text));
                for a in task.attempts.iter().rev() {
                    let when = card.history_zone.show(a.at as i64);
                    block = block.child(Self::notes_line(format!("{} {} · {} · {when}", tr!("Attempt"), a.number, a.outcome), theme.text));
                    if !a.summary.is_empty() { block = block.child(Self::notes_line(a.summary.clone(), theme.text_dim)); }
                    if let Some(thread) = &a.evidence.thread {
                        block = block.child(Self::notes_line(format!("{} · {thread}", tr!("Thread")), theme.text_dim));
                    }
                    if let Some(c) = &a.evidence.checks {
                        block = block.child(Self::notes_line(tr_f!("Recorded checks · {ok} passed · {bad} failed · {other} skipped, stale or unknown",
                            ok = c.passed, bad = c.failed, other = c.stale + c.unknown + c.not_run + c.skipped), theme.text_dim));
                    }
                    for warning in Self::task_warnings(a) { block = block.child(Self::notes_line(warning, theme.warn)); }
                    if a.evidence.partial { block = block.child(Self::notes_line(tr!("Partial evidence").into(), theme.warn)); }
                    for path in &a.evidence.paths { block = block.child(Self::notes_line(path.clone(), theme.text_dim)); }
                }
            }
            out.push(block.into_any_element());
        }
        if !closed.is_empty() {
            out.push(self.notes_chip("bot-tasks-clear".into(), tr!("Clear closed"), cx, move |this, _, cx| {
                this.task_marks(&closed, TaskAction::Clear, cx);
            }));
        }
        out
    }

    fn activity_changes(&mut self, key: &str, stamp: &str, window: &mut Window, cx: &mut Context<Self>) {
        use crate::assistant_tasks::evidence::saved;
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(project) = card.project() else { return };
        let book = self.delegate.stores.tasks.read();
        let task = crate::assistant_tasks::id::OperationId::parse(key).and_then(|id| book.get(&id));
        let Some(task) = task.filter(|task| task.owner == card.id && task.project == *project && self.delegate_may_read(&task.id)
            && saved::identity(task).as_deref() == Some(stamp) && saved::Proof::read(task).is_some()
            && !crate::assistant_tasks::replaced::superseded(book.all()).contains(&task.id)) else {
            return self.activity_error(tr!("That task is not there any more").into(), cx);
        };
        let Some(binding) = task.caller.binding.as_ref() else {
            return self.activity_error(tr!("The Thread that wrote it is not open here").into(), cx);
        };
        self.open_bound_thread(&task.owner, &task.project, binding.as_str(), window, cx);
        if let Some(pane) = self.assistant_task_destination(task, true, cx)
            && self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane) {
            self.set_notes_aside(cx);
            self.assistant_result_files(pane, task.clone(), stamp.to_owned(), window, cx);
        } else {
            self.activity_error(tr!("The Thread that wrote it is not open here").into(), cx);
        }
    }

    pub(super) fn board_stop_current(&self, board: &BoardStop) -> bool {
        self.machine.is_none() && self.assistants.notes.card.as_ref().is_some_and(|card|
            card.view == View::Background && card.activity.tasks && card.focus_prompt.entity_id() == board.editor
                && card.id == board.owner && card.project() == Some(&board.project)
                && card.activity.scope.as_ref() == Some(&board.scope) && card.activity.task_revision == board.revision
                && self.assistants.store.inspect().get(&board.owner).is_some_and(|one| Some(one) == card.base.get(&board.owner)))
    }

    pub(super) fn board_stop_stale(&mut self, cx: &mut Context<Self>) {
        self.refresh_activity();
        self.activity_error(tr!("Review the current tasks and try again").into(), cx);
    }

    fn confirm_task_stop(&mut self, owner: &AssistantId, scope: &Option<String>, revision: u64, key: &str,
        title: &str, window: &mut Window, cx: &mut Context<Self>)
    {
        use gpui_kit::{PromptButton, PromptLevel};
        let Some(card) = self.assistants.notes.card.as_ref().filter(|c| &c.id == owner && &c.activity.scope == scope
            && c.activity.task_revision == revision && c.view == View::Background && c.activity.tasks) else { return };
        let Some(project) = card.project().cloned() else { return };
        let (owner, scope, key) = (owner.clone(), scope.clone(), key.to_owned());
        let answer = window.prompt(PromptLevel::Warning, tr!("Stop task run"), Some(title),
            &[PromptButton::cancel(tr!("Cancel")), PromptButton::new(tr!("Stop"))], cx);
        cx.spawn_in(window, async move |this, cx| {
            if !matches!(answer.await, Ok(1)) { return }
            let _ = this.update_in(cx, |this, window, cx| {
                if !this.assistants.notes.card.as_ref().is_some_and(|c| c.view == View::Background && c.activity.tasks
                    && c.id == owner && c.project() == Some(&project) && c.activity.scope == scope) { return }
                let people = this.assistants.store.inspect();
                let book = this.delegate.stores.tasks.read();
                let stale = tr!("Review the current tasks and try again");
                if this.machine.is_some() || book.revision() != revision || !book.unread().is_empty()
                    || !look::grant(&people, &owner, &project).is_some_and(|g| scope.as_ref() == Some(&look::key(g))) {
                    this.refresh_activity();
                    return this.activity_error(stale.into(), cx);
                }
                let visible = look::rows(&people, &book, &owner, &project);
                let Some(task) = crate::assistant_tasks::id::OperationId::parse(&key).and_then(|id| book.get(&id))
                    .filter(|op| op.owner == owner && op.project == project && op.host.is_empty()
                        && visible.iter().any(|row| row.id == key)) else { return this.board_stop_stale(cx) };
                match TaskControl::of(task) {
                    TaskControl::Withdraw => {
                        this.delegate_decline(&key, cx);
                        this.refresh_activity();
                    }
                    TaskControl::Stop => {
                        // Never expand a single stop to unrelated turns, messages or recaps.
                        if let Some(parent) = this.assistant_task_destination(task, true, cx)
                            && let Some(worker) = this.assistant_task_destination(task, false, cx)
                            && this.delegate_stop(parent, worker, window, cx) { return }
                        this.stop_board_worker(owner, project, key, revision, window, cx);
                    }
                    _ => this.activity_error(stale.into(), cx),
                }
            });
        }).detach();
    }

    fn task_marks(&mut self, keys: &[(String, u64)], action: TaskAction, cx: &mut Context<Self>) {
        self.refresh_activity();
        let tasks = self.delegate.stores.tasks.clone();
        self.edit_activity(cx, |s, scope, now| {
            let current = tasks.read();
            let board = s.projects.get_mut(scope).ok_or_else(look::unavailable)?;
            for (id, changed) in keys {
                let operation = crate::assistant_tasks::id::OperationId::parse(id).and_then(|id| current.get(&id));
                if !operation.is_some_and(|op| op.changed.max(op.made) == *changed && TaskControl::of(op).allows(action)) {
                    return Err(tr!("Review the current tasks and try again").into());
                }
                let Some(task) = board.tasks.iter().find(|t| t.id == *id && t.changed == *changed) else {
                    return Err(tr!("That task is not there any more").into());
                };
                let mark = board.marks.entry(id.clone()).or_default();
                if matches!(action, TaskAction::Clear) && mark.group(task, s.stale, now as u64, false) != Group::Closed {
                    return Err(tr!("That task is not there any more").into());
                }
                mark.apply(action, now.max(0) as u64);
            }
            Ok(())
        });
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "assistant_notes_look_tests.rs"]
mod look_tests;

use crate::assistants::{channels::{self, Admission, ChannelConfig, ReplyPolicy}, inbox::{Inbox, InboundMessage, Status}};
use super::assistant_share::{can_poll, can_reply, channel_name, poll_channels, reply_to_channel};

#[derive(Default)]
struct InboxPanel {
    uncertain: std::collections::BTreeSet<String>,
    rows: Vec<InboundMessage>,
    busy: bool,
    notice: Option<Result<String, String>>,
    reply: Option<(String, Entity<Field>)>,
    shown: usize,
}

enum InboxAction {
    Load,
    Check,
    Send { channel: ChannelConfig, message: String, text: String, approved: bool },
}

pub(super) fn inbox_preview(text: &str) -> String {
    let clean = channels::scrub(text);
    let line = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let head = crate::graphemes::head(&line, 160);
    if head.len() == line.len() { line } else { format!("{head}…") }
}

pub(super) fn inbox_channel<'a>(channels: &'a [ChannelConfig], message: &InboundMessage) -> Option<&'a ChannelConfig> {
    if !matches!(message.status, Status::Pending | Status::Routed) { return None }
    channels.iter().find(|row| row.id == message.channel_id && row.kind == message.kind && row.enabled
        && row.who_can_ask.admit(&message.sender, &message.chat_id) != Admission::Denied)
}

/// Inbox::read validates the ledger but projects away reply attempts. Read
/// only the attempt keys alongside that projection, failing closed if the rows
/// changed between the two reads. Older array files predate reply claims.
pub(super) fn inbox_review(data: &std::path::Path, id: &AssistantId)
    -> Result<(Vec<InboundMessage>, std::collections::BTreeSet<String>), crate::assistants::Fault>
{
    use crate::assistants::{Fault, soul};
    #[derive(serde::Deserialize)]
    struct Receipts {
        rows: Vec<InboundMessage>,
        attempts: std::collections::BTreeMap<String, serde::de::IgnoredAny>,
    }
    let mut rows = Inbox::at(data, id).read()?;
    let mut uncertain = std::collections::BTreeSet::new();
    if rows.iter().any(|row| matches!(row.status, Status::Pending | Status::Routed)) {
        let path = data.join("bot-inbox").join(format!("{}.json", crate::sha256::hex(id.as_str().as_bytes())));
        let (bytes, _) = soul::read(&path, 12 * 1024 * 1024).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
        if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'[') {
            let saved = serde_json::from_slice::<Receipts>(&bytes).ok().filter(|saved| rows == saved.rows)
                .ok_or_else(|| Fault::Text(tr!("Bot activity is busy. Try again.").into()))?;
            uncertain.extend(rows.iter().filter(|row| matches!(row.status, Status::Pending | Status::Routed)
                && saved.attempts.contains_key(&row.id)).map(|row| row.id.clone()));
        }
    }
    rows.reverse();
    Ok((rows, uncertain))
}

fn inbox_status(status: Status) -> &'static str {
    match status {
        Status::Pending => tr!("Pending"),
        Status::Routed => tr!("Routed"),
        Status::Replied => tr!("Replied"),
        Status::Dismissed => tr!("Dismissed"),
    }
}

impl Workspace {
    /// Keep disk reads and network calls out of render. A late result belongs
    /// only to the card which started it, even when the same bot reopens.
    fn refresh_inbox(&mut self, action: InboxAction, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut().filter(|c| c.view == View::Background && !c.inbox.busy) else { return };
        let Some(one) = card.base.get(&card.id).filter(|one| one.is_active() && one.host.is_empty()) else { return };
        if self.machine.is_some() { return }
        let channels = channels::read(one);
        let id = card.id.clone();
        let owner = card.focus_prompt.entity_id();
        let store = self.assistants.store.clone();
        card.inbox.busy = true;
        card.inbox.notice = None;
        cx.spawn(async move |this, cx| {
            let (rows, notice, sent) = cx.background_executor().spawn(async move {
                let mut sent = false;
                let notice = match action {
                    InboxAction::Load => None,
                    InboxAction::Check => Some(channels.map_err(|why| why.to_string())
                        .and_then(|rows| poll_channels(&store, &id, &rows))),
                    InboxAction::Send { channel, message, text, approved } => {
                        let result = reply_to_channel(&store, &id, &channel, &message, &text, approved);
                        sent = result.is_ok();
                        Some(result.map(|_| tr!("Replied").to_owned()).map_err(|why| why.to_string()))
                    }
                };
                let rows = inbox_review(&crate::config::data_dir(), &id);
                (rows, notice, sent)
            }).await;
            let _ = this.update(cx, |this, cx| {
                let Some(card) = this.assistants.notes.card.as_mut().filter(|c| c.focus_prompt.entity_id() == owner) else { return };
                let panel = &mut card.inbox;
                panel.busy = false;
                panel.notice = notice;
                if sent { panel.reply = None; }
                match rows {
                    Ok((rows, uncertain)) => {
                        panel.uncertain = uncertain;
                        if let Some((id, _)) = &panel.reply {
                            match rows.iter().position(|row| row.id == *id && !panel.uncertain.contains(id)
                                && matches!(row.status, Status::Pending | Status::Routed)) {
                                Some(index) => panel.shown = panel.shown.max(index + 1),
                                None => panel.reply = None,
                            }
                        }
                        panel.rows = rows;
                    }
                    Err(why) => {
                        panel.rows.clear();
                        panel.notice = Some(Err(why.to_string()));
                    }
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn inbox_decide(&mut self, message: &str, route: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref().filter(|card| !card.inbox.busy) else { return };
        let id = card.id.clone();
        let result = if route {
            self.tabs.get(self.active).map(|tab| tab.focused)
                .ok_or_else(|| crate::assistants::Fault::Text(tr!("Open the assistant’s Thread again").into()))
                .and_then(|pane| self.bot_inbox_route_to_thread(&id, message, pane, window, cx))
        } else { self.bot_inbox_dismiss(&id, message) };
        match result {
            Ok(()) if route => self.leave_assistant_notes(window, cx),
            Ok(()) => self.refresh_inbox(InboxAction::Load, cx),
            Err(why) => {
                if let Some(card) = self.assistants.notes.card.as_mut() { card.inbox.notice = Some(Err(why.to_string())); }
                cx.notify();
            }
        }
    }

    fn inbox_section(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let one = card.base.get(&card.id).filter(|one| one.is_active() && one.host.is_empty())?;
        let channels = channels::read(one).unwrap_or_default();
        let panel = &card.inbox;
        let pending = panel.rows.iter().filter(|m| m.status == Status::Pending).count();
        if channels.is_empty() && pending == 0 && panel.notice.is_none() { return None }
        let theme = self.theme;
        let mut tools = div().flex().gap(px(design::SM)).items_center()
            .child(anatomy::sub(theme.text_dim).child(format!("{} · {pending}", tr!("Pending"))));
        if panel.busy {
            let status = if panel.reply.is_some() { tr!("Sending…") } else { tr!("Checking…") };
            tools = tools.child(anatomy::sub(theme.text_dim).child(status));
        } else if panel.reply.is_some() {
            tools = tools.child(anatomy::sub(theme.text_dim).child(tr!("Reply")));
        } else if channels.iter().any(can_poll) {
            tools = tools.child(self.notes_chip("bot-inbox-check".into(), tr!("Check now"), cx,
                |this, _, cx| this.refresh_inbox(InboxAction::Check, cx)));
        } else {
            tools = tools.child(self.notes_chip("bot-inbox-refresh".into(), tr!("Refresh"), cx,
                |this, _, cx| this.refresh_inbox(InboxAction::Load, cx)));
        }
        let mut rows = Vec::new();
        if let Some(result) = &panel.notice {
            let (words, ink) = match result { Ok(words) => (words, theme.text_dim), Err(why) => (why, theme.warn) };
            rows.push(anatomy::sub(ink).p(px(design::SM)).child(words.clone()).into_any_element());
        }
        if panel.rows.is_empty() && !panel.busy && panel.notice.is_none() {
            rows.push(anatomy::sub(theme.text_dim).p(px(design::MD)).child(tr!("No messages yet")).into_any_element());
        }
        let shown = panel.shown.max(5);
        for (i, message) in panel.rows.iter().take(shown).enumerate() {
            let uncertain = panel.uncertain.contains(&message.id);
            let mut item = div().flex().flex_col().gap(px(design::XS)).p(px(design::MD))
                .child(div().flex().items_center().gap(px(design::SM))
                    .child(anatomy::row_title(&theme, channel_name(message.kind)))
                    .child(anatomy::sub(theme.text_dim).flex_1().min_w_0().truncate()
                        .child(tr_f!("From {sender} · Group or DM {chat}", sender = inbox_preview(&message.sender), chat = inbox_preview(&message.chat_id))))
                    .child(if uncertain { anatomy::sub(theme.warn).child(tr!("Needs attention")) }
                        else { anatomy::sub(theme.text_dim).child(inbox_status(message.status)) }))
                .child(anatomy::sub(theme.text).child(inbox_preview(&message.text)));
            if uncertain {
                rows.push(item.child(anatomy::sub(theme.warn)
                    .child(tr!("Delivery unconfirmed. Check the channel manually before replying."))).into_any_element());
                continue;
            }
            let channel = inbox_channel(&channels, message);
            if let Some((id, field)) = &panel.reply && id == &message.id && let Some(channel) = channel {
                if !panel.busy {
                    let channel = channel.clone();
                    let approved = channel.who_can_ask.reply_policy == ReplyPolicy::Ask;
                    let message = id.clone();
                    let send = self.notes_chip(format!("bot-inbox-send-{i}"), if approved { tr!("Send reply") } else { tr!("Send") }, cx,
                        move |this, _, cx| {
                            let Some(card) = this.assistants.notes.card.as_ref() else { return };
                            let Some((id, field)) = &card.inbox.reply else { return };
                            if id != &message { return }
                            let text = field.read(cx).text().trim().to_owned();
                            if text.is_empty() { return }
                            this.refresh_inbox(InboxAction::Send { channel: channel.clone(), message: message.clone(), text, approved }, cx);
                        });
                    let cancel = self.notes_chip(format!("bot-inbox-cancel-{i}"), tr!("Cancel"), cx, |this, window, cx| {
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            card.inbox.reply = None;
                            window.focus(&card.focus, cx);
                            cx.notify();
                        }
                    });
                    item = item.child(div().flex().items_center().gap(px(design::XS))
                        .child(div().min_w_0().flex_1().child(self.notes_well(field, "bot-inbox-draft", window, cx))).child(cancel).child(send));
                }
            } else if !panel.busy && panel.reply.is_none() && matches!(message.status, Status::Pending | Status::Routed) {
                let mut actions = div().flex().flex_wrap().gap(px(design::XS));
                if message.status == Status::Pending && channel.is_some() {
                    let id = message.id.clone();
                    actions = actions.child(self.notes_chip(format!("bot-inbox-route-{i}"), tr!("Route to Thread"), cx,
                        move |this, window, cx| this.inbox_decide(&id, true, window, cx)));
                }
                if channel.is_some_and(can_reply) {
                    let id = message.id.clone();
                    actions = actions.child(self.notes_chip(format!("bot-inbox-reply-{i}"), tr!("Reply"), cx, move |this, window, cx| {
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            let field = cx.new(|cx| Field::new(tr!("Reply"), theme, 13.0, window, cx));
                            window.focus(&field.read(cx).focus.clone(), cx);
                            card.inbox.reply = Some((id.clone(), field));
                            cx.notify();
                        }
                    }));
                }
                let id = message.id.clone();
                actions = actions.child(self.notes_chip(format!("bot-inbox-dismiss-{i}"), tr!("Dismiss"), cx,
                    move |this, window, cx| this.inbox_decide(&id, false, window, cx)));
                item = item.child(actions);
            }
            rows.push(item.into_any_element());
        }
        if panel.rows.len() > shown {
            rows.push(div().p(px(design::SM)).child(self.notes_chip("bot-inbox-more".into(), tr!("Show more"), cx, move |this, _, cx| {
                if let Some(card) = this.assistants.notes.card.as_mut() { card.inbox.shown = shown + 10; cx.notify(); }
            })).into_any_element());
        }
        Some(anatomy::section(anatomy::caption_with(&theme, tr!("Bot Inbox"), tools), anatomy::rows(&theme, rows)).into_any_element())
    }
}

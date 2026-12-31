//! The bot sheet keeps a single draft through template, agent and folder choices.
//! Creation folds scope, instructions, skills and delegation under More options.
//! Edits save in place. The other tabs share the same header and Project,
//! Escape dismisses the active picker first, and Tab stays inside the sheet.
//!
//! THE MODELS are chosen from what the window knows of the models of the agent of that part (`assistant_models`), each part by its own agent: a line like the one of the agent, whose list has the Thread's
//! search at its head. Nothing is started to fill a list. The agent's own choice stands first, a model that was saved and is in no list stays, lit, and an id that is typed is taken as it is typed.
//!
//! WHAT IT SAYS BEFORE IT SAVES is the standing of the agent that was chosen where it is not simply ready (signed out, not installed, not here, with the one thing to do about it), and, for one
//! that is changed, what the change does to the conversations it already has (`assistants::sheet::consequences`). It says one thing about what is wrong at a time, and never `Ready` for an agent
//! that was only found. A NEW assistant needs no Project: only the agent of the Thread in front is suggested,
//! with none chosen it works in a folder of its own that is none of the person's (`assistants::sheet::save_for_open`), and where that folder cannot be made the sheet stays with what was typed, says
//! why, and Save retries the original draft; a folder that is no listed Project is chosen with the system's own dialog, as a separate step. The list of the
//! Projects of one that is changed is a set of ticks: it has its own `Done`, and a press anywhere else in the sheet, or Esc, puts it away before the sheet itself
//! is left. `Create bot` makes the assistant and opens its Thread with the keyboard in the message field and nothing sent: no task is given and no message is made for the person. What the sheet
//! asks and how it saves is `crate::assistants::sheet`; this file draws it and takes the keys.
//!
//! Opening the form reads the saved assistant. Only a new picker answer needs a directory check before Save.

mod capabilities;
#[cfg(test)]
mod w23_ui_tests;
mod draft;
mod tabs;
pub(super) use tabs::{Tab, bot_colour};
mod notices;
#[cfg(all(test, feature = "offscreen"))]
pub(super) mod recovery_tests;

use super::assistant_models as models;
use super::assistants::{next_words, why_words};
use super::*;
use crate::assistant_grants::confine::Cards;
use crate::assistant_tasks::record::Access;
use crate::assistants::agent::{self, Facts, Next, Part, Standing};
use crate::assistants::derive;
use crate::assistants::id::AssistantId;
use crate::assistants::lines::agent_name;
use crate::assistants::record::Seat;
use crate::assistants::sheet::{self as logic, Consequence, Fields, Form as Which, Missing, Reach};
use crate::assistants::snapshot::Snapshot;
use crate::catalogue::{self, State as AgentStanding};
use crate::chat_ui::model_search;
use crate::controls::{self, FieldState};
use crate::design::{self, Surface as _, Tone, card as anatomy};
use crate::field::{Field, FieldEvent};
use crate::keymap::modes;
use crate::vendors;
use crate::whole_letters::WholeLetters as _;
use gpui_kit::component::{Sizable as _, input::{InputEvent, Textarea, TextareaState}, switch::Switch};
use std::collections::BTreeMap;

/// How wide the sheet is: kept inside the window by the room of its margins.
const CARD_WIDTH: f32 = 580.0;
const CARD_HEIGHT: f32 = 540.0;

/// Files and bot settings float above the same backdrop, including on glass.
pub(super) fn sheet_scrim() -> Hsla {
    gpui_kit::hsla(0.0, 0.0, 0.0, 0.38)
}

pub(super) fn floating_sheet(theme: &Theme) -> gpui_kit::Div {
    let grip = div().absolute().top(px(6.0)).left_0().right_0().flex().justify_center()
        .child(div().w(px(36.0)).h(px(4.0)).shaped(design::Form::Round).bg(theme.overlay_border.opacity(0.65)));
    anatomy::sheet_frame(theme).shaped(design::Form::Popup).bg(Hsla { a: 1.0, ..theme.overlay })
        .overflow_hidden().occlude().child(grip)
}

/// How far the left edge of a sheet that stands over a plus at the foot lies before the press: the plus is at the right of the list, and the card reaches over its pane.
const ANCHOR_BACK: f32 = 100.0;

/// The room that the sheet leaves at the sides and at the foot of the window.
const INSET: f32 = 12.0;

/// How many Projects the list shows before it scrolls.
const FOLDER_ROWS: f32 = 5.0;

/// How many rows the list of models shows before it scrolls: more than the Projects, for a list of models is searched and walked, and its rows are all one line.
const MODEL_ROWS: f32 = 7.0;

/// How tall the line of a choice is, and how tall one that names a Project with its place under the name.
const PICK: f32 = controls::CONTROL;
const PICK_TALL: f32 = 44.0;
/// The fields of the sheet that are typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Typed {
    Name,
    Role,
    /// The words that narrow the list of models that is open.
    Search,
    Rules,
    RemoteFolder,
}

/// Where the keys are in the sheet: the name and the role have a field, which has the keyboard, and so has the head of a list of models while one is open; at the others the arrows choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    Name,
    Role,
    Agent,
    Reach,
    Projects,
    More,
    Model,
    WorksAgent,
    WorksModel,
    /// The line that says whether another agent does its work: the one pair of agent and model is what an assistant has until a person sets another up.
    Executor,
    Rules,
    Example(usize),
    Templates,
    Computer,
    RemoteFolder,
}

/// An agent that the sheet offers: the key of its card, its name and, where it is not simply ready, the one word that says how it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Offered {
    key: String,
    name: String,
    word: Option<&'static str>,
    installed: bool,
    work: bool,
}

/// A conversation may be possible even when no task can be handed over. This consults only the cards.
/// The hand-off still checks the chosen access, account and actual session when there is a task.
pub(super) fn offers_work(key: &str) -> bool {
    let seat = Seat { agent: key.to_string(), model: None };
    matches!(agent::resolve(&seat, Part::Works, &Facts::default()), Standing::Ready(_))
        && [Access::Read, Access::Edit].into_iter().any(|access| Cards::mode_for(key, access).is_ok())
}

/// What a sheet that makes an assistant began from, where it did not begin empty: said in its head, so that a person sees where the words came from and what did not come, before anything is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Began {
    /// Another assistant, by its name: its role and agents are the starting words, and nothing else of it.
    Like { name: String },
    /// Thread messages that were picked: the role is a proposal made from them alone.
    Messages { picked: usize },
}

/// Where a sheet begins.
enum Start {
    SharedRole { agent: String, name: String, role: String, instructions: String },
    /// Empty: a new assistant.
    Fresh,
    /// The assistant that is changed.
    Change(AssistantId),
    /// A new assistant that starts as this one is (`assistants::derive::like`).
    Like(AssistantId),
    /// A new assistant whose role is proposed by picked messages (`assistants::derive::of_role`).
    Messages { role: String, picked: usize },
}

enum Preview {
    Agent(String),
    Projects(Vec<PathBuf>),
}

// Keep the indices used by derive::examples, including its separate clear action at 3.
fn starter(index: usize) -> (String, &'static str) {
    match index {
        0 => ("assistant-example-review".into(), tr!("Review")),
        1 => ("assistant-example-plan".into(), tr!("Plan")),
        2 => ("assistant-example-guide".into(), tr!("Docs")),
        _ => {
            let template = &crate::assistant_skills::catalog::TEMPLATES[index - 4];
            let id = template.id;
            (format!("assistant-template-{id}"), template.title)
        }
    }
}

fn instruction_text(value: &str) -> String {
    crate::field::pasted(value, false).replace(['\t', '\u{2028}', '\u{2029}'], " ")
}

/// The sheet while it is open.
pub(super) struct Sheet {
    notifications: Option<notices::Draft>,
    tab: Tab,
    host: String,
    remote_folder: Entity<Field>,
    channels: capabilities::ChannelPanel,
    project: Option<crate::assistants::id::ProjectId>,
    access: Option<tabs::AccessView>,
    connecting: Option<gpui_kit::Task<()>>,
    paused: bool,
    pending: Option<gpui_kit::Task<()>>,
    form: Which,
    /// Where its words came from, for a new assistant that began from something.
    pub(super) began: Option<Began>,
    pub(super) fields: Fields,
    /// Choices put aside while trying another agent on this sheet. Only the two current models are saved.
    talk_models: BTreeMap<String, String>,
    work_models: BTreeMap<String, String>,
    /// What the assistant was when the sheet was opened: what the words of a change are made from.
    base: Rc<Snapshot>,
    pub(super) name: Entity<Field>,
    example: derive::examples::Draft,
    templates_at: Rc<Cell<Option<gpui_kit::Point<gpui_kit::Pixels>>>>,
    skills: crate::chat_ui::SkillSelection,
    role: Entity<Field>,
    rules: Entity<TextareaState>,
    /// The field at the head of the list of models, whichever of the two is open: only one is, so one field serves both.
    search: Entity<Field>,
    /// What narrows the list of models that is open: the text of `search`, kept here so that a change is told from the field being made empty again.
    query: String,
    /// The row of the list of models that the keys are on.
    pick: Option<String>,
    /// How the list of models is scrolled, so that the row that the keys are on is in sight.
    scroll: ScrollHandle,
    folder_scroll: ScrollHandle,
    other_folder: bool,
    selection: draft::Selection,
    folder_request: draft::FolderRequest,
    // Arrow keys preview a choice. Escape restores the choice from before the list opened.
    before_list: Option<Preview>,
    body_scroll: ScrollHandle,
    /// What the last press of Save was refused for, in words; empty until then and gone with the next thing that is typed or chosen.
    pub(super) fault: Option<String>,
    /// The part that is refused, for the field to say it.
    refused: Option<Stop>,
    /// What has the keyboard where none of the fields does, so that a key is never typed into the pane under the sheet.
    pub(super) focus: FocusHandle,
    stop: Stop,
    more: bool,
    /// Whether another agent, or another model, does its work: off until a person sets it up, and on at once for an assistant that has one (what it has is kept).
    executor: bool,
    /// Disabled work is absent from the fields passed to Save. Retain the choice only in this draft.
    paused_work: Option<(String, String, String)>,
    /// The list under `Agent`, `Project` or one of the models that is open, where one is: a press on the line opens it and a pick, Return or Esc puts it away.
    open: Option<Stop>,
    /// The Project that the arrows are on: the one that is chosen, and where none is the first.
    at: usize,
    agents: Vec<Offered>,
    folders: Vec<PathBuf>,
    /// Where the press that asked for the sheet was, for a sheet that stands over it; none for one that stands at the top.
    pub(super) anchor: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    _typing: Vec<Subscription>,
}

impl Sheet {
    /// Keep a selection from More in view, with the displaced template still available in the menu.
    fn quick_examples(&self) -> [usize; 3] {
        let mut quick = [4, 5, 6];
        if let Some(selected) = self.example.selected.filter(|index| !quick.contains(index)) {
            quick[2] = selected;
        }
        quick
    }

    /// The parts that the keys go through, in order.
    fn ring(&self) -> Vec<Stop> {
        let mut stops = Vec::new();
        let new = matches!(self.form, Which::New);
        if new {
            for index in self.quick_examples() {
                stops.push(Stop::Example(index));
                if self.example.selected == Some(index) {
                    stops.push(Stop::Example(3));
                }
            }
            stops.push(Stop::Templates);
        }
        stops.push(Stop::Name);
        stops.push(Stop::Role);
        if !new {
            stops.push(Stop::Rules);
        }
        stops.extend([Stop::Agent, Stop::Model]);
        if new || self.fields.reach == Reach::Personal {
            stops.push(Stop::Computer);
            stops.push(if self.host.is_empty() { Stop::Projects } else { Stop::RemoteFolder });
        }
        if new {
            stops.push(Stop::More);
            if self.more {
                stops.extend([Stop::Reach, Stop::Rules]);
            }
        }
        if !new || self.more {
            stops.push(Stop::Executor);
            if self.shows_executor() {
                stops.push(Stop::WorksAgent);
                if self.can_choose_work(&self.fields.works_agent) {
                    stops.push(Stop::WorksModel);
                }
            }
        }
        stops
    }

    /// Scroll to the section containing the keyboard stop, including when a picker opens.
    fn reveal(&self, stop: Stop) {
        let new = matches!(self.form, Which::New);
        let row = match stop {
            Stop::Example(_) | Stop::Templates => 0,
            Stop::Name if !new => 0,
            Stop::Name | Stop::Role => 1,
            Stop::Rules if !new => 1,
            Stop::Agent | Stop::Model => 2,
            Stop::Projects | Stop::RemoteFolder | Stop::Computer => 3,
            Stop::More => 4,
            _ if new => 5,
            _ => 3,
        };
        self.body_scroll.scroll_to_item(row);
    }

    fn focus_for(&self, stop: Stop, cx: &gpui_kit::App) -> FocusHandle {
        if stop == Stop::Rules {
            return self.rules.focus_handle(cx);
        }
        self.field_of(stop).map_or_else(|| self.focus.clone(), |field| field.read(cx).focus.clone())
    }

    fn field_of(&self, stop: Stop) -> Option<&Entity<Field>> {
        match stop {
            Stop::Name => Some(&self.name),
            Stop::Role => Some(&self.role),
            Stop::RemoteFolder => Some(&self.remote_folder),
            // The keyboard is in the head of the list while it is open, and on the line when it is not.
            Stop::Model | Stop::WorksModel if self.open == Some(stop) => Some(&self.search),
            _ => None,
        }
    }

    fn in_a_field(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.rules.focus_handle(cx).is_focused(window)
            || [&self.name, &self.role, &self.search, &self.remote_folder].iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// The agent whose models the line `stop` lists, and the model that is set there: the one it talks with for the first line, and for the second the one that does its work, or the one it talks with
    /// where no other does.
    fn model_part(&self, stop: Stop) -> Option<(&str, &str)> {
        match stop {
            Stop::Model => Some((self.fields.agent.as_str(), self.fields.model.as_str())),
            Stop::WorksModel => {
                let agent = if self.fields.works_agent.is_empty() { self.fields.agent.as_str() } else { self.fields.works_agent.as_str() };
                Some((agent, self.fields.works_model.as_str()))
            }
            _ => None,
        }
    }

    /// Sets the model of the line `stop`: what is picked is what is written, and a refusal that was said is no longer true of it.
    fn set_model(&mut self, stop: Stop, value: &str) {
        match stop {
            Stop::Model => self.fields.model = value.to_string(),
            Stop::WorksModel => {
                // A blank pair means inherit both choices. Keep an explicit
                // default model distinct from a non-default talking model.
                if value.is_empty() && self.fields.works_agent.is_empty() && !self.fields.model.is_empty() {
                    self.fields.works_agent.clone_from(&self.fields.agent);
                }
                self.fields.works_model = value.to_string();
            }
            _ => return,
        }
        self.fault = None;
        self.refused = None;
    }

    /// The work follows the change only when the person chose the same agent for it.
    fn choose_agent(&mut self, key: &str) {
        draft::switch_model(&mut self.talk_models, &mut self.fields.model, &self.fields.agent, key);
        if self.shows_executor() && self.fields.works_agent.is_empty() {
            draft::switch_model(&mut self.work_models, &mut self.fields.works_model, &self.fields.agent, key);
        }
        self.fields.agent = key.to_string();
        self.fault = None;
        self.refused = None;
    }

    fn can_choose_work(&self, key: &str) -> bool {
        let key = if key.is_empty() { self.fields.agent.as_str() } else { key };
        self.agents.iter().any(|entry| entry.work && entry.key == key)
    }

    /// The empty key follows the conversation agent. Neither it nor a saved choice bypasses the check.
    fn work_choices(&self) -> impl Iterator<Item = Offered> + '_ {
        let same = self.can_choose_work("").then(|| Offered { key: String::new(), name: tr!("The same agent").to_string(), word: None, installed: true, work: true });
        // An explicitly pinned agent stays visible when the conversation moves to it.
        let others = self.agents.iter().filter(|entry| {
            entry.work && (entry.key != self.fields.agent || entry.key == self.fields.works_agent)
        });
        same.into_iter().chain(others.cloned())
    }

    fn choose_works(&mut self, key: &str) {
        if !self.can_choose_work(key) {
            return;
        }
        let from = if self.fields.works_agent.is_empty() { &self.fields.agent } else { &self.fields.works_agent };
        let to = if key.is_empty() { self.fields.agent.as_str() } else { key };
        draft::switch_model(&mut self.work_models, &mut self.fields.works_model, from, to);
        self.fields.works_agent = key.to_string();
        self.fault = None;
        self.refused = None;
    }

    /// Puts the list under `stop` away if it is the one that is open, and opens it if it is not.
    fn flip_list(&mut self, stop: Stop) {
        self.open = if self.open == Some(stop) { None } else { Some(stop) };
        self.before_list = match self.open {
            Some(Stop::Agent) => Some(Preview::Agent(self.fields.agent.clone())),
            Some(Stop::Projects) if self.one_project() => Some(Preview::Projects(self.fields.folders.clone())),
            _ => None,
        };
        self.stop = stop;
    }

    fn cancel_list(&mut self) -> bool {
        let Some(open) = self.open.take() else { return false };
        match (open, self.before_list.take()) {
            (Stop::Agent, Some(Preview::Agent(key))) => self.choose_agent(&key),
            (Stop::Projects, Some(Preview::Projects(folders))) => self.fields.folders = folders,
            _ => {}
        }
        true
    }

    /// The next or the previous of the agents offered: the first or the last where none was chosen.
    fn step_agent(&mut self, forward: bool) {
        if self.agents.is_empty() {
            return;
        }
        let now = self.agents.iter().position(|offered| offered.key == self.fields.agent);
        let to = match (now, forward) {
            (None, true) => 0,
            (None, false) => self.agents.len() - 1,
            (Some(at), true) => (at + 1).min(self.agents.len() - 1),
            (Some(at), false) => at.saturating_sub(1),
        };
        let key = self.agents[to].key.clone();
        self.choose_agent(&key);
    }

    /// The agent that does the work: the same one as it talks with (empty), or another.
    fn step_works(&mut self, forward: bool) {
        let keys: Vec<_> = self.work_choices().map(|offered| offered.key).collect();
        if keys.is_empty() {
            return;
        }
        let to = match keys.iter().position(|key| *key == self.fields.works_agent) {
            None if forward => 0,
            None => keys.len() - 1,
            Some(at) if forward => (at + 1).min(keys.len() - 1),
            Some(at) => at.saturating_sub(1),
        };
        self.choose_works(&keys[to]);
    }

    fn set_reach(&mut self, reach: Reach) {
        if !matches!(self.form, Which::New) {
            return;
        }
        self.folder_request.invalidate();
        self.selection.change_scope(&mut self.fields.folders, reach == Reach::Project);
        self.fields.reach = reach;
        self.fault = None;
        self.refused = None;
    }

    fn is_allowed(&self, at: usize) -> bool {
        self.folders.get(at).is_some_and(|folder| self.fields.folders.contains(folder))
    }

    // Keep quick single picks until the creator explicitly asks for a set.
    fn one_project(&self) -> bool {
        self.fields.reach == Reach::Project || (matches!(self.form, Which::New) && !self.selection.multiple())
    }

    /// Chooses the Project at `at`, or ticks it or unticks it where the Projects are a set; where there is one choice the pick is the choice, and the list goes away with it.
    fn toggle_folder(&mut self, at: usize) {
        let Some(folder) = self.folders.get(at).cloned() else { return };
        self.folder_request.invalidate();
        self.at = at;
        let single = self.one_project();
        draft::pick(&mut self.fields.folders, folder, single);
        if single {
            self.open = None;
        }
        self.fault = None;
        self.refused = None;
    }

    /// The next or the previous of the Projects listed, as the arrows choose one, from the one that is chosen and not from the top of the list: where none is chosen Down chooses the first, and
    /// Up from the first chooses none again for a personal assistant, as `No Project` stands before the rows of its list. A Project's own has no such row: Up stays on its first.
    fn step_project(&mut self, forward: bool) {
        if self.folders.is_empty() {
            return;
        }
        let now = self.fields.folders.first().and_then(|chosen| self.folders.iter().position(|folder| folder == chosen));
        let to = match (now, forward) {
            (None, true) => Some(0),
            (None, false) => None,
            (Some(at), true) => Some((at + 1).min(self.folders.len() - 1)),
            (Some(at), false) if at > 0 => Some(at - 1),
            (Some(_), false) => (self.fields.reach == Reach::Project).then_some(0),
        };
        self.folder_request.invalidate();
        match to {
            Some(at) => {
                self.at = at;
                self.fields.folders = vec![self.folders[at].clone()];
            }
            None => {
                self.at = 0;
                self.fields.folders.clear();
            }
        }
        self.fault = None;
        self.refused = None;
    }

    /// No Project: the assistant works in a folder of its own. The list goes away with the pick.
    fn choose_no_project(&mut self) {
        // A late native answer must not restore a grant after an explicit clear.
        self.folder_request.invalidate();
        self.at = 0;
        self.other_folder = false;
        self.fields.folders.clear();
        self.open = None;
        self.fault = None;
        self.refused = None;
    }

    /// A folder that the system's dialog gave is one of the Projects of this sheet from then on: listed where it was not, and chosen as a pick of the list chooses (one that is allowed already stays
    /// ticked where the Projects are a set).
    fn take_folder(&mut self, folder: PathBuf) {
        let at = match self.folders.iter().position(|have| *have == folder) {
            Some(at) => at,
            None => {
                self.folders.push(folder);
                self.folders.len() - 1
            }
        };
        if self.one_project() || !self.is_allowed(at) {
            self.toggle_folder(at);
        } else {
            self.at = at;
        }
    }

    /// Whether the two lines of another agent's work are shown: once a person has switched them on, and for as long as anything is set in them (what an assistant has is shown, and is kept).
    fn shows_executor(&self) -> bool {
        self.executor || !self.fields.works_agent.is_empty() || !self.fields.works_model.is_empty()
    }

    /// Turning work off removes its permissions from the next save. A second press can restore the draft.
    fn set_executor(&mut self, on: bool) {
        self.executor = on;
        if on {
            if let Some((agent, mut model, previous)) = self.paused_work.take() {
                if agent.is_empty() {
                    draft::switch_model(&mut self.work_models, &mut model, &previous, &self.fields.agent);
                }
                self.fields.works_agent = agent;
                self.fields.works_model = model;
            }
        } else {
            self.paused_work = Some((
                std::mem::take(&mut self.fields.works_agent),
                std::mem::take(&mut self.fields.works_model),
                self.fields.agent.clone(),
            ));
            if self.open == Some(Stop::WorksModel) {
                self.open = None;
            }
        }
        self.fault = None;
        self.refused = None;
    }
}

/// What a change does, in words.
fn consequence_words(consequence: &Consequence) -> String {
    let folder = |root: &str| crate::report::redact(root).replace(char::is_control, " ");
    match consequence {
        Consequence::Renamed { was } => tr_f!("The name \"{was}\" stays taken by it, so no other assistant gets it by chance", was = was),
        Consequence::NewAgent { part: Part::Talks, was, now, conversations: 0 } => tr_f!("{now} talks in its Thread in place of {was}", now = now, was = was),
        Consequence::NewAgent { part: Part::Talks, was, now, .. } => {
            tr_f!("{now} begins a new Thread; what was said with {was} stays where {was} keeps it", now = now, was = was)
        }
        Consequence::NewAgent { part: Part::Works, was, now, conversations: 0 } => tr_f!("{now} does its work in place of {was}", now = now, was = was),
        Consequence::NewAgent { part: Part::Works, was, now, .. } => {
            tr_f!("{now} begins its work anew; what {was} did stays where {was} keeps it", now = now, was = was)
        }
        Consequence::TakenBack { root, conversations: 0 } => tr_f!("No longer allowed in {folder}", folder = folder(root)),
        Consequence::TakenBack { root, .. } => tr_f!("No longer allowed in {folder}; its Thread there ends, and what was said stays", folder = folder(root)),
        Consequence::Allowed { root } => tr_f!("Allowed in {folder}", folder = folder(root)),
    }
}

/// Where the words of a sheet came from, and what did not come with them.
fn began_words(began: &Began) -> String {
    match began {
        Began::Like { name } => tr_f!("Starts from the role and agents of {name}. Nothing else comes along: no Threads, Projects, access or memory", name = name),
        Began::Messages { picked } => tr_n!(
            *picked,
            "The role is proposed from the {n} message you picked. Change it as you like: nothing is made until you press Create",
            "The role is proposed from the {n} messages you picked. Change it as you like: nothing is made until you press Create"
        ),
    }
}

/// What a refusal of the save says, in the window's words where it is a common one.
pub(super) fn fault_words(fault: &crate::assistants::Fault) -> String {
    use crate::assistants::Fault;
    match fault {
        Fault::Stale { .. } => tr!("It was changed somewhere else meanwhile: close this and open it again").to_string(),
        Fault::Archived(_) => tr!("It was put away meanwhile: bring it back from the list first").to_string(),
        Fault::Unknown(_) => tr!("That assistant is not there any more").to_string(),
        Fault::Home(why) => tr_f!("Its own folder could not be made: {why}", why = why),
        other => {
            let said = other.to_string();
            let mut letters = said.chars();
            letters.next().map_or(said.clone(), |first| first.to_uppercase().chain(letters).collect())
        }
    }
}

impl Workspace {
    /// The agents that the sheet offers: the ones that are here and switched on, as the menu of the plus has them, and the ones that the assistant has now where they are not among those, each with
    /// where it stands.
    fn assistant_agents_offered(&self, keep: &[&str]) -> Vec<Offered> {
        let merged = catalogue::merged(&self.config);
        let state_of = |entry: &catalogue::Entry| self.standing_in_window(entry);
        let mut offered: Vec<Offered> = Vec::new();
        for (entry, state, _) in catalogue::picking_order(&merged.entries, None, &state_of) {
            if catalogue::is_folded(entry) || self.config.agent_menu.is_hidden(&entry.id) {
                continue;
            }
            let Some(vendor) = vendors::by_name(&entry.name) else { continue };
            let spec = vendor.spec();
            if offered.iter().any(|have| have.key == spec.key) {
                continue;
            }
            let word = match state {
                AgentStanding::NeedsSignIn | AgentStanding::Failed(_) => Some(state.short_word()),
                _ => None,
            };
            offered.push(Offered { key: spec.key.to_string(), name: spec.display_name.to_string(), word, installed: true, work: offers_work(spec.key) });
        }
        for key in keep.iter().filter(|key| !key.is_empty()) {
            if !offered.iter().any(|have| have.key == *key) {
                offered.push(Offered { key: key.to_string(), name: agent_name(key), word: Some(tr!("Not here")), installed: false, work: false });
            }
        }
        offered
    }

    pub(super) fn offers_shared_agent(&self, key: &str) -> bool {
        self.assistant_agents_offered(&[]).iter().any(|entry| entry.key == key)
    }

    /// A private home may be current or recent, as may a Worktree inside it. Neither gives a new assistant access.
    fn private_assistant_folder(path: &std::path::Path) -> bool {
        path.ancestors().any(|dir| dir.to_str().and_then(crate::assistants::store::owner_of_home).is_some())
    }

    /// Keep explicit choices on an existing assistant, even if they are no longer in the list of Projects.
    fn assistant_folders_offered(&self, allowed: &[PathBuf]) -> Vec<PathBuf> {
        draft::project_rows(self.known_projects(), allowed, Self::private_assistant_folder)
    }

    /// Opens the sheet that makes an assistant (`id` none), or changes the one that `id` names. The keyboard goes to the name. The palette's row and the tile `New assistant…` of the new tab's page come here;
    /// nothing is made until the sheet is saved.
    pub(super) fn open_assistant_sheet(&mut self, id: Option<AssistantId>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_assistant_sheet_at(id, None, window, cx);
    }

    pub(super) fn open_assistant_preferences(&mut self, id: AssistantId, agent: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_assistant_sheet(Some(id.clone()), window, cx);
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        if !matches!(&sheet.form, Which::Edit { id: current, .. } if current == &id) {
            return;
        }
        if agent {
            sheet.more = true;
            self.assistant_sheet_go(Stop::Agent, window, cx);
        } else if sheet.ring().contains(&Stop::Projects) {
            self.assistant_sheet_open_list(Stop::Projects, window, cx);
        } else if sheet.ring().contains(&Stop::RemoteFolder) {
            self.assistant_sheet_go(Stop::RemoteFolder, window, cx);
        }
    }

    /// The same, standing over the place that asked for it where there is one (`at`, a press on a plus): the menu that was there is the place the sheet takes, and a sheet with no place stands
    /// at the top as every sheet does.
    pub(super) fn open_assistant_sheet_at(&mut self, id: Option<AssistantId>, at: Option<gpui_kit::Point<gpui_kit::Pixels>>, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_assistant_sheet(id.map_or(Start::Fresh, Start::Change), window, cx);
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            sheet.anchor = at;
        }
    }

    /// `Make another like it`: the sheet of a new assistant that starts with the role and the agents of `id` and with nothing else of it (`assistants::derive::like`). It has no name and no Project of the
    /// source's; nothing is made until the sheet is saved, and leaving it writes nothing.
    pub(super) fn open_assistant_sheet_like(&mut self, id: AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_assistant_sheet(Start::Like(id), window, cx);
    }

    /// `Make an assistant` on a range of messages: the sheet of a new assistant whose role is `role`, as `picked` messages proposed it. Nothing else is chosen for the person.
    pub(super) fn open_assistant_sheet_from_messages(&mut self, role: String, picked: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_assistant_sheet(Start::Messages { role, picked }, window, cx);
    }

    /// The Project of the folder that the person is in, where the window lists it: they asked from there, and one that goes nowhere is the thing they would have to name first.
    fn assistant_sheet_folder(&self, known: &[PathBuf], cx: &gpui_kit::App) -> Option<PathBuf> {
        self.memory_key_of(self.current_directory(cx).as_deref()).filter(|root| known.contains(root) && !Self::private_assistant_folder(root))
    }

    /// The assistant that a sheet was to begin from is gone or put away: said, and the list is read again.
    fn assistant_sheet_source_gone(&mut self, cx: &mut Context<Self>) {
        self.assistants.forget();
        self.say_here(tr!("That assistant is not there any more").to_string(), true, cx);
        cx.notify();
    }

    /// The agent that a new assistant starts with: the one of the Thread in front where it is offered and ready, else the first that is ready, else none.
    fn assistant_sheet_default_agent(&self, offered: &[Offered], cx: &gpui_kit::App) -> String {
        let in_front = self
            .tabs
            .get(self.active)
            .and_then(|tab| self.panes.get(&tab.focused))
            .and_then(|pane| pane.terminal.read(cx).chat().map(|chat| chat.who.clone()))
            .and_then(|who| vendors::by_name(&who))
            .map(|vendor| vendor.spec().key.to_string());
        in_front
            .filter(|key| offered.iter().any(|one| one.key == *key && one.word.is_none()))
            .or_else(|| offered.iter().find(|one| one.word.is_none()).map(|one| one.key.clone()))
            .unwrap_or_default()
    }

    pub(super) fn open_shared_role(&mut self, agent: String, name: String, role: String, instructions: String, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_assistant_sheet(Start::SharedRole { agent, name, role, instructions }, window, cx);
    }

    fn begin_assistant_sheet(&mut self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            self.say_here(tr!("Not available while this window shows another Computer").to_string(), true, cx);
            return;
        }
        if self.assistants.persona.is_some() { return }
        // A delayed shortcut or a second Project must not replace a live editor.
        if let Some(sheet) = &self.assistants.sheet {
            let focus = sheet.focus_for(sheet.stop, cx);
            window.focus(&focus, cx);
            return;
        }
        let base = Rc::new(self.assistants.store.read());
        let (form, fields, began) = match &start {
            Start::SharedRole { agent, name, role, instructions } => {
                let mut fields = derive::of_role(role, None);
                if self.assistant_agents_offered(&[]).iter().any(|entry| &entry.key == agent) {
                    fields.agent = agent.clone();
                }
                fields.name = name.clone();
                fields.conversation_rules = instructions.clone();
                (Which::New, fields, None)
            }
            Start::Fresh => (Which::New, Fields::empty(Reach::Personal, None), None),
            Start::Change(id) => match base.get(id).filter(|one| one.is_active()) {
                Some(one) => (Which::Edit { id: id.clone(), seen: one.revision }, Fields::of(one), None),
                None => return self.assistant_sheet_source_gone(cx),
            },
            Start::Like(id) => match base.get(id).filter(|one| one.is_active()) {
                Some(one) => (Which::New, derive::like(one, None), Some(Began::Like { name: one.name.clone() })),
                None => return self.assistant_sheet_source_gone(cx),
            },
            Start::Messages { role, picked } => (Which::New, derive::of_role(role, None), Some(Began::Messages { picked: *picked })),
        };
        let theme = self.theme;
        let make = |placeholder: &'static str, text: &str, window: &mut Window, cx: &mut Context<Self>| -> Entity<Field> {
            let field = cx.new(|cx| Field::new(placeholder, theme, 13.0, window, cx));
            if !text.is_empty() {
                field.update(cx, |field, cx| field.preset(text, window, cx));
            }
            field
        };
        let host = match &form {
            Which::Edit { id, .. } => base.get(id).map(|one| one.host.clone()).unwrap_or_default(),
            Which::New => String::new(),
        };
        let remote_path = (!host.is_empty()).then(|| fields.folders.first()?.to_str()).flatten().unwrap_or_default();
        let remote_folder = make(tr!("Type a folder on that computer"), remote_path, window, cx);
        let name = make(tr!("Name"), &fields.name, window, cx);
        let role = make(tr!("What should it do?"), &fields.role, window, cx);
        let rules = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(3, 6)
            .submit_on_enter(false).placeholder(tr!("Optional")));
        rules.update(cx, |area, cx| area.set_value(fields.conversation_rules.clone(), window, cx));
        // The head of the list of models: it is made with the sheet and shown only while a list is open.
        let search = cx.new(|cx| Field::new(tr!("Search models"), theme, 12.5, window, cx));
        let editor = name.entity_id();
        let mut typing = vec![cx.subscribe_in(&rules, window, move |this: &mut Self, area, event: &InputEvent, window, cx| {
            if this.assistants.sheet.as_ref().is_none_or(|sheet| sheet.name.entity_id() != editor) { return; }
            match event {
                InputEvent::Change => {
                    // The stored profile accepts one paragraph, including when a paste spans lines.
                    let text = instruction_text(&area.read(cx).value());
                    this.assistant_sheet_typed(Typed::Rules, text, window, cx);
                }
                _ => {}
            }
        })];
        for (which, field) in [(Typed::Name, &name), (Typed::Role, &role), (Typed::Search, &search), (Typed::RemoteFolder, &remote_folder)] {
            typing.push(cx.subscribe_in(field, window, move |this, field, _: &FieldEvent, window, cx| {
                if this.assistants.sheet.as_ref().is_none_or(|sheet| sheet.name.entity_id() != editor) { return; }
                let text = field.read(cx).text().to_string();
                this.assistant_sheet_typed(which, text, window, cx);
            }));
        }
        let agents = self.assistant_agents_offered(&[fields.agent.as_str(), fields.works_agent.as_str()]);
        let folders = self.assistant_folders_offered(if host.is_empty() { &fields.folders } else { &[] });
        let mut fields = fields;
        // A recent or current directory is a suggestion, never a personal grant.
        if matches!(form, Which::New) && fields.agent.is_empty() && !matches!(&start, Start::SharedRole { .. }) {
            fields.agent = self.assistant_sheet_default_agent(&agents, cx);
        }
        if let Start::Like(id) = &start
            && fields.reach == Reach::Project
            && let Some(one) = base.get(id)
        {
            // The active listed Project is the context of Make another like it. Only infer
            // a destination from history when the sole candidate is not scratch space.
            let suggested = self.assistant_sheet_folder(&folders, cx).filter(|root| draft::ordinary_project(root)).or_else(|| match folders.as_slice() {
                [only] if draft::suggest(only, &std::env::temp_dir())
                    && !self.current_directory(cx).as_deref().is_some_and(Self::private_assistant_folder) => Some(only.clone()),
                _ => None,
            });
            fields.folders = suggested.filter(|folder| !derive::is_project_of(one, folder)).into_iter().collect();
        }
        // What an assistant has for its work is kept as it is: another agent or model is shown, and is kept, where it has one; where it has none the sheet has none until a person sets one up.
        let executor = !fields.works_agent.is_empty() || !fields.works_model.is_empty();
        let more = executor || !fields.conversation_rules.is_empty();
        let at = fields.folders.first().and_then(|chosen| folders.iter().position(|folder| folder == chosen)).unwrap_or(0);
        let focus = cx.focus_handle();
        // The root binds Tab before key listeners run. Keep both directions inside the sheet that has
        // focus, just as the palette does, or the next words can land in the Thread behind the sheet.
        let (mine, this, card) = (window.window_handle(), cx.weak_entity(), focus.clone());
        typing.push(cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            let held = key.modifiers;
            if key.key != "tab" || held.control || held.alt || held.platform || held.function || window.window_handle() != mine {
                return;
            }
            if card.contains_focused(window, cx) {
                cx.stop_propagation();
                let _ = this.update(cx, |ws, cx| ws.assistant_sheet_tab(held.shift, window, cx));
            }
        }));
        let name_focus = name.read(cx).focus.clone();
        let project = self.tabs.get(self.active).and_then(|tab| self.space_tie(tab.focused, cx))
            .filter(|tie| matches!(&form, Which::Edit { id, .. } if *id == tie.assistant)).map(|tie| tie.project);
        self.assistants.sheet = Some(Sheet {
            tab: Tab::General,
            host, remote_folder, channels: Default::default(),
            project,
            access: None,
            connecting: None,
            paused: matches!(&form, Which::Edit { id, .. } if crate::assistant_availability::paused(id.as_str())),
            pending: None,
            notifications: match &form {
                Which::Edit { id, .. } => Some(notices::Draft::load(id.as_str())),
                _ => None,
            },
            form,
            began,
            fields,
            talk_models: BTreeMap::new(),
            work_models: BTreeMap::new(),
            base,
            example: Default::default(),
            templates_at: Rc::default(),
            skills: Default::default(),
            name,
            role,
            rules,
            search,
            query: String::new(),
            pick: None,
            scroll: ScrollHandle::new(),
            folder_scroll: ScrollHandle::new(),
            other_folder: false,
            selection: draft::Selection::default(),
            folder_request: draft::FolderRequest::default(),
            before_list: None,
            body_scroll: ScrollHandle::new(),
            fault: None,
            refused: None,
            focus,
            stop: Stop::Name,
            more,
            executor,
            paused_work: None,
            open: None,
            at,
            agents,
            folders,
            anchor: None,
            _typing: typing,
        });
        window.focus(&name_focus, cx);
        cx.notify();
    }

    /// A field of the sheet changed.
    fn assistant_sheet_typed(&mut self, which: Typed, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        match which {
            Typed::RemoteFolder => {
                if sheet.host.is_empty() { return }
                sheet.fields.folders = (!text.is_empty()).then(|| PathBuf::from(text)).into_iter().collect();
                sheet.fault = None;
                sheet.refused = None;
                // Never grant an intermediate path while the user is still typing.
                sheet.pending = None;
                cx.notify();
                return;
            }
            Typed::Name => sheet.fields.name = text,
            Typed::Role => {
                sheet.example.edit_role(&sheet.fields.role, &text);
                sheet.fields.role = text;
            }
            Typed::Rules => {
                sheet.example.edit_rules(&sheet.fields.conversation_rules, &text);
                sheet.fields.conversation_rules = text;
            }
            // Filtering keeps the draft intact. Return accepts an exact id before any longer partial match.
            Typed::Search => {
                if sheet.query != text {
                    sheet.query = text;
                    let open = sheet.open;
                    if let Some(offer) = open.and_then(|stop| self.assistant_model_offer(stop))
                        && let Some(sheet) = self.assistants.sheet.as_mut()
                    {
                        // The custom id is always offered last. It is a fallback, never an exact match.
                        let ids = offer.rows.iter().filter_map(|row| match &row.entry {
                            models::Entry::Typed { .. } => None,
                            entry => Some(entry.value()),
                        });
                        let at = draft::initial_pick(ids, &sheet.query);
                        sheet.pick = offer.pick(at);
                        sheet.scroll.scroll_to_item(offer.child_of(at));
                    }
                }
                cx.notify();
                return;
            }
        }
        sheet.fault = None;
        sheet.refused = None;
        if matches!(sheet.form, Which::Edit { .. }) {
            // Coalesce typing without moving focus. Navigation flushes the last change synchronously.
            let editor = sheet.name.entity_id();
            sheet.pending = Some(cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(240)).await;
                let _ = this.update_in(cx, |this, window, cx| {
                    if this.assistants.sheet.as_ref().is_some_and(|s| s.name.entity_id() == editor && s.open.is_none()) {
                        this.commit_bot_edit(window, cx);
                    }
                });
            }));
        }
        cx.notify();
    }

    fn commit_bot_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        let Which::Edit { id, .. } = &sheet.form else { return };
        // Arrow navigation previews single choices. A checkbox in a set is already a committed choice.
        let multiple = sheet.open == Some(Stop::Projects) && !sheet.one_project();
        if sheet.open.is_some() && !multiple { return }
        sheet.pending = None;
        if sheet.base.get(id).is_some_and(|one| one.host != sheet.host || Fields::of(one) != sheet.fields) {
            self.save_assistant_sheet(window, cx);
            if multiple && let Some(sheet) = self.assistants.sheet.as_mut().filter(|sheet| sheet.fault.is_none()) {
                sheet.open = Some(Stop::Projects);
            }
        }
    }

    /// The sheet goes and the keyboard goes back to where it was: the Thread that had it keeps its draft, its selection and its files.
    pub(super) fn leave_assistant_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistants.sheet.as_ref().is_some_and(|sheet| sheet.pending.is_some()
            || sheet.tab == Tab::General && sheet.fault.is_none() && sheet.destination_changed()) {
            self.commit_bot_edit(window, cx);
            if self.assistants.sheet.as_ref().is_some_and(|s| s.fault.is_some()) { return }
        }
        if self.assistants.sheet.take().is_none() {
            return;
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// Where the keys are now: the field of the part has the keyboard, and at the other parts the sheet's own handle has it.
    fn assistant_sheet_go(&mut self, stop: Stop, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        if sheet.stop != stop || sheet.refused == Some(stop) {
            sheet.reveal(stop);
        }
        sheet.stop = stop;
        // A list that is open stays for as long as the keys are on its line; anywhere else puts it away.
        if sheet.open.is_some_and(|open| open != stop) {
            sheet.cancel_list();
        }
        if sheet.open != Some(Stop::Projects) {
            sheet.other_folder = false;
        }
        let focus = sheet.focus_for(stop, cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Tab and Shift-Tab: the next part or the one before.
    fn assistant_sheet_tab(&mut self, backwards: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_ref() else { return };
        if sheet.tab == Tab::Access { return sheet.channel_tab(backwards, window, cx) }
        let ring = sheet.ring();
        let at = ring.iter().position(|stop| *stop == sheet.stop).unwrap_or(0);
        let to = if backwards { (at + ring.len() - 1) % ring.len() } else { (at + 1) % ring.len() };
        self.assistant_sheet_go(ring[to], window, cx);
    }

    /// What the sheet has been given, as one press of Save would see it: the standing of the agent that was chosen, and why the save is refused where it is.
    pub(super) fn save_assistant_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        sheet.pending = None;
        // A pending system dialog cannot change a draft after Save has validated it.
        sheet.folder_request.invalidate();
        if sheet.cancel_list() {
            let focus = sheet.focus_for(sheet.stop, cx);
            window.focus(&focus, cx);
        }
        if let Some(why) = draft::destination_error(&sheet.host, &sheet.fields.folders, &self.config.machines) {
            sheet.fault = Some(why);
            sheet.refused = Some(Stop::RemoteFolder);
            self.assistant_sheet_go(Stop::RemoteFolder, window, cx);
            return;
        }
        if let Some(missing) = sheet.fields.missing() {
            let (stop, words) = match missing {
                Missing::Name => (Stop::Name, tr!("Give it a name")),
                Missing::Agent => (Stop::Agent, tr!("Choose the agent it talks with")),
                Missing::Project => (Stop::Projects, tr!("Choose the Project it works in")),
            };
            sheet.fault = Some(words.to_string());
            sheet.refused = Some(stop);
            self.assistant_sheet_go(stop, window, cx);
            return;
        }
        // Kept keys exist to display a saved seat, including providers that
        // are hidden or missing. They are never candidates for a new seat.
        let previous = match &sheet.form {
            Which::Edit { id, .. } => sheet.base.get(id),
            Which::New => None,
        };
        if !sheet.agents.iter().any(|entry| entry.installed && entry.key == sheet.fields.agent)
            && !previous.is_some_and(|one| one.talks.agent == sheet.fields.agent && one.talks.model.as_deref().unwrap_or_default() == sheet.fields.model)
        {
            sheet.fault = Some(tr!("Choose the agent it talks with").to_string());
            sheet.refused = Some(Stop::Agent);
            self.assistant_sheet_go(Stop::Agent, window, cx);
            return;
        }
        // A saved specialist can be absent today. Preserve it on unrelated edits, but never give it to a new assistant by copying.
        if sheet.shows_executor() && !sheet.can_choose_work(&sheet.fields.works_agent) {
            let unchanged = previous.and_then(|one| one.works.as_ref()).is_some_and(|seat| {
                seat.agent == sheet.fields.works_agent && seat.model.as_deref().unwrap_or_default() == sheet.fields.works_model
            });
            if !unchanged {
                sheet.more = true;
                sheet.fault = Some(tr!("Choose an agent").to_string());
                sheet.refused = Some(Stop::WorksAgent);
                self.assistant_sheet_go(Stop::WorksAgent, window, cx);
                return;
            }
        }
        let (asked, mut fields) = (sheet.form.clone(), sheet.fields.clone());
        sheet.skills.append_to(&mut fields.conversation_rules);
        let host = sheet.host.clone();
        let skills = sheet.skills.clone();
        let store = &self.assistants.store;
        match logic::save_on_computer(store, &asked, &fields, &host, |id, name| {
            skills.seed(&crate::assistant_skills::home::Home::new(store, id, name))
        }) {
            Ok(id) => {
                self.assistants.forget();
                match asked {
                    // `Create bot`: its Thread opens with the keyboard in the message field, and nothing is sent. Where its agent cannot be started the assistant is made all the same and
                    // the window says what is the matter, so that what was typed is not lost.
                    Which::New => {
                        self.assistants.sheet = None;
                        // A new set has no previous conversation. Start in the first
                        // explicit pick even when the window is in an unrelated folder.
                        if fields.folders.len() > 1 {
                            let first = crate::assistants::id::ProjectId::of(&host, &fields.folders[0]);
                            let action = self.assistant_act_in(id.as_str(), Some(&first), cx);
                            self.assistant_do(action, window, cx);
                        } else {
                            self.talk_to_assistant(id.as_str(), window, cx);
                        }
                        self.focus_current(window, cx);
                    }
                    Which::Edit { .. } => {
                        self.delegate_withdraw_lost(cx);
                        self.mend_waiting_hand_offs();
                        let base = Rc::new(self.assistants.store.read());
                        if let Some(sheet) = self.assistants.sheet.as_mut() {
                            // A concurrent edit must never become the base for a different draft.
                            let Some(one) = base.get(&id).filter(|one| one.is_active()) else {
                                sheet.fault = Some(tr!("That assistant is not there any more").into());
                                cx.notify();
                                return;
                            };
                            if one.host != host || !fields.matches_saved(one) {
                                sheet.fault = Some(fault_words(&crate::assistants::Fault::Stale { revision: one.revision }));
                                cx.notify();
                                return;
                            }
                            if sheet.base.get(&id).is_some_and(|old| old.host != host) { sheet.project = None; }
                            sheet.fields = Fields::of(one);
                            sheet.form = Which::Edit { id: id.clone(), seen: one.revision };
                            sheet.base = base;
                            sheet.fault = None;
                            sheet.refused = None;
                        }
                        self.refresh_bot_launches(&id, window, cx);
                    }
                }
                cx.notify();
            }
            Err(fault) => {
                let stop = match &fault {
                    crate::assistants::Fault::Name(_) | crate::assistants::Fault::NameTaken { .. } | crate::assistants::Fault::NameWasUsed { .. } => Some(Stop::Name),
                    crate::assistants::Fault::Place(_) | crate::assistants::Fault::Scope(_) | crate::assistants::Fault::Home(_) => Some(Stop::Projects),
                    crate::assistants::Fault::Text(_) => Some(match fields.invalid_text() {
                        Some(logic::InvalidText::Rules) => Stop::Rules,
                        Some(logic::InvalidText::Model) => Stop::Model,
                        Some(logic::InvalidText::WorkModel) => Stop::WorksModel,
                        _ => Stop::Role,
                    }),
                    _ => None,
                };
                if let Some(sheet) = self.assistants.sheet.as_mut() {
                    if matches!(stop, Some(Stop::WorksModel | Stop::Rules)) {
                        sheet.more = true;
                    }
                    sheet.fault = Some(fault_words(&fault));
                    sheet.refused = stop;
                }
                match stop {
                    Some(model @ (Stop::Model | Stop::WorksModel)) => self.assistant_sheet_open_list(model, window, cx),
                    _ => self.assistant_sheet_go(stop.unwrap_or(Stop::Name), window, cx),
                }
                cx.notify();
            }
        }
    }

    /// A personal assistant that is allowed in no Project (a new one with none chosen, or one that was changed to none) is given a folder of its own to work in (`assistants::sheet::settle_home`), so that it
    /// can be talked to with no Project and reaches none of the person's. Says whether a folder was made, or why it could not be (`Fault::Home`): the assistant is kept all the same, and what the caller
    /// says is that reason, not a request for a Project, for no Project is what is wrong. The same call is the retry.
    pub(super) fn assistant_settle_home(&mut self, id: &AssistantId) -> Result<bool, crate::assistants::Fault> {
        let made = crate::assistants::sheet::settle_home(&self.assistants.store, id)?;
        if made {
            self.assistants.forget();
        }
        Ok(made)
    }

    /// The standing of the agent that the sheet has chosen for a part, as it is now.
    fn assistant_sheet_standing(&self, key: &str, model: &str, part: Part) -> Option<Standing> {
        if key.is_empty() {
            return None;
        }
        let health = self.assistant_health_of(key);
        let facts = match &health {
            Some((health, off)) => Facts { health: Some(health), switched_off: *off, ..Facts::default() },
            None => Facts::default(),
        };
        let seat = Seat { agent: key.to_string(), model: Some(model.trim().to_string()).filter(|model| !model.is_empty()) };
        Some(agent::resolve(&seat, part, &facts))
    }

    fn assistant_template_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_ref().filter(|sheet| matches!(sheet.form, Which::New)) else { return };
        let quick = sheet.quick_examples();
        let editor = sheet.name.entity_id();
        let at = sheet.templates_at.get().unwrap_or_else(|| window.mouse_position());
        self.assistant_sheet_go(Stop::Templates, window, cx);
        let theme = self.theme;
        let owner = cx.weak_entity();
        let popup = controls::build_menu(window, cx, None, move |menu, _, _| {
            let mut menu = menu.min_w(px(192.0));
            for index in (4..4 + crate::assistant_skills::catalog::TEMPLATES.len()).chain(0..3) {
                if index == 0 { menu = menu.separator(); }
                if quick.contains(&index) { continue; }
                let (id, label) = starter(index);
                let owner = owner.clone();
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label, Default::default(), true, theme), || id.clone())
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        if this.assistants.sheet.as_ref().is_some_and(|sheet| sheet.name.entity_id() == editor) {
                            this.assistant_example(index, window, cx);
                        }
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-templates", None, at, popup, window, cx);
    }

    fn assistant_example(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        if !matches!(sheet.form, Which::New) {
            return;
        }
        let fields = &mut sheet.fields;
        let choice = (index != 3).then_some(index);
        let template = index.checked_sub(4).and_then(|i| crate::assistant_skills::catalog::TEMPLATES.get(i));
        sheet.skills.select(template.map(|t| t.id));
        sheet.example.choose(choice, &mut fields.role, &mut fields.conversation_rules);
        if sheet.role.read(cx).text() != fields.role.as_str() {
            sheet.role.update(cx, |field, cx| field.preset(&fields.role, window, cx));
        }
        if instruction_text(&sheet.rules.read(cx).value()) != fields.conversation_rules {
            sheet.rules.update(cx, |area, cx| area.set_value(fields.conversation_rules.clone(), window, cx));
        }
        sheet.fault = None;
        sheet.refused = None;
        self.assistant_sheet_go(Stop::Role, window, cx);
    }

    /// The keys of the sheet. A key that a field edits with is the field's; what is left to the sheet is Esc, Return, Tab, and the arrows and Space where no field has the keyboard.
    fn assistant_sheet_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A list of models that is open takes the arrows and Return wherever the keyboard is in the sheet: the words go to the field at its head, and Return takes the row that the arrows are on.
        let open_models = self.assistants.sheet.as_ref().and_then(|sheet| sheet.open).filter(|open| matches!(open, Stop::Model | Stop::WorksModel));
        if let Some(stop) = open_models.filter(|_| matches!(event.keystroke.key.as_str(), "up" | "down" | "enter")) {
            cx.stop_propagation();
            self.assistant_models_key(stop, event.keystroke.key.as_str(), window, cx);
            return;
        }
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        let key = event.keystroke.key.as_str();
        if sheet.tab == Tab::Access {
            if key != "escape" { return }
            if sheet.close_channel_form(window, cx) { cx.stop_propagation(); return }
        }
        if sheet.open == Some(Stop::Projects) && matches!(sheet.form, Which::Edit { .. })
            && sheet.fields.reach == Reach::Project && key != "escape" {
            cx.stop_propagation();
            self.assistant_sheet_put_list_away(window, cx);
            return;
        }
        let typing = sheet.in_a_field(window, cx);
        let stop = sheet.stop;
        if sheet.rules.focus_handle(cx).is_focused(window) && matches!(key, "up" | "down" | "enter") {
            return;
        }
        match key {
            "escape" => {
                cx.stop_propagation();
                if sheet.cancel_list() {
                    // The keyboard comes back to the line from the head of a list of models, which goes with the list: left there it would be in a field that is no longer drawn.
                    self.assistant_sheet_go(stop, window, cx);
                } else {
                    self.leave_assistant_sheet(window, cx);
                }
            }
            "enter" => {
                cx.stop_propagation();
                if sheet.open == Some(Stop::Projects) && sheet.other_folder {
                    self.assistant_sheet_choose_folder(window, cx);
                } else if sheet.open.take().is_some() {
                    sheet.before_list = None;
                    self.assistant_sheet_go(stop, window, cx);
                    self.commit_bot_edit(window, cx);
                } else if !typing && matches!(stop, Stop::Model | Stop::WorksModel | Stop::Agent | Stop::Projects) {
                    self.assistant_sheet_open_list(stop, window, cx);
                } else if stop == Stop::Computer {
                    self.bot_computer_menu(window, cx);
                } else if stop == Stop::Templates {
                    self.assistant_template_menu(window, cx);
                } else if let Stop::Example(index) = stop {
                    self.assistant_example(index, window, cx);
                } else if stop == Stop::More && !typing {
                    self.assistant_sheet_more(window, cx);
                } else if stop == Stop::Executor && !typing {
                    self.assistant_sheet_executor(window, cx);
                } else {
                    self.save_assistant_sheet(window, cx);
                }
            }
            "tab" => {
                cx.stop_propagation();
                self.assistant_sheet_tab(event.keystroke.modifiers.shift, window, cx);
            }
            "up" | "down" if typing => {
                cx.stop_propagation();
                self.assistant_sheet_tab(key == "up", window, cx);
            }
            "end" if sheet.open == Some(Stop::Projects) => {
                cx.stop_propagation();
                sheet.other_folder = true;
                sheet.folder_scroll.scroll_to_item(sheet.folders.len() + usize::from(sheet.fields.reach == Reach::Personal));
                cx.notify();
            }
            "left" | "right" | "up" | "down" | "space" if !typing => {
                cx.stop_propagation();
                let forward = matches!(key, "right" | "down");
                match stop {
                    Stop::Example(_) | Stop::Templates if key != "space" => {
                        let examples = sheet.ring().into_iter().filter(|s| matches!(s, Stop::Example(_) | Stop::Templates)).collect::<Vec<_>>();
                        if let Some(at) = examples.iter().position(|s| *s == stop) {
                            let next = if forward { (at + 1).min(examples.len() - 1) } else { at.saturating_sub(1) };
                            self.assistant_sheet_go(examples[next], window, cx);
                        }
                        return;
                    }
                    Stop::Templates => {
                        self.assistant_template_menu(window, cx);
                        return;
                    }
                    Stop::Example(index) => {
                        self.assistant_example(index, window, cx);
                        return;
                    }
                    Stop::Agent if key == "space" => {
                        self.assistant_sheet_open_list(stop, window, cx);
                        return;
                    }
                    Stop::Agent => sheet.step_agent(forward),
                    Stop::Reach if key != "space" => sheet.set_reach(if forward { Reach::Project } else { Reach::Personal }),
                    Stop::WorksAgent if key != "space" => sheet.step_works(forward),
                    // The line of a model opens its list: a list of models is too long for the arrows to step through it as they step through the agents.
                    Stop::Model | Stop::WorksModel if matches!(key, "space" | "up" | "down") => {
                        self.assistant_sheet_open_list(stop, window, cx);
                        return;
                    }
                    // Where the Project is ONE choice the arrows choose it, as they choose the agent; where the Projects are ticks the arrows walk and Space ticks.
                    Stop::Projects if key == "space" && sheet.open.is_none() => {
                        self.assistant_sheet_open_list(stop, window, cx);
                        return;
                    }
                    Stop::Projects if key == "space" && sheet.other_folder => {
                        self.assistant_sheet_choose_folder(window, cx);
                        return;
                    }
                    Stop::Projects if sheet.other_folder && forward => {
                        // Already on the last row. A further arrow must not select a Project.
                    }
                    Stop::Projects if sheet.other_folder && matches!(key, "up" | "left") => {
                        sheet.other_folder = false;
                        sheet.at = sheet.folders.len().saturating_sub(1);
                    }
                    // End reaches the folder dialog. Repeated Down on a single choice stays on the last Project.
                    Stop::Projects if sheet.open.is_some() && key == "down"
                        && (sheet.folders.is_empty() || !sheet.one_project() && sheet.at + 1 == sheet.folders.len()) => {
                        sheet.other_folder = true;
                    }
                    Stop::Projects if sheet.one_project() => match key {
                        "space" => sheet.flip_list(Stop::Projects),
                        _ => sheet.step_project(forward),
                    },
                    Stop::Projects => match key {
                        "up" => sheet.at = sheet.at.saturating_sub(1),
                        "down" => sheet.at = (sheet.at + 1).min(sheet.folders.len()),
                        "space" => {
                            let at = sheet.at;
                            sheet.toggle_folder(at);
                        }
                        _ => {}
                    },
                    Stop::More if key == "space" => {
                        self.assistant_sheet_more(window, cx);
                        return;
                    }
                    Stop::Executor if key == "space" => {
                        self.assistant_sheet_executor(window, cx);
                        return;
                    }
                    _ => {}
                }
                if sheet.open == Some(Stop::Projects) {
                    let offset = usize::from(sheet.fields.reach == Reach::Personal);
                    let no_project = sheet.one_project() && sheet.fields.folders.is_empty() && sheet.at < sheet.folders.len();
                    let row = if sheet.other_folder {
                        sheet.folders.len() + offset
                    } else if no_project {
                        0
                    } else {
                        sheet.at + offset
                    };
                    sheet.folder_scroll.scroll_to_item(row);
                }
                self.commit_bot_edit(window, cx);
                cx.notify();
            }
            _ => {}
        }
    }

    /// Whether one of the text fields on the sheet took the words of this input event.
    pub(super) fn assistant_sheet_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(sheet) = self.assistants.sheet.as_ref() else { return false };
        if sheet.tab == Tab::Access { return sheet.channel_type(text, window, cx) }
        if sheet.rules.focus_handle(cx).is_focused(window) {
            sheet.rules.update(cx, |area, cx| area.replace(text.to_owned(), window, cx));
            let text = instruction_text(&sheet.rules.read(cx).value());
            self.assistant_sheet_typed(Typed::Rules, text, window, cx);
            return true;
        }
        let Some(field) = sheet.field_of(sheet.stop).filter(|field| field.read(cx).focus.is_focused(window)).cloned() else { return false };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        true
    }

    /// `More options` opens or closes: the keyboard stays on it, and what was typed in them is kept while they are folded.
    fn assistant_sheet_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.assistant_sheet_go(Stop::More, window, cx);
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            sheet.more = !sheet.more;
            if sheet.more {
                sheet.reveal(Stop::Executor);
            }
        }
    }

    /// One field in its well, with the keyboard in it when it is pressed.
    fn assistant_well(&self, stop: Stop, field: &Entity<Field>, name: &'static str, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let refused = self.assistants.sheet.as_ref().is_some_and(|sheet| sheet.refused == Some(stop));
        let focus = field.read(cx).focus.clone();
        let state = if refused {
            FieldState::Refused
        } else if focus.is_focused(window) {
            FieldState::Focused
        } else {
            FieldState::Rest
        };
        probe::named(
            controls::field_well(&theme, state)
                .flex_1().min_w_0()
                .id(name)
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.assistant_sheet_go(stop, window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(div().flex_1().min_w_0().child(field.clone())),
            || name.to_string(),
        )
        .into_any_element()
    }

    /// The line of a choice: a well that says what is chosen, with its picture before it and the chevron after it, and under it the list where that is open. A press on it opens or puts away the list.
    #[allow(clippy::too_many_arguments)]
    fn assistant_pick(
        &self,
        stop: Stop,
        id: &'static str,
        lead: Option<gpui_kit::AnyElement>,
        title: SharedString,
        place: Option<SharedString>,
        ink: Hsla,
        list: Option<gpui_kit::AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(sheet) = self.assistants.sheet.as_ref() else { return div().into_any_element() };
        let open = sheet.open == Some(stop);
        let refused = sheet.refused == Some(stop);
        let state = if refused { FieldState::Refused } else if open { FieldState::Focused } else { FieldState::Rest };
        let hint = match stop {
            Stop::Projects => place.map(|path| widgets::tip_with(tr!("Folder").to_owned(), path.to_string(), theme)),
            Stop::Model => Some(widgets::tip_with(tr!("Model").to_owned(), title.to_string(), theme)),
            Stop::Agent => Some(widgets::tip_with(tr!("Agent").to_owned(), title.to_string(), theme)),
            _ => None,
        };
        let well = if stop == Stop::Projects {
            let chip = controls::chip(id, title, theme).on(Tone::Floating).icon(assets::FOLDER).chevron()
                .selected(open).max_w_full().when_some(hint, |chip, tip| chip.tooltip(tip))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.assistant_sheet_open_list(stop, window, cx);
                }));
            probe::named(chip, move || id.to_string()).into_any_element()
        } else {
            let face = if lead.is_none() && !refused {
                controls::select_chip(id, title, open, &theme).min_w_0().max_w(px(200.0)).w_full()
            } else {
                controls::field_well(&theme, state).id(id).w_full().cursor_pointer()
                    .lit_shaped(&theme, design::Lit::Row).children(lead)
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(ink).child(title))
                    .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint))
            };
            let well = face.when_some(hint, |well, tip| well.tooltip(tip))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.assistant_sheet_open_list(stop, window, cx);
                }));
            probe::named(well, move || id.to_string()).into_any_element()
        };
        div()
            .relative()
            .flex_1()
            .min_w_0().flex().justify_end()
            .child(well)
            .children(list.map(|list| div().absolute().top(px(PICK + design::XS)).left_0().size_0().child(list)))
            .into_any_element()
    }

    /// A row of a list that is open under a choice: the picture, the name and the place under it, the one word that says how it stands where it is not simply there, and a tick at the end for what is chosen.
    #[allow(clippy::too_many_arguments)]
    fn assistant_pick_row(
        &self,
        id: String,
        lead: Option<gpui_kit::AnyElement>,
        title: SharedString,
        place: Option<SharedString>,
        word: Option<&'static str>,
        on: bool,
        cursor: bool,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let height = if place.is_some() { PICK_TALL } else { controls::ROW };
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_center()
            .child(div().truncate().text_size(px(12.5)).text_color(theme.text).child(title))
            .children(place.map(|place| div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(place)));
        let row = div()
            .id(SharedString::from(id.clone()))
            .w_full()
            .h(px(height))
            .flex_none()
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .shaped(design::Form::Control)
            .cursor_pointer()
            .when(cursor, |row| row.bg(design::picked_tab(&theme)))
            .lit_shaped(&theme, design::Lit::Row)
            .children(lead)
            .child(words)
            .children(word.map(|word| div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(word)))
            .child(div().flex_none().w(px(controls::ICON_SMALL)).h(px(controls::ICON_SMALL)).children(on.then(|| glyph(assets::CHECK, controls::ICON_SMALL, theme.text))))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                press(this, window, cx);
            }));
        probe::named(row, move || id).into_any_element()
    }

    /// The card of a list that is open: over everything, as wide as the line it hangs from.
    fn assistant_pick_card(&self, name: &'static str, width: f32, limit: f32, rows: Vec<gpui_kit::AnyElement>) -> gpui_kit::AnyElement {
        self.assistant_pick_card_of(name, width, None, None, limit, rows, None)
    }

    /// The same with a head over the rows that stays where it is while they scroll, a scroll that the keys can move (`scroll`), as much room as `limit` allows, and a foot under them that stays
    /// where it is as well (the `Done` of a set of ticks).
    #[allow(clippy::too_many_arguments)]
    fn assistant_pick_card_of(
        &self,
        name: &'static str,
        width: f32,
        head: Option<gpui_kit::AnyElement>,
        scroll: Option<&ScrollHandle>,
        limit: f32,
        rows: Vec<gpui_kit::AnyElement>,
        foot: Option<gpui_kit::AnyElement>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let list = div()
            .id(SharedString::from(format!("{name}-rows")))
            .flex()
            .flex_col()
            .max_h(px(limit))
            .overflow_y_scroll()
            .when_some(scroll, |list, scroll| list.track_scroll(scroll))
            .children(rows);
        let card = widgets::card_of(theme, design::POP)
            .w(px(width))
            .p(px(design::HALF))
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(head)
            .child(list)
            .children(foot.map(|foot| div().w_full().flex().justify_end().pt(px(design::XS)).child(foot)));
        let card = controls::mount(probe::named(card, move || name.to_string()), name);
        gpui_kit::deferred(gpui_kit::anchored().child(card).snap_to_window_with_margin(px(design::SM))).with_priority(crate::layers::Layer::PopupOver.level()).into_any_element()
    }

    /// The line of a model: the model that is chosen, or the agent's own choice, and under it the list where that is open. `id` is the name of the line to a script; the rows of the list are named
    /// from it (`NAME-own`, `NAME-row-N`, `NAME-typed`).
    fn assistant_model_line(&self, stop: Stop, id: &'static str, width: f32, limit: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(sheet) = self.assistants.sheet.as_ref() else { return div().into_any_element() };
        let (key, set) = sheet.model_part(stop).unwrap_or_default();
        let (title, ink) = if set.trim().is_empty() {
            (tr!("Default").to_string(), theme.text_dim)
        } else {
            // What the agent called it where a list says it, else the id as it was written.
            let listed = if key.is_empty() { Vec::new() } else { crate::small_jobs::listed(key) };
            match models::titles(&listed).get(set) {
                Some(name) => ((*name).to_owned(), theme.text),
                None if !models::usable(set) => (tr!("Choose a model").to_string(), theme.warn),
                None if !listed.is_empty() => (format!("{} · {set}", tr!("Not in its list")), theme.warn),
                _ => (set.to_string(), theme.text),
            }
        };
        let list = (sheet.open == Some(stop)).then(|| self.assistant_model_card(stop, id, width, limit, cx));
        self.assistant_pick(stop, id, None, SharedString::from(title), None, ink, list, cx)
    }

    /// The list under a model line: the field of the search at its head and the rows under it, as the Thread's menu of models has them (`model_search`), with the quiet lines last.
    fn assistant_model_card(&self, stop: Stop, id: &'static str, width: f32, limit: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (Some(offer), Some(sheet)) = (self.assistant_model_offer(stop), self.assistants.sheet.as_ref()) else { return div().into_any_element() };
        let name: &'static str = if stop == Stop::Model { "assistant-sheet-model-list" } else { "assistant-sheet-works-model-list" };
        let mut rows: Vec<gpui_kit::AnyElement> = Vec::with_capacity(offer.rows.len() + offer.notes.len() + 2);
        let at = offer.position_of(sheet.pick.as_deref());
        for (place, row) in offer.rows.iter().enumerate() {
            if let Some(heading) = &row.heading {
                rows.push(div().w_full().h(px(controls::ROW)).px(px(design::SM)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(heading.clone())).into_any_element());
            }
            let (row_id, title, word) = match &row.entry {
                models::Entry::Own => (format!("{id}-own"), tr!("The agent's own choice").to_string(), None),
                models::Entry::Listed { title, .. } => (format!("{id}-row-{place}"), title.clone(), None),
                models::Entry::Kept { value } => (format!("{id}-row-{place}"), value.clone(), Some(tr!("Not in its list"))),
                models::Entry::Typed { value } => (format!("{id}-typed"), tr_f!("Use “{text}”", text = value), None),
            };
            let value = row.entry.value().to_string();
            let editor = sheet.name.entity_id();
            let provider = sheet.model_part(stop).map(|(agent, _)| agent.to_owned());
            rows.push(self.assistant_pick_row(
                row_id,
                None,
                SharedString::from(title),
                None,
                word,
                row.lit,
                Some(place) == at,
                move |this, window, cx| {
                    if this.assistants.sheet.as_ref().is_some_and(|sheet| sheet.name.entity_id() == editor
                        && sheet.model_part(stop).map(|(key, _)| key) == provider.as_deref()) {
                        this.assistant_sheet_pick_model(stop, &value, window, cx);
                    }
                },
                cx,
            ));
        }
        for note in &offer.notes {
            rows.push(div().w_full().px(px(design::SM)).py(px(design::XS)).text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(note.clone())).into_any_element());
        }
        let head = div()
            .flex()
            .flex_col()
            .child(model_search::field_row(&theme, &sheet.search, cx))
            .child(div().w_full().h(px(1.0)).mb(px(design::XS)).bg(design::line(&theme, Tone::Floating)))
            .into_any_element();
        self.assistant_pick_card_of(name, width, Some(head), Some(&sheet.scroll), limit, rows, None)
    }

    // The four settings tabs have two view models. Both draw this same opaque frame
    // without replaying the opening animation when focus passes between them.
    pub(super) fn bot_settings_frame(&self, (width, height): (f32, f32)) -> gpui_kit::Div {
        let wide = (width - 2.0 * INSET).clamp(0.0, CARD_WIDTH);
        let room = (height - self.bar_height() - design::LG - INSET).clamp(180.0, CARD_HEIGHT);
        floating_sheet(&self.theme).absolute().min_h_0()
            .w(px(wide)).h(px(room))
            .top(px(((height - room) / 2.0).max(INSET))).left(px(((width - wide) / 2.0).max(0.0)))
            .p(px(anatomy::SHEET_PAD)).gap(px(controls::MD)).occlude()
    }

    /// The sheet, or nothing while none is open.
    pub(super) fn render_assistant_sheet(&self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(sheet) = &self.assistants.sheet else {
            probe::forget_named("assistant-sheet");
            return None;
        };
        if self.assistants.persona.is_some() && sheet.tab == Tab::Access {
            return self.render_sheet_soul(size, window, cx);
        }
        let theme = self.theme;
        let (width, height) = size;
        let wide = (width - 2.0 * INSET).clamp(0.0, CARD_WIDTH);
        let top = self.bar_height() + design::LG;
        // Over the plus that asked for it where there is one: a plus at the foot has the card stand a little above the press, and one along the top has it hang under the press. A sheet that
        // nothing asked for by a press stands at the top, in the middle, as every sheet does.
        let editing = matches!(sheet.form, Which::Edit { .. });
        let spot = sheet.anchor.filter(|_| !editing).map(|at| (f32::from(at.x), f32::from(at.y)));
        let anchored = spot.filter(|(_, y)| (*y).max(height - *y) >= 460.0);
        let at_foot = anchored.filter(|(_, y)| *y > height / 2.0);
        let room = match (at_foot, anchored) {
            (Some((_, y)), _) => (y - design::LG - design::SM - INSET).max(180.0),
            (None, Some((_, y))) => (height - y - design::LG - INSET).max(180.0),
            (None, None) => (height - top - INSET).max(180.0),
        };
        // The room that a list has under its line: the card, less its own room and the words before the line.
        let line_width = (wide - 2.0 * (anatomy::SHEET_PAD + design::MD)).max(1.0);
        // Leave the active line and the search or Done control outside the scrolling rows.
        let available = (height - 2.0 * INSET - 2.0 * PICK_TALL).max(PICK_TALL);
        let model_limit = available.min(MODEL_ROWS * controls::ROW);
        let folder_limit = available.min(FOLDER_ROWS * controls::ROW);
        let mine = |stop: Stop| sheet.stop == stop;
        let ring = |stop| controls::ring_shown(mine(stop) && sheet.focus.is_focused(window), window.last_input_was_keyboard());
        let note = |words: String, ink: Hsla| anatomy::sub(ink).child(SharedString::from(words)).into_any_element();
        let line = |word: &'static str, body: gpui_kit::AnyElement|
            anatomy::field_row(&theme, word, body).into_any_element();
        let picker = |stop, body: gpui_kit::AnyElement| div().min_w_0().flex_1().flex().shaped(design::Form::Control)
            .when(ring(stop), |face| face.shadow(controls::focus_ring(&theme))).child(body);
        let select = |stop, word: &'static str, body: gpui_kit::AnyElement| {
            let face = div().w(px(200.0_f32.min(line_width * 0.55))).flex().child(picker(stop, body));
            anatomy::row(&theme, word, None, face).into_any_element()
        };

        let name = self.assistant_well(Stop::Name, &sheet.name, "assistant-sheet-name", window, cx);
        let role = self.assistant_well(Stop::Role, &sheet.role, "assistant-sheet-role", window, cx);
        let rules = (editing || sheet.more).then(|| {
            let state = if sheet.refused == Some(Stop::Rules) { FieldState::Refused }
                else if sheet.rules.focus_handle(cx).is_focused(window) { FieldState::Focused }
                else { FieldState::Rest };
            let id = "assistant-sheet-rules";
            let area = controls::field_well(&theme, state).id(id).flex_1().min_w_0().h_auto().py(px(design::XS))
                .cursor_text().on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.assistant_sheet_go(Stop::Rules, window, cx);
                    cx.stop_propagation();
                }))
                .child(div().min_w_0().flex_1().whole_letters_of(&sheet.rules)
                    .child(Textarea::new(&sheet.rules).xsmall().appearance(false).bordered(false).text_size(px(13.0)).line_height(px(18.0))));
            anatomy::field_row(&theme, tr!("Instructions"), probe::named(area, move || id.to_string()))
                .min_h(px(72.0)).py(px(design::XS)).into_any_element()
        });

        // The agent it talks with: one line with the agent's mark, and the standing of the agent under it only where it is not simply ready.
        let chosen_agent = sheet.agents.iter().find(|offered| offered.key == sheet.fields.agent);
        let agent_list = (sheet.open == Some(Stop::Agent)).then(|| {
            let rows: Vec<gpui_kit::AnyElement> = sheet
                .agents
                .iter()
                .map(|offered| {
                    let key = offered.key.clone();
                    let id = format!("assistant-sheet-agent-{}", offered.key);
                    let on = sheet.fields.agent == offered.key;
                    self.assistant_pick_row(
                        id,
                        Some(super::list_limits::mark_of(&offered.name, theme)),
                        SharedString::from(offered.name.clone()),
                        None,
                        offered.word,
                        on,
                        on,
                        move |this, window, cx| this.assistant_sheet_pick_agent(&key, window, cx),
                        cx,
                    )
                })
                .collect();
            self.assistant_pick_card("assistant-sheet-agents", line_width, folder_limit, rows)
        });
        let agent_face = match chosen_agent {
            Some(offered) => (offered.name.clone(), theme.text, Some(super::list_limits::mark_of(&offered.name, theme))),
            None if sheet.agents.is_empty() => (tr!("No agent is installed here yet").to_string(), theme.warn, None),
            None => (tr!("Choose an agent").to_string(), theme.text_faint, None),
        };
        let agent_line = self.assistant_pick(Stop::Agent, "assistant-sheet-agent", agent_face.2, SharedString::from(agent_face.0), None, agent_face.1, agent_list, cx);
        // Said only where the agent cannot be used, and what to do about it: an agent that is found and not yet confirmed says nothing here (its Thread says what is wrong, if anything is).
        let standing = match self.assistant_sheet_standing(&sheet.fields.agent, &sheet.fields.model, Part::Talks) {
            None | Some(Standing::Ready(_)) => None,
            Some(Standing::Blocked(blocked)) => {
                let key = sheet.fields.agent.clone();
                let words = note(why_words(&blocked.why, &agent_name(&key)), theme.warn);
                let next = blocked.next;
                let id = "assistant-sheet-repair";
                let button = controls::chip(id, next_words(next), theme).on(Tone::Floating).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.assistant_sheet_repair(next, &key, window, cx);
                }));
                let fix = probe::named(button, || id.to_string());
                Some(div().flex().items_center().gap(px(design::SM)).child(div().flex_1().min_w_0().child(words)).child(fix).into_any_element())
            }
        };

        // The Project it works in: one line, and the places of the Projects under their names, so that two folders of one name are two lines that differ.
        let home = crate::procinfo::home();
        let places: Vec<String> = sheet.folders.iter().map(|folder| super::assistant_allow::place_of(folder, home.as_deref(), super::assistant_allow::PLACE_MOST_IN_FIELD)).collect();
        let named_folder = |at: usize| sheet.folders.get(at).map_or_else(String::new, |folder| self.config.project_label(folder));
        let fixed = editing && sheet.fields.reach == Reach::Project;
        let ticked: Vec<usize> = (0..sheet.folders.len()).filter(|at| sheet.is_allowed(*at)).collect();
        // A personal assistant may work in none of the person's Projects: `No Project` stands first for it, then the Projects, and last the system's own dialog for a folder that none of them is.
        let none_allowed = sheet.fields.reach == Reach::Personal;
        let paths: Vec<_> = if ticked.is_empty() && none_allowed {
            match &sheet.form {
                Which::Edit { id, .. } => sheet.base.get(id).into_iter().flat_map(|one| &one.allowed)
                    .filter(|p| crate::assistants::store::is_home(&p.root)).map(|p| PathBuf::from(&p.root)).collect(),
                Which::New => Vec::new(),
            }
        } else {
            ticked.iter().map(|&at| sheet.folders[at].clone()).collect()
        };
        let project_list = (sheet.open == Some(Stop::Projects)).then(|| {
            let mut actions = Vec::new();
            for (index, path) in paths.iter().enumerate() {
                let Some(text) = path.to_str().filter(|s| !s.chars().any(char::is_control)) else { continue };
                for (action, label) in [("copy", tr!("Copy path")), ("show", tr!(crate::os_words::file_words(tr_const!("Show in Finder"))))] {
                    let path = path.clone();
                    let text = text.to_owned();
                    let project = (paths.len() > 1).then(|| SharedString::from(self.config.project_label(&path)));
                    actions.push(self.assistant_pick_row(format!("assistant-sheet-folder-{action}-{index}"), None,
                        label.into(), project, None, false, false, move |this, window, cx| {
                            this.assistant_sheet_put_list_away(window, cx);
                            if action == "copy" {
                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone()));
                                this.say_here(tr!("Copied").into(), false, cx);
                            } else {
                                let uri = crate::acp::file_uri(&path);
                                if crate::links::local_file(&uri).as_ref() == Some(&path) {
                                    crate::links::open(&uri, cx);
                                } else {
                                    this.say_here_error(tr!("Folder unavailable").into(), cx);
                                }
                            }
                        }, cx));
                }
            }
            if fixed {
                return self.assistant_pick_card("assistant-sheet-folders", line_width, folder_limit, actions);
            }
            let none = none_allowed.then(|| {
                self.assistant_pick_row(
                    "assistant-sheet-folder-none".to_string(),
                    Some(glyph(assets::FOLDER, controls::ICON, theme.text_faint).into_any_element()),
                    SharedString::from(tr!("No Project")),
                    Some(SharedString::from(tr!("It works in a folder of its own"))),
                    None,
                    sheet.fields.folders.is_empty(),
                    sheet.one_project() && !sheet.other_folder && sheet.fields.folders.is_empty(),
                    |this, window, cx| this.assistant_sheet_pick_no_project(window, cx),
                    cx,
                )
            });
            let projects: Vec<gpui_kit::AnyElement> = (0..sheet.folders.len())
                .map(|at| {
                    self.assistant_pick_row(
                        format!("assistant-sheet-folder-{at}"),
                        Some(glyph(assets::FOLDER, controls::ICON, theme.text_dim).into_any_element()),
                        SharedString::from(named_folder(at)),
                        Some(SharedString::from(places[at].clone())),
                        None,
                        sheet.is_allowed(at),
                        mine(Stop::Projects) && !sheet.other_folder && sheet.at == at && (!sheet.one_project() || sheet.is_allowed(at)),
                        move |this, window, cx| this.assistant_sheet_pick_folder(at, window, cx),
                        cx,
                    )
                })
                .collect();
            let other = self.assistant_pick_row(
                "assistant-sheet-folder-other".to_string(),
                Some(glyph(assets::FOLDER_PLUS, controls::ICON, theme.text_dim).into_any_element()),
                SharedString::from(tr!("Choose another folder\u{2026}")),
                None,
                None,
                false,
                mine(Stop::Projects) && sheet.other_folder,
                |this, window, cx| this.assistant_sheet_choose_folder(window, cx),
                cx,
            );
            let rows: Vec<gpui_kit::AnyElement> = none.into_iter().chain(projects).chain(std::iter::once(other)).chain(actions).collect();
            // Keep dismissal outside the scroll area even on a single-choice list.
            let done = Some({
                let id = "assistant-sheet-folders-done";
                let button = controls::chip(id, tr!("Done"), theme).on(Tone::Floating).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if let Some(sheet) = this.assistants.sheet.as_mut() {
                        sheet.open = None;
                        sheet.before_list = None;
                    }
                    this.assistant_sheet_go(Stop::Projects, window, cx);
                    this.commit_bot_edit(window, cx);
                }));
                let done = probe::named(button, || id.to_string());
                if none_allowed && sheet.one_project() {
                    let add = "assistant-sheet-multiple";
                    let multiple = controls::chip(add, tr!("Select multiple"), theme).on(Tone::Floating)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            if let Some(sheet) = this.assistants.sheet.as_mut()
                                && sheet.open == Some(Stop::Projects) && sheet.fields.reach == Reach::Personal
                            {
                                sheet.cancel_list();
                                sheet.selection = draft::Selection::Multiple;
                                this.assistant_sheet_open_list(Stop::Projects, window, cx);
                            }
                        }));
                    div().flex().gap(px(design::SM)).child(probe::named(multiple, || add.to_string())).child(done).into_any_element()
                } else {
                    done.into_any_element()
                }
            });
            self.assistant_pick_card_of("assistant-sheet-folders", line_width, None, Some(&sheet.folder_scroll), folder_limit, rows, done)
        });
        let (project_title, project_hint) = match ticked.as_slice() {
            [] if none_allowed => (tr!("Its own folder").to_owned(), Some(tr!("Made and kept by Cursio").to_owned())),
            [] => (tr!("Choose a Project").to_owned(), None),
            [one] => {
                let name = if fixed {
                    self.assistant_own_project_words(home.as_deref()).map(|words| words.0).unwrap_or_else(|| named_folder(*one))
                } else { named_folder(*one) };
                let short = sheet.folders[*one].file_name().map(|leaf| leaf.to_string_lossy().into_owned());
                (name, short)
            }
            many => (tr_n!(many.len(), "{n} Project", "{n} Projects"), Some(many.iter().map(|at| named_folder(*at)).collect::<Vec<_>>().join(", "))),
        };
        let full = (!paths.is_empty()).then(|| paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"));
        let project_pick = self.assistant_pick(Stop::Projects, "assistant-sheet-project-pick", None, project_title.into(),
            full.map(SharedString::from), theme.text, project_list, cx);
        let project_line = if sheet.host.is_empty() {
            anatomy::row(&theme, tr!("Folder"), project_hint,
                div().w(px(200.0_f32.min(line_width * 0.55))).flex().child(picker(Stop::Projects, project_pick))).into_any_element()
        } else if fixed {
            anatomy::row(&theme, tr!("Folder"), None, anatomy::sub(theme.text_dim).max_w(px(260.0)).truncate()
                .child(sheet.remote_folder.read(cx).text().to_owned())).into_any_element()
        } else {
            let field = self.assistant_well(Stop::RemoteFolder, &sheet.remote_folder, "bot-remote-folder", window, cx);
            let mut row = div().flex_1().min_w_0().flex().gap(px(design::SM)).items_center().child(field);
            if editing && sheet.destination_changed() {
                row = row.child(self.notes_chip("bot-computer-save".into(), tr!("Save"), cx,
                    |this, window, cx| this.save_assistant_sheet(window, cx)));
            }
            line(tr!("Folder"), row.into_any_element())
        };
        let computer = self.bot_computer(sheet, fixed, ring(Stop::Computer), cx);

        let reach_section = (!editing && sheet.more).then(|| {
            let pick = |reach: Reach, id: &'static str, words: &'static str, cx: &mut Context<Self>| {
                let segment = controls::segment(id, words, sheet.fields.reach == reach, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.assistant_sheet_pick_reach(reach, window, cx);
                }));
                probe::named(segment, || id.to_string())
            };
            let personal = pick(Reach::Personal, "assistant-sheet-personal", tr!("Personal"), cx);
            let project = pick(Reach::Project, "assistant-sheet-project", tr!("One Project"), cx);
            let scope = controls::segmented(theme).when(ring(Stop::Reach), |track| track.shadow(controls::focus_ring(&theme)))
                .child(personal).child(project);
            anatomy::row(&theme, tr!("Scope"), None, scope).into_any_element()
        });

        // The options that most people leave alone.
        let more_id = "assistant-sheet-more";
        let more_words = if sheet.more { tr!("Fewer options") } else { tr!("More options") };
        let more = probe::named(
            div()
                .id(more_id)
                .h(px(controls::ROW))
                .px(px(design::SM))
                .flex()
                .items_center()
                .gap(px(design::XS))
                .shaped(design::Form::Control)
                .cursor_pointer()
                .lit_shaped(&theme, design::Lit::Row)
                .when(ring(Stop::More), |row| row.shadow(controls::focus_ring(&theme)))
                .text_size(px(12.5))
                .text_color(theme.text_dim)
                .child(glyph(if sheet.more { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_faint))
                .child(more_words)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.assistant_sheet_more(window, cx);
                })),
            || more_id.to_string(),
        )
        .into_any_element();
        let workspace_caption = anatomy::caption(&theme, tr!("Workspace")); // words-allow: the bot’s workspace and conversation seat are independent of any Project or Thread
        let same_executor = tr!("Same as conversation");
        let advanced: Vec<gpui_kit::AnyElement> = if editing || sheet.more {
            // One pair of agent and model is what an assistant has. Another agent, or another model, for its work is a setting that a person switches on, and one that an assistant has is shown as it is.
            let separate = sheet.shows_executor();
            let executor_id = "assistant-sheet-executor";
            let delegate = tr!("Separate executor");
            let switch = Switch::new(executor_id).small().checked(separate).accessibility_label(delegate)
                .on_click(cx.listener(|this, _: &bool, window, cx| {
                    cx.stop_propagation();
                    this.assistant_sheet_executor(window, cx);
                }));
            let hint = (!separate).then(|| same_executor.to_owned());
            let executor = anatomy::row(&theme, delegate, hint,
                probe::named(div().flex_none().shaped(design::Form::Round)
                    .when(ring(Stop::Executor), |face| face.shadow(controls::focus_ring(&theme))).child(switch), move || executor_id.to_string()));
            let mut parts = vec![executor.into_any_element()];
            if separate {
                let works: Vec<gpui_kit::AnyElement> = sheet.work_choices()
                    .map(|offered| {
                        let key = offered.key.clone();
                        let id = format!("assistant-sheet-works-{}", if offered.key.is_empty() { "same" } else { offered.key.as_str() });
                        let chip = controls::chip(SharedString::from(id.clone()), offered.name.clone(), theme)
                            .on(Tone::Floating)
                            .selected(sheet.fields.works_agent == offered.key)
                            .when(ring(Stop::WorksAgent) && sheet.fields.works_agent == offered.key,
                                |chip| chip.shadow(controls::focus_ring(&theme)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.assistant_sheet_pick_works(&key, window, cx);
                            }));
                        probe::named(chip, move || id).into_any_element()
                    })
                    .collect();
                let mut choices = div().flex().flex_wrap().gap(px(design::XS)).children(works);
                let ready = sheet.can_choose_work(&sheet.fields.works_agent);
                let key = if sheet.fields.works_agent.is_empty() { &sheet.fields.agent } else { &sheet.fields.works_agent };
                if !ready {
                    let reason = if key.is_empty() { tr!("Choose an agent").to_string() } else { format!("{} · {}", agent_name(key), tr!("Not available")) };
                    let model = &sheet.fields.works_model;
                    choices = choices.child(note(if model.is_empty() { reason } else { format!("{reason} · {model}") }, theme.warn));
                } else if let Some(Standing::Blocked(blocked)) = self.assistant_sheet_standing(key, &sheet.fields.works_model, Part::Works) {
                    choices = choices.child(note(why_words(&blocked.why, &agent_name(key)), theme.warn));
                }
                parts.push(anatomy::field_row(&theme, tr!("Agent that does its work"), choices.flex_1().min_w_0()).py(px(design::XS)).into_any_element());
                if ready {
                    let works_model = self.assistant_model_line(Stop::WorksModel, "assistant-sheet-works-model", line_width, model_limit, cx);
                    parts.push(select(Stop::WorksModel, tr!("Model that does its work"), works_model));
                }
            }
            parts
        } else {
            Vec::new()
        };

        // What saving would do to what it already has.
        let consequences = logic::consequences_on_computer(&sheet.base, &sheet.form, &sheet.fields, &sheet.host);
        let removes_access = consequences.iter().any(|change| matches!(change, Consequence::TakenBack { .. }));
        let changes: Vec<gpui_kit::AnyElement> = consequences.iter()
            .map(|change| note(consequence_words(change), if matches!(change, Consequence::TakenBack { .. }) { theme.warn } else { theme.text_dim }))
            .collect();
        // What is wrong is said ONCE: the refusal of the last press of the button, and not a second line about the same thing under it.
        let fault = sheet.fault.clone().map(|words| note(words, theme.danger));

        let cancel_id = "assistant-sheet-cancel";
        let cancel = probe::named(
            controls::small_button(cancel_id, assets::CLOSE, theme).on(Tone::Floating).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.leave_assistant_sheet(window, cx);
            })),
            || cancel_id.to_string(),
        );
        let save_id = "assistant-sheet-save";
        let save = probe::named(
            widgets::button(save_id, tr!("Create bot"), widgets::Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.save_assistant_sheet(window, cx);
            })),
            || save_id.to_string(),
        );
        let head = match &sheet.form {
            Which::Edit { id, .. } => self.bot_heading(sheet.base.get(id)?, sheet.tab, cx),
            Which::New => {
                let lines = sheet.began.as_ref().map(|began| anatomy::sub(theme.text_dim).child(began_words(began)));
                div().flex().items_center().gap(px(design::SM))
                    .child(div().flex_1().min_w_0().child(anatomy::head(&theme, tr!("New bot"), lines)))
                    .child(self.bot_package_buttons(false, cx))
                    .child(cancel)
            }
        };
        let examples = (!editing).then(|| {
            let mut row = div().flex_1().min_w_0().flex().items_center().gap(px(design::XS));
            for index in sheet.quick_examples() {
                let (id, words) = starter(index);
                let active = sheet.example.selected == Some(index);
                let mut chip = controls::chip(SharedString::from(id.clone()), words, theme).on(Tone::Floating)
                    .flex_shrink(1.0).min_w_0().px(px(design::XS))
                    .selected(active)
                    .when(ring(Stop::Example(index)), |chip| chip.shadow(controls::focus_ring(&theme)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.assistant_example(index, window, cx);
                    }));
                if let Some(template) = index.checked_sub(4).and_then(|i| crate::assistant_skills::catalog::TEMPLATES.get(i)) {
                    chip = chip.tooltip(widgets::tip_with(template.role.to_owned(), template.skills.iter()
                        .map(|skill| skill.slug).collect::<Vec<_>>().join(" · "), theme));
                }
                if active {
                    let clear = "assistant-example-clear";
                    let close = div().id(clear).flex_none().cursor_pointer()
                        .tooltip(widgets::tip(tr!("Clear example"), None, None, theme))
                        .child(glyph(assets::CLOSE, controls::ICON_SMALL, if mine(Stop::Example(3)) { theme.accent } else { theme.text }))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.assistant_example(3, window, cx);
                        }));
                    chip = chip.child(probe::named(close, move || clear.to_owned()));
                }
                row = row.child(probe::named(chip, move || id));
            }
            let at = sheet.templates_at.clone();
            let more = controls::chip("assistant-template-more", tr!("More"), theme).chevron().on(Tone::Floating)
                .px(px(design::XS)).when(ring(Stop::Templates), |chip| chip.shadow(controls::focus_ring(&theme)))
                .child(canvas(move |bounds, _, _| at.set(Some(bounds.bottom_left())), |_, _, _, _| {}).absolute().size_full())
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.assistant_template_menu(window, cx);
                }));
            line(tr!("Start from"), row.child(probe::named(more, || "assistant-template-more".into())).into_any_element())
        });
        let model = self.assistant_model_line(Stop::Model, "assistant-sheet-model", line_width, model_limit, cx);
        let mut body = div().id("assistant-sheet-body").track_scroll(&sheet.body_scroll)
            .min_h_0().flex().flex_col().gap(px(design::SM)).overflow_y_scroll()
            .when(!editing, |body| body.max_h(px((room - 2.0 * anatomy::SHEET_PAD - 96.0).max(0.0))));
        let mut footer = None;
        if let Which::Edit { id, seen } = &sheet.form {
            body = body.flex_1().gap(px(design::LG));
            if sheet.tab == Tab::Access {
                body = body.child(self.bot_access(sheet, id, window, cx));
            } else {
                let purpose = anatomy::rows(&theme, [line(tr!("What it's for"), role)].into_iter().chain(rules));
                let agent = anatomy::rows(&theme, [select(Stop::Agent, tr!("Runs on"), agent_line), select(Stop::Model, tr!("Model"), model)]);
                let warning = sheet.base.get(id).filter(|one| one.bindings.iter().any(|b| b.is_active()))
                    .map(|_| anatomy::footnote(&theme, tr!("Changing agents starts a new Thread. Earlier Threads stay with the previous agent.")));
                let workspace = anatomy::rows(&theme, [computer, project_line].into_iter().chain(advanced).chain([self.bot_pause_row(sheet, id, cx)]));
                body = body.child(self.bot_identity(sheet, id, *seen, name, cx))
                    .child(anatomy::section(anatomy::caption(&theme, tr!("Purpose")), purpose))
                    .child(anatomy::section(anatomy::caption(&theme, tr!("Agent")), div().flex().flex_col().child(agent).children(warning).children(standing)))
                    .child(anatomy::section(workspace_caption, workspace))
                    .children(changes);
            }
            body = body.children(fault);
        } else {
            let half = |stop, label: &'static str, pick: gpui_kit::AnyElement| div().min_w_0().flex_1().flex().items_center().gap(px(design::SM))
                .child(anatomy::row_title(&theme, label).flex_none()).child(picker(stop, pick));
            let pair = anatomy::group(&theme).px(px(design::MD)).py(px(design::XS))
                .child(div().flex().items_center().gap(px(design::MD))
                    .child(half(Stop::Agent, tr!("Runs on"), agent_line))
                    .child(half(Stop::Model, tr!("Model"), model))).children(standing);
            let mut options = Vec::new();
            options.extend(reach_section);
            options.extend(rules);
            options.extend((sheet.more && sheet.skills.rows().next().is_some()).then(|| {
                let mut row = div().flex().flex_wrap().gap(px(design::XS));
                for (skill, selected) in sheet.skills.rows() {
                    let slug = skill.slug;
                    let chip = controls::chip(slug, slug, theme).on(Tone::Floating).selected(selected)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            if let Some(sheet) = this.assistants.sheet.as_mut() {
                                sheet.skills.toggle(slug);
                                cx.notify();
                            }
                        }));
                    row = row.child(probe::named(chip, move || format!("assistant-skill-{slug}")));
                }
                line(tr!("Skills"), row.flex_1().min_w_0().into_any_element())
            }));
            options.extend(advanced);
            body = body.gap(px(design::LG)).children(examples)
                .child(anatomy::section(anatomy::caption(&theme, tr!("Purpose")),
                    anatomy::rows(&theme, [line(tr!("Name"), name), line(tr!("What it's for"), role)])))
                .child(anatomy::section(anatomy::caption(&theme, tr!("Agent")), pair))
                .child(anatomy::section(workspace_caption, anatomy::rows(&theme, [computer, project_line])))
                .child(more).children(sheet.more.then(|| anatomy::rows(&theme, options))).children(changes);
            footer = Some(anatomy::foot([
                    div().flex_1().min_w_0().children(fault).when(removes_access, |foot| {
                        foot.child(probe::named(anatomy::sub(theme.warn).child(tr!("Running tasks will continue.")), || "assistant-sheet-running".to_string()))
                    }).into_any_element(),
                    save.into_any_element(),
                ]));
        }
        let card = if editing {
            self.bot_settings_frame(size)
        } else {
            let card = anatomy::sheet_frame(&theme).absolute().w(px(wide)).max_h(px(room))
                .p(px(anatomy::SHEET_PAD)).gap(px(controls::MD)).occlude();
            let inside = |left: f32| left.clamp(INSET, (width - wide - INSET).max(INSET));
            match (at_foot, anchored) {
                (Some((x, y)), _) => card.left(px(inside(x - ANCHOR_BACK))).bottom(px((height - y + design::LG + design::SM).max(INSET))),
                (None, Some((x, y))) => card.left(px(inside(x - wide + ANCHOR_BACK))).top(px(y + design::LG)),
                (None, None) => card.top(px(top)).left(px(((width - wide) / 2.0).max(0.0))),
            }
        }
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.assistant_sheet_put_list_away(window, cx);
        }))
        .child(head)
        .child(probe::named(body, || "assistant-sheet-body".to_string()))
        .children(footer);
        let card = probe::named(card, || "assistant-sheet".to_string());
        let card = if editing { card.into_any_element() } else { controls::mount(card, "assistant-sheet") };
        Some(
            div()
                .id("assistant-sheet-layer")
                // Where the keyboard is, a mode's keys are never heard (`keymap::modes::TEXT_PLACES`).
                .key_context(modes::ASSISTANT_SHEET)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .when(editing, |layer| layer.bg(sheet_scrim()))
                .track_focus(&sheet.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.assistant_sheet_key(event, window, cx)))
                // A click away is Cancel: what was typed is not kept. A list that is open is put away first, and the sheet is left by the next click: a press that means the list must not lose a name that
                // was typed. `prevent_default`, as `tasks/click_away_tests.rs` says: the layer tracks a focus handle, and GPUI gives the focus to such an element after its listeners ran, so the keyboard
                // that `leave_assistant_sheet` puts back would go into the handle of the card that is gone.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.prevent_default();
                        if !this.assistant_sheet_put_list_away(window, cx) {
                            this.leave_assistant_sheet(window, cx);
                        }
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }

    /// A press on the line of a choice opens the list under it, or puts it away. A list of models opens with nothing typed, on the row that is lit, and the keyboard in the field at its head.
    fn assistant_sheet_open_list(&mut self, stop: Stop, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistants.sheet.as_ref().is_some_and(|s| s.pending.is_some() && s.open.is_none()) {
            self.commit_bot_edit(window, cx);
            if self.assistants.sheet.as_ref().is_some_and(|s| s.fault.is_some()) { return }
        }
        let opening = self.assistants.sheet.as_ref().is_some_and(|sheet| sheet.open != Some(stop));
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            sheet.cancel_list();
            if opening {
                sheet.flip_list(stop);
                sheet.reveal(stop);
            }
            if opening && stop == Stop::Projects {
                sheet.folder_request.invalidate();
                sheet.other_folder = sheet.fields.reach == Reach::Project && sheet.folders.is_empty();
                sheet.at = sheet.fields.folders.first().and_then(|chosen| sheet.folders.iter().position(|folder| folder == chosen)).unwrap_or(0);
                let offset = usize::from(sheet.fields.reach == Reach::Personal);
                let first = if sheet.fields.folders.is_empty() { 0 } else { sheet.at + offset };
                sheet.folder_scroll.scroll_to_item(first);
            }
        }
        if opening && matches!(stop, Stop::Model | Stop::WorksModel) {
            if let Some(sheet) = self.assistants.sheet.as_mut() {
                // Said before the field is made empty, so that its change is no change of the words: the keys stay where they are put below.
                sheet.query.clear();
                let search = sheet.search.clone();
                search.update(cx, |field, cx| field.clear(window, cx));
            }
            if let Some(offer) = self.assistant_model_offer(stop)
                && let Some(sheet) = self.assistants.sheet.as_mut()
            {
                let at = offer.lit_at();
                sheet.pick = at.and_then(|index| offer.pick(index));
                sheet.scroll.scroll_to_item(offer.child_of(at.unwrap_or(0)));
            }
        }
        self.assistant_sheet_go(stop, window, cx);
    }

    /// What the list under the model line `stop` offers now: what the window knows of the models of that part's agent (nothing is started to know more), narrowed by what is typed.
    fn assistant_model_offer(&self, stop: Stop) -> Option<models::Offer> {
        let sheet = self.assistants.sheet.as_ref()?;
        let (key, set) = sheet.model_part(stop)?;
        let name = sheet.agents.iter().find(|offered| offered.key == key).map_or_else(|| agent_name(key), |offered| offered.name.clone());
        let listed = if key.is_empty() { Vec::new() } else { crate::small_jobs::listed(key) };
        let ago = if key.is_empty() { None } else { crate::small_jobs::kept_ago(key, std::time::SystemTime::now()) };
        let query = if sheet.open == Some(stop) { sheet.query.as_str() } else { "" };
        Some(models::offer(&models::Source { name: &name, listed: &listed, ago }, set, query).available(key))
    }

    /// The keys of an open list of models: the arrows move along its rows and Return takes the row they are on, or puts the list away where it has none.
    fn assistant_models_key(&mut self, stop: Stop, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offer) = self.assistant_model_offer(stop) else { return };
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        let last = offer.rows.len().saturating_sub(1);
        let at = offer.position_of(sheet.pick.as_deref());
        match key {
            "down" | "up" => {
                let next = match (at, key) {
                    (Some(row), "down") => (row + 1).min(last),
                    (Some(row), _) => row.saturating_sub(1),
                    (None, "down") => 0,
                    (None, _) => last,
                };
                sheet.pick = offer.pick(next);
                sheet.scroll.scroll_to_item(offer.child_of(next));
                cx.notify();
            }
            _ => match at.and_then(|index| offer.rows.get(index)) {
                Some(row) => {
                    let value = row.entry.value().to_string();
                    self.assistant_sheet_pick_model(stop, &value, window, cx);
                }
                None => {
                    sheet.open = None;
                    self.assistant_sheet_go(stop, window, cx);
                }
            },
        }
    }

    /// A model was picked for the line `stop`: it is what is written, the list goes away and the keys stay on the line.
    fn assistant_sheet_pick_model(&mut self, stop: Stop, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.assistant_model_offer(stop).is_some_and(|offer| offer.contains(value)) {
            cx.notify();
            return;
        }
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            let Some((agent, _)) = sheet.model_part(stop) else { return };
            if sheet.open != Some(stop) || !models::offered(agent, value) {
                cx.notify();
                return;
            }
            sheet.set_model(stop, value);
            sheet.open = None;
        }
        self.assistant_sheet_go(stop, window, cx);
        self.commit_bot_edit(window, cx);
    }

    fn assistant_sheet_pick_agent(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            sheet.choose_agent(key);
            sheet.open = None;
        }
        self.assistant_sheet_go(Stop::Agent, window, cx);
        self.commit_bot_edit(window, cx);
    }

    fn assistant_sheet_pick_works(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            sheet.choose_works(key);
        }
        self.assistant_sheet_go(Stop::WorksAgent, window, cx);
        self.commit_bot_edit(window, cx);
    }

    fn assistant_sheet_pick_reach(&mut self, reach: Reach, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            sheet.cancel_list();
            sheet.set_reach(reach);
        }
        self.assistant_sheet_go(Stop::Reach, window, cx);
    }

    fn assistant_sheet_pick_folder(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            sheet.toggle_folder(at);
        }
        self.assistant_sheet_go(Stop::Projects, window, cx);
        self.commit_bot_edit(window, cx);
    }

    /// The words of the line of a Project's own assistant, which is told and not chosen: the name of the Project that it holds and where that stands. It is the Project that the assistant holds, and not
    /// the first that the window lists: with two Projects listed, the line of the second one's assistant used to name the first.
    pub(super) fn assistant_own_project_words(&self, home: Option<&std::path::Path>) -> Option<(String, String)> {
        let folder = self.assistants.sheet.as_ref()?.fields.folders.first()?;
        Some((self.config.project_label(folder), super::assistant_allow::place_of(folder, home, super::assistant_allow::PLACE_MOST_IN_FIELD)))
    }

    /// `No Project`: it works in a folder of its own, and no Project of the person's is allowed to it.
    fn assistant_sheet_pick_no_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            sheet.choose_no_project();
        }
        self.assistant_sheet_go(Stop::Projects, window, cx);
        self.commit_bot_edit(window, cx);
    }

    /// Match the system picker to the scope chosen in the sheet. Only a confirmed choice changes grants.
    fn assistant_sheet_choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        let owner = sheet.name.entity_id();
        // Only the active picker may launch a dialog, even if a deferred row fires twice.
        if sheet.open != Some(Stop::Projects) {
            return;
        }
        let multiple = !sheet.one_project();
        let request = sheet.folder_request.begin(owner);
        // Browsing to the dialog is not a grant. Cancel and invalid answers keep the previous choice.
        sheet.cancel_list();
        self.assistant_sheet_go(Stop::Projects, window, cx);
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple, prompt: Some(tr!("Choose").into()) });
        cx.spawn_in(window, async move |this, cx| {
            let result = asked.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.assistants.sheet.as_ref().is_none_or(|sheet| !sheet.folder_request.accepts(sheet.name.entity_id(), request)) {
                    return;
                }
                match result {
                    Ok(Ok(answer)) => match answer.as_deref() {
                        Some([folder]) => this.assistant_sheet_take_folder(owner, folder.clone(), window, cx),
                        None | Some([]) => this.assistant_sheet_go(Stop::Projects, window, cx),
                        Some(paths) if multiple => this.assistant_sheet_take_folders(owner, paths, window, cx),
                        _ => this.assistant_folder_error(window, cx),
                    },
                    _ => this.assistant_folder_error(window, cx),
                }
            });
        })
        .detach();
    }

    fn assistant_folder_error(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            sheet.open = None;
            sheet.refused = Some(Stop::Projects);
            sheet.fault = Some(tr!("Choose an available local folder").to_string());
        }
        self.assistant_sheet_go(Stop::Projects, window, cx);
    }

    /// The folder that the dialog gave: a Project of the sheet from now on, and chosen. The one place that the answer of the dialog goes to, and where the tests of the window come.
    pub(super) fn assistant_sheet_take_folder(&mut self, owner: gpui_kit::EntityId, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.assistant_sheet_take_folders(owner, &[folder], window, cx);
    }

    fn assistant_sheet_take_folders(&mut self, owner: gpui_kit::EntityId, folders: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        // The native picker can return after another assistant has opened its own form.
        if sheet.name.entity_id() != owner || !sheet.host.is_empty() {
            return;
        }
        // Validate the complete selection before mutating the draft, even if a folder vanished.
        let choices = folders.iter().map(|path| draft::local_folder(path).filter(|p| !Self::private_assistant_folder(p)))
            .collect::<Option<Vec<_>>>();
        let Some(choices) = choices.filter(|v| !v.is_empty() && (v.len() == 1 || !sheet.one_project())) else {
            self.assistant_folder_error(window, cx);
            return;
        };
        sheet.open = None;
        sheet.fault = None;
        sheet.refused = None;
        for folder in choices {
            sheet.take_folder(folder);
        }
        self.assistant_sheet_go(Stop::Projects, window, cx);
        self.commit_bot_edit(window, cx);
    }

    /// A press that is none of the open list's own puts the list away and leaves everything else as it was, and the keys go back to the line it hung from. False where no list was open: the press
    /// is then one that means the sheet itself.
    fn assistant_sheet_put_list_away(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(sheet) = self.assistants.sheet.as_mut() else { return false };
        if !sheet.cancel_list() {
            return false;
        }
        let stop = sheet.stop;
        self.assistant_sheet_go(stop, window, cx);
        true
    }

    /// The line that says whether another agent, or another model, does its work: it shows the two lines of that work, or puts them away with what was set in them.
    fn assistant_sheet_executor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.assistant_sheet_go(Stop::Executor, window, cx);
        if let Some(sheet) = self.assistants.sheet.as_mut() {
            let on = !sheet.shows_executor();
            sheet.set_executor(on);
            if on {
                sheet.reveal(Stop::WorksAgent);
            }
        }
        self.commit_bot_edit(window, cx);
    }

    /// Settings opens in a separate window. Keep the draft and its original revision.
    fn assistant_sheet_repair(&mut self, next: Next, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The visible warning can belong to an arrow preview. Restore the committed
        // agent before routing a repair, so its settings never open for a preview.
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        sheet.cancel_list();
        if sheet.fields.agent != key {
            self.assistant_sheet_go(Stop::Agent, window, cx);
            return;
        }
        match next {
            Next::PickAgent => self.assistant_sheet_open_list(Stop::Agent, window, cx),
            Next::PickModel => self.assistant_sheet_open_list(Stop::Model, window, cx),
            _ => {
                self.assistant_sheet_go(Stop::Agent, window, cx);
                if let Some(vendor) = vendors::by_key(key) {
                    cx.emit(WorkspaceEvent::AgentSettings(vendor));
                }
            }
        }
    }
}

#[cfg(test)]
mod instruction_tests {
    #[test]
    fn pasted_steps_stay_separate_in_the_saved_paragraph() {
        let pasted = "one\r\n\r\ntwo\nthree\tfour\u{2028}five";
        assert_eq!(super::instruction_text(pasted), "one two three four five");
        assert_eq!(super::instruction_text("a  b"), "a  b");
    }
}

#[cfg(test)]
mod specialization_tests;

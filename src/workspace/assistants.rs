//! The window's side of the assistants a person keeps (`crate::assistants`): what it holds of them, the lines that the sidebar and the list of the palette say, and what a press on one does.
//!
//! WHAT IT HOLDS is a reading of the file and the lines made from it, kept for up to a second while the file is unchanged: a draw asks at every frame and a frame is no reason to read the disk, to look at an agent or to start
//! one. The file is looked at from the outside (`Store::stamp`) and read again only when another window wrote it or this one did. How each Thread is doing is read from the panes, which are
//! already there, at every frame: nothing is polled and nothing is started for a person who is only looking at the list. Each time the file is read again the window counts it (`Here::rereads`), and what
//! stands on the allowances (the lines under the results of helpers) follows that count after the frame (`delegate_follow_people`): the file gives no event of its own, so a write of another window or of the
//! command line is found out by the next frame that asks for the look, and by none where no frame does (the list is not drawn).
//!
//! WHAT A PRESS DOES (`talk_to_assistant`) is what `crate::assistants::opening` plans: the Thread that the assistant has in a Project comes to the front where one holds it, goes back to its
//! conversation where it was closed (the agent's own way of resuming one, also after the window was closed and opened again), or begins a new one the first time, with the agent that it talks with and
//! no other. Where the agent cannot be used it says what is the matter, and the sheet or the agent's page is the one thing to do about it. A press on the assistant whose Thread is in front goes back
//! to the place before it, so one press asks and the same press returns.
//!
//! THE TIE to the conversation is made once the agent has said its name for it (`assistant_thread_told`, which hears each change of a Thread and looks only at the panes that were begun for an
//! assistant): a Thread begun for an assistant is a pane like any other until then.

use super::*;
use crate::agents_health::{self, Found};
use crate::assistants::agent::{Facts, Next, Part, Why};
use crate::assistants::binding::Identity;
use crate::assistants::boundary::Cleared;
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use crate::assistants::lines::{self, Away, Line, Pulse};
use crate::assistants::opening::{self, Opening};
use crate::assistants::permit::{Refused, SideThread};
use crate::assistants::record::{Assistant, Seat};
use crate::assistants::remote::{self, RemotePlan, RemoteFault};
use crate::assistants::sheet::Reach;
use crate::assistants::snapshot::Snapshot;
use crate::assistants::store::Store;
use crate::catalogue::{self, Kind as EntryKind, State as AgentStanding};
use crate::open_door::Said;
use crate::vendors;
use std::cell::{Cell, RefCell};
use std::time::SystemTime;

/// How long a look at the file and at the agents is kept. The strip asks at every frame.
const LOOK: Duration = Duration::from_secs(1);

#[derive(Clone)]
enum ResumeSession {
    Known(String),
    Unwritten,
}

#[derive(Clone)]
struct Parent {
    id: BindingId,
    picked: Option<SideThread>,
}

/// A Thread that was begun for an assistant and whose agent has not said its conversation yet.
#[derive(Clone)]
pub(super) struct Pending {
    resume: Option<ResumeSession>,
    parent: Option<Parent>,
    retry: Option<String>,
    pane: PaneId,
    id: AssistantId,
    cleared: Cleared,
    who: Identity,
}

// A resume target can precede Hello. Its id cannot borrow the provider of an empty log.
fn reported_session(expected: &str, reported: Option<&str>) -> bool {
    !expected.is_empty() && expected.trim() == expected && reported == Some(expected)
}

fn launch_matches(expected: &str, provider: Option<&str>, session: Option<&str>) -> bool {
    match provider {
        Some(agent) => agent == expected,
        None => session.is_none(),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Attachment {
    WaitForFolder,
    Conflict,
    Save,
}

fn attachment(project_matches: bool, already_owned: bool) -> Attachment {
    if already_owned {
        Attachment::Conflict
    } else if project_matches {
        Attachment::Save
    } else {
        Attachment::WaitForFolder
    }
}

// A second view of a live conversation is ambiguous even inside the same window.
#[derive(Default)]
struct Holders<T> {
    found: Option<T>,
    other_agent: bool,
}

impl<T> Holders<T> {
    fn observe(&mut self, pane: T, matches: bool) -> Result<(), ()> {
        if !matches {
            self.other_agent = true;
        } else if self.found.replace(pane).is_some() {
            return Err(());
        }
        Ok(())
    }

    fn finish(self) -> Result<Option<T>, ()> {
        if self.found.is_none() && self.other_agent { Err(()) } else { Ok(self.found) }
    }
}

#[cfg(test)]
mod session_tests {
    use super::{Attachment, Holders, attachment, launch_matches, reported_session};

    #[test]
    fn a_failed_switch_cannot_claim_a_conversation_by_id_alone() {
        assert!(launch_matches("claude", None, None));
        assert!(!launch_matches("claude", None, Some("same")));
        assert!(!launch_matches("claude", Some("codex"), Some("same")));
        assert!(launch_matches("claude", Some("claude"), Some("same")));
        assert!(!launch_matches("codex", Some("claude"), Some("same")));
    }

    #[test]
    fn returning_to_the_project_recovers_only_the_original_launch() {
        assert_eq!(attachment(false, false), Attachment::WaitForFolder);
        assert_eq!(attachment(true, false), Attachment::Save);
        assert_eq!(attachment(true, true), Attachment::Conflict);
        assert_eq!(attachment(false, true), Attachment::Conflict);
    }

    #[test]
    fn only_a_single_matching_provider_can_restore_a_thread() {
        let mut panes = Holders::default();
        panes.observe(1, false).unwrap();
        assert_eq!(panes.finish(), Err(()));
        for other in [false, true] {
            let mut panes = Holders::default();
            panes.observe(1, other).unwrap();
            panes.observe(2, !other).unwrap();
            assert_eq!(panes.finish(), Ok(Some(if other { 1 } else { 2 })));
        }
        let mut panes = Holders::default();
        panes.observe(1, true).unwrap();
        assert!(panes.observe(2, true).is_err());
    }

    #[test]
    fn a_resume_target_needs_its_own_report() {
        assert!(!reported_session("next", None));
        assert!(!reported_session("next", Some("previous")));
        assert!(!reported_session(" ", Some(" ")));
        assert!(reported_session("next", Some("next")));
    }
}

impl Pending {
    fn seat(&self, one: &Assistant) -> Option<Seat> {
        if let Some(parent) = &self.parent {
            if let Some(choice) = &parent.picked { return Some(choice.seat().clone()) }
            if self.resume.is_some() {
                return one.bindings.iter().find(|tie| tie.id == parent.id).and_then(|tie| one.thread_seat(tie));
            }
        }
        Some(one.talks.clone())
    }

    /// The empty pane belongs to the launch. Once it reports a conversation its provider has to agree too.
    fn accepts(&self, terminal: &crate::terminal::Terminal) -> bool {
        launch_matches(&self.who.agent, Workspace::assistant_provider(terminal), terminal.session())
    }

    /// Whether the tie that the Thread waits for could still be made, as `Store::bind` asks it: the assistant is in use, talks with the agent that the Thread was begun with and is allowed in its
    /// Project. A Thread that was begun before the assistant was changed to another agent, or before a Project was taken back from it, is a Thread like any other: it is not said to be the
    /// assistant's, and a press on the assistant does not go to it.
    fn still_holds(&self, one: &Assistant) -> bool {
        self.who.host.is_empty() && self.who.account.is_empty() && one.host == self.who.host
            && one.is_active() && self.parent.as_ref().and_then(|p| p.picked.as_ref()).map_or_else(
                || one.talks.agent == self.who.agent || self.parent.as_ref().is_some_and(|parent| {
                    one.bindings.iter().any(|b| b.id == parent.id && b.is_active() && b.who == self.who
                        && b.project == self.cleared.project && one.thread_seat(b).is_some())
                }),
                |choice| choice.seat().agent == self.who.agent && choice.current(one, &self.cleared))
            && one.allowed.iter().any(|allowed| allowed.project == self.cleared.project)
    }
}

/// Whose work the Thread of a pane is, as the decisions are held to it (`assistant_memory::context::Use`): the assistant, and the Project, the Computer, the agent and the account that its tie, or the
/// Thread that waits for one, is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Of {
    pub(super) assistant: AssistantId,
    pub(super) project: ProjectId,
    pub(super) host: String,
    pub(super) agent: String,
    pub(super) account: String,
    /// The tie of its conversation: none while the agent has not said which conversation it is.
    pub(super) binding: Option<BindingId>,
}

/// What a press on an assistant comes to (`assistant_act`).
pub(super) enum Act {
    /// The Thread in front is the assistant's: the press goes back to the place before it.
    Back,
    /// The pane that holds its conversation comes to the front.
    Front(PaneId),
    /// The agent goes back to the conversation that the assistant's tie names, in the Project's folder. Where the agent is one that the person wrote as an entry of their own, `line` is the way back
    /// that the entry makes (`catalogue::Entry::resume_line`) and the only one that is run; none is the agent's own way (`Product::resume_pane`).
    Resume { id: AssistantId, binding: BindingId, name: String, model: Option<String>, past: crate::sessions::Past, line: Option<String> },
    /// A new conversation begins with the agent that it talks with (and its model where it has one), in the Project's folder.
    Begin { name: String, id: AssistantId, entry: catalogue::Entry, line: String, cleared: Cleared, talks: Seat },
    /// It was put away: it is brought back, and nothing opens.
    Restore { id: AssistantId, revision: u64 },
    /// It is allowed in no Project: the card asks which one, or whether it works in a folder of its own, and the Thread opens once that is allowed.
    Allow(AssistantId),
    /// Its agent cannot be used: what is the matter, and the one thing to do about it.
    Repair { words: String, id: AssistantId, next: Next, key: String },
    /// Nothing opens: the words say why.
    Refuse(String),
}

/// What a look at the assistants came to: the reading of the file, the lines of the sidebar made from it and the assistants that were put away.
#[derive(Clone)]
pub(super) struct Look {
    pub(super) snapshot: Rc<Snapshot>,
    pub(super) lines: Rc<Vec<Line>>,
    pub(super) away: Rc<Vec<Away>>,
}

/// When the last look was made and what the file looked like then.
#[derive(Default)]
struct Seen {
    at: Option<Instant>,
    stamp: Option<(SystemTime, u64)>,
    look: Option<Look>,
}

// A held pane already owns its composer. Only this exact request may
// release the terminal, even after a provider change or a delayed retry.
#[derive(Clone)]
struct SkillLaunch {
    picked: Option<SideThread>,
    id: AssistantId,
    seat: Seat,
    cleared: Cleared,
    resume: Option<BindingId>,
    policy: Result<super::assistant_toolbox::access::Policy, ()>,
}

impl SkillLaunch {
    fn matches(&self, one: &Assistant) -> bool {
        if let Some(choice) = &self.picked {
            return choice.current(one, &self.cleared) && choice.seat() == &self.seat;
        }
        if let Some(key) = &self.resume {
            return one.bindings.iter().find(|tie| &tie.id == key).and_then(|tie| one.thread_seat(tie)).as_ref() == Some(&self.seat);
        }
        one.talks == self.seat
    }
}

/// What the window keeps of its assistants.
pub(super) struct Here {
    /// Where they are kept: a test says another place.
    pub(super) store: Store,
    seen: RefCell<Seen>,
    /// How many times the file was read again after a look that was out of date: another window, the command line or this window wrote it. What stands on the allowances compares it with the count that it last
    /// acted on (`Workspace::delegate_follow_people`), so that it needs no read of its own, no timer and no event that the file does not give.
    rereads: Cell<u64>,
    /// The sheet that makes or changes one, while it is open (`assistant_sheet.rs`).
    pub(super) sheet: Option<super::assistant_sheet::Sheet>,
    pub(super) persona: Option<super::assistant_persona::Persona>,
    pub(super) previous_persona: Option<super::assistant_persona::Previous>,
    /// The card that asks which Project an assistant that has none may work in, while it is open (`assistant_allow.rs`).
    pub(super) allow: Option<super::assistant_allow::Card>,
    /// Where the press on a line of the sidebar was, for as long as what it asked is being decided: a card that the press opens stands over it.
    pub(super) asked_at: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    /// The card of what would be handed to an assistant, while it is open (`handover_card.rs`).
    pub(super) handing: Option<super::handover_card::Card>,
    /// The card of what an assistant keeps in mind and what it did in the background, while it is open (`assistant_notes.rs`).
    pub(super) notes: super::assistant_notes::Notes,
    /// The Threads that were begun for an assistant and are not tied yet.
    pending: Vec<Pending>,
    // Paired only with this workspace's StartOnComputer events during GPUI dispatch.
    remote_starts: std::collections::VecDeque<(String, Rc<RemotePlan>)>,
    pub(super) remote_panes: HashMap<PaneId, (gpui_kit::EntityId, RemotePlan)>,
    pub(super) remote_files_watch: Option<Subscription>,
    preparing: HashMap<PaneId, Rc<SkillLaunch>>,
    /// Whose work the Thread is that is being started for an assistant, for as long as it is being started: the Thread reads its saved words as it is made, which is before the tie that says whose it
    /// is, so the pane is told as it is made (`Terminal::draft_scope`).
    pub(super) scope_next: Option<String>,
    /// The stops of the Tab key that the rows of the sidebar have, by the id of the assistant (and `more` for the last row): a row keeps its handle from one frame to the next, so the keyboard stays on it.
    pub(super) branches: super::assistant_strip::Branches,
    stops: RefCell<HashMap<String, FocusHandle>>,
    /// Whoever keeps what was written down for the work, which a hand-off asks for what applies to it (`handoff::recall`). The window keeps nothing of its own: a build whose keeper says nothing hands off as it always did.
    pub(super) keeper: std::sync::Arc<dyn crate::handoff::recall::Keeper>,
    /// The hand-offs that were made and whose agent may not have read them yet, by the pane that the switch made (`handoff_waiting.rs`).
    pub(super) waiting: Vec<(PaneId, crate::handoff::waiting::Waiting)>,
    /// The decisions as this window last read them, for what an assistant's Thread is told with its first words (`assistant_told.rs`).
    pub(super) told: RefCell<super::assistant_told::Seen>,
    /// How the page of each assistant was left, so that it comes back as it was (`assistant_space.rs`).
    pub(super) views: RefCell<super::assistant_space::Views>,
    /// What was read for the pages that are drawn, good for a second.
    pub(super) pages: RefCell<super::assistant_space::Pages>,
    /// The panes whose page was asked for by a press on the row of the assistant before their Thread was up: the page is what they show first, whatever way the person left it before.
    pub(super) asked: RefCell<HashSet<PaneId>>,
}

impl Here {
    pub(super) fn new() -> Here {
        Here {
            store: Store::here(),
            seen: RefCell::default(),
            rereads: Cell::new(0),
            sheet: None,
            persona: None,
            previous_persona: None,
            allow: None,
            asked_at: None,
            handing: None,
            notes: super::assistant_notes::Notes::new(),
            pending: Vec::new(),
            remote_starts: Default::default(),
            remote_panes: HashMap::new(),
            remote_files_watch: None,
            preparing: HashMap::new(),
            scope_next: None,
            branches: Default::default(),
            stops: RefCell::default(),
            keeper: std::sync::Arc::new(crate::handoff::recall::Silent),
            waiting: Vec::new(),
            told: RefCell::default(),
            views: RefCell::new(super::assistant_space::Views::here()),
            pages: RefCell::default(),
            asked: RefCell::default(),
        }
    }

    /// The stop of the Tab key of the row `key`: made once and kept.
    pub(super) fn stop_of(&self, key: &str, cx: &mut Context<Workspace>) -> FocusHandle {
        self.stops.borrow_mut().entry(key.to_string()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    /// The next look reads the file again: this window changed it.
    pub(super) fn forget(&self) {
        *self.seen.borrow_mut() = Seen::default();
        self.pages.borrow_mut().clear();
    }

    /// The next look reads the decisions again: this window changed them.
    pub(super) fn forget_decisions(&self) {
        *self.told.borrow_mut() = super::assistant_told::Seen::default();
        self.pages.borrow_mut().clear();
    }

    /// How many times the file was read again so far (`rereads`).
    pub(super) fn rereads(&self) -> u64 {
        self.rereads.get()
    }

    /// Model a disk on which a write from another window left the same timestamp and length. A press must still check the actual permissions.
    #[cfg(test)]
    pub(super) fn same_stamp(&self) {
        self.seen.borrow_mut().stamp = self.store.stamp();
    }
}

/// Whose an assistant is, as a row says it where two share a name and as the list says it under the name: the Project's folder, or that it is the person's own.
pub(super) fn whose_words(reach: Reach, place: &str) -> String {
    match reach {
        Reach::Project => place.to_string(),
        Reach::Personal => tr!("Personal").to_string(),
    }
}

/// How the dot of a line is drawn for how the Thread stands: the look that the rail has for the same word.
pub(super) fn look_of(pulse: Pulse) -> rail::Look {
    match pulse {
        Pulse::Quiet => rail::Look::Idle,
        Pulse::Working => rail::Look::Working,
        Pulse::Waiting => rail::Look::Waiting,
        Pulse::Done => rail::Look::Done,
        Pulse::Failed => rail::Look::Error,
    }
}

/// What stops an agent, in the window's words (the data layer's own are plain English, for a log and a test).
pub(super) fn why_words(why: &Why, agent: &str) -> String {
    match why {
        Why::UnknownAgent { .. } => tr_f!("This build has no agent called {agent}", agent = agent),
        Why::SwitchedOff => tr_f!("{agent} is switched off", agent = agent),
        Why::NotInstalled => tr_f!("{agent} is not installed", agent = agent),
        Why::SignedOut => tr_f!("{agent} is signed out", agent = agent),
        Why::Faulty { why, .. } => tr_f!("{agent} does not start: {why}", agent = agent, why = why),
        Why::Cannot(_) => tr_f!("{agent} cannot go back to a Thread", agent = agent),
        Why::ModelNotOffered { model } => tr_f!("{agent} does not offer the model {model}", agent = agent, model = model),
    }
}

/// What a refusal of a use says, in the words of the window, for the assistant `name` whose agent is called `agent`.
pub(super) fn refused_words(refused: &Refused, name: &str, agent: &str) -> String {
    match refused {
        Refused::Assistant(crate::assistants::Fault::Unknown(_)) => tr!("That assistant is not there any more").to_string(),
        Refused::Assistant(_) => tr!("Assistant unavailable. Try again.").to_string(),
        Refused::Place(_) => tr_f!("{name} is not allowed to work in this folder", name = name),
        Refused::OtherAgent { .. } => tr_f!("{name} talks with another agent now: look at it again", name = name),
        Refused::Agent(blocked) => format!("{name}: {}", why_words(&blocked.why, agent)),
        Refused::Binding(_) => tr_f!("{name} cannot go back to that Thread here", name = name),
    }
}

/// The one thing to do about it, as a button says it.
pub(super) fn next_words(next: Next) -> &'static str {
    match next {
        Next::PickAgent => tr!("Choose an agent"),
        Next::TurnOn => tr!("Switch it on"),
        Next::Install => tr!("Install it"),
        Next::SignIn => tr!("Sign in"),
        Next::Repair => tr!("Repair it"),
        Next::PickModel => tr!("Choose a model"),
    }
}

/// How loud a pulse is: what asks first, then what failed, then what finished, then what carries on.
fn loud(pulse: Pulse) -> u8 {
    match pulse {
        Pulse::Waiting => 0,
        Pulse::Failed => 1,
        Pulse::Done => 2,
        Pulse::Working => 3,
        Pulse::Quiet => 4,
    }
}

/// How the Thread in a pane stands, read from what the pane already holds.
pub(super) fn pulse_of(pane: &Pane, terminal: &Terminal) -> Pulse {
    let chat = terminal.chat();
    let ended = chat.is_some_and(|chat| chat.over);
    if !ended && (terminal.ask.is_some() || chat.is_some_and(|chat| chat.asked().is_some())) {
        return Pulse::Waiting;
    }
    if !ended && chat.is_some_and(|chat| chat.working.is_some() && !chat.login) {
        return Pulse::Working;
    }
    match terminal.status.as_ref().map(|status| status.state) {
        Some(AgentState::Waiting) if !ended => Pulse::Waiting,
        Some(AgentState::Working) if !ended => Pulse::Working,
        Some(AgentState::Error) if pane.attention => Pulse::Failed,
        Some(AgentState::Done) if pane.attention => Pulse::Done,
        _ => Pulse::Quiet,
    }
}

const RESTORE_NAME: &str = "assistant-restore-name";

impl Workspace {
    /// Tab labels use only the snapshot already loaded for the assistants list.
    pub(super) fn assistant_tab_name(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<String> {
        if self.machine.is_some() || self.assistant_waits_for_tie(pane) {
            return None;
        }
        let seen = self.assistants.seen.try_borrow().ok()?;
        let snapshot = &seen.look.as_ref()?.snapshot;
        let owner = self.tie_of_pane(pane, snapshot, cx)?;
        Some(snapshot.get(&owner.assistant)?.name.clone())
    }

    /// The assistants that are in use, the lines that say them and the ones that were put away, as of a look that is at most a second old. The file is read again when it is not as it was (another
    /// window wrote it) and the agents are looked at again each time, which costs nothing: what the window already holds is read, and no program is run.
    pub(super) fn assistants_seen(&self) -> Look {
        let here = &self.assistants;
        let stamp = here.store.stamp();
        let kept = {
            let seen = here.seen.borrow();
            match (&seen.look, seen.at) {
                (Some(look), Some(at)) if seen.stamp == stamp && at.elapsed() < LOOK => return look.clone(),
                (Some(look), Some(_)) if seen.stamp == stamp
                    && crate::assistants::opening::readable(&look.snapshot) => Some(look.snapshot.clone()),
                _ => None,
            }
        };
        let snapshot = kept.unwrap_or_else(|| {
            // The file is read again because it was written (by another window, by the command line or by this window), or because this is the first look: what stands on the allowances follows the count (`rereads`).
            here.rereads.set(here.rereads.get() + 1);
            Rc::new(here.store.read())
        });
        let healths = self.assistant_healths(&snapshot);
        let lines = lines::lines(&snapshot, |one| {
            let facts = if one.host.is_empty() { Self::assistant_facts(&healths, one) } else { Facts::default() };
            one.standing(Part::Talks, &facts)
        }, |_| Pulse::Quiet);
        let look = Look { away: Rc::new(lines::away(&snapshot)), lines: Rc::new(lines), snapshot };
        *here.seen.borrow_mut() = Seen { at: Some(Instant::now()), stamp, look: Some(look.clone()) };
        look
    }

    /// What the window knows of each agent that an assistant in use talks with: how it stands (`standing_in_window`, which reads what the window already holds and touches no disk) and
    /// whether the person switched it off in the menu of the plus.
    pub(super) fn assistant_healths(&self, snapshot: &Snapshot) -> HashMap<String, (agents_health::Health, bool)> {
        let mut made = HashMap::new();
        for one in snapshot.active() {
            let key = one.seat_for(Part::Talks).agent.clone();
            if made.contains_key(&key) {
                continue;
            }
            if let Some(known) = self.assistant_health_of(&key) {
                made.insert(key, known);
            }
        }
        made
    }

    /// The facts of one agent by the key of its card, and whether it is switched off. None for a key that no card has, and for an agent that the catalogue does not list.
    pub(super) fn assistant_health_of(&self, key: &str) -> Option<(agents_health::Health, bool)> {
        let vendor = vendors::by_key(key).filter(|id| id.spec().key == key)?;
        let merged = catalogue::merged(&self.config);
        let entry = merged.entries.iter().find(|entry| entry.kind == EntryKind::Acp && vendors::by_name(&entry.name) == Some(vendor))?;
        let state = self.standing_in_window(entry);
        let found = Found {
            here: state.can_start(),
            signed_in: match &state {
                AgentStanding::Ready => Some(true),
                AgentStanding::NeedsSignIn => Some(false),
                _ => None,
            },
            broken: match &state {
                AgentStanding::Failed(why) => Some(why.clone()),
                _ => None,
            },
            ..Found::default()
        };
        Some((agents_health::judge(vendor.spec(), &found, cfg!(windows)), self.config.agent_menu.is_hidden(&entry.id)))
    }

    /// The facts that stand for the agent that `one` talks with.
    pub(super) fn assistant_facts<'a>(healths: &'a HashMap<String, (agents_health::Health, bool)>, one: &Assistant) -> Facts<'a> {
        match healths.get(&one.seat_for(Part::Talks).agent) {
            Some((health, off)) => Facts { health: Some(health), switched_off: *off, ..Facts::default() },
            None => Facts::default(),
        }
    }

    /// `then` with the facts that stand for the agent with this key, read now.
    pub(super) fn with_agent_facts<R>(&self, key: &str, then: impl FnOnce(&Facts) -> R) -> R {
        let health = self.assistant_health_of(key);
        match &health {
            Some((health, off)) => then(&Facts { health: Some(health), switched_off: *off, ..Facts::default() }),
            None => then(&Facts::default()),
        }
    }

    /// How each assistant's Thread is doing, from the panes that hold one: the pane whose agent said the conversation that a binding names, or that was begun for the assistant and has not
    /// said it yet. Where an assistant has several, what asks is what is said.
    pub(super) fn assistant_pulses(&self, snapshot: &Snapshot, cx: &gpui_kit::App) -> HashMap<AssistantId, Pulse> {
        let mut by_conversation: HashMap<&str, Option<(&AssistantId, &str)>> = HashMap::new();
        for one in snapshot.active() {
            for binding in one.bindings.iter().filter(|binding| binding.is_active()) {
                if let Some(conversation) = binding.conversation.as_deref() {
                    by_conversation.entry(conversation).and_modify(|owner| *owner = None).or_insert(Some((&one.id, &binding.who.agent)));
                }
            }
        }
        let mut said: HashMap<AssistantId, Pulse> = HashMap::new();
        for (pane_id, pane) in &self.panes {
            let terminal = pane.terminal.read(cx);
            if terminal.session().is_some() && self.assistant_waits_for_tie(*pane_id) {
                continue;
            }
            let whose = terminal
                .session()
                .and_then(|session| by_conversation.get(session).copied().flatten())
                .and_then(|(id, agent)| Self::assistant_agent_matches(terminal, agent).then_some(id))
                .or_else(|| {
                    let waiting = self.assistants.pending.iter().find(|waiting| waiting.pane == *pane_id)?;
                    snapshot.get(&waiting.id).filter(|one| waiting.still_holds(one) && waiting.accepts(terminal)).map(|_| &waiting.id)
                });
            let Some(whose) = whose else { continue };
            let pulse = pulse_of(pane, terminal);
            let slot = said.entry(whose.clone()).or_insert(Pulse::Quiet);
            if loud(pulse) < loud(*slot) {
                *slot = pulse;
            }
        }
        said
    }

    /// The lines of the sidebar as this frame has them: the lines of the look, each with how its Thread is doing now. A window of another Computer has none: the assistants are this Mac's.
    pub(super) fn assistant_lines(&self, cx: &gpui_kit::App) -> Vec<Line> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let look = self.assistants_seen();
        if look.lines.is_empty() {
            return Vec::new();
        }
        let pulses = self.assistant_pulses(&look.snapshot, cx);
        look.lines.iter().cloned().map(|line| Line { pulse: pulses.get(&line.id).copied().unwrap_or(Pulse::Quiet), ..line }).collect()
    }

    /// Whether this window offers to make an assistant: every window of this Mac does, the new tab's page and the palette with it, and the window of another Computer does not (`begin_assistant_sheet`
    /// refuses there). The sidebar keeps its heading with the plus for it where nobody has made one yet.
    pub(super) fn assistants_can_be_made(&self) -> bool {
        self.machine.is_none()
    }

    /// Whether the person has any assistant, one that was put away included (what lists `Talk to assistant...`, where the ones that were put away are brought back).
    pub(super) fn assistants_are_in_use(&self) -> bool {
        if self.machine.is_some() {
            return false;
        }
        let look = self.assistants_seen();
        !look.lines.is_empty() || !look.away.is_empty()
    }

    /// The assistant whose Thread has the keyboard, where one does.
    pub(super) fn assistant_in_front(&self, cx: &gpui_kit::App) -> Option<AssistantId> {
        let pane = self.tabs.get(self.active).map(|tab| tab.focused)?;
        self.assistant_of_pane(pane, &self.assistants_seen().snapshot, cx)
    }

    /// A session id alone does not identify a provider. Wait for the Thread to say who it is, or for
    /// a Terminal to report its provider and the same session together.
    pub(super) fn assistant_provider(terminal: &crate::terminal::Terminal) -> Option<&'static str> {
        let who = match terminal.chat() {
            Some(log) => {
                if terminal.session().is_some_and(|id| !reported_session(id, log.session.as_deref())) {
                    return None;
                }
                log.who.as_str()
            }
            None => {
                let status = terminal.status.as_ref()?;
                if !reported_session(terminal.session()?, status.session.as_deref()) {
                    return None;
                }
                status.agent.as_deref()?
            }
        };
        vendors::by_name(who).map(|vendor| vendor.spec().key)
    }

    pub(super) fn assistant_agent_matches(terminal: &crate::terminal::Terminal, agent: &str) -> bool {
        Self::assistant_provider(terminal) == Some(agent)
    }

    /// Find a running Thread for this assistant in the same windows that hold ordinary sessions. A conversation id
    /// on its own may also belong to a different agent. In that case neither switch to that pane nor resume over it.
    pub(super) fn assistant_holder(&self, session: &str, agent: &str, cx: &gpui_kit::App) -> Result<Option<PaneId>, ()> {
        let mut holders = Holders::default();
        let mut scan = |ws: &Workspace| {
            for (id, pane) in &ws.panes {
                let terminal = pane.terminal.read(cx);
                if Self::session_at_work(terminal) == Some(session) && !ws.assistant_waits_for_tie(*id) {
                    holders.observe(*id, Self::assistant_agent_matches(terminal, agent))?;
                }
            }
            Ok::<_, ()>(())
        };
        scan(self)?;
        let home = self.agent.as_ref().and_then(|home| home.workspace.upgrade());
        let root = if let Some(home) = home.as_ref() {
            let ws = home.read(cx);
            scan(ws)?;
            ws
        } else {
            self
        };
        let own = self.agent.as_ref().and_then(|home| home.own);
        for moved in root.agent_window_workspaces() {
            if Some(moved.entity_id()) != own {
                scan(moved.read(cx))?;
            }
        }
        holders.finish()
    }

    /// The assistant whose Thread `pane` is: the one whose tie names the conversation that the pane's agent said, or that the pane was begun for and has not said its conversation yet.
    pub(super) fn assistant_of_pane(&self, pane: PaneId, snapshot: &Snapshot, cx: &gpui_kit::App) -> Option<AssistantId> {
        self.tie_of_pane(pane, snapshot, cx).map(|of| of.assistant)
    }

    pub(super) fn unregistered_bot_thread(&self, id: &AssistantId, project: &ProjectId, cx: &gpui_kit::App) -> Option<PaneId> {
        self.assistants.pending.iter().rev().find(|waiting| &waiting.id == id && &waiting.cleared.project == project
            && waiting.resume.is_none() && self.tab_of_pane(waiting.pane).is_some()
            && self.panes.get(&waiting.pane).is_some_and(|pane| waiting.accepts(pane.terminal.read(cx))))
            .map(|waiting| waiting.pane)
    }

    /// The agent has not yet given this pane a conversation of its own.
    pub(super) fn assistant_waits_for_tie(&self, pane: PaneId) -> bool {
        self.assistants.pending.iter().any(|waiting| waiting.pane == pane)
    }

    /// Whose work the Thread `pane` is, where it is an assistant's: from the tie that names the conversation that the pane's agent said, or from what the Thread that was begun for an assistant and has
    /// not said its conversation yet waits for. The one place that says which assistant a Thread is, and for which Project, agent and account.
    pub(super) fn tie_of_pane(&self, pane: PaneId, snapshot: &Snapshot, cx: &gpui_kit::App) -> Option<Of> {
        if self.machine.is_some() { return None }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        if let Some(session) = terminal.session() {
            // A reported session must first be committed, even when the previous owner is ambiguous.
            if self.assistant_waits_for_tie(pane) { return None }
            let (one, binding) = snapshot.sole_holder_of(session)?;
            if !Self::assistant_agent_matches(terminal, &binding.who.agent)
                || !crate::assistants::reopen::eligible(snapshot, &one.id, binding)
                || !terminal.chat()?.folder().is_some_and(|folder| one.check_use("", &folder).is_ok_and(|clear| clear.project == binding.project)) {
                return None;
            }
            return Some(Of {
                assistant: one.id.clone(),
                project: binding.project.clone(),
                host: binding.who.host.clone(),
                agent: binding.who.agent.clone(),
                account: binding.who.account.clone(),
                binding: Some(binding.id.clone()),
            });
        }
        let waiting = self.assistants.pending.iter().find(|waiting| waiting.pane == pane)?;
        if !waiting.accepts(terminal) { return None }
        let one = snapshot.get(&waiting.id).filter(|one| waiting.still_holds(one))?;
        Some(Of {
            assistant: one.id.clone(),
            project: waiting.cleared.project.clone(),
            host: waiting.who.host.clone(),
            agent: waiting.who.agent.clone(),
            account: waiting.who.account.clone(),
            binding: None,
        })
    }

    /// Which active bot owns `pane` for sidebar grouping, including past `Talks` sessions
    /// whose provider was later changed on the bot so they stay under the bot instead of
    /// spilling into `No project`.
    pub(super) fn sidebar_bot_owner(&self, pane: PaneId, snapshot: &Snapshot, cx: &gpui_kit::App) -> Option<AssistantId> {
        if let Some(id) = self.assistant_of_pane(pane, snapshot, cx) {
            return Some(id);
        }
        if self.machine.is_some() { return None }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let session = terminal.session()?;
        if self.assistant_waits_for_tie(pane) { return None }
        let folder = terminal.chat()?.folder()?;
        let mut owners = snapshot.all().iter().filter(|one| one.is_active()).filter_map(|one| {
            let matching = one.bindings.iter().any(|binding| {
                binding.part == Part::Talks
                    && binding.who.host.is_empty()
                    && binding.who.account.is_empty()
                    && binding.conversation.as_deref() == Some(session)
                    && binding.retired.as_ref().is_some_and(|end| {
                        matches!(end.why, crate::assistants::binding::Ended::AgentChanged | crate::assistants::binding::Ended::Closed)
                    })
                    && Self::assistant_agent_matches(terminal, &binding.who.agent)
                    && one.check_use("", &folder).is_ok_and(|clear| clear.project == binding.project)
            });
            matching.then(|| one.id.clone())
        });
        let first = owners.next()?;
        owners.next().is_none().then_some(first)
    }

    /// Whose Thread `pane` is, where it is an assistant's: the assistant's name and role and the Project the Thread works in, for the line over the Thread and the words of its empty field
    /// (`chat_ui::addressee`). None for every other Thread, and in a window of another Computer, which has no assistants.
    pub(super) fn addressee_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<crate::chat_ui::Addressee> {
        if self.machine.is_some() {
            return None;
        }
        let look = self.assistants_seen();
        let id = self.assistant_of_pane(pane, &look.snapshot, cx)?;
        let one = look.snapshot.get(&id)?;
        let name = one.name.clone();
        // What it is for is the few words that its person gave it, if they gave any: a role of nothing but space is none.
        let role = Some(one.role.trim().to_string()).filter(|role| !role.is_empty());
        let project = self.assistant_project_words(pane, cx);
        Some(crate::chat_ui::Addressee { name, role, project, avatar: super::assistant_identity::avatar(id.as_str()).unwrap_or_default() })
    }

    /// Legacy transfers know only a session id. They cannot establish
    /// ownership when an assistant has ever used the same local id.
    pub(super) fn plain_draft_session(&self, session: &str) -> bool {
        if self.machine.is_some() { return true }
        let look = self.assistants_seen();
        crate::assistants::opening::readable(&look.snapshot) && !look.snapshot.all().iter().flat_map(|one| &one.bindings)
            .any(|tie| tie.conversation.as_deref() == Some(session))
    }

    /// What the words that the Thread of `pane` leaves on the disk are kept for, where it is an assistant's: the assistant and the Project it works in, by their ids. The Thread reads and writes under keys
    /// that carry it (`chat_ui::view_draft::scoped_pane_draft_key`), so that the Thread of another assistant, given the number of this pane after a restart, never finds them. None for every other Thread.
    pub(super) fn draft_scope_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<String> {
        if self.machine.is_some() {
            return None;
        }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        if self.assistant_waits_for_tie(pane) {
            // The provider-only isolation key is temporary. Do not pin it as
            // the verified scope when the chat view precedes Hello.
            if terminal.awaiting_assistant_scope() { return None }
            return terminal.draft_scope().map(str::to_string);
        }
        let look = self.assistants_seen();
        let session = terminal.session()?;
        let agent = Self::assistant_provider(terminal)?;
        let folder = terminal.chat()?.folder()?;
        let (id, project) = crate::assistants::reopen::draft_owner(&look.snapshot, session, agent, &folder)?;
        Some(format!("{}:{}", id.as_str(), project.as_str()))
    }

    /// The initial chat may precede the provider's session and Project.
    /// Retry only while the composer has no local edits or queued sends.
    pub(super) fn recover_assistant_draft(&self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.panes.get(&pane) else { return };
        let Some(chat) = held.chat.as_ref() else { return };
        let terminal = held.terminal.read(cx);
        if !terminal.awaiting_assistant_scope() || self.assistant_waits_for_tie(pane)
            || !chat.read(cx).can_restore_assistant_draft(cx) {
            return;
        }
        let Some(scope) = self.draft_scope_of(pane, cx) else { return };
        held.terminal.update(cx, |term, _| term.set_draft_scope(Some(scope)));
        chat.update(cx, |chat, cx| chat.restore_assistant_draft(window, cx));
    }

    /// The Project that the Thread of `pane` works in, in the words that the line over the Thread and the page of the assistant say it in.
    pub(super) fn assistant_project_words(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let cwd = self.panes.get(&pane)?.terminal.read(cx).cwd.as_deref().map(Path::to_path_buf)?;
        let root = self.memory_key_of(Some(cwd.as_path())).unwrap_or(cwd);
        // The folder that Cursio made for this assistant alone keeps on the disk the name the assistant had when it was made, which is not the name it has now once it was renamed, and it is no Project that
        // anyone named: the line says what the folder is, in the words that the chip over the Thread says it in (`chat_ui::newroom::folder_of`).
        Some(if root.to_str().is_some_and(crate::assistants::store::is_home) { super::assistant_notes::own_folder_words() } else { self.config.project_label(&root) })
    }

    /// The list of the palette: the assistants that are in use, in the order of the sidebar, to open the Thread of the one that is picked.
    pub(super) fn open_assistant_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let mut rows: Vec<_> = self.assistant_lines(cx).into_iter().map(|line| {
            let group = super::assistant_strip::group_for_picker(&line.id);
            let mut context = format!("{} · {}", whose_words(line.reach, &line.place), line.agent);
            if let Some((_, name)) = &group {
                context = format!("{name} · {context}");
            }
            (group.map_or(u64::MAX, |(number, _)| number), Entry::assistant(line.id.as_str(), &line.name, context))
        }).collect();
        rows.sort_by_key(|(index, _)| *index);
        let mut entries: Vec<Entry> = rows.into_iter().map(|(_, entry)| entry).collect();
        // The ones that were put away come last: a pick brings one back and opens nothing.
        let put_away = tr!("Was put away").to_string();
        entries.extend(self.assistants_seen().away.iter().map(|gone| Entry::assistant(gone.id.as_str(), &gone.name, format!("{put_away} \u{b7} {}", whose_words(gone.reach, &gone.place)))));
        let nothing = tr!("No assistant yet: the New assistant tile of a new tab makes one").to_string();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::assistants(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The corner of the pane in front says why nothing opened, and that is what is answered.
    fn assistant_cannot(&mut self, words: String, cx: &mut Context<Self>) -> Said {
        self.say_here(words.clone(), true, cx);
        Said::Refused(words)
    }

    /// A warm adapter could already have scanned the Project before installation.
    pub(super) fn cold_bot_pane<T>(&mut self, open: impl FnOnce(&mut Self) -> T) -> T {
        let warm = std::mem::take(&mut self.warm);
        let result = open(self);
        self.warm = warm;
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn begin_bot(&mut self, id: &AssistantId, cleared: &Cleared, seat: &Seat, parent: Option<Parent>,
        entry: &catalogue::Entry, line: String, page: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId>
    {
        let draft = page.and_then(|id| {
            let chat = self.panes.get(&id)?.chat.as_ref()?;
            Some((chat.clone(), chat.read(cx).carry_over(cx)))
        });
        let pane = self.cold_bot_pane(|this| {
            let folder = Some(cleared.folder.clone());
            let input = format!("{line}\r");
            if let Some(page) = page {
                this.replace_pane(page, input, folder, None, window, cx)
            } else {
                this.open_tab(folder, Some(input), window, cx);
                Some(this.tabs.get(this.active)?.focused)
            }
        })?;
        let who = Identity { host: String::new(), agent: seat.agent.clone(), account: String::new() };
        self.assistants.pending.push(Pending { resume: None, parent, retry: None, pane, id: id.clone(), cleared: cleared.clone(), who });
        self.seed_bot(pane, id, cleared, seat, entry, &line, window, cx);
        if let Some((old, draft)) = draft && let Some(chat) = &self.panes[&pane].chat {
            chat.update(cx, |chat, cx| chat.restore_after_restart(draft, None, window, cx));
            old.read(cx).draft_forget(cx);
        }
        if let Some(root) = self.memory_key_of(Some(&cleared.folder)) && self.projects.agents.note(&root, &entry.id) {
            self.touch(cx);
        }
        Some(pane)
    }

    #[allow(clippy::too_many_arguments)]
    fn seed_bot(&mut self, pane: PaneId, id: &AssistantId, cleared: &Cleared, seat: &Seat,
        entry: &catalogue::Entry, line: &str, window: &mut Window, cx: &mut Context<Self>)
    {
        let picked = self.assistants.pending.iter().find(|p| p.pane == pane)
            .and_then(|p| p.parent.as_ref()?.picked.clone());
        self.hold_bot(pane, id, seat, cleared.clone(), None, picked, window, cx);
        self.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.seed_chat_meta(entry.name.clone(), cleared.folder.to_string_lossy().into_owned(), cx);
        });
        self.chat_changed(pane, window, cx);
        self.ask_the_last_level(pane, &entry.name, line, window, cx);
    }

    pub(super) fn resume_bot(&mut self, id: &AssistantId, binding: &BindingId, past: &crate::sessions::Past,
        line: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId>
    {
        let snapshot = self.assistants.store.read();
        let one = snapshot.get(id)?;
        let cleared = one.check_use("", &past.cwd).ok()?;
        let source = one.bindings.iter().find(|b| &b.id == binding && b.project == cleared.project
            && b.conversation.as_ref() == Some(&past.id))?;
        if !crate::assistants::reopen::eligible(&snapshot, id, source) { return None }
        let seat = one.thread_seat(source)?;
        if seat != one.talks && (self.assistant_entry(&seat.agent).is_none()
            || seat.model.as_ref().is_some_and(|model| !super::assistant_models::offered(&seat.agent, model))) { return None }
        let pane = self.cold_bot_pane(|this| this.resume_found_with(past, line, true, false, window, cx))?;
        self.hold_bot(pane, id, &seat, cleared, Some(binding.clone()), None, window, cx);
        Some(pane)
    }

    #[allow(clippy::too_many_arguments)]
    fn hold_bot(&mut self, pane: PaneId, id: &AssistantId, seat: &Seat, cleared: Cleared, resume: Option<BindingId>,
        picked: Option<SideThread>, window: &mut Window, cx: &mut Context<Self>)
    {
        // Both seed_chat_meta and the deferred first frame call Terminal::launch.
        // Set the hold before either, including the hidden-tab grace timer.
        self.panes[&pane].terminal.update(cx, |terminal, _| {
            terminal.hold_for_switch_lookup();
            terminal.set_draft_scope(Some(format!("{}:{}", id.as_str(), cleared.project.as_str())));
        });
        let launch = Rc::new(SkillLaunch {
            picked,
            id: id.clone(), seat: seat.clone(), cleared, resume, policy: super::assistant_toolbox::access::blocked(id.as_str()),
        });
        self.assistants.preparing.retain(|pane, _| self.panes.contains_key(pane));
        self.assistants.preparing.insert(pane, launch.clone());
        self.prepare_bot(pane, launch, window, cx);
    }

    fn prepare_bot(&mut self, pane: PaneId, launch: Rc<SkillLaunch>, window: &mut Window, cx: &mut Context<Self>) {
        let store = self.assistants.store.clone();
        let request = (*launch).clone();
        let work = cx.background_executor().spawn(async move {
            let snapshot = store.read();
            let one = snapshot.get(&request.id).filter(|one| opening::readable(&snapshot) && request.matches(one)
                && one.check_use("", &request.cleared.folder).as_ref() == Ok(&request.cleared))
                .ok_or_else(|| tr!("Check the assistant's agent and Project, then try again.").to_owned())?;
            super::assistant_space::install_skills(&store, one, &request.cleared.root, &request.seat.agent)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = work.await;
            let _ = this.update_in(cx, |this, window, cx| this.finish_bot(pane, launch, result, window, cx));
        }).detach();
    }

    fn finish_bot(&mut self, pane: PaneId, launch: Rc<SkillLaunch>, result: Result<(), String>,
        window: &mut Window, cx: &mut Context<Self>)
    {
        use gpui_kit::{PromptButton, PromptLevel};
        if !self.assistants.preparing.get(&pane).is_some_and(|held| Rc::ptr_eq(held, &launch)) { return }
        let Some(terminal) = self.panes.get(&pane).map(|p| p.terminal.clone()) else {
            self.assistants.preparing.remove(&pane);
            return;
        };
        if self.machine.is_some() || terminal.read(cx).has_started() { return }
        let snapshot = self.assistants.store.read();
        let owner = snapshot.get(&launch.id);
        let valid = opening::readable(&snapshot) && owner.is_some_and(|one| launch.matches(one)
            && one.check_use("", &launch.cleared.folder).as_ref() == Ok(&launch.cleared)
            && super::assistant_toolbox::access::blocked(one.id.as_str()) == launch.policy
            && self.with_agent_facts(&launch.seat.agent, |facts| crate::assistants::agent::resolve(&launch.seat, Part::Talks, facts).blocked().is_none())
            && (launch.picked.is_none() || (self.assistant_entry(&launch.seat.agent).is_some()
                && !crate::assistant_availability::paused(launch.id.as_str())))
            && match &launch.resume {
                Some(id) => one.bindings.iter().any(|b| &b.id == id && b.project == launch.cleared.project
                    && b.conversation.as_deref() == terminal.read(cx).resumed_from()
                    && crate::assistants::reopen::eligible(&snapshot, &one.id, b)),
                None => self.assistants.pending.iter().any(|p| p.pane == pane && p.id == one.id && p.still_holds(one)
                    && p.cleared == launch.cleared && p.parent.as_ref().is_none_or(|parent| {
                        if let Some(choice) = &parent.picked {
                            choice.current(one, &p.cleared) && one.bindings.iter().any(|b| b.id == parent.id
                                && crate::assistants::reopen::eligible(&snapshot, &one.id, b))
                        } else { snapshot.binding_for_use(&p.id, &parent.id, &p.who, &p.cleared.project).is_ok() }
                    })),
            });
        if !valid && launch.picked.is_none() && owner.is_some_and(|one| one.talks != launch.seat) && launch.resume.is_none() {
            self.refresh_bot_launches(&launch.id, window, cx);
            if !self.assistants.preparing.contains_key(&pane) { return }
        }
        if valid && owner.is_some_and(|one| one.allowed.len() > 1) {
            self.sync_other_projects(launch.id.clone(), launch.cleared.project.clone(), cx);
        }
        let result = if valid { result } else { Err(tr!("Check the assistant's agent and Project, then try again.").to_owned()) };
        if let Err(why) = result {
            let answer = window.prompt(PromptLevel::Warning, tr!("Check skills in assistant settings"), Some(&why),
                &[PromptButton::new(tr!("Retry")), PromptButton::cancel(tr!("Cancel"))], cx);
            cx.spawn_in(window, async move |this, cx| {
                if matches!(answer.await, Ok(0)) {
                    let _ = this.update_in(cx, |this, window, cx| this.retry_bot_skills(pane, window, cx));
                }
            }).detach();
            return;
        }
        self.assistants.preparing.remove(&pane);
        terminal.update(cx, |terminal, cx| terminal.finish_switch_lookup(None, None, cx));
    }

    pub(super) fn retry_bot_skills(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(launch) = self.assistants.preparing.get(&pane).cloned() && self.panes.contains_key(&pane) {
            self.prepare_bot(pane, launch, window, cx);
        }
    }

    /// A change in the Bot sheet can overtake a slow first install. Carry the
    /// entire field to the replacement, without sending it to either provider.
    pub(super) fn refresh_bot_launches(&mut self, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(id) else { return };
        let held: Vec<_> = self.assistants.preparing.iter().filter(|(_, l)| &l.id == id && l.seat != one.talks
            && l.resume.is_none()).map(|(&pane, launch)| (pane, launch.clone())).collect();
        for (old, launch) in held {
            let Some(chat) = self.panes.get(&old).and_then(|p| p.chat.clone()) else { continue };
            let Some(at) = self.assistants.pending.iter().position(|p| p.pane == old && p.parent.is_none()) else { continue };
            let plan = self.with_agent_facts(&one.talks.agent, |facts| opening::plan(&snapshot, id, "", &launch.cleared.folder, facts));
            let Opening::Begin { cleared, talks, .. } = plan else { continue };
            if cleared != launch.cleared { continue }
            let Some(entry) = self.assistant_entry(&talks.agent) else { continue };
            let Some(line) = super::assistant_toolbox::access::launch(id.as_str(), self.assistant_launch_line(&entry, &talks)) else { continue };
            let carry = chat.read(cx).carry_over(cx);
            let Some(new) = self.cold_bot_pane(|this| this.replace_pane(old, format!("{line}\r"), Some(cleared.folder.clone()), None, window, cx)) else { continue };
            self.assistants.preparing.remove(&old);
            self.assistants.pending[at].pane = new;
            self.assistants.pending[at].who.agent.clone_from(&talks.agent);
            self.seed_bot(new, id, &cleared, &talks, &entry, &line, window, cx);
            if let Some(new_chat) = self.panes.get(&new).and_then(|p| p.chat.clone()) {
                new_chat.update(cx, |view, cx| view.restore_after_restart(carry, None, window, cx));
                chat.read(cx).draft_forget(cx);
            }
        }
    }

    /// Keep the source pane and its draft intact. Only a named session can
    /// authorize a second chat, and a pending launch is reused on another press.
    pub(super) fn assistant_add_chat(&mut self, pane: PaneId, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        let snapshot = self.assistants.store.read();
        let Some(tie) = self.tie_of_pane(pane, &snapshot, cx).filter(|tie| &tie.assistant == id) else { return };
        let Some(parent) = tie.binding else { return };
        self.assistant_add_chat_from(&snapshot, id, &tie.project, parent, window, cx);
    }

    /// The saved parent authorizes a sibling without launching a second agent
    /// just to resume that parent. Both entry points recheck the same permit.
    pub(super) fn assistant_add_chat_from(
        &mut self, snapshot: &Snapshot, id: &AssistantId, project: &ProjectId, parent: BindingId,
        window: &mut Window, cx: &mut Context<Self>,
    ) {
        let Some(one) = snapshot.get(id) else { return };
        let Some(source) = one.bindings.iter().find(|tie| tie.id == parent && &tie.project == project) else { return };
        if !crate::assistants::reopen::eligible(snapshot, id, source) || !source.is_active() { return }
        self.pick_bot_thread(one, source, window, cx);
    }

    /// Only the original neighbour can authorize a new bot Thread. Moving the page, changing
    /// its folder or retiring the parent must not give an unrelated conversation bot access.
    pub(super) fn pick_split_bot(&mut self, page: PaneId, agent: &str, window: &mut Window, cx: &mut Context<Self>) {
        let snapshot = self.assistants.store.read();
        let checked = || {
            let held = self.panes.get(&page).filter(|p| p.page)?;
            let (parent, original) = held.bot_split.as_ref()?;
            let tab = self.tabs.get(self.active)?;
            if tab.focused != page || !tab.root.leaves().contains(parent) { return None }
            let tie = self.tie_of_pane(*parent, &snapshot, cx)?;
            if original.assistant != tie.assistant || original.project != tie.project || original.agent != tie.agent
                || original.account != tie.account || original.host != tie.host
                || original.binding.is_some() && original.binding != tie.binding { return None }
            let one = snapshot.get(&tie.assistant)?;
            let terminal = held.terminal.read(cx);
            let log = terminal.chat().filter(|log| log.agentless && !super::agent_switch::said_under_a_page(log))?;
            let cwd = terminal.cwd.clone().or_else(|| log.folder())?;
            if one.check_use("", &cwd).ok()?.project != tie.project { return None }
            let binding = tie.binding?;
            let source = one.bindings.iter().find(|b| b.id == binding && b.project == tie.project)?;
            let entries = catalogue::merged(&self.config);
            let entry = entries.entries.iter().find(|e| e.id == agent && e.kind == EntryKind::Acp)?;
            let key = vendors::by_name(&entry.name)?.spec().key;
            if self.assistant_entry(key)?.id != agent { return None }
            let inherited = one.thread_seat(source)?;
            let seat = if key == inherited.agent { inherited }
                else if key == one.talks.agent { one.talks.clone() }
                else { Seat { agent: key.into(), model: None } };
            Some((one, source, (seat != one.talks).then_some(seat)))
        };
        let Some((one, source, choice)) = checked() else {
            return self.notice_error(tr!("Check the assistant's agent and Project, then try again."), cx);
        };
        if self.assistant_pulses(&snapshot, cx).get(&one.id).is_some_and(|p| matches!(p, Pulse::Working | Pulse::Waiting))
            || self.unregistered_bot_thread(&one.id, &source.project, cx).is_some() {
            return self.notice_error(tr!("Wait until the bot is idle and try again."), cx);
        }
        self.launch_bot_thread_in(&one.id, one.revision, source, choice, Some(page), window, cx);
    }

    pub(super) fn launch_bot_thread(&mut self, id: &AssistantId, revision: u64, source: &crate::assistants::binding::Binding,
        choice: Option<Seat>, window: &mut Window, cx: &mut Context<Self>)
    {
        self.launch_bot_thread_in(id, revision, source, choice, None, window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn launch_bot_thread_in(&mut self, id: &AssistantId, revision: u64, source: &crate::assistants::binding::Binding,
        choice: Option<Seat>, page: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>)
    {
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(id).filter(|o| o.revision == revision && self.machine.is_none()
            && !crate::assistant_availability::paused(id.as_str()) && source.is_active()
            && crate::assistants::reopen::eligible(&snapshot, id, source)) else {
            return self.notice_error(tr!("Bot unavailable. Try again."), cx);
        };
        let project = &source.project;
        let parent = source.id.clone();
        let Some(place) = one.allowed.iter().find(|place| &place.project == project) else { return };
        let seat = choice.as_ref().unwrap_or(&one.talks);
        let who = Identity { host: String::new(), agent: seat.agent.clone(), account: String::new() };
        if choice.is_some() && (!self.offers_shared_agent(&seat.agent) || seat.model.as_ref().is_some_and(|model|
            !super::assistant_models::offered(&seat.agent, model)
            || !crate::small_jobs::listed(&seat.agent).iter().any(|(value, _)| value == model))) {
            return self.notice_error(tr!("Check the assistant's agent and Project, then try again."), cx);
        }
        if let Some(waiting) = self.assistants.pending.iter().find(|waiting| &waiting.id == id && waiting.who == who
            && waiting.seat(one).as_ref() == Some(seat) && waiting.still_holds(one)
            && waiting.resume.is_none() && waiting.parent.as_ref().is_some_and(|p| p.id == parent) && &waiting.cleared.project == project
            && self.panes.get(&waiting.pane).is_some_and(|pane| waiting.accepts(pane.terminal.read(cx)))) {
            let target = waiting.pane;
            // Reuse the unsent child directly. Front opens Home and takes
            // the keyboard away from the composer.
            if matches!(self.go_to_pane(target, window, cx), Said::Went) {
                if let Some(waiting) = self.assistants.pending.iter_mut().find(|waiting| waiting.pane == target) {
                    waiting.retry = None;
                }
                self.assistant_thread_told(target, cx);
                self.space_conversation(target, id, cx);
                self.focus_pane(target, window, cx);
            }
            return;
        }
        let health = self.assistant_health_of(&who.agent);
        let facts = match &health {
            Some((health, off)) => Facts { health: Some(health), switched_off: *off, ..Facts::default() },
            None => Facts::default(),
        };
        let Ok(cleared) = one.check_use("", Path::new(&place.root)) else {
            return self.notice_error(tr!("Restore the folder or update the assistant’s folders in Settings"), cx);
        };
        let picked = if choice.is_some() || source.who != who {
            SideThread::authorize(&snapshot, id, &parent, &cleared, seat, &facts).map(Some)
        } else {
            snapshot.permit(&crate::assistants::permit::Ask {
                assistant: id, part: Part::Talks, folder: &cleared.folder, who: &who, binding: Some(&parent), facts: &facts,
            }).map(|_| None)
        };
        let picked = match picked {
            Ok(picked) => picked,
            Err(reason) => {
                self.assistant_cannot(refused_words(&reason, &one.name, &lines::agent_name(&who.agent)), cx);
                return;
            }
        };
        let Some(entry) = self.assistant_entry(&who.agent) else {
            self.assistant_cannot(tr_f!("{name} cannot be started as a Thread here", name = one.name), cx);
            return;
        };
        let Some(line) = super::assistant_toolbox::access::launch(id.as_str(), self.assistant_launch_line(&entry, seat)) else {
            self.assistant_cannot(tr!("The assistant tool restrictions did not take effect").to_string(), cx);
            return;
        };
        let parent = Parent { id: parent, picked };
        if let Some(pane) = self.begin_bot(id, &cleared, seat, Some(parent), &entry, line, page, window, cx) {
            self.assistants.branches.launched(id.as_str(), pane);
            self.space_conversation(pane, id, cx);
            self.focus_pane(pane, window, cx);
        } else {
            self.assistant_cannot(tr_f!("{name} could not be opened", name = one.name), cx);
        }
    }

    /// What a press on an assistant comes to, decided from what the window holds. Nothing is started, opened or written here, so that looking at the assistants costs no agent, and a test reads
    /// the decision without one being started.
    pub(super) fn assistant_act(&self, id: &str, cx: &gpui_kit::App) -> Act {
        self.assistant_act_in(id, None, cx)
    }

    pub(super) fn assistant_act_in(&self, id: &str, selected: Option<&ProjectId>, cx: &gpui_kit::App) -> Act {
        let gone = || Act::Refuse(tr!("That assistant is not there any more").to_string());
        let Some(id) = AssistantId::parse(id) else { return gone() };
        if self.machine.is_some() {
            return Act::Refuse(tr!("Not available while this window shows another Computer").to_string());
        }
        let snapshot = self.assistants.store.read();
        if selected.is_none() && let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused)
            && let Some(tie) = self.tie_of_pane(pane, &snapshot, cx).filter(|tie| tie.assistant == id)
            && !(self.stopped_before_session(pane, cx) && snapshot.binding_of(&id, Part::Talks, &tie.project)
                .is_some_and(|binding| binding.conversation.is_some()))
        {
            return Act::Back;
        }
        // The extra pane has the keyboard after a split. Return to the conversation
        // beside it even if a different binding is the default in this Project.
        if selected.is_none() && let Some(tab) = self.tabs.get(self.active)
            && let Some(pane) = tab.root.leaves().into_iter().find(|&pane| pane != tab.focused
                && self.assistant_of_pane(pane, &snapshot, cx).as_ref() == Some(&id)
                && !self.stopped_before_session(pane, cx))
        {
            return Act::Front(pane);
        }
        let Some(one) = snapshot.get(&id).cloned() else {
            return Act::Refuse(refused_words(&Refused::Assistant(opening::missing_owner(&snapshot, &id)), "", ""));
        };
        if !one.is_active() {
            return Act::Restore { id, revision: one.revision };
        }
        if !super::assistant_computer::local(self.machine.is_some(), "", &one.host) {
            return Act::Refuse(tr!("Reconnect to the assistant’s original computer").to_string());
        }
        if one.allowed.is_empty() && selected.is_none() {
            return Act::Allow(id);
        }
        let here = self.memory_key_of(self.current_directory(cx).as_deref());
        // A named Thread can be resumed from outside its Project. Never use
        // recency to create a first conversation or to override a menu choice.
        let recent = selected.is_none() && one.allowed.len() > 1 && one.opening_folder(None, here.as_deref()).is_none();
        let fallback = if recent { opening::last_folder(&one) } else { None };
        let Some(folder) = one.opening_folder(selected, fallback.or(here.as_deref())) else {
            return Act::Refuse(tr!("Choose an allowed folder from the assistant menu").to_string());
        };
        let Some(clear) = one.opening_clearance(folder).filter(|clear| selected.is_none_or(|project| project == &clear.project)) else {
            return Act::Refuse(tr!("Restore the folder or update the assistant’s folders in Settings").to_string());
        };
        let candidates = self.assistants.pending.iter().rev().filter(|waiting| {
            waiting.parent.is_none() && waiting.id == id && waiting.cleared == clear && waiting.still_holds(&one) && self.panes.contains_key(&waiting.pane)
        });
        let saved = snapshot.binding_of(&id, Part::Talks, &clear.project)
            .is_some_and(|binding| binding.conversation.is_some());
        let waiting = super::assistant_space::pending(candidates, saved, |waiting| {
            self.stopped_before_session(waiting.pane, cx)
        });
        if let Some(waiting) = waiting {
            let terminal = self.panes[&waiting.pane].terminal.read(cx);
            if !waiting.accepts(terminal) || terminal.session().is_some()
                && terminal.chat().and_then(|log| log.folder()).is_some_and(|folder| {
                    !one.check_use("", &folder).is_ok_and(|place| place.project == waiting.cleared.project)
                }) {
                return Act::Refuse(tr_f!("{name} cannot go back to its Thread with this agent", name = one.name));
            }
            return Act::Front(waiting.pane);
        }
        let key = one.seat_for(Part::Talks).agent.clone();
        let health = self.assistant_health_of(&key);
        let facts = match &health {
            Some((health, off)) => Facts { health: Some(health), switched_off: *off, ..Facts::default() },
            None => Facts::default(),
        };
        match opening::plan(&snapshot, &id, "", folder, &facts) {
            Opening::Stopped(Refused::Agent(blocked)) => {
                let words = format!("{}: {}", one.name, why_words(&blocked.why, &lines::agent_name(&key)));
                Act::Repair { words, id, next: blocked.next, key }
            }
            Opening::Stopped(other) => Act::Refuse(refused_words(&other, &one.name, &lines::agent_name(&key))),
            Opening::Resume { cleared, conversation, binding, talks } => {
                let matching = snapshot.sole_holder_of(&conversation).is_some_and(|(owner, tied)| {
                    owner.id == id && tied.id == binding && crate::assistants::reopen::eligible(&snapshot, &id, tied)
                });
                if !matching || !self.assistant_resume_row(&key, &conversation).is_ok_and(|row| row.is_none_or(|past| {
                    !past.archived && one.check_use("", &past.cwd).is_ok_and(|place| place.project == cleared.project)
                })) {
                    return Act::Refuse(tr_f!("{name} cannot go back to its Thread with this agent", name = one.name));
                }
                match self.assistant_holder(&conversation, &key, cx) {
                    Ok(Some(pane)) if self.tie_of_pane(pane, &snapshot, cx).is_some_and(|held| {
                        held.assistant == id && held.binding.as_ref() == Some(&binding) && held.project == cleared.project
                    }) => return Act::Front(pane),
                    Ok(None) => {}
                    _ => return Act::Refuse(tr_f!("{name} cannot go back to its Thread with this agent", name = one.name)),
                }
                let product = vendors::by_key(&key).and_then(|vendor| crate::sessions::Product::try_from(vendor).ok());
                match product {
                    Some(product) => {
                        // An agent that the person wrote as an entry of their own is gone back to as that entry names it, as a new conversation with it begins (`Opening::Begin`): the adapter of the card, which
                        // `npx` fetches from a registry, is not run in its place, and an entry that has no way back is said so and nothing else starts.
                        let line = match self.assistant_entry(&key).filter(|entry| entry.own) {
                            Some(entry) => match entry.resume_line(&conversation) {
                                Some(line) => Some(line),
                                None => return Act::Refuse(tr_f!("{name} cannot go back to its Thread with this agent", name = one.name)),
                            },
                            None => None,
                        };
                        let past = crate::sessions::Past {
                            product,
                            id: conversation,
                            title: one.name.clone(),
                            cwd: cleared.folder.clone(),
                            at: SystemTime::now(),
                            file: None,
                            archived: false,
                            named: true,
                        };
                        Act::Resume { id, binding, name: one.name.clone(), model: talks.model, past, line }
                    }
                    None => Act::Refuse(tr_f!("{name} cannot go back to its Thread with this agent", name = one.name)),
                }
            }
            Opening::Begin { .. } if recent => Act::Refuse(tr!("Choose an allowed folder from the assistant menu").to_string()),
            Opening::Begin { talks, cleared, .. } => match self.assistant_entry(&talks.agent) {
                Some(entry) => {
                    let line = self.assistant_launch_line(&entry, &talks);
                    Act::Begin { name: one.name.clone(), id, entry, line, cleared, talks }
                }
                None => Act::Refuse(tr_f!("{name} cannot be started as a Thread here", name = one.name)),
            },
        }
    }

    pub(super) fn remote_plan(&self, id: &AssistantId, cx: &gpui_kit::App) -> Result<RemotePlan, RemoteFault> {
        let people = self.assistants.store.read();
        let status = people.get(id).filter(|one| !one.host.is_empty()).map(|one| {
            remote::configured_machine(&one.host, &self.config.machines).and_then(|machine| self.remote_status(machine, cx))
        });
        if status == Some(Err(RemoteFault::DuplicateMachine)) { return Err(RemoteFault::DuplicateMachine) }
        let reachable = status == Some(Ok(crate::machines::Status::Ready));
        let plan = remote::plan_remote(&people, id, &self.config.machines, reachable)?;
        if self.config.agent_menu.is_hidden(&plan.start_id()?) { return Err(RemoteFault::UnavailableAgent) }
        Ok(plan)
    }

    pub(in crate::workspace) fn open_remote_bot(&mut self, id: &AssistantId, cx: &mut Context<Self>) -> Result<RemotePlan, RemoteFault> {
        let result = if self.machine.is_some() { Err(RemoteFault::Offline) } else { self.remote_plan(id, cx) };
        let plan = result.inspect_err(|&fault| {
            if matches!(fault, RemoteFault::LocalOnlyBot | RemoteFault::Paused | RemoteFault::InvalidModel | RemoteFault::UnavailableAgent) {
                return self.notice_error(fault.to_string(), cx);
            }
            // Sidebar events have no Window parameter. Open the recovery menu after the click has closed its menu.
            let Some(handle) = cx.active_window() else { return self.notice_error(fault.to_string(), cx) };
            let owner = cx.weak_entity();
            let id = id.clone();
            cx.defer(move |cx| {
                if cx.active_window() != Some(handle) { return }
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = owner.update(cx, |this, cx| this.remote_recovery(id, fault, window, cx));
                });
            });
        })?;
        let tile = plan.start_id()?;
        let request = Rc::new(plan.clone());
        self.assistants.remote_starts.push_back((tile.clone(), request.clone()));
        cx.emit(WorkspaceEvent::StartOnComputer {
            computer: plan.machine_name.clone(), id: tile, folder: Some(PathBuf::from(&plan.remote_cwd)), words: String::new(),
        });
        // A window without a shell subscriber must never lend this plan to a later start.
        let owner = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = owner.update(cx, |this, _| this.assistants.remote_starts.retain(|(_, plan)| !Rc::ptr_eq(plan, &request)));
        });
        Ok(plan)
    }

    /// The public event still carries a catalogue choice and an empty draft. Keep
    /// the bot's identity and model on this side of the session protocol.
    pub(crate) fn take_remote_bot_start(&mut self, computer: &str, id: &str, folder: Option<&Path>, words: &str) -> Option<RemotePlan> {
        let starts = &mut self.assistants.remote_starts;
        let (tile, plan) = starts.front()?;
        if !words.is_empty() || computer != plan.machine_name || id != tile || folder?.as_os_str() != plan.remote_cwd.as_str() {
            return None;
        }
        starts.pop_front().map(|(_, plan)| Rc::unwrap_or_clone(plan))
    }

    pub(super) fn retry_remote_bot(&mut self, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_none() {
            let _ = self.open_remote_bot(id, cx);
            return;
        }
        match self.remote_plan(id, cx) {
            Ok(plan) if self.machine.as_deref() == Some(plan.machine_name.as_str()) => self.start_remote_bot(plan, window, cx),
            Ok(_) => self.notice_error(tr!("Reopen this Thread from its assistant and check Project access."), cx),
            Err(fault) => self.remote_recovery(id.clone(), fault, window, cx),
        }
    }

    pub(super) fn check_remote_plan(&self, plan: &RemotePlan, cx: &gpui_kit::App) -> Result<(), RemoteFault> {
        if self.machine.as_deref() != Some(plan.machine_name.as_str()) { return Err(RemoteFault::ChangedGrant) }
        match self.remote_plan(&plan.assistant_id, cx) {
            Ok(now) if &now == plan => Ok(()),
            Err(fault @ (RemoteFault::Offline | RemoteFault::DuplicateMachine | RemoteFault::Paused)) => Err(fault),
            _ => Err(RemoteFault::ChangedGrant),
        }
    }

    /// The chip can go down and back up while the server is answering. Once invalidated, a
    /// request cannot become live again, even if the same host and server answer after reconnect.
    fn watch_remote_start(&self, plan: RemotePlan, cx: &mut Context<Self>) -> (Rc<Cell<Option<RemoteFault>>>, Subscription) {
        let cancelled = Rc::new(Cell::new(None));
        let flag = cancelled.clone();
        let watch = cx.observe(&self.machines, move |this, _, cx| {
            if flag.get().is_none() {
                flag.set(this.check_remote_plan(&plan, cx).err());
            }
        });
        (cancelled, watch)
    }

    /// Consume every paired event, including an expired one: returning it to the ordinary
    /// StartOnComputer path would queue a generic Thread when the Computer comes back.
    pub(crate) fn start_remote_bot(&mut self, plan: RemotePlan, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(fault) = self.check_remote_plan(&plan, cx) {
            return self.remote_recovery(plan.assistant_id, fault, window, cx);
        }
        let Some(far) = self.far.clone().filter(|far| far.host() == plan.host
            && matches!(self.session.condition(), crate::session::Condition::Up) && !self.session.is_quiet()) else {
            return self.remote_recovery(plan.assistant_id, RemoteFault::Offline, window, cx);
        };
        let server = self.session.server_id();
        // The session records a return before the UI hears the corresponding chip updates.
        let connected = crate::returns::back_for(&plan.machine_name);
        let asking = far.clone();
        let folder = plan.folder_question();
        let (cancelled, watch) = self.watch_remote_start(plan.clone(), cx);
        cx.spawn_in(window, async move |this, cx| {
            let replies = cx.background_executor().spawn(async move {
                asking.ask_all(vec![Question::Askers, Question::Home, folder])
            }).await;
            drop(watch);
            let _ = this.update_in(cx, |this, window, cx| {
                if cancelled.get().is_some() || this.session.server_id() != server
                    || crate::returns::back_for(&plan.machine_name) != connected
                    || !matches!(this.session.condition(), crate::session::Condition::Up) || this.session.is_quiet()
                    || !this.far.as_ref().is_some_and(|now| Arc::ptr_eq(now, &far))
                {
                    return this.remote_recovery(plan.assistant_id, cancelled.get().unwrap_or(RemoteFault::Offline), window, cx);
                }
                let id = plan.assistant_id.clone();
                if let Err(fault) = this.finish_remote_bot(plan, &replies, window, cx) {
                    this.remote_recovery(id, fault, window, cx);
                }
            });
        }).detach();
    }

    fn finish_remote_bot(&mut self, plan: RemotePlan, replies: &[Result<crate::far::Told, String>],
        window: &mut Window, cx: &mut Context<Self>) -> Result<(), RemoteFault>
    {
        self.check_remote_plan(&plan, cx)?;
        let [Ok(programs), Ok(home), Ok(folder)] = replies else { return Err(RemoteFault::Offline) };
        plan.check_folder(folder)?;
        let (entry, line) = plan.launch_args()?;
        let found = programs.found.as_ref().ok_or(RemoteFault::UnavailableAgent)?;
        if !found.contains(&entry.needs) || entry.command.first().is_none_or(|cmd| !found.contains(cmd)) {
            return Err(RemoteFault::MissingProgram);
        }
        // No local assistant id, tools, pending extra folders or warm adapter crosses the connection.
        let line = super::assistant_toolbox::access::without_tools(line).ok_or(RemoteFault::UnavailableAgent)?;
        let extra = std::mem::take(&mut self.added_folders);
        let pane = self.cold_bot_pane(|this| this.start_thread_tab(Some(PathBuf::from(&plan.remote_cwd)), &entry, line, window, cx));
        self.added_folders = extra;
        let pane = pane.ok_or(RemoteFault::UnavailableAgent)?;
        let held = self.panes.get(&pane).ok_or(RemoteFault::UnavailableAgent)?;
        let chat = held.chat.clone().ok_or(RemoteFault::UnavailableAgent)?;
        let terminal = held.terminal.downgrade();
        let home = home.home.as_deref().map(PathBuf::from);
        let store = self.assistants.store.clone();
        self.track_remote_files(pane, plan.clone(), window, cx);
        let preview = plan.standing_prompt(&store, &store.read());
        chat.update(cx, |chat, _| {
            chat.set_standing_source(Rc::new(move |cx, dispatch| {
                let terminal = terminal.upgrade()?;
                let terminal = terminal.read(cx);
                if !Self::assistant_agent_matches(terminal, &plan.agent)
                    || terminal.chat()?.folder_in(home.as_deref())?.as_os_str() != plan.remote_cwd.as_str() { return None }
                let words = if dispatch { plan.standing_prompt(&store, &store.read()) } else { preview.clone() };
                (!words.is_empty()).then_some(crate::chat_ui::StandingNote { words, profile: None, sent: None })
            }));
        });
        Ok(())
    }

    /// A press on the line of an assistant, or a pick in the list: what `assistant_act` decided is done. What is said back is what happened.
    pub(super) fn talk_to_assistant(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> Said {
        if self.machine.is_none() && let Some(key) = AssistantId::parse(id)
            && self.assistants.store.read().get(&key).is_some_and(|one| one.is_active() && !one.host.is_empty())
        {
            return match self.open_remote_bot(&key, cx) {
                Ok(_) => Said::Shown,
                Err(fault) => Said::Refused(fault.to_string()),
            };
        }
        let act = self.assistant_act(id, cx);
        self.assistant_do(act, window, cx)
    }

    /// Does what a press came to.
    pub(super) fn assistant_do(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) -> Said {
        match act {
            Act::Back => {
                // Where the person had gone on into the conversation, the press brings the page back, which is where they began: the press is spent. Where the page is up it goes back to the place before it.
                if !self.space_brought_back(cx) {
                    self.nav_go(false, window, cx);
                }
                Said::Went
            }
            Act::Front(pane) => {
                let said = self.go_to_pane(pane, window, cx);
                if matches!(said, Said::Went) {
                    if let Some(waiting) = self.assistants.pending.iter_mut().find(|waiting| waiting.pane == pane) {
                        waiting.retry = None;
                        self.assistant_thread_told(pane, cx);
                    } else if let Some(Of { assistant, binding: Some(binding), .. }) = self.tie_of_pane(pane, &self.assistants.store.read(), cx) {
                        self.assistant_visited(&assistant, &binding, cx);
                    }
                    self.revisit_delegations(pane, window, cx);
                    // A press on the row of an assistant opens its page, not the conversation (`assistant_space.rs`).
                    self.space_show(pane, cx);
                }
                said
            }
            Act::Restore { id, revision } => {
                if self.restore_assistant(&id, revision, cx) {
                    self.ask_restore_name(&id, revision, "", window, cx);
                }
                Said::Shown
            }
            Act::Allow(id) => {
                // It has no Project to work in: a card over the line that was pressed asks which one, and its Thread opens once the person has allowed it. The sheet that changes it is not opened: the
                // person asked for the conversation and not for a change. The card offers a personal assistant a folder of its own beside the Projects, so that a person who allows none still gets the
                // conversation. Where the window lists no Project there is nothing to choose: it works in a folder of its own then, as one that was made with no Project does, and its Thread opens there.
                // Where that folder cannot be made, what is said is why: no Project is asked for, for none is what is wrong, and the next press is the retry, of the same assistant.
                let anchor = self.assistants.asked_at.take();
                if self.open_assistant_allow(id.clone(), anchor, window, cx) {
                    Said::Shown
                } else {
                    match self.assistant_settle_home(&id) {
                        Ok(true) => match self.assistant_act(id.as_str(), cx) {
                            Act::Allow(_) => self.assistant_cannot(tr!("No Project yet: open a folder first").to_string(), cx),
                            act => self.assistant_do(act, window, cx),
                        },
                        Ok(false) => self.assistant_cannot(tr!("No Project yet: open a folder first").to_string(), cx),
                        Err(fault) => {
                            let name = self.assistants.store.read().get(&id).map(|one| one.name.clone()).unwrap_or_default();
                            let words = match &fault {
                                crate::assistants::Fault::Home(why) => tr_f!("{name}'s own folder could not be made: {why}", name = name, why = why),
                                other => format!("{name}: {}", super::assistant_sheet::fault_words(other)),
                            };
                            self.assistant_cannot(words, cx)
                        }
                    }
                }
            }
            Act::Repair { words, id, next, key } => {
                let said = self.assistant_cannot(words, cx);
                self.assistant_repair(&id, next, &key, window, cx);
                said
            }
            Act::Refuse(words) => self.assistant_cannot(words, cx),
            Act::Resume { id, binding, name, model, past, line } => {
                let blank = self.blank_tab_in_front(cx);
                let Some(line) = super::assistant_toolbox::access::resume(id.as_str(), model.as_deref(), &past, line) else {
                    return self.assistant_cannot(tr!("The assistant tool restrictions did not take effect").to_string(), cx);
                };
                match self.resume_bot(&id, &binding, &past, line, window, cx) {
                    Some(pane) => {
                        self.assistant_visited(&id, &binding, cx);
                        self.space_show(pane, cx);
                        self.let_blank_tab_go(blank, window, cx);
                        Said::Opened
                    }
                    None => self.assistant_cannot(tr_f!("{name} could not be opened", name = name), cx),
                }
            }
            Act::Begin { name, id, entry, line, cleared, talks } => {
                let blank = self.blank_tab_in_front(cx);
                let Some(line) = super::assistant_toolbox::access::launch(id.as_str(), line) else {
                    return self.assistant_cannot(tr!("The assistant tool restrictions did not take effect").to_string(), cx);
                };
                match self.begin_bot(&id, &cleared, &talks, None, &entry, line, None, window, cx) {
                    Some(pane) => {
                        self.space_show(pane, cx);
                        self.let_blank_tab_go(blank, window, cx);
                        Said::Opened
                    }
                    None => self.assistant_cannot(tr_f!("{name} could not be opened", name = name), cx),
                }
            }
        }
    }

    pub(super) fn assistant_visited(&mut self, id: &AssistantId, binding: &BindingId, cx: &mut Context<Self>) {
        if let Err(fault) = opening::visited(&self.assistants.store, id, binding) {
            self.say_here(fault.to_string(), true, cx);
        } else {
            self.assistants.forget();
        }
    }

    /// The catalogue's entry for the agent with this card key, that a Thread can be started with.
    pub(super) fn assistant_entry(&self, key: &str) -> Option<catalogue::Entry> {
        let vendor = vendors::by_key(key).filter(|id| id.spec().key == key)?;
        let merged = catalogue::merged(&self.config);
        let mut entry = merged.entries.iter().find(|entry| entry.kind == EntryKind::Acp && vendors::by_name(&entry.name) == Some(vendor) && self.standing_in_window(entry).can_start()).cloned()?;
        // A bot opens the pane in the folder it has checked, including the
        // Worktree for an edit. A default for ordinary Threads must not send
        // the adapter to a different Project after the pane has opened.
        entry.cwd = None;
        Some(entry)
    }

    /// The tab in front where it was made for nothing yet (a page that nobody answered, or a Thread that has said nothing and has nothing written in its field), by its id: an assistant's Thread
    /// takes its place, so that making an assistant or opening one from a window that has only that tab leaves no empty tab behind (`untouched_tab_of`). A tab with a draft is never one, and neither
    /// is the Thread of an assistant, which was opened on purpose even when nothing has been said in it yet: the next assistant's Thread opens beside it.
    fn blank_tab_in_front(&self, cx: &gpui_kit::App) -> Option<u64> {
        let pane = self.tabs.get(self.active)?.focused;
        if self.focused_room(cx).is_some() || self.assistant_of_pane(pane, &self.assistants_seen().snapshot, cx).is_some() {
            return None;
        }
        let ix = self.untouched_tab_of(pane, cx)?;
        self.tabs.get(ix).map(|tab| tab.id)
    }

    /// The blank tab that stood in front goes once the assistant's Thread is open in a tab of its own; the tab that is in front now, which is that Thread, is never the one that goes.
    fn let_blank_tab_go(&mut self, blank: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = blank else { return };
        if self.tabs.get(self.active).is_some_and(|tab| tab.id == id) {
            return;
        }
        if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
            self.close_tab_for_good(ix, window, cx);
        }
    }

    /// Capture the source before replace_pane removes it. A target supplied by
    /// the card is never sufficient evidence of ownership.
    pub(super) fn assistant_resume_source(&self, pane: PaneId, session: Option<&str>, target: Option<&str>, cx: &gpui_kit::App) -> Option<Pending> {
        if self.machine.is_some() || (target.is_some() && target != session) { return None }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        if session.is_some() && terminal.session() != session { return None }
        let snapshot = self.assistants.store.read();
        if let Some(waiting) = self.assistants.pending.iter().find(|item| item.pane == pane) {
            let one = snapshot.get(&waiting.id)?;
            let before_hello = terminal.chat().is_none_or(|log| log.session.is_none())
                && terminal.resumed_from() == session && session.is_some()
                && matches!(&waiting.resume, Some(ResumeSession::Known(id)) if Some(id.as_str()) == session);
            if (!waiting.accepts(terminal) && !before_hello) || !waiting.still_holds(one)
                || one.check_use("", &waiting.cleared.folder).ok()? != waiting.cleared
                || matches!(&waiting.resume, Some(ResumeSession::Known(expected)) if session.is_some() && session != Some(expected.as_str()))
            {
                return None;
            }
            return Some(waiting.clone());
        }
        let tie = self.tie_of_pane(pane, &snapshot, cx)?;
        let one = snapshot.get(&tie.assistant)?;
        let cleared = one.check_use("", &terminal.chat()?.folder()?).ok()?;
        let parent = tie.binding?;
        let who = Identity { host: tie.host, agent: tie.agent, account: tie.account };
        let source = snapshot.binding_for_use(&tie.assistant, &parent, &who, &cleared.project).ok()?;
        // The ended card may omit the id even though the old pane reported it.
        if source.conversation.as_deref() != terminal.session() { return None }
        Some(Pending {
            parent: Some(Parent { id: parent, picked: None }),
            resume: Some(target.map_or(ResumeSession::Unwritten, |id| ResumeSession::Known(id.to_owned()))),
            retry: None,
            pane, id: tie.assistant, cleared, who,
        })
    }

    /// Commit the handoff only after the replacement succeeded. Until Hello,
    /// keep the composer away from both the plain pane key and saved sessions.
    pub(super) fn assistant_resume_into(&mut self, old: PaneId, new: PaneId, source: Option<Pending>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut waiting) = source.filter(|item| item.pane == old) else { return };
        let Some(pane) = self.panes.get(&new) else { return };
        if self.machine.is_some() { return }
        let terminal = pane.terminal.clone();
        // An in-place retry replaces the pane before its first deferred
        // frame. Keep the existing draft handoff until Hello confirms it.
        if !terminal.read(cx).has_started() {
            let snapshot = self.assistants.store.read();
            let Some(one) = snapshot.get(&waiting.id).filter(|one| waiting.still_holds(one)) else {
                terminal.update(cx, |terminal, _| terminal.hold_for_switch_lookup());
                self.say_here(tr!("Check the assistant's agent and Project, then try again.").to_owned(), true, cx);
                return;
            };
            let resume = waiting.parent.as_ref().map(|p| p.id.clone()).filter(|_| matches!(waiting.resume, Some(ResumeSession::Known(_))));
            let Some(seat) = waiting.seat(one) else {
                terminal.update(cx, |terminal, _| terminal.hold_for_switch_lookup());
                self.say_here(tr!("Check the assistant's agent and Project, then try again.").to_owned(), true, cx);
                return;
            };
            let picked = waiting.parent.as_ref().and_then(|p| p.picked.clone());
            self.hold_bot(new, &waiting.id, &seat, waiting.cleared.clone(), resume, picked, window, cx);
        }
        if self.assistant_waits_for_tie(new) { return }
        terminal.update(cx, |terminal, _| terminal.defer_assistant_scope());
        waiting.pane = new;
        waiting.retry = None;
        self.assistants.pending.retain(|item| item.pane != old);
        self.assistants.pending.push(waiting);
        self.assistant_thread_told(new, cx);
        if !self.assistant_waits_for_tie(new) {
            self.recover_assistant_draft(new, window, cx);
        }
    }

    /// A Thread said something: where it was begun for an assistant and its agent has said its conversation, the assistant is tied to it, once. The same Thread saying it again changes nothing, and a
    /// Thread that was not begun for an assistant is not looked at beyond this one question.
    pub(super) fn assistant_thread_told(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some(at) = self.assistants.pending.iter().position(|waiting| waiting.pane == pane) else { return };
        let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.read(cx)) else { return };
        let Some(session) = terminal.session().map(str::to_string) else { return };
        let waiting = &self.assistants.pending[at];
        if self.machine.is_some() || !waiting.accepts(terminal) || waiting.retry.as_deref() == Some(session.as_str()) {
            return;
        }
        let Some(folder) = terminal.chat().and_then(|log| log.folder()) else { return };
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(&waiting.id).filter(|one| waiting.still_holds(one)) else { return };
        // A provider can report its initial folder before the requested Project. A later
        // Hello with the same id must be allowed to complete that launch.
        let in_project = one.check_use("", &folder).is_ok_and(|clear| clear.project == waiting.cleared.project);
        let holder = snapshot.sole_holder_of(&session);
        if let (Some(parent), Some(resume)) = (&waiting.parent, &waiting.resume) {
            let parent = &parent.id;
            use super::assistant_space::{Return, destination};
            let Ok(source) = snapshot.binding_for_use(&waiting.id, parent, &waiting.who, &waiting.cleared.project) else { return };
            if !crate::assistants::reopen::eligible(&snapshot, &waiting.id, source) || !in_project { return }
            let original = holder.is_some_and(|(owner, tie)| owner.id == waiting.id && &tie.id == parent);
            let claimed = !original && snapshot.all().iter().flat_map(|one| &one.bindings)
                .any(|tie| tie.conversation.as_deref() == Some(session.as_str()));
            let busy = claimed || !self.single_local_session(&session, true, cx);
            let expected = match resume {
                ResumeSession::Known(id) => Some(id.as_str()),
                ResumeSession::Unwritten => None,
            };
            match destination(expected, &session, original, busy) {
                Return::Wait => return,
                Return::Existing => {
                    self.assistants.pending.remove(at);
                    self.assistants.forget();
                    cx.notify();
                    return;
                }
                Return::Fresh => {}
            }
        }
        let owned = holder.is_some()
            || snapshot.owner_of_conversation("", &waiting.who.agent, &session).is_some()
            || self.assistant_holder(&session, &waiting.who.agent, cx) != Ok(None);
        match attachment(in_project, owned) {
            Attachment::WaitForFolder => return,
            Attachment::Conflict => {
                self.assistants.pending[at].retry = Some(session);
                return;
            }
            Attachment::Save => {}
        }
        let saved = match &waiting.parent {
            Some(Parent { picked: Some(choice), .. }) => opening::save_side(&self.assistants.store, choice, &waiting.cleared, &waiting.who, &session),
            Some(parent) => opening::save_session(&self.assistants.store, &waiting.id, &waiting.cleared, &waiting.who, &session, Some(&parent.id)),
            None => opening::remember(&self.assistants.store, &waiting.id, &waiting.cleared, &waiting.who, &session),
        };
        // A failed attachment must not turn this pane into the other assistant's Thread. Retry on an explicit return or a different conversation, never on every streamed update.
        match saved {
            Ok(binding) => {
                let launch = self.assistants.pending.remove(at);
                self.assistants.branches.attached(launch.id.as_str(), pane, binding.as_str());
                self.assistants.forget();
                cx.notify();
            }
            Err(fault) => {
                self.assistants.pending[at].retry = Some(session);
                self.say_here(tr_f!("The assistant could not be tied to this Thread: {fault}", fault = fault.to_string()), true, cx);
            }
        }
    }

    pub(super) fn assistant_launch_line(&self, entry: &catalogue::Entry, talks: &Seat) -> String {
        match talks.model.as_deref() {
            Some(model) => entry.start_line_with_model(model),
            None => entry.start_line_with_starts(&self.config),
        }
    }

    /// The product alone cannot identify a configured ACP adapter. Resolve the same
    /// entry and folder as the original assistant before replacing its conversation.
    pub(super) fn assistant_restart_target(&self, pane: PaneId) -> Option<(String, std::path::PathBuf)> {
        let pending = self.assistants.pending.iter().find(|one| one.pane == pane)?;
        let snapshot = self.assistants.store.read();
        let one = snapshot.get(&pending.id).filter(|one| one.is_active())?;
        let talks = &pending.seat(one)?;
        let cleared = one.check_use(&pending.who.host, &pending.cleared.folder).ok()?;
        if !pending.still_holds(one) || cleared != pending.cleared {
            return None;
        }
        let entry = self.assistant_entry(&talks.agent)?;
        Some((super::assistant_toolbox::access::launch(one.id.as_str(), self.assistant_launch_line(&entry, talks))?, cleared.folder))
    }

    /// Only the explicit new conversation with the same agent inherits a pending attachment.
    pub(super) fn assistant_restart_in(&mut self, old: PaneId, new: PaneId) {
        if let Some(waiting) = self.assistants.pending.iter_mut().find(|waiting| waiting.pane == old) {
            waiting.pane = new;
            waiting.resume = None;
            waiting.retry = None;
        }
    }

    /// A Thread of an assistant was asked to begin a new conversation (`ChatEvent::NewChat`: the agent could not go back to the one it had): the tie to the old one ends, so that the next
    /// opening begins a new conversation and ties to it. The old conversation is not touched, and nothing of it is carried over.
    pub(super) fn assistant_thread_left(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let snapshot = self.assistants.store.read();
        let Some(Of { assistant, project, binding: Some(binding), .. }) = self.tie_of_pane(pane, &snapshot, cx) else { return };
        let Some(one) = snapshot.get(&assistant) else { return };
        // Use the verified chat folder. The shell can still name the previous Project.
        let Some(folder) = self.panes.get(&pane).and_then(|pane| pane.terminal.read(cx).chat()?.folder()) else { return };
        let Ok(cleared) = one.check_use("", &folder) else { return };
        if cleared.project != project { return }
        if let Err(fault) = opening::start_over(&self.assistants.store, &one.id, &binding) {
            self.say_here(fault.to_string(), true, cx);
            return;
        }
        // The conversation that this pane begins next is the assistant's, once the agent names it.
        let who = Identity { host: String::new(), agent: one.seat_for(Part::Talks).agent.clone(), account: String::new() };
        self.assistants.pending.push(Pending { resume: None, parent: None, retry: None, pane, id: one.id.clone(), cleared, who });
        self.assistants.forget();
        cx.notify();
    }

    /// The one thing to do about an agent that cannot be used, as a press on the line's repair says it: the agent's own page of Settings for what is installed, signed in or mended, and the sheet
    /// for the choice of another agent or model.
    pub(super) fn assistant_repair(&mut self, id: &AssistantId, next: Next, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match (next, vendors::by_key(key)) {
            (Next::Install | Next::SignIn | Next::TurnOn | Next::Repair, Some(vendor)) => cx.emit(WorkspaceEvent::AgentSettings(vendor)),
            _ => self.open_assistant_sheet(Some(id.clone()), window, cx),
        }
    }

    /// Puts the assistant away: it is kept whole and is out of the lines and the list until it is brought back. The conversations are not touched.
    pub(super) fn archive_assistant(&mut self, id: &AssistantId, seen: u64, cx: &mut Context<Self>) {
        // Keep the task controls reachable until a live or uncertain attempt settles.
        use crate::assistant_tasks::phase::Phase;
        let tasks = self.delegate.stores.tasks.read();
        if tasks.all().iter().any(|op| {
            &op.owner == id && (matches!(op.phase, Phase::Running | Phase::NeedsAnswer | Phase::Uncertain)
                || (op.phase == Phase::Waiting && op.start.is_some()))
        }) {
            self.say_here(tr!("Stop or resolve this assistant’s running task before archiving.").to_string(), true, cx);
            return;
        }
        match self.assistants.store.archive(id, seen) {
            Ok(()) => {
                // What waited for its yes goes with it: nothing stands for a handoff of an assistant that is put away.
                self.delegate_withdraw_lost(cx);
                // And what its decisions said in a hand-off that its agent has not read yet.
                self.mend_waiting_hand_offs();
                self.say_plain_here(tr!("Put away: it is kept, and can be brought back from the list of the assistants that were put away").to_string(), cx);
            }
            Err(fault) => self.say_here(fault.to_string(), true, cx),
        }
        self.assistants.forget();
        cx.notify();
    }

    /// Only a name conflict needs a second step. A stale selection must be picked again.
    pub(super) fn restore_assistant(&mut self, id: &AssistantId, seen: u64, cx: &mut Context<Self>) -> bool {
        self.try_restore_assistant(id, seen, None, cx)
    }

    fn try_restore_assistant(&mut self, id: &AssistantId, seen: u64, name: Option<&str>, cx: &mut Context<Self>) -> bool {
        use crate::assistants::Fault;
        let result = self.assistants.store.restore(id, seen, name);
        let retry = matches!(&result, Err(Fault::NameTaken { .. } | Fault::NameWasUsed { .. } | Fault::Name(_)));
        match result {
            Ok(()) => {
                self.mend_waiting_hand_offs();
                // The lines under its results that were held back while it was put away are looked at anew.
                self.delegate_hold_lines(cx);
                self.say_plain_here(tr!("Restored and paused. Review settings before turning the assistant on.").to_string(), cx)
            }
            Err(fault) => self.say_here(fault.to_string(), true, cx),
        }
        self.assistants.forget();
        cx.notify();
        retry
    }

    fn ask_restore_name(&mut self, id: &AssistantId, seen: u64, preset: &str, window: &mut Window, cx: &mut Context<Self>) {
        let look = self.assistants_seen();
        let Some(one) = look.away.iter().find(|one| &one.id == id && one.revision == seen) else { return };
        let ask = crate::palette::Ask {
            what: RESTORE_NAME,
            state: format!("{}:{seen}", id.as_str()),
            hint: tr_f!("Choose a new name to restore {name}", name = one.name.as_str()),
            preset: preset.to_owned(),
        };
        let theme = self.theme;
        let palette = cx.new(|cx| crate::palette::Palette::asking_name(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    pub(super) fn assistant_restore_answered(
        &mut self, what: &str, state: &str, text: &str, window: &mut Window, cx: &mut Context<Self>,
    ) -> bool {
        if what != RESTORE_NAME {
            return false;
        }
        // Never resolve the answer by display name or upgrade the revision on retry.
        let look = self.assistants_seen();
        let target = state.split_once(':').and_then(|(raw, revision)| {
            let seen = revision.parse::<u64>().ok()?;
            look.away.iter().find(|one| one.id.as_str() == raw && one.revision == seen)
        });
        if self.machine.is_none() && let Some(one) = target {
            if self.try_restore_assistant(&one.id, one.revision, Some(text), cx) {
                self.ask_restore_name(&one.id, one.revision, text, window, cx);
            }
        } else {
            self.say_here(tr!("That assistant is not there any more").to_string(), true, cx);
        }
        true
    }
}

#[cfg(test)]
#[path = "assistant_repeated_session_tests.rs"]
mod repeated_session_tests;

#[cfg(test)]
mod resume_tests {
    use super::*;
    use super::super::assistants_tests::{claude_thread, project_folder, scene, tie, with};
    use crate::testkit::assistants::of_project;
    use crate::wire::AgentState;
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn typing_and_changing_the_provider_before_install_keeps_the_draft_and_starts_only_the_replacement(cx: &mut TestAppContext) {
        use super::super::assistants_tests::found_agents;
        use crate::assistant_skills::{home::Home, manifest::Mode};
        use crate::assistants::lifecycle::Edit;
        let _no_programs = super::super::profile_tab::NoProgramsOnPath::new();
        let (opened, store) = scene(cx, "skills-before-launch", &[(71293, "ordinary")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude", "codex"]);
        let root = project_folder("skills-before-launch");
        let id = store.create(of_project("Reader", &root.to_string_lossy())).unwrap();
        let source = Home::new(&store, &id, "Reader");
        source.save("review", "old").unwrap();
        let dir = root.join(".codex/skills");
        source.sync(&dir, Mode::Copy).unwrap();
        source.save("review", "latest").unwrap();
        // Keep both background completions out of the window until the
        // draft and the new seat are in place.
        let (former, pane) = with(cx, handle, &ws, |ws, window, cx| {
            assert!(matches!(ws.talk_to_assistant(id.as_str(), window, cx), Said::Opened));
            let original = ws.tabs[ws.active].focused;
            let former = ws.panes[&original].terminal.clone();
            assert!(!former.read(cx).has_started());
            let chat = ws.panes[&original].chat.clone().unwrap();
            chat.update(cx, |chat, cx| chat.add_text("unsent", window, cx));
            let revision = store.read().get(&id).unwrap().revision;
            store.edit(&id, revision, Edit { talks: Some(crate::testkit::assistants::seat("codex")), ..Edit::default() }).unwrap();
            ws.assistants.forget();
            ws.refresh_bot_launches(&id, window, cx);
            let pane = ws.tabs[ws.active].focused;
            assert_ne!(pane, original);
            assert!(!ws.panes[&pane].terminal.read(cx).has_started());
            (former, pane)
        });
        cx.run_until_parked();
        ws.read_with(cx, |ws, cx| {
            assert!(!former.read(cx).has_started());
            let held = &ws.panes[&pane];
            assert!(held.terminal.read(cx).has_started());
            assert_eq!(held.chat.as_ref().unwrap().read(cx).draft(cx), "unsent");
            assert_eq!(std::fs::read_to_string(dir.join("review/SKILL.md")).unwrap(), "latest");
        });
    }

    #[gpui_kit::test]
    fn splitting_a_bot_never_adds_a_no_project_thread(cx: &mut TestAppContext) {
        use super::super::assistants_tests::{boxes, changed, found_agents};
        let (opened, store) = scene(cx, "bot-split", &[(71281, "bot"), (71282, "ordinary")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("bot-split");
        let owner = store.create(of_project("aaa", &root.to_string_lossy())).unwrap();
        tie(&store, &owner, &root, "claude", "bot-split");
        claude_thread(cx, &ws, 71281, &root, "bot-split", AgentState::Done);
        with(cx, handle, &ws, |ws, window, cx| {
            ws.chat_changed(71281, window, cx);
            ws.select_tab_at(0, window, cx);
        });
        changed(cx, &ws);
        let check = |cx: &mut TestAppContext| {
            let rows = boxes(cx, handle, &ws);
            assert!(rows.contains_key("side-assistant-aaa"));
            assert!(!rows.contains_key("side-tab-0"));
            assert!(rows.contains_key("side-tab-1"));
        };
        check(cx);
        let extra = with(cx, handle, &ws, |ws, window, cx| {
            ws.split(Axis::Columns, window, cx);
            ws.session.unregister(ws.tabs[0].focused);
            assert_eq!(ws.tabs[0].root.leaves().len(), 2);
            ws.tabs[0].focused
        });
        assert_ne!(extra, 71281);
        check(cx);
        with(cx, handle, &ws, |ws, window, cx| {
            let act = ws.assistant_act(owner.as_str(), cx);
            assert!(matches!(act, Act::Front(71281)));
            ws.assistant_do(act, window, cx);
            assert_eq!(ws.tabs[0].focused, 71281);
            ws.close_pane_by_id(extra, window, cx);
            assert_eq!(ws.tabs[0].root.leaves(), [71281]);
        });
        check(cx);
    }

    #[gpui_kit::test]
    fn replacement_waits_for_the_source_and_preserves_history_on_a_fresh_start(cx: &mut TestAppContext) {
        let (opened, store) = scene(cx, "replacement-owner", &[(9411, "source"), (9412, "replacement"), (9413, "retry")]);
        let (_guard, handle, ws, _clock) = opened;
        let root = project_folder("replacement-owner");
        let other = project_folder("replacement-other");
        let owner = store.create(of_project("Jun", &root.to_string_lossy())).unwrap();
        let neighbour = store.create(of_project("Sal", &root.to_string_lossy())).unwrap();
        let agent = store.read().get(&owner).unwrap().seat_for(Part::Talks).agent.clone();
        tie(&store, &owner, &root, &agent, "river");
        tie(&store, &neighbour, &root, &agent, "forest");
        claude_thread(cx, &ws, 9411, &root, "river", AgentState::Working);
        with(cx, handle, &ws, |ws, window, cx| {
            assert!(ws.assistant_resume_source(9411, Some("river"), Some("forest"), cx).is_none());
            assert!(ws.begin_resume(9411, Some("river"), Some("river"), window, cx, |_, _, _| None).is_none());
            assert_eq!(ws.assistant_of_pane(9411, &store.read(), cx), Some(owner.clone()));
            ws.begin_resume(9411, Some("river"), Some("river"), window, cx, |_, _, _| Some(9412)).unwrap();
            assert!(ws.assistant_waits_for_tie(9412));
        });
        // The old holder still exists. Even the right report must wait.
        claude_thread(cx, &ws, 9412, &root, "river", AgentState::Working);
        with(cx, handle, &ws, |ws, _, cx| {
            ws.assistant_thread_told(9412, cx);
            assert!(ws.assistant_waits_for_tie(9412));
        });
        claude_thread(cx, &ws, 9411, &root, "unrelated", AgentState::Working);
        for (folder, session) in [(&root, "forest"), (&other, "river"), (&root, "river")] {
            claude_thread(cx, &ws, 9412, folder, session, AgentState::Working);
            with(cx, handle, &ws, |ws, _, cx| {
                ws.assistant_thread_told(9412, cx);
                let expected = (folder == &root && session == "river").then_some(owner.clone());
                assert_eq!(ws.assistant_of_pane(9412, &store.read(), cx), expected);
                let project = store.read().get(&owner).unwrap().check_use("", &root).unwrap().project;
                let scope = format!("{}:{}", owner.as_str(), project.as_str());
                assert_eq!(ws.draft_scope_of(9412, cx), expected.map(|_| scope));
            });
        }
        with(cx, handle, &ws, |ws, window, cx| {
            ws.begin_resume(9412, None, None, window, cx, |_, _, _| Some(9413)).unwrap();
        });
        claude_thread(cx, &ws, 9413, &root, "lake", AgentState::Working);
        with(cx, handle, &ws, |ws, _, cx| {
            ws.assistant_thread_told(9413, cx);
            ws.assistant_thread_told(9413, cx);
            let snapshot = store.read();
            assert_eq!(ws.assistant_of_pane(9413, &snapshot, cx), Some(owner.clone()));
            assert_eq!(snapshot.sole_holder_of("river").unwrap().0.id, owner);
            assert_eq!(snapshot.sole_holder_of("forest").unwrap().0.id, neighbour);
            assert_ne!(snapshot.sole_holder_of("lake").unwrap().1.id, snapshot.sole_holder_of("river").unwrap().1.id);
        });
    }

    #[gpui_kit::test]
    fn a_retry_before_the_first_session_moves_the_launch_only_once(cx: &mut TestAppContext) {
        let (opened, store) = scene(cx, "replacement-before-hello", &[(9451, "start"), (9452, "retry"), (9453, "return")]);
        let (_guard, handle, ws, _clock) = opened;
        let root = project_folder("replacement-before-hello");
        let owner = store.create(of_project("Sol", &root.to_string_lossy())).unwrap();
        with(cx, handle, &ws, |ws, window, cx| {
            ws.wait_for_test_assistant(9451, owner.clone(), &root);
            assert!(ws.begin_resume(9451, None, None, window, cx, |_, _, _| None).is_none());
            assert!(ws.assistant_waits_for_tie(9451));
            for (from, to) in [(9451, 9452), (9452, 9453)] {
                ws.begin_resume(from, None, None, window, cx, |_, _, _| Some(to)).unwrap();
                assert!(!ws.assistant_waits_for_tie(from));
                assert!(ws.assistant_waits_for_tie(to));
            }
        });
        claude_thread(cx, &ws, 9453, &root, "delta", AgentState::Working);
        with(cx, handle, &ws, |ws, _, cx| {
            ws.assistant_thread_told(9453, cx);
            assert_eq!(ws.assistant_of_pane(9453, &store.read(), cx), Some(owner));
        });
    }
}

#[cfg(test)]
#[path = "assistant_remote_tests.rs"]
mod assistant_remote_tests;

//! Keep the conversation and its binding in the Thread. The Workspace owns bot settings.
use super::*;
use crate::assistant_space::{Go, Space, Tab as PageTab, View};
use std::rc::Rc;

#[cfg(test)]
use crate::assistant_space::{Chat, Item as Task, Stand};
#[cfg(test)]
mod active_work;
#[cfg(test)]
mod home_recovery_tests;
#[cfg(test)]
mod connections;
#[cfg(test)]
mod thread_status;
mod settings;
pub(crate) mod skills;
pub(crate) mod rules_panel;
mod starter;
mod transfer;
mod context;
pub(crate) use transfer::{Transfer, excerpt as transfer_excerpt};

const WORDS: f32 = 13.0;

/// What the window says of the page, for one Thread.
#[derive(Clone)]
pub struct Given {
    pub target: Option<assistant_command::Target>,
    /// What the page shows: none where the Thread did not ask for it, because the person is in the conversation and the page is not drawn (what it shows is read from the disk, and not for nothing).
    pub space: Option<Rc<Space>>,
    /// How the person left the page of this assistant the last time (kept by the window): taken once, when the Thread is first drawn.
    pub saved: View,
}

/// How the Thread asks the window for its page, and whether it wants what the page shows now: none for a Thread that is no assistant's.
pub type Source = Rc<dyn Fn(&App, bool) -> Option<Given>>;

/// What a press on the page asks of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// The tab, or the way (page or conversation), changed: the window keeps it for this assistant.
    Viewed(View),
    Skills { owner: String, request: u64, sync: bool, toggle: Option<(String, bool)> },
    Rules { owner: String, request: u64, revoke: Option<Box<crate::assistant_grants::rule_offer::StandingRuleSummary>> },
    DraftResult(Vec<Transfer>),
    StopTasks(Vec<String>),
    NewConversation,
    Edit,
    Agent,
    Project,
    Automations,
    Notifications,
    Avatar,
    Persona,
    Access,
    Files,
    ShareRole,
    Computer,
    Toolbox,
    Restart(assistant_command::Target, String),
    Manage(crate::vendors::VendorId, Option<crate::vendors::customize::Kind>),
    ReviewMemory,
    /// A line was pressed: the window reads the records again and goes where the line leads.
    Open(Go),
    /// The `...` of the head: the menu of the assistant, at the press.
    Menu(gpui_kit::Point<gpui_kit::Pixels>),
}

/// What this Thread keeps of its page.
#[derive(Default)]
pub(super) struct Shown {
    #[cfg(test)]
    store: Option<crate::assistants::store::Store>,
    pub(super) target: Option<assistant_command::Target>,
    owner: Option<String>,
    settings: std::rc::Weak<()>,
    skills: Option<skills::Skills>,
    request: u64,
    pub(super) search: Option<Entity<Field>>,
    recovery: starter::Recovery,
    given: bool,
    task_return: bool,
    result: bool,
    selection: Option<transfer::Selection>,
}

impl ChatView {
    /// Gives the Thread the window's answer to what its page shows. A Thread with none has no page.
    pub fn set_space_source(&mut self, source: Source) {
        self.space_source = Some(source);
    }

    pub(crate) fn set_message_search(&mut self, _source: Rc<dyn Fn(&[String], &App) -> Option<crate::assistant_space::messages::saved::Request>>) {
        // The Thread now owns search. Never mount a second search field.
    }

    pub(crate) fn show_history_message(&mut self, at: usize, cx: &mut Context<Self>) {
        self.reveal(at, cx);
    }

    pub(super) fn assistant_can_answer(&self, cx: &App) -> bool {
        self.assistant_access(None, cx)
    }

    pub(super) fn assistant_permits(&self, key: &str, cx: &App) -> bool {
        // A palette command can run inside a Workspace update. The page source reads that same
        // entity and consumes pending navigation. Use the bound terminal and last rendered owner
        // instead, but always read the current permissions, even for an already queued command.
        self.assistant_access(Some(key), cx)
    }

    /// Stand-in windows keep their own roster. Re-read it at send time just like the local roster.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn use_assistant_store(&mut self, store: crate::assistants::store::Store) {
        self.assistant_page.store = Some(store);
    }

    fn assistant_access(&self, key: Option<&str>, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        let scope = terminal.draft_scope();
        let target = self.assistant_page.target.as_ref().map(|target| {
            (target.assistant.as_str(), target.project.as_str(), target.binding.as_deref())
        });
        if terminal.assistant_worker.is_none() && scope.is_none() && target.is_none() {
            // A page alone does not bind an established, unscoped conversation. A starting
            // assistant still needs its session, and commands still need a verified owner.
            return !self.assistant_page.given || (key.is_none() && terminal.session().is_some());
        }
        use crate::workspace::assistant_toolbox;
        let store = crate::assistants::store::Store::here();
        #[cfg(test)]
        let store = self.assistant_page.store.as_ref().unwrap_or(&store);
        #[cfg(not(test))]
        let store = &store;
        assistant_toolbox::bound_owner(store, terminal, target)
            .is_some_and(|id| key.is_none_or(|key| assistant_toolbox::access::permits(&id, key)))
    }

    /// What the window says of the page now, with what it shows only where the page is the one that is drawn.
    fn space_given(&self, wanted: bool, cx: &App) -> Option<Given> {
        self.space_source.as_ref().and_then(|source| source(cx, wanted))
    }

    pub(super) fn space_up(&mut self, cx: &App) -> Option<Rc<Space>> {
        // The binding is cheap. Never load a second transcript, task list or notes for a frame.
        let given = self.space_given(false, cx);
        let target = given.as_ref().and_then(|page| page.target.clone());
        if !settings::same_owner(&self.assistant_page.target, &target) || given.is_none() && self.assistant_page.given {
            self.assistant_page.skills = None;
            self.assistant_page.settings = Default::default();
            self.assistant_page.result = false;
            self.assistant_page.selection = None;
            self.clear_proof();
        }
        self.assistant_page.given = given.is_some();
        self.assistant_page.owner = target.as_ref().map(|one| one.assistant.clone());
        self.assistant_page.target = target;
        if given.is_some() {
            let terminal = self.terminal.read(cx);
            if let Some(log) = terminal.chat() {
                self.assistant_page.recovery.reconcile(log, terminal.lost || terminal.exited.is_some(),
                    || terminal.send_chat(&chat::Input::Resend));
            }
        }
        None
    }

    pub(super) fn with_bot_inspector<T: IntoElement>(&mut self, thread: T, _space: Option<Rc<Space>>, _cx: &mut Context<Self>) -> T {
        thread
    }

    pub(super) fn prepare_history_search(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) {
        self.assistant_page.search = None;
    }

    pub(crate) fn still_shows_history_hit(&self, _: &std::sync::Arc<crate::assistant_space::messages::saved::Key>) -> bool {
        false
    }

    pub(crate) fn transfer_editing(&self) -> bool {
        self.edit_session.is_some() || self.editing.is_some()
    }

    pub fn space_view(&self) -> View {
        View { tab: PageTab::Overview, away: !self.space_is_up() }
    }

    pub(crate) fn space_owner(&self) -> Option<&str> {
        self.assistant_page.owner.as_deref()
    }

    pub(crate) fn toggle_bot_inspector(&mut self, _: &mut Window, cx: &mut Context<Self>) -> bool {
        // The Workspace already checked the pane tie, even for a bot still starting.
        cx.emit(ChatEvent::AssistantSpace(Act::Edit));
        true
    }

    pub fn show_space(&mut self, cx: &mut Context<Self>) {
        self.assistant_page.task_return = false;
        self.assistant_page.result = self.evidence.proof.is_some();
        cx.notify();
    }

    pub(crate) fn show_home(&mut self, cx: &mut Context<Self>) {
        self.leave_space(cx);
    }

    fn open_space_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_space(cx);
        window.focus(&self.focus, cx);
    }

    pub(crate) fn close_task_result(&mut self, cx: &mut Context<Self>) {
        self.leave_space(cx);
    }

    pub(crate) fn task_returns(&self) -> bool {
        self.assistant_page.task_return
    }

    pub(crate) fn leave_for_task(&mut self, cx: &mut Context<Self>) {
        if self.space_is_up() {
            self.leave_space(cx);
            self.assistant_page.task_return = true;
        }
    }

    pub fn leave_space(&mut self, cx: &mut Context<Self>) {
        self.assistant_page.task_return = false;
        if self.assistant_page.result {
            self.assistant_page.result = false;
            self.clear_proof();
            cx.notify();
        }
    }

    pub fn space_is_up(&self) -> bool {
        self.assistant_page.given && self.assistant_page.result
    }

    /// The saved result of this operation and round only. A matching title, helper or quotation cannot identify it.
    pub fn show_report(&mut self, key: &str, cx: &mut Context<Self>) -> Option<usize> {
        let log = self.terminal.read(cx).chat()?;
        let at = log.items.iter().position(|item| matches!(item, Item::Report { task_key: Some(saved), .. } if saved == key))?;
        self.reveal(at, cx);
        Some(at)
    }

    pub(crate) fn begin_proof(&mut self, cx: &mut Context<Self>) -> u64 {
        self.clear_proof();
        self.assistant_page.result = true;
        cx.notify();
        self.evidence.request
    }

    fn clear_proof(&mut self) {
        self.evidence.request = self.evidence.request.wrapping_add(1);
        self.evidence.proof = None;
    }

    pub(crate) fn finish_proof(&mut self, request: u64, key: String, stamp: Option<String>, title: String, lines: Vec<String>, files: bool,
        allowed: Rc<dyn Fn(&App) -> bool>, review: Option<(bool, super::evidence::ReviewAction)>, cx: &mut Context<Self>) {
        if self.evidence.request == request && self.space_is_up() {
            let title = crate::assistant_grants::scrub::text(&title);
            let lines = scrub_proof(lines);
            self.evidence.proof = Some(super::evidence::SavedPage { key, stamp, title, lines, files, allowed, review });
            cx.notify();
        }
    }

}

// A tool may return pretty-printed JSON or a key block spanning several lines.
fn scrub_proof(lines: Vec<String>) -> Vec<String> {
    use crate::assistant_grants::scrub;
    let block = lines.join("\n");
    if let Ok(mut value @ (serde_json::Value::Object(_) | serde_json::Value::Array(_))) = serde_json::from_str(&block) {
        scrub::json(&mut value);
        return vec![value.to_string()];
    }
    scrub::text(&block).lines().map(str::to_owned).collect()
}

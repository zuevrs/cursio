//! The bot Inspector shares the Thread's records and navigation. The full-page host
//! remains available for callers that own the entire conversation column.
//!
//! The window knows what the records say (`Workspace::space_of`) and gives it as plain data each frame (`Source`); a press on a line is only an event for the window (`ChatEvent::AssistantSpace`), which reads
//! the records again before it goes where the line says. What this view keeps is which tab is open and whether the person has gone on into the conversation, and it tells the window when that changes
//! (`Act::Viewed`), so that the page comes back as it was left, after another tab was in front and after Cursio was started again.

use super::*;
use crate::assistant_space::look_around;
use crate::assistant_space::{Chat, Event as Happened, Go, Ink, Item as Task, Note, Space, Stand, Tab as PageTab, View};
use std::rc::Rc;

mod active_work;
#[cfg(test)]
mod home_recovery_tests;
mod connections;
mod overview;
mod settings;
pub(crate) mod skills;
pub(crate) mod rules_panel;
mod starter;
mod history;
pub(crate) use history::{Transfer, transfer_excerpt};

/// The size of the picture in the head of the page.
const PICTURE: f32 = 32.0;
/// The size of the name in the head of the page.
const NAME: f32 = 15.0;
/// The size of the title of a part of a tab.
const PART: f32 = THREAD_ROW;
/// The size of the words of a line.
const WORDS: f32 = 13.0;
/// The least height of a line.
const LINE_LEAST: f32 = 34.0;
/// How wide the box of the mark in front of a line is, where the rings, the spinner and the picture of a conversation stand in one box.
const MARK: f32 = 18.0;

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
    tab: PageTab,
    settings: bool,
    showing_skills: bool,
    skills: Option<skills::Skills>,
    request: u64,
    preferences: Option<settings::Preferences>,
    task_filter: Option<Stand>,
    stopping: Option<Vec<String>>,
    task_return: bool,
    pub(super) search: Option<Entity<Field>>,
    messages: Option<Rc<dyn Fn(&[String], &App) -> Option<crate::assistant_space::messages::saved::Request>>>,
    saved_search: std::cell::RefCell<Option<history::Results>>,
    all_threads: bool,
    recovery: starter::Recovery,
    active: active_work::Snapshot,
    all_active: bool,
    oldest_first: bool,
    history_scroll: gpui_kit::ScrollHandle,
    history_keys: std::cell::RefCell<history::Navigation>,
    folded_history: std::collections::HashSet<String>,
    away: bool,
    /// The saved view was taken (once, when a page is first given).
    restored: bool,
    /// The page was asked for before it was first given (the row of the assistant was pressed): the way that the person left it is not taken then, and the page is what shows.
    asked: bool,
    /// The last frame was given a page: the Thread has one. Only the frame asks the window; a press or a send never does, for they may come while the window itself is being changed.
    given: bool,
}

/// How an ink of the page is a colour of the theme: the quiet words, and the warm, cold and good ones that say how something stands.
fn colour(ink: Ink, theme: Theme) -> gpui_kit::Hsla {
    match ink {
        Ink::Quiet => dim(theme),
        Ink::Good => theme.ok,
        Ink::Warn => theme.warn,
        Ink::Bad => theme.danger,
    }
}

/// When it was, as the rows of the Thread say it.
fn when(at: u64) -> String {
    crate::elapsed::ago_at(SystemTime::now(), UNIX_EPOCH + Duration::from_secs(at))
}

/// The lines of a part, one over the other with a hairline between them.
fn lines(theme: Theme, rows: Vec<AnyElement>) -> Div {
    let last = rows.len().saturating_sub(1);
    let mut column = div().w_full().flex().flex_col();
    for (at, row) in rows.into_iter().enumerate() {
        column = column.child(row);
        if at != last {
            column = column.child(design::divider(&theme, Tone::Raised));
        }
    }
    column
}

/// The title of a part of a tab.
fn part_title(theme: Theme, words: &'static str) -> Div {
    div().min_w_0().truncate().text_size(px(PART)).font_weight(crate::theme::medium()).text_color(theme.text).child(words)
}

/// What stands in front of a task: a ring that asks, one that turns, a ring with a check where it is done, and the colours of the rest.
fn stand_mark(stand: Stand, key: &str, theme: Theme) -> AnyElement {
    let ring = |ink: gpui_kit::Hsla| div().size(px(MARK - 2.0)).flex_none().rounded_full().border_2().border_color(ink);
    let inside = match stand {
        Stand::NeedsYou(_) => ring(theme.waiting).into_any_element(),
        Stand::Working => widgets::spinner(MARK - 4.0, theme.working(), SharedString::from(format!("assistant-space-working-{key}"))),
        Stand::Done => ring(theme.done).flex().items_center().justify_center().child(glyph(assets::CHECK, 9.0, theme.done)).into_any_element(),
        Stand::Blocked => ring(theme.waiting).into_any_element(),
        Stand::Failed => ring(theme.danger).into_any_element(),
        Stand::Stopped => ring(theme.text_faint).into_any_element(),
    };
    div().flex_none().w(px(MARK)).h(px(MARK)).flex().items_center().justify_center().child(inside).into_any_element()
}

impl ChatView {
    /// Gives the Thread the window's answer to what its page shows. A Thread with none has no page.
    pub fn set_space_source(&mut self, source: Source) {
        self.space_source = Some(source);
    }

    pub(crate) fn set_message_search(&mut self, source: Rc<dyn Fn(&[String], &App) -> Option<crate::assistant_space::messages::saved::Request>>) {
        self.assistant_page.messages = Some(source);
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

    /// What the window says, with the saved view taken the first time that there is something to take it for. Only the frame asks (`space_up`).
    fn page_now(&mut self, cx: &App) -> Option<Given> {
        let wanted = !self.assistant_page.restored || !self.assistant_page.away;
        // Keep the binding and saved tab while the composer owns a decision, even after a call ends.
        let given = self.space_given(wanted && !self.delegate_pending(cx), cx);
        let target = given.as_ref().and_then(|page| page.target.clone());
        // A starting Thread has no command target. Its page still identifies its owner.
        let owner = target.as_ref().map(|one| one.assistant.as_str())
            .or_else(|| given.as_ref()?.space.as_ref().map(|space| space.assistant.as_str()));
        let changed = match owner {
            Some(id) => self.assistant_page.owner.as_deref() != Some(id),
            None => given.is_none() && self.assistant_page.given,
        };
        if changed {
            self.assistant_page.restored = false;
            self.assistant_page.owner = owner.map(str::to_owned);
            self.assistant_page.tab = PageTab::Overview;
            self.assistant_page.away = false;
            self.assistant_page.oldest_first = false;
        }
        if changed || !settings::same_owner(&self.assistant_page.target, &target) {
            self.assistant_page.skills = None;
            self.assistant_page.showing_skills = false;
            self.assistant_page.task_return = false;
            self.clear_proof();
            self.assistant_page.all_threads = false;
            self.assistant_page.all_active = false;
            self.assistant_page.stopping = None;
            self.assistant_page.task_filter = None;
            self.assistant_page.search = None;
            self.assistant_page.saved_search.get_mut().take();
            *self.assistant_page.history_keys.get_mut() = history::Navigation::default();
            self.assistant_page.folded_history.clear();
            self.assistant_page.history_scroll.set_offset(gpui_kit::Point::default());
            self.assistant_page.settings = false;
            self.assistant_page.preferences = None;
        }
        self.assistant_page.target = target;
        self.assistant_page.given = given.is_some();
        let given = given?;
        if !self.assistant_page.restored {
            let page = &mut self.assistant_page;
            let home = std::mem::take(&mut page.asked);
            page.tab = if home { PageTab::Overview } else { given.saved.tab };
            page.away = starter::restore_thread(given.saved.away, home);
            page.restored = true;
        }
        Some(given)
    }

    /// The page to draw in this frame: none for a Thread that is no assistant's, and none while the person is in the conversation.
    pub(super) fn space_up(&mut self, cx: &App) -> Option<Rc<Space>> {
        let given = self.page_now(cx)?;
        let terminal = self.terminal.read(cx);
        if let Some(log) = terminal.chat() {
            self.assistant_page.recovery.reconcile(log, terminal.lost || terminal.exited.is_some(),
                || terminal.send_chat(&chat::Input::Resend));
        }
        if !self.assistant_page.away && self.assistant_page.tab == PageTab::Overview
            && let Some(space) = &given.space {
            self.assistant_page.active.refresh(space, given.target.as_ref());
        }
        if self.assistant_page.away { None } else { given.space }
    }

    /// Which tab is open and whether the person has gone on into the conversation, as this Thread has it now.
    pub fn space_view(&self) -> View {
        View { tab: self.assistant_page.tab, away: self.assistant_page.away }
    }

    /// What changed in the page is told to the window, which keeps it, and the Thread is drawn again.
    fn page_moved(&mut self, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::AssistantSpace(Act::Viewed(self.space_view())));
        cx.notify();
    }

    pub(crate) fn space_owner(&self) -> Option<&str> {
        self.assistant_page.owner.as_deref()
    }

    /// Return false so ordinary Threads keep their own shortcuts.
    pub(crate) fn toggle_bot_inspector(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.assistant_page.given { return false }
        if self.space_is_up() {
            self.open_space_thread(window, cx);
        } else {
            if self.assistant_page.tab == PageTab::Overview && !self.assistant_page.showing_skills {
                self.assistant_page.tab = PageTab::Tasks;
            }
            self.show_space(cx);
        }
        true
    }

    /// The name above the conversation returns to the tab left in this Thread.
    pub fn show_space(&mut self, cx: &mut Context<Self>) {
        if !self.assistant_page.restored {
            self.show_home(cx);
        } else if self.assistant_page.away {
            self.assistant_page.task_return = false;
            self.assistant_page.away = false;
            self.page_moved(cx);
        }
    }

    /// Home always starts at Overview, including after a History visit.
    pub(crate) fn show_home(&mut self, cx: &mut Context<Self>) {
        if !self.assistant_page.restored {
            self.assistant_page.asked = true;
            cx.notify();
            return;
        }
        self.assistant_page.settings = false;
        self.assistant_page.showing_skills = false;
        self.assistant_page.tab = PageTab::Overview;
        self.assistant_page.task_return = false;
        *self.assistant_page.history_keys.get_mut() = history::Navigation::default();
        self.assistant_page.history_scroll.set_offset(gpui_kit::Point::default());
        self.assistant_page.folded_history.clear();
        self.assistant_page.all_threads = false;
        self.assistant_page.search = None;
        self.assistant_page.saved_search.get_mut().take();
        self.assistant_page.stopping = None;
        self.assistant_page.task_filter = None;
        self.clear_proof();
        self.assistant_page.away = false;
        self.page_moved(cx);
    }

    /// Keep the current binding and draft. Leaving also cancels any outstanding History request.
    fn open_space_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_space(cx);
        window.focus(&self.focus, cx);
    }

    pub(crate) fn close_task_result(&mut self, cx: &mut Context<Self>) {
        if self.evidence.proof.is_some() {
            self.clear_proof();
            cx.notify();
        }
    }

    pub(crate) fn task_returns(&self) -> bool {
        self.assistant_page.away && self.assistant_page.task_return
    }

    /// Keep the originating pane's filters and History field for Back.
    pub(crate) fn leave_for_task(&mut self, cx: &mut Context<Self>) {
        if self.space_is_up() {
            self.clear_proof();
            self.assistant_page.task_return = true;
            self.assistant_page.away = true;
            self.page_moved(cx);
        }
    }

    pub fn leave_space(&mut self, cx: &mut Context<Self>) {
        // A Thread selection can supersede Home before this chat's first frame.
        self.assistant_page.asked = false;
        self.assistant_page.task_return = false;
        if !self.assistant_page.given || self.assistant_page.away {
            return;
        }
        self.clear_proof();
        self.assistant_page.stopping = None;
        self.assistant_page.task_filter = None;
        self.assistant_page.saved_search.get_mut().take();
        self.assistant_page.search = None;
        self.assistant_page.settings = false;
        self.assistant_page.away = true;
        self.page_moved(cx);
    }

    /// Whether the page stands in front of the conversation now: the last frame was given one and the person has not gone on into the conversation.
    pub fn space_is_up(&self) -> bool {
        self.assistant_page.given && self.assistant_page.restored && !self.assistant_page.away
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

    fn result_page(&self, space: &Space, cx: &mut Context<Self>) -> Option<Vec<AnyElement>> {
        let super::evidence::SavedPage { key, stamp, title, lines, files, allowed, review } = self.evidence.proof.as_ref()?;
        if !space.tasks.iter().chain(&space.older_tasks).any(|task| task.key == *key) || !allowed(cx) {
            return None;
        }
        let theme = self.theme;
        let close = div().id("assistant-proof-close")
            .tab_index(0)
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if connections::activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                    cx.stop_propagation();
                    view.clear_proof();
                    window.focus(&view.focus, cx);
                    cx.notify();
                }
            }))
            .cursor_pointer().flex().items_center().gap(px(S2))
            .child(glyph(assets::CHEVRON_LEFT, crate::controls::ICON_SMALL, dim(self.theme)))
            .child(part_title(self.theme, self.assistant_page.tab.words()))
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                window.focus(&view.focus, cx);
                view.clear_proof();
                cx.notify();
            }));
        let head = div().w_full().flex().flex_col().gap(px(S2))
            .child(named(close, || "assistant-proof-close".to_string()))
            .child(div().text_size(px(PART)).font_weight(crate::theme::medium()).child(title.clone()));
        let mut rows = vec![head.into_any_element()];
        if let Some(stamp) = stamp {
            if *files {
                let files = Go::TaskFiles { key: key.clone(), stamp: stamp.clone() };
                rows.push(self.page_line("assistant-proof-files".to_string(), None, tr!("Task files").to_string(), None, Some(files), cx));
            }
            let thread = |source| Go::TaskThread { key: key.clone(), stamp: stamp.clone(), source };
            rows.push(self.page_line("assistant-proof-source".to_string(), None, tr!("Source Thread").to_string(), None,
                Some(thread(true)), cx));
            rows.push(self.page_line("assistant-proof-thread".to_string(), None, tr!("Result Thread").to_string(), None,
                Some(thread(false)), cx));
        }
        if let Some(task) = space.tasks.iter().chain(&space.older_tasks).find(|task| task.key == *key) {
            let detail = history::dated_status(task, space);
            rows.push(self.page_line("assistant-proof-status".into(), None, task.title.clone(),
                Some((detail, colour(task.ink(), theme))), None, cx));
        }
        let mut details = div().w_full().flex().flex_col().gap(px(S2));
        for (index, line) in lines.iter().enumerate() {
            let size = if index == 0 { WORDS } else { THREAD_META };
            let ink = if index == 0 { self.theme.text } else { dim(self.theme) };
            let item = div().min_w_0().w_full().text_size(px(size)).text_color(ink).child(line.clone());
            details = details.child(named(item, move || format!("assistant-proof-row-{index}")));
        }
        rows.push(details.into_any_element());
        if let Some((can_apply, review)) = review {
            let mut actions = [
                ("assistant-proof-approve", tr!("Approve Worktree changes"), Some(true)),
                ("assistant-proof-decline", tr!("Decline Worktree changes"), Some(false)),
            ];
            if *can_apply {
                actions[0] = ("assistant-proof-apply", tr!("Apply to Project"), None);
            }
            for (id, label, decision) in actions {
                let act = review.clone();
                let allowed = allowed.clone();
                let request = self.evidence.request;
                let button = div().id(id).tab_index(0)
                    .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                    .cursor_pointer().text_color(theme.text).child(label.to_string())
                    .on_key_down(cx.listener({
                        let act = act.clone();
                        let allowed = allowed.clone();
                        move |view, event: &KeyDownEvent, _, cx| {
                            if connections::activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held)
                                && view.evidence.request == request && allowed(cx) {
                                cx.stop_propagation();
                                view.clear_proof();
                                cx.notify();
                                act(decision, cx);
                            }
                        }
                    }))
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if view.evidence.request == request && allowed(cx) {
                            view.clear_proof();
                            cx.notify();
                            act(decision, cx);
                        }
                    }));
                rows.push(named(button, move || id.to_string()).into_any_element());
            }
        }
        let refresh = stamp.as_ref().map(|stamp| Go::TaskReport { key: key.clone(), stamp: stamp.clone(), details: true });
        let refresh = self.page_line("assistant-proof-refresh".to_string(), None, tr!("Refresh").to_string(), None, refresh, cx);
        rows.push(refresh);
        Some(rows)
    }

    fn set_space_tab(&mut self, tab: PageTab, cx: &mut Context<Self>) {
        self.assistant_page.settings = false;
        self.assistant_page.showing_skills = false;
        if self.assistant_page.tab == tab {
            self.clear_proof();
            cx.notify();
            return;
        }
        self.clear_proof();
        self.assistant_page.stopping = None;
        self.assistant_page.task_filter = None;
        self.assistant_page.saved_search.get_mut().take();
        self.assistant_page.search = None;
        self.assistant_page.all_threads = false;
        self.assistant_page.all_active = false;
        self.assistant_page.tab = tab;
        self.page_moved(cx);
    }

    /// One line of a part: a mark, the words, what it says at the right and, where it leads somewhere, the arrow. A press is only asked of the window.
    #[allow(clippy::too_many_arguments)]
    fn page_line(&self, name: String, mark: Option<AnyElement>, words: String, right: Option<(String, gpui_kit::Hsla)>, go: Option<Go>, cx: &mut Context<Self>) -> AnyElement {
        self.action_line(name, mark, words, right, go.map(Act::Open), cx)
    }

    fn action_line(&self, name: String, mark: Option<AnyElement>, words: String, right: Option<(String, gpui_kit::Hsla)>, go: Option<Act>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let leads = go.is_some();
        let row = div()
            .id(SharedString::from(name.clone()))
            .w_full()
            .min_h(px(LINE_LEAST))
            .flex()
            .items_center()
            .gap(px(12.0))
            .px(px(S2))
            .py(px(S1))
            .when(leads, |row| row.cursor_pointer().shaped(Form::Control).map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Raised))))
            .children(mark)
            .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text).child(SharedString::from(words)))
            .children(right.map(|(said, ink)| div().min_w_0().max_w(relative(0.45)).truncate().text_size(px(THREAD_META)).text_color(ink).child(SharedString::from(said))))
            .children(leads.then(|| glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, dim(theme))));
        let row = match go {
            Some(go) => {
                let target = go.clone();
                row
                    .tab_index(0)
                    .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                    .on_key_down(cx.listener(move |_, event: &KeyDownEvent, _, cx| {
                        if connections::activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                            cx.stop_propagation();
                            cx.emit(ChatEvent::AssistantSpace(target.clone()));
                        }
                    }))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        cx.emit(ChatEvent::AssistantSpace(go.clone()));
                    }))
            }
            None => row,
        };
        named(row, move || name).into_any_element()
    }

    fn task_press(task: &Task, space: &Space) -> Go {
        if let Go::Task(key) = &task.go
            && let Some(stamp) = space.receipts.get(key) {
            return Go::TaskReport { key: key.clone(), stamp: stamp.clone(), details: false };
        }
        task.go.clone()
    }

    /// Keep a question or a delivered report on the main row. The details
    /// are also reachable when both Threads are open or the task was read-only.
    fn with_task_report(&self, line: AnyElement, task: &Task, space: &Space, name: String, cx: &mut Context<Self>) -> AnyElement {
        let Some(stamp) = space.receipts.get(&task.key) else { return line };
        if !matches!(&task.go, Go::Task(key) if *key == task.key) {
            return line;
        }
        let go = Go::TaskReport { key: task.key.clone(), stamp: stamp.clone(), details: true };
        let button = crate::controls::chip(SharedString::from(name.clone()), tr!("Result"), self.theme)
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                cx.emit(ChatEvent::AssistantSpace(Act::Open(go.clone())));
            }));
        div().w_full().flex().items_center().gap(px(S2))
            .child(div().min_w_0().flex_1().child(line))
            .child(named(button, move || name)).into_any_element()
    }

    /// A task, as a line.
    fn task_line(&self, name: String, task: &Task, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mark = stand_mark(task.stand, &task.key, theme);
        self.page_line(name, Some(mark), history::summary(task, space), Some((history::status(task, space).to_owned(), colour(task.ink(), theme))), Some(Self::task_press(task, space)), cx)
    }

    // Opening a saved rule must never put the latest reply or a different rule under the same press.
    fn decision_target(space: &Space, id: &str) -> Option<Go> {
        let (key, revision, _) = space.memory_hits.decision(id)?;
        Some(Go::Decision { key: key.to_owned(), revision })
    }

    /// A decision, as a line: the pin, and what it says. Where it was only put forward it says so, in the colour of what asks.
    fn note_line(&self, name: String, note: &Note, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let pin = glyph(assets::PIN, crate::controls::ICON_SMALL, dim(theme)).into_any_element();
        let right = if note.waits {
            Some((tr!("Suggested").to_string(), theme.warn))
        } else {
            note.required.then(|| (tr!("Required").to_string(), dim(theme)))
        };
        self.page_line(name, Some(pin), note.words.clone(), right, Self::decision_target(space, &note.key), cx)
    }

    /// A conversation, as a line: when it was last written to, and the arrow to it.
    fn chat_line(&self, name: String, chat: &Chat, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mark = glyph(assets::BOT, crate::controls::ICON_SMALL, dim(theme)).into_any_element();
        let said = if chat.here {
            chat.agent.clone()
        } else {
            chat.at.map_or_else(|| chat.agent.clone(), when)
        };
        let right = (!said.is_empty()).then(|| (said, dim(theme)));
        let title = if chat.title == tr!("Thread") {
            if chat.here { tr!("Write a message").to_string() } else { tr!("Thread").to_string() }
        } else {
            if chat.here { format!("{} · {}", chat.title, tr!("This one")) } else { chat.title.clone() }
        };
        self.page_line(name, Some(mark), title, right, Some(Go::Conversation(chat.binding.clone())), cx)
    }

    /// One thing that happened, as a line: what it was about, how it came out and when. It leads where the record says it does, and nowhere where it only tells.
    fn event_line(&self, name: String, event: &Happened, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let said = if event.at > 0 { format!("{} \u{b7} {}", event.how, when(event.at)) } else { event.how.clone() };
        let go = (!matches!(event.go, Go::Nowhere)).then(|| event.go.clone());
        self.page_line(name, None, event.what.clone(), Some((said, colour(event.ink, theme))), go, cx)
    }

    /// The words of a part that has nothing in it, quietly: no line is made up to fill it.
    fn nothing_words(&self, words: &'static str) -> AnyElement {
        div().w_full().px(px(S2)).py(px(S2)).text_size(px(WORDS)).text_color(dim(self.theme)).child(words).into_any_element()
    }

    /// The name opens Overview, while the avatar keeps its independent edit action.
    fn space_head(&self, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let picture = widgets::tile_painted(PICTURE, widgets::Painted { on: theme.text, ..widgets::Painted::muted(theme) }, crate::workspace::assistant_identity::face(space.avatar, &space.name), None);
        // Keep the current conversation within reach even when older Threads fill the Overview.
        let current = space.chats.iter().position(|chat| chat.here);
        let label = current.map(|at| overview::subject(&space.chats[at], &space.tasks, tr!("Thread"))).filter(|title| !title.is_empty() && *title != tr!("Thread"))
            .map(str::to_owned).unwrap_or_else(|| tr_f!("Talk to {name}", name = space.name));
        let terminal = self.terminal.read(cx);
        let (question, status) = overview::thread_summary(
            terminal.chat(), terminal.lost || terminal.exited.is_some(), self.login_pending(cx), self.said_since_seen(cx) > 0,
        );
        let label = question.unwrap_or(label);
        let thread = div()
            .id("assistant-space-open-thread")
            .tab_index(0)
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if connections::activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                    cx.stop_propagation();
                    view.open_space_thread(window, cx);
                }
            }))
            .flex_1().min_w_0().flex().items_center().gap(px(S2))
            .px(px(S2)).min_h(px(LINE_LEAST)).shaped(Form::Control)
            .bg(theme.chip)
            .cursor_pointer()
            .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Raised)))
            .child(glyph(assets::CHAT, crate::controls::ICON_SMALL, theme.text))
            .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text).child(SharedString::from(label)))
            .child(div().min_w_0().truncate().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(status)))
            .child(glyph(assets::ARROW_RIGHT, crate::controls::ICON_SMALL, dim(theme)))
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                view.open_space_thread(window, cx);
            }));
        let agent = space.chats.iter().find(|chat| chat.here && !chat.agent.is_empty())
            .map_or_else(|| space.talk_agent.clone(), |chat| chat.agent.clone());
        let close = crate::controls::small_button("assistant-space-close", assets::CLOSE, theme)
            .tab_index(0).on(Tone::Raised).tip_said(tr!("Close"), None)
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                view.open_space_thread(window, cx);
            }));
        let overview = div().id("assistant-space-tab-overview").min_w_0().flex_1().flex().flex_col().items_start()
            .gap(px(2.0)).cursor_pointer().tab_index(0)
            .tooltip(widgets::tip_with(tr!("Overview").to_string(), space.role.clone(), theme))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| {
                if connections::activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                    cx.stop_propagation();
                    view.set_space_tab(PageTab::Overview, cx);
                }
            }))
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                view.set_space_tab(PageTab::Overview, cx);
            }))
            .child(named(div().max_w_full().truncate().text_size(px(NAME)).font_weight(crate::theme::medium())
                .text_color(theme.text).child(SharedString::from(space.name.clone())), || "assistant-space-name".into()))
            .when(!agent.is_empty(), |row| row.child(div().max_w_full().truncate().shaped(Form::Chip)
                .px(px(S1)).bg(theme.chip).text_size(px(THREAD_META)).text_color(dim(theme)).child(agent)));
        let more = crate::controls::small_button("assistant-space-more", assets::MORE, theme).on(Tone::Raised).tip_said(tr!("More"), None).on_click(cx.listener(
            |_, event: &ClickEvent, _, cx| {
                cx.stop_propagation();
                cx.emit(ChatEvent::AssistantSpace(Act::Menu(event.position())));
            },
        ));
        let identity = div().w_full()
            .pt(px(S3))
            .pb(px(S2))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(named(div().id("assistant-avatar-button").flex_none().cursor_pointer()
                .tooltip(widgets::tip_with(tr!("Change avatar").to_string(), String::new(), theme))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(ChatEvent::AssistantSpace(Act::Avatar));
                })).child(picture), || "assistant-space-picture".to_string()))
            .child(named(overview, || "assistant-space-tab-overview".into()))
            .child(self.settings_button(space, cx))
            .child(named(div().flex_none().child(more), || "assistant-space-more".into()))
            .child(named(div().flex_none().child(close), || "assistant-space-close".into()));
        let thread = named(thread, move || current.map_or_else(|| "assistant-space-talk".to_string(), |at| format!("assistant-space-chat-{at}")));
        let fresh = crate::controls::icon_button("assistant-space-new", assets::PLUS, theme).tip_said(tr!("New topic"), None)
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                cx.emit(ChatEvent::AssistantSpace(Act::NewConversation));
            }));
        let model = space.talk_model.as_deref().map(model_search::route_of)
            .map(|route| route.text()).filter(|name| !name.is_empty()).unwrap_or_else(|| tr!("Default").to_owned());
        let project = if space.project.is_empty() { tr!("None").to_owned() } else { space.project.clone() };
        let tile = |id: &'static str, title: &'static str, value: String, action: Option<Act>, tab: PageTab| {
            let activate = move |view: &mut Self, cx: &mut Context<Self>| {
                cx.stop_propagation();
                if let Some(action) = &action {
                    cx.emit(ChatEvent::AssistantSpace(action.clone()));
                } else {
                    view.set_space_tab(tab, cx);
                }
            };
            let press = activate.clone();
            let tile = div().id(id).flex_1().min_w_0().flex().flex_col().shaped(Form::Control)
                .p(px(S2)).bg(theme.chip).cursor_pointer().tab_index(0)
                .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                .tooltip(widgets::tip_with(title.to_string(), value.clone(), theme))
                .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| press(view, cx)))
                .on_key_down(cx.listener(move |view, event: &KeyDownEvent, _, cx| {
                    if connections::activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                        activate(view, cx);
                    }
                }))
                .child(div().truncate().text_size(px(THREAD_META)).text_color(dim(theme)).child(title))
                .child(div().truncate().text_size(px(WORDS)).text_color(theme.text).font_weight(crate::theme::medium()).child(value));
            named(tile, move || id.to_string())
        };
        let pair = || div().w_full().flex().gap(px(S1));
        div().w_full().flex().flex_col().gap(px(S1)).pb(px(S2)).child(identity)
            .child(pair()
                .child(tile("assistant-stat-project", tr!("Project"), project, Some(Act::Project), PageTab::Overview))
                .child(tile("assistant-stat-model", tr!("Model"), model, Some(Act::Agent), PageTab::Overview)))
            .child(pair()
                .child(tile("assistant-stat-memory", tr!("Memory"), space.notes.len().to_string(), None, PageTab::Memory))
                .child(tile("assistant-stat-tasks", tr!("Tasks"), space.task_count().to_string(), None, PageTab::Tasks)))
            .child(div().w_full().flex().items_center().gap(px(S2))
                .child(named(thread, || "assistant-space-open-thread".to_string()))
                .child(named(div().flex_none().child(fresh), || "assistant-space-new".to_string())))
            .into_any_element()
    }

    /// Skills is a local view of the Overview snapshot. Keep the saved tab format stable.
    fn space_tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let tabs = [PageTab::Tasks, PageTab::Memory, PageTab::History, PageTab::Overview];
        let buttons = tabs.into_iter().map(|tab| {
            let skills = tab == PageTab::Overview;
            let selected = if self.assistant_page.showing_skills { skills } else { !skills && self.assistant_page.tab == tab };
            let id = format!("assistant-space-tab-{}", if skills { "skills" } else { tab.key() });
            let label = if skills { tr!("Skills") } else { tab.words() };
            let select = move |view: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                cx.stop_propagation();
                window.focus(&view.focus, cx);
                view.set_space_tab(tab, cx);
                view.assistant_page.showing_skills = skills;
            };
            let button = crate::controls::segment(SharedString::from(id.clone()), label, selected, theme)
                .min_w_0().flex_1().px(px(S1)).justify_center().tab_index(0)
                .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                    if connections::activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                        select(view, window, cx);
                    }
                }))
                .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| select(view, window, cx)));
            named(button, move || id)
        });
        crate::controls::segmented(theme).w_full().children(buttons).into_any_element()
    }

    /// The head of the Memory part: its title, and at the right the small control that goes to the card of the decisions (`Go::Decisions`), where the keyboard is in the line of a new one. The Overview
    /// keeps this control available even before the first decision is made.
    fn memory_head(&self, words: &'static str, probe: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let control = div()
            .id(probe)
            .tab_index(0)
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if connections::activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                    cx.stop_propagation();
                    cx.emit(ChatEvent::AssistantSpace(Act::Open(Go::Decisions)));
                }
            }))
            .flex_none()
            .px(px(S2))
            .h(px(24.0))
            .flex()
            .items_center()
            .cursor_pointer()
            .shaped(Form::Control)
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .map(|control| crate::controls::fade_fill(control, design::hover(&theme, Tone::Raised)))
            .child(words)
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                cx.emit(ChatEvent::AssistantSpace(Act::Open(Go::Decisions)));
            }));
        div().w_full().flex().items_center().justify_between().child(part_title(theme, tr!("Memory"))).child(named(control, move || probe.to_string())).into_any_element()
    }

    /// The current conversation already has a direct link in the header.
    fn overview_threads(&self, space: &Space, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let limit = crate::assistant_space::MOST_CHATS;
        let expanded = self.assistant_page.all_threads;
        let mut recent = overview::recent(&space.chats, &space.tasks, tr!("Thread"));
        if recent.is_empty() {
            if space.events.is_empty() {
                return None;
            }
            // History can retain reports and messages after the conversation list loses its entry.
            let search = widgets::button("assistant-space-find", tr!("Search history"), widgets::Kind::Secondary, theme)
                .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    view.focus_history(window, cx);
                }));
            return Some(named(div().w_full().min_w_0().flex().child(search), || "assistant-space-find".to_string()).into_any_element());
        }
        let more = recent.len() > limit;
        if !expanded {
            recent.truncate(limit);
        }
        let now = SystemTime::now();
        let rows = recent.into_iter().enumerate().map(|(position, (at, title))| {
            let chat = &space.chats[at];
            let mark = glyph(assets::BOT, crate::controls::ICON_SMALL, dim(theme)).into_any_element();
            let detail = if chat.retired {
                tr!("Closed").to_string()
            } else {
                chat.at.filter(|at| *at > 0)
                    .and_then(|at| UNIX_EPOCH.checked_add(Duration::from_secs(at)))
                    .map_or_else(|| chat.agent.clone(), |time| crate::elapsed::short_at(now, time))
            };
            let right = (!detail.is_empty()).then(|| (detail, dim(theme)));
            let row = self.page_line(format!("assistant-space-chat-{at}"), Some(mark), title, right, Some(Go::Conversation(chat.binding.clone())), cx);
            named(div().w_full().child(row), move || format!("assistant-space-other-{position}")).into_any_element()
        }).collect();
        let head = div().w_full().flex().flex_wrap().items_center().justify_between()
            .child(part_title(theme, tr!("Other Threads")))
            .when(more, |head| {
                let toggle = crate::controls::chip("assistant-space-more-threads", if expanded { tr!("Show less") } else { tr!("View all") }, theme)
                    .on(Tone::Raised)
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        view.assistant_page.all_threads = !expanded;
                        cx.notify();
                    }));
                head.child(named(toggle, || "assistant-space-more-threads".to_string()))
            });
        Some(div().w_full().flex().flex_col().gap(px(8.0))
            .child(head)
            .child(overview::rows(rows))
            .into_any_element())
    }

    fn space_overview(&self, space: &Space, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut sections = Vec::new();
        let show_requests = |view: &mut Self, cx: &mut Context<Self>| {
            cx.stop_propagation();
            view.set_space_tab(PageTab::Tasks, cx);
            view.assistant_page.task_filter = Some(Stand::NeedsYou(crate::assistant_space::Need::Answer));
        };
        let mut threads = self.overview_threads(space, cx);
        let recent = space.today.items.is_empty() && !space.tasks.iter().any(|task| task.stand == Stand::Working);

        let limit = crate::assistant_space::MOST_TODAY;
        let home = overview::priorities(&space.today.items, &space.tasks, limit);
        let ordinary = look_around::suggestions(home, space.tasks.iter().chain(&space.older_tasks), &space.quiet_tasks, limit);
        let active = self.assistant_page.active.rows(space.tasks.iter().chain(&space.older_tasks));
        let reasons = active.iter().map(|(task, why)| (task.key.as_str(), *why)).collect::<std::collections::HashMap<_, _>>();
        let expanded = self.assistant_page.all_active;
        let items = active.iter().map(|(task, _)| *task)
            .chain(ordinary.into_iter().filter(|item| item.go == Go::Decisions || !reasons.contains_key(item.key.as_str())))
            .take(if expanded { limit.max(active.len()) } else { limit }).collect::<Vec<_>>();
        let decision = overview::missing_decisions(&space.notes, &items);
        let reviews = space.notes.iter().filter(|note| note.waits).count();
        let overflow = overview::more_requests(&space.tasks, &items);
        let pending = !active.is_empty() || decision.is_some() || overview::needs_attention(&items);
        let review = || match reviews {
            0 | 1 => tr!("Review").to_string(),
            _ => format!("{} · {reviews}", tr!("Review")),
        };
        let result = overview::latest_result(&space.tasks, &space.older_tasks)
            .filter(|task| !reasons.contains_key(task.key.as_str()) && !items.iter().any(|item| item.go == task.go));
        let run = overview::latest_run(space);
        let mut run_row = run.map(|event| self.event_line("assistant-space-latest-run".into(), event, cx));
        let mut result_row = result.map(|task| {
            let mark = stand_mark(task.stand, &task.key, theme);
            let detail = history::dated_status(task, space);
            let row = self.page_line("assistant-space-result".into(), Some(mark), history::summary(task, space),
                Some((detail, colour(task.ink(), theme))), Some(Self::task_press(task, space)), cx);
            let row = self.with_task_report(row, task, space, "assistant-space-result-report".into(), cx);
            div().w_full().flex().flex_col().gap(px(S2))
                .child(part_title(theme, tr!("Latest task outcome")))
                .child(row).into_any_element()
        });
        if let Some(note) = decision {
            let mark = glyph(assets::PIN, crate::controls::ICON_SMALL, dim(theme)).into_any_element();
            sections.push(self.page_line("assistant-space-decision".into(), Some(mark), note.words.clone(),
                Some((review(), theme.warn)), Self::decision_target(space, &note.key), cx));
        }
        if let Some(text) = &space.review_preview {
            let mark = glyph(assets::RELOAD, crate::controls::ICON_SMALL, dim(theme)).into_any_element();
            sections.push(self.action_line("assistant-space-upkeep".into(), Some(mark), text.clone(),
                Some((tr!("Review memory").to_string(), theme.warn)), Some(Act::ReviewMemory), cx));
        }
        let run_first = run.is_some_and(|event| result.is_none_or(|task| event.at >= task.at));
        if !pending && run_first {
            sections.extend(run_row.take());
        }
        if !pending {
            sections.extend(result_row.take());
            if !space.tasks.iter().any(|task| matches!(task.stand, Stand::Blocked | Stand::Working | Stand::Failed)) {
                sections.extend(threads.take());
            }
        }
        if !items.is_empty() {
            let attention = items.iter().any(|item| {
                matches!(item.stand, Stand::Blocked | Stand::Failed) || space.quiet_tasks.contains(&item.key)
            });
            let heading = if !active.is_empty() {
                tr!("Active work")
            } else if items.iter().all(|item| item.stand.asks_you()) {
                tr!("Needs you")
            } else if recent || pending || attention {
                tr!("Tasks")
            } else {
                tr!("Today")
            };
            let head = div().w_full().flex().items_center().justify_between()
                .child(part_title(theme, heading))
                .when(!active.is_empty(), |head| {
                    let count = active.len();
                    if count <= limit || overflow.is_some() && active.iter().all(|(item, _)| item.stand.asks_you()) {
                        return head.child(div().text_size(px(THREAD_META)).text_color(dim(theme)).child(count.to_string()));
                    }
                    let action = if expanded { tr!("Show less") } else { tr!("View all") };
                    let more = crate::controls::chip("assistant-space-more-active", format!("{action} · {count}"), theme)
                        .on(Tone::Raised)
                        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            view.assistant_page.all_active = !expanded;
                            cx.notify();
                        }));
                    head.child(named(more, || "assistant-space-more-active".to_string()))
                })
                .when_some(overflow.filter(|_| active.iter().all(|(item, _)| item.stand.asks_you())), |head, requests| {
                    let all = crate::controls::chip("assistant-space-all-requests", format!("{} · {requests}", tr!("View all")), theme)
                        .on(Tone::Raised)
                        .tab_index(0)
                        .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                        .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                            if connections::activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                                window.focus(&view.focus, cx);
                                show_requests(view, cx);
                            }
                        }))
                        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| show_requests(view, cx)));
                    head.child(named(all, || "assistant-space-all-requests".to_string()))
                });
            let today_rows = items.into_iter().enumerate().map(|(at, item)| {
                let name = format!("assistant-space-today-{at}");
                if item.go == Go::Decisions {
                    let mark = stand_mark(item.stand, &item.key, theme);
                    // Today can offer review before the suggestion has an indexed revision.
                    let go = Self::decision_target(space, &item.key).unwrap_or(Go::Decisions);
                    self.page_line(name, Some(mark), item.title.clone(), Some((review(), theme.warn)), Some(go), cx)
                } else {
                    let row = if let Some(why) = reasons.get(item.key.as_str()) {
                        let label = match why {
                            active_work::Attention::Owner => history::status(item, space),
                            active_work::Attention::Stalled => tr!("No live worker"),
                            active_work::Attention::Review => tr!("Worktree awaiting review"),
                        };
                        let go = if *why == active_work::Attention::Review {
                            Self::task_press(item, space)
                        } else { item.go.clone() };
                        let mark = stand_mark(item.stand, &item.key, theme);
                        self.page_line(name, Some(mark), item.title.clone(), Some((label.to_owned(), theme.warn)), Some(go), cx)
                    } else if space.quiet_tasks.contains(&item.key) {
                        let mark = stand_mark(item.stand, &item.key, theme);
                        let reason = format!("{} · {}", tr!("No recent updates"), history::dated_status(item, space));
                        self.page_line(name, Some(mark), item.title.clone(), Some((reason, theme.warn)), Some(Self::task_press(item, space)), cx)
                    } else {
                        self.task_line(name, item, space, cx)
                    };
                    let row = self.with_task_report(row, item, space, format!("assistant-space-today-report-{at}"), cx);
                    let Some(go) = active_work::sibling(item, &space.chats) else { return row };
                    let probe = format!("assistant-space-source-{at}");
                    let source = crate::controls::chip(SharedString::from(probe.clone()), tr!("Open Thread"), theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            cx.emit(ChatEvent::AssistantSpace(Act::Open(go.clone())));
                        }));
                    div().w_full().flex().items_center().gap(px(S2))
                        .child(div().min_w_0().flex_1().child(row))
                        .child(named(source, move || probe)).into_any_element()
                }
            }).collect();
            let today = div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(head)
                .when(!recent && !pending && result.is_none() && run.is_none(), |column| column.child(named(
                    div().w_full().px(px(S2)).text_size(px(WORDS)).text_color(theme.text).child(SharedString::from(space.today.line.clone())),
                    || "assistant-space-today-line".to_string(),
                )))
                .child(overview::rows(today_rows));
            sections.push(today.into_any_element());
        }
        if run_first {
            sections.extend(run_row.take());
        }
        sections.extend(result_row);
        sections.extend(run_row);
        sections.extend(threads);
        if space.tasks.is_empty() {
            let assign = widgets::button("assistant-space-assign", tr!("Draft a task"), widgets::Kind::Secondary, theme)
                .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    view.open_space_thread(window, cx);
                    if starter::can_seed(view.composer.read(cx).value().as_ref(), view.edit_session.is_some(), view.editing.is_some(), !view.files.is_empty()) {
                        let words = tr!("Work on this task and report the result here.");
                        view.composer.update(cx, |input, cx| input.set_value(prompt_chips::restored(words, &[]), window, cx));
                        view.caret_to_end_quietly(words, window, cx);
                        view.empty = false;
                        view.draft_save_now(cx);
                        cx.notify();
                    }
                }));
            sections.push(div().w_full().flex().flex_col().gap(px(8.0))
                .child(part_title(theme, tr!("Tasks")))
                .when(!pending, |column| column.child(self.nothing_words(tr!("No tasks yet"))))
                .child(div().flex().flex_wrap().gap(px(S2))
                    .child(named(div().flex_none().child(assign), || "assistant-space-assign".to_string()))
                    .child(named(div().flex_none().child(crate::controls::chip("assistant-space-role", tr!("Name and role"), theme)
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            cx.emit(ChatEvent::AssistantSpace(Act::Edit));
                        }))), || "assistant-space-role".to_string()))).into_any_element());
        }
        let memory_rows: Vec<AnyElement> = space.pinned().enumerate().map(|(at, note)| self.note_line(format!("assistant-space-pinned-{at}"), note, space, cx)).collect();
        if space.notes.is_empty() {
            sections.push(self.memory_head(tr!("Manage memory"), "assistant-space-memory-add", cx));
        }
        if !memory_rows.is_empty() {
            let memory = div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(self.memory_head(tr!("View all"), "assistant-space-memory-all", cx))
                .child(overview::rows(memory_rows));
            sections.push(memory.into_any_element());
        }

        if let Some(skills) = self.skill_section(space, cx) {
            sections.push(skills);
        }
        sections
    }

    /// The tasks of the assistant in the Project, as many as the tab says.
    fn space_tasks(&self, space: &Space, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let active = self.assistant_page.task_filter;
        let same = |a: Stand, b: Stand| a == b || (a.asks_you() && b.asks_you());
        let rows: Vec<AnyElement> = space.tasks.iter().enumerate()
            .filter(|(_, task)| active.is_none_or(|stand| same(stand, task.stand)))
            .map(|(at, task)| {
                let line = self.task_line(format!("assistant-space-task-{at}"), task, space, cx);
                self.with_task_report(line, task, space, format!("assistant-task-report-{at}"), cx)
            }).collect();
        let body = if rows.is_empty() {
            self.nothing_words(if active.is_some() { tr!("No matches") } else { tr!("No tasks yet") })
        } else { lines(theme, rows).into_any_element() };
        // One chip for every kind of decision. Keep All reachable if the last matching task just finished.
        let states = [
            ("needs", Stand::NeedsYou(crate::assistant_space::Need::Answer)), ("working", Stand::Working),
            ("blocked", Stand::Blocked), ("failed", Stand::Failed), ("done", Stand::Done), ("stopped", Stand::Stopped),
        ];
        let chip = |key: &str, choice: Option<Stand>, count: usize, cx: &mut Context<Self>| {
            let id = format!("assistant-tasks-filter-{key}");
            let label = choice.map(Stand::words).unwrap_or_else(|| tr!("All"));
            let button = crate::controls::chip(SharedString::from(id.clone()), format!("{label} {count}"), theme)
                .selected(choice == active).on(Tone::Raised)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.assistant_page.stopping = None;
                    this.assistant_page.task_filter = choice;
                    cx.notify();
                }));
            named(button, move || id)
        };
        let mut filters = Vec::new();
        for (key, state) in states {
            let count = space.tasks.iter().filter(|task| same(task.stand, state)).count();
            if count > 0 || active == Some(state) {
                filters.push(chip(key, Some(state), count, cx));
            }
        }
        let heading = if filters.len() > 1 || active.is_some() {
            div().w_full().flex().flex_wrap().gap(px(S2)).child(chip("all", None, space.tasks.len(), cx)).children(filters).into_any_element()
        } else {
            part_title(theme, tr!("Tasks")).into_any_element()
        };
        let running: Vec<_> = space.tasks.iter().filter(|row| space.stoppable.contains(&row.key)).map(|row| row.key.clone()).collect();
        let stop = (!running.is_empty() && running.len() == space.stoppable.len() && active.is_none()).then(|| {
            let confirming = self.assistant_page.stopping.as_ref() == Some(&running);
            let label = if confirming { tr!("Confirm stop") } else { tr!("Stop all tasks") };
            let button = crate::controls::chip("assistant-stop-tasks", format!("{label} ({})", running.len()), theme)
                .on(Tone::Raised).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if confirming && this.assistant_page.stopping.as_ref() == Some(&running) {
                        this.assistant_page.stopping = None;
                        cx.emit(ChatEvent::AssistantSpace(Act::StopTasks(running.clone())));
                    } else {
                        this.assistant_page.stopping = Some(running.clone());
                    }
                    cx.notify();
                }));
            div().flex().items_center().child(named(button, || "assistant-stop-tasks".into()))
                .when(confirming, |row| row.child(named(crate::controls::chip("assistant-stop-cancel", tr!("Cancel"), theme)
                    .on(Tone::Raised).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.assistant_page.stopping = None;
                        cx.notify();
                    })), || "assistant-stop-cancel".into())))
        });
        vec![div().w_full().flex().flex_col().gap(px(8.0)).child(heading).children(stop).child(body).into_any_element()]
    }

    /// The decisions of the assistant in the Project, the ones that wait for a yes first. The card that changes them is one press away, at the head of the part, and the first decision is made with the
    /// same press where nothing is kept yet.
    fn space_memory(&self, space: &Space, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let rows: Vec<AnyElement> = space.notes.iter().enumerate().map(|(at, note)| self.note_line(format!("assistant-space-note-{at}"), note, space, cx)).collect();
        let body = if rows.is_empty() { self.nothing_words(tr!("No memories yet")) } else { lines(theme, rows).into_any_element() };
        vec![div().w_full().flex().flex_col().gap(px(8.0)).child(self.memory_head(tr!("Manage memory"), "assistant-space-memory-add", cx)).child(body).into_any_element()]
    }

    /// What happened, newest first by default: the background work, the tasks, the decisions and the conversations, and not the journal of the automations alone.
    fn space_history(&self, space: &Space, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        if let Some(field) = &self.assistant_page.search {
            let words = model_search::words_of(field.read(cx).text());
            if let Some(rows) = self.context_rows(space, &words, cx) {
                return rows;
            }
            if !words.is_empty() {
                return self.history_hits(space, &words, cx);
            }
        }
        let rows = self.history_rows(space, cx);
        let body = if rows.is_empty() { self.nothing_words(tr!("No history yet")) } else { lines(theme, rows).into_any_element() };
        vec![div().w_full().flex().flex_col().gap(px(8.0)).child(part_title(theme, tr!("History"))).child(body).into_any_element()]
    }

    /// Keep the Thread and its focus handle mounted in the same child across toggles.
    pub(super) fn with_bot_inspector(&mut self, thread: impl IntoElement, space: Option<Rc<Space>>, cx: &mut Context<Self>) -> Div {
        let inspector = space.map(|space| {
            let body = self.inspector_body(&space, S3, true, cx);
            let panel = div().flex_none().w(px(320.0)).h_full().min_h_0().overflow_hidden()
                .flex().flex_col().border_l_1().border_color(self.theme.card_border).child(body);
            named(panel, || "assistant-inspector".into())
        });
        div().size_full().flex().child(div().relative().flex_1().min_w_0().h_full().child(thread)).children(inspector)
    }

    pub(super) fn space_page(&mut self, space: &Space, margin: f32, cx: &mut Context<Self>) -> AnyElement {
        self.inspector_body(space, margin, false, cx)
    }

    fn inspector_body(&mut self, space: &Space, margin: f32, beside: bool, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.assistant_page.tab;
        if self.assistant_page.skills.is_none() && (tab == PageTab::Overview || self.assistant_page.settings) {
            self.request_skills(&space.assistant, false, None, cx);
        }
        if self.assistant_page.settings {
            return self.space_settings(space, margin, beside, cx);
        }
        let proof = self.result_page(space, cx);
        let search = self.assistant_page.search.as_ref().filter(|_| proof.is_none()).map(|field| self.history_bar(field, space, cx));
        let top = in_column(div().w_full().px(px(margin)).flex().flex_col().child(self.space_head(space, cx)).child(self.space_tabs(cx)).children(search));
        let history_visible = tab == PageTab::History && proof.is_none();
        let showing_result = proof.is_some();
        let body = proof.unwrap_or_else(|| match tab {
            PageTab::Overview if self.assistant_page.showing_skills => self.skill_section(space, cx).into_iter().collect(),
            PageTab::Overview => self.space_overview(space, cx),
            PageTab::Tasks => self.space_tasks(space, cx),
            PageTab::Memory => self.space_memory(space, cx),
            PageTab::History => self.space_history(space, cx),
        });
        // A report starts at its own top. Back restores the list at the row that opened it.
        let body_id = if showing_result {
            "assistant-space-proof".to_string()
        } else if self.assistant_page.showing_skills {
            "assistant-space-body-skills".into()
        } else {
            format!("assistant-space-body-{}", tab.key())
        };
        let scrolling = div()
            .id(SharedString::from(body_id.clone()))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .when(history_visible, |body| body.track_scroll(&self.assistant_page.history_scroll))
            .child(in_column(div().w_full().px(px(margin)).pt(px(S4)).pb(px(S4 * 2.0)).flex().flex_col().gap(px(S3 * 2.0)).children(body)));
        // Only the full-page host takes over the composer focus handle.
        let page = div().flex_1().min_h_0().flex().flex_col()
            .when(!beside, |page| page.track_focus(&self.focus))
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                if showing_result && key.key == "escape" && key.modifiers == Default::default() && !event.is_held {
                    cx.stop_propagation();
                    view.clear_proof();
                    window.focus(&view.focus, cx);
                    cx.notify();
                    return;
                }
                if view.focus.is_focused(window) && key.key == "/" && key.modifiers == Default::default() {
                    cx.stop_propagation();
                    view.focus_history(window, cx);
                }
                if view.focus.is_focused(window) && !event.is_held && key.key == "enter" && key.modifiers == Default::default() {
                    cx.stop_propagation();
                    view.open_space_thread(window, cx);
                }
            }))
            .child(top)
            .child(named(scrolling, move || body_id));
        named(page, || "assistant-space".to_string()).into_any_element()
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

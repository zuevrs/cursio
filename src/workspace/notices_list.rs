//! The window's side of the notices (build240, item 4): the list that the pane head's `...`, the palette and the View menu open, and what puts a notice in it. The list
//! itself, its limits and its counts are `crate::notices` (plain data); what is here is the card that draws it, the keyboard it takes while it is open, and the places
//! where a notice is told (`Workspace::tell_notice`): the line at the foot, an agent's words about its tool servers, a command that ended where nobody looked, the end
//! of an agent's own update. No popup is made for a notice: the foot line says what it said, and the list keeps the record.
//!
//! The card is the one the update mark opens (`update_notice.rs`): over the panes, at the right under the bar, a click anywhere else shuts it and so does Escape.
//! Opening it sees every problem in it, so the dot on the `...` and the count in the menu's row go.

use super::*;
use crate::assistant_notifications::{self, Delivery, Milestone, Posting};
use crate::assistant_tasks::record::Operation;
use crate::chat::asides::{Aside, Told};
use crate::design::{self, Lit, Surface as _, Tone, card as anatomy};
use crate::notices::{Kind, Notice, Notices};
use crate::update_check::follow::Ending;
use std::collections::{HashMap, HashSet};

/// How wide the card is, at most.
const LIST_WIDTH: f32 = 372.0;
/// How tall the rows may stand before they scroll: the card is a list, never a page.
const LIST_ROOM: f32 = 420.0;
/// How many lines of a notice's details are drawn when they are opened: a notice's own words are one sentence, and the rest is what an agent or a program said, which
/// the list shows as far as a person reads (what is longer is the agent's own screen's). It is the length of a long error of a program, so that the failed push that said
/// thirty lines of why is read here whole; the card scrolls beyond what it has room for.
const DETAIL_LINES: usize = 40;
/// How many lines a notice's sentence has while its row is shut, and how many letters it may have before it takes more than that in the row's width: the words that open it are then
/// drawn, and a row that is open has the whole.
const WORDS_LINES: usize = 2;
const WORDS_LONG: usize = 90;

/// The name of the list in every menu and in the palette.
pub(crate) const NOTICES: &str = tr_const!("Notices");

/// What the list says when there is nothing in it.
const NOTHING: &str = tr_const!("No notices");

/// What the window keeps of the notices: the list, whether its card is open, the keyboard it holds while it is, which rows are open, and what each
/// Thread has said of its tool servers so far (so that the words of the notice are of everything said, and a fact told again changes nothing).
#[derive(Default)]
pub(super) struct State {
    pub(super) list: Notices,
    pub(super) receipts: assistant_notifications::Receipts,
    pub(super) task_routes: HashMap<u64, Delivery>,
    pub(super) open: bool,
    pub(super) focus: Option<FocusHandle>,
    pub(super) details: HashSet<u64>,
    pub(super) told: HashMap<PaneId, Told>,
}

/// The names of what the card draws are known to a script only while it is drawn: each frame of the window says so first.
pub(super) fn forget_names() {
    probe::forget_named("notices-");
}

/// Whether the sentence of a notice is more than the two lines that its row gives it while shut (`WORDS_LINES`): the row is then cut by its second line and has the words that open it.
pub(super) fn words_are_long(words: &str) -> bool {
    words.chars().count() > WORDS_LONG
}

/// What an open row says over its lines. Where the lines are the very words of the sentence (what a program said of why a push failed, told as one sentence while the row is
/// shut and as its own lines when it is open), the first line is the headline and the rest are the lines, as a card that is open has them: nothing is said twice. Where the sentence
/// is its own and the lines are details under it, the sentence stays the headline over every line.
fn head_and_rest<'a>(words: &'a str, lines: &'a [String]) -> (&'a str, &'a [String]) {
    match lines.split_first() {
        Some((first, rest)) if words.starts_with(&first.split_whitespace().collect::<Vec<_>>().join(" ")) => (first, rest),
        _ => (words, lines),
    }
}

/// The row of a menu that opens the list: `Notices`, and for the problems that nobody has looked at yet their count, as `Notices (2)`. Facts never count
/// (`Notices::unseen_problems`), so a window that only has facts has the plain word.
pub(crate) fn menu_words(unseen: usize) -> String {
    if unseen == 0 { tr!(NOTICES).to_string() } else { format!("{} ({unseen})", tr!(NOTICES)) }
}

impl Workspace {
    /// Resolve again at click time. A pane can switch sessions without closing.
    pub(super) fn task_destination(&self, task: &Operation, cx: &gpui_kit::App) -> Option<(PaneId, String)> {
        let binding = task.caller.binding.as_ref()?;
        if !task.caller.host.is_empty() || task.caller.thread.is_empty() { return None }
        let people = self.assistants_seen();
        let pane = self.panes.iter().filter_map(|(id, source)| {
            let terminal = source.terminal.read(cx);
            if terminal.session() != Some(task.caller.thread.as_str()) || self.is_a_task_thread(*id) { return None }
            let tie = self.tie_of_pane(*id, &people.snapshot, cx)?;
            let original = (&task.owner, binding, &task.caller.agent);
            let current = (&tie.assistant, tie.binding.as_ref()?, &tie.agent);
            (original == current && tie.project == task.project && tie.account == task.account
                && tie.host == task.host && tie.host == task.caller.host).then_some(*id)
        }).min()?;
        Some((pane, people.snapshot.get(&task.owner)?.name.clone()))
    }

    fn request_pending(&self, task: &Operation, seq: u32) -> bool {
        let now = self.delegate.stores.tasks.now();
        task.asks.iter().any(|ask| ask.seq == seq && assistant_notifications::pending_request(
            matches!(ask.state, crate::assistant_tasks::record::AskState::Open), ask.until, now))
    }

    fn current_task_notice(&self, route: &Delivery, task: &Operation) -> bool {
        route.matches(&task.id, task.round, task.is_active(), task.outcome,
            |seq| self.request_pending(task, seq), || self.pending_trigger_review(task))
    }

    /// The binding and permissions may have changed since the banner was posted.
    pub(super) fn routed_task(&self, route: &Delivery, cx: &gpui_kit::App) -> Option<(PaneId, Operation)> {
        let tasks = self.notice_tasks();
        let task = tasks.get(&route.id)?;
        if !self.current_task_notice(route, task) {
            return None;
        }
        let (pane, _) = self.task_destination(task, cx)?;
        Some((pane, task.clone()))
    }

    /// A click can precede row restoration or outlive eviction from Notices.
    /// Resolve only live local bindings and recheck the operation in the task book.
    pub(crate) fn restored_assistant_banner(&self, banner: &assistant_notifications::Banner, cx: &gpui_kit::App)
        -> Option<(PaneId, crate::notify::address::Anchor)> {
        let Some(route) = &banner.recipient.task else {
            return self.panes.keys().filter_map(|&pane| {
                if self.is_a_task_thread(pane) { return None }
                let anchor = self.banner_anchor(pane, cx)?;
                if !banner.opens_thread(anchor.thread.as_deref(), anchor.recipient.as_ref()) { return None }
                Some((pane, anchor))
            }).min_by_key(|(pane, _)| *pane);
        };
        let (pane, task) = self.routed_task(route, cx)?;
        let binding = task.caller.binding.as_ref()?;
        if !banner.points_to(route, task.owner.as_str(), binding.as_str()) { return None }
        let mut anchor = self.banner_anchor(pane, cx)?;
        let recipient = anchor.recipient.as_mut()?;
        if anchor.thread.as_deref() != Some(task.caller.thread.as_str())
            || recipient.assistant != task.owner.as_str() || recipient.binding != binding.as_str() { return None }
        recipient.task = Some(route.clone());
        Some((pane, anchor))
    }

    pub(super) fn reveal_task_report(&mut self, pane: PaneId, task: Operation, cx: &mut Context<Self>) {
        if self.pending_trigger_review(&task) {
            self.delegate.forget();
            let op = task.id.as_str();
            if let Some(offer) = self.delegation_of(pane, cx).offers.iter().find(|one| one.op == op)
                && let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone())
            {
                chat.update(cx, |chat, cx| chat.review_operation(offer, cx));
            }
            return;
        }
        if task.report.is_none() { return }
        let key = task.id.report_key(task.round);
        let chat = self.panes.get(&pane).and_then(|held| held.chat.clone());
        if let Some(chat) = chat && chat.update(cx, |chat, cx| chat.show_report(&key, cx)).is_none() {
            self.delegate_saved_result(pane, task, cx);
        }
    }

    pub(super) fn restore_task_notices(&mut self, tasks: &[Operation], thread: &str, window: &Window, cx: &mut Context<Self>) {
        for task in tasks.iter().filter(|task| task.caller.thread == thread) {
            let result = Milestone::reported(None, task.outcome);
            let owed = task.caller.binding.is_some() && task.owes_delivery()
                && task.delivery == crate::assistant_tasks::record::Delivery::Owed;
            let review = self.pending_trigger_review(task).then_some(Milestone::Review);
            let requests = task.asks.iter().filter(|ask| task.is_active() && self.request_pending(task, ask.seq))
                .map(|ask| Milestone::Permission(ask.seq));
            let pending: Vec<_> = result.into_iter().chain(review).chain(requests).filter(|event| {
                Delivery { id: task.id.clone(), round: task.round, event: *event }.recover_unread(owed)
            }).collect();
            for event in pending {
                self.record_task_notice(task, event, Some(Posting::Restore), window, cx);
            }
        }
    }

    pub(super) fn task_notice(&mut self, task: &Operation, event: Milestone, window: &Window, cx: &mut Context<Self>) {
        self.record_task_notice(task, event, None, window, cx);
    }

    pub(super) fn record_task_notice(&mut self, task: &Operation, event: Milestone, reserved: Option<Posting>, window: &Window, cx: &mut Context<Self>) {
        use crate::notify::Kind as Event;

        let (kind, label) = match event {
            Milestone::Assigned => (Event::Told, tr!("Task assigned")),
            // A scheduled preview opens the original offer. It has no native answer buttons.
            Milestone::Review => (Event::Told, tr!("Awaiting approval")),
            Milestone::Permission(_) => (Event::Waiting, tr!("Permission needed")),
            Milestone::Completed => (Event::Finished, tr!("Task completed")),
            Milestone::Blocked => (Event::Failed, tr!("Blocked")),
            Milestone::Failed => (Event::Failed, tr!("Task failed")),
        };
        let route = Delivery { id: task.id.clone(), round: task.round, event };
        if !self.current_task_notice(&route, task) { return }
        let Some((pane, sender)) = self.task_destination(task, cx) else {
            if reserved.is_none() && task.caller.binding.is_some() { route.claim(false); }
            return;
        };
        let watched = self.watched(pane, window);
        let posting = reserved.unwrap_or_else(|| route.claim(watched));
        let Some(posting) = self.notices_list.receipts.take(task.id.as_str(), task.round, event, posting) else { return };
        let key = event.key(task.id.as_str(), task.round);
        // Replay can install the row before the worker returns. Keep its
        // position and let only the live callback reach the system filter.
        if !self.notices_list.list.newest_first().any(|row| row.key.as_ref() == Some(&key)) {
            // A new attempt replaces the previous one. Only the result closes sibling requests.
            let terminal = matches!(event, Milestone::Completed | Milestone::Blocked | Milestone::Failed);
            {
                let stale: Vec<_> = self.notices_list.task_routes.iter()
                    .filter(|(_, route)| {
                        let started = event == Milestone::Assigned && route.event == Milestone::Review;
                        route.id == task.id && (route.round < task.round || ((terminal || started) && route.round == task.round))
                    })
                    .map(|(id, _)| *id).collect();
                for id in stale {
                    self.notices_list.list.dismiss(id);
                    self.notices_list.details.remove(&id);
                    if let Some(old) = self.notices_list.task_routes.remove(&id) { old.acknowledge(); }
                }
            }
            let words = format!("{label}: {}", task.title);
            let row = if matches!(event, Milestone::Review | Milestone::Permission(_) | Milestone::Blocked | Milestone::Failed) {
                Notice::problem(words.clone())
            } else {
                Notice::fact(words.clone())
            };
            let row = row.about(pane, self.pane_name(pane, cx), sender.clone()).keyed(key);
            let id = self.tell_notice(row, cx);
            self.notices_list.task_routes.insert(id, route.clone());
            let State { task_routes, list, .. } = &mut self.notices_list;
            task_routes.retain(|id, _| list.get(*id).is_some());
            if watched { route.acknowledge(); }
            if let Some(source) = self.panes.get_mut(&pane)
                && event.mark_unread(watched, &mut source.attention) {
                self.report_attention(cx);
            }
        }
        if posting != Posting::Fresh || matches!(event, Milestone::Permission(_)) || notify::window_active(window) || watched || self.pane_muted(pane)
            || !assistant_notifications::allows(task.owner.as_str(), event.switch()) {
            return;
        }
        let (banner, tone) = self.told_by_grid(kind, &self.settings_of_pane(pane, cx).notifications);
        let mut note = self.note(pane, kind, None, None, cx);
        let Some(anchor) = note.anchor.as_mut() else { return };
        let Some(recipient) = anchor.recipient.as_mut() else { return };
        if anchor.thread.as_deref() != Some(task.caller.thread.as_str())
            || recipient.assistant != task.owner.as_str()
            || task.caller.binding.as_ref().map(|id| id.as_str()) != Some(recipient.binding.as_str()) { return }
        recipient.task = Some(route);
        note.title = tr!("Cursio").to_string();
        note.body = label.to_string();
        if banner { cx.emit(WorkspaceEvent::Notify(note.clone())); }
        if tone { cx.emit(WorkspaceEvent::Tone(note)); }
    }

    /// Match a permission to the current worker and its original conversation.
    /// The permission itself must still be answered on the requesting pane.
    fn notice_worker(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<Operation> {
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let thread = terminal.session()?;
        let agent = Self::assistant_provider(terminal)?;
        let tasks = self.notice_tasks();
        let task = tasks.child_of_thread("", agent, thread)?;
        if !task.is_active() || self.delegate_pane_of(thread, agent, cx) != Some(pane) { return None }
        self.task_destination(task, cx)?;
        Some(task.clone())
    }

    pub(super) fn banner_caller(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<PaneId> {
        if !self.is_a_task_thread(pane) { return Some(pane) }
        let task = self.notice_worker(pane, cx)?;
        self.task_destination(&task, cx).map(|(caller, _)| caller)
    }

    pub(super) fn banner_recipient(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<assistant_notifications::Recipient> {

        let pane = self.banner_caller(pane, cx)?;
        let people = self.assistants_seen();
        let tie = self.tie_of_pane(pane, &people.snapshot, cx)?;
        Some(assistant_notifications::Recipient {
            assistant: tie.assistant.as_str().to_owned(),
            binding: tie.binding?.as_str().to_owned(),
            task: None,
        })
    }

    pub(crate) fn notice_sender(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<String> {
        if self.is_a_task_thread(pane) {
            let task = self.notice_worker(pane, cx)?;
            return self.assistants_seen().snapshot.get(&task.owner).map(|one| one.name.clone());
        }
        self.assistant_tab_name(pane, cx)
    }

    pub(super) fn task_notice_allowed(&self, pane: PaneId, kind: notify::Kind, cx: &gpui_kit::App) -> bool {
        // Only the committed result owns the end. Generic worker status can
        // also fire during transcript replay, before the outcome is known.
        if matches!(kind, notify::Kind::Finished | notify::Kind::Failed) { return false }
        let Some(task) = self.notice_worker(pane, cx) else { return false };
        crate::notify::assistant_allowed(task.owner.as_str(), kind)
    }

    /// How many problems nobody has looked at yet, in the whole list: the count of the menu's row.
    pub(super) fn notices_unseen(&self) -> usize {
        self.notices_list.list.unseen_problems()
    }

    /// How many of them the `...` of a pane is to wear a dot for: the ones that came from that pane, and the ones of the window itself on the pane in front.
    pub(super) fn notices_unseen_at(&self, id: PaneId) -> usize {
        let front = self.tabs.get(self.active).is_some_and(|tab| tab.focused == id);
        self.notices_list.list.unseen_problems_at(id, front)
    }

    /// The Thread (the name of its tab) and the agent that a notice of a pane is from.
    fn notice_source(&self, id: PaneId, cx: &gpui_kit::App) -> (String, String) {
        if let Some(name) = self.notice_sender(id, cx) { return (self.pane_name(id, cx), name) }
        let agent = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat().map(|log| log.who.clone())).unwrap_or_default();
        (self.pane_name(id, cx), agent)
    }

    /// Puts a notice in the list, and gives its number. The time is the clock's, in seconds since 1970 (`update_check::now`, as the update list's ages are). A notice
    /// that comes while the list is open is seen as it comes.
    pub(super) fn tell_notice(&mut self, notice: Notice, cx: &mut Context<Self>) -> u64 {
        let id = self.notices_list.list.tell(notice, crate::update_check::now());
        if self.notices_list.open {
            self.notices_list.list.see_all();
        }
        cx.notify();
        id
    }

    /// What the line at the foot said (`notice.rs`): a fact, or a problem where it said that something went wrong. The same words told again are one row. A message of more than
    /// one line (what a program said of why a push failed) is the row's sentence on one line and its own lines behind `Show full message`, where they are read as they were said.
    pub(super) fn notice_of_the_foot(&mut self, text: &str, bad: bool, cx: &mut Context<Self>) {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.is_empty() {
            return;
        }
        let lines = if text.trim().contains('\n') { text.trim().to_string() } else { Default::default() };
        let notice = if bad { Notice::problem(words.clone()) } else { Notice::fact(words.clone()) };
        self.tell_notice(notice.with_details(lines).keyed(format!("foot: {words}")), cx);
    }

    /// An agent said of its tool servers what the Thread does not show (`TerminalEvent::Aside`): it is put together with what that Thread said before, and told as the
    /// Thread's one notice of the servers that are there and one of the servers that were left out.
    pub(super) fn aside_told(&mut self, id: PaneId, aside: Aside, cx: &mut Context<Self>) {
        let Some(said) = self.notices_list.told.entry(id).or_default().take(aside) else { return };
        let (thread, agent) = self.notice_source(id, cx);
        let notice = if said.problem { Notice::problem(said.words) } else { Notice::fact(said.words) };
        let notice = notice.about(id, thread, agent).keyed(format!("{}-{id}", said.key));
        self.tell_notice(notice.with_details(said.details.unwrap_or_default()), cx);
    }

    /// A command that ran long ended in a pane that nobody was looking at: what the pane would have said is kept, so that it is not lost with the banner.
    pub(super) fn job_noted(&mut self, id: PaneId, text: &str, window: &Window, cx: &mut Context<Self>) {
        if self.watched(id, window) {
            return;
        }
        let (thread, agent) = self.notice_source(id, cx);
        self.tell_notice(Notice::fact(text).about(id, thread, agent), cx);
    }

    /// What the end of an agent's own update came to (`agent_update.rs`): the agent is on its new version, or the update did not take. The tab that was closed is the
    /// person's own act and says nothing.
    pub(super) fn agent_update_noted(&mut self, key: &str, ending: &Ending, cx: &mut Context<Self>) {
        let Some(name) = crate::vendors::by_key(key).map(|vendor| vendor.spec().display_name) else { return };
        let (notice, details) = match ending {
            Ending::Took { now } => (Notice::fact(tr_f!("{name} is now on {now}", name = name, now = now)), None),
            Ending::DidNotTake { still } => (Notice::problem(tr_f!("{name} is still on {still}: the update did not take", name = name, still = still)), None),
            Ending::Unread { why } => (Notice::problem(tr_f!("The version of {name} could not be read after its update", name = name)), Some(why.clone())),
            Ending::NotEnded => (Notice::problem(tr_f!("The update of {name} did not end: look at its tab", name = name)), None),
            Ending::NotRun => (Notice::fact(tr_f!("The update line of {name} was not run", name = name)), None),
            Ending::Closed => return,
        };
        let notice = notice.of_agent(name).keyed(format!("update-{key}"));
        let id = self.tell_notice(notice.with_details(details.unwrap_or_default()), cx);
        // The list of updates is open and its row says where the agent is (`Still on 1.19.6: the update did not change it`): the person has it in front of them, so it is kept and no dot is lit on a
        // `...` for a thing that was read where it happened. Told with the list shut, it is the only trace and lights the dot.
        if self.update.list {
            self.notices_list.list.see(id);
        }
    }

    /// The list opens, or shuts. Opening it sees everything in it.
    pub(super) fn toggle_notices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notices_list.open {
            self.close_notices(window, cx);
            return;
        }
        self.notices_list.open = true;
        self.notices_list.list.see_all();
        let focus = self.notices_list.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The list is shut, and the keyboard goes back to the pane that had it.
    pub(super) fn close_notices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.notices_list.open) {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// A row is pressed: the list is shut and the pane it is about comes to the front, if it is still there.
    fn notice_go(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let mut report = None;
        let pane = if let Some(route) = self.notices_list.task_routes.get(&id) {
            if self.notices_list.list.get(id).is_none() { return }
            self.routed_task(route, cx).map(|(pane, task)| {
                report = Some(task);
                pane
            })
        } else {
            self.notices_list.list.get(id).and_then(|notice| notice.pane).filter(|pane| self.panes.contains_key(pane))
        };
        if pane.is_none() && self.notices_list.task_routes.contains_key(&id) {
            self.say_here(tr!("The original Thread is not open").to_string(), true, cx);
            return;
        }
        self.close_notices(window, cx);
        if let Some(pane) = pane {
            if !self.reveal_or_say(pane, window, cx) { return }
            if let Some(route) = self.notices_list.task_routes.get(&id) { route.acknowledge(); }
            if let Some(task) = report { self.reveal_task_report(pane, task, cx); }
        }
    }

    /// The card of the list, over the panes at the right under the bar, or nothing while it is shut. It is the update list's card in the way it stands, shuts and
    /// takes the keyboard.
    pub(super) fn render_notices_overlay(&mut self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        // A list that was open when the switch went off is gone; the keyboard it held goes back to the pane.
        if !self.notices_list.open && self.notices_list.focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
        if !self.notices_list.open {
            return None;
        }
        let focus = self.notices_list.focus.clone()?;
        let (width, _) = size;
        let wide = (width - 2.0 * INSET).max(0.0);
        let now = crate::update_check::now();
        let rows: Vec<Notice> = self.notices_list.list.newest_first().cloned().collect();
        let mut head = div().flex().items_center().justify_between().child(anatomy::head(&theme, tr!(NOTICES), std::iter::empty()));
        if !rows.is_empty() {
            head = head.child(probe::named(
                widgets::button("notices-clear", tr!("Clear all"), widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.notices_list.list.clear();
                    for route in this.notices_list.task_routes.values() { route.acknowledge(); }
                    this.notices_list.task_routes.clear();
                    this.notices_list.details.clear();
                    cx.notify();
                })),
                || "notices-clear".to_string(),
            ));
        }
        let mut list = self
            .hung_from_the_bar(anatomy::frame(&theme, Tone::Floating).absolute())
            .right(px(INSET))
            .w(px(wide.min(LIST_WIDTH)))
            .p(px(anatomy::PAD))
            .gap(px(anatomy::GAP))
            // What is inside is not "anywhere else".
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(head);
        if rows.is_empty() {
            list = list.child(probe::named(anatomy::sub(theme.text_dim).child(tr!(NOTHING)), || "notices-empty".to_string()));
        } else {
            let mut body = div().id("notices-body").flex().flex_col().gap(px(anatomy::GAP)).max_h(px(LIST_ROOM)).overflow_y_scroll();
            for (at, notice) in rows.iter().enumerate() {
                if at > 0 {
                    body = body.child(design::divider(&theme, Tone::Floating));
                }
                body = body.child(self.notice_row(notice, now, cx));
            }
            list = list.child(body);
        }
        let close = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_notices(window, cx));
        let close_again = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_notices(window, cx));
        Some(
            div()
                .id("notices-layer")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.close_notices(window, cx);
                    }
                }))
                .on_mouse_down(MouseButton::Left, close)
                .on_mouse_down(MouseButton::Right, close_again)
                .child(controls::mount(probe::named(list, || "notices-list".to_string()), "notices-list"))
                .into_any_element(),
        )
    }

    /// One row: a dot for a problem (a fact has none), its sentence (two lines at the most while the row is shut), who it is from and how long ago, the same `Show full message` that a card has
    /// where there is more to read (the raw lines of what was said, or a sentence that is longer than its lines), and the row's own X.
    fn notice_row(&self, notice: &Notice, now: u64, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = notice.id;
        let task_row = self.notices_list.task_routes.contains_key(&id);
        let open = self.notices_list.details.contains(&id);
        let whose = match (notice.thread.is_empty(), notice.agent.is_empty()) {
            (false, false) if notice.thread != notice.agent => format!("{} \u{b7} {}", notice.agent, notice.thread),
            (false, _) => notice.thread.clone(),
            (true, false) => notice.agent.clone(),
            (true, true) => String::new(),
        };
        let age = crate::elapsed::ago(now.saturating_sub(notice.when));
        let sub = if whose.is_empty() { age } else { format!("{whose} \u{b7} {age}") };
        let lines: Vec<String> = notice
            .details
            .iter()
            .flat_map(|details| details.lines())
            .map(str::trim_end)
            .filter(|line| !line.is_empty())
            .take(DETAIL_LINES)
            .map(str::to_string)
            .collect();
        let go = cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.notice_go(id, window, cx);
        });
        let (head, rest) = head_and_rest(&notice.words, &lines);
        let long = words_are_long(head);
        let toggle = (!lines.is_empty() || long).then(|| {
            // What opens is the raw lines where there are some, else the sentence itself, which is cut by its lines while the row is shut: the words are the card's, for it is the one message.
            let label = if open { tr!("Collapse message") } else { tr!("Show full message") };
            probe::named(
                div()
                    .id(("notice-details", id as usize))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .lit_shaped(&theme, Lit::Link)
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if !this.notices_list.details.remove(&id) {
                            this.notices_list.details.insert(id);
                        }
                        cx.notify();
                    })),
                move || format!("notices-details-{id}"),
            )
        });
        let dismiss = probe::named(
            controls::small_button(("notice-dismiss", id as usize), assets::CLOSE, theme).tip(tr!("Dismiss"), None).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.notices_list.list.dismiss(id);
                if let Some(route) = this.notices_list.task_routes.remove(&id) { route.acknowledge(); }
                this.notices_list.details.remove(&id);
                cx.notify();
            })),
            move || format!("notices-dismiss-{id}"),
        );
        let dot = (notice.kind == Kind::Problem).then(|| widgets::dot(theme.waiting, 7.0));
        probe::named(
            div()
                .id(("notice-row", id as usize))
                .when(task_row, |row| probe::named(row, || "notices-task".to_string()))
                .flex()
                .items_start()
                .gap(px(design::SM))
                .cursor_pointer()
                .on_click(go)
                .child(div().flex_none().w(px(7.0)).pt(px(6.0)).children(dot))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .min_w_0()
                                .text_size(px(13.0))
                                .line_height(px(18.0))
                                .text_color(theme.text)
                                // The headline is what the card says shut and over its lines: the first line of what a program said, or the sentence where the lines are details under it. A headline that is more
                                // than its two lines shows two of them while the row is shut and all of it when it is open; the rest of what was said stands under it, so that no line is said twice.
                                .when(long && !open, |words| words.line_clamp(WORDS_LINES).text_ellipsis())
                                .child(SharedString::from(head.to_string())),
                        )
                        .child(anatomy::sub(theme.text_faint).child(SharedString::from(sub)))
                        .children(toggle)
                        .children((open && !rest.is_empty()).then(|| {
                            probe::named(
                                div()
                                    .flex()
                                    .flex_col()
                                    // A little air between the lines, so that where one of them ends and the next begins is seen when each takes several rows of the card.
                                    .gap(px(2.0))
                                    .text_size(px(11.5))
                                    .line_height(px(16.0))
                                    .text_color(theme.text_dim)
                                    .children(rest.iter().map(|line| div().child(SharedString::from(line.clone())))),
                                move || format!("notices-details-lines-{id}"),
                            )
                        })),
                )
                .child(div().flex_none().child(dismiss)),
            move || format!("notices-row-{id}"),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_row_counts_only_problems_that_nobody_has_seen() {
        assert_eq!(menu_words(0), "Notices");
        assert_eq!(menu_words(2), "Notices (2)");
    }

    #[test]
    fn an_open_row_says_the_first_line_over_the_rest_where_the_lines_are_its_own_sentence() {
        let lines: Vec<String> = ["Push failed: the remote said no:", "  remote: error: one", "remote: error: two"].map(String::from).to_vec();
        let words = "Push failed: the remote said no: remote: error: one remote: error: two";
        assert_eq!(head_and_rest(words, &lines), ("Push failed: the remote said no:", &lines[1..]));
        let details: Vec<String> = ["Library: left out", "Docs: left out"].map(String::from).to_vec();
        assert_eq!(head_and_rest("2 tool servers were left out", &details), ("2 tool servers were left out", &details[..]), "details under a sentence of their own are all read");
        assert_eq!(head_and_rest("Nothing", &[]), ("Nothing", &[][..]));
    }

    #[test]
    fn a_sentence_is_long_when_it_takes_more_than_the_two_lines_a_shut_row_gives_it() {
        assert!(!words_are_long("Worktree removed"));
        assert!(!words_are_long(&"x".repeat(WORDS_LONG)), "as many letters as the limit are not more");
        assert!(words_are_long(&"x".repeat(WORDS_LONG + 1)));
        assert!(words_are_long(&"\u{44b}".repeat(WORDS_LONG + 1)), "a letter is a letter, however many bytes it takes");
    }
}

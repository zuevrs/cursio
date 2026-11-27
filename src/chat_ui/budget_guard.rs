//! The budget of a Task, on the side of its Thread (b1721). A Task is a Worktree that Cursio made, and the setting `task_budget` says in dollars what the agents that work in it may cost
//! (`task_budget.rs` has the rules and the file). A Thread in a Task looks at what the Task has cost at each program news (`sync`): what the Threads recorded in its folder and the Thread's own
//! figure, whichever is more, read from the disk again only when the Thread's own figure changes. When that comes to the budget and what the person added to this Task, the agent that is at work is
//! told to stop, ONCE, with a plain line in the Thread, and ONE card over the field says so with `Add`. A stop that did not go through (the link to the session server was down) stays owed: each look asks
//! it again, with no line of its own, until it does. While the card stands nothing is sent, by any road that
//! `words_wait` holds back: not the Return key, not what was said while the agent started. A stop, a setting and the answer to a question of the agent's go through.
//!
//! `Add` gives the Task whole budgets, as many as it takes to have room again (`task_budget::to_add`), and keeps that for the folder of the Task, so that it holds when the Thread is opened again. A
//! Thread whose agent does not say what its turns cost, or that is not in a Task, or whose window has no budget set, is not touched. The setting reaches a Thread by a push of the window
//! (`set_task_budget`), because `sync` runs while the window is being updated and cannot ask it.

use super::compact_offer::{DOT, WORDS_LEAST};
use super::*;
use crate::task_budget;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What the card asks.
pub(super) const TITLE: &str = tr_const!("This Task has used its budget");

/// What the Thread keeps of the budget: the number the window said, the Task that its folder is in and what the person added to it, what the Task has cost and the figure of the Thread that
/// it was read at, whether the budget stands spent, and whether the stop that it called for is still owed.
#[derive(Default)]
pub(super) struct Memory {
    limit: Option<u32>,
    folder: Option<String>,
    task: Option<PathBuf>,
    added: u32,
    spent: u64,
    seen: Option<u64>,
    stands: bool,
    /// The budget came to be spent while the agent was at work and the stop did not go through: it is asked again at each look, until it does or the agent is not at work or the budget is not spent (b4309).
    stop_owed: bool,
}

impl Memory {
    /// A Thread that is made with the number that the file says.
    pub(super) fn of(limit: Option<u32>) -> Self {
        Self { limit, ..Self::default() }
    }
}

/// What the card says under its title: what the Task has cost of what it may.
pub(super) fn body_words(spent: u64, allowed: u32) -> String {
    tr_f!(
        "It has cost {spent} of its {allowed}. Nothing is sent until you add to the budget",
        spent = task_budget::spent_said(spent),
        allowed = task_budget::dollars_said(allowed)
    )
}

/// The button that gives the Task room again.
pub(super) fn add_words(by: u32) -> String {
    tr_f!("Add {amount}", amount = task_budget::dollars_said(by))
}

/// The line that the Thread keeps where the agent was stopped for the budget.
pub(super) fn note_words(spent: u64, allowed: u32) -> String {
    tr_f!("Stopped: this Task cost {spent}, over its budget of {allowed}", spent = task_budget::spent_said(spent), allowed = task_budget::dollars_said(allowed))
}

impl ChatView {
    /// The window says what a Task may cost (`task_budget`, none is no budget): a Thread that is open takes it up at once, and what waited for room goes if there is room now.
    pub fn set_task_budget(&mut self, limit: Option<u32>, cx: &mut Context<Self>) {
        if self.budget.limit == limit {
            return;
        }
        self.budget.limit = limit;
        self.budget.seen = None;
        self.budget_look(cx);
        self.flush_held(cx);
        cx.notify();
    }

    /// Whether the budget of this Task stands spent: the field takes words and sends none.
    pub(super) fn budget_stands(&self) -> bool {
        self.budget.stands
    }

    /// Whether what the person says waits for an answer over the field: the spent budget.
    pub(super) fn words_wait(&self) -> bool {
        self.budget_stands()
    }

    /// Looks at what the Task has cost, at each `sync`, and when a press of Return is about to say something (`send_with`): the Task may have cost more through another Thread since this one looked. A Thread with no
    /// budget returns at the first line, and a Thread that is not in a Task never reads the disk but once for its folder.
    pub(super) fn budget_look(&mut self, cx: &mut Context<Self>) {
        let Some(limit) = self.budget.limit else {
            self.budget.stands = false;
            return;
        };
        let here = self.agent_is_here();
        let Some((folder, own, working)) = self.terminal.read(cx).chat().map(|log| {
            let own = log.usage.as_ref().and_then(|usage| usage.cost.as_ref()).map_or(0, |cost| task_budget::nanos_of(cost.amount, &cost.currency));
            (log.folder_text_here(here), own, log.working.is_some())
        }) else {
            return;
        };
        if self.budget.folder != folder {
            self.budget.task = folder.as_deref().and_then(|folder| crate::worktree::made_in(Path::new(folder))).map(|task| task.root);
            self.budget.added = self.budget.task.as_deref().map_or(0, task_budget::added_for);
            self.budget.folder = folder;
            self.budget.spent = 0;
            self.budget.seen = None;
        }
        let Some(task) = self.budget.task.clone() else {
            self.budget.stands = false;
            return;
        };
        if self.budget.seen != Some(own) {
            self.budget.seen = Some(own);
            self.budget.spent = self.budget.spent.max(crate::thread_usage::cost_nanos_in(&task, SystemTime::now())).max(own);
        }
        let over = task_budget::spent_up(Some(limit), self.budget.added, self.budget.spent);
        if std::mem::replace(&mut self.budget.stands, over) == over {
            // The budget stood spent already: a stop that was owed at the crossing and did not go through is asked again here, for it was asked once and the card stands from the first look.
            if self.budget.stop_owed {
                self.budget.stop_owed = over && working && !self.stopping(cx) && !self.stop_again(cx);
            }
            return;
        }
        self.budget.stop_owed = false;
        if over && working {
            if !self.stopping(cx) {
                self.stop(cx);
            }
            // Where the stop did not go through (`stop` says so in red) each look from here asks it again.
            self.budget.stop_owed = !self.stopping(cx);
            let said = note_words(self.budget.spent, limit.saturating_add(self.budget.added));
            self.terminal.update(cx, |terminal, cx| terminal.note_plainly(&said, cx));
        }
        cx.notify();
    }

    /// Asks the agent to stop once more, for a stop that did not go through (`stop_owed`), with no line when it cannot be told: `stop` says in red that it was not sent, that line wakes the Thread to look
    /// again, and the look would ask again, without end. Whether it went through.
    fn stop_again(&mut self, cx: &mut Context<Self>) -> bool {
        let cancel = chat::Input::Cancel;
        #[cfg(all(test, feature = "offscreen"))]
        window_tests::told(&cancel);
        if !self.terminal.read(cx).send_chat(&cancel) {
            return false;
        }
        // The wait for the agent to hear it begins with the first stop of the turn that went through, as `stop` has it.
        self.stop_wait = self.stop_wait.sent(self.stop_asked, widgets::now());
        self.stop_asked = true;
        true
    }

    /// A look that reads the disk again, for the moment before a message goes.
    pub(super) fn budget_look_again(&mut self, cx: &mut Context<Self>) {
        self.budget.seen = None;
        self.budget_look(cx);
    }

    /// `Add`: the Task is given the room that it needs, the amount is kept for its folder, and what waited goes.
    fn budget_add(&mut self, cx: &mut Context<Self>) {
        let (Some(limit), Some(task)) = (self.budget.limit, self.budget.task.clone()) else { return };
        let by = task_budget::to_add(limit, self.budget.added, self.budget.spent);
        self.budget.added = task_budget::add_for(&task, by, self.budget.added, SystemTime::now());
        self.budget_look(cx);
        self.flush_held(cx);
        cx.notify();
    }

    /// The card over the field, or none where the budget is not spent (see the top of this file). `asking` is a question of the agent's standing over the field, which has the place.
    pub(super) fn budget_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-budget");
        if asking || !self.budget.stands {
            return None;
        }
        let limit = self.budget.limit?;
        let theme = self.theme;
        let by = task_budget::to_add(limit, self.budget.added, self.budget.spent);
        let title = div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(S2))
            .child(widgets::dot(theme.waiting, DOT))
            .child(named(
                div().flex_1().min_w_0().text_size(px(THREAD_ROW)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(tr!(TITLE))),
                || "chat-budget-title".to_string(),
            ));
        let body = named(
            div()
                .w_full()
                .min_w_0()
                .pl(px(DOT + S2))
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .child(SharedString::from(body_words(self.budget.spent, limit.saturating_add(self.budget.added)))),
            || "chat-budget-body".to_string(),
        );
        let words = div().flex_1().min_w(px(WORDS_LEAST)).flex().flex_col().gap(px(S1)).child(title).child(body);
        let add = named(
            widgets::button("chat-budget-add", SharedString::from(add_words(by)), widgets::Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.budget_add(cx))),
            || "chat-budget-add".to_string(),
        );
        let buttons = div().flex_none().flex().items_center().gap(px(S2)).child(add);
        let card = div()
            .w_full()
            .min_w_0()
            .p(px(S3))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(S3))
            .rounded(px(design::R_PANEL))
            .bg(field_ground(theme))
            .edged(design::edge_on(&theme, field_ground(theme)))
            .child(words)
            .child(buttons);
        Some(named(div().w_full().min_w_0().pb(px(S2)).child(named(card, || "chat-budget".to_string())), || "chat-budget-strip".to_string()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_and_the_line_name_what_was_spent_and_what_is_allowed() {
        let body = body_words(10_370_000_000, 30);
        assert!(body.contains("$10.37") && body.contains("$30"), "{body}");
        let note = note_words(10_370_000_000, 10);
        assert!(note.contains("$10.37") && note.contains("$10"), "{note}");
        assert!(add_words(20).contains("$20"));
    }

    #[test]
    fn a_thread_is_made_with_the_number_of_the_file_and_nothing_spent() {
        let memory = Memory::of(Some(10));
        assert_eq!((memory.limit, memory.added, memory.spent, memory.stands), (Some(10), 0, 0, false));
        assert_eq!(Memory::of(None).limit, None);
    }
}

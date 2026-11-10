//! One word to continue them all (`build230`, item 4; his A703). Agents of one plan share a limit, so a person who left five Threads working
//! comes back to five Threads that stopped at the same limit, and the limit's reset tells each of them in turn. When two or more Threads were stopped
//! by the same limit and it has reset, the banner of each has a second button, `Continue all 3`, and the palette has `Continue all stopped Threads`.
//!
//! Each Thread is told what its own `Continue` would tell it (`ChatView::continue_from_banner`: the one word `continue`, as a message of the person's
//! own, only to the conversation it stopped in and only while it stands where the limit left it), once, in the order the Threads were stopped, and
//! two seconds apart so that the reset is not hit by a burst of messages. A Thread that stands there no more (the person went on by hand, or it holds
//! another conversation, or it is gone) is skipped, and nothing is waited for on its account. A Thread whose limit line offers `Continue with Codex`
//! is not carried to another agent: that is a change of agent, which is the person's to choose, and the word `continue` is what is said to it.
//!
//! The Threads that this is for are the ones whose limit HAS reset and that were read as stopped at it (`limit_resume::Came`, noted by `note_came` as
//! the look takes each reset), so a Thread whose limit holds is never told early, and a Thread whose limit was not read is not in it. Two are stopped by
//! the SAME limit when one agent runs both and their resets are within `SAME_LIMIT` of each other: a time said in words (`try again in 2 hours`) is
//! counted from the moment the stop was read, so the resets of one window come some seconds apart, and another window of the agent is hours away.
//! A muted tab is told of nothing by a banner, but it is a Thread that stopped at the limit all the same, and it is in the group.

use super::limit_resume::{Came, stands_at};
use super::notify_actions::Declined;
use super::*;
use crate::config::LimitWait;

/// The most that the resets of two Threads of one agent may be apart, in seconds, for them to be taken as stopped by the same limit.
const SAME_LIMIT: i64 = 600;

/// The time between the words said to two Threads.
pub(crate) const APART: Duration = Duration::from_secs(2);

/// The line of the window when nothing that a limit stopped is left to go on.
pub(crate) const NOTHING_STOPPED: &str = "No Thread is waiting at a limit";

/// Whether two Threads that came were stopped by the same limit.
fn same_limit(one: &Came, other: &Came) -> bool {
    one.who == other.who && (one.resets_at - other.resets_at).abs() <= SAME_LIMIT
}

impl Workspace {
    /// A Thread's limit has reset (`wait`): if it still stands where the limit left it, it is one of those that `Continue all` is for. Called at the look
    /// that takes the reset, with the banner or without it.
    pub(super) fn note_came(&mut self, wait: &LimitWait, now: i64, cx: &Context<Self>) {
        let Some(id) = self.pane_of_thread(&wait.thread, cx) else { return };
        let Some(pane) = self.panes.get(&id) else { return };
        let terminal = pane.terminal.read(cx);
        let Some(log) = terminal.chat() else { return };
        if pane.chat.is_none() || !stands_at(log, wait.row) {
            return;
        }
        let who = log.who.clone();
        let stopped = self.limit_waits.take_order(&wait.thread);
        self.limit_waits.came(Came { thread: wait.thread.clone(), who, resets_at: wait.resets_at, row: wait.row, stopped }, now);
    }

    /// Whether the Thread that came stands where its limit left it still, in a pane that shows it as a Thread.
    fn stands(&self, came: &Came, cx: &gpui_kit::App) -> bool {
        let Some(id) = self.pane_of_thread(&came.thread, cx) else { return false };
        self.panes.get(&id).is_some_and(|pane| pane.chat.is_some() && pane.terminal.read(cx).chat().is_some_and(|log| stands_at(log, came.row)))
    }

    /// The Threads that were stopped by the same limit as `thread` (which is one of them) and stand there still, the one that stopped first first.
    /// None for a Thread that is not known to have come.
    pub(super) fn stopped_with(&self, thread: &str, cx: &gpui_kit::App) -> Vec<String> {
        let came = self.limit_waits.came_list();
        let Some(this) = came.iter().find(|came| came.thread == thread) else { return Vec::new() };
        let mut group: Vec<&Came> = came.iter().filter(|other| same_limit(this, other) && self.stands(other, cx)).collect();
        group.sort_by_key(|came| came.stopped);
        group.into_iter().map(|came| came.thread.clone()).collect()
    }

    /// Every Thread that was stopped by a limit that has reset and stands there still, the one that stopped first first: what the palette's
    /// `Continue all stopped Threads` goes through, whatever the agent.
    pub(super) fn stopped_by_limits(&self, cx: &gpui_kit::App) -> Vec<String> {
        let mut group: Vec<&Came> = self.limit_waits.came_list().iter().filter(|came| self.stands(came, cx)).collect();
        group.sort_by_key(|came| came.stopped);
        group.into_iter().map(|came| came.thread.clone()).collect()
    }

    /// The Thread `thread` is told `continue`, as its own button says it. Why it was not: the Thread is gone (no pane holds it as a Thread), or it
    /// stands there no more, or the word could not go (`Declined`).
    fn continue_thread(&mut self, thread: &str, cx: &mut Context<Self>) -> Result<(), Declined> {
        let Some(id) = self.pane_of_thread(thread, cx) else { return Err(Declined::Gone) };
        let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone()) else { return Err(Declined::Gone) };
        chat.update(cx, |view, cx| view.continue_from_banner(thread, cx))
    }

    /// Whether the Thread `thread` is a Thread that came and stands where its limit left it.
    fn still_stands(&self, thread: &str, cx: &gpui_kit::App) -> bool {
        self.limit_waits.came_list().iter().find(|came| came.thread == thread).is_some_and(|came| self.stands(came, cx))
    }

    /// Tells each of these Threads `continue`, in this order: the first that still stands now, each of the others `APART` after the one before, and
    /// one that stands no more when its turn comes is skipped with no wait. Whether a word went: none when no Thread of them stands, and none when the
    /// Threads are those that a run in progress has still to tell (`Declined::Going`: a second press does not tell a Thread twice). A word that could
    /// not go (the link is down, a sign-in goes on) ends it, and the window says why.
    pub(super) fn continue_these(&mut self, threads: Vec<String>, cx: &mut Context<Self>) -> Result<(), Declined> {
        let asked = threads.len();
        let threads: Vec<String> = threads.into_iter().filter(|thread| !self.limit_waits.going.contains(thread)).collect();
        if threads.is_empty() && asked > 0 {
            return Err(Declined::Going);
        }
        let mut rest = threads.into_iter();
        let mut first = Err(Declined::Moved);
        for thread in rest.by_ref() {
            match self.continue_thread(&thread, cx) {
                Ok(()) => {
                    first = Ok(());
                    break;
                }
                Err(Declined::Moved | Declined::Gone) => {}
                Err(declined) => return Err(declined),
            }
        }
        let rest: Vec<String> = rest.collect();
        if first.is_ok() && !rest.is_empty() {
            self.limit_waits.going.extend(rest.iter().cloned());
            cx.spawn(async move |this, cx| {
                // Whether `APART` has gone by since the last word: a Thread that went on by hand while its turn was awaited has had its two seconds, and
                // the one after it does not wait for them again.
                let mut waited = false;
                for thread in &rest {
                    let stands = this.update(cx, |this, cx| this.still_stands(thread, cx)).unwrap_or(false);
                    if !stands {
                        continue;
                    }
                    if !waited {
                        cx.background_executor().timer(APART).await;
                        waited = true;
                    }
                    let Ok(said) = this.update(cx, |this, cx| this.continue_thread(thread, cx)) else { return };
                    match said {
                        Ok(()) => waited = false,
                        Err(Declined::Moved | Declined::Gone) => {}
                        Err(declined) => {
                            let _ = this.update(cx, |this, cx| this.notice(declined.words(), true, cx));
                            break;
                        }
                    }
                }
                let _ = this.update(cx, |this, _| {
                    for thread in &rest {
                        this.limit_waits.going.remove(thread);
                    }
                });
            })
            .detach();
        }
        first
    }

    /// `Continue all` that was pressed on the banner of a limit's reset, for the Thread of `pane`, which held the conversation `thread` when the
    /// banner was told: every Thread stopped by the same limit that stands there still is told `continue` (`continue_these`). A press that did
    /// nothing is said in a line of the window, except for a pane that is gone, which has nothing to say it to. The window is not brought forward and
    /// nothing takes the keyboard.
    pub(crate) fn continue_all_from_banner(&mut self, pane: PaneId, thread: &str, cx: &mut Context<Self>) -> Result<(), Declined> {
        if !self.panes.contains_key(&pane) {
            return Err(Declined::Gone);
        }
        let group = self.stopped_with(thread, cx);
        let outcome = self.continue_these(group, cx);
        if let Err(declined) = outcome {
            self.notice(declined.words(), true, cx);
        }
        outcome
    }

    /// The palette's `Continue all stopped Threads`: every Thread that a limit stopped, whose limit has reset, is told `continue`.
    pub(super) fn continue_all_stopped(&mut self, cx: &mut Context<Self>) {
        let group = self.stopped_by_limits(cx);
        if group.is_empty() {
            self.notice(NOTHING_STOPPED, true, cx);
        } else if let Err(declined) = self.continue_these(group, cx) {
            self.notice(declined.words(), true, cx);
        }
    }

    /// Whether the palette lists `Continue all stopped Threads`: two or more Threads stand stopped by a limit that has reset.
    pub(super) fn has_stopped_threads(&self, cx: &gpui_kit::App) -> bool {
        self.stopped_by_limits(cx).len() >= 2
    }
}

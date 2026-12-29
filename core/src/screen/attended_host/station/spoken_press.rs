//! A press that the person asked for in words, in a call, carried out by the window's own side where the agent cannot be asked for it yet (its client was not offered the tool under the person's yes).
//!
//! It is no new right. It is the agent's own named press (`mcp::press_named_with`: the window is looked at, the one button that the title names is found, one press is asked for) made under the
//! yes that the words were heard under and under no other, through the same controller and the same guards: the lease, its window and its generation, the policy, the person's own yes to a step that
//! needs one, the platform's refusal of a button that is covered or protected. What the person said is the title and nothing else, and nothing here gives the right to work, goes on for the person,
//! picks a button that the title does not name, or asks the agent to try again.
//!
//! One dispatch at most. Keep a verified effect, a refusal before delivery and an unknown effect distinct.
//! Coverage is a specific refusal for which the caller can offer a recovery step.

use super::*;
use crate::screen::attended_agent::mcp;
use std::cell::Cell;

/// Keep the reason local to this dispatch. An unverified press is never a definite refusal.
pub type PressResult = Result<Option<bool>, Covered>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Covered;

// The original three-state view is still exercised by the dispatch and lease tests.
#[cfg(any(test, test_support))]
pub fn voice_press(thread: &str, lease_mark: &str, title: &str, cancelled: &AtomicBool) -> Option<bool> {
    press_result(thread, lease_mark, title, cancelled).unwrap_or(Some(false))
}

/// Resolve one exact title under the original voice grant, off the UI thread.
/// Only a verified change is success. A dispatch with no proof stays unknown.
pub fn press_result(thread: &str, lease_mark: &str, title: &str, cancelled: &AtomicBool) -> PressResult {
    match station_for_the_wait() {
        Some(station) => station.press_by_voice(thread, lease_mark, title, cancelled),
        None => Ok(Some(false)),
    }
}

pub(super) fn result(answer: &Value, sent: bool) -> PressResult {
    let facts = &answer["evidence"];
    if sent && facts["code"] == Code::Occluded.word() {
        // A contradictory receipt is never proof of either a click or a safe refusal.
        if answer["ok"] != false || facts.get("sent").is_some_and(|value| value.as_bool() != Some(false))
            || facts.get("result").is_some()
        {
            return Ok(None);
        }
        return Err(Covered);
    }
    Ok(outcome(answer, sent))
}

/// What the answer to a spoken press comes to for whoever asked for it. `sent` is whether the press was asked of the window at all, which only the host knows: the answer does not say it of a refusal that
/// was made before the window was asked, and a refusal that came after it may be one of a press that had gone out.
pub(super) fn outcome(answer: &Value, sent: bool) -> Option<bool> {
    let evidence = &answer["evidence"];
    if answer["ok"] == true {
        // A step that was carried out says what the window looked like after it. Only a window that changed is proof that the press did something: one that looked as it did, one that is gone and one
        // that nobody could look at again are presses that went out and are not proved.
        return (sent && evidence["result"]["status"] == "changed").then_some(true);
    }
    if !sent {
        return Some(false);
    }
    // It was asked of the window and refused. A step that went out and whose window was not checked after it says so, and a window that is gone may have been closed by the press itself: neither is
    // a refusal of a press that was not made. A refusal with no word of why is not told apart from those.
    if evidence["sent"] == true {
        return None;
    }
    match evidence["code"].as_str() {
        Some(code) if code != Code::WindowGone.word() => Some(false),
        _ => None,
    }
}

/// Lets the next spoken press begin once this one is over, however it ends.
struct Pressing<'a>(&'a AtomicBool);

impl Drop for Pressing<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Station {
    /// `press_result` for this station. Everything it is begun under is read once and pinned: the Thread in front with its agent and its person, the task that the Go made, and the one lease whose
    /// mark the words were heard under. The window is then looked at and pressed under that lease alone (`Live::press_named`), and what it was begun under is read once more right before the press.
    fn press_by_voice(&self, thread: &str, mark: &str, title: &str, cancelled: &AtomicBool) -> PressResult {
        if cancelled.load(Ordering::SeqCst) {
            return Ok(Some(false));
        }
        // One at a time: words that come while a press is being carried out may be the same words heard twice, and are refused and not queued behind it.
        if self.pressing.swap(true, Ordering::SeqCst) {
            return Ok(Some(false));
        }
        let _pressing = Pressing(&self.pressing);
        let known = {
            let seen = self.seen.locked();
            if seen.selected.as_deref() != Some(thread) {
                return Ok(Some(false));
            }
            seen.threads.get(thread).filter(|facts| facts.a_person_is_at_it).cloned()
        };
        let Some(known) = known else { return Ok(Some(false)) };
        // The task is the Go that the window said of the Thread when it was pressed, for that Thread and that agent: a task of another Thread, or of an agent that was switched since, is nobody's here.
        let task = self.task.locked().as_ref().filter(|task| task.thread == thread && task.blocks.load(Ordering::SeqCst) == 0 && Arc::ptr_eq(&task.facts, &known)).map(|task| (task.live.clone(), task.serial));
        let Some((live, serial)) = task else { return Ok(Some(false)) };
        // The words were heard under one yes. The lease that the Thread holds now is that one or it is not, and where it is not nothing is bound in its place.
        let Some(lease) = live.controller().lease_facts(thread).map(|facts| facts.id).filter(|id| mcp::mark_of(id) == mark) else { return Ok(Some(false)) };
        let sent = Cell::new(false);
        let go_on = || {
            let wanted = !cancelled.load(Ordering::SeqCst) && self.is_still(thread, serial, &known, &live, &lease);
            sent.set(wanted);
            wanted
        };
        let answer = live.press_named(thread, &lease, title, &go_on);
        let reply = result(&answer, sent.get());
        if reply.is_err() && (cancelled.load(Ordering::SeqCst) || !self.is_still(thread, serial, &known, &live, &lease)) {
            return Ok(Some(false));
        }
        reply
    }

    /// Whether what a press was begun under is the same right before it is sent: the Thread is still in front with what the window said of it, its task is the one that the press began under, and its
    /// lease is the same yes and is not held back. A press that is old by then is not sent.
    fn is_still(&self, thread: &str, serial: u64, known: &Arc<ThreadFacts>, live: &Live, lease: &str) -> bool {
        let in_front = {
            let seen = self.seen.locked();
            seen.selected.as_deref() == Some(thread) && seen.threads.get(thread).is_some_and(|facts| Arc::ptr_eq(facts, known))
        };
        in_front
            && self.task.locked().as_ref().is_some_and(|task| task.serial == serial && task.thread == thread && task.blocks.load(Ordering::SeqCst) == 0)
            && live.controller().lease_facts(thread).is_some_and(|facts| facts.id == lease && !facts.paused)
    }
}

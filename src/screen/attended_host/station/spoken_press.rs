//! A press that the person asked for in words, in a call, carried out by the window's own side where the agent cannot be asked for it yet (its client was not offered the tool under the person's yes).
//!
//! It is no new right. It is the agent's own named press (`mcp::press_named_with`: the window is looked at, the one button that the title names is found, one press is asked for) made under the
//! yes that the words were heard under and under no other, through the same controller and the same guards: the lease, its window and its generation, the policy, the person's own yes to a step that
//! needs one, the platform's refusal of a button that is covered or protected. What the person said is the title and nothing else, and nothing here gives the right to work, goes on for the person,
//! picks a button that the title does not name, or asks the agent to try again.
//!
//! It is sent once. Whoever asks is told one of three things: `Some(true)` only where the window was seen to change after the press, `Some(false)` where the press was refused or taken back and nothing was
//! pressed, and `None` where it was sent and nothing proves what it did, or what came back cannot be told. Nothing is asked again after a press went out, whatever it came to.

use super::*;
use crate::screen::attended_agent::mcp;
use std::cell::Cell;

/// One press for the person's words, for the Thread that heard them, under the yes that carries `lease_mark` (the mark that the wait for the tool gave with the words: `tool_wait_of`), of the one
/// button that `title` names. It is made on the thread that calls it, which waits for the window, so it is called off the interface thread. `cancelled` is read before anything is done and once more
/// right before the press is asked for: a stop, a Thread that is no longer the one in front or another agent in it, or the words taken back, set it, and what is set after that is too late to take back.
///
/// `Some(true)` is a press that was made and that the window was seen to change after. `Some(false)` is a press that was refused, or taken back, with nothing pressed: no yes under that mark, a Thread
/// that is not the one in front or has no task of the person's Go, a lease that is held back or is not for work, a title that names no button or more than one or a protected one, a window that is covered,
/// a step that waits for the person's own yes, another press in the making, or a station that this computer does not have. `None` is a press that went out and is not proved, or what the window said of it is
/// not what a refusal or a step says.
// The voice call is joined to this by the other half of the contract; until it is, nothing in the program calls it.
#[allow(dead_code)]
pub fn voice_press(thread: &str, lease_mark: &str, title: &str, cancelled: &AtomicBool) -> Option<bool> {
    match station_for_the_wait() {
        Some(station) => station.press_by_voice(thread, lease_mark, title, cancelled),
        None => Some(false),
    }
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
    /// `voice_press` for this station. Everything it is begun under is read once and pinned: the Thread in front with its agent and its person, the task that the Go made, and the one lease whose
    /// mark the words were heard under. The window is then looked at and pressed under that lease alone (`Live::press_named`), and what it was begun under is read once more right before the press.
    fn press_by_voice(&self, thread: &str, mark: &str, title: &str, cancelled: &AtomicBool) -> Option<bool> {
        if cancelled.load(Ordering::SeqCst) {
            return Some(false);
        }
        // One at a time: words that come while a press is being carried out may be the same words heard twice, and are refused and not queued behind it.
        if self.pressing.swap(true, Ordering::SeqCst) {
            return Some(false);
        }
        let _pressing = Pressing(&self.pressing);
        let known = {
            let seen = self.seen.locked();
            if seen.selected.as_deref() != Some(thread) {
                return Some(false);
            }
            seen.threads.get(thread).filter(|facts| facts.a_person_is_at_it).cloned()
        };
        let Some(known) = known else { return Some(false) };
        // The task is the Go that the window said of the Thread when it was pressed, for that Thread and that agent: a task of another Thread, or of an agent that was switched since, is nobody's here.
        let task = self.task.locked().as_ref().filter(|task| task.thread == thread && task.blocks.load(Ordering::SeqCst) == 0 && Arc::ptr_eq(&task.facts, &known)).map(|task| (task.live.clone(), task.serial));
        let Some((live, serial)) = task else { return Some(false) };
        // The words were heard under one yes. The lease that the Thread holds now is that one or it is not, and where it is not nothing is bound in its place.
        let Some(lease) = live.controller().lease_facts(thread).map(|facts| facts.id).filter(|id| mcp::mark_of(id) == mark) else { return Some(false) };
        let sent = Cell::new(false);
        let go_on = || {
            let wanted = !cancelled.load(Ordering::SeqCst) && self.is_still(thread, serial, &known, &live, &lease);
            sent.set(wanted);
            wanted
        };
        let answer = live.press_named(thread, &lease, title, &go_on);
        outcome(&answer, sent.get())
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

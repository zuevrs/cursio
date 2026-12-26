//! The agent of a screen is asked which conversation it has BEFORE the press of `Show Thread`, so that the press finds a fresh answer and goes at once (his A1137e, backlog b4250).
//!
//! An agent that is asked what it has (nine of the thirteen: the cards that have `asked_sessions`; Cursor Agent and OpenCode are two of them) keeps no file that Cursio reads. The press of `Show Thread`
//! on its screen asks it `session/list` and holds the Thread until it answers (`Workspace::lookup_switched_session`), and an agent that signs in before it answers (Antigravity's `agy acp` took six
//! seconds) makes the Thread come up six seconds after the press. The answer that the press needs is there long before: the conversation is in the agent's list as soon as the agent has taken the first
//! line. So once a screen has taken a line and has been quiet for a while the window asks, in the background and once, and what the agent says is kept where the press looks for it
//! (`asked::older_than_pane` finds it fresh, `sessions::live_here` takes the conversation out of it), so the press goes back at once.
//!
//! It is silent: the agent is run as the lookup runs it, with no window and no word, and one that ends at once costs the pane nothing. A pane is asked once for each line sent into it, at most
//! `asked::AT_ONCE` agents at a time, never for a folder that was asked within `asked::AHEAD_EVERY`, never while a press is on its way, never for an agent that a package runner would fetch (such an agent
//! is asked only by a press: `Asker::on_click`), never for an agent that keeps files (its press is read from them), never for a screen that already knows its conversation or has a twin in its
//! folder (`has_rival`), and never for a computer far away. A run that a script or a test drives asks nobody ahead unless it says so (`ahead_for_test`): an agent that is asked at a time a script
//! does not expect would change what the script measures.
//!
//! Time is the pane's own: how long it has been quiet (`Terminal::silent_for`) and the moment of its last line (`Terminal::last_line_sent`).

use super::*;
use crate::asked;
use gpui_kit::{EntityId, WeakEntity};
use std::cell::RefCell;
use std::collections::HashMap;

/// How long a screen has taken no output, after the line it took, when its agent is asked: the agent has said its say and waits, so the conversation is in what it lists.
const QUIET: Duration = Duration::from_secs(5);

thread_local! {
    /// What the window keeps of the asks ahead. A window is one thread, and so is a test.
    static AHEAD: RefCell<Ahead> = RefCell::new(Ahead::default());
}

#[derive(Default)]
struct Ahead {
    /// A run that a script or a test drives asks ahead only where it asked for it (`ahead_for_test`).
    wanted: bool,
    /// For each screen, the line that it was asked ahead of (the moment it was sent into it): one ask for each line. A screen is its terminal and not the number of its pane: this memory is the
    /// app's and a window looks at its own panes only, so a number that a look does not find among its panes is as likely a screen of another window (a pane that is torn out into a window of
    /// its own is looked at by that window and no other), and a window that forgot it would have its own look ask for that line again.
    lines: HashMap<EntityId, (WeakEntity<Terminal>, Instant)>,
    /// How many agents are being asked ahead now.
    out: usize,
}

/// Whether this run asks ahead: the app does, a run that a script or a test drives does not unless it asks. It asks the environment with the imported `var`: the words test reads the
/// argument of `env::var_os` as an English text of the window.
fn on() -> bool {
    use std::env::var;
    let driven = cfg!(test) || var("CURSIO_SCRIPT").is_ok();
    !driven || AHEAD.with(|ahead| ahead.borrow().wanted)
}

/// What one ask ahead needs: the screen and the line it was asked ahead of, and what to ask whom, where.
struct Ask {
    screen: Entity<Terminal>,
    line: Instant,
    folder: PathBuf,
    asker: asked::Asker,
}

impl Workspace {
    /// Asks the agent of each screen that has taken a line and has been quiet since, in the background, which conversations it has in the folder, and keeps the answer for the press
    /// (see the head of this file). Called by the look that the window makes for quiet panes, once a second, and cheap when there is nothing to ask.
    pub(in crate::workspace) fn ask_ahead_of_the_press(&mut self, cx: &mut Context<Self>) {
        if !on() || self.machine.is_some() || AHEAD.with(|ahead| ahead.borrow().out) >= asked::AT_ONCE {
            return;
        }
        // While a press is on its way the press asks, and what the pane is held for is what it says.
        if self.panes.values().any(|pane| pane.switching.is_some() || pane.terminal.read(cx).finding_the_conversation()) {
            return;
        }
        // A screen that is gone is forgotten, so that the list does not outgrow the windows: by its terminal being dropped, which says nothing of whose pane it is.
        AHEAD.with(|ahead| ahead.borrow_mut().lines.retain(|_, (screen, _)| screen.upgrade().is_some()));
        let (dir, now) = (crate::config::data_dir(), asked::unix_now());
        let mut due: Vec<Ask> = Vec::new();
        for (&id, pane) in &self.panes {
            let terminal = pane.terminal.read(cx);
            let Some(line) = terminal.last_line_sent().filter(|_| terminal.sent_into_program()) else { continue };
            let done = AHEAD.with(|ahead| ahead.borrow().lines.get(&pane.terminal.entity_id()).is_some_and(|(_, before)| *before >= line));
            if done || terminal.silent_for() < QUIET {
                continue;
            }
            // The screen that knows its conversation goes back to it by its id, and one of an agent that keeps files is read from them: neither is asked.
            let Some(switch) = self.switch_of(id, cx).filter(|switch| switch.from == Form::Terminal && switch.session.is_none()) else { continue };
            let (product, Some(folder)) = (switch.product, switch.cwd.clone()) else { continue };
            if product.keeps_files() || product.spec().asked_sessions.is_none() || self.has_rival(id, &switch, cx) {
                continue;
            }
            if !asked::ahead_is_due(&dir, product.name(), &folder, now) {
                continue;
            }
            // The speculative cache is keyed by product and folder only. A
            // direct lookup cannot select the project's managed account.
            if crate::accounts::active_env_kept(&crate::accounts::accounts_dir(), product, Some(&folder)).is_some() {
                continue;
            }
            let chat = self.chat_command_for(product, None, None);
            let Some(asker) = chat.and_then(|chat| asked::asker_of(product.name(), &chat)).filter(asked::the_list_may_ask) else { continue };
            due.push(Ask { screen: pane.terminal.clone(), line, folder, asker });
        }
        let ceiling = lookup_ceiling();
        for Ask { screen, line, folder, asker } in due {
            if AHEAD.with(|ahead| ahead.borrow().out) >= asked::AT_ONCE {
                break;
            }
            AHEAD.with(|ahead| {
                let mut ahead = ahead.borrow_mut();
                ahead.lines.insert(screen.entity_id(), (screen.downgrade(), line));
                ahead.out += 1;
            });
            let dir = dir.clone();
            cx.spawn(async move |_, cx| {
                // What the agent says is kept by `refresh_direct`; an agent that ends at once, or says nothing, costs nobody anything, and the press that comes asks it itself.
                cx.background_executor()
                    .spawn(async move {
                        let _ = asked::refresh_direct(&dir, &folder, &asker, ceiling);
                    })
                    .await;
                AHEAD.with(|ahead| {
                    let mut ahead = ahead.borrow_mut();
                    ahead.out = ahead.out.saturating_sub(1);
                });
            })
            .detach();
        }
    }
}

/// The ask ahead is on in this test, on its thread, until the guard is dropped (a run that a test drives asks nobody ahead unless it says so). The tests that use this and the three after it
/// are those of `switch_ahead_tests` (Unix, and the window tests of `offscreen`), so these are compiled where they are: on a Windows they would be code that nothing calls.
#[cfg(all(test, feature = "offscreen", unix))]
pub(super) fn ahead_for_test(yes: bool) -> AheadGuard {
    AHEAD.with(|ahead| *ahead.borrow_mut() = Ahead { wanted: yes, ..Ahead::default() });
    AheadGuard
}

/// How many agents are being asked ahead now: what a test reads to see that one was, and that a second look does not ask again.
#[cfg(all(test, feature = "offscreen", unix))]
pub(super) fn asks_out() -> usize {
    AHEAD.with(|ahead| ahead.borrow().out)
}

/// How many panes have been asked ahead of a line: the ask that was made, whether or not it has ended.
#[cfg(all(test, feature = "offscreen", unix))]
pub(super) fn lines_asked() -> usize {
    AHEAD.with(|ahead| ahead.borrow().lines.len())
}

#[cfg(all(test, feature = "offscreen", unix))]
pub(super) struct AheadGuard;

#[cfg(all(test, feature = "offscreen", unix))]
impl Drop for AheadGuard {
    fn drop(&mut self) {
        AHEAD.with(|ahead| *ahead.borrow_mut() = Ahead::default());
    }
}

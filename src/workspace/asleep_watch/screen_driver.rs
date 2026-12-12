//! The window's side of letting an agent on its own screen sleep (`g_asleep_terminal`): the look at each terminal pane, what the window types for the agent's end and for its return, and the
//! keys of a person that wait behind that return. The rule and the stages are `screen.rs` (pure, one test for each reason to stay); this is only where the facts of a pane are gathered and
//! where the lines are sent.
//!
//! Nothing here ends a process: the agent is typed the line that its own documentation names for ending a session (`VendorSpec::exit_line`) at its prompt, as a person would, and the shell's
//! prompt coming back is what says that it went. The line that brings it back is what a restart of the window types (`carry_on::decide`), kept in `pending_carry_on` and in the saved layout
//! BEFORE the exit line is typed: a window that quits, or a computer that stops, between the two still brings the agent back at its next start. A pane that is not a shell, a pane of another
//! computer, a Thread and the view of the omp protocol never sleep this way; they have their own.

use super::screen::{self, Come, Facts, Left, Screen, Seen, Stage, Up, Verdict};
use super::*;
use crate::config::SavedAgent;
use crate::sessions::Product;
use crate::wire::AgentState;
use crate::workspace::carry_on::{self, WhatToDo};
use std::time::Instant;

impl Workspace {
    /// The look at every pane that shows a program's own screen, made with the look at the Threads (`let_threads_sleep_after`): it keeps how long each agent has been quiet, types the agent's exit
    /// line for the one that may go, finds that the shell is back, and brings back the one that a person came to.
    pub(super) fn look_at_screens(&mut self, after: Option<Duration>, window: &Window, cx: &mut Context<Self>) {
        let now = widgets::clock_elapsed();
        let keyboard = self.tabs.get(self.active).map(|tab| tab.focused);
        let here = notify::window_active(window) && self.in_front;
        self.idle.screens.retain(|id, _| self.panes.contains_key(id));
        let ids: Vec<PaneId> = self.panes.keys().copied().collect();
        for id in ids {
            self.look_at_screen(id, after, here && keyboard == Some(id), now, cx);
        }
    }

    /// One pane at one look: what the pane is now, and the step that its stage takes.
    fn look_at_screen(&mut self, id: PaneId, after: Option<Duration>, in_front: bool, now: Duration, cx: &mut Context<Self>) {
        // Whether the program has drawn is asked only of a pane whose agent is being brought back: it is what ends that wait (`while_waking`), and reading a screen as text is the dearest part of
        // a look that is made at every pane about once a second.
        let waking = self.idle.screens.get(&id).is_some_and(|screen| screen.stage.is_waking());
        let Some(seen) = self.screen_seen(id, waking, cx) else {
            return;
        };
        let mut screen = self.idle.screens.remove(&id).unwrap_or_else(|| Screen::new(now, seen.told));
        if self.step_screen(id, &mut screen, &seen, after, in_front, now, cx) {
            self.idle.screens.insert(id, screen);
        }
    }

    /// What the window reads of the pane `id`, in one look at its terminal. `waking`: its agent was told to come back, which is the one time that the screen is read for what it holds.
    pub(super) fn screen_seen(&self, id: PaneId, waking: bool, cx: &gpui_kit::App) -> Option<Seen> {
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        let status = terminal.status.as_ref();
        let program = terminal.process.as_deref();
        let shell_in_front = program.is_some_and(crate::procinfo::is_shell);
        let asks = status.is_some_and(|status| {
            status.state == AgentState::Waiting
                || matches!(status.doing.as_ref().and_then(|doing| doing.now.as_ref()), Some(crate::activity::Now::Asks(_) | crate::activity::Now::Approval(_)))
        });
        Some(Seen {
            told: terminal.status_told(),
            exited: terminal.exited.is_some() || terminal.lost,
            screen: terminal.chat().is_none() && !pane.shows_chat() && !terminal.is_tsp_active() && pane.switching.is_none(),
            shell_pane: terminal.program.is_none(),
            state: status.map(|status| status.state),
            session: status.and_then(|status| status.session.as_deref()).is_some_and(crate::sessions::valid_session_id),
            helpers: status.is_some_and(|status| status.subagents.iter().any(|helper| !helper.done)),
            asking: asks,
            typed: screen::typed_since_done(terminal.typed_since(Instant::now()), terminal.status_age()),
            shell_back: shell_in_front && status.is_none(),
            program_up: program.is_some() && !shell_in_front,
            drew: waking && terminal.drew_since_program_began(),
            keys_waiting: terminal.typing_waits_for_wake(),
            holding: terminal.is_holding_for_wake(),
        })
    }

    /// The step that the stage of a pane takes at a look. Whether the window keeps something for the pane after it.
    #[allow(clippy::too_many_arguments)]
    fn step_screen(&mut self, id: PaneId, screen: &mut Screen, seen: &Seen, after: Option<Duration>, in_front: bool, now: Duration, cx: &mut Context<Self>) -> bool {
        // Typing that is held for a wake in a pane whose stage here holds none: the pane came from another window (a pane that sleeps and goes out takes its held keys with it), or what kept
        // its record was dropped. Nobody brings an agent back there, so the keys are the shell's.
        if screen::stale_hold(screen.stage, seen) {
            self.release_the_keys(id, cx);
        }
        if !seen.screen {
            // A pane that became a Thread, or went on to another form, while its agent slept: what was kept for the wake is not the pane's any more.
            if screen.stage.keeps_a_record() {
                self.give_up_the_wake(id, cx);
            }
            return false;
        }
        match screen.stage {
            Stage::Awake => {
                self.look_at_awake_screen(id, screen, seen, after, in_front, now, cx);
                true
            }
            Stage::Exiting { typed_at } => match screen::after_exit(typed_at, now, seen) {
                Left::Waiting => true,
                Left::Slept => {
                    // The shell's prompt is back: from here a key of the person is for the agent that comes back, and waits for it.
                    if let Some(pane) = self.panes.get(&id) {
                        pane.terminal.read(cx).hold_typing_for_wake();
                    }
                    screen.stage = Stage::Asleep { in_front_since: None };
                    cx.notify();
                    true
                }
                Left::Stayed => {
                    // It did not take the line: its record is not needed, and it is not asked again until it says something new.
                    self.pending_carry_on.remove(&id);
                    *screen = Screen { tried: Some(seen.told), ..Screen::new(now, seen.told) };
                    true
                }
                Left::Gone => {
                    self.pending_carry_on.remove(&id);
                    false
                }
            },
            Stage::Asleep { in_front_since } => {
                let in_front_since = if in_front { in_front_since.or(Some(now)) } else { None };
                match screen::while_asleep(in_front_since.map(|since| now.saturating_sub(since)), seen) {
                    Come::Stay => {
                        screen.stage = Stage::Asleep { in_front_since };
                        true
                    }
                    Come::Wake => {
                        self.wake_screen(id, screen, seen, now, cx);
                        true
                    }
                    Come::Taken => {
                        self.give_up_the_wake(id, cx);
                        false
                    }
                    Come::Gone => {
                        self.pending_carry_on.remove(&id);
                        false
                    }
                }
            }
            Stage::Waking { typed_at, seen_at, told } => {
                let seen_at = seen_at.or_else(|| seen.program_up.then_some(now));
                match screen::while_waking(typed_at, seen_at, told, now, seen) {
                    Up::Waiting => {
                        screen.stage = Stage::Waking { typed_at, seen_at, told };
                    }
                    Up::Release => {
                        // The agent's prompt is up (or the wait for it is over): what the person typed since goes in, in order, and the agent is awake as any other.
                        self.release_the_keys(id, cx);
                        self.pending_carry_on.remove(&id);
                        *screen = Screen::new(now, seen.told);
                    }
                }
                true
            }
        }
    }

    /// The look at an agent that is up (or a pane with none): what happened restarts its quiet, and the one that the rule lets go of is typed its exit line.
    #[allow(clippy::too_many_arguments)]
    fn look_at_awake_screen(&mut self, id: PaneId, screen: &mut Screen, seen: &Seen, after: Option<Duration>, in_front: bool, now: Duration, cx: &mut Context<Self>) {
        // A word of the agent's, or the person at the pane, is something that happened: the quiet begins again.
        if seen.told != screen.told || in_front {
            screen.told = seen.told;
            screen.quiet_since = now;
        }
        // An agent that did not go and has said something since may be asked again, when it is quiet again.
        if screen.tried.is_some_and(|told| told != seen.told) {
            screen.tried = None;
        }
        let mut facts = Facts {
            after,
            now,
            quiet_since: screen.quiet_since,
            screen: true,
            local: self.machine.is_none(),
            shell_pane: seen.shell_pane,
            // The card, the disk and the process list cost a look: they are asked only of an agent that every cheaper fact lets go.
            exit_line: true,
            done: seen.state == Some(AgentState::Done),
            session: seen.session,
            helpers: seen.helpers,
            asking: seen.asking,
            typed: seen.typed,
            in_front,
            tried: screen.tried.is_some(),
            runs_something: false,
            way_back: true,
        };
        if screen::decide(&facts) != Verdict::Sleep {
            return;
        }
        let saved = self.saved_agent_for(id, cx);
        let line = saved.as_ref().and_then(|saved| saved.product.or_else(|| Product::named(&saved.agent))).and_then(|product| product.spec().exit_line);
        facts.exit_line = line.is_some();
        if screen::decide(&facts) != Verdict::Sleep {
            return;
        }
        // What runs in the pane is a sample that the window keeps; the disk is the dearest look and comes last, and is not made again for an agent that has said nothing new.
        facts.runs_something = self.runs_for_screen(id, cx);
        if screen::decide(&facts) != Verdict::Sleep {
            return;
        }
        facts.way_back = saved.as_ref().is_some_and(|saved| self.way_back_of(saved));
        if screen::decide(&facts) != Verdict::Sleep {
            screen.tried = Some(seen.told);
            return;
        }
        if let (Some(saved), Some(line)) = (saved, line) {
            self.let_screen_go(id, screen, saved, line, now, cx);
        }
    }

    /// Whether what a restart would type for this agent is in hand: its resume line, its program on the computer, and its session on its own disk (`carry_on::decide` says it starts it).
    fn way_back_of(&self, saved: &SavedAgent) -> bool {
        matches!(
            carry_on::decide_under(saved, self.resume_rule_for(saved), |binary| self.binary_available(binary), carry_on::session_exists_on_disk),
            WhatToDo::Screen { .. }
        )
    }

    /// Whether anything runs for the agent of a pane that its end would cut short: a program that it started in the shell (a server, a build) that is no agent, or a pane that it started and that is
    /// still something to wait for (`helper_is_busy`).
    fn runs_for_screen(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let programs = self.pane_rows(id, false, cx).iter().any(|row| row.runs() && !row.is_agent());
        let kids = self.panes.iter().any(|(kid, pane)| *kid != id && self.session.parent_pane(*kid) == Some(id) && self.helper_is_busy(*kid, pane, cx));
        programs || kids
    }

    /// Types the agent's own exit line at its prompt. The record that brings it back is made first, in the window and in the saved layout: a window that ends between the two lines still has it.
    fn let_screen_go(&mut self, id: PaneId, screen: &mut Screen, saved: SavedAgent, line: &'static str, now: Duration, cx: &mut Context<Self>) {
        self.pending_carry_on.insert(id, saved);
        self.save_now(cx);
        let request = screen::exit_request(id, line);
        #[cfg(test)]
        self.idle.typed.push((request.clone(), self.pending_carry_on.contains_key(&id)));
        self.session.request(&request);
        screen.stage = Stage::Exiting { typed_at: now };
        cx.notify();
    }

    /// Brings the agent back: what a restart types for it goes into the shell as one line, ahead of what the person typed since, which waits for the agent's prompt (`release_the_keys`). Where the
    /// way back is gone (the session was taken away while the agent slept, its program was removed), the shell stays what it is with the one quiet line that a restart leaves in its place.
    fn wake_screen(&mut self, id: PaneId, screen: &mut Screen, seen: &Seen, now: Duration, cx: &mut Context<Self>) {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        let Some(saved) = self.pending_carry_on.get(&id).cloned() else {
            // Nothing is kept to bring it back by: nothing is typed, and the keys are the shell's.
            self.release_the_keys(id, cx);
            *screen = Screen::new(now, seen.told);
            return;
        };
        let rule = self.resume_rule_for(&saved);
        match carry_on::decide_under(&saved, rule, |binary| self.binary_available(binary), carry_on::session_exists_on_disk) {
            WhatToDo::Screen { command, .. } => {
                // What the agent's rule leaves out of its line is said before the agent is up, as a restart says it.
                if let Some(note) = carry_on::left_out_note(&carry_on::left_out_of(&saved, rule)) {
                    terminal.update(cx, |terminal, cx| terminal.note_quiet_line(&note, cx));
                }
                terminal.read(cx).type_behind_wake(&command);
                screen.stage = Stage::Waking { typed_at: now, seen_at: None, told: seen.told };
            }
            other => {
                if let Some(unstarted) = carry_on::unstarted_of(&saved, &other) {
                    let folder = terminal.read(cx).cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
                    terminal.update(cx, |terminal, cx| carry_on::leave_in_pane(terminal, &unstarted, &folder, cx));
                }
                self.release_the_keys(id, cx);
                self.pending_carry_on.remove(&id);
                *screen = Screen::new(now, seen.told);
            }
        }
        cx.notify();
    }

    /// Sends the keys that were kept while the agent was away, and keeps nothing more.
    fn release_the_keys(&self, id: PaneId, cx: &gpui_kit::App) {
        if let Some(pane) = self.panes.get(&id) {
            pane.terminal.read(cx).release_wake_hold();
        }
    }

    /// The pane is not the one that the record was made for any more: the keys that wait go to the shell, and the record goes.
    fn give_up_the_wake(&mut self, id: PaneId, cx: &gpui_kit::App) {
        self.release_the_keys(id, cx);
        self.pending_carry_on.remove(&id);
    }

    /// A pane that goes out to a window of its own while its agent sleeps takes the agent with it: the line that brings it back is typed now, so that the agent comes up in the pane where the
    /// person has gone with it. What this window keeps of the pane goes with `idle_pane_gone`, which the move calls next; the keys that were held are let go by the look of the window that
    /// has the pane then (`stale_hold`).
    pub(in crate::workspace) fn wake_before_leaving(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(mut screen) = self.idle.screens.remove(&id) else {
            return;
        };
        if matches!(screen.stage, Stage::Asleep { .. })
            && let Some(seen) = self.screen_seen(id, false, cx)
        {
            self.wake_screen(id, &mut screen, &seen, widgets::clock_elapsed(), cx);
        }
        self.idle.screens.insert(id, screen);
    }

    /// Whether the window typed the agent's exit line in this pane and waits for the shell to come back: the program that ends then was asked to, to let it sleep, and nothing has finished
    /// (`finished` says nothing of it: no banner, no tone, no mark on the tab).
    pub(in crate::workspace) fn is_going_to_sleep(&self, id: PaneId) -> bool {
        self.idle.screens.get(&id).is_some_and(|screen| matches!(screen.stage, Stage::Exiting { .. }))
    }

    /// How the agent on the screen of `id` stands for the lists of tabs: let go of, or being brought back (`tab_rest.rs`). None while it is up, and while it is being asked to go (nothing has
    /// ended yet: the lists say nothing either), and for a pane that has no agent on its screen.
    pub(in crate::workspace) fn screen_sleep(&self, id: PaneId) -> Option<mark::Sleep> {
        match self.idle.screens.get(&id)?.stage {
            Stage::Asleep { .. } => Some(mark::Sleep::Asleep),
            Stage::Waking { .. } => Some(mark::Sleep::Waking),
            Stage::Awake | Stage::Exiting { .. } => None,
        }
    }
}

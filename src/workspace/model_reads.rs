//! The window reads the models of the agents by itself (the owner's A1196: the tab of Codex said `No list until a Thread of it opens.` though the window could have asked the agent a minute
//! earlier). One loop looks now and then; WHEN a read starts (the order, the gaps, the one retry, never while a Thread streams) is `models_probe::schedule::next`, a pure function with its own tests, and this
//! file is the window's side of it: which agents have a tab, whether a Thread is streaming, and the thread that a read runs on. The reads leave nothing behind (`models_probe`): a read that makes a session
//! in an agent's own history (dsh) is never one of these, it waits for a person to light its tab. A window of another computer reads nothing here, and neither does a scripted run unless it says so
//! (`models_probe::enabled`).

use super::*;
use crate::models_probe::{self, Turn, schedule};
use std::time::{Duration, Instant};

/// What the window keeps of its reads: the loop that looks.
#[derive(Default)]
pub(super) struct State {
    looking: Option<Task<()>>,
}

impl State {
    /// Whether the loop is started, for a test.
    #[cfg(test)]
    pub(super) fn is_looking(&self) -> bool {
        self.looking.is_some()
    }
}

impl Workspace {
    /// Starts the loop that reads the models of the agents with a tab, from the window's first moments. Nothing is started in a window of another computer or where reads are not allowed.
    pub(super) fn start_reading_models(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || !models_probe::enabled() {
            return;
        }
        let began = Instant::now();
        self.model_reads.looking = Some(cx.spawn(async move |this, cx| {
            let mut wait = schedule::HEAD_START;
            loop {
                cx.background_executor().timer(wait).await;
                match this.update(cx, |this, cx| this.read_models_turn(began, cx)) {
                    Ok(next) => wait = next,
                    Err(_) => return,
                }
            }
        }));
    }

    /// One look: what the timetable says to start is started on a thread of its own, and how long to wait before the next look is given back.
    fn read_models_turn(&mut self, began: Instant, cx: &mut Context<Self>) -> Duration {
        let ready = self.agents_to_read();
        self.read_models_with(&ready, began, cx)
    }

    /// `read_models_turn` for the agents that have a tab (key of the card, name, line that starts it): a test gives its own.
    pub(super) fn read_models_with(&mut self, ready: &[(&'static str, String, String)], began: Instant, cx: &mut Context<Self>) -> Duration {
        let (now, at) = (std::time::SystemTime::now(), Instant::now());
        let candidates: Vec<schedule::Candidate> = ready.iter().map(|(key, _, command)| schedule::Candidate { key, state: models_probe::state_of(key, command, now, at) }).collect();
        let moment = schedule::Moment { since_paint: began.elapsed(), since_last_end: models_probe::since_last_end(), busy: self.a_thread_is_streaming(cx) };
        match schedule::next(&moment, &candidates) {
            schedule::Next::Start(key) => {
                let Some((_, name, command)) = ready.iter().find(|(own, _, _)| *own == key) else { return schedule::RECHECK };
                let retry = candidates.iter().any(|candidate| candidate.key == key && matches!(candidate.state, schedule::State::Failed { .. }));
                let turn = if retry { Turn::Retry { now: at } } else { Turn::First };
                if let Some(job) = models_probe::begin_turn(key, name, command, now, turn) {
                    cx.background_executor().spawn(async move { job.run() }).detach();
                }
                schedule::RECHECK
            }
            schedule::Next::Wait(left) => left,
            schedule::Next::Idle => schedule::IDLE_RECHECK,
        }
    }

    /// Whether a Thread of this window is streaming an answer: the window has enough to do then.
    fn a_thread_is_streaming(&self, cx: &gpui_kit::App) -> bool {
        self.panes.values().any(|pane| pane.terminal.read(cx).chat().is_some_and(|chat| !chat.over && chat.working.is_some()))
    }
}

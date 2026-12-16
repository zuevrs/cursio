//! What this run of the agent said of itself, told to a window as ONE `Said` (`vendors::session_actions`), beside the events about single facts that it has always told.
//!
//! A window that is told a fact at a time cannot tell which start of the agent a fact belongs to, so a fact that the program before a restart said stays true in it until something says
//! otherwise. The `Said` is told at the beginning of every connection with nothing of the agent's own in it (`tell_starting`), then once with what the agent answered to `initialize`
//! (`tell_spoke`), and again when the agent refuses a thing that it was asked for as a method it does not have (`tell_refused`): so the window's view of a start is that start's alone.
//! Nothing here asks the agent anything: it is the words of the answer that was read already, and the engine's own booleans are what the same words make (`negotiated`).

use super::*;
use crate::vendors::session_actions::{Action, Route, Said};

impl Engine {
    /// The program of this connection is begun: the start is counted and the window is told that nothing of the agent's own is said yet, so that what the connection before it said, or refused,
    /// is not taken for this one's.
    pub(super) fn tell_starting(&mut self, out: &mut Vec<Out>) {
        self.runs = self.runs.saturating_add(1);
        let route = if self.opts.omp_rpc { Route::OmpRpc } else { Route::Acp };
        let mut said = Said::starting(self.runs, self.vendor().map_or("", |card| card.key), route);
        said.on_account(self.account_folder().as_deref(), self.account.is_some());
        self.window(out, chat::Event::Declared { said });
    }

    /// The agent answered `initialize`: what it said, as one `Said` (`negotiated::of_initialize`), replaces the start's.
    pub(super) fn tell_spoke(&mut self, result: &Value, out: &mut Vec<Out>) {
        let route = super::super::negotiated::route_of(result, self.opts.omp_rpc);
        let loses = !dialect::link_keeps_address(&self.opts.command);
        let mut said = super::super::negotiated::of_initialize(self.runs, result, self.vendor(), route, loses);
        said.on_account(self.account_folder().as_deref(), self.account.is_some());
        self.window(out, chat::Event::Declared { said });
    }

    /// The agent answered a request of `action` with `no such method`: it is told once, and the engine does not ask for it again in this run.
    pub(super) fn tell_refused(&mut self, action: Action, out: &mut Vec<Out>) {
        let Some(chat::Event::Declared { said }) = &self.chat.declared else { return };
        let mut said = said.clone();
        if said.refuse(action) {
            self.window(out, chat::Event::Declared { said });
        }
    }

    /// Whether the agent refused a steer in this run: its way of taking a message into a turn is not asked again until the connection is begun again.
    pub(super) fn refuses_steer(&self) -> bool {
        matches!(&self.chat.declared, Some(chat::Event::Declared { said }) if said.refuses(Action::Steer))
    }
}

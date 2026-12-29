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
        // What an earlier run was given is not this one's: the window is told what this run is given when its session is up (`tell_folders`), and what the program was started with on its line is for that start only.
        self.folders_asked = None;
        self.folders_told = None;
        if self.runs > 1 {
            self.folders_flagged = None;
        }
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
        // What this run was told of the folders of its Project stays in what it says of itself: a fresh answer to `initialize` does not take it away.
        said.folders_told = self.folders_told.clone();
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

    /// The folders of the Projects that this Thread asked for (`--project-folder`), resolved now for the request that is made: the places that an agent which takes them in the request is told. What was given and
    /// what was held back is kept to be told when the agent has taken the session (`tell_folders`), so that no folder is said to be given because it was asked for. An agent that takes none in the request is
    /// given none here: one that takes them on the line that starts its program (omp) was given them there, for its first run only, and its Thread is told what that start gave.
    pub(super) fn project_dirs_now(&mut self) -> Vec<PathBuf> {
        use crate::project_folders::reach::{self, By};
        if self.project_ids.is_empty() || self.opts.side.is_some() {
            return Vec::new();
        }
        if self.can_extra_dirs {
            let resolved = reach::resolve(&self.project_ids, &self.folders_store.read(), By::Request);
            self.folders_asked = Some(resolved.told);
            return resolved.give;
        }
        let by_flag = self.opts.omp_rpc && crate::vendors::session_reach::of(crate::vendors::VendorId::Omp).folder_flag.is_some();
        let told = match self.folders_flagged.clone() {
            Some(flagged) => flagged,
            None => {
                let told = reach::resolve(&self.project_ids, &self.folders_store.read(), By::Nothing).told;
                // The agent takes folders on its line, and this run's program was started without them (it was started again): the reason is that, and not that the agent takes one folder.
                if by_flag { told.not_carried() } else { told }
            }
        };
        self.folders_asked = Some(told);
        Vec::new()
    }

    /// The agent has taken the session that was asked for: what the request carried of the folders is told to the window, once, as part of what this run said (`Said::folders_told`).
    pub(super) fn tell_folders(&mut self, out: &mut Vec<Out>) {
        // omp's own protocol begins no session by a request that could carry a folder: what its start line was given, or that it was begun without them, is what is told.
        if self.folders_asked.is_none() && self.opts.omp_rpc && !self.project_ids.is_empty() {
            self.project_dirs_now();
        }
        let Some(told) = self.folders_asked.take() else { return };
        if self.folders_told.as_ref() != Some(&told) {
            self.say_folders(told, out);
        }
    }

    fn say_folders(&mut self, told: crate::project_folders::reach::Told, out: &mut Vec<Out>) {
        let Some(chat::Event::Declared { said }) = &self.chat.declared else { return };
        let mut said = said.clone();
        said.folders_told = Some(told.clone());
        self.folders_told = Some(told);
        self.window(out, chat::Event::Declared { said });
    }

    /// Before a turn, the folders that this run was given are looked at again against the file and the disk (`reach::recheck`): a folder that the Project let go of, or whose place is another folder now, is told as one
    /// that the Thread must be restarted for, and one that cannot be reached for a while is told as that. Nothing is looked at where none was given, which is every Thread of a Project that keeps no folder.
    pub(super) fn recheck_folders(&mut self, out: &mut Vec<Out>) {
        use crate::project_folders::reach::{self, State};
        let Some(told) = &self.folders_told else { return };
        if !told.entries.iter().any(|entry| entry.state != State::Held) {
            return;
        }
        if let Some(now) = reach::recheck(told, &self.folders_store.read()) {
            self.say_folders(now, out);
        }
    }

    /// Whether the agent refused a steer in this run: its way of taking a message into a turn is not asked again until the connection is begun again.
    pub(super) fn refuses_steer(&self) -> bool {
        matches!(&self.chat.declared, Some(chat::Event::Declared { said }) if said.refuses(Action::Steer))
    }
}

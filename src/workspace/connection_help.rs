//! The window's half of help with a connection that does not work (`connection_help`): what a Thread shows of its connection, who could be asked about it, and the private Thread that
//! is made for the asking.
//!
//! Everything here reads what the window already knows (the Thread's log, the standing of the agents in the catalogue, the clocks of the waits) and hands it to the logic as plain facts,
//! never as the words a program printed. What it MAKES is one Thread, and only when the person pressed `Prepare a draft` on a sheet whose facts were read again at that press
//! (`connection_help::sheet`): in a folder that was made empty for it, with none of Cursio's tools and every request for leave put to the person (`connection_help::private_line`),
//! on this computer, with the report in its field and nothing sent. A model is asked only when the person presses Send there.

use super::*;
use crate::connection_help::case::{Account, Case, Machine};
use crate::connection_help::offer::{Loops, Recipient, Unavailable};
use crate::connection_help::sheet::Prepared;
use crate::connection_help::steps::{Do, Standing};
use crate::connection_help::trouble::{self, Decision, Phase, Quiet, Seen};
use crate::thread_states::errors_form;
use crate::{catalogue, chat};

/// A Thread that connection help made to ask an agent about a trouble.
pub(super) struct HelpThread {
    pub pane: PaneId,
    /// The key of the agent that was asked.
    pub agent: String,
    /// The pane whose trouble it is about, where there was one.
    pub origin: Option<PaneId>,
}

/// How an agent stands, as the facts the help reads.
fn standing_of(state: &catalogue::State, install_line: bool) -> Standing {
    use catalogue::State as S;
    let (here, signed) = match state {
        S::NotFound => (Some(false), None),
        S::Found | S::Failed(_) => (Some(true), None),
        S::NeedsSignIn => (Some(true), Some(false)),
        S::Ready => (Some(true), Some(true)),
    };
    Standing { program_here: here, signed_in: signed, ready: Some(matches!(state, S::Ready)), install_line }
}

impl Workspace {
    /// What the Thread in `id` shows of its connection, as plain facts. A pane that shows no Thread shows nothing wrong.
    pub(crate) fn help_seen_in(&self, id: PaneId, cx: &gpui_kit::App) -> Seen {
        let Some(pane) = self.panes.get(&id) else { return Seen::Nothing };
        let terminal = pane.terminal.read(cx);
        let Some(log) = terminal.chat() else { return Seen::Nothing };
        if crate::thread_states::did_not_open(log) {
            let (words, _) = crate::thread_states::failure_of(log);
            return Seen::SessionFailed(Some(errors_form::cause_of(&errors_form::parts_of(&words))));
        }
        if log.over {
            let ended = terminal.ended().unwrap_or_else(|| crate::thread_states::ended::ended_from_log(log, terminal.chat_command()));
            return Seen::Ended(ended.why);
        }
        // A turn that failed and has been said nothing after: the last footer, unless a message of the person's came after it.
        let last = log.items.iter().rev().find_map(|item| match item {
            chat::Item::Footer { how, words, .. } => Some((*how, words.clone())),
            chat::Item::User { .. } => Some((chat::How::Fine, String::new())),
            _ => None,
        });
        if let Some((chat::How::Failed, words)) = last
            && log.working.is_none()
        {
            return Seen::TurnFailed(errors_form::cause_of(&errors_form::parts_of(&words)));
        }
        // A wait, by the clock that the Thread's own line counts it on, and the age from which the Thread offers ways out of it.
        if let Some(waited) = terminal.reconnecting_for() {
            return Seen::Quiet(Quiet::new(Phase::Reconnecting, waited));
        }
        if log.is_starting() {
            return Seen::Quiet(Quiet::new(Phase::Starting, terminal.silent_for()));
        }
        if matches!(crate::thread_states::state_of(log, None, false), crate::thread_states::State::Loading { .. }) {
            return Seen::Quiet(Quiet::new(Phase::Opening, terminal.silent_for()));
        }
        let within = crate::vendors::by_name(&log.who).and_then(|vendor| vendor.spec().acp_quirks.silent_within_secs());
        if let Some(silent) = &log.silent {
            return Seen::Quiet(Quiet::new(Phase::Turn, silent.for_how_long()).within(within));
        }
        if log.working.is_some() {
            return Seen::Quiet(Quiet::new(Phase::Turn, terminal.silent_for()).within(within));
        }
        Seen::Nothing
    }

    /// The facts of the trouble in `pane` (none: the window as a whole, which is the first run's and the palette's), and what the help makes of them. Help is only ever asked for by a person
    /// (a press on `Get help`, the palette), so a wait that is old enough is a trouble here and one that is not is said to be work.
    pub(crate) fn help_for(&self, pane: Option<PaneId>, cx: &gpui_kit::App) -> (Case, Decision) {
        let merged = catalogue::merged(&self.config);
        let machine = match &self.machine {
            Some(name) => Machine::Computer(name.clone()),
            None => Machine::ThisComputer,
        };
        let who = pane.and_then(|id| self.panes.get(&id)).and_then(|pane| pane.terminal.read(cx).chat().map(|log| log.who.trim().to_string())).unwrap_or_default();
        let entry = merged.entries.iter().find(|entry| agent_switch::same_agent(entry, &who));
        let (key, name) = match entry {
            Some(entry) => (entry.id.clone(), entry.name.clone()),
            None if who.is_empty() => (String::new(), tr!("The agent").to_string()),
            None => (catalogue::slug(&who), who.clone()),
        };
        let mut seen = pane.map(|id| self.help_seen_in(id, cx)).unwrap_or(Seen::Nothing);
        // A window where no agent works and no Thread shows a trouble has the first run's trouble: no agent is ready.
        if matches!(seen, Seen::Nothing) && pane.is_none_or(|id| !self.panes.get(&id).is_some_and(|pane| pane.shows_chat())) && !self.any_agent_works(cx) {
            seen = Seen::NoAgent;
        }
        let command = pane.and_then(|id| self.panes.get(&id)).and_then(|pane| pane.terminal.read(cx).chat_command().map(str::to_string));
        let install_line = !who.is_empty() && crate::thread_states::ended::install_line_of(&who, command.as_deref()).is_some();
        let standing = match entry {
            Some(entry) if self.machine.is_none() => standing_of(&self.standing_here(entry), install_line),
            _ => Standing { install_line, ..Standing::default() },
        };
        let mut case = Case::new(seen, &key, &name);
        case.machine = machine;
        case.account = self.help_account(entry);
        case.standing = standing;
        case.exit_code = pane.and_then(|id| self.panes.get(&id)).and_then(|pane| pane.terminal.read(cx).chat().and_then(crate::thread_states::ended::exit_code_in));
        case.help_thread = pane.is_some_and(|id| self.help_threads.iter().any(|help| help.pane == id));
        let decision = trouble::on_request(&case.seen, case.machine.is_another());
        (case, decision)
    }

    /// Whether the failure on the screen of `pane` is one that connection help is about: the answer that the card and the band come to by their own words, as the window gives it, for a test to hold them to.
    #[cfg(test)]
    pub(crate) fn help_is_offered(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        trouble::on_screen(&self.help_seen_in(pane, cx)).is_some()
    }

    /// The account that an agent runs under, as far as the window tells: a key that its environment holds (named, never shown) answers for it, and otherwise its own sign-in.
    fn help_account(&self, entry: Option<&catalogue::Entry>) -> Account {
        let Some(entry) = entry else { return Account::InUse };
        entry
            .auth
            .iter()
            .find_map(|hint| match hint {
                catalogue::AuthHint::EnvVar(name) if std::env::var_os(name).is_some_and(|value| !value.is_empty()) => Some(Account::Named(name.to_string())),
                _ => None,
            })
            .unwrap_or(Account::InUse)
    }

    /// Whether any agent of this window works: one that a check found ready, or one that a Thread of this window is with and has answered.
    fn any_agent_works(&self, cx: &gpui_kit::App) -> bool {
        let merged = catalogue::merged(&self.config);
        merged.entries.iter().any(|entry| entry.kind == catalogue::Kind::Acp && self.agent_works(entry, cx))
    }

    /// Whether an agent is one to ask: a check of this run found it ready, or a Thread of this window with it is up and has not ended. An agent that was only found on the disk, or that
    /// nothing was asked of, is not known to answer, and a help Thread that failed in the same way would be one trouble asking another.
    fn agent_works(&self, entry: &catalogue::Entry, cx: &gpui_kit::App) -> bool {
        if self.machine.is_some() || catalogue::is_folded(entry) {
            return false;
        }
        let limited = crate::chat_states::continue_with::is_full(crate::limits::said_for(&entry.name).as_ref());
        if limited {
            return false;
        }
        if self.standing_here(entry) == catalogue::State::Ready {
            return true;
        }
        self.panes.values().any(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.chat().is_some_and(|log| log.ready && !log.over && !log.login && agent_switch::same_agent(entry, &log.who))
        })
    }

    /// The agents that could be asked about a connection from here, the one used last first: each with the account it would answer under and the line that would start its private
    /// Thread, or why there can be none. Only agents that work (`agent_works`) are listed, and only on this computer.
    pub(crate) fn help_recipients(&self, cx: &gpui_kit::App) -> Vec<Recipient> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let merged = catalogue::merged(&self.config);
        let last_used: Vec<String> = self.projects.agents.saved().iter().map(|(_, agent)| agent.clone()).collect();
        let mut working: Vec<&catalogue::Entry> =
            merged.entries.iter().filter(|entry| entry.kind == catalogue::Kind::Acp && crate::vendors::by_name(&entry.name).is_some() && self.agent_works(entry, cx)).collect();
        // The agent used last first, then the order of the catalogue.
        working.sort_by_key(|entry| last_used.iter().position(|agent| *agent == entry.id).unwrap_or(usize::MAX));
        working
            .into_iter()
            .map(|entry| Recipient { key: entry.id.clone(), name: entry.name.clone(), account: self.help_account(Some(entry)), line: crate::connection_help::private_line(entry) })
            .collect()
    }

    /// What is known of earlier help that must not be repeated: the agents whose help Thread ended without answering, or never opened.
    pub(crate) fn help_loops(&self, cx: &gpui_kit::App) -> Loops {
        let mut failed: Vec<String> = Vec::new();
        for help in &self.help_threads {
            let trouble = self.panes.contains_key(&help.pane) && !matches!(self.help_seen_in(help.pane, cx), Seen::Nothing | Seen::Quiet(_));
            if trouble && !failed.contains(&help.agent) {
                failed.push(help.agent.clone());
            }
        }
        Loops { failed_helpers: failed }
    }

    /// A look at the agent `key` again, by what is on this computer: whether its program is there and whether a sign of its sign-in is. It starts nothing and asks the agent nothing.
    pub(crate) fn help_look(&self, key: &str) -> Standing {
        if self.machine.is_some() {
            return Standing::default();
        }
        let merged = catalogue::merged(&self.config);
        let Some(entry) = merged.entries.iter().find(|entry| entry.id == key) else { return Standing::default() };
        let seen = catalogue::probe(entry, &crate::agents::search_dirs_within(), &self.found);
        let here = seen != catalogue::State::NotFound;
        let evidence = here && catalogue::signed_in_evidence(entry, crate::procinfo::home().as_deref());
        Standing { program_here: Some(here), signed_in: evidence.then_some(true), ready: Some(here && evidence), install_line: false }
    }

    /// What a button of a step opens. The page of Settings that a step names is the window's (the shell opens it); these are the two that need a pane.
    pub(crate) fn help_do(&mut self, what: Do, pane: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            Do::TypeInstall => {
                let Some(id) = pane else { return };
                let Some((who, command)) = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat().map(|log| (log.who.clone(), pane.terminal.read(cx).chat_command().map(str::to_string)))) else {
                    return;
                };
                if let Some(line) = crate::thread_states::ended::install_line_of(&who, command.as_deref()) {
                    // Typed into a terminal tab and not run: the person presses Return.
                    self.open_tab_with(line.to_string(), false, window, cx);
                }
            }
            Do::OpenScreen => {
                if let Some(id) = pane {
                    self.open_in_terminal(id, window, cx);
                }
            }
            Do::OpenAgents | Do::OpenComputers => {}
        }
    }

    /// Makes the help Thread for what was prepared: a tab on this computer, in a folder made empty for it, started with the line that keeps it to answering (`private_line`, read by the
    /// sheet already and found as it was shown), with the report in its field and nothing sent. A second press for the same trouble and agent finds the Thread that is there and goes to it
    /// instead of making another. Where the folder cannot be made nothing is made and the sheet says so.
    pub(crate) fn help_start(&mut self, prepared: &Prepared, origin: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>) -> Result<PaneId, Unavailable> {
        if self.machine.is_some() {
            return Err(Unavailable::NotHere);
        }
        let key = prepared.recipient.key.clone();
        let line = prepared.recipient.line.clone()?;
        self.help_threads.retain(|help| self.panes.contains_key(&help.pane));
        if let Some(known) = self.help_threads.iter().find(|help| help.origin == origin && help.agent == key).map(|help| help.pane) {
            self.go_to_pane(known, window, cx);
            return Ok(known);
        }
        let folder = crate::thread_scratch::make(&crate::thread_scratch::root(), &crate::zone::Zone::local(), crate::limits::now()).map_err(|_| Unavailable::NoFolder)?;
        // The folders that the person added for their own Threads are not this one's: the line is made with none of them, and they wait for the next Thread that is theirs.
        let held = std::mem::take(&mut self.added_folders);
        // The line is typed into the shell of the tab and run, as every Thread's is: the Return at its end is what starts it.
        self.open_tab(Some(folder), Some(format!("{line}\r")), window, cx);
        self.added_folders = held;
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return Err(Unavailable::NotHere) };
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.name = Some(tr!("Connection help").to_string());
        }
        self.help_threads.push(HelpThread { pane: id, agent: key, origin });
        // The pane is a Thread, and has its field, from this moment and not from its deferred start: the start is a turn of the loop later, and so is the news that makes the view, which
        // the words would be looked for before. Both are done once by the start itself too, and a second time changes nothing.
        self.thread_at_once(id, cx);
        self.chat_changed(id, window, cx);
        self.help_fill(id, prepared.text.clone(), true, window, cx);
        self.touch(cx);
        Ok(id)
    }

    /// The report goes into the field of the help Thread: unsent, where the person reads it and may change it before they press Send. Where the field is not there yet it is tried once more at the
    /// end of the turn.
    fn help_fill(&mut self, id: PaneId, text: String, again: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone()) else {
            if again && self.panes.contains_key(&id) {
                cx.defer_in(window, move |this, window, cx| this.help_fill(id, text, false, window, cx));
            }
            return;
        };
        chat.update(cx, |chat, cx| chat.add_text(&text, window, cx));
    }

    /// The pane of a help Thread that is open for this agent about this pane, for a test to look at it.
    #[cfg(test)]
    pub(crate) fn help_thread_of(&self, agent: &str, origin: Option<PaneId>) -> Option<PaneId> {
        self.help_threads.iter().find(|help| help.agent == agent && help.origin == origin).map(|help| help.pane)
    }

    /// How many help Threads are open, for a test.
    #[cfg(test)]
    pub(crate) fn help_thread_count(&self) -> usize {
        self.help_threads.len()
    }
}

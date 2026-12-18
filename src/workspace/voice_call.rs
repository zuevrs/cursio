//! What a spoken conversation (`voice::turns`, its strip is `chat_ui/call_strip.rs`) takes from the window of one computer: which Thread it can be held with and how that Thread is known again, how
//! the Thread looks now, what its agent said since the last look, the words that go to it, and where its strip stands.
//!
//! The Workspace gives the conversation nothing it did not ask for: a Thread that is a Terminal, the Browser, the page of a new tab or an agent that is not among those whose replies are told
//! apart from their work is not offered, and a Thread that is offered is never swapped for another by a switch of the tab in front. Every look is of the pane that the conversation began with.

use super::*;
use crate::chat_ui::voice_agent_of;
use crate::session::{Attempt, Outcome};
use crate::voice::call::{self, Target, Unavailable};
use crate::voice::turns::{Binding, Facts, Look};
use gpui_kit::App;

impl Workspace {
    /// The Thread of `pane` as a conversation can be held with it, or why it cannot. The identity in it (`Binding`) is the number of the pane, the computer, the agent, the account that the
    /// agent runs on and which run of the agent it is: the pane keeps its number through a switch of the agent in it and through a restart, and the run is what changes then.
    pub(crate) fn voice_target(&self, pane: PaneId, cx: &App) -> Result<Target, Unavailable> {
        let found = self.panes.get(&pane).ok_or(Unavailable::NotAThread)?;
        if found.page || found.browser.is_some() || !found.shows_chat() {
            return Err(Unavailable::NotAThread);
        }
        let chat = found.chat.as_ref().ok_or(Unavailable::NotAThread)?;
        let terminal = found.terminal.read(cx);
        let log = terminal.chat().ok_or(Unavailable::NotAThread)?;
        if log.agentless || log.who.trim().is_empty() {
            return Err(Unavailable::NoAgent);
        }
        let agent = voice_agent_of(&log.who).ok_or_else(|| Unavailable::OtherAgent(log.who.clone()))?;
        // The accounts are the ones of this computer: what runs on another is told by that computer, and its folders are not looked at from here.
        let account = if self.machine.is_none() {
            limit_go_on::account_of(&log.who, terminal.cwd.as_deref()).map(|dir| call::account_of(Some(&dir))).unwrap_or_default()
        } else {
            String::new()
        };
        let computer = self.machine.clone().unwrap_or_default();
        let binding = Binding {
            thread: u64::from(pane),
            host: computer.clone(),
            agent,
            account,
            generation: call::generation_of(terminal.restarts(), log.session.as_deref()),
        };
        let agent_name = crate::vendors::by_name(&log.who).map_or_else(|| log.who.clone(), |id| id.spec().display_name.to_string());
        // A Thread that nobody named is called by its agent, which says nothing that the head of the panel does not: its folder is what tells it from another.
        let named = self.pane_name(pane, cx);
        let thread = if named == log.who { terminal.folder().unwrap_or(named) } else { named };
        // The Thread of an assistant is talked to as the assistant (`addressee_of`): the conversation is with it by name, and the Thread has no name of its own beside that.
        let (agent_name, thread) = match self.addressee_of(pane, cx) {
            Some(assistant) => (assistant.name, String::new()),
            None => (agent_name, thread),
        };
        Ok(Target { pane, binding, agent: agent_name, thread, computer, facts: chat.read(cx).voice_facts(cx) })
    }

    /// What the conversation is told of the Thread it began with. A Thread that is gone, is no Thread any more, or is another agent now says no binding, and the conversation pauses.
    pub(crate) fn voice_look(&self, pane: PaneId, cx: &App) -> Look {
        match self.voice_target(pane, cx) {
            Ok(target) => target.look(),
            Err(_) => Look {
                binding: None,
                facts: Facts { takes_text: false, link_up: false, ready: false, ..Facts::open() },
            },
        }
    }

    /// Whether the pane is still in this window (the Thread was not closed, and was not carried to another window).
    pub(crate) fn voice_pane_is_here(&self, pane: PaneId) -> bool {
        self.panes.contains_key(&pane)
    }

    /// Whether the Thread of the pane is in front: its tab is the one shown, no other pane of the tab is zoomed over it, it is not a float that is put away, and what the pane shows is the Thread and
    /// not the Terminal beside it. The strip of a conversation stands in that Thread, so a Thread that is not in front has a strip that nobody can see or press, and the conversation stands still
    /// then (`Shell::call_focus`) and its tab says so (`tab_call.rs`).
    pub(crate) fn voice_pane_in_front(&self, pane: PaneId) -> bool {
        let in_the_tab_shown = self.tab_of_pane(pane) == Some(self.active);
        let not_behind_a_zoomed_pane = self.tabs.get(self.active).is_some_and(|tab| tab.zoomed.is_none_or(|zoomed| zoomed == pane));
        let not_put_away = self.tabs.get(self.active).is_some_and(|tab| !self.float.is_minimized(tab.id, pane));
        in_the_tab_shown && not_behind_a_zoomed_pane && not_put_away && self.panes.get(&pane).is_some_and(|found| found.shows_chat())
    }

    /// The strip of the conversation is shown in the Thread of `pane`, as `model` says, and in no other Thread (`ChatView::set_call`): a conversation is held in one Thread, and every other Thread is
    /// told nothing, so a strip that was in a Thread that the conversation has left does not stay behind. `None` puts it away.
    pub(crate) fn voice_set_bar(&mut self, pane: PaneId, model: Option<crate::call_panel::Model>, cx: &mut Context<Self>) {
        self.hold_call(pane, model.as_ref(), cx);
        let threads: Vec<(PaneId, Entity<ChatView>)> = self.panes.iter().filter_map(|(id, found)| found.chat.clone().map(|chat| (*id, chat))).collect();
        for (id, chat) in threads {
            let here = model.clone().filter(|_| id == pane);
            chat.update(cx, |chat, cx| chat.set_call(here, cx));
        }
    }

    /// The pane keeps what its agent says from now on, or lets it go (`Terminal::tap_for_voice`).
    pub(crate) fn voice_tap(&self, pane: PaneId, on: bool, cx: &mut Context<Self>) {
        if let Some(found) = self.panes.get(&pane) {
            found.terminal.update(cx, |terminal, _| terminal.tap_for_voice(on));
        }
    }

    /// What the agent of the pane said since the last call, in the order it said it.
    pub(crate) fn voice_events(&self, pane: PaneId, cx: &mut Context<Self>) -> Vec<crate::chat::Event> {
        self.panes.get(&pane).map(|found| found.terminal.update(cx, |terminal, _| terminal.take_tapped())).unwrap_or_default()
    }

    /// The Thread that words are handed to, if the pane shows one that takes them. The window hands them over (`ChatView::say_by_voice`, the way a message of the person's goes and by no
    /// other: nothing of the field, the files, the queue or the held words is sent with them or touched by them) from outside an update of this model, because the Thread reads the model
    /// while it checks them.
    pub(crate) fn voice_chat_to_say(&self, pane: PaneId, cx: &App) -> Option<(Entity<ChatView>, bool)> {
        self.panes.get(&pane).filter(|found| found.shows_chat()).and_then(|found| found.chat.clone()).map(|chat| (chat, self.account_moved(pane, cx)))
    }

    /// Whether the account that the agent of `pane` runs on is no longer the one in use for it, so that its next turn would begin it again in a new session (`acp::engine::account`). The
    /// accounts are the ones of this computer: what runs on another is told by that computer, and its folders are not looked at from here. A program that told nothing of its account says no.
    pub(super) fn account_moved(&self, pane: PaneId, cx: &App) -> bool {
        if self.machine.is_some() {
            return false;
        }
        let Some(terminal) = self.panes.get(&pane).map(|found| found.terminal.read(cx)) else { return false };
        let Some(log) = terminal.chat() else { return false };
        let now = limit_go_on::account_of(&log.who, terminal.cwd.as_deref()).map(|dir| crate::vendors::session_actions::Said::account_name(&dir));
        log.account_moved_by(now.as_deref())
    }

    /// What the line said of a message that a conversation gave it, once it has.
    pub(crate) fn voice_outcome(&self, pane: PaneId, attempt: Attempt, cx: &App) -> Option<Outcome> {
        self.panes.get(&pane).and_then(|found| found.terminal.read(cx).spoken_outcome(attempt))
    }

    /// A test brings the tab of the pane to the front and the keyboard to it, as a person who goes to another Thread does.
    #[cfg(test)]
    pub(crate) fn voice_show(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.tab_of_pane(pane) else { return false };
        self.select_tab_at(tab, window, cx);
        self.focus_pane(pane, window, cx);
        true
    }

    /// The Thread that has the Stop of the task, whether it shows now or the Terminal beside it does: the Stop is the Thread's own, as its button and Escape do it (`ChatView::stop_for_voice`),
    /// a request of the person and never the voice's. It is pressed from outside an update of this model, as the words are.
    pub(crate) fn voice_chat_to_stop(&self, pane: PaneId) -> Option<Entity<ChatView>> {
        self.panes.get(&pane).and_then(|found| found.chat.clone())
    }
}

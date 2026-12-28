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

/// What marks the question "discard the message of the call that was not sent?" among the questions that `closing_pinned` asks: it has the top bit, as the ends of the window do, and the bit below the
/// ones that `TEXTS_END_ASKED` and `REVIEW_ENDS_ASKED` use (the groups of tabs and `RESTART_ASKED` have that bit without the top one). The bits under it name what is asked about.
const CALL_MESSAGE_ASKED: u64 = (1_u64 << 63) | (1_u64 << 59);

/// The key of the question about `words`, which the conversation with the Thread of `pane` (its agent is `agent`) has not sent. The same press answers it only while the Thread, the agent and the
/// words are the ones that it named: a message that the person went on writing, or a conversation with another Thread, is asked about anew and is never answered by a yes that was said for other words.
fn call_message_asked(pane: PaneId, agent: &str, words: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (pane, agent, words).hash(&mut hasher);
    CALL_MESSAGE_ASKED | (hasher.finish() & ((1_u64 << 58) - 1))
}

/// How many events of helpers a conversation keeps the key of (`Workspace::voice_helper_news`): the newest. What is older than that was told, or was there before the conversation began, long ago.
const MOST_KNOWN_EVENTS: usize = 256;

/// What the report of a helper is known by: the same helper, ending the same way, in the same words, is the same event, whichever way the Thread was told of it.
fn report_key(helper: PaneId, state: crate::wire::AgentState, name: &str, said: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (helper, state as u8, name, said).hash(&mut hasher);
    hasher.finish()
}

/// What the words of a report are known by, of whichever helper they are of: rows that say the same are told apart by their place among them, and the first of them are the ones that the window put back
/// after the Thread was told again (`Workspace::delegate_put_back`).
fn words_key(state: crate::wire::AgentState, name: &str, said: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (state as u8, name, said).hash(&mut hasher);
    hasher.finish()
}

/// The words that a spoken conversation holds and has not sent, as the window that asks before something drops them was last told (`Workspace::voice_hold_unsent`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Unsent {
    /// The Thread of the conversation, where this window holds it. None where the Thread is in the window of another Computer or of an agent: the numbers of panes of those are not this window's,
    /// so only what ends the whole app (the restart for an update) asks about them.
    pub(super) pane: Option<PaneId>,
    /// The agent, as the strip of the conversation names it.
    pub(super) agent: String,
    pub(super) words: String,
}

impl Workspace {
    /// Ask the pane's own program only. A Thread on another computer, a custom profile and an older
    /// program without the declaration cannot supply context to the default local voice client.
    #[cfg(target_os = "macos")]
    pub(crate) fn read_codex_thread(&self, pane: PaneId, cx: &App) -> Option<String> {
        if self.machine.is_some() { return None }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let log = terminal.chat()?;
        let said = log.declared.as_ref()?;
        if !log.ready || log.over || log.login || log.asleep || log.awaiting_declaration
            || !said.spoke || said.agent != "codex" || !said.account_watched || !said.account.is_empty()
            || self.account_moved(pane, cx)
        {
            return None;
        }
        let request = crate::codex_bridge::thread_request()?;
        terminal.send_chat(&crate::chat::Input::ReadCodexThread { request: request.clone() }).then_some(request)
    }

    /// No reply yet is distinct from a reply that refused to confirm this Thread.
    #[cfg(target_os = "macos")]
    pub(crate) fn codex_thread_reply(&self, pane: PaneId, request: &str, cx: &App) -> Result<Option<crate::codex_bridge::ConfirmedThread>, ()> {
        if self.machine.is_some() { return Err(()) }
        let log = self.panes.get(&pane).ok_or(())?.terminal.read(cx).chat().ok_or(())?;
        let said = log.declared.as_ref().ok_or(())?;
        if !said.account.is_empty() || !said.account_watched || !said.spoke || said.agent != "codex" { return Err(()) }
        if !said.codex_thread.as_ref().is_some_and(|(asked, _)| asked == request) { return Ok(None) }
        log.confirmed_codex_thread(request).filter(|owner| owner.history).cloned().map(Some).ok_or(())
    }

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
        let thread = if named == log.who { self.folder_word_of(terminal).unwrap_or(named) } else { named };
        // The Thread of an assistant is talked to as the assistant (`addressee_of`): the conversation is with it by name, and the Thread has no name of its own beside that.
        let (agent_name, thread) = match self.addressee_of(pane, cx) {
            Some(assistant) => (assistant.name, String::new()),
            None => (agent_name, thread),
        };
        Ok(Target { pane, binding, agent: agent_name, thread, computer, facts: chat.read(cx).voice_facts_for(chat.entity_id().as_u64(), cx) })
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
        // A late close belongs to its original pane. An update from a
        // removed pane cannot replace the strip of its successor.
        if model.is_some() && self.panes.get(&pane).and_then(|found| found.chat.as_ref()).is_none() {
            return;
        }
        if model.is_none() && self.call_held.as_ref().is_some_and(|held| held.pane != pane) {
            return;
        }
        self.hold_call(pane, model.as_ref(), cx);
        let threads: Vec<(PaneId, Entity<ChatView>)> = self.panes.iter().filter_map(|(id, found)| found.chat.clone().map(|chat| (*id, chat))).collect();
        for (id, chat) in threads {
            if model.is_none() && id != pane { continue }
            let here = model.as_ref().filter(|_| id == pane).cloned();
            chat.update(cx, |chat, cx| chat.set_call(here, cx));
        }
    }

    /// What the gear of the strip is drawn from, given to the Thread of `pane` and to no other (`ChatView::set_call_gear`).
    pub(crate) fn voice_set_gear(&mut self, pane: PaneId, gear: Option<crate::call_panel::Gear>, cx: &mut Context<Self>) {
        let Some(chat) = self.panes.get(&pane).and_then(|found| found.chat.clone()) else { return };
        chat.update(cx, |chat, cx| chat.set_call_gear(gear, cx));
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

    /// The Thread of `pane` is left one line by the conversation that ends in it (`chat::call_note`): a note of the Thread, as the Thread keeps every note of its own, so that what was said in the
    /// call stays where it always was, with how long it went. It is no second Thread, no recording and no store of its own. Nothing is put where the Thread is gone.
    ///
    /// `first` is the first message that the call handed over: which of the person's messages the Thread counted it as, and the words that went. Its row is looked for among the Thread's rows as
    /// they are now, and is believed only where it says those words (`call_note::opening_of`): then the line keeps its name, and holds what it takes to find the row again once the Thread is told
    /// from its session (`call_note::note`). Where the rows are not as they were counted, the line has the words alone and goes nowhere. What the person wrote by hand while the call went is
    /// nowhere in it: it is counted by what the conversation handed over, never by the rows.
    pub(crate) fn voice_say_end(&self, pane: PaneId, ended: crate::chat::call_note::Ended, first: Option<(usize, String)>, cx: &mut Context<Self>) {
        use crate::chat::call_note;
        let Some(found) = self.panes.get(&pane) else { return };
        found.terminal.update(cx, |terminal, cx| {
            let (opening, row) = match (first, terminal.chat()) {
                // A message that waited for the agent before the call has a row that no count of the book names: nothing of this Thread's count is believed while one stands.
                (Some((place, words)), Some(log)) if ended.messages > 0 && log.early_row().is_none() => {
                    let at = crate::chat::rows_end(&log.items).0;
                    match call_note::opening_of(&log.items, at, place, &words) {
                        // The words are written only where they find that very row again, and not another that says the same after the same.
                        Some((row, opening)) => (call_note::first_row(&log.items, at, opening).filter(|again| *again == row).map(|_| opening), Some(row)),
                        None => (None, None),
                    }
                }
                _ => (None, None),
            };
            terminal.chat_put_call_end(call_note::note(ended, opening), row, cx);
        });
    }

    /// The events of helpers that the Thread of `pane` tells now, by their keys (`voice_helper_news`): where a conversation begins from, so that what was told of the helpers before it began is not
    /// news in it.
    pub(crate) fn voice_reports(&self, pane: PaneId, cx: &App) -> Vec<u64> {
        self.voice_helper_news(pane, &[], cx).0
    }

    /// What the helpers have to tell that a conversation with the Thread of `pane` does not know yet (`seen` are the keys of what it knows): the reports of the helpers that the Thread's agent started
    /// (`Item::Report`), and the questions that the Threads of the tasks that its assistant handed out wait for a person to answer, which no row of the Thread says until the task ends
    /// (`Delegation::asked`). A key for each event, and what is said aloud of it (`voice::turns::announcement`), with the keys of everything that the conversation knows now, which is where the next
    /// look begins from. Only the Thread that the conversation is tied to is read, so a helper or a task of another Thread is never told into this one. What is known by its key stays known: a Thread that
    /// is cleared or told again from its beginning, in however many pieces, gives the conversation none of its old events as news. Nothing that is told allows or answers anything.
    pub(crate) fn voice_helper_news(&self, pane: PaneId, seen: &[u64], cx: &App) -> (Vec<u64>, Vec<(u64, String)>) {
        let mut known = seen.to_vec();
        let mut news: Vec<(u64, String)> = Vec::new();
        if let Some(log) = self.panes.get(&pane).and_then(|found| found.terminal.read(cx).chat()) {
            // The same helper that ends the same way in the same words again is one more event: it is the next of its kind that the Thread holds, and has a key after the first one's.
            let mut repeats: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
            // How many rows before this one say the same words, of whichever helper: the rows that the window put back after the Thread was told again (`delegate_restore_results`) are the first of them.
            let mut alike: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
            for item in log.items.iter() {
                let crate::chat::Item::Report { pane: helper, name, state, said, .. } = item else { continue };
                let same = report_key(*helper, *state, name, said);
                let before = repeats.entry(same).or_insert(0);
                let key = same.wrapping_add(before.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                *before += 1;
                let earlier = alike.entry(words_key(*state, name, said)).or_insert(0);
                let nth = *earlier;
                *earlier += 1;
                if known.contains(&key) {
                    continue;
                }
                known.push(key);
                // A result that the window put back is as old as the result: what it tells was told in the Thread before it was told again, and is never news of the conversation that went through the telling or began after it.
                if nth < self.delegate_put_back(pane, log.replays, name, *state, said) {
                    continue;
                }
                news.extend(crate::voice::turns::announcement(name, *state, said).map(|words| (key, words)));
            }
        }
        for (key, words) in &self.delegation_of(pane, cx).asked {
            if !known.contains(key) {
                known.push(*key);
                news.push((*key, words.clone()));
            }
        }
        if known.len() > MOST_KNOWN_EVENTS {
            let excess = known.len() - MOST_KNOWN_EVENTS;
            known.drain(..excess);
        }
        (known, news)
    }

    /// Whether the turn that goes on in the Thread of `pane` began from words that were said into a call, as the Thread's own rows say it (`ChatLog::spoken_turn`). The call is not asked: one that
    /// ended before the agent's tool came has left the Thread as it was, and what the person asked for in speech is still what they asked for in speech.
    pub(crate) fn asked_by_voice(&self, pane: PaneId, cx: &App) -> bool {
        self.panes.get(&pane).is_some_and(|found| found.terminal.read(cx).spoken_turn())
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

    /// The conversation with the Thread of `pane` ended with words that it had not sent (`Turns::unsent`): the Thread keeps them over its field for the person to put in or let go of
    /// (`ChatView::keep_unsent_words`), whether it shows now or the Terminal beside it does. Whether there was a Thread to keep them: a Thread that was closed has none, and they go with it.
    pub(crate) fn voice_keep_unsent(&self, pane: PaneId, words: &str, cx: &mut Context<Self>) -> bool {
        let Some(chat) = self.voice_chat_to_stop(pane) else { return false };
        chat.update(cx, |chat, cx| chat.keep_unsent_words(words, cx));
        true
    }

    /// The conversation holds `words` that it has not sent (`Turns::unsent`), or holds none now, with the Thread of `pane` (`agent` is its name; no `pane` where the Thread is in the window of
    /// another Computer or of an agent, whose numbers of panes are not this window's). The conversation says it at every beat and at every press of its strip, and when it is over, so that what is
    /// here is what it holds: closing its Thread (`closing_waits_for_call`) and the restart for an update (`restart_waits_for_call`) ask about it, and nothing here moves, sends or keeps it.
    pub(crate) fn voice_hold_unsent(&mut self, pane: Option<PaneId>, agent: &str, words: Option<&str>) {
        let told = match (&self.call_unsent, words) {
            (Some(held), Some(words)) => held.pane == pane && held.agent == agent && held.words == words,
            (None, None) => true,
            _ => false,
        };
        if !told {
            self.call_unsent = words.map(|words| Unsent { pane, agent: agent.to_string(), words: words.to_string() });
        }
    }

    /// What this window was told that the conversation holds and has not sent: where its Thread is, the agent and the words, for a test.
    #[cfg(test)]
    pub(crate) fn unsent_for_test(&self) -> Option<(Option<PaneId>, String, String)> {
        self.call_unsent.as_ref().map(|held| (held.pane, held.agent.clone(), held.words.clone()))
    }

    /// Whether what the person did may drop the `words` that the conversation with the Thread of `pane` (`agent` is its name) holds and has not sent (`Turns::unsent`): the first press says that they go and
    /// what was asked for waits, the same press again, after the time to read it, says yes (`confirm.rs`), and only for the words that the question named (`call_message_asked`). A double click and a key
    /// that is held (`repeated`) are no answer. The question moves, sends and keeps nothing: a press that is not its answer leaves the words where they are, in the conversation, for the Thread that they
    /// were said to. The yes stands for those words for as long as a question does (`ask_before_dropping_words`), so that the question that comes after it on the same way out (a card of what runs, a
    /// pin, the sessions that Quit ends), which waits for its own yes and keeps none of this one, does not bring this one back. True when the way out may go on.
    pub(crate) fn ask_before_dropping_call_message(&mut self, pane: PaneId, agent: &str, words: &str, repeated: bool, cx: &mut Context<Self>) -> bool {
        let question = tr_f!("Discard the unsent message of the voice call with {agent}? Do it again to confirm", agent = agent);
        self.ask_before_dropping_words(call_message_asked(pane, agent, words), question, repeated, cx)
    }

    /// The question about words that only this window holds (the message of a call that was not sent, the words that a dictation kept: `dictation_leave.rs`), whose key names exactly those words: the
    /// first press puts `question` and says no, the same press again, after the time to read it and for the same key, says yes (`confirm.rs`). A double click and a key that is held (`repeated`) are
    /// no answer. A yes is remembered by its key for as long as a question stands (`confirm::KEPT_FOR`), so that the questions that follow it on the same way out, which wait for their own yes and keep
    /// none of this one, do not bring it back, and so that two questions of this kind in the same way out do not bring each other back either. Nothing is moved, inserted, sent or let go of here.
    pub(super) fn ask_before_dropping_words(&mut self, key: u64, question: String, repeated: bool, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        self.words_yes.retain(|(_, at)| now.saturating_duration_since(*at) < confirm::KEPT_FOR);
        if self.words_yes.iter().any(|(said, _)| *said == key) {
            return true;
        }
        if !self.closing_pinned.press(key, now, repeated) {
            self.put_question(question, cx);
            return false;
        }
        self.question_over(cx);
        self.words_yes.push((key, now));
        true
    }

    /// Whether closing the panes `leaves` (a pane, a tab, the others of a tab, the tabs of a project, the tabs that were chosen) waits for the answer to a question: the conversation holds words that it has not
    /// sent and its Thread is among them. It is asked before anything else that closing asks (what runs, a pin, a lock, what was not looked at), so that a press that is for one of those is never taken for
    /// the answer to this one. While the question stands nothing is closed, and the conversation goes on with its Thread and its words as they were; the press that answers it closes the Thread, and
    /// the conversation is over with it (`Turns::thread_closed`) and lets go of the words it was asked about.
    pub(super) fn closing_waits_for_call(&mut self, leaves: &[PaneId], repeated: bool, cx: &mut Context<Self>) -> bool {
        let Some(Unsent { pane: Some(pane), agent, words }) = self.call_unsent.clone() else { return false };
        leaves.contains(&pane) && !self.ask_before_dropping_call_message(pane, &agent, &words, repeated, cx)
    }

    /// Whether the restart for an update waits for the answer to a question: a conversation, in whichever window it is, holds words that it has not sent, and the quit that comes of the restart asks
    /// nothing (`update_is_leaving`), so they would go with it unasked. The press that begins the restart is where they are asked about, after the text that was changed and the review comments, as they are.
    pub(super) fn restart_waits_for_call(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(Unsent { pane, agent, words }) = self.call_unsent.clone() else { return false };
        !self.ask_before_dropping_call_message(pane.unwrap_or_default(), &agent, &words, false, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_about_a_message_that_was_not_sent_is_about_those_words_in_that_call() {
        let asked = call_message_asked(61, "Codex", "fix the parser");
        assert_eq!(asked, call_message_asked(61, "Codex", "fix the parser"), "the same words of the same call are the same question");
        assert_ne!(asked, call_message_asked(61, "Codex", "fix the parser and the lexer"), "other words are another question: a yes is never said for words that nobody read");
        assert_ne!(asked, call_message_asked(62, "Codex", "fix the parser"), "another Thread is another question");
        assert_ne!(asked, call_message_asked(61, "Claude Code", "fix the parser"), "so is another agent in the same pane");
    }

    #[test]
    fn the_key_of_that_question_is_in_the_place_among_the_keys_of_closing_that_no_other_question_has() {
        // `tab_select::group_confirm_key` keeps the top four bits clear, a pane's own key has the bit below the top one, and the questions of the end of the window name themselves by the bits
        // 63 with 62, 61 or 60 (`peek.rs`, `edit_leave.rs`) or by 63 alone (`tab_ops.rs`).
        for words in ["a", "fix the parser", "run the tests\n\nand then the build"] {
            let key = call_message_asked(61, "Codex", words);
            assert_ne!(key & (1_u64 << 63), 0, "it is a question of the end of the window");
            assert_ne!(key & (1_u64 << 59), 0, "with the bit of its own");
            assert_eq!(key & (0b111_u64 << 60), 0, "and none of the bits that the other questions of the end of the window are told apart by");
            assert_eq!(key & (1_u64 << 58), 0, "the words are named by the bits under it");
        }
    }
}

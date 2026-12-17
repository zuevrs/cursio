//! What a spoken conversation (`voice::turns`) asks of a Thread, and the one way it hands words over.
//!
//! The words of a conversation are a message of the person like any other, but they do not come from the field. The composer, its draft, the files and chips in it, the selection, the
//! queue and the history of what was sent are never touched, and the Thread's own checks are made again at the last moment (`voice_facts`, `say_by_voice`). It is not the typed way
//! with other words: that way lets a question of the agent go and steers with the message, makes a worktree from the first words, holds words for an agent that is not up and runs
//! commands, and a spoken message does none of those. It goes to an agent that is up and idle, with nothing waiting, or it does not go.

use super::*;
use crate::session::Attempt;
use gpui_kit::component::menu::ContextMenuExt as _;
use crate::voice::turns::{Agent, Facts, Refusal, verdict};

#[cfg(test)]
thread_local! {
    /// What a conversation handed to a Thread since `forget_spoken`, each message as it was given: where a test is about the window around the conversation, which sees no agent.
    static SPOKEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What conversations handed to Threads since `forget_spoken` (a test's own thread).
#[cfg(test)]
pub(crate) fn spoken() -> Vec<String> {
    SPOKEN.with(|spoken| spoken.borrow().clone())
}

#[cfg(test)]
pub(crate) fn forget_spoken() {
    SPOKEN.with(|spoken| spoken.borrow_mut().clear());
}

/// The agent of the Thread, when it is one that a conversation can be held with. Told by the name that the agent gave (`who`), as every other lookup of an agent by name is
/// (`vendors::by_name`).
pub(crate) fn voice_agent_of(who: &str) -> Option<Agent> {
    match crate::vendors::by_name(who)? {
        crate::vendors::VendorId::Omp => Some(Agent::Omp),
        crate::vendors::VendorId::Codex => Some(Agent::Codex),
        crate::vendors::VendorId::Claude => Some(Agent::Claude),
        _ => None,
    }
}

impl ChatView {
    /// The agent of this Thread that a conversation can be held with, if it is one.
    pub(crate) fn voice_agent(&self, cx: &App) -> Option<Agent> {
        self.terminal.read(cx).chat().and_then(|log| voice_agent_of(&log.who))
    }

    /// What the Thread is, as a conversation asks (`Facts`): every reason that the typed way would stop a message is one of them, so that words that cannot go are kept for the
    /// person at once and are never queued, steered in or put to the composer.
    pub(crate) fn voice_facts(&self, cx: &App) -> Facts {
        let terminal = self.terminal.read(cx);
        let Some(log) = terminal.chat().filter(|log| !log.agentless) else {
            return Facts { takes_text: false, ..Facts::open() };
        };
        // What waits for the agent to be up, or for its first words, is before a spoken message: it never jumps the line.
        let waiting = waiting_at_end(log) + self.held.len();
        Facts {
            takes_text: true,
            link_up: terminal.takes_a_line_now(),
            ready: log.ready && !log.asleep && !self.restarting && !terminal.picks_wait && !terminal.pointer_waits,
            over: log.over,
            working: log.working.is_some(),
            queued: waiting,
            // The card of the question and the line of the log say the same, and either is enough: what is said does not answer it.
            ask_waits: log.asked().is_some() || self.ask_now(cx).is_some(),
            budget_stops: self.words_wait(),
            first_choice: self.isolation_now(cx).is_some_and(|isolation| isolation.worktree || isolation.making.is_some()),
        }
    }

    /// The Thread's own Stop, for the panel of a conversation: what its button and Escape do, and nothing of the voice's.
    pub(crate) fn stop_for_voice(&mut self, cx: &mut Context<Self>) {
        self.press_stop(cx);
    }

    /// Hands `words` to the agent as a message of the person, by a way that is not the field's, and says whether the line took them. What became of them on the line is told
    /// afterwards (`Terminal::spoken_outcome`) for the attempt that is returned; nothing is ever said again by this.
    pub(crate) fn say_by_voice(&mut self, words: &str, account_moved: bool, cx: &mut Context<Self>) -> Result<Attempt, Refusal> {
        // The cost is read again: another Thread of the Task may have spent the budget since this one looked, as it is before a press of Return.
        self.budget_look_again(cx);
        verdict(&self.voice_facts(cx), words)?;
        // And what the session can do is asked again, as it is at this moment: where the account moved, the words would begin the agent again in a session of its own, which is not the one
        // that the conversation is in.
        if let Some(refusal) = self.session_refusal(account_moved, cx) {
            return Err(refusal);
        }
        let words = words.trim();
        // The brief of a restart goes with the first message that is told, as the typed way has it, and goes back where it was if the line did not take the message.
        let saved_prelude = self.restart_prelude.clone();
        let outbound = crate::chat_restart::take_prelude(&mut self.restart_prelude, words);
        let input = chat::Input::Say { text: outbound, files: Vec::new() };
        if chat::too_long_to_say(&input) {
            self.restart_prelude = saved_prelude;
            return Err(Refusal::Declined(tr!("The words are too long to be sent as one message").to_string()));
        }
        let items_before = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let attempt = Attempt::next();
        #[cfg(test)]
        SPOKEN.with(|spoken| spoken.borrow_mut().push(words.to_string()));
        #[cfg(all(test, feature = "offscreen"))]
        {
            window_tests::told(&input);
            window_tests::told_by(self.terminal.read(cx).chat().and_then(|log| log.session.clone()), &input);
        }
        // The same book and the same file as a typed message have (`unsent.rs`), written before the line is asked: a spoken message that the agent may not have is offered over the field with
        // the same ways, and a refused one leaves nothing behind.
        self.keep_request(crate::send_policy::Origin::Spoken, attempt, words.to_string(), Vec::new(), Vec::new(), 0, cx);
        if !self.terminal.read(cx).send_chat_marked(&input, attempt) {
            self.let_go_of_request(attempt, cx);
            self.restart_prelude = saved_prelude;
            return Err(Refusal::LinkDown);
        }
        self.terminal.update(cx, |terminal, _| terminal.follow_spoken(attempt));
        // What was said is at the end of the conversation, and the reader of it goes on from there as after any message.
        if let Some(len) = self.terminal.read(cx).chat().map(|log| log.items.len()) {
            let prev = self.read_mark.unwrap_or(len).min(len);
            self.read_mark = Some(unread::mark_after(prev, len, true, true, motion::Came::You));
        }
        let from_end = !self.list.read(cx).is_scrolled_up();
        self.rest.latest.sent(from_end, false, items_before);
        self.rest.top.sent(false, items_before);
        self.sync(cx);
        cx.notify();
        Ok(attempt)
    }
}

/// How wide the rows of the microphone's menu are at least, in points.
const MENU_LEAST: f32 = 220.0;

/// The rows of the microphone's menu: the two ways to begin a conversation with the agent of this Thread. Each asks the window and does nothing else; no microphone is opened by the menu, and nothing
/// is heard until the person holds the key or the button of the conversation's panel.
fn menu_rows(view: WeakEntity<ChatView>, agent: String, theme: Theme) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, _| {
        let row = |words: String, name: &'static str, hands_free: bool| {
            let view = view.clone();
            crate::controls::menu_item(move |_, _| {
                let words = div().id(name).w_full().text_size(px(MENU_WORDS)).child(SharedString::from(words.clone()));
                named(words, move || name.to_string())
            })
            .on_click(move |_, _, cx| {
                view.update(cx, |this, cx| this.converse(hands_free, cx)).ok();
            })
        };
        let _ = theme;
        menu.item(row(tr_f!("Talk with {agent}", agent = agent), "chat-voice-converse", false))
            .item(row(tr_f!("Talk with {agent}, hands-free", agent = agent), "chat-voice-converse-free", true))
            .min_w(px(MENU_LEAST))
    }
}

impl ChatView {
    /// The microphone with the menu of its right button where a conversation can be held with this Thread's agent. The left button is dictation as it always was; the menu has the two ways to begin
    /// a conversation. An agent that a conversation is not held with has no menu, and its microphone is untouched.
    pub(super) fn mic_with_menu(&self, mic: impl IntoElement, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let Some(agent) = self.voice_menu_agent(cx) else { return mic.into_any_element() };
        let view = cx.entity().downgrade();
        div().id("chat-voice-menu").flex_none().context_menu(menu_rows(view, agent, theme)).child(mic).into_any_element()
    }

    /// What the agent is called in the menu, when a conversation can be held with it in this build.
    fn voice_menu_agent(&self, cx: &App) -> Option<String> {
        if !cfg!(any(target_os = "macos", test)) {
            return None;
        }
        self.voice_agent(cx)?;
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone())?;
        Some(crate::vendors::by_name(&who).map_or(who, |id| id.spec().display_name.to_string()))
    }

    /// A row of the microphone's menu was pressed: the window is asked for the conversation (`shell/call.rs`).
    pub(super) fn converse(&mut self, hands_free: bool, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::Converse { hands_free });
    }
}

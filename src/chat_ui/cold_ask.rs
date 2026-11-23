//! The question before a cold resume (b2780). A Claude Code Thread that has been quiet for an hour is read whole when it is gone back to, at the price of its first message
//! (`chat_states/cold.rs` says so in a dim clause, in the tip of the row of the Sessions panel and under the words of the Thread while it loads, and asks nothing). This is the question
//! itself: ONE card over the field of that Thread, once, with two buttons, `Resume` (the Thread is as it was and its field takes words) and `Not now` (the window closes the Thread's pane, as a
//! person's own close does; the conversation is still in the Sessions panel). While it stands nothing is sent: not the Return key, and not what was said while the agent started.
//!
//! WHEN IT IS ASKED is a rule of plain facts (`verdict`), so that every case is tested without a window: for a Claude Code Thread whose session the Sessions list says was last written to an hour ago or
//! more (the same age and the same hour as the clause: `States::cold_found`), once it is up and at rest. It is asked ONCE for a Thread, whatever the answer was and whatever the switch said when the
//! Thread came to ask; a Thread that is not cold, or whose age is not known, never asks. The switch is `ask_before_cold_resume` of the file (Settings, Agents, `Ask before an old Thread`), which the
//! window tells the Thread through a source (`set_cold_source`), as it does everything else the Thread cannot know.

use super::*;
use std::time::Duration;

/// Whether the window asks before a cold resume: the switch of the settings, read when the Thread comes to ask.
pub type ColdSource = std::rc::Rc<dyn Fn(&App) -> bool>;

/// How large the dot at the start of the title is: a dot of a state, under eight points (as the card of a switch of agent has it). The offer to compact (`compact_offer.rs`) is drawn the same way.
pub(super) const DOT: f32 = 6.0;

/// The card's own width of words before it gives its buttons the second line: under this the title would be cut to nothing.
pub(super) const WORDS_LEAST: f32 = 200.0;

/// What the card says under its title: what the first message of this Thread will do, and what that costs.
pub(super) const BODY: &str = tr_const!("Your next message reads the whole Thread again, which costs more of your plan than a message does");
/// The two buttons.
pub(super) const KEEP: &str = tr_const!("Resume");
pub(super) const LEAVE: &str = tr_const!("Not now");

/// A question that stands: how long the conversation had been quiet when it was asked (the age the Sessions list gave the first time it was told), and whether `Not now` was pressed (the card
/// stays until the window has closed the pane, so that it does not blink away and let a word through).
pub(super) struct ColdAsk {
    quiet: Duration,
    leaving: bool,
}

/// What the title says: when the conversation was last used, in the words of the window's ages (`3h ago`, `yesterday`).
pub(super) fn title_words(quiet: Duration) -> String {
    tr_f!("Last used {ago}", ago = crate::elapsed::ago(quiet.as_secs()))
}

/// The facts that decide whether to ask, as the Thread has them at a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Standing {
    /// Whether the window asks before a cold resume (the switch); none while the window has not said (a Thread is made before the window tells it where to ask).
    pub wanted: Option<bool>,
    /// Whether the agent is Claude Code; none while the Thread does not say who it is.
    pub claude: Option<bool>,
    /// Whether the session was found cold: none while its age is not known (`States::cold_found`).
    pub found: Option<bool>,
    /// The agent is up, and nothing is at work in the Thread, and the Thread is not over.
    pub at_rest: bool,
    pub over: bool,
    /// This Thread has asked already.
    pub asked: bool,
}

/// What a look comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    /// Not yet: something that decides is not known, or the Thread is not at rest. Looked at again.
    Wait,
    /// Not for this Thread, ever: it asked, the switch is off, it is not Claude Code, or it is not a cold one.
    Never,
    /// Now.
    Ask,
}

pub(super) fn verdict(standing: &Standing) -> Verdict {
    if standing.asked || standing.wanted == Some(false) || standing.claude == Some(false) || standing.found == Some(false) {
        return Verdict::Never;
    }
    match (standing.wanted, standing.claude, standing.found) {
        (Some(true), Some(true), Some(true)) if standing.at_rest && !standing.over => Verdict::Ask,
        _ => Verdict::Wait,
    }
}

impl ChatView {
    /// Where the window says whether it asks (`ask_before_cold_resume`): none is no question, as for a Thread that is not in a window.
    pub fn set_cold_source(&mut self, source: ColdSource) {
        self.cold_source = Some(source);
    }

    /// Whether the question stands over the field now: the words that are said wait for the answer.
    pub(super) fn cold_ask_stands(&self) -> bool {
        self.cold_ask.is_some()
    }

    /// Looks at the Thread, at each `sync` and each frame, and asks when `verdict` says so; a Thread that is `Never` is marked, so that it is not looked at again.
    ///
    /// `fresh` is a look from a frame: only that may ask the window (`cold_source`, and the Sessions list through `States::cold_found`), and what it was told is kept. A look from `sync`
    /// has what the frames kept and nothing else, because the window calls `sync` while it is itself being updated (`git_note` puts a note into a Thread so, a switch of agent does), and a
    /// window that is being updated cannot be read: GPUI panics, and the whole app ends (b2780's first run of the e2e suite, nine scripts). What is not kept yet is not known, and a Thread
    /// whose facts are not known does not ask, as before; the next frame asks again.
    pub(super) fn cold_look(&mut self, fresh: bool, cx: &mut Context<Self>) {
        if self.cold_looked {
            return;
        }
        if fresh {
            self.cold_wanted = self.cold_source.as_ref().map(|source| source(cx));
        }
        let wanted = self.cold_wanted;
        let (who, at_rest, over) = match self.terminal.read(cx).chat() {
            Some(log) => (log.who.clone(), log.ready && log.working.is_none(), log.over),
            None => (String::new(), false, false),
        };
        let claude = (!who.trim().is_empty()).then(|| crate::sessions::Product::named(&who) == Some(crate::sessions::Product::Claude));
        let found = match (wanted == Some(true) && claude == Some(true), fresh) {
            (false, _) => None,
            (true, true) => self.states.read(cx).cold_found(&who, cx),
            (true, false) => self.states.read(cx).cold_kept(),
        };
        let standing = Standing { wanted, claude, found, at_rest, over, asked: false };
        match verdict(&standing) {
            Verdict::Wait => {}
            Verdict::Never => self.cold_looked = true,
            Verdict::Ask => {
                self.cold_looked = true;
                let quiet = self.states.read(cx).cold_quiet().unwrap_or(crate::chat_states::cold::COLD_AFTER);
                self.cold_ask = Some(ColdAsk { quiet, leaving: false });
                cx.notify();
            }
        }
    }

    /// The question goes when it has no ground: the Thread is over. (A Thread that is at work is not asked, and one that begins to work was let through by the person.)
    fn settle_cold_ask(&mut self, cx: &mut Context<Self>) {
        if self.cold_ask.is_some() && self.terminal.read(cx).chat().is_none_or(|log| log.over) {
            self.cold_ask = None;
            cx.notify();
        }
    }

    /// `Resume`: the question goes, and the field takes words.
    fn resume_cold(&mut self, cx: &mut Context<Self>) {
        if self.cold_ask.take().is_some() {
            // What was said while the agent started was waiting for this answer too.
            self.flush_held(cx);
            cx.notify();
        }
    }

    /// `Not now`: the window is asked to close this Thread's pane as a press on its own x does, and says whether this is the second press (a pane that the window asks twice about, a pinned tab's, goes
    /// on the second). The card stays until the pane is gone, so that nothing can be said through the gap.
    fn not_now(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.cold_ask.as_mut() else { return };
        let repeated = ask.leaving;
        ask.leaving = true;
        cx.emit(ChatEvent::NotNow { repeated });
        cx.notify();
    }

    /// The card over the field, or none where it does not stand (a question of the agent's has the place).
    pub(super) fn cold_ask_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-cold-ask");
        self.cold_look(true, cx);
        self.settle_cold_ask(cx);
        if asking {
            return None;
        }
        let theme = self.theme;
        let quiet = self.cold_ask.as_ref()?.quiet;
        let dim_ink = dim(theme);
        let title = div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(S2))
            .child(widgets::dot(theme.waiting, DOT))
            .child(named(
                div().flex_1().min_w_0().text_size(px(THREAD_ROW)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(title_words(quiet))),
                || "chat-cold-ask-title".to_string(),
            ));
        let body = named(
            div().w_full().min_w_0().pl(px(DOT + S2)).text_size(px(THREAD_META)).text_color(dim_ink).child(SharedString::from(tr!(BODY))),
            || "chat-cold-ask-body".to_string(),
        );
        let words = div().flex_1().min_w(px(WORDS_LEAST)).flex().flex_col().gap(px(S1)).child(title).child(body);
        let leave = named(
            widgets::button("chat-cold-ask-not-now", SharedString::from(tr!(LEAVE)), widgets::Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.not_now(cx))),
            || "chat-cold-ask-not-now".to_string(),
        );
        let keep = named(
            widgets::button("chat-cold-ask-resume", SharedString::from(tr!(KEEP)), widgets::Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.resume_cold(cx))),
            || "chat-cold-ask-resume".to_string(),
        );
        let buttons = div().flex_none().flex().items_center().gap(px(S2)).child(leave).child(keep);
        let card = div()
            .w_full()
            .min_w_0()
            .p(px(S3))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(S3))
            .rounded(px(design::R_PANEL))
            .bg(field_ground(theme))
            .edged(design::edge_on(&theme, field_ground(theme)))
            .child(words)
            .child(buttons);
        Some(named(div().w_full().min_w_0().pb(px(S2)).child(named(card, || "chat-cold-ask".to_string())), || "chat-cold-ask-strip".to_string()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cold() -> Standing {
        Standing { wanted: Some(true), claude: Some(true), found: Some(true), at_rest: true, over: false, asked: false }
    }

    #[test]
    fn a_cold_claude_thread_at_rest_asks_once_it_is_up() {
        assert_eq!(verdict(&cold()), Verdict::Ask);
        assert_eq!(verdict(&Standing { asked: true, ..cold() }), Verdict::Never, "once for a Thread, whatever the answer was");
    }

    #[test]
    fn the_switch_off_is_never_a_question_for_that_thread() {
        assert_eq!(verdict(&Standing { wanted: Some(false), ..cold() }), Verdict::Never);
        assert_eq!(verdict(&Standing { wanted: Some(false), found: None, claude: None, ..cold() }), Verdict::Never, "off, it does not wait to find out either");
    }

    #[test]
    fn an_agent_that_is_not_claude_code_and_a_session_that_is_not_cold_never_ask() {
        assert_eq!(verdict(&Standing { claude: Some(false), ..cold() }), Verdict::Never);
        assert_eq!(verdict(&Standing { found: Some(false), ..cold() }), Verdict::Never, "its cache is held: the first message is no dearer than another");
    }

    #[test]
    fn what_is_not_known_yet_waits_and_a_thread_that_is_not_at_rest_waits() {
        assert_eq!(verdict(&Standing { wanted: None, ..cold() }), Verdict::Wait, "the window has not said whether it asks: the Thread is made before it is told");
        assert_eq!(verdict(&Standing { claude: None, ..cold() }), Verdict::Wait, "the Thread has not said who it is");
        assert_eq!(verdict(&Standing { found: None, ..cold() }), Verdict::Wait, "the Sessions list has not said how old the session is");
        assert_eq!(verdict(&Standing { at_rest: false, ..cold() }), Verdict::Wait, "it is still loading, or at work");
        assert_eq!(verdict(&Standing { over: true, ..cold() }), Verdict::Wait, "a Thread that is over asks nothing (and may yet come back)");
    }

    #[test]
    fn the_title_says_when_it_was_last_used_in_the_words_of_the_windows_ages() {
        assert_eq!(title_words(Duration::from_secs(3 * 3600)), "Last used 3h ago");
        assert_eq!(title_words(Duration::from_secs(60 * 60)), "Last used 1h ago");
        assert_eq!(title_words(Duration::from_secs(26 * 3600)), "Last used yesterday");
        assert_eq!(title_words(Duration::from_secs(5 * 86_400)), "Last used 5d ago");
    }
}

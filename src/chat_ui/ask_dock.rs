//! The card that asks, as the chat holds it: docked over the field, with its own place for the keyboard and its own field for words of the
//! user's own, and the one line it leaves once it is answered.
//!
//! The card itself (`ask_card`) knows nothing of the window. What is here is the glue: what the window keeps of it between frames
//! (`AskState`), what a press, a key or a new message of the user does to it and to the agent, and the row of the conversation that stands
//! for an ask (nothing while it waits, a quiet line once it is answered).
//!
//! The keyboard. A card that appears while the field has the keyboard and nothing is written in it takes the keyboard, so that the keys
//! `A` to `Z` and `1` to `9` pick a row; one that appears while something is written, or while the keyboard is anywhere else, does not take
//! it (a half-typed message, or a terminal in another pane, is never taken). It is reached by a click, or by Tab.

use super::ask_card::{self, Act, Always, Draft, Foot, Look, On, Press, Reply, Spec};
use super::*;
use gpui_kit::KeyDownEvent;
use std::rc::Rc;

/// How long a card whose answer went waits for the agent to take it before it can be pressed again (an agent that does not take what it was
/// sent would otherwise leave a card that nothing can be done with).
const SENT_WAIT: Duration = Duration::from_millis(2500);

/// What the window keeps of the card between frames.
pub(super) struct AskState {
    /// The ask that `draft` is of: a new one starts from nothing.
    pub of: Option<u64>,
    pub draft: Draft,
    /// Where the keyboard is when it is in the card.
    pub focus: FocusHandle,
    /// The field that words of the user's own are written in.
    pub field: Entity<Field>,
}

impl AskState {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<ChatView>) -> (AskState, Subscription) {
        let field = cx.new(|cx| Field::new("Type your answer\u{2026}", theme, 13.0, window, cx));
        let typing = cx.subscribe(&field, |this, _, _: &FieldEvent, cx| this.ask_typed(cx));
        (AskState { of: None, draft: Draft::default(), focus: cx.focus_handle(), field }, typing)
    }
}

/// The row of the conversation that an ask is: nothing while it waits (the card over the field is where it is), and once it was answered
/// one line, the question quiet and the answer plain.
pub(super) fn row(ask: &Ask, ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let Some(answer) = &ask.answer else {
        return div().into_any_element();
    };
    let kind = view
        .read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| govern::call_of(&log.items, ix, &ask.title).map(|tool| tool.kind.clone())))
        .ok()
        .flatten()
        .unwrap_or_default();
    let from = view.read_with(cx, |this, cx| this.answered_from(ask.id, cx)).ok().flatten();
    ask_card::line(ask, answer, &kind, from, theme)
}

impl ChatView {
    /// The ask that waits, and its place in the conversation.
    fn ask_now(&self, cx: &App) -> Option<(Ask, usize)> {
        let log = self.terminal.read(cx).chat()?;
        let ask = log.asked()?;
        let ix = log.items.iter().rposition(|item| matches!(item, Item::Ask(other) if other.id == ask.id))?;
        Some((ask.clone(), ix))
    }

    /// What the card for this ask draws: what the call is (a permission for a command has its words, and one `Always allow`), and whether
    /// a child agent asks.
    fn ask_spec(&self, ask: &Ask, ix: usize, cx: &App) -> Spec {
        let log = self.terminal.read(cx).chat();
        let tool = log.and_then(|log| govern::call_of(&log.items, ix, &ask.title));
        let kind = tool.map(|tool| tool.kind.clone()).unwrap_or_default();
        let child = log.zip(tool).is_some_and(|(log, tool)| {
            let at = log.items.iter().rposition(|item| matches!(item, Item::Tool(other) if other.id == tool.id));
            tool.parent.is_some() || at.is_some_and(|at| self.tree.parent(at).is_some())
        });
        // Cursio's own `Always allow` (for a call that is safe to give for a session) is the one that is shown: the agent's own is not
        // drawn beside it (`ask_card::spec_of` takes the agent's when Cursio has none).
        let always = (ask.what == AskKind::Permission)
            .then(|| self.allowance(ix, cx))
            .flatten()
            .map(|(key, _)| Always { scope: format!("Allow this and every later {} for this session, without asking", govern::words_of_key(&key)), offer: None });
        ask_card::spec_of(ask, &kind, child.then(|| "Subagent".to_string()), always)
    }

    /// Whether the card that asks has a row `at` (what the keys `⌃1` to `⌃9` of the field reach).
    pub(super) fn ask_reaches(&self, at: usize, cx: &App) -> bool {
        let Some((ask, ix)) = self.ask_now(cx) else { return false };
        at < self.ask_spec(&ask, ix, cx).reach()
    }

    /// The conversation changed: the card of an ask that is new starts from nothing, and takes the keyboard when the user is in the field
    /// and has written nothing. A card that is gone gives the keyboard back to the field, when it had it.
    pub(super) fn ask_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = self.terminal.read(cx).chat().and_then(|log| log.asked().map(|ask| ask.id));
        if asked == self.ask.of {
            return;
        }
        let had_the_keyboard = self.ask.focus.contains_focused(window, cx);
        self.ask.of = asked;
        self.ask.draft = Draft::default();
        self.ask.field.update(cx, |field, cx| field.clear(window, cx));
        match asked {
            Some(_) if self.empty && self.focus.is_focused(window) => window.focus(&self.ask.focus, cx),
            None if had_the_keyboard => window.focus(&self.focus, cx),
            _ => {}
        }
        cx.notify();
    }

    /// Words were written (or taken away) in the field of `Other…`: writing selects the row they belong to.
    fn ask_typed(&mut self, cx: &mut Context<Self>) {
        let Some((ask, ix)) = self.ask_now(cx) else { return };
        let spec = self.ask_spec(&ask, ix, cx);
        let written = !self.ask.field.read(cx).text().trim().is_empty();
        if written && spec.other.is_some() && !self.ask.draft.other && !self.ask.draft.sent {
            if !spec.multi {
                self.ask.draft.picks.clear();
            }
            self.ask.draft.other = true;
            self.ask.draft.cursor = Some(spec.rows.len());
        }
        cx.notify();
    }

    /// The card over the field, or the pill it is shut to. `None` while nothing asks.
    pub(super) fn ask_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (ask, ix) = self.ask_now(cx)?;
        let spec = self.ask_spec(&ask, ix, cx);
        let theme = self.theme;
        // A card whose conversation was changed before `ask_sync` came to it is drawn from nothing.
        let draft = if self.ask.of == Some(ask.id) { self.ask.draft.clone() } else { Draft::default() };
        let view = cx.entity().downgrade();
        let on: On = Rc::new(move |act, window, cx| {
            view.update(cx, |this, cx| this.ask_act(act, window, cx)).ok();
        });
        let words = self.ask.field.read(cx).text().to_string();
        // The rings of the rows are the keyboard's: they show while the card or its field has it, not while it is on a button.
        let focused = self.ask.focus.is_focused(window) || self.ask.field.read(cx).focus.is_focused(window);
        let writing = spec.other.is_some() && (draft.other || spec.rows.is_empty());
        let field = writing.then(|| self.ask.field.clone().into_any_element());
        let look = Look { theme, mono: &self.mono, field, focused, on };
        if draft.shut {
            return Some(div().w_full().pb(px(S2)).child(ask_card::pill(&spec, &look)).into_any_element());
        }
        let card = ask_card::card(&spec, &draft, look, &words, cx);
        Some(
            div()
                .id(("ask-dock", ask.id as usize))
                .w_full()
                .pb(px(S2))
                .track_focus(&self.ask.focus)
                .key_context("Ask")
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if this.ask_key(event, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .child(card)
                .into_any_element(),
        )
    }

    /// What the card says was done.
    pub(super) fn ask_act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ask, ix)) = self.ask_now(cx) else { return };
        let spec = self.ask_spec(&ask, ix, cx);
        if self.ask.of != Some(ask.id) {
            self.ask.of = Some(ask.id);
            self.ask.draft = Draft::default();
        }
        match act {
            Act::Row(at) => match self.ask.draft.press(&spec, at) {
                Press::Send => self.ask_send(&ask, &spec, cx),
                Press::Typing => {
                    let focus = self.ask.field.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                Press::Picked | Press::Nothing => {}
            },
            Act::Send => self.ask_send(&ask, &spec, cx),
            // Let go of: a permission is refused when the agent offers a refusal, and else it is left unanswered.
            Act::Skip | Act::Reject => {
                let offer = match &spec.foot {
                    Foot::Permit { reject, .. } => reject.as_ref().map(|reject| reject.offer),
                    Foot::Pick => None,
                };
                self.ask_tell(ask.id, chat::Input::Answer { ask: ask.id, choice: offer }, cx);
            }
            Act::Allow => {
                if let Foot::Permit { allow, .. } = &spec.foot {
                    self.ask_tell(ask.id, chat::Input::Answer { ask: ask.id, choice: Some(allow.offer) }, cx);
                }
            }
            Act::Always => {
                if let Foot::Permit { always: Some(always), .. } = &spec.foot {
                    match always.offer {
                        Some(offer) => self.ask_tell(ask.id, chat::Input::Answer { ask: ask.id, choice: Some(offer) }, cx),
                        None => {
                            self.allow_always(ix, cx);
                            if self.govern.answered.contains(&ask.id) {
                                self.ask_waits(ask.id, cx);
                            }
                        }
                    }
                }
            }
            Act::Shut(shut) => {
                self.ask.draft.shut = shut;
                if !shut && self.empty && self.focus.is_focused(window) {
                    window.focus(&self.ask.focus, cx);
                }
            }
            Act::WholeQuestion(whole) => self.ask.draft.whole_question = whole,
            Act::WholeCode(whole) => self.ask.draft.whole_code = whole,
        }
        cx.notify();
    }

    /// What is picked (and what is written) is sent.
    fn ask_send(&mut self, ask: &Ask, spec: &Spec, cx: &mut Context<Self>) {
        let words = self.ask.field.read(cx).text().to_string();
        let Some(reply) = self.ask.draft.reply(spec, &words) else { return };
        let input = match reply {
            // A row sends the offer it stands for (the select of an extension leaves its cancelling offer out of the rows).
            Reply::One(at) => chat::Input::Answer { ask: ask.id, choice: Some(spec.rows.get(at).map_or(at, |row| row.offer)) },
            Reply::Words(text) => chat::Input::Reply { ask: ask.id, text },
            Reply::Many(chosen, text) => chat::Input::Pick { ask: ask.id, chosen, text },
        };
        self.ask_tell(ask.id, input, cx);
    }

    /// Says it to the agent. The card stays until the agent says it took it, with nothing in it to press; where the answer could not go
    /// it stays as it was and says why, once, and what was picked is still picked.
    fn ask_tell(&mut self, ask: u64, input: chat::Input, cx: &mut Context<Self>) {
        if self.tell(&input, cx) {
            self.ask_waits(ask, cx);
            return;
        }
        let why = if chat::too_long_to_say(&input) {
            "Not sent: too long"
        } else if self.terminal.read(cx).signing_in() {
            "Not sent: signing in"
        } else {
            "Not sent: reconnecting"
        };
        self.ask.draft.failed = Some(why);
    }

    /// The answer went: the card is shut to presses until the agent says it took it, and for no longer than `SENT_WAIT` (an agent that does
    /// not take it leaves a card that can be pressed again).
    fn ask_waits(&mut self, ask: u64, cx: &mut Context<Self>) {
        self.ask.draft.sent = true;
        self.ask.draft.failed = None;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SENT_WAIT).await;
            this.update(cx, |this, cx| {
                if this.ask.of == Some(ask) && this.ask.draft.sent {
                    this.ask.draft.sent = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// A message of the user's own, sent while a question waits, lets the question go (`Skipped`) and goes on as a steer: the agent is not
    /// left waiting for an answer that the user has moved past. Whether the message may go on.
    pub(super) fn ask_gives_way(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((ask, _)) = self.ask_now(cx) else { return true };
        self.tell(&chat::Input::Answer { ask: ask.id, choice: None }, cx)
    }

    /// A key, with the keyboard in the card or in its field. Whether it was the card's.
    pub(super) fn ask_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((ask, ix)) = self.ask_now(cx) else { return false };
        let spec = self.ask_spec(&ask, ix, cx);
        if self.ask.of != Some(ask.id) {
            self.ask.of = Some(ask.id);
            self.ask.draft = Draft::default();
        }
        let keys = &event.keystroke;
        let modifiers = &keys.modifiers;
        let plain = !modifiers.control && !modifiers.platform && !modifiers.alt;
        if !plain {
            return false;
        }
        let in_field = self.ask.field.read(cx).focus.is_focused(window);
        let on_card = self.ask.focus.is_focused(window);
        let words = self.ask.field.read(cx).text().to_string();
        match keys.key.as_str() {
            "escape" => {
                self.ask_act(Act::Skip, window, cx);
                true
            }
            "enter" if in_field && !modifiers.shift => {
                if self.ask.draft.can_send(&spec, &words) {
                    self.ask_act(Act::Send, window, cx);
                }
                true
            }
            _ if !on_card => false,
            "enter" => {
                match &spec.foot {
                    // A permission is let by Enter only once the keyboard has been used in the card: an Enter that was meant for the
                    // field, pressed as the card came up, never lets a command run.
                    Foot::Permit { .. } if self.ask.draft.keys => self.ask_act(Act::Allow, window, cx),
                    Foot::Permit { .. } => {}
                    Foot::Pick => {
                        if !self.ask.draft.can_send(&spec, &words) && !spec.multi {
                            // The keyboard is on a row and none is picked: Enter picks it.
                            if let Some(at) = self.ask.draft.cursor {
                                self.ask.draft.press(&spec, at);
                            }
                        }
                        if self.ask.draft.can_send(&spec, &words) {
                            self.ask_act(Act::Send, window, cx);
                        }
                    }
                }
                true
            }
            "up" | "down" if !spec.permits() => {
                self.ask.draft.step(&spec, keys.key == "down");
                cx.notify();
                true
            }
            "space" if !spec.permits() => {
                if self.ask.draft.toggle(&spec) == Press::Typing {
                    let focus = self.ask.field.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                cx.notify();
                true
            }
            key if !modifiers.shift => match Draft::row_of_key(key) {
                Some(at) if at < spec.reach() => {
                    self.ask.draft.keys = true;
                    self.ask_act(Act::Row(at), window, cx);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }
}

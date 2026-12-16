//! A reply that was begun in a card of the rail comes into this Thread's field when the card's `Open in Thread` is pressed with words in it. The rule of what the field is to hold is
//! `rail::hand_over::transfer` and the store of the replies is `rail_ui::replies` and `rail_ui::offered`; this is the Thread's side: it says which Thread it is, puts the words in, and asks the person when
//! it must. The words are a draft here as if the person had typed them: nothing is sent, the files that were attached stay, and what the field held before stays.
//!
//! Where the field has no words (files may be attached) the reply fills it. Where it has words of its own a card over the field asks, once, whether to add the reply after them or to leave
//! it in the card; neither throws a word away, and the card of the agent has the reply until the person has taken it here. Where the Thread is not the one the reply was written for, or its
//! field is not the place (a message is being edited), nothing is done and the reply stays in the card. Nothing is tried again by itself.

use super::foot_card::{FootCard, Sign, Way};
use super::*;
use crate::rail::draft::Target;
use crate::rail::hand_over::transfer::{Choice, Handoff, Landing, Words};
use crate::rail_ui::offered;

/// How much of the reply the card shows while it asks: the first words, cut at a whole letter.
const SHOWN: usize = 160;

/// A reply that waits for the person to say what is to be done with it, because the field has words of its own.
pub(super) struct Waiting {
    handoff: Handoff,
    said: String,
}

/// What came of a reply that was handed to this Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// The words are in the field.
    In,
    /// The field has words of its own: the person is asked, in a card over it.
    Asking,
    /// Nothing was changed, and the reply is where it was.
    No,
}

impl ChatView {
    /// Which Thread this field is for: the computer and pane of the window, and the session the Thread has told.
    fn composer_target(&self, cx: &App) -> Target {
        let terminal = self.terminal.read(cx);
        Target::new(self.machine.as_deref(), terminal.pane_id()).in_thread(terminal.session())
    }

    /// The reply `handoff` carries (its words are `said`) is for this Thread's field. See the head of this file for what is done; `Taken` says what came of it.
    pub fn take_card_reply(&mut self, handoff: Handoff, said: &str, window: &mut Window, cx: &mut Context<Self>) -> Taken {
        self.claim_card_reply(handoff, said, None, window, cx)
    }

    fn claim_card_reply(&mut self, handoff: Handoff, said: &str, choice: Option<Choice>, window: &mut Window, cx: &mut Context<Self>) -> Taken {
        // The box that edits an earlier message holds the keyboard's place while it is open: the reply is put into neither it nor the field under it.
        if self.editing.is_some() {
            return self.card_reply_over(handoff, true, cx);
        }
        let at = self.composer_target(cx);
        let field = self.composer.read(cx).value().to_string();
        match offered::claim(&handoff, &at, &field, choice) {
            Ok(Landing::Fill(words) | Landing::Append(words)) => {
                self.put_card_words(&words, &field, window, cx);
                self.card_reply = None;
                offered::confirm(&handoff);
                cx.notify();
                Taken::In
            }
            Ok(Landing::Ask) => {
                self.card_reply = Some(Waiting { handoff, said: crate::graphemes::head(said.trim(), SHOWN).to_string() });
                cx.notify();
                Taken::Asking
            }
            Ok(Landing::Hold) => self.card_reply_over(handoff, false, cx),
            Err(_) => self.card_reply_over(handoff, true, cx),
        }
    }

    /// The handoff is over without the words having come in: the card over the field goes, and where it `failed` the store is told so.
    fn card_reply_over(&mut self, handoff: Handoff, failed: bool, cx: &mut Context<Self>) -> Taken {
        if failed {
            offered::fail(&handoff);
        }
        if self.card_reply.take().is_some() {
            cx.notify();
        }
        Taken::No
    }

    /// The words are put in the field. Where it held words they stay, as they were, and the reply is put after them with what `Landing::Append` says stands between (the field's own rule
    /// for words that are added to a draft); where it held none the reply takes the field, and the files that are attached are not touched. The caret is where the reply had it.
    fn put_card_words(&mut self, words: &Words, field: &str, window: &mut Window, cx: &mut Context<Self>) {
        if field.trim().is_empty() {
            let text = words.text.clone();
            self.composer.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                input.set_selected_range(words.caret..words.caret, cx);
            });
        } else {
            let more = words.text.get(field.len()..).unwrap_or_default().to_string();
            self.composer.update(cx, |input, cx| {
                input.set_cursor_position(end_of(field), window, cx);
                input.insert(more, window, cx);
                input.set_selected_range(words.caret..words.caret, cx);
            });
        }
        self.empty = self.composer.read(cx).value().trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
    }

    /// The person chose on the card over the field.
    fn card_reply_chosen(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        let Some(waiting) = self.card_reply.as_ref().map(|waiting| (waiting.handoff, waiting.said.clone())) else {
            return;
        };
        self.claim_card_reply(waiting.0, &waiting.1, Some(choice), window, cx);
    }

    /// The card over the field that asks what to do with a reply that came from the card of an agent, or none where nothing waits (or a question of the Thread's own has the place).
    pub(super) fn card_reply_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-card-reply");
        let waiting = self.card_reply.as_ref().filter(|_| !asking)?;
        let said = waiting.said.clone();
        let card = FootCard::new(self.theme, "chat-card-reply", Sign::Dot, tr!("Add the reply from the card?"))
            .said(said)
            .ways([
                Way::new("chat-card-reply-keep", tr!("Keep it in the card"), cx.listener(|this, _: &ClickEvent, window, cx| this.card_reply_chosen(Choice::Hold, window, cx))),
                Way::new("chat-card-reply-add", tr!("Add after what is written"), cx.listener(|this, _: &ClickEvent, window, cx| this.card_reply_chosen(Choice::Append, window, cx)))
                    .main(),
            ])
            .width(self.foot_width());
        Some(card.element())
    }
}

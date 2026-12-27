//! A message typed in a Thread whose agent ended resumes the Thread and goes with it (b2415).
//!
//! The band of an ended Thread (`chat_states::ended`) stood in the field's place, so a person pressed `Resume Thread` first and typed after. Now the field stays under the band and
//! takes words (its empty line says that a message resumes the Thread), and Return or the send button does what the press does with the message in hand: the words wait here
//! as those said before an agent is up wait (`held`), and the window begins the Thread again in this place, going back to its session, and takes them along
//! (`Workspace::begin_again_keeping_held`, the way of `Resume Thread` and `Try again`); they are told to the agent in the frame in which it is ready (`flush_held`), once.
//! The band keeps its button for the press without a message. A press that cannot begin the Thread (the shell of the pane has something else to do) leaves the words in the
//! strip over the field with the line that says why, and `Resume Thread` goes on with them later.

use super::*;
use crate::reasons::{Reason, Spot};

/// What the empty field says under the band of an ended Thread: a message is the way back.
pub(super) const RESUME_FIELD: &str = tr_const!("Send a message to resume this Thread");

/// The same where the agent's start was given up on and the band's button says `Try again`.
pub(super) const TRY_AGAIN_FIELD: &str = tr_const!("Send a message to try again");

/// The words of the empty field of an ended Thread in a class of room (`resume_field_words`): the whole sentence, the sentence without what it need not say, and what is left of it where the
/// field is as narrow as it is allowed to be. `again` is the Thread whose start was given up on.
pub(super) fn resume_words(again: bool, class: narrow::Class) -> String {
    match (again, class) {
        (false, narrow::Class::Wide) => tr!(RESUME_FIELD),
        (false, narrow::Class::Medium) => tr!("Send a message to resume"),
        (false, _) => tr!("Message to resume"),
        (true, narrow::Class::Wide) => tr!(TRY_AGAIN_FIELD),
        (true, narrow::Class::Medium) => tr!("Message to try again"),
        (true, _) => tr!("Message to retry"),
    }
    .to_string()
}

/// What the foot line says when a line of commands is typed where the agent is gone: why it was not sent, and what to do (b2957).
pub(super) const NOT_SENT_COMMAND: &str = tr_const!("not sent: the agent is not running, resume the Thread first");

impl ChatView {
    /// Whether a message typed here resumes the Thread: its agent ended (or its start was given up on) and the folder is there (`States::resumes_on_message`).
    pub(super) fn resumes_on_message(&self, cx: &App) -> bool {
        self.states.read(cx).resumes_on_message(cx)
    }

    /// What the empty field says while a message resumes the Thread: the band's button says `Try again` for a start that was given up on, and `Resume Thread` for a program that ran.
    /// The words are whole where the row has the room for them and shorter where it has less (`ChatView::hint_class` says which class the room allows, as for the words of every
    /// other empty field), so that they never run under the send buttons: in a pane of 300 points the long ones did, in English too.
    pub(super) fn resume_field_words(&self, window: &Window, cx: &App) -> String {
        let again = self.terminal.read(cx).ended().is_some_and(|ended| ended.why.is_a_start());
        // The Thread of an assistant asks for it by name here as everywhere (`addressee.rs`): a message that resumes the Thread is still a message to her.
        if let Some(one) = self.addressee(cx) {
            let words = |class| addressee::resume_words(&one.name, again, class);
            return words(self.hint_class(window, words));
        }
        let words = |class| resume_words(again, class);
        words(self.hint_class(window, words))
    }

    /// Return, or the send button, in the field of a Thread that a message resumes: the words are held, the field is emptied, and the window is asked to begin the Thread again in
    /// this place (`ChatEvent::ResumeThread`, the band's own press), which takes the words to the new Thread. Nothing is told to an agent here: there is none. An empty field is no
    /// message (the press without one is the band's button), and a line of the window's own commands is not words for an agent that is not there to run them: it stays in the field, and the
    /// foot line says why it was not sent and what to do (`NOT_SENT_COMMAND`).
    pub(super) fn resume_with_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A held row stores paths alone. Keep reviewed files and unfinished
        // edits in the composer until their original checks can run.
        if self.handover_check.is_some()
            || self.edit_session.is_some()
            || self.terminal.read(cx).chat().is_some_and(|log| log.asked().is_some())
        {
            return;
        }
        let raw = self.composer.read(cx).value().to_string();
        let said = self.said_now(&raw, cx);
        let text = super::view_draft::with_indent(&said.text);
        let files = said.files;
        // What a mention names is still being read: the message waits for it, as it is not to go without what it names.
        if (text.is_empty() && files.is_empty()) || !self.mentions.reading.is_empty() {
            return;
        }
        if text.starts_with('/') {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!(NOT_SENT_COMMAND), cx));
            return;
        }
        if chat::too_long_to_say(&chat::Input::Say { text: text.clone(), files: files.clone() }) {
            self.terminal.update(cx, |terminal, cx| terminal.note(Reason::NotSentTooLong.at(Spot::Note), cx));
            return;
        }
        let session = self.terminal.read(cx).session().map(str::to_string);
        self.hold(text, files, cx);
        let attached: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        self.files.clear();
        self.path_offers.clear();
        self.recall.push(&super::view_draft::with_indent(&raw), &attached);
        self.clear_field(window, cx);
        cx.emit(ChatEvent::ResumeThread(session));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_under_the_band_says_that_a_message_is_the_way_back() {
        assert_eq!(RESUME_FIELD, "Send a message to resume this Thread");
        assert_eq!(TRY_AGAIN_FIELD, "Send a message to try again");
        for words in [RESUME_FIELD, TRY_AGAIN_FIELD] {
            assert!(!words.to_lowercase().contains("chat"), "the words of the window say Thread, never chat: {words}");
        }
    }

    #[test]
    fn the_words_of_the_field_get_shorter_as_the_room_does_and_none_of_them_is_empty() {
        use crate::chat_ui::narrow::Class;
        for again in [false, true] {
            let said: Vec<String> = [Class::Wide, Class::Medium, Class::Small, Class::Tiny].into_iter().map(|class| resume_words(again, class)).collect();
            assert!(said[0].len() > said[1].len() && said[1].len() >= said[2].len(), "{said:?}");
            assert_eq!(said[2], said[3], "the narrowest two say the same");
            for words in &said {
                assert!(!words.is_empty() && !words.to_lowercase().contains("chat"), "{words}");
            }
        }
        assert_eq!(resume_words(false, Class::Wide), RESUME_FIELD);
        assert_eq!(resume_words(true, Class::Wide), TRY_AGAIN_FIELD);
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[gpui_kit::test]
fn an_open_question_keeps_the_draft_and_pauses_the_waiting_suffix(cx: &mut gpui_kit::TestAppContext) {
    use crate::chat::{AskKind, Event, Shape};
    use gpui_kit::test::TestWindowExt as _;
    let (_guard, handle, terminal, view) = super::window_tests::chat_window(cx, true, Vec::new());
    let pending = Event::Ask {
        id: 41,
        what: AskKind::Permission,
        title: String::from("Inspect changes"),
        details: Vec::new(),
        offers: vec!["Allow".into(), "Decline".into()],
        shape: Shape::default(),
    };
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Started, pending], cx));
        view.update(cx, |view, cx| {
            view.hold("earlier".into(), Vec::new(), cx);
            view.composer.update(cx, |field, cx| field.set_value("later", window, cx));
            assert!(view.recovery_pending(cx));
            assert!(!view.can_flush_held(cx));
            view.resume_with_message(window, cx);
            assert_eq!(view.draft(cx), "later");
            assert_eq!(view.held_words(), ["earlier"]);
            assert!(view.terminal.read(cx).chat().unwrap().asked().is_some());
        });
    })
    .unwrap();
}

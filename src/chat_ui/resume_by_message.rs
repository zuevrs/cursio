//! A message typed in a Thread whose agent ended resumes the Thread and goes with it (b2415).
//!
//! The band of an ended Thread (`chat_states::ended`) stood in the field's place, so a person pressed `Resume Thread` first and typed after. Now the field stays under the band and
//! takes words (its empty line says that a message resumes the Thread), and Return or the send button does what the press does with the message in hand: the words wait here
//! as those said before an agent is up wait (`held`), and the window begins the Thread again in this place, going back to its session, and takes them along
//! (`Workspace::begin_again_keeping_held`, the way of `Resume Thread` and `Try again`); they are told to the agent in the frame in which it is ready (`flush_held`), once.
//! The band keeps its button for the press without a message. A press that cannot begin the Thread (the shell of the pane has something else to do) leaves the words in the
//! strip over the field with the line that says why, and `Resume Thread` goes on with them later.

use super::*;

/// What the empty field says under the band of an ended Thread: a message is the way back.
pub(super) const RESUME_FIELD: &str = tr_const!("Send a message to resume this Thread");

/// The same where the agent's start was given up on and the band's button says `Try again`.
pub(super) const TRY_AGAIN_FIELD: &str = tr_const!("Send a message to try again");

/// What the foot line says when a line of commands is typed where the agent is gone: why it was not sent, and what to do (b2957).
pub(super) const NOT_SENT_COMMAND: &str = tr_const!("not sent: the agent is not running, so a / command cannot run; resume the Thread first, then type it again");

impl ChatView {
    /// Whether a message typed here resumes the Thread: its agent ended (or its start was given up on) and the folder is there (`States::resumes_on_message`).
    pub(super) fn resumes_on_message(&self, cx: &App) -> bool {
        self.states.read(cx).resumes_on_message(cx)
    }

    /// What the empty field says while a message resumes the Thread: the band's button says `Try again` for a start that was given up on, and `Resume Thread` for a program that ran.
    pub(super) fn resume_field_words(&self, cx: &App) -> &'static str {
        if self.terminal.read(cx).ended().is_some_and(|ended| ended.why == chat_states::Why::TimedOut) { tr!(TRY_AGAIN_FIELD) } else { tr!(RESUME_FIELD) }
    }

    /// Return, or the send button, in the field of a Thread that a message resumes: the words are held, the field is emptied, and the window is asked to begin the Thread again in
    /// this place (`ChatEvent::ResumeThread`, the band's own press), which takes the words to the new Thread. Nothing is told to an agent here: there is none. An empty field is no
    /// message (the press without one is the band's button), and a line of the window's own commands is not words for an agent that is not there to run them: it stays in the field, and the
    /// foot line says why it was not sent and what to do (`NOT_SENT_COMMAND`).
    pub(super) fn resume_with_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().trim().to_string();
        let files: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        // What a mention names is still being read: the message waits for it, as it is not to go without what it names.
        if (text.is_empty() && files.is_empty()) || !self.mentions.reading.is_empty() {
            return;
        }
        if text.starts_with('/') {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!(NOT_SENT_COMMAND), cx));
            return;
        }
        if chat::too_long_to_say(&chat::Input::Say { text: text.clone(), files: files.clone() }) {
            self.terminal.update(cx, |terminal, cx| terminal.note(NOT_SENT_TOO_LONG, cx));
            return;
        }
        let session = self.terminal.read(cx).session().map(str::to_string);
        self.hold(text.clone(), files.clone());
        self.files.clear();
        self.path_offers.clear();
        self.recall.push(&text, &files);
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
}

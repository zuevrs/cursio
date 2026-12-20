//! The line that a spoken call leaves in its Thread when it ends (`chat::call_note`): `The call ended · 3:12 · 4 messages` and, where the call said something and the Thread can say for certain which row
//! its words begin at, ONE plain button, `Replies`, which brings the words back among the rows and takes the list to the first of them. The line stands for them (`call_fold.rs`): the rows of the Thread
//! keep every word of the call, and the list leaves the phrases out until the button is pressed; a second press, `Hide replies`, puts them behind the line again, and the pill that the list shows once it
//! is away from its end (`Back to the latest`) is the way back. A call that said nothing is the words alone, for there is nothing for the button to go to, and so is a
//! call whose first message the Thread cannot tell from another (it was told again from its session and the rows are not as they were counted, a message of the same words stands twice after the same
//! words): a button that could take the reader to a message that the call did not say is not drawn. The row is `button.rs`'s.

use super::*;
use crate::chat::call_note::{self, Ended};
use crate::chat_ui::context_switch::DOT;

/// What the line says first: the call is over (the words that the strip has for it).
const ENDED: &str = tr_const!("The call ended");
/// The button that brings back what was said in the call, and goes to it.
const REPLIES: &str = tr_const!("Replies");
/// The same button once the words are among the rows: it puts them away again.
const HIDE_REPLIES: &str = tr_const!("Hide replies");
/// The key under which a Thread keeps what it found of where a call's words begin, for as long as its rows do not change (`Rows::memo_for`).
const CALL_START: &str = "call_start";

/// The words of the line in the language of the window: the call is over, how long it went, and how many messages were said in it.
pub(in crate::chat_ui) fn words(ended: Ended) -> String {
    let mut line = format!("{}{DOT}{}", tr!(ENDED), call_note::clock(ended.secs));
    if ended.messages > 0 {
        line.push_str(DOT);
        line.push_str(&tr_n!(ended.messages, "{n} message", "{n} messages"));
    }
    line
}

/// The row of the note number `ix`, which `chat::call_note::read` says is the end of a call.
pub(super) fn row(ix: usize, ended: Ended, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let line = words(ended);
    // The way to the words is offered where the Thread can say which row they begin at; where it cannot, the words are all there is. It says what a press does: the words are brought back, or put away.
    let (goes, shown) = if ended.messages > 0 {
        view.read_with(cx, |this, cx| this.call_start(ix, cx).map(|first| this.call_words_shown(first, cx))).ok().flatten().map_or((false, false), |shown| (true, shown))
    } else {
        (false, false)
    };
    if !goes {
        return button::plain_row(ix, &line, "chat-call-ended", theme, view);
    }
    let label = if shown { tr!(HIDE_REPLIES) } else { tr!(REPLIES) };
    let offer = button::Offer { label, words: "chat-call-ended", button: "chat-call-replies", bad: false, press: |this, ix, cx| this.show_call_words(ix, cx) };
    button::row(ix, &line, offer, theme, view, cx)
}

impl ChatView {
    /// The row that the call that the note number `ix` ends began at, or none where the Thread cannot say it for certain.
    ///
    /// In the Thread that the call ended in, the row has a name that stays with it (`ChatLog::call_start_of`) and that is all that is asked. A Thread that was told again from its session has none
    /// of those names, and the note's own part (`call_note::opening`) is believed only where the Thread has all its rows (no preview of them stands, none is being loaded, the earlier ones were
    /// loaded) and exactly one row of it fits (`call_note::first_row`). Nothing else is believed, and no row is ever picked by a count back from the note.
    pub(crate) fn call_start(&self, ix: usize, cx: &App) -> Option<usize> {
        let log = self.terminal.read(cx).chat()?;
        let crate::chat::Item::Note { text, .. } = log.items.get(ix)? else { return None };
        if let Some(row) = log.call_start_of(ix) {
            return Some(row);
        }
        if log.previewing() || log.loading_total.is_some() || log.waking || log.resumed.is_some_and(|(loaded, _)| !loaded) {
            return None;
        }
        let opening = call_note::opening(text)?;
        *log.items.memo_for(CALL_START, (ix, opening), |rows| call_note::first_row(rows, ix, opening))
    }

    /// `Replies`: the words of the call that the note number `ix` ends come back among the rows, and the list goes to the first message of the call (`call_start`), as it goes to a Find hit, and
    /// `Back to the latest` brings it back. Once they are back, the same button puts them behind the line again (`Hide replies`). A Thread that cannot say where the call began (the rows are not the
    /// ones that the call was counted in) has nowhere to go, and nothing moves.
    pub(super) fn show_call_words(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(first) = self.call_start(ix, cx) else { return };
        if self.call_words_shown(first, cx) {
            self.hide_call_words(first, cx);
        } else {
            self.glide_to(first, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    /// The line is said in the language of the window, with the count in the form that the language gives it, and a call that said nothing has no count at all.
    #[test]
    fn the_line_is_said_in_the_language_of_the_window_with_the_count_in_the_form_it_takes() {
        let english = words(Ended { secs: 192, messages: 3 });
        assert_eq!(english.matches(DOT).count(), 2, "the call is over, how long it went, how many: {english}");
        assert_eq!(words(Ended { secs: 192, messages: 0 }).matches(DOT).count(), 1, "a call that said nothing has no count");
        let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
        let russian = words(Ended { secs: 192, messages: 3 });
        assert_ne!(russian, english, "the table has the words of the line");
        assert!(russian.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter)), "{russian}");
        assert!(russian.contains("3:12"), "the clock is the same in every language: {russian}");
        let forms: Vec<String> = [1, 3, 5].into_iter().map(|messages| words(Ended { secs: 192, messages })).collect();
        assert!(forms[0] != forms[1] && forms[1] != forms[2] && forms[0] != forms[2], "a count takes the form of its own: {forms:?}");
        assert_ne!(tr!(REPLIES), "Replies", "the button has its word");
        assert_ne!(tr!(HIDE_REPLIES), "Hide replies", "and so has the same button once the words are back among the rows");
    }
}

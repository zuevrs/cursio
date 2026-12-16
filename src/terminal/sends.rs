//! The messages that a Thread said to its agent and that the window follows until the server is known to have read them (`Session::input_marked`).
//!
//! A message leaves the field as soon as the line to the session server has taken it. What happens to it from there is told by the line, once for each message (`Incoming::Attempt`):
//! the server read it (and nothing is said), it never left the window, or the line ended before it was known. The last two are the ones a person may want to write again, so the
//! words, the chips that stood in them and the files that went with them are kept here, in the pane's own terminal (a message that was lost on one pane is never offered on another,
//! and it goes with the pane), until the person brings them back by hand (`ChatView::bring_back_unsent`) or the Thread is let go of. Nothing is sent again by the window, and nothing
//! of this is written to disk: the book is what a window remembers of its own messages, no more.
//!
//! Which message is which is the attempt that was made for it, never its words: two messages of the same words, with the same files or none, are two attempts.

use super::*;
use crate::scrollsave::SavedChip;
use crate::session::{Attempt, Outcome};

/// How many messages of a Thread are kept at once, followed or lost. The line follows no more than this many at a time (`session::sends::MOST_AFLOAT`) and refuses the rest, so that
/// their words stay in the field; past this the book lets go of the oldest, whose words the Up arrow of the field still has, as it has everything that was sent.
pub(crate) const MOST_KEPT: usize = 32;

/// What the line says went wrong with a message, which is also what the person is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Doubt {
    /// It never left the window: the agent cannot have it.
    NotSent,
    /// It left, and the line ended before the server was heard to have read it: the agent may have it, and the window cannot tell.
    Unsure,
}

/// A message of the person's as the field held it when it was sent: what is needed to write it again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sent {
    pub(crate) attempt: Attempt,
    /// The words as the field held them (not the text that was cut for the agent), and `chips` stood in them.
    pub(crate) words: String,
    /// Where the chips stood in `words` (bytes of the text).
    pub(crate) chips: Vec<SavedChip>,
    /// The paths of the files that went along with the words; the files themselves are not copied, and are looked for where they were when the message is written again.
    pub(crate) files: Vec<String>,
    /// What was told of it, once it was told.
    doubt: Option<Doubt>,
}

impl Sent {
    pub(crate) fn new(attempt: Attempt, words: String, chips: Vec<SavedChip>, files: Vec<String>) -> Sent {
        Sent { attempt, words, chips, files, doubt: None }
    }
}

/// The messages that one Thread follows, in the order that they were sent.
#[derive(Default)]
pub(crate) struct Sends {
    kept: VecDeque<Sent>,
}

impl Sends {
    /// A message was given to the line: it is followed from now on. When the book is full the oldest message that is already told as lost is let go of first (the arrow up of the
    /// field still has its words, as it has for everything that was sent), then the oldest one that is not.
    pub(crate) fn follow(&mut self, sent: Sent) {
        if self.kept.len() >= MOST_KEPT {
            let at = self.kept.iter().position(|kept| kept.doubt.is_some()).unwrap_or(0);
            self.kept.remove(at);
        }
        self.kept.push_back(sent);
    }

    /// What the line says became of the message of `attempt`: nothing is said of one that the server read, and it is let go of; one that went wrong is kept and told the
    /// first time only. It says what the person is to be told, or nothing for a message that is not in the book (it was let go of, or it is another Thread's).
    pub(crate) fn settle(&mut self, attempt: Attempt, outcome: Outcome) -> Option<Doubt> {
        let at = self.kept.iter().position(|sent| sent.attempt == attempt)?;
        let doubt = match outcome {
            Outcome::Heard => {
                self.kept.remove(at);
                return None;
            }
            Outcome::NotSent => Doubt::NotSent,
            Outcome::Unsure => Doubt::Unsure,
        };
        let sent = &mut self.kept[at];
        if sent.doubt.is_some() {
            return None;
        }
        sent.doubt = Some(doubt);
        Some(doubt)
    }

    /// Whether some message was told as lost and is still here to be brought back.
    pub(crate) fn has_lost(&self) -> bool {
        self.kept.iter().any(|sent| sent.doubt.is_some())
    }

    /// The message that was lost first and has not been brought back: the messages come back in the order that they were written, so that said again they are said in that order.
    pub(crate) fn take_lost(&mut self) -> Option<Sent> {
        let at = self.kept.iter().position(|sent| sent.doubt.is_some())?;
        self.kept.remove(at)
    }

    /// How many messages are in the book, whatever became of them (for the tests).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.kept.len()
    }

    /// The attempts that are in the book, oldest first (for the tests).
    #[cfg(test)]
    pub(crate) fn attempts(&self) -> Vec<Attempt> {
        self.kept.iter().map(|sent| sent.attempt).collect()
    }
}

/// What a person is told of a message that did not leave: the Up arrow in an empty field is the way back to it.
const NOT_SENT: &str = tr_const!("Not sent: the connection broke first, so the Up arrow in an empty field brings it back");
/// What a person is told of a message that left, and that the server was not heard to read before the line ended.
const MAY_NOT_HAVE_ARRIVED: &str = tr_const!("May not have arrived: the connection broke after, so the Up arrow in an empty field brings it back");

impl Terminal {
    /// A message of the person's was given to the line, which follows it (`Session::input_marked`): the window keeps what is needed to write it again until it is known to have arrived.
    pub(crate) fn follow_send(&mut self, sent: Sent) {
        self.sends.follow(sent);
    }

    /// What the line says became of a message that was followed: the first time that it went wrong it is said in the Thread, as a plain note that stays where it was said (a red note
    /// is wiped by the Thread that is told again after the line is mended, and this is just the time that a person needs it).
    pub(super) fn hear_attempt(&mut self, attempt: Attempt, outcome: Outcome, cx: &mut Context<Self>) {
        self.tap.settled(attempt, outcome);
        let Some(doubt) = self.sends.settle(attempt, outcome) else { return };
        let words = match doubt {
            Doubt::NotSent => tr!(NOT_SENT),
            Doubt::Unsure => tr!(MAY_NOT_HAVE_ARRIVED),
        };
        self.note_plainly(&words, cx);
    }

    /// Whether a message of this Thread was told as lost and can be brought back.
    pub(crate) fn has_lost_send(&self) -> bool {
        self.sends.has_lost()
    }

    /// The message that was told as lost first, taken out of the book to be put on the field again.
    pub(crate) fn take_lost_send(&mut self) -> Option<Sent> {
        self.sends.take_lost()
    }

    /// What the line would say of a message, handed to the pane by a test: the pane of a test window has no server that says anything.
    #[cfg(test)]
    pub(crate) fn hears_the_line_say(&mut self, attempt: Attempt, outcome: Outcome, cx: &mut Context<Self>) {
        self.handle_events(vec![Incoming::Attempt(attempt, outcome)], cx);
    }

    /// The messages that the book holds, for the tests.
    #[cfg(test)]
    pub(crate) fn sends_for_test(&self) -> &Sends {
        &self.sends
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(attempt: Attempt, words: &str, files: &[&str]) -> Sent {
        Sent::new(attempt, words.to_string(), Vec::new(), files.iter().map(|file| file.to_string()).collect())
    }

    #[test]
    fn a_message_that_the_server_read_is_let_go_of_and_nothing_is_said() {
        let mut book = Sends::default();
        let attempt = Attempt::next();
        book.follow(sent(attempt, "hello", &[]));
        assert_eq!(book.settle(attempt, Outcome::Heard), None);
        assert_eq!(book.len(), 0);
        assert!(!book.has_lost());
    }

    #[test]
    fn a_message_that_went_wrong_is_told_once_and_kept_until_it_is_taken() {
        let mut book = Sends::default();
        let (one, two) = (Attempt::next(), Attempt::next());
        book.follow(sent(one, "one", &["/work/one.png"]));
        book.follow(sent(two, "two", &[]));
        assert!(!book.has_lost(), "nothing is lost until the line says so");
        assert!(book.take_lost().is_none(), "and a message that is still on its way is not offered");
        assert_eq!(book.settle(one, Outcome::NotSent), Some(Doubt::NotSent));
        assert_eq!(book.settle(one, Outcome::Unsure), None, "what was told is not told again");
        assert_eq!(book.settle(two, Outcome::Unsure), Some(Doubt::Unsure));
        let first = book.take_lost().expect("the one that was lost first");
        assert_eq!((first.attempt, first.words.as_str(), first.files.as_slice()), (one, "one", &["/work/one.png".to_string()][..]));
        assert_eq!(book.take_lost().map(|sent| sent.attempt), Some(two));
        assert!(book.take_lost().is_none());
        assert_eq!(book.len(), 0);
    }

    #[test]
    fn messages_of_the_same_words_are_two_and_come_back_each_with_its_own_files() {
        let mut book = Sends::default();
        let (one, two) = (Attempt::next(), Attempt::next());
        book.follow(sent(one, "same words", &["/work/a.png"]));
        book.follow(sent(two, "same words", &["/work/b.png"]));
        assert_eq!(book.settle(two, Outcome::NotSent), Some(Doubt::NotSent), "the second was lost, and it is the second that is told");
        assert_eq!(book.len(), 2);
        assert_eq!(book.take_lost().map(|sent| sent.files), Some(vec!["/work/b.png".to_string()]));
        assert_eq!(book.attempts(), vec![one], "the first is still followed, with its own file");
        assert_eq!(book.settle(one, Outcome::Unsure), Some(Doubt::Unsure));
        assert_eq!(book.take_lost().map(|sent| sent.files), Some(vec!["/work/a.png".to_string()]));
    }

    #[test]
    fn what_another_thread_sent_is_not_in_the_book() {
        let mut book = Sends::default();
        book.follow(sent(Attempt::next(), "mine", &[]));
        assert_eq!(book.settle(Attempt::next(), Outcome::NotSent), None);
        assert!(!book.has_lost());
    }

    #[test]
    fn the_book_is_bounded_and_lets_go_of_what_was_told_first() {
        let mut book = Sends::default();
        let lost = Attempt::next();
        book.follow(sent(lost, "lost", &[]));
        assert_eq!(book.settle(lost, Outcome::NotSent), Some(Doubt::NotSent));
        let afloat: Vec<Attempt> = (0..MOST_KEPT + 3).map(|_| Attempt::next()).collect();
        for attempt in &afloat {
            book.follow(sent(*attempt, "on its way", &[]));
        }
        assert_eq!(book.len(), MOST_KEPT);
        assert!(!book.has_lost(), "the one that was told went first");
        assert_eq!(book.attempts(), afloat[3..].to_vec(), "then the oldest that is still on its way");
    }
}

//! The one message of a turn that the person puts together while a conversation is on: what is typed, what is pasted and what is said, in one text that can be edited.
//!
//! This is only the text and where things go in it. It knows no clock, no microphone and no Thread, and it never sends anything: the order of the conversation (`Machine`) holds it while
//! the person edits, hands it over when they ask, and lets go of it when they do.
//!
//! What it holds to:
//!
//! - Only the last words of a talk are ever put in. What the recognizer has heard so far is shown beside the message and is not in it, so that nothing that was only partly heard can be
//!   sent with it, whatever is pressed.
//! - The words of a talk go where the caret was when the talk began, and that place is followed through every edit: text typed or pasted before it moves it along, text at it stays
//!   after it (the words were begun first), text after it leaves it alone.
//! - What the person has written is theirs: the words come in as one piece at their place and nothing else of the text is touched.
//! - Words that come while an input method has letters marked in the field wait for it to let go, in the order they came: putting them in would change the text under the composition.

/// One change of a text: `removed` bytes at `at` were replaced by `added` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Splice {
    pub at: usize,
    pub removed: usize,
    pub added: usize,
}

impl Splice {
    /// The change that takes `old` to `new`, with what they share at the start and at the end left out; `None` where they are the same. It is cut at the edges of characters.
    pub fn between(old: &str, new: &str) -> Option<Splice> {
        if old == new {
            return None;
        }
        let (a, b) = (old.as_bytes(), new.as_bytes());
        let mut at = a.iter().zip(b).take_while(|(x, y)| x == y).count();
        while !(old.is_char_boundary(at) && new.is_char_boundary(at)) {
            at -= 1;
        }
        let room = a.len().min(b.len()) - at;
        let mut same = a.iter().rev().zip(b.iter().rev()).take(room).take_while(|(x, y)| x == y).count();
        while same > 0 && !(old.is_char_boundary(a.len() - same) && new.is_char_boundary(b.len() - same)) {
            same -= 1;
        }
        Some(Splice { at, removed: a.len() - at - same, added: b.len() - at - same })
    }

    /// Where a place of the old text is in the new one. A place at the very spot of an insertion stays in front of it, or goes behind it (`after`); a place that was in what is gone is
    /// where it went.
    pub fn map(self, place: usize, after: bool) -> usize {
        let gone_to = self.at + self.removed;
        if place < self.at {
            place
        } else if place == self.at && self.removed == 0 {
            if after { self.at + self.added } else { self.at }
        } else if place >= gone_to {
            place - self.removed + self.added
        } else {
            self.at
        }
    }
}

/// The text of the message, the caret in it, and the place that the words of a talk are waiting to go to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    text: String,
    /// Where the caret was, as the field said last, for a talk that begins.
    caret: usize,
    /// Where the words of the talk that is open go. Followed through every edit (`edited`).
    anchor: Option<usize>,
    /// An input method has letters marked in the field.
    composing: bool,
    /// The last words of talks that came while it composed, each with the place it goes to, in the order they came.
    held: Vec<(usize, String)>,
}

impl Message {
    /// A message with nothing in it.
    pub fn new() -> Message {
        Message::default()
    }

    /// A message that begins as `text` (words that did not go), with the caret at its end.
    pub fn of(text: &str) -> Message {
        Message { text: text.to_string(), caret: text.len(), ..Message::default() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether there is nothing in it that could be sent.
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// What is handed over if it is sent: the text as it stands, with the blank lines at its ends and the blanks after its last word taken off, and nothing inside it changed (the line breaks of
    /// a pasted error and the indentation of its code are the person's).
    pub fn to_send(&self) -> String {
        let end = self.text.trim_end();
        let mut start = 0;
        for line in end.split_inclusive('\n') {
            if !line.trim().is_empty() {
                break;
            }
            start += line.len();
        }
        end[start..].to_string()
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn composing(&self) -> bool {
        self.composing
    }

    /// Whether the words of a talk are expected: one is open, or what it said waits for the input method.
    pub fn expects_words(&self) -> bool {
        self.anchor.is_some() || !self.held.is_empty()
    }

    /// How many last words wait for the input method to let go.
    pub fn waiting(&self) -> usize {
        self.held.len()
    }

    /// A talk begins: its words will go where the caret is now.
    pub fn begin_talk(&mut self) {
        self.anchor = Some(floor(&self.text, self.caret));
    }

    /// The talk is over and whatever it said has been put in (`said`) or let go of.
    pub fn end_talk(&mut self) {
        self.anchor = None;
    }

    /// The field says what it holds now: the text, where the caret is, and whether an input method has letters marked in it. The text is the person's whatever it is, and the places that
    /// the words of a talk are waiting for are followed through the change. Returns whether the text is not what it was, whether by the person's change or by words that waited and went in now.
    pub fn edited(&mut self, text: &str, caret: usize, composing: bool) -> bool {
        let mut changed = false;
        if let Some(splice) = Splice::between(&self.text, text) {
            self.text = text.to_string();
            self.anchor = self.anchor.map(|at| splice.map(at, false));
            for (at, _) in &mut self.held {
                *at = splice.map(*at, false);
            }
            changed = true;
        }
        self.caret = floor(&self.text, caret);
        self.composing = composing;
        changed | self.settle()
    }

    /// The last words of the talk that was open are put in, at its place: with a space between them and what they stand against, and none where there is a blank or a line break already. Words
    /// that are empty put nothing in. While letters are marked in the field they wait. Returns whether the text changed.
    pub fn said(&mut self, words: &str) -> bool {
        let at = self.anchor.take();
        let words = words.trim();
        let Some(at) = at else { return false };
        if words.is_empty() {
            return false;
        }
        if self.composing {
            self.held.push((at, words.to_string()));
            return false;
        }
        self.put_in(at, words);
        true
    }

    /// What waited for the input method goes in now that none has letters marked.
    fn settle(&mut self) -> bool {
        if self.composing || self.held.is_empty() {
            return false;
        }
        // One at a time: what still waits is moved along by what went in before it.
        while !self.held.is_empty() {
            let (at, words) = self.held.remove(0);
            let at = floor(&self.text, at);
            self.put_in(at, &words);
        }
        true
    }

    fn put_in(&mut self, at: usize, words: &str) {
        let (before, after) = self.text.split_at(at);
        let left = if before.is_empty() || before.ends_with(char::is_whitespace) { "" } else { " " };
        let right = if after.is_empty() || after.starts_with(char::is_whitespace) || after.starts_with(['.', ',', ';', ':', '!', '?', ')', ']', '}']) { "" } else { " " };
        let piece = format!("{left}{words}{right}");
        self.text.insert_str(at, &piece);
        let splice = Splice { at, removed: 0, added: piece.len() };
        // What is still to come stands behind what came first when it is at the same place; the caret goes on after the words, as it does after what is typed.
        self.anchor = self.anchor.map(|other| splice.map(other, true));
        for (other, _) in &mut self.held {
            *other = splice.map(*other, true);
        }
        self.caret = splice.map(self.caret, true);
    }
}

/// `place`, or the nearest place before it that is the edge of a character and inside the text.
pub fn floor(text: &str, place: usize) -> usize {
    let mut place = place.min(text.len());
    while !text.is_char_boundary(place) {
        place -= 1;
    }
    place
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_what_two_texts_do_not_share() {
        assert_eq!(Splice::between("abc", "abc"), None);
        assert_eq!(Splice::between("", "abc"), Some(Splice { at: 0, removed: 0, added: 3 }));
        assert_eq!(Splice::between("abc", ""), Some(Splice { at: 0, removed: 3, added: 0 }));
        assert_eq!(Splice::between("hello world", "hello brave world"), Some(Splice { at: 6, removed: 0, added: 6 }));
        assert_eq!(Splice::between("hello world", "hello there"), Some(Splice { at: 6, removed: 5, added: 5 }));
        // The start and the end are not counted twice where the same letters stand on both sides of a change.
        assert_eq!(Splice::between("aa", "aaa"), Some(Splice { at: 2, removed: 0, added: 1 }));
        assert_eq!(Splice::between("abab", "ab"), Some(Splice { at: 2, removed: 2, added: 0 }));
    }

    #[test]
    fn a_change_is_cut_at_the_edges_of_characters() {
        // `é` and `è` share their first byte: the change is the whole letter.
        let splice = Splice::between("caf\u{e9}!", "caf\u{e8}!").expect("a change");
        assert_eq!((splice.at, splice.removed, splice.added), (3, 2, 2));
        let splice = Splice::between("\u{4f60}\u{597d}", "\u{4f60}\u{597d}\u{4f60}").expect("a change");
        assert_eq!((splice.at, splice.removed, splice.added), (6, 0, 3));
    }

    #[test]
    fn a_place_follows_a_change_and_a_place_at_an_insertion_stays_in_front_or_goes_behind_as_asked() {
        let insert = Splice { at: 5, removed: 0, added: 3 };
        assert_eq!(insert.map(2, false), 2, "before it");
        assert_eq!(insert.map(5, false), 5, "at it, in front");
        assert_eq!(insert.map(5, true), 8, "at it, behind");
        assert_eq!(insert.map(9, false), 12, "after it");
        let cut = Splice { at: 3, removed: 3, added: 0 };
        assert_eq!(cut.map(6, false), 3, "the end of what was cut is where it was cut");
        assert_eq!(cut.map(4, false), 3, "inside what was cut");
        assert_eq!(cut.map(3, false), 3);
        let replace = Splice { at: 3, removed: 3, added: 2 };
        assert_eq!(replace.map(6, false), 5, "after what replaced it");
        assert_eq!(replace.map(3, false), 3, "in front of what replaced it");
    }

    #[test]
    fn spoken_words_go_into_an_empty_message_whole_and_a_talk_that_said_nothing_puts_nothing_in() {
        let mut message = Message::new();
        message.begin_talk();
        assert!(message.said("  look at this  "));
        assert_eq!(message.text(), "look at this");
        assert!(!message.expects_words());
        message.begin_talk();
        assert!(!message.said("   "));
        assert_eq!(message.text(), "look at this");
        assert!(!message.said("words that came with no talk open"), "a final without a talk puts nothing in");
        assert_eq!(message.text(), "look at this");
    }

    #[test]
    fn words_go_where_the_caret_was_when_the_talk_began_with_a_space_only_where_one_is_needed() {
        let mut message = Message::new();
        message.edited("see /src/main.rs", 16, false);
        message.begin_talk();
        message.said("and fix it");
        assert_eq!(message.text(), "see /src/main.rs and fix it");

        let mut middle = Message::new();
        middle.edited("first third", 6, false);
        middle.begin_talk();
        middle.said("second");
        assert_eq!(middle.text(), "first second third");

        let mut line = Message::new();
        line.edited("error: boom\n", 12, false);
        line.begin_talk();
        line.said("why does this fail");
        assert_eq!(line.text(), "error: boom\nwhy does this fail", "no space after a line break");

        let mut before_comma = Message::new();
        before_comma.edited("see this, please", 8, false);
        before_comma.begin_talk();
        before_comma.said("file");
        assert_eq!(before_comma.text(), "see this file, please", "no space before a comma that stood there");
    }

    #[test]
    fn what_is_typed_or_pasted_before_the_place_moves_the_words_along_and_what_comes_after_leaves_them() {
        let mut message = Message::new();
        message.edited("tail", 4, false);
        message.begin_talk();
        // A paste at the start of the text, before the place of the words.
        message.edited("/Users/me/a.rs tail", 15, false);
        message.said("fix");
        assert_eq!(message.text(), "/Users/me/a.rs tail fix");

        let mut after = Message::new();
        after.edited("head", 4, false);
        after.begin_talk();
        after.edited("head and more", 13, false);
        after.said("words");
        assert_eq!(after.text(), "head words and more", "text typed at the place stays behind the words, which were begun first");
    }

    #[test]
    fn text_typed_at_the_very_place_of_the_words_stays_after_them_because_they_were_begun_first() {
        let mut message = Message::new();
        message.begin_talk();
        message.edited("pasted", 6, false);
        message.said("look at this");
        assert_eq!(message.text(), "look at this pasted");
    }

    #[test]
    fn a_multiline_paste_comes_through_with_every_line_break_and_the_blank_lines_at_its_ends_do_not() {
        let mut message = Message::new();
        message.begin_talk();
        message.said("what does this mean");
        let error = "\n\n  error[E0308]: mismatched types\n   --> src/main.rs:4:9\n    |\n4   |     let x: u32 = \"a\";\n\n";
        let text = format!("{} {}", message.text(), error);
        message.edited(&text, text.len(), false);
        assert_eq!(message.to_send(), "what does this mean \n\n  error[E0308]: mismatched types\n   --> src/main.rs:4:9\n    |\n4   |     let x: u32 = \"a\";");
        let mut blank = Message::new();
        blank.edited("\n  \n", 4, false);
        assert!(blank.is_blank());
        assert_eq!(blank.to_send(), "");
        let mut indented = Message::new();
        indented.edited("\n    fn main() {}\n", 0, false);
        assert_eq!(indented.to_send(), "    fn main() {}", "the indentation of the first line is the person's");
    }

    #[test]
    fn words_that_come_while_letters_are_marked_wait_and_go_in_when_the_input_method_lets_go() {
        let mut message = Message::new();
        message.edited("see ", 4, false);
        message.begin_talk();
        message.edited("see ni", 6, true);
        assert!(!message.said("the file"), "nothing is put in under a composition");
        assert_eq!(message.text(), "see ni");
        assert_eq!(message.waiting(), 1);
        assert!(message.expects_words());
        // The input method is still at it: the person goes on, and the words go on waiting.
        assert!(message.edited("see nih", 7, true), "the person's letters changed the text");
        assert_eq!(message.text(), "see nih");
        assert_eq!(message.waiting(), 1);
        // And it lets go with the word it made: the words go in at their place, in front of it.
        assert!(message.edited("see \u{4f60}\u{597d}", 10, false));
        assert_eq!(message.text(), "see the file \u{4f60}\u{597d}");
        assert_eq!(message.waiting(), 0);
        assert!(!message.expects_words());
    }

    #[test]
    fn two_talks_that_waited_at_one_place_go_in_the_order_they_came() {
        let mut message = Message::new();
        message.edited("x", 1, true);
        message.begin_talk();
        message.said("first");
        message.begin_talk();
        message.said("second");
        assert_eq!(message.waiting(), 2);
        message.edited("x", 1, false);
        assert_eq!(message.text(), "x first second");
    }

    #[test]
    fn partial_words_have_no_way_into_the_text() {
        // The only way in is `said`, which is the last words of a talk: a talk that is open and has no last words yet adds nothing, whatever the person does around it.
        let mut message = Message::new();
        message.begin_talk();
        message.edited("typed", 5, false);
        message.edited("typed more", 10, false);
        assert_eq!(message.text(), "typed more");
        assert_eq!(message.to_send(), "typed more");
        assert!(message.expects_words());
    }

    #[test]
    fn the_caret_is_kept_where_the_person_had_it_and_follows_the_words_that_go_in_at_it() {
        let mut message = Message::new();
        message.edited("abc def", 3, false);
        message.begin_talk();
        message.said("X");
        assert_eq!(message.text(), "abc X def");
        assert_eq!(message.caret(), 5, "the caret was at the words: it goes on after them");
        let mut elsewhere = Message::new();
        elsewhere.edited("abc def", 7, false);
        elsewhere.begin_talk();
        elsewhere.edited("abc def", 2, false);
        elsewhere.said("X");
        assert_eq!(elsewhere.text(), "abc def X", "the words go where the talk began, whatever the caret did since");
        assert_eq!(elsewhere.caret(), 2, "and the caret stays where the person put it");
    }

    #[test]
    fn a_caret_that_is_out_of_the_text_or_inside_a_letter_is_brought_back_in() {
        assert_eq!(floor("abc", 10), 3);
        assert_eq!(floor("\u{4f60}\u{597d}", 1), 0);
        assert_eq!(floor("\u{4f60}\u{597d}", 4), 3);
        let mut message = Message::new();
        message.edited("\u{4f60}\u{597d}", 4, false);
        assert_eq!(message.caret(), 3);
    }
}

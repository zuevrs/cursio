//! The `Reset` inside a text area of a person's own words (`Custom instructions`, and the two asks of `Commit and pull request asks`) asks before it does anything: at one press the words
//! are gone, both what is typed and what the file keeps of them, and a text of some thousand letters is a text that took a while to write. The first press only asks (the word says
//! `Sure? Reset it`, as the other Resets of the settings do); the press after it does the work. Typing in the area, or `Use`, is the answer `Keep`.

use super::*;

/// What a press on the Reset of a text area comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reset {
    /// Only the question is put.
    Ask,
    /// The work is done.
    Do,
}

/// What a press on Reset does: it asks where there are words to lose (typed in the area, or kept by the file) and the question was not put yet; it does the work otherwise. An area
/// with no words in it, typed or kept, has nothing to ask about.
pub(super) fn reset_press(asked: bool, typed: &str, kept: &str) -> Reset {
    let words = !typed.trim().is_empty() || !kept.trim().is_empty();
    if words && !asked { Reset::Ask } else { Reset::Do }
}

impl SettingsView {
    /// A press on the Reset named `id` of an area holding `typed`, where the file keeps `kept`: true when the work is to be done now, false when the question was put instead.
    pub(super) fn reset_goes(&mut self, id: &'static str, typed: &str, kept: &str, cx: &mut Context<Self>) -> bool {
        match reset_press(self.reset_asked == Some(id), typed, kept) {
            Reset::Ask => {
                self.reset_asked = Some(id);
                cx.notify();
                false
            }
            Reset::Do => {
                self.reset_asked = None;
                true
            }
        }
    }

    /// The word of the Reset named `id`: its own, or the question once it was pressed, and whether it is the question (it is drawn in the red of one).
    pub(super) fn reset_face(&self, id: &'static str) -> (&'static str, bool) {
        if self.reset_asked == Some(id) { (tr!("Sure? Reset it"), true) } else { (tr!("Reset"), false) }
    }

    /// Typing, or `Use`, answers the question `Keep`.
    pub(super) fn reset_kept(&mut self) {
        self.reset_asked = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_over_words_asks_first_and_the_second_press_does_it() {
        assert_eq!(reset_press(false, "Answer in French.", ""), Reset::Ask, "typed words, not yet kept");
        assert_eq!(reset_press(false, "", "Answer in French."), Reset::Ask, "words that the file keeps, the area emptied by hand");
        assert_eq!(reset_press(false, "Answer in French.", "Answer in French."), Reset::Ask, "both");
        assert_eq!(reset_press(true, "Answer in French.", "Answer in French."), Reset::Do, "the press after the question");
    }

    #[test]
    fn a_reset_over_nothing_has_nothing_to_ask_about() {
        assert_eq!(reset_press(false, "", ""), Reset::Do);
        assert_eq!(reset_press(false, "  \n ", "\n"), Reset::Do, "blank is no words");
        assert_eq!(reset_press(true, "", ""), Reset::Do);
    }
}

//! The ways out that would let go of the words of a dictation that were kept for the person to put in: closing the pane that keeps them, quitting, and the restart for an update.
//!
//! A talk whose words could not go where it began (the keyboard went elsewhere meanwhile, a pick was not in the draft yet, the program's own screen was under the Thread) keeps them with the pane they
//! were said for: over the field of its Thread (`chat_ui/dictation_kept.rs`) or over its program's screen (`screen_words.rs`), with `Insert` and `Dismiss` beside them. The pane holds them in memory and
//! nothing else does (they are written nowhere, and they are not the draft), so closing it, a quit and the restart for an update would take them with no word said, and what was said into a microphone
//! cannot be said again. These ask first, as the ways out that would drop a text that was changed and not saved, review comments or the message of a spoken call do (`edit_leave.rs`, `peek.rs`,
//! `voice_call.rs`): the first press says how many panes keep such words and nothing goes, the same press again, after the time to read it, goes on. The question inserts, sends and keeps nothing:
//! a press that is not its answer leaves every word where it was, still offered, and words that a late talk adds meanwhile make it a new question that nobody has said yes to.

use super::*;
use gpui_kit::App;

/// What marks the question "discard the dictated words that were kept?" among the questions that `closing_pinned` asks: the top bit, as the ends of the window have, the bit of the question about the
/// message of a call (`voice_call.rs`) and the bit under it, which that one leaves clear. The bits under those name what is asked about.
const KEPT_WORDS_ASKED: u64 = (1_u64 << 63) | (1_u64 << 59) | (1_u64 << 58);

/// The words that one pane keeps for the person to put in, and which pane it is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct KeptWords {
    /// The computer whose window holds the pane: a pane's number is the number that one computer gave it. None for this one.
    machine: Option<String>,
    pane: PaneId,
    words: String,
}

/// The key of the question about the words that `kept` names. The same press answers it only while the panes and the words are the ones that it named: words that a late talk added, or a pane that
/// came to keep some, are asked about anew and are never answered by a yes that was said for words that nobody read.
fn kept_words_asked(kept: &[KeptWords]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut named = kept.to_vec();
    named.sort();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    named.hash(&mut hasher);
    KEPT_WORDS_ASKED | (hasher.finish() & ((1_u64 << 58) - 1))
}

/// What a way out asks when `count` panes keep words that a dictation could not put in: nothing else keeps them, so the way out lets them go.
fn kept_words_asks(count: usize) -> String {
    tr_n!(
        count,
        "Discard the dictated words kept in {n} pane? Insert them first, or do it again to confirm",
        "Discard the dictated words kept in {n} panes? Insert them first, or do it again to confirm"
    )
}

impl Workspace {
    /// The words that the pane `id` keeps for the person to put in: those over the field of its Thread and those over its program's screen, the field's first where it keeps both (a pane that
    /// shows the Thread may keep words that were said for the screen under it). None where it keeps none.
    fn kept_words_of(&self, id: PaneId, cx: &App) -> Option<String> {
        let pane = self.panes.get(&id)?;
        let on_the_field = pane.chat.as_ref().and_then(|chat| chat.read(cx).kept_words().map(str::to_string));
        match (on_the_field, pane.screen_words.as_deref()) {
            (Some(field), Some(screen)) => Some(format!("{field}\n{screen}")),
            (Some(words), None) => Some(words),
            (None, Some(words)) => Some(words.to_string()),
            (None, None) => None,
        }
    }

    /// The words that the panes `panes` of this window keep, as the question about them names them.
    pub(crate) fn kept_words_in(&self, panes: &[PaneId], cx: &App) -> Vec<KeptWords> {
        panes
            .iter()
            .filter_map(|id| Some(KeptWords { machine: self.machine.clone(), pane: *id, words: self.kept_words_of(*id, cx)? }))
            .collect()
    }

    /// The words that the panes of this window keep, as drafts of `window` that a restart tells one from another (`restart_drafts`): the words of one pane are one draft.
    pub(super) fn kept_drafts(&self, window: u64, cx: &App, out: &mut crate::restart_drafts::Drafts) {
        let here: Vec<PaneId> = self.panes.keys().copied().collect();
        for kept in self.kept_words_in(&here, cx) {
            let key = format!("{}/{}", kept.machine.as_deref().unwrap_or_default(), kept.pane);
            out.add(crate::restart_drafts::Draft::new(crate::restart_drafts::Kind::Kept, window, key, &kept.words));
        }
    }

    /// The words that any pane of this window keeps, and those of the windows that hold an agent taken out of it: they are held by those windows alone and end with them.
    pub(crate) fn kept_words_everywhere(&self, cx: &App) -> Vec<KeptWords> {
        let here: Vec<PaneId> = self.panes.keys().copied().collect();
        let mut kept = self.kept_words_in(&here, cx);
        for window in self.agent_window_workspaces() {
            let window = window.read(cx);
            let there: Vec<PaneId> = window.panes.keys().copied().collect();
            kept.extend(window.kept_words_in(&there, cx));
        }
        kept
    }

    /// Whether the way out may go on while `kept` words stand: the first press says how many panes keep some and the way out waits, the same press again, after the time to read it, says yes
    /// (`ask_before_dropping_words`), and only for the words that the question named. The question moves, inserts and sends nothing, and lets nothing go: a press that is not its answer leaves
    /// every word where it was, offered over its pane for `Insert` and `Dismiss`. True when the way out may go on.
    pub(crate) fn ask_before_dropping_kept_words(&mut self, kept: &[KeptWords], repeated: bool, cx: &mut Context<Self>) -> bool {
        self.ask_before_dropping_words(kept_words_asked(kept), kept_words_asks(kept.len()), repeated, cx)
    }

    /// Whether closing the panes `leaves` (a pane, a tab, the others of a tab, the tabs of a project, the tabs that were chosen) waits for the answer to a question about words that nothing else keeps:
    /// those of a spoken call that were not sent (`closing_waits_for_call`) and those that a dictation kept over a Thread or a screen among them. They are asked about before anything else that closing
    /// asks, one question at a time and the call's first, so that a press that is for another question is never taken for the answer to this one. While a question stands nothing is closed and every
    /// word is where it was; the press that answers it closes the panes, and the words go with them.
    pub(super) fn closing_waits_for_words(&mut self, leaves: &[PaneId], repeated: bool, cx: &mut Context<Self>) -> bool {
        if self.closing_waits_for_call(leaves, repeated, cx) {
            return true;
        }
        let kept = self.kept_words_in(leaves, cx);
        !kept.is_empty() && !self.ask_before_dropping_kept_words(&kept, repeated, cx)
    }

    /// Whether the restart for an update waits for the answer to a question: a pane of this window, or of a window that holds an agent taken out of it, keeps words that a dictation could not put
    /// in, and the quit that comes of the restart asks nothing (`update_is_leaving`), so they would go with it unasked. The press that begins the restart is where they are asked about, after the
    /// text that was changed, the review comments and the words of a call.
    pub(super) fn restart_waits_for_kept(&mut self, cx: &mut Context<Self>) -> bool {
        let kept = self.kept_words_everywhere(cx);
        !kept.is_empty() && !self.ask_before_dropping_kept_words(&kept, false, cx)
    }

    /// Whether the start of the new build that nobody pressed for (the switch for the update that goes by itself, and `Update when idle`) must wait: words that a dictation kept are the person's to put
    /// in or to let go of, a start that nobody is at would let them go unasked, and a question that nobody answers must never be answered by the next look at the same moment.
    pub(super) fn kept_words_hold_the_start(&self, cx: &App) -> bool {
        !self.kept_words_everywhere(cx).is_empty()
    }

    /// The question that is put for `count` panes, as a test asks for it: a test names the question by the sentence the window builds and never by its words, so rewording it breaks nothing.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn kept_words_question_for_test(count: usize) -> String {
        kept_words_asks(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(machine: Option<&str>, pane: PaneId, words: &str) -> KeptWords {
        KeptWords { machine: machine.map(str::to_string), pane, words: words.to_string() }
    }

    #[test]
    fn the_question_about_kept_words_is_about_those_words_in_those_panes() {
        let asked = kept_words_asked(&[kept(None, 61, "fix the parser")]);
        assert_eq!(asked, kept_words_asked(&[kept(None, 61, "fix the parser")]), "the same words in the same pane are the same question");
        assert_ne!(asked, kept_words_asked(&[kept(None, 61, "fix the parser\nand the lexer")]), "words that a late talk added are another question: a yes is never said for words that nobody read");
        assert_ne!(asked, kept_words_asked(&[kept(None, 62, "fix the parser")]), "another pane is another question");
        assert_ne!(asked, kept_words_asked(&[kept(Some("far"), 61, "fix the parser")]), "so is the pane of another computer that has the same number");
        assert_ne!(asked, kept_words_asked(&[kept(None, 61, "fix the parser"), kept(None, 62, "run the tests")]), "and a pane that came to keep words too");
    }

    #[test]
    fn the_panes_are_named_in_no_order() {
        let (a, b) = (kept(None, 61, "fix the parser"), kept(None, 62, "run the tests"));
        assert_eq!(kept_words_asked(&[a.clone(), b.clone()]), kept_words_asked(&[b, a]), "the order that the panes were found in does not make another question");
    }

    #[test]
    fn the_key_of_that_question_is_in_the_place_among_the_keys_of_closing_that_no_other_question_has() {
        // `tab_select::group_confirm_key` keeps the top four bits clear, a pane's own key has the bit below the top one, and the questions of the end of the window name themselves by the bits
        // 63 with 62, 61 or 60 (`peek.rs`, `edit_leave.rs`) or 63 with 59 (`voice_call.rs`, which leaves bit 58 clear) or by 63 alone (`tab_ops.rs`).
        for words in ["a", "fix the parser", "run the tests\n\nand then the build"] {
            let key = kept_words_asked(&[kept(None, 61, words)]);
            assert_ne!(key & (1_u64 << 63), 0, "it is a question of the end of the window");
            assert_ne!(key & (1_u64 << 59), 0, "with the bit of the questions about words");
            assert_ne!(key & (1_u64 << 58), 0, "and the bit under it, which tells it from the call's");
            assert_eq!(key & (0b111_u64 << 60), 0, "and none of the bits that the other questions of the end of the window are told apart by");
        }
    }
}

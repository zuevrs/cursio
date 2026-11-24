//! What the agent says that the person writes next (AIR `promptSuggestions`, `ChatLog::suggestion`): shown grey in the field while it is empty, with a quiet `Tab` key at
//! its end; `Tab` puts the words in the field and sends nothing, Escape puts them away, and a first letter typed over them does too. The window never sends a prediction by itself.
//!
//! It is shown only where the field is the person's and the agent is at rest: the field is empty and takes words, nothing is at work, asked or waiting, the agent is not in plan
//! mode and its last turn did not fail (then the field says what it always said), and the pane has room for the words and the key beside them (not a `Small` one).

use super::*;
use crate::controls::key_cap;

/// How many letters of a prediction stand in the field: it is one line that the field does not wrap, and a prediction is a few words. What is cut is still what `Tab` puts in.
const MOST_SHOWN: usize = 90;

/// The words as the field shows them: the first line of the prediction, cut at `MOST_SHOWN` letters with the mark that there is more.
pub(super) fn shown_words(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    if line.chars().count() > MOST_SHOWN { format!("{}\u{2026}", crate::graphemes::head(line, MOST_SHOWN).trim_end()) } else { line.to_string() }
}

impl ChatView {
    /// The prediction that the field shows now, and the `seq` of it: the log has one, the person has not put this one away, and the field and the agent are in a state to take it (see
    /// the top of the file). None says that the field has its ordinary words, which is all that a Thread has where the settings switch the prediction off (`suggest_next`).
    pub(super) fn suggestion_now(&self, cx: &App) -> Option<(u64, String)> {
        if !self.suggest_next || !self.empty || !self.takes_words(cx) || self.narrow_class() < narrow::Class::Medium {
            return None;
        }
        let log = self.terminal.read(cx).chat()?;
        let (seq, text) = log.suggestion.clone()?;
        let at_rest = log.ready && !log.over && log.working.is_none() && log.asked().is_none() && !log.items.iter().any(|item| matches!(item, Item::User { queued: true, .. }));
        (seq > self.suggestion_away && at_rest && !log.in_plan_mode() && !log.failed_last() && !shown_words(&text).is_empty()).then_some((seq, text))
    }

    /// `Tab` with the keyboard in the field: the prediction goes into the field, whole, with the caret after it, and nothing is sent. Whether it was taken: with none shown, `Tab`
    /// is what it always was (the keyboard walks on). It is called from the keystroke that the view listens for (`ChatView::new`), before the window's binding of Tab is.
    pub(super) fn take_suggestion(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.focus.contains_focused(window, cx) {
            return false;
        }
        let Some((seq, text)) = self.suggestion_now(cx) else {
            return false;
        };
        self.suggestion_away = seq;
        let words: String = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ");
        self.composer.update(cx, |input, cx| input.set_value(words.clone(), window, cx));
        self.caret_to_end_quietly(&words, window, cx);
        self.empty = false;
        self.draft_edited = true;
        self.draft_touch(cx);
        self.address(window, cx);
        cx.notify();
        true
    }

    /// Escape with a prediction in the field: it goes away and the field says its ordinary words. Whether it did: with none shown, Escape is what it always was.
    pub(super) fn put_away_suggestion(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((seq, _)) = self.suggestion_now(cx) else {
            return false;
        };
        self.suggestion_away = seq;
        self.address(window, cx);
        cx.notify();
        true
    }

    /// A first letter typed (or any words put in the field) while a prediction stood in it: it is put away for good, as Escape puts it.
    pub(super) fn suggestion_typed_over(&mut self, cx: &App) {
        if let Some((seq, _)) = self.terminal.read(cx).chat().and_then(|log| log.suggestion.clone()) {
            self.suggestion_away = self.suggestion_away.max(seq);
        }
    }

    /// The switch `Suggest next message` of the settings, as a Thread that is open takes it up: the field is drawn again, and what it shows of the prediction (the grey words and the
    /// quiet key) is what `suggestion_now` says now, with no restart. A prediction that was put away stays away; one that was only hidden is there again when the switch is.
    pub fn set_suggest_next(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.suggest_next == on {
            return;
        }
        self.suggest_next = on;
        cx.notify();
    }

    /// Whether the switch `Suggest next message` is on for this Thread, as the window last told it: what the tests of the window around it read. Only those tests ask: a method that nobody calls
    /// in a build without them is a fault of `clippy -D warnings`.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn suggests_next(&self) -> bool {
        self.suggest_next
    }

    /// The quiet `Tab` key at the end of the field's line while a prediction stands in it (`chat-suggestion-tab`): it says what takes the words, and is no button.
    pub(super) fn suggestion_tab(&self, cx: &App) -> Option<AnyElement> {
        self.suggestion_now(cx)?;
        let cap = key_cap(tr!("Tab"), &self.theme);
        Some(named(div().absolute().top_0().right(px(S2)).h(px(field::LINE)).flex().items_center().child(cap), || "chat-suggestion-tab".to_string()).into_any_element())
    }
}

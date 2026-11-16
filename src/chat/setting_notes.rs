//! The quiet note that says a setting of the session was changed from the window (`Model set to Claude Opus 4.1.`), and the rule that keeps a run of
//! changes of one setting as ONE line (`build142` t4 and t5, R21 of `research31d`).
//!
//! A change reaches the Thread by two doors: a command that is typed (`/model opus`) and a press in the menu of a chip (a model, how much it thinks, a
//! size of the window, a mode). Both go through `ChatLog::note_setting`, so the words are the same whichever door was used (`set_words`), and a Thread that
//! is read later says where the model changed.
//!
//! A slider moved over five stops asks the agent five times, and a Thread that said each of them would hold five lines for one decision. While the note of
//! a setting is the LAST thing in the Thread, the next change of that same setting says its words in the place of it, so five stops leave one line with the
//! last value. A message, an answer, a row of work, a red note or the note of another setting after it ends the run: the next change is a line of its own. A
//! press that comes back to the value the run began with leaves nothing to say, and the note is taken away; a command that is typed is an answer to the
//! person, and says its words even then (`/thinking off` after `/thinking on` says `Thinking set to Off.`).
//!
//! The note is written when the agent is asked and not when it answers: the engine tells its settings at once (the chip is already what was asked) and
//! says nothing when the agent takes the change, so no frame says that it took. What it does say is a refusal, in a red note (`{id} did not change to
//! {value}: why`), and that note takes the quiet one away, so the Thread never says both (`ChatLog::take_back_refused`).

use super::{ChatLog, Item};

/// What a value is of, in the window's own word, for the note of a change. The typed commands list their values with these (`chat_offer::picks`) and the
/// menus of the chips pass them with a press, so a value is said in the same word whichever door chose it.
pub const WHAT_MODEL: &str = "Model";
pub const WHAT_THINKING: &str = "Thinking";
pub const WHAT_MODE: &str = "Mode";
pub const WHAT_CONTEXT: &str = "Context";

/// The words of the note of a change: what the value is of, and the title that the menu or the list gave it.
pub fn set_words(what: &str, title: &str) -> String {
    format!("{what} set to {title}.")
}

/// The words that the Thread DRAWS for the note of a change (`Model: Claude Opus 4.1`), or none for a note that is not one: what the value is of and its title, with no `set to` and
/// no full stop, because the window draws the note as an event of the Thread (a hairline, these words, a hairline) and an event is a name and its value. Only the four words of
/// `set_words` are known (`WHAT_MODEL`, `WHAT_THINKING`, `WHAT_MODE`, `WHAT_CONTEXT`). The note itself keeps its whole words, which a Find, a copy of the Thread and a saved Thread read.
pub fn drawn(text: &str) -> Option<String> {
    let body = text.strip_suffix('.')?;
    [WHAT_MODEL, WHAT_THINKING, WHAT_MODE, WHAT_CONTEXT].into_iter().find_map(|what| {
        let title = body.strip_prefix(what)?.strip_prefix(" set to ")?;
        (!title.trim().is_empty()).then(|| format!("{what}: {title}"))
    })
}

/// What the window calls a change that it makes: what the value is of (`WHAT_MODEL` and the others) and the value's title, as the menu that chose it shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Called {
    pub what: &'static str,
    pub title: String,
}

/// What the Thread did with a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noted {
    /// Nothing was written: nothing changed, or the line already says it.
    Nothing,
    /// A line was written at the end.
    Added,
    /// The line of the run that ended the Thread says the new value now.
    Replaced,
    /// The run is back where it began and its line is taken away.
    TookAway,
}

/// The note that ends the Thread and the run of changes of one setting that it says.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    id: String,
    what: String,
    /// The value the setting had before the first change of the run, where the agent had said it: a change that comes back to it leaves nothing to say.
    began: Option<String>,
    /// The value the note says now, as the agent names it: its refusal says it too.
    value: String,
    /// The words of the note, which are how the Thread's last item is known for it.
    text: String,
}

impl ChatLog {
    /// The value that the setting `id` has, as the agent last said it.
    pub fn setting_value(&self, id: &str) -> Option<&str> {
        self.settings.iter().find(|setting| setting.id == id).map(|setting| setting.current.as_str())
    }

    /// The window changed the setting `id` to `value` (titled and said as `called`), which the agent was just told, and `before` is what the setting had when it
    /// was asked. The Thread says it: a new line at the end, or the words of the line that ends the Thread where that is the note of this same setting, or
    /// nothing where the change comes back to what the run began with (the line goes) or says the line again. A press on the row that is lit changes nothing and
    /// says nothing (`answers` is false); a command that is typed answers always (`answers` is true), as it did before the menus said their changes.
    pub fn note_setting(&mut self, id: &str, value: &str, called: &Called, before: Option<&str>, answers: bool) -> Noted {
        let words = set_words(called.what, &called.title);
        if let Some(at) = self.run_note(id, called.what) {
            let began = self.setting_run.as_ref().and_then(|run| run.began.clone());
            if !answers && began.as_deref() == Some(value) {
                self.cut_run_note(at);
                self.told += 1;
                return Noted::TookAway;
            }
            let Some(run) = self.setting_run.as_mut() else { return Noted::Nothing };
            run.value = value.to_string();
            if run.text == words {
                return Noted::Nothing;
            }
            run.text.clone_from(&words);
            self.touch(at);
            if !self.put_notes.contains(&words) {
                self.put_notes.push(words.clone());
            }
            self.items[at] = Item::Note { text: words, bad: false };
            self.told += 1;
            return Noted::Replaced;
        }
        if !answers && before == Some(value) {
            return Noted::Nothing;
        }
        self.put(Item::Note { text: words.clone(), bad: false });
        self.setting_run =
            Some(Run { id: id.to_string(), what: called.what.to_string(), began: before.map(str::to_string), value: value.to_string(), text: words });
        Noted::Added
    }

    /// Where what the agent says of the change of `id` that is about to be asked for will stand in the Thread: at the place of the note that the change takes the
    /// words of, or at the end where there is none. A refusal takes that note out and stands in its place (`take_back_refused`), so what reads the Thread for the
    /// refusal of this asking (`effort_card`) looks from here and not from the length that the Thread had.
    pub fn change_from(&self, id: &str, what: &str) -> usize {
        self.run_note(id, what).unwrap_or_else(|| self.tail())
    }

    /// The agent refused the change that the note at the end of the Thread says (`said` is the engine's red note: `{id} did not change to {value}: why`): the quiet
    /// note goes, so that the Thread does not say that the value was set and that it was not. Called as the red note is about to be added, which then takes its
    /// place. A refusal that comes when something else is already after the note finds no run that ends the Thread, and both notes stay in the order they came.
    pub(super) fn take_back_refused(&mut self, said: &str) {
        let Some(run) = self.setting_run.as_ref() else { return };
        if !said.starts_with(&format!("{} did not change to {}: ", run.id, run.value)) {
            return;
        }
        let (id, what) = (run.id.clone(), run.what.clone());
        if let Some(at) = self.run_note(&id, &what) {
            self.cut_run_note(at);
        }
    }

    /// The place of the note of the run of `id` and `what` where it is the last item of the Thread, and none where anything came after it (the run is over).
    /// The messages that wait their turn are not after it: they stay at the very end, and a new line is written before them (`tail`), so the note that stands
    /// right before them is the end of what was said.
    fn run_note(&self, id: &str, what: &str) -> Option<usize> {
        let run = self.setting_run.as_ref().filter(|run| run.id == id && run.what == what)?;
        let at = self.tail().checked_sub(1)?;
        matches!(&self.items[at], Item::Note { text, bad: false } if *text == run.text).then_some(at)
    }

    /// Takes the note of the run, which ends what was said, out of the Thread, and the run with it. What waits behind it stays.
    fn cut_run_note(&mut self, at: usize) {
        self.touch(at);
        self.items.remove(at);
        if at < self.history {
            self.history -= 1;
        }
        self.clip_voices();
        self.setting_run = None;
    }
}

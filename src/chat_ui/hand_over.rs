//! An assistant that the person names with `@` in the field of a Thread (`Offer::Assistant`). Choosing it changes nothing in the field and sends nothing: the Thread tells the window what it holds
//! (the words that were written, the text that is selected in the Thread, the files that are attached) and which assistant was chosen, and the window shows that on a card, with who gets it and
//! where it works, before anything is handed over (`Workspace::show_handover`). What the Thread tells is a copy: the card is made again from what the window knows of the assistant, and what goes
//! is what the card lists and nothing of the Thread besides it.

use super::*;

/// How the Thread asks the window which assistants a message can be handed to from here, for the word that is typed after the `@`: none where nothing gave it, which offers none.
pub type Source = std::rc::Rc<dyn Fn(&str, &App) -> Vec<chat_offer::AssistantRow>>;

/// What the Thread tells the window when an assistant is chosen: the parts of the message as they stand now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handing {
    /// The assistant that was chosen, by its id.
    pub assistant: String,
    /// What was written, without the word that named the assistant and the space after it.
    pub words: String,
    /// What is selected in the Thread, exactly as it stands there; empty where nothing is.
    pub selection: String,
    /// The paths of the files that are attached.
    pub files: Vec<String>,
    /// The word that named the assistant, where it stood in the field and what the field said as a whole then: it is taken out of the field when the hand-over is done, and only where the
    /// field still says what it said (`ChatView::hand_over_done`).
    pub typed: String,
    pub at: usize,
    pub draft: String,
}

impl ChatView {
    /// Gives the Thread the window's answer to which assistants a message can be handed to from here.
    pub fn set_assistants_source(&mut self, source: Source) {
        self.assistants_source = Some(source);
    }

    /// The rows of the assistants that go with `typed`, as the window has them.
    pub(super) fn assistant_rows(&self, typed: &str, cx: &App) -> Vec<chat_offer::AssistantRow> {
        self.assistants_source.as_ref().map(|source| source(typed, cx)).unwrap_or_default()
    }

    /// An assistant was chosen in the list, for the word at `range` of the field (in bytes). A row that cannot be chosen says why in the corner of the pane and does nothing else, where something
    /// would go with it. The field keeps its words, its caret and the keyboard; the window is told what it would hand over (`ChatEvent::HandOver`).
    pub(super) fn hand_over(&mut self, row: &chat_offer::AssistantRow, range: std::ops::Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let draft = self.composer.read(cx).value().to_string();
        let (Some(typed), Some(before)) = (draft.get(range.clone()), draft.get(..range.start)) else { return };
        // The word and one space after it go; a line that is not the word's own is as it was.
        let end = range.end + draft.get(range.end..).map_or(0, |rest| usize::from(rest.starts_with([' ', '\t'])));
        let words = format!("{before}{}", draft.get(end..).unwrap_or_default()).trim().to_string();
        let (selection, files) = (self.bar_words().unwrap_or_default(), self.attached());
        // Where something would go with the name, a row that cannot be chosen here says why. Where only the name was written nothing goes: it asks for the conversation with the assistant, which
        // is held in the assistant's own Project, so that the folder of this Thread is no reason to refuse it, and the window says what is the matter where the assistant itself cannot be opened.
        let nothing_goes = words.is_empty() && selection.is_empty() && files.is_empty();
        if let Some(why) = row.cannot.as_ref().filter(|_| !nothing_goes) {
            self.terminal.update(cx, |terminal, cx| terminal.note(why, cx));
            return;
        }
        cx.emit(ChatEvent::HandOver(Box::new(Handing {
            assistant: row.id.clone(),
            words,
            selection,
            files,
            typed: typed.to_string(),
            at: range.start,
            draft: draft.clone(),
        })));
        cx.notify();
    }

    /// The message was handed over: the word that named the assistant is taken out of the field, but only where the field still says what it said when the assistant was chosen. What the person
    /// has written since is theirs and stays.
    pub fn hand_over_done(&mut self, handing: &Handing, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.composer.read(cx).value().to_string();
        if draft != handing.draft {
            return;
        }
        let end = handing.at + handing.typed.len() + draft.get(handing.at + handing.typed.len()..).map_or(0, |rest| usize::from(rest.starts_with([' ', '\t'])));
        // The editor counts in UTF-16 units.
        let units = |upto: usize| draft.get(..upto).map_or(0, |head| head.encode_utf16().count());
        let range = units(handing.at)..units(end);
        self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), "", window, cx));
        self.draft_save_now(cx);
        cx.notify();
    }
}

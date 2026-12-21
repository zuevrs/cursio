//! An assistant that the person names with `@` in the field of a Thread (`Offer::Assistant`). Choosing it changes nothing in the field and sends nothing: the Thread tells the window what it holds
//! (the words that were written, the text that is selected in the Thread, the files that are attached) and which assistant was chosen, and the window shows that on a card, with who gets it and
//! where it works, before anything is handed over (`Workspace::show_handover`). What the Thread tells is a copy: the card is made again from what the window knows of the assistant, and what goes
//! is what the card lists and nothing of the Thread besides it.
//!
//! TWO NAMED: where the field already names another assistant in full (`@Kit`, or `@"Name with spaces"`, as a word of its own) when one is chosen from the list, the person has named two. The Thread then
//! tells the window both, in the order that their words stand (`ChatEvent::HandOverPair`), and what each of them would be handed is the words, the selection and the files WITHOUT either name:
//! neither is told of the other. A third name, a name that cannot be used here and a message that is nothing but the names hand nothing over and say why in the corner of the pane. A name that two
//! assistants have is no choice (only the list tells them apart) and a word that is the name of no assistant is only a word: with no other assistant named, everything is as it is for one.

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

/// A word of the field that names something with `@` in full.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Naming {
    /// Where the word begins, in bytes.
    pub at: usize,
    /// The word as it is written, with its `@`.
    pub word: String,
    /// The name that it says.
    pub name: String,
}

/// The words of `draft` that name something with `@` in full: `@name` that begins a word and ends at a space or the end of the field, or `@"name with spaces"` in the same place. What is inside a word
/// (`me@home`) is no such word, and a mark that goes on after a name (`@kit,`) is part of the name that it says, which no assistant has.
pub(super) fn namings(draft: &str) -> Vec<Naming> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(next) = draft.get(from..).and_then(|rest| rest.find('@')) {
        let begin = from + next;
        from = begin + 1;
        if draft.get(..begin).and_then(|before| before.chars().next_back()).is_some_and(|before| !before.is_whitespace()) {
            continue;
        }
        let rest = &draft[begin + 1..];
        let (name, taken) = match rest.strip_prefix('"') {
            Some(quoted) => match quoted.find('"') {
                Some(close) => (&quoted[..close], close + 2),
                None => continue,
            },
            None => {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                (&rest[..end], end)
            }
        };
        if name.is_empty() || rest.get(taken..).and_then(|after| after.chars().next()).is_some_and(|after| !after.is_whitespace()) {
            continue;
        }
        found.push(Naming { at: begin, word: draft[begin..begin + 1 + taken].to_string(), name: name.to_string() });
        from = begin + 1 + taken;
    }
    found
}

/// Where the word `word` that stood at `at` of `draft` goes from the field, with the one space after it that goes with it.
fn span_of(draft: &str, at: usize, word: &str) -> std::ops::Range<usize> {
    let end = at + word.len();
    at..end + draft.get(end..).map_or(0, |rest| usize::from(rest.starts_with([' ', '\t'])))
}

/// `draft` without the `gone` spans of it.
fn without(draft: &str, gone: &[std::ops::Range<usize>]) -> String {
    let mut gone = gone.to_vec();
    gone.sort_by_key(|span| span.start);
    let (mut out, mut at) = (String::new(), 0);
    for span in gone {
        if span.start < at {
            continue;
        }
        out.push_str(draft.get(at..span.start).unwrap_or_default());
        at = span.end;
    }
    out.push_str(draft.get(at..).unwrap_or_default());
    out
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
        // Another assistant that stands in the field in full makes two of them: they are told to the window together (`hand_over_pair`).
        let beside = self.named_beside(&draft, &range, row, cx);
        if !beside.is_empty() {
            self.hand_over_pair(row, &range, &draft, beside, cx);
            return;
        }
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

    /// The assistants that the field names in full besides the word at `chosen`, each with its row as the list gives it: a word that says the name of one assistant only (a name that two have is
    /// no choice: only the list tells them apart), other than the one that was chosen, and each of them once.
    fn named_beside(&self, draft: &str, chosen: &std::ops::Range<usize>, row: &chat_offer::AssistantRow, cx: &App) -> Vec<(Naming, chat_offer::AssistantRow)> {
        let mut found: Vec<(Naming, chat_offer::AssistantRow)> = Vec::new();
        for word in namings(draft).into_iter().filter(|word| word.at != chosen.start) {
            let key = crate::assistants::names::typed_key(&word.name);
            let mut same: Vec<chat_offer::AssistantRow> =
                self.assistant_rows(&word.name, cx).into_iter().filter(|listed| crate::assistants::names::key(&listed.name) == key).collect();
            if same.len() != 1 {
                continue;
            }
            let one = same.remove(0);
            if one.id != row.id && !found.iter().any(|(_, held)| held.id == one.id) {
                found.push((word, one));
            }
        }
        found
    }

    /// Two assistants are named: the one that was chosen and the one that `beside` holds. What each would be handed is the field without BOTH words, the selection and the files; the window is told
    /// in the order that the two words stand. Nothing goes where a third is named, where only the names were written, or where either cannot be used here: the corner says why.
    fn hand_over_pair(
        &mut self,
        row: &chat_offer::AssistantRow,
        range: &std::ops::Range<usize>,
        draft: &str,
        beside: Vec<(Naming, chat_offer::AssistantRow)>,
        cx: &mut Context<Self>,
    ) {
        let say = |words: &str, cx: &mut Context<Self>| self.terminal.update(cx, |terminal, cx| terminal.note(words, cx));
        // A message goes to one assistant or to two: a third name is not guessed away.
        if beside.len() > 1 {
            say(tr!("A message goes to one or two assistants: name fewer of them"), cx);
            return;
        }
        let Some((other, other_row)) = beside.into_iter().next() else { return };
        let typed = draft.get(range.clone()).unwrap_or_default().to_string();
        let words = without(draft, &[span_of(draft, range.start, &typed), span_of(draft, other.at, &other.word)]).trim().to_string();
        let (selection, files) = (self.bar_words().unwrap_or_default(), self.attached());
        if words.is_empty() && selection.is_empty() && files.is_empty() {
            say(tr!("There is nothing to hand over: write something, select some text or attach a file"), cx);
            return;
        }
        if let Some(why) = &row.cannot {
            say(why, cx);
            return;
        }
        if let Some(why) = &other_row.cannot {
            say(&format!("{}: {why}", other_row.name), cx);
            return;
        }
        let make = |assistant: &str, word: &str, at: usize| Handing {
            assistant: assistant.to_string(),
            words: words.clone(),
            selection: selection.clone(),
            files: files.clone(),
            typed: word.to_string(),
            at,
            draft: draft.to_string(),
        };
        let mut both = [make(&row.id, &typed, range.start), make(&other_row.id, &other.word, other.at)];
        both.sort_by_key(|handing| handing.at);
        cx.emit(ChatEvent::HandOverPair(Box::new(both)));
        cx.notify();
    }

    /// The message was handed over: the word that named the assistant is taken out of the field, but only where the field still says what it said when the assistant was chosen. What the person
    /// has written since is theirs and stays.
    pub fn hand_over_done(&mut self, handing: &Handing, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.composer.read(cx).value().to_string();
        if draft != handing.draft {
            return;
        }
        let range = span_of(&draft, handing.at, &handing.typed);
        self.take_out(&draft, range, window, cx);
    }

    /// `hand_over_done` for an assistant that was named in the same field as another (`other`; `ChatEvent::HandOverPair`): the other's word may have left the field already, so the field is also taken
    /// as it was where it says what it said without that word. Each of the two is taken out of the field when its own message is on the line of its Thread, and not before.
    pub fn hand_over_done_beside(&mut self, handing: &Handing, other: &Handing, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.composer.read(cx).value().to_string();
        let mine = span_of(&handing.draft, handing.at, &handing.typed);
        let range = if now == handing.draft {
            mine
        } else {
            let theirs = span_of(&other.draft, other.at, &other.typed);
            if now != without(&handing.draft, std::slice::from_ref(&theirs)) {
                return;
            }
            // Where the other's word stood before this one's, this one stands that much nearer the start now.
            let shift = if theirs.start < mine.start { theirs.len() } else { 0 };
            mine.start - shift..mine.end - shift
        };
        self.take_out(&now, range, window, cx);
    }

    /// The `range` of `draft` (in bytes), which is what the field says, is taken out of the field.
    fn take_out(&mut self, draft: &str, range: std::ops::Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        // The editor counts in UTF-16 units.
        let units = |upto: usize| draft.get(..upto).map_or(0, |head| head.encode_utf16().count());
        let range = units(range.start)..units(range.end);
        self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), "", window, cx));
        self.draft_save_now(cx);
        cx.notify();
    }
}

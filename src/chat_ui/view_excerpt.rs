//! Words that were selected in a Terminal, as the chip of a message (`context::Kind::Excerpt`, `crate::excerpt`): ONE chip for each quote, which is the selected words in a private file and nothing
//! else. Where they came from (the command, which of its lines, the pane, the project) is a record kept apart from the file, on this computer and never sent.
//!
//! The chips are as many as were quoted, in the order they were put in among the files of the message (the agent is given them in that order, with the files that came before and after). A quote
//! of one run of a command is its own chip even where another run says the same words: the file is named by the run (`excerpt::Capture::stem`). The chip's x takes it off, Backspace or Delete does
//! where the keyboard is on it, and Undo puts it back (`detach`, `put_back_chip`), as for every chip.
//!
//! When it is rested on, the chip says where the words were taken from and their first lines. A press on it (or Return where the keyboard is on it), in the field and in a message that was sent,
//! asks the window to show the lines in the Terminal they came from (`ChatEvent::ExcerptSource`, `Workspace::open_excerpt_source`); the window shows them only where that pane still has the same
//! command and the same lines, and otherwise says why not, here, and the chip says so until a press finds them again (`excerpt::mark_lost`, `excerpt::clear_lost`) or the same lines are selected and
//! quoted again with a run to go back to, which clears the mark of that quote and of no other (`excerpt::keep_record`). The words are the quote's however the pane changes. Where nothing is kept of where
//! they came from (the record is gone) the chip says that its source is unavailable, and not that they were taken from no command (`Way`).
//!
//! What is decided here (what the chip is called and says) is a plain function with a test; the drawing is `ChatView::excerpt_chip`.

use super::context::{Kind, Pill, Snapshot};
use super::view_passages::{Beside, Kept};
use super::*;
use crate::cmdblocks::Part;
use crate::excerpt::{self, Capture, Record, Run};
use std::rc::Rc;

/// How many lines of the words the chip shows when it is rested on, and how many letters of each: the words themselves are the file, and can be as long as a quote may be.
const PREVIEW_LINES: usize = 6;
const PREVIEW_WIDTH: usize = 80;

/// What a chip says of its words, from their file and its record, for the field and for a message that was sent.
pub(super) struct Words {
    /// What the chip is called: the command, or the first words.
    pub(super) label: String,
    /// What it says when it is rested on.
    pub(super) tip: String,
}

/// Where a press on a chip can go, by what its record says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// The record has a command and its lines, so a press can go back to them.
    Goes,
    /// The record says that the words were not taken from one command that the shell marked, so there is nowhere to go back to.
    NoCommand,
    /// Nothing is kept of where the words came from (the record is gone or cannot be read): whether they were taken from one command is not known, and is not said.
    Unknown,
}

impl Way {
    fn of(record: Option<&Record>) -> Way {
        match record {
            Some(record) if record.run.is_some() => Way::Goes,
            Some(_) => Way::NoCommand,
            None => Way::Unknown,
        }
    }
}

/// What of a quote does not change while the chip is shown, read once from its file and its record, and made again where its record is written again.
struct Known {
    label: String,
    /// Where the words were taken from and their first lines: what the chip says before the line that tells what a press does.
    head: String,
    /// Where a press goes, by the record.
    way: Way,
    /// The record that all of this was made from: a quote that is taken again writes its record again (`excerpt::keep_record`), and the chip says what the record says now.
    record: Option<Record>,
}

thread_local! {
    /// What the chip of a quote says of itself, by its file, so that a frame never reads a file twice.
    static KNOWN: std::cell::RefCell<std::collections::HashMap<String, Rc<Known>>> = Default::default();
}

/// Whether the file at `path` is the chip of a quote of a Terminal.
pub(super) fn is_excerpt(path: &str) -> bool {
    context::kind_of_file(path, &context_dir()) == Some(Kind::Excerpt)
}

/// The words cut to a line of the chip's tip.
fn cut(line: &str) -> String {
    let head = crate::graphemes::head(line, PREVIEW_WIDTH);
    if head.len() < line.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// The first lines of the words, each cut, and how many more there are.
fn preview(words: &str) -> String {
    let lines: Vec<&str> = words.split('\n').collect();
    let mut shown: Vec<String> = lines.iter().take(PREVIEW_LINES).map(|line| cut(line)).collect();
    if lines.len() > PREVIEW_LINES {
        shown.push(tr_n!(lines.len() - PREVIEW_LINES, "\u{2026} {n} more line", "\u{2026} {n} more lines"));
    }
    shown.join("\n")
}

/// Which lines of which part of the command the words are, and how it ended where the shell said.
fn place_words(run: &Run) -> String {
    let place = match (run.part, run.lines) {
        (Part::Command, _) => tr!("The command as it was typed").to_string(),
        (Part::Output, 1) => tr_f!("Line {first} of its output", first = run.first),
        (Part::Output, _) => tr_f!("Lines {first}\u{2013}{last} of its output", first = run.first, last = run.last()),
    };
    match run.exit {
        Some(code) => format!("{place} \u{b7} {}", tr_f!("exit code {code}", code = code)),
        None => place,
    }
}

/// What the chip says before the line about a press: where the words were taken from, and their first lines.
fn head_of(record: Option<&Record>, words: &str) -> String {
    let mut lines = Vec::new();
    match record.and_then(|record| record.run.as_ref()) {
        Some(run) => {
            lines.push(match &run.command {
                Some(command) => tr_f!("From the Terminal: {command}", command = cut(command)),
                None => tr!("From a command in a Terminal").to_string(),
            });
            lines.push(place_words(run));
        }
        None => lines.push(tr!("Selected in a Terminal").to_string()),
    }
    lines.push(String::new());
    lines.push(preview(words));
    lines.join("\n")
}

/// What a press on the chip does, said where it is rested on: shows the lines in the Terminal, and which key comes back.
fn way_words() -> String {
    match crate::keymap::live::hint("go-back") {
        Some(chord) => tr_f!("Press to show it in the Terminal \u{b7} {chord} comes back", chord = chord),
        None => tr!("Press to show it in the Terminal").to_string(),
    }
}

/// The last line of the chip's tip, which is the one thing about it that changes: where a press goes, or why it does not.
fn last_line(path: &str, way: Way) -> String {
    if excerpt::is_lost(path) {
        return tr!(excerpt::NOT_IN_THE_TERMINAL).to_string();
    }
    match way {
        Way::Goes => way_words(),
        Way::NoCommand => tr!(excerpt::NOT_ONE_COMMAND).to_string(),
        Way::Unknown => tr!(excerpt::SOURCE_UNAVAILABLE).to_string(),
    }
}

/// What the chip of the quote in the file `path` is called and says, read once. None where the file is gone or holds no words (the chip is then a file as any other).
pub(super) fn sent_words(path: &str) -> Option<Words> {
    // The record is read once (`excerpt::record_of`), so asking for it is no read of a file; what was made of an older one is made again.
    let record = excerpt::record_of(path);
    let known = match KNOWN.with(|known| known.borrow().get(path).filter(|known| known.record == record).cloned()) {
        Some(known) => known,
        None => {
            let words = excerpt::words_of_file(path)?;
            let made = Rc::new(Known {
                label: excerpt::label_of(record.as_ref(), &words),
                head: head_of(record.as_ref(), &words),
                way: Way::of(record.as_ref()),
                record,
            });
            KNOWN.with(|known| {
                let mut known = known.borrow_mut();
                if known.len() >= 256 {
                    known.clear();
                }
                known.insert(path.to_string(), made.clone());
            });
            made
        }
    };
    Some(Words { label: known.label.clone(), tip: format!("{}\n\n{}", known.head, last_line(path, known.way)) })
}

/// The small print under the name of the chip: the kind, or that the lines are not in the Terminal any more.
pub(super) fn under(path: &str, pill: &Pill) -> String {
    if excerpt::is_lost(path) { tr!("No longer in the Terminal").to_string() } else { kind_under(pill) }
}

impl ChatView {
    /// Whether words of a Terminal can be a chip here: the box that edits an earlier message has the words of one message and no chips of its own, and a Thread on another computer cannot read a
    /// file of this one.
    pub fn takes_excerpt(&self) -> bool {
        self.local && self.editing.is_none()
    }

    /// Words that were selected in a Terminal go along with the message as ONE chip, `Excerpt`, whose file is those words and no others; the record of where they came from is kept apart from it. A second
    /// quote is a second chip, after the files that are there; the same quote twice is one. Nothing is said to the agent: it is told when the message is sent. False where it cannot be a chip (see
    /// `takes_excerpt`), or where the file could not be kept or the message has all the files it takes (a line says so).
    pub fn add_excerpt(&mut self, capture: &Capture, cx: &mut Context<Self>) -> bool {
        if !self.takes_excerpt() {
            return false;
        }
        let record = Some(&capture.record);
        let beside = Beside { stem: capture.stem(), tip: head_of(record, &capture.text), record: Kept::Excerpt(capture.record.clone()) };
        let snapshot = Snapshot { kind: Kind::Excerpt, label: capture.label(), text: capture.file_text() };
        let kept = self.keep_context_as(snapshot, Some(beside), cx);
        cx.notify();
        kept
    }

    /// A press on the chip of a quote, in the field or in a message that was sent: the window is asked to show the lines in the Terminal that they were taken from.
    pub fn jump_to_excerpt(&mut self, path: &str, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::ExcerptSource(path.to_string()));
    }

    /// The chip of the quote at `at` among the files, in the field: what it is called, and under it that it is a quote or that its lines are gone. A press on it, or Return where the keyboard has it,
    /// shows the lines in the Terminal; Backspace or Delete where the keyboard has it takes it off, and so does the x (`remove`).
    pub(super) fn excerpt_chip(
        &self,
        at: usize,
        squeeze: Option<f32>,
        remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        view: &WeakEntity<ChatView>,
        cx: &App,
    ) -> AnyElement {
        let theme = self.theme;
        let file = &self.files[at];
        // A draft that came back from the disk has its chips as files and no more: what they say is read from them, as the chip of a message that was sent does.
        let pill = match sent_words(&file.path) {
            Some(words) => Pill { kind: Kind::Excerpt, label: words.label, tip: Some(words.tip) },
            None => file.pill.clone().unwrap_or(Pill { kind: Kind::Excerpt, label: Kind::Excerpt.title().to_string(), tip: None }),
        };
        let name = format!("chat-excerpt-{at}");
        let stop = self.stop_handle(&name, cx);
        let card = context_card(&pill, &file.path, Some(file.size), file.lines, ("chat-excerpt", at), theme).on_remove(remove).when_some(squeeze, |card, width| card.w(px(width)));
        let (on_press, on_key, path) = (view.clone(), view.clone(), file.path.clone());
        let chip = div()
            .id(("chat-excerpt-chip", at))
            .flex_none()
            .cursor_pointer()
            .on_click(move |_: &ClickEvent, _, cx| {
                on_press.update(cx, |this, cx| this.jump_to_excerpt(&path, cx)).ok();
            })
            .on_key_down(move |event: &gpui_kit::KeyDownEvent, window, cx| {
                // Backspace or Delete on the chip that has the keyboard takes it off, and the keyboard goes back to the field of the message.
                if matches!(event.keystroke.key.as_str(), "backspace" | "delete") && !event.keystroke.modifiers.modified() {
                    cx.stop_propagation();
                    on_key
                        .update(cx, |this, cx| {
                            this.detach(at, cx);
                            window.focus(&this.focus, cx);
                        })
                        .ok();
                }
            })
            .child(card);
        let chip = crate::controls::key_stop(chip, &stop, name.clone(), &theme);
        named(chip, move || name.clone()).into_any_element()
    }
}

/// The chip of a quote that was sent, in the message that carries it (`rows.rs`): pressed, or taken by Tab and pressed by Return, it shows the lines in the Terminal that they were taken from. Any other
/// chip is returned as it was.
pub(super) fn sent_door(chip: gpui_kit::Stateful<Div>, path: &str, id: usize, view: &WeakEntity<ChatView>, cx: &App, theme: Theme) -> gpui_kit::Stateful<Div> {
    if !is_excerpt(path) {
        return chip;
    }
    let name = format!("user-excerpt-{id}");
    let (on, path) = (view.clone(), path.to_string());
    let chip = chip.cursor_pointer().on_click(move |_: &ClickEvent, _, cx| {
        on.update(cx, |this, cx| this.jump_to_excerpt(&path, cx)).ok();
    });
    match view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).ok() {
        Some(stop) => crate::controls::key_stop(chip, &stop, name, &theme),
        None => chip,
    }
}

#[cfg(test)]
mod tests;

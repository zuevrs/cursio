//! The conversation with an agent that speaks ACP, shown as one: what the user
//! said and what the agent said, set as messages; what it did as cards that
//! open to show what came of it; what it asks as buttons. Not a screen of
//! text that a terminal draws, though that screen is there in the pane all
//! the same, and is one click away (the pane's header has both).
//!
//! What is shown is `chat::ChatLog`, which the terminal of the pane builds
//! from what `cursio acp` says of its conversation. What the user does here
//! (a message, an answer, a stop) is said back to it, and it does it as it
//! does what is typed.
//!
//! The pieces are the library's: the list of messages (`MessageScroller`,
//! which keeps to the end of it while that is where the reader is, and has a
//! scrollbar and a way back to the end), the message and its bubble, the
//! Markdown (`TextView`), the buttons, the field to write in (`Textarea`).

use crate::acp::{Detail, Step, StepStatus};
use crate::actions::{OfferAccept, OfferClose, OfferDown, OfferUp};
use crate::assets;
use crate::chat::{self, Ask, AskKind, How, Item, Tool, ToolState};
use crate::chat_offer::{self, Kind as OfferKind, Offer};
use crate::chat_states::{self, States, Way};
use crate::probe::{forget_named, named};
use crate::terminal::Terminal;
use crate::theme::{Appearance, Theme, mix};
use crate::widgets::{self, round_button};
use crate::workspace::glyph;
use gpui_kit::component::attachment::{Attachment, AttachmentContent, AttachmentDescription, AttachmentMedia, AttachmentTitle};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::input::{Escape, InputEvent, MoveDown, MoveUp, Paste, Position, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::shimmer::ShimmerText;
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, AppContext as _, ClickEvent, ClipboardEntry, ClipboardItem, Context, Div, Entity, EntityInputHandler as _, EventEmitter, ExternalPaths, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, PathPromptOptions, Render, SharedString, StatefulInteractiveElement, Styled,
    StyleRefinement, Subscription, WeakEntity, Window, div, px, relative, rems,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

// The scale that the conversation is set on. Every room between rows, every padding and every gap is one of these five steps, so
// that the rhythm is the same wherever it is looked at: a tight list (S1), the gap inside a row (S2), the gap between the rows of a
// turn (S3), the margin of the column (S4) and the gap between turns (S5). Sizes and radii are chosen once, here, for the same reason.
const S1: f32 = 4.0;
const S2: f32 = 8.0;
const S3: f32 = 12.0;
const S4: f32 = 16.0;
const S5: f32 = 24.0;
/// The widest the column of the conversation is: a line of 14 px text is at its best at about seventy characters, and a pane that is
/// wider than this keeps the column in its middle instead of stretching the lines. A pane that is narrower has all of it.
const COLUMN: f32 = 760.0;
/// How big what is said is, and how far apart its lines are (a multiple of its size).
const PROSE: f32 = 14.0;
const PROSE_LINE: f32 = 1.5;
/// How big code and what a tool printed are: in the mono font, a little under the prose.
const CODE: f32 = 12.5;
/// How big the title of a row of what the agent did is, and the small print under and beside the rows.
const ROW: f32 = 13.0;
const META: f32 = 12.0;
/// The radius of every card (a tool's lines, a plan, a question, a bubble, the field), and the height of the pill, which is the one
/// shape of what is small (a chip, a status, a count).
const CARD: f32 = 10.0;
const PILL: f32 = 24.0;
/// How many lines of a change are shown before the way to all of them.
const CUT_DIFF: usize = 12;
/// The fewest finished tools in a row that are folded into one line.
const FOLD_FROM: usize = 3;
/// The most lines of what a step printed that are shown.
const MOST_DETAIL: usize = 48;
/// The most files that go along with one message.
const MOST_FILES: usize = 8;
/// The most commands or files that are offered while a message is written, and how many of them are in sight.
const OFFERS_MOST: usize = 40;
const OFFERS_SHOWN: usize = 7;
/// How tall a row of the offers is.
const OFFER_ROW: f32 = 30.0;

/// What is offered while a message is written: the word that is completed, and what goes in its place.
struct Offering {
    word: chat_offer::Word,
    rows: Vec<Offer>,
    /// The row that is chosen.
    at: usize,
}

/// A file that goes along with the message that is being written.
struct Attached {
    path: String,
    size: u64,
}

/// How many of the messages that were sent the arrow up can bring back.
const MOST_RECALLED: usize = 40;

/// The messages that were sent in this chat, oldest first, and which of them the field holds because the arrows brought it
/// back. It lives as long as the conversation is shown, and is kept apart from what the agent was told: a message that was
/// taken back out of the queue was sent all the same, and comes back to be written again.
#[derive(Default)]
struct Recall {
    said: Vec<String>,
    at: Option<usize>,
}

impl Recall {
    /// A message was sent: it is the one that comes back first. What is the same as the one before is not kept twice.
    fn push(&mut self, text: &str) {
        self.at = None;
        let text = text.trim();
        if text.is_empty() || self.said.last().is_some_and(|last| last == text) {
            return;
        }
        self.said.push(text.to_string());
        if self.said.len() > MOST_RECALLED {
            self.said.remove(0);
        }
    }

    /// Which message the field holds, when it holds what was brought back and nothing was done to it since.
    fn shown(&self, field: &str) -> Option<usize> {
        self.at.filter(|&at| self.said.get(at).is_some_and(|said| said == field))
    }

    /// The arrow up: what the field holds from now, when the key is the history's and not the editor's. That is when the field is
    /// empty (the last message comes back), or holds what was brought back, with the caret on its first line (the one before
    /// it, and at the oldest it stays). In the middle of a message of several lines the key moves the caret, as it always did.
    fn older(&mut self, field: &str, cursor: usize) -> Option<String> {
        let Some(at) = self.shown(field) else {
            self.at = None;
            if !field.trim().is_empty() || self.said.is_empty() {
                return None;
            }
            self.at = Some(self.said.len() - 1);
            return self.said.last().cloned();
        };
        if field.get(..cursor).is_some_and(|before| before.contains('\n')) {
            return None;
        }
        self.at = Some(at.saturating_sub(1));
        self.said.get(at.saturating_sub(1)).cloned()
    }

    /// The arrow down: forward again, from what was brought back, with the caret on its last line; past the last the
    /// field is empty, as it was before the arrow up.
    fn newer(&mut self, field: &str, cursor: usize) -> Option<String> {
        let Some(at) = self.shown(field) else {
            self.at = None;
            return None;
        };
        if field.get(cursor..).is_some_and(|after| after.contains('\n')) {
            return None;
        }
        if at + 1 < self.said.len() {
            self.at = Some(at + 1);
            self.said.get(at + 1).cloned()
        } else {
            self.at = None;
            Some(String::new())
        }
    }

    /// Escape: what was brought back stays in the field as it is, and is the field's own now. Whether there was something
    /// brought back to leave (when there was not, Escape is not the history's).
    fn leave(&mut self, field: &str) -> bool {
        let brought = self.shown(field).is_some();
        self.at = None;
        brought
    }
}

/// Where the end of a text is, as the field counts: its last line, and the characters on it.
fn end_of(text: &str) -> Position {
    let last = text.rsplit('\n').next().unwrap_or_default();
    Position::new(text.matches('\n').count() as u32, last.chars().count() as u32)
}

/// What goes on the end of a draft for `text` to be added to it: the text, with what is needed before it for it to stand
/// apart from what is written, as a paragraph does: a blank line, of which as much as the draft ends with already is
/// not made again. A draft with nothing in it takes the text as it is.
fn added(draft: &str, text: &str) -> String {
    let breaks = if draft.trim().is_empty() { 0 } else { 2usize.saturating_sub(draft.len() - draft.trim_end_matches('\n').len()) };
    format!("{}{text}", "\n".repeat(breaks))
}

/// A picture that was copied: its bytes, and the extension of a file that holds it.
#[derive(Debug, PartialEq)]
struct Picture {
    bytes: Vec<u8>,
    extension: &'static str,
}

/// The picture on the clipboard, when what was copied is one (a screenshot is). Words on the clipboard make it a paste of
/// words, whatever else is with them: what a page copies has both, and the person meant the words.
fn picture_on(item: &ClipboardItem) -> Option<Picture> {
    if item.text().is_some() {
        return None;
    }
    item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::Image(image) if !image.bytes.is_empty() => Some(Picture { bytes: image.bytes.clone(), extension: image.format.extension() }),
        _ => None,
    })
}

/// Where the pictures that were pasted are kept: among the temporary files of the user, which the system clears in time.
fn pasted_dir() -> PathBuf {
    std::env::temp_dir().join("cursio-pasted")
}

/// A pasted picture as a file in `dir`, which is what goes along with a message (and what a dropped picture already is).
/// It is named by what it is made of, so that the same picture pasted twice is the one file, and is private to the user:
/// a screenshot is not for others to read. A file of that name that is not whole (a write that was cut short) is written again.
fn keep_picture(picture: &Picture, dir: &Path) -> std::io::Result<PathBuf> {
    use std::io::Write as _;
    use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
    let mut hasher = DefaultHasher::new();
    picture.bytes.hash(&mut hasher);
    let path = dir.join(format!("pasted-{:012x}.{}", hasher.finish() & 0xffff_ffff_ffff, picture.extension));
    if std::fs::metadata(&path).is_ok_and(|meta| meta.len() == picture.bytes.len() as u64) {
        return Ok(path);
    }
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&path)?.write_all(&picture.bytes)?;
    Ok(path)
}

/// What the conversation asks of the window.
pub enum ChatEvent {
    /// The keyboard came to the field.
    Focused,
    /// The session that could not be shown is wanted in the agent's own screen (see `chat_states`).
    OpenTerminal,
    /// A conversation that is new is wanted in the place of one that could not go back to its session.
    NewChat,
}

impl EventEmitter<ChatEvent> for ChatView {}

pub struct ChatView {
    terminal: Entity<Terminal>,
    theme: Theme,
    /// The font that code and what a step printed are set in.
    mono: SharedString,
    composer: Entity<TextareaState>,
    /// Where the keyboard is when it is in the field to write in.
    pub focus: FocusHandle,
    list: Entity<MessageScrollerState>,
    /// What each row was like when it was last measured: a row that is
    /// different is measured again.
    sigs: Vec<u64>,
    /// How many of the last rows were messages that wait their turn, when it was last looked at: only those can be taken back.
    waiting: usize,
    /// How each item is set among the others, when it was last looked at (see `slots`).
    slots: Vec<Slot>,
    /// How long the tools took that were seen at work, by their place among the items.
    took: HashMap<usize, Took>,
    /// How many messages the agent wrote while the reader was away from the end of the conversation.
    unread: usize,
    /// How much of the conversation was told when it was last looked at.
    told: u64,
    /// The steps whose details are shown against what is usual for them, and the thoughts that are open.
    flipped: HashSet<String>,
    /// Whether there is nothing written yet.
    empty: bool,
    /// What the field says when nothing is written: whom it speaks to, or what it is wanted for.
    says: String,
    /// Which of the offers of a question in which any may be chosen are chosen, by the question.
    picks: HashMap<u64, Vec<usize>>,
    /// The question that the keyboard was last turned to the field for.
    turned: Option<u64>,
    /// The files that go along with the message that is being written.
    files: Vec<Attached>,
    /// The messages that were sent here, for the arrow up to bring back.
    recall: Recall,
    /// Whether the agent is on this computer, where the files are: a file is sent as where it is.
    local: bool,
    /// What is offered for the word that is being written, if there is a word to complete.
    offering: Option<Offering>,
    /// What is shown while the conversation goes back to a session, and when it cannot (see `chat_states`).
    states: Entity<States>,
    /// The files of the project of the agent, by their paths from where it works: asked for at the first `@`.
    index: Option<Arc<Vec<String>>>,
    /// Where the files in `index` are, and where they are being looked for.
    indexed_for: Option<PathBuf>,
    indexing_for: Option<PathBuf>,
    _subscriptions: Vec<Subscription>,
}

impl ChatView {
    pub fn new(terminal: Entity<Terminal>, theme: Theme, mono: SharedString, local: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 8)
                .submit_on_enter(true)
                .placeholder("Message\u{2026}")
        });
        let focus = gpui_kit::Focusable::focus_handle(&composer, cx);
        let count = terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let list = cx.new(|cx| MessageScrollerState::new(count, cx));
        let slots = terminal.read(cx).chat().map(|log| slots(&log.items)).unwrap_or_default();
        let sigs = terminal.read(cx).chat().map(|log| signatures(log, &slots)).unwrap_or_default();
        let mut took = HashMap::new();
        if let Some(log) = terminal.read(cx).chat() {
            note_times(&mut took, &log.items);
        }
        let waiting = terminal.read(cx).chat().map_or(0, waiting_at_end);
        let told = terminal.read(cx).chat().map_or(0, |log| log.told);
        let states = cx.new(|cx| States::new(terminal.clone(), look_of(theme), mono.clone(), local, cx));
        let subscriptions = vec![
            cx.subscribe(&states, |_, _, way: &Way, cx| {
                cx.emit(match way {
                    Way::Terminal => ChatEvent::OpenTerminal,
                    Way::NewChat => ChatEvent::NewChat,
                })
            }),
            cx.subscribe_in(&composer, window, |this, _, event: &InputEvent, window, cx| match event {
                // Return sends; Shift and Return begin another line.
                InputEvent::PressEnter { shift: false, .. } => this.send(window, cx),
                InputEvent::Change => {
                    let empty = this.composer.read(cx).value().trim().is_empty();
                    if empty != this.empty {
                        this.empty = empty;
                        cx.notify();
                    }
                    this.offer(cx);
                }
                InputEvent::Focus => cx.emit(ChatEvent::Focused),
                _ => {}
            }),
            // What the program tells, and what the pane does, change what is shown.
            cx.observe_in(&terminal, window, |this, _, window, cx| {
                this.sync(cx);
                this.address(window, cx);
                cx.notify();
            }),
        ];
        // The seconds that it has been at work are counted on the screen.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this.update(cx, |this, cx| {
                    if this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some()) {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut view = ChatView {
            terminal,
            theme,
            mono,
            composer,
            focus,
            list,
            sigs,
            waiting,
            slots,
            took,
            unread: 0,
            told,
            flipped: HashSet::new(),
            empty: true,
            says: String::new(),
            picks: HashMap::new(),
            turned: None,
            files: Vec::new(),
            recall: Recall::default(),
            local,
            offering: None,
            states,
            index: None,
            indexed_for: None,
            indexing_for: None,
            _subscriptions: subscriptions,
        };
        view.address(window, cx);
        view
    }

    /// What the empty field says: whom it is that is written to, or, when a question waits that can be answered
    /// in words, that it is for that. A question that can only be answered in words has the keyboard.
    fn address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (who, free, words_only, has_commands) = match self.terminal.read(cx).chat() {
            Some(log) => {
                let asked = log.asked().filter(|ask| ask.shape.free.is_some());
                (
                    log.who.clone(),
                    asked.and_then(|ask| ask.shape.free.clone()),
                    asked.filter(|ask| ask.offers.is_empty()).map(|ask| ask.id),
                    !log.commands.is_empty(),
                )
            }
            None => Default::default(),
        };
        // What can be asked for while writing is said where it is written, as long as the field is empty.
        let hints = match (has_commands, self.local) {
            (true, true) => "  \u{b7}  / for commands, @ for files",
            (true, false) => "  \u{b7}  / for commands",
            (false, true) => "  \u{b7}  @ for files",
            (false, false) => "",
        };
        let placeholder = match (free, who.is_empty()) {
            (Some(words), _) => words,
            (None, true) => "Message\u{2026}".to_string(),
            (None, false) => format!("Message {who}\u{2026}{hints}"),
        };
        if placeholder != self.says {
            self.composer.update(cx, |input, cx| input.set_placeholder(placeholder.clone(), window, cx));
            self.says = placeholder;
        }
        if let Some(ask) = words_only
            && self.turned != Some(ask)
        {
            self.turned = Some(ask);
            window.focus(&self.focus, cx);
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.states.update(cx, |states, cx| states.set_look(look_of(theme), cx));
        cx.notify();
    }

    /// What the conversation is in, as far as going back to a session goes, in a line (for the scripts).
    pub fn state_line(&self, cx: &App) -> String {
        self.states.read(cx).line(cx)
    }

    /// Types, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        let text = text.to_string();
        self.composer.update(cx, |input, cx| input.replace(text, window, cx));
        cx.notify();
    }

    /// Puts text at the end of what is written, for the person to add to and send from here: a blank line stands
    /// between them when something is written (see `added`), what was written stays, and the caret is after the new
    /// text. Nothing is sent, and what is put there is not an answer to what the agent asked.
    pub fn add_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        let draft = self.composer.read(cx).value().to_string();
        let more = added(&draft, text);
        self.composer.update(cx, |input, cx| {
            // At the end, not where the caret is: a draft that is written is added to, not broken into.
            input.set_cursor_position(end_of(&draft), window, cx);
            input.insert(more, window, cx);
        });
        cx.notify();
    }

    /// What is written, for a test to read.
    pub fn draft(&self, cx: &App) -> String {
        self.composer.read(cx).value().to_string()
    }

    /// What the list is told when the conversation changes: rows that came, and rows that are not as they
    /// were.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else {
            return;
        };
        if log.told == self.told {
            return;
        }
        let told = log.told;
        let slots = slots(&log.items);
        let sigs = signatures(log, &slots);
        let waiting = std::mem::replace(&mut self.waiting, waiting_at_end(log));
        let before = std::mem::replace(&mut self.sigs, sigs.clone());
        note_times(&mut self.took, &log.items);
        // What the agent wrote since the last look counts, for a reader who is away from the end of the conversation.
        let said = log.items.get(before.len()..).map_or(0, |new| new.iter().filter(|item| matches!(item, Item::Said(_))).count());
        self.told = told;
        self.slots = slots;
        if said > 0 && self.list.read(cx).is_scrolled_up() {
            self.unread += said;
        }
        if sigs.len() < before.len() {
            // What waited was taken back: only the rows from the first that is not as it was are told as new, and what was
            // opened stays open. Any other loss of rows is that it began again.
            let kept = before.iter().zip(&sigs).take_while(|(then, now)| then == now).count();
            if before.len() - kept <= waiting {
                self.list.update(cx, |list, cx| list.splice(kept..before.len(), sigs.len() - kept, cx));
                return;
            }
            // It began again: all of it is to be told as new, and what was opened is shut.
            self.flipped.clear();
            self.list.update(cx, |list, cx| list.reset(sigs.len(), cx));
            return;
        }
        let changed: Vec<usize> = (0..before.len()).filter(|&at| before[at] != sigs[at]).collect();
        if sigs.len() > before.len() {
            let added = sigs.len() - before.len();
            self.list.update(cx, |list, cx| {
                list.append(added, cx);
            });
        }
        for at in changed {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(at..at + 1, cx);
            });
        }
    }

    /// Sends what is written: to the agent, or, when a question waits that can be answered in words, as the answer.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().trim().to_string();
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over) {
            return;
        }
        let asked = self.terminal.read(cx).chat().and_then(|log| log.asked().filter(|ask| ask.shape.free.is_some()).cloned());
        // Files alone can be sent; an answer is words.
        if text.is_empty() && (asked.is_some() || self.files.is_empty()) {
            return;
        }
        match asked {
            Some(ask) if ask.shape.multi => self.submit_pick(ask.id, Some(text), cx),
            Some(ask) => self.terminal.read(cx).send_chat(&chat::Input::Reply { ask: ask.id, text }),
            None => {
                let files = std::mem::take(&mut self.files).into_iter().map(|file| file.path).collect();
                self.recall.push(&text);
                self.terminal.read(cx).send_chat(&chat::Input::Say { text, files });
            }
        }
        self.recall.at = None;
        self.composer.update(cx, |input, cx| input.set_value("", window, cx));
        // What was said is at the end of it.
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        self.empty = true;
        cx.notify();
    }

    /// The arrow up or down: it brings back what was sent, or goes forward again from there (see `Recall`). Whether the key
    /// was the history's; when it was not, it is the editor's, and moves the caret.
    fn recall_step(&mut self, older: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (field, cursor) = {
            let composer = self.composer.read(cx);
            (composer.value().to_string(), composer.cursor())
        };
        let next = if older { self.recall.older(&field, cursor) } else { self.recall.newer(&field, cursor) };
        let Some(text) = next else { return false };
        if text != field {
            self.composer.update(cx, |input, cx| {
                input.set_value(text.clone(), window, cx);
                input.set_cursor_position(end_of(&text), window, cx);
            });
            // What is held is not what the offers were for.
            self.empty = text.trim().is_empty();
            self.offering = None;
            cx.notify();
        }
        true
    }

    /// Escape, while what was brought back is in the field: it stays there as it is. Whether the key was the history's;
    /// when it was not, it is Escape as ever (which stops the agent when the field is empty).
    fn recall_leave(&mut self, cx: &mut Context<Self>) -> bool {
        let field = self.composer.read(cx).value().to_string();
        self.recall.leave(&field)
    }

    /// What the agent was told in the last turn, which did not end well, is told again, as if it was written and sent once more.
    fn retry(&mut self, cx: &mut Context<Self>) {
        let Some(retry) = self.terminal.read(cx).chat().and_then(|log| log.retry()) else { return };
        self.terminal.read(cx).send_chat(&chat::Input::Say { text: retry.text, files: retry.files });
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
    }

    /// A message that waits for its turn is taken back out of the queue: it is not told to the agent. `at` is its place among
    /// those that wait; the words go with it, for the one that was meant to be taken if the queue has moved since.
    fn unqueue(&mut self, at: usize, text: String, cx: &mut Context<Self>) {
        self.terminal.read(cx).send_chat(&chat::Input::Unqueue { at, text });
    }

    /// ⌘V with a picture on the clipboard (a screenshot) and no words: the picture goes along with the next message, as a
    /// file that is written for it, as a dropped picture does. Whether the key was the picture's; with words on the
    /// clipboard it is the field's. Only where the files are the agent's too.
    fn paste_picture(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.local {
            return false;
        }
        let Some(picture) = cx.read_from_clipboard().as_ref().and_then(picture_on) else { return false };
        let Ok(path) = keep_picture(&picture, &pasted_dir()) else { return false };
        self.attach(&[path], cx);
        true
    }

    /// What is written is read again: what is offered goes with the word that the caret is at the end of. Commands
    /// are the agent's own, and are offered at a `/` that begins the message; files are those of the project, at an
    /// `@` (where the agent is on this computer).
    fn offer(&mut self, cx: &mut Context<Self>) {
        let (text, cursor) = {
            let composer = self.composer.read(cx);
            (composer.value().to_string(), composer.cursor())
        };
        // A question that waits is answered in the field, and the message is not what is written.
        let (commands, usable) = match self.terminal.read(cx).chat() {
            Some(log) if log.ready && !log.over && log.asked().is_none() => (log.commands.clone(), true),
            _ => (Vec::new(), false),
        };
        // Where the agent works is where the pane is; what the conversation says of it is for reading, and is the way
        // to it when the pane does not know.
        let root = self.terminal.read(cx).cwd.clone().or_else(|| {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            self.terminal.read(cx).chat().and_then(|log| crate::projects::expand_root(&log.cwd, home.as_deref()))
        });
        let word = if usable { chat_offer::word_at(&text, cursor) } else { None };
        let rows = match &word {
            Some(word) if word.kind == OfferKind::Command => {
                let rows = chat_offer::commands(&commands, &word.typed, OFFERS_MOST);
                // What is typed is all of the one command that goes with it: Enter is for sending it.
                if text.get(word.range.clone()).is_some_and(|typed| chat_offer::is_all_typed(&rows, typed)) {
                    Vec::new()
                } else {
                    rows
                }
            }
            Some(word) if self.local && root.is_some() => {
                let root = root.unwrap_or_default();
                self.want_index(&root, cx);
                match &self.index {
                    Some(index) if self.indexed_for.as_ref() == Some(&root) => chat_offer::files(index, &word.typed, OFFERS_MOST),
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        };
        self.offering = match word {
            Some(word) if !rows.is_empty() => Some(Offering { word, rows, at: 0 }),
            _ => None,
        };
        cx.notify();
    }

    /// The files of where the agent works are looked for, once, when the first `@` is typed.
    fn want_index(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.indexed_for.as_deref() == Some(root) || self.indexing_for.as_deref() == Some(root) {
            return;
        }
        self.indexing_for = Some(root.to_path_buf());
        let root = root.to_path_buf();
        cx.spawn(async move |this, cx| {
            let index = cx.background_executor().spawn(async move { crate::disk::index(&root) }).await;
            this.update(cx, |this, cx| {
                this.index = Some(Arc::new(index));
                this.indexed_for = this.indexing_for.take();
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// The arrows choose among the offers, and go round at the ends.
    fn offer_step(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(offering) = self.offering.as_mut() {
            let count = offering.rows.len() as isize;
            offering.at = (offering.at as isize + by).rem_euclid(count.max(1)) as usize;
            cx.notify();
        }
    }

    /// The chosen offer is put in place of the word that was being written, and a file goes along with the message.
    fn offer_accept(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Offering { word, rows, at: chosen }) = self.offering.take() else {
            return;
        };
        let Some(offer) = rows.get(at.unwrap_or(chosen)).cloned() else {
            return;
        };
        let text = self.composer.read(cx).value().to_string();
        // The editor counts in UTF-16 units.
        let units = |upto: usize| text.get(..upto).map_or(0, |head| head.encode_utf16().count());
        let range = units(word.range.start)..units(word.range.end);
        let said = offer.text();
        self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), &said, window, cx));
        window.focus(&self.focus, cx);
        if let Offer::File(path) = &offer
            && let Some(root) = self.indexed_for.clone()
        {
            self.attach(&[root.join(path)], cx);
        }
        cx.notify();
    }

    /// The offers are let go, with what is written left as it is.
    fn offer_close(&mut self, cx: &mut Context<Self>) {
        if self.offering.take().is_some() {
            cx.notify();
        }
    }

    /// What is offered, for a test to read: what the rows say, and which is chosen.
    pub fn offers(&self) -> Option<(Vec<String>, usize)> {
        self.offering.as_ref().map(|offering| (offering.rows.iter().map(Offer::title).collect(), offering.at))
    }

    /// The list of offers, above the field.
    fn offers_list(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let offering = self.offering.as_ref()?;
        let theme = self.theme;
        let top = if offering.at < OFFERS_SHOWN { 0 } else { offering.at + 1 - OFFERS_SHOWN };
        let rows = offering.rows.iter().enumerate().skip(top).take(OFFERS_SHOWN).map(|(at, offer)| {
            let chosen = at == offering.at;
            let (title, note) = (offer.title(), offer.note());
            named(
                div()
                    .id(("offer", at))
                    .h(px(OFFER_ROW))
                    .px(px(S3))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(S3))
                    .rounded(px(S2))
                    .cursor_pointer()
                    .when(chosen, |this| this.bg(theme.row_selected))
                    .hover(|style| style.bg(theme.pill_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.offer_accept(Some(at), window, cx)))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(ROW))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(matches!(offer, Offer::Command(_)), |this| this.font_family(self.mono.clone()))
                            .text_color(theme.text)
                            .child(SharedString::from(title)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(META))
                            .text_color(dim(theme))
                            .child(SharedString::from(note)),
                    ),
                move || format!("offer-{at}"),
            )
        });
        Some(
            div()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .bottom(relative(1.0))
                .mb(px(S2))
                .p(px(S1))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .rounded(px(CARD))
                .border_1()
                .border_color(theme.overlay_border)
                .bg(theme.overlay)
                .shadow_md()
                .children(rows)
                .child(
                    div()
                        .px(px(S3))
                        .pt(px(S1))
                        .pb(px(1.0))
                        .text_size(px(META))
                        .text_color(dim(theme))
                        .child("\u{2191}\u{2193} to choose  \u{b7}  Enter or Tab to take it  \u{b7}  Esc to leave it"),
                )
                .into_any_element(),
        )
    }

    /// Asks which files are to go along with the next message.
    fn pick_files(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                this.update(cx, |this, cx| this.attach(&paths, cx)).ok();
            }
        })
        .detach();
    }

    /// Files that go along with the next message: only files, each once, and not so many.
    pub fn attach(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if !self.local {
            return;
        }
        for path in paths {
            let (Some(text), Ok(meta)) = (path.to_str(), std::fs::metadata(path)) else {
                continue;
            };
            if meta.is_file() && self.files.len() < MOST_FILES && !self.files.iter().any(|file| file.path == text) {
                self.files.push(Attached { path: text.to_string(), size: meta.len() });
            }
        }
        cx.notify();
    }

    /// A file is not to go along after all.
    fn detach(&mut self, at: usize, cx: &mut Context<Self>) {
        if at < self.files.len() {
            self.files.remove(at);
            cx.notify();
        }
    }

    /// What goes along, for a test to read.
    pub fn attached(&self) -> Vec<String> {
        self.files.iter().map(|file| file.path.clone()).collect()
    }

    /// The files that go along with what is being written, as cards above the field, each with a way to take it
    /// back.
    fn files_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.files.is_empty() {
            return None;
        }
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let cards = self.files.iter().enumerate().map(|(at, file)| {
            let view = view.clone();
            let card = file_card(&file.path, Some(file.size), ("chat-file", at), theme).on_remove(move |_, _, cx| {
                view.update(cx, |this, cx| this.detach(at, cx)).ok();
            });
            named(div().flex_none().child(card), move || format!("chat-file-{at}"))
        });
        Some(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .pt(px(4.0))
                .pb(px(8.0))
                .pr(px(6.0))
                .children(cards)
                .into_any_element(),
        )
    }

    fn answer(&mut self, ask: u64, choice: Option<usize>, cx: &mut Context<Self>) {
        self.terminal.read(cx).send_chat(&chat::Input::Answer { ask, choice });
    }

    /// Which of the offers of a question are chosen, in the order they were.
    fn picks_of(&self, ask: u64) -> Vec<usize> {
        self.picks.get(&ask).cloned().unwrap_or_default()
    }

    /// An offer of a question in which any may be chosen is chosen, or is not any more.
    fn toggle_pick(&mut self, ask: u64, offer: usize, row: usize, cx: &mut Context<Self>) {
        let picks = self.picks.entry(ask).or_default();
        match picks.iter().position(|chosen| *chosen == offer) {
            Some(at) => {
                picks.remove(at);
            }
            None => picks.push(offer),
        }
        self.list.update(cx, |list, cx| {
            list.remeasure_items(row..row + 1, cx);
        });
        cx.notify();
    }

    /// What is chosen is the answer, and words of the user's own with it where there are some.
    fn submit_pick(&mut self, ask: u64, text: Option<String>, cx: &mut Context<Self>) {
        let chosen = self.picks_of(ask);
        self.terminal.read(cx).send_chat(&chat::Input::Pick { ask, chosen, text });
        self.picks.remove(&ask);
    }

    /// Changes a setting of the session: the agent is asked, and what it says is what it is.
    fn set(&mut self, id: String, value: String, cx: &mut Context<Self>) {
        self.terminal.read(cx).send_chat(&chat::Input::Set { id, value });
    }

    // ---- what can be changed

    /// What can be changed in the session (the mode, the model, how hard it thinks), as chips under the field,
    /// each of which opens a menu of its values.
    fn settings_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let log = self.terminal.read(cx).chat()?;
        if log.settings.is_empty() || !log.ready || log.over {
            return None;
        }
        let theme = self.theme;
        let view = cx.entity().downgrade();
        // A pill that is filled a little, and more when it is pointed at, so that it is plain that it is a control.
        let look = ButtonCustomVariant::new(cx).color(theme.chip).foreground(dim(theme)).hover(theme.pill_hover).active(theme.pill_active);
        let chips = log.settings.iter().enumerate().map(|(at, setting)| {
            let (id, name, current) = (setting.id.clone(), setting.name.clone(), setting.current.clone());
            let choices = setting.choices.clone();
            let view = view.clone();
            let label = chip_label(setting);
            let button = Button::new(("setting", at))
                .label(SharedString::from(label))
                .custom(look)
                .bg(theme.chip)
                .compact()
                .with_size(Size::XSmall)
                .h(px(PILL + 2.0))
                .px(px(S3))
                .rounded(px(PILL / 2.0 + 1.0))
                .text_size(px(META))
                .dropdown_caret(true)
                .tab_stop(false);
            // No tip on the chip: it would be drawn over the menu, which has the name of the setting at its head.
            let chip = button.dropdown_menu_with_anchor(Anchor::BottomLeft, {
                let (id, current) = (id.clone(), current.clone());
                move |mut menu, _, _| {
                    menu = menu.min_w(px(250.0)).max_h(px(340.0)).scrollable(true);
                    menu = menu.item(PopupMenuItem::label(SharedString::from(name.clone())));
                    for choice in &choices {
                        let (view, id, value) = (view.clone(), id.clone(), choice.value.clone());
                        let (title, note) = (choice.name.clone(), choice.note.clone());
                        let key = format!("chat-setting-{}-{}", id, crate::probe::slug(&choice.value, || "value".to_string()));
                        menu = menu.item(
                            PopupMenuItem::element(move |_, _| {
                                named(
                                    div()
                                        .w_full()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.0))
                                        .child(div().text_size(px(12.5)).truncate().child(SharedString::from(title.clone())))
                                        .when(!note.is_empty() && note != title, |this| {
                                            this.child(
                                                div().text_size(px(11.0)).opacity(0.62).truncate().child(SharedString::from(note.clone())),
                                            )
                                        }),
                                    {
                                        let key = key.clone();
                                        move || key.clone()
                                    },
                                )
                            })
                            .checked(choice.value == current)
                            .on_click(move |_, _, cx| {
                                view.update(cx, |this, cx| this.set(id.clone(), value.clone(), cx)).ok();
                            }),
                        );
                    }
                    menu
                }
            });
            named(div().flex_none().child(chip), move || format!("chat-setting-{id}"))
        });
        Some(div().flex().items_center().gap(px(S1)).children(chips).into_any_element())
    }

    /// Asks the agent to stop what it is doing, if it is doing something or waits to be answered.
    fn stop(&mut self, cx: &mut Context<Self>) {
        let busy = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
        if busy {
            self.terminal.read(cx).send_chat(&chat::Input::Cancel);
        }
    }

    /// Opens what a row has to show, or closes it.
    fn toggle(&mut self, key: &str, row: usize, cx: &mut Context<Self>) {
        if !self.flipped.remove(key) {
            self.flipped.insert(key.to_string());
        }
        self.list.update(cx, |list, cx| {
            list.remeasure_items(row..row + 1, cx);
        });
        cx.notify();
    }

    /// Whether what a row shows is shown: what is usual for it (`usual`), turned over if the user did.
    fn is_open(&self, key: &str, usual: bool) -> bool {
        usual != self.flipped.contains(key)
    }

    /// Opens a run of tools that is one line (`first` is its line, it is of `count` tools), or shuts it. The tools in it were
    /// not rows while it was shut: they are measured as they are now.
    fn toggle_fold(&mut self, first: usize, count: usize, cx: &mut Context<Self>) {
        let key = format!("fold-{first}");
        if !self.flipped.remove(&key) {
            self.flipped.insert(key);
        }
        self.list.update(cx, |list, cx| {
            list.remeasure_items(first..first + count, cx);
        });
        cx.notify();
    }

    // ---- the line under the messages

    /// How far the plan has come and which step is at work, as a pill on the edge of the field, while the plan has steps to take:
    /// it takes the list to the plan, which has scrolled out of sight by then.
    fn plan_pill(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(progress) = self.terminal.read(cx).chat().and_then(chat::ChatLog::progress) else {
            forget_named("chat-plan-chip");
            return None;
        };
        let theme = self.theme;
        let item = progress.item;
        let percent = (progress.done * 100 / progress.of.max(1)) as u32;
        let chip = div()
            .id("chat-plan-chip")
            .min_w_0()
            .h(px(PILL))
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .rounded(px(PILL / 2.0))
            .bg(theme.overlay)
            .border_1()
            .border_color(theme.card_border)
            .cursor_pointer()
            .hover(|style| style.bg(mix(theme.overlay, theme.text, 0.07)))
            .text_size(px(META))
            .text_color(dim(theme))
            .tooltip(widgets::tip("Plan", Some("Go to the plan in the conversation"), None, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.list.update(cx, |list, cx| {
                    list.scroll_to_item(item, cx);
                });
            }))
            .child(widgets::ring(percent, 14.0, theme.accent))
            .child(div().flex_none().font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(progress.words())))
            .when_some(progress.step(), |this, step| this.child(div().min_w_0().truncate().child(SharedString::from(step))));
        Some(named(chip, || "chat-plan-chip".to_string()).into_any_element())
    }

    /// What is going on, as a pill on the top edge of the field: it is starting, it is at work (for how long, and how to stop it), it
    /// waits to be answered, it is over. Nothing when nothing is.
    fn edge(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let log = self.terminal.read(cx).chat()?;
        let pill = div()
            .id("chat-edge")
            .flex_none()
            .min_w_0()
            .h(px(PILL))
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .rounded(px(PILL / 2.0))
            .bg(theme.overlay)
            .border_1()
            .border_color(theme.card_border)
            .text_size(px(META))
            .text_color(dim(theme));
        if log.over {
            return Some(pill.child(widgets::dot(theme.text_faint, 6.0)).child("The conversation has ended").into_any_element());
        }
        // Starting, unless it is the user who is waited for (the way to sign in to the agent is asked before it is up).
        if !log.ready && log.asked().is_none() {
            let who = if log.who.is_empty() { "the agent" } else { &log.who };
            return Some(
                pill.child(widgets::spinner(12.0, theme.accent, "chat-start"))
                    .child(SharedString::from(format!("Starting {who}\u{2026}")))
                    .into_any_element(),
            );
        }
        if let Some(ask) = log.asked() {
            let title = ask.title.lines().find(|line| !line.trim().is_empty()).unwrap_or_default().to_string();
            return Some(
                pill.child(widgets::dot(theme.warn, 6.0))
                    .child(div().flex_none().text_color(theme.warn).font_weight(FontWeight::MEDIUM).child("Waiting for you"))
                    .child(div().min_w_0().truncate().child(SharedString::from(format!("\u{b7} {title}"))))
                    .into_any_element(),
            );
        }
        let working = log.working.as_ref()?;
        let secs = working.for_how_long().as_secs();
        let label = if widgets::moves() {
            ShimmerText::new("Working").id("chat-working").font_weight(FontWeight::MEDIUM).into_any_element()
        } else {
            div().font_weight(FontWeight::MEDIUM).text_color(theme.text).child("Working").into_any_element()
        };
        Some(
            pill.child(widgets::spinner(12.0, theme.accent, "chat-working-spin"))
                .child(label)
                .when_some(working.doing.clone(), |this, doing| {
                    this.child(div().min_w_0().max_w(px(280.0)).truncate().child(SharedString::from(format!("\u{b7} {doing}"))))
                })
                .child(div().flex_none().child(SharedString::from(format!("\u{b7} {secs}s"))))
                .child(div().flex_none().child("\u{b7} esc to stop"))
                .into_any_element(),
        )
    }
}

/// What the session has used of its context and what it cost, as a chip in the row under the field. A context that is nearly
/// full is a warning: the agent has to sum it up soon, or let go of some of it.
fn usage_chip(log: &chat::ChatLog, theme: Theme) -> Option<AnyElement> {
    let Some((usage, words)) = log.usage.as_ref().and_then(|usage| usage.words().map(|words| (usage, words))) else {
        forget_named("chat-usage");
        return None;
    };
    let color = match usage.percent() {
        Some(95..) => theme.danger,
        Some(80..) => theme.warn,
        _ => dim(theme),
    };
    let color = legible_on(color, field_ground(theme), theme);
    let chip = div()
        .id("chat-usage")
        .flex_none()
        .px(px(S2))
        .text_size(px(META))
        .text_color(color)
        .tooltip(widgets::tip_with("Context".to_string(), usage.details(), theme))
        .child(SharedString::from(words));
    Some(named(chip, || "chat-usage".to_string()).into_any_element())
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // Controls that only some rows have are made again by the rows that are drawn now, and are not known where they were.
        forget_named("chat-unqueue-");
        forget_named("chat-retry");
        // Back at the end of the conversation, there is nothing in it that was not seen.
        if self.unread > 0 && !self.list.read(cx).is_scrolled_up() {
            self.unread = 0;
        }
        let view = cx.entity().downgrade();
        let terminal = self.terminal.clone();
        let mono = self.mono.clone();
        let (covered, hides) = (self.states.read(cx).covers(cx), self.states.read(cx).hides_the_list(cx));
        let (who, cwd, usable, nothing, working, hints) = terminal
            .read(cx)
            .chat()
            .map(|log| {
                (
                    log.who.clone(),
                    log.cwd.clone(),
                    log.ready && !log.over,
                    log.ready && !log.over && log.items.is_empty(),
                    log.working.is_some(),
                    (!log.commands.is_empty(), self.local),
                )
            })
            .unwrap_or_default();

        let rows = {
            let (terminal, view, mono) = (terminal.clone(), view.clone(), mono.clone());
            let unread = self.unread;
            let jump = ButtonCustomVariant::new(cx)
                .color(theme.accent)
                .foreground(theme.on_fill)
                .hover(mix(theme.accent, gpui_kit::white(), 0.14))
                .active(mix(theme.accent, gpui_kit::black(), 0.14));
            MessageScroller::new("chat-list", self.list.clone(), move |ix, window, cx| {
                let item = terminal.read(cx).chat().and_then(|log| log.items.get(ix)).cloned();
                match item {
                    Some(item) => row(&item, ix, theme, &mono, &view, window, cx),
                    None => div().into_any_element(),
                }
            })
            // Each row brings the room above it (see `slots`), and stands in a column of its own that is as wide as a line
            // is read at ease (`COLUMN`), in the middle of a pane that is wider.
            .with_row_style(StyleRefinement::default().pb(px(0.0)).px(px(S4)))
            .with_list_style(StyleRefinement::default().pt(px(S4)).pb(px(S5)))
            .with_jump_button_label("Back to the latest")
            .with_jump_button_renderer(move |button| {
                button
                    .custom(jump)
                    .bg(theme.accent)
                    .border_color(theme.accent)
                    .text_color(theme.on_fill)
                    .rounded(px(PILL / 2.0))
                    .h(px(PILL + 2.0))
                    .px(px(S3))
                    // Clear of the pills that stand on the top edge of the field, which reach up into the list by half their height.
                    .mb(px(S2))
                    .text_size(px(META))
                    .label(if unread > 0 { format!("{unread} new") } else { "Latest".to_string() })
            })
        };

        let sending = (!self.empty || !self.files.is_empty()) && usable;
        // While the agent works and there is nothing to send, the button is the way to stop it, as Escape is.
        let stopping = working && !sending;
        let clip = (self.local && usable).then(|| {
            named(
                round_button("chat-attach", assets::CLIP, theme, 26.0)
                    .tooltip(widgets::tip("Attach files", Some("Or drop them on the field"), None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_files(cx))),
                || "chat-attach".to_string(),
            )
        });
        let chips = self.settings_row(cx);
        let usage = self.terminal.read(cx).chat().and_then(|log| usage_chip(log, theme));
        let files = self.files_row(cx);
        let offers = self.offers_list(cx);
        let action = {
            let lit = sending || stopping;
            let colours = widgets::Colours {
                fill: if lit { theme.accent } else { mix(theme.chip, theme.text, 0.07) },
                text: if lit { theme.on_fill } else { dim(theme) },
                hover: if lit { mix(theme.accent, gpui_kit::white(), 0.14) } else { theme.pill_hover },
                press: if lit { mix(theme.accent, gpui_kit::black(), 0.14) } else { theme.pill_active },
            };
            let (id, icon) = if stopping { ("chat-stop", assets::SQUARE) } else { ("chat-send", assets::SEND) };
            // Not the library's button: its fill is mixed with what is behind it, and this one says what it does by its colour.
            let button = div()
                .id(id)
                .size(px(28.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(colours.fill)
                .cursor_pointer()
                .hover(move |style| style.bg(colours.hover))
                .active(move |style| style.bg(colours.press))
                .child(glyph(icon, 14.0, colours.text));
            let button = if stopping {
                button
                    .tooltip(widgets::tip("Stop", Some("Ask the agent to stop what it is doing"), Some("Esc".to_string()), theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.stop(cx)))
            } else {
                button
                    .tooltip(widgets::tip("Send", Some("Enter sends, Shift and Enter begin a new line"), Some("\u{21a9}".to_string()), theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(window, cx)))
            };
            named(button, move || id.to_string())
        };
        // What goes along the bottom of the field: the way to attach, the settings, what the context has come to, and the send,
        // on one line.
        let bottom = div()
            .flex()
            .items_center()
            .gap(px(S1))
            .pt(px(S1))
            .children(clip)
            .children(chips)
            .child(div().flex_1())
            .children(usage)
            .child(action);
        let input = div()
            .min_w_0()
            .py(px(2.0))
            .key_context(if self.offering.is_some() { "Composer Offering" } else { "Composer" })
            .on_action(cx.listener(|this, _: &OfferUp, _, cx| this.offer_step(-1, cx)))
            .on_action(cx.listener(|this, _: &OfferDown, _, cx| this.offer_step(1, cx)))
            .on_action(cx.listener(|this, _: &OfferAccept, window, cx| this.offer_accept(None, window, cx)))
            .on_action(cx.listener(|this, _: &OfferClose, _, cx| this.offer_close(cx)))
            // The keys that bring back what was sent, and the paste of a picture, are asked before the
            // field is: it would move its caret, or take the paste for words, once they got to it.
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                if this.recall_step(true, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.recall_step(false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                if this.recall_leave(cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Paste, _, cx| {
                if this.paste_picture(cx) {
                    cx.stop_propagation();
                }
            }))
            .child(Textarea::new(&self.composer).appearance(false).bordered(false).disabled(!usable).text_size(px(PROSE)));
        // What is going on, and the plan, are pills that sit on the top edge of the field (the column the field is in is what they
        // are placed in).
        let (status, plan) = (self.edge(cx), self.plan_pill(cx));
        let edge = (status.is_some() || plan.is_some()).then(|| {
            div()
                .absolute()
                .top(px(-PILL / 2.0))
                .left(px(S3))
                .right(px(S3))
                .flex()
                .items_center()
                .gap(px(S2))
                .children(status)
                .children(plan)
        });
        let field = div()
            .flex()
            .flex_col()
            .px(px(S3))
            .pt(px(S2))
            .pb(px(S2))
            .rounded(px(CARD))
            .bg(theme.chip)
            .border_1()
            .border_color(if self.focus.is_focused(window) { theme.card_focus_border } else { theme.card_border })
            // A file that is dragged over the field is outlined, the whole of it, in the colour that says where it will go.
            .when(self.local, |this| {
                this.drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(theme.accent).border_2())
                    .on_drop(cx.listener(|this, dropped: &ExternalPaths, _, cx| this.attach(dropped.paths(), cx)))
            })
            .children(files)
            .child(input)
            .child(bottom);
        let composer = div()
            .flex_none()
            .w_full()
            .flex()
            .justify_center()
            .px(px(S4))
            .pb(px(S3))
            // The pills come after the field, so that they are drawn over its border.
            .child(div().w_full().max_w(px(COLUMN)).relative().children(offers).child(field).children(edge));

        named(
            div()
                .size_full()
                .min_h_0()
                .flex()
                .flex_col()
                .key_context("Chat")
                // Ctrl-C stops the agent, as it does on the screen of the program; the field has no use for it.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    let keys = &event.keystroke;
                    let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt && !keys.modifiers.shift;
                    // Escape stops it too, when there is nothing written that it would be taken for.
                    let escape = keys.key == "escape" && plain && this.empty && this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some());
                    let interrupt = keys.key == "c" && keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt;
                    if escape || interrupt {
                        this.stop(cx);
                        cx.stop_propagation();
                    }
                }))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .when(!hides, |this| this.child(rows))
                        .when(nothing && !covered, |this| this.child(greeting(&who, &cwd, hints, theme)))
                        .child(self.states.clone()),
                )
                .child(composer),
            || "chat".to_string(),
        )
    }
}

/// What the conversation shows before anything is said: who it is with (its face, its name, the folder it works in), and the two
/// things that are worth knowing about the field.
fn greeting(who: &str, cwd: &str, (commands, files): (bool, bool), theme: Theme) -> AnyElement {
    let dim = dim(theme);
    let name = if who.is_empty() { "The agent".to_string() } else { who.to_string() };
    let face = match crate::mark::auto_logo(who) {
        Some(logo) => widgets::Face::Logo(logo),
        None => widgets::Face::Initials(crate::rail::monogram(who)),
    };
    let home = std::env::var_os("HOME").map(|home| home.to_string_lossy().into_owned()).filter(|home| !home.is_empty());
    let folder = match home {
        Some(home) if cwd == home => "~".to_string(),
        Some(home) if cwd.starts_with(&format!("{home}/")) => format!("~{}", &cwd[home.len()..]),
        _ => cwd.to_string(),
    };
    let reach = match (commands, files) {
        (true, true) => Some("/ for commands, @ for files"),
        (true, false) => Some("/ for commands"),
        (false, true) => Some("@ for files"),
        (false, false) => None,
    };
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(S2))
        .px(px(S5))
        .child(widgets::disc(36.0, crate::mark::auto_rgb(who), face, None, theme))
        .child(div().text_size(px(16.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(name)))
        .when(!folder.is_empty(), |this| {
            this.child(div().max_w_full().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(folder)))
        })
        .child(
            div()
                .mt(px(S2))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(S1))
                .text_size(px(META))
                .text_color(dim)
                .child("Write below. Enter sends, Shift and Enter begin a new line.")
                .children(reach),
        )
        .into_any_element()
}

/// What a chip says of a setting: its value, with what it is when that is not plain from the value.
fn chip_label(setting: &chat::Setting) -> String {
    let value = setting.current_name();
    let short: String = if value.chars().count() > 34 {
        let mut cut: String = value.chars().take(33).collect();
        cut.push('\u{2026}');
        cut
    } else {
        value.to_string()
    };
    match setting.category.as_str() {
        "model" => short,
        "thought_level" => format!("Thinking: {short}"),
        "mode" => format!("Mode: {short}"),
        _ => format!("{}: {short}", setting.name),
    }
}

// ---- how the rows are set among each other --------------------------------------------------

/// How a tool is shown among the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Shown {
    /// As a row of its own.
    #[default]
    Plain,
    /// As the line of a run of finished tools: what they did, in a few words, and a way to open them. This many tools, itself the
    /// first of them.
    Run(usize),
    /// One of the tools of a run, which is at this place: shut, unless the line of the run was opened.
    Inside(usize),
    /// Not as a row at all: the question that asks to let it is the row of both (see `paired`).
    Hidden,
}

/// What an item is, for how much room is left above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    User,
    /// What the agent says.
    Voice,
    /// What the agent does or thinks.
    Work,
    /// A plan or a question.
    Card,
    /// How a turn ended.
    End,
    Note,
}

/// How an item is set in the list: the room above it, whether the head of an agent's turn goes above it, and, for a tool, how it
/// is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    gap: f32,
    head: bool,
    shown: Shown,
}

impl Slot {
    /// A row by itself, as when nothing is known of the ones around it.
    const ALONE: Slot = Slot { gap: 0.0, head: false, shown: Shown::Plain };
}

fn kind_of(item: &Item) -> Kind {
    match item {
        Item::User { .. } => Kind::User,
        Item::Said(_) => Kind::Voice,
        Item::Thought(_) | Item::Tool(_) => Kind::Work,
        Item::Plan(_) | Item::Ask(_) => Kind::Card,
        Item::Footer { .. } => Kind::End,
        Item::Note { .. } => Kind::Note,
    }
}

/// Whether the tool at `at` is the one that the question after it asks to let, and has nothing to show of its own: the question is
/// the row of both, since it has the change that is to be made, and the way to answer. A tool that printed something keeps its row.
fn paired(items: &[Item], at: usize) -> bool {
    matches!((items.get(at), items.get(at + 1)), (Some(Item::Tool(tool)), Some(Item::Ask(ask)))
        if ask.what == AskKind::Permission && ask.title == tool.title && tool.details.is_empty() && tool.whole.is_empty())
}

/// Whether the tool at `at` may be folded into a run: it is finished and went well, and no question waits on it.
fn foldable(items: &[Item], at: usize) -> bool {
    matches!(items.get(at), Some(Item::Tool(tool)) if tool.state == ToolState::Done) && !paired(items, at)
}

/// The room above a row: a turn is set apart from the one before, the head of an agent's turn is near the words it stands for, what the
/// agent did is a tight list, and the rest is a step of its own.
fn gap_above(before: Option<Kind>, kind: Kind, head: bool) -> f32 {
    match (before, kind) {
        (None, _) => 0.0,
        (_, Kind::User) => S5,
        (Some(Kind::End), _) if head => S5,
        _ if head => S4,
        (_, Kind::End) | (Some(Kind::Note), _) | (_, Kind::Note) => S2,
        (Some(Kind::Work), Kind::Work) => S1,
        _ => S3,
    }
}

/// How each item is set: the folds (a run of at least `FOLD_FROM` finished tools is one line), what stands for a tool, the head of
/// each turn of the agent and the room above each row. A row that has no place of its own (a tool in a shut run, or one that a question
/// stands for) takes none, and does not change what the ones around it are set by.
fn slots(items: &[Item]) -> Vec<Slot> {
    let mut shown = vec![Shown::Plain; items.len()];
    let mut at = 0;
    while at < items.len() {
        if paired(items, at) {
            shown[at] = Shown::Hidden;
        }
        let mut end = at;
        while foldable(items, end) {
            end += 1;
        }
        if end - at >= FOLD_FROM {
            shown[at] = Shown::Run(end - at);
            shown[at + 1..end].fill(Shown::Inside(at));
        }
        at = end.max(at + 1);
    }
    let mut before: Option<Kind> = None;
    items
        .iter()
        .zip(shown)
        .map(|(item, shown)| match shown {
            Shown::Hidden => Slot { gap: 0.0, head: false, shown },
            Shown::Inside(_) => Slot { gap: S1, head: false, shown },
            _ => {
                let kind = kind_of(item);
                let head = matches!(kind, Kind::Voice | Kind::Work | Kind::Card) && matches!(before, None | Some(Kind::User | Kind::End));
                let gap = gap_above(before, kind, head);
                before = Some(kind);
                Slot { gap, head, shown }
            }
        })
        .collect()
}

/// What a tool took, as the window saw it: from when it was seen at work to when it was seen done. A tool that was never seen at work
/// (a conversation that was taken up again) has none, and nothing is said of its time.
#[derive(Clone, Copy, Debug)]
struct Took {
    /// What tool it was told of, so that a conversation that begins again does not lend its times to the one that follows.
    id: u64,
    began: Instant,
    took: Option<Duration>,
}

impl Took {
    /// How long it has been at work, or was.
    fn how_long(&self) -> Duration {
        self.took.unwrap_or_else(|| self.began.elapsed())
    }
}

/// Takes note of the tools that are at work, and of those that stopped being at work since the last look, by their place.
fn note_times(took: &mut HashMap<usize, Took>, items: &[Item]) {
    for (at, item) in items.iter().enumerate() {
        let Item::Tool(tool) = item else { continue };
        let mut hasher = DefaultHasher::new();
        tool.id.hash(&mut hasher);
        let id = hasher.finish();
        match took.get_mut(&at).filter(|seen| seen.id == id) {
            Some(seen) => {
                if tool.state != ToolState::Running && seen.took.is_none() {
                    seen.took = Some(seen.began.elapsed());
                }
            }
            None if tool.state == ToolState::Running => {
                took.insert(at, Took { id, began: Instant::now(), took: None });
            }
            None => {
                took.remove(&at);
            }
        }
    }
}

/// How long a tool took, in as few words as are plain: under a second, a second and a tenth, or the units of the end of a turn.
fn took_words(took: Duration) -> String {
    let secs = took.as_secs_f32();
    if secs < 1.0 {
        "<1 s".to_string()
    } else if secs < 10.0 {
        format!("{secs:.1} s")
    } else {
        seconds(took.as_secs())
    }
}

/// What a tool is, as a picture: by the kind that the agent says it is.
fn kind_icon(kind: &str) -> &'static str {
    match kind {
        "execute" => assets::PROMPT,
        "read" => assets::FILE,
        "edit" | "delete" | "move" => assets::PENCIL,
        "search" => assets::SEARCH,
        "fetch" => assets::GLOBE,
        "think" => assets::THINK,
        _ => assets::WRENCH,
    }
}

/// What a run of tools did, in a line: `Ran 4 commands, read 2 files`, by the kinds of the tools, in the order they first came.
fn fold_words(kinds: &[&str]) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for kind in kinds {
        let key = match *kind {
            "execute" | "read" | "search" | "fetch" | "think" => *kind,
            "edit" | "delete" | "move" => "edit",
            _ => "other",
        };
        match counts.iter_mut().find(|(seen, _)| *seen == key) {
            Some((_, count)) => *count += 1,
            None => counts.push((key, 1)),
        }
    }
    let words: Vec<String> = counts
        .iter()
        .map(|(key, count)| {
            let (verb, one, many) = match *key {
                "execute" => ("ran", "command", "commands"),
                "read" => ("read", "file", "files"),
                "edit" => ("changed", "file", "files"),
                "search" => ("searched", "time", "times"),
                "fetch" => ("fetched", "page", "pages"),
                "think" => ("thought", "time", "times"),
                _ => ("used", "other tool", "other tools"),
            };
            format!("{verb} {count} {}", if *count == 1 { one } else { many })
        })
        .collect();
    let mut line = words.join(", ");
    if !line.is_empty() {
        let first = line[..1].to_uppercase();
        line.replace_range(..1, &first);
    }
    line
}

/// What the agent said in the turn that the footer at `footer` ends, to be copied: its messages, with a blank line between them,
/// and the place of the last of them (which names the button). Nothing when the turn said nothing.
fn turn_answer(items: &[Item], footer: usize) -> Option<(usize, String)> {
    let end = footer.min(items.len());
    let start = items[..end].iter().rposition(|item| matches!(item, Item::User { .. })).map_or(0, |at| at + 1);
    let said: Vec<(usize, &str)> = items[start..end]
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            Item::Said(text) => Some((start + at, text.as_str())),
            _ => None,
        })
        .collect();
    let last = said.last()?.0;
    Some((last, said.iter().map(|(_, text)| *text).collect::<Vec<_>>().join("\n\n")))
}

/// How much more light the lighter of two colours has than the darker, as the web counts contrast: 1 for none, 21 for black on
/// white. What is written in `ink` is laid over `ground` first when it lets some through.
fn contrast(ink: gpui_kit::Hsla, ground: gpui_kit::Hsla) -> f32 {
    let (ink, ground) = (ink.to_rgb(), ground.to_rgb());
    let a = ink.a;
    let (r, g, b) = (ink.r * a + ground.r * (1.0 - a), ink.g * a + ground.g * (1.0 - a), ink.b * a + ground.b * (1.0 - a));
    let line = |part: f32| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
    let light = |r: f32, g: f32, b: f32| 0.2126 * line(r) + 0.7152 * line(g) + 0.0722 * line(b);
    let (ink, ground) = (light(r, g, b), light(ground.r, ground.g, ground.b));
    (ink.max(ground) + 0.05) / (ink.min(ground) + 0.05)
}

/// What the words of the conversation are read on, as one colour: the card of a pane lets the window through, so this is what
/// it comes to in the pictures that the offscreen build draws.
fn pane(theme: Theme) -> gpui_kit::Hsla {
    match theme.appearance {
        Appearance::Dark => gpui_kit::rgb(0x23232a).into(),
        Appearance::Light => gpui_kit::rgb(0xe0e0e1).into(),
    }
}

/// The colours that what is drawn about going back to a session (`chat_states`) is set in.
fn look_of(theme: Theme) -> chat_states::Look {
    chat_states::Look { theme, dim: dim(theme), red: red(theme) }
}

/// The least contrast that small words need to be read, as the web counts it.
const READABLE: f32 = 4.5;

/// `ink` where it can be read on the pane, and the theme's text where it cannot.
fn legible(ink: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    if contrast(ink, pane(theme)) >= READABLE { ink } else { theme.text }
}

/// The colour of the quiet words (what is said under and beside the rows): the dim text of the theme where it can be read, and its
/// plain text where it cannot. The faint text of the theme is for marks and rules, never for words.
fn dim(theme: Theme) -> gpui_kit::Hsla {
    legible(theme.text_dim, theme)
}

/// What a fill that lets some of the ground through comes to over `ground`: the card that is tinted by `tone.opacity(0.07)` is
/// `over(tone.opacity(0.07), pane(theme))`.
fn over(top: gpui_kit::Hsla, ground: gpui_kit::Hsla) -> gpui_kit::Hsla {
    mix(ground, gpui_kit::Hsla { a: 1.0, ..top }, top.a)
}

/// A word in `ink` on `ground`: `ink` itself where it can be read there, and else moved towards the text of the theme by as little as
/// makes it so. A colour that carries words (the warning, the accent, the red of a failure) keeps its hue as far as its ground lets
/// it, and is only deeper in the light theme and paler in the dark one.
fn legible_on(ink: gpui_kit::Hsla, ground: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    if contrast(ink, ground) >= READABLE {
        return ink;
    }
    (1..=10).map(|step| mix(ink, theme.text, step as f32 / 10.0)).find(|tried| contrast(*tried, ground) >= READABLE).unwrap_or(theme.text)
}

/// How much of its tone a card that asks something is tinted by, and how much the tag on one of its choices is.
const CARD_TINT: f32 = 0.07;
const TAG_TINT: f32 = 0.16;

/// The red of a failure and the green of a change that was made, as words on the pane.
fn red(theme: Theme) -> gpui_kit::Hsla {
    legible_on(theme.danger, pane(theme), theme)
}

fn green(theme: Theme) -> gpui_kit::Hsla {
    legible_on(theme.ok, pane(theme), theme)
}

/// What the field is, as one colour: its fill over the pane. What is written in the field and on its pills is read on it.
fn field_ground(theme: Theme) -> gpui_kit::Hsla {
    over(theme.chip, pane(theme))
}

/// What the card that asks something is, as one colour, and what the tag of a choice in it is.
fn ask_ground(tone: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    over(tone.opacity(CARD_TINT), pane(theme))
}

fn tag_ground(tone: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    over(tone.opacity(TAG_TINT), over(theme.chip, ask_ground(tone, theme)))
}

// ---- what a row is --------------------------------------------------------------------------

/// What tells a row apart from what it was: when it is different, it is measured again.
fn signature(item: &Item) -> u64 {
    let mut hasher = DefaultHasher::new();
    match item {
        Item::User { text, queued, files } => (0u8, text, queued, files).hash(&mut hasher),
        Item::Said(text) => (1u8, text).hash(&mut hasher),
        Item::Thought(text) => (2u8, text.len()).hash(&mut hasher),
        Item::Tool(tool) => (
            3u8,
            &tool.title,
            match tool.state {
                ToolState::Running => 0u8,
                ToolState::Done => 1,
                ToolState::Failed => 2,
                ToolState::Stopped => 3,
            },
            tool.details.len(),
            tool.whole.len(),
        )
            .hash(&mut hasher),
        Item::Plan(steps) => {
            4u8.hash(&mut hasher);
            for step in steps {
                (&step.what, step.status as u8).hash(&mut hasher);
            }
        }
        Item::Ask(ask) => (
            5u8,
            ask.id,
            ask.answer.is_some(),
            ask.details.len(),
            ask.offers.len(),
            ask.title.len(),
            ask.shape.multi,
            ask.shape.notes.len(),
            ask.shape.free.is_some(),
        )
            .hash(&mut hasher),
        Item::Footer { how, words, secs } => (6u8, *how as u8, words, secs).hash(&mut hasher),
        Item::Note { text, bad } => (7u8, text, bad).hash(&mut hasher),
    }
    hasher.finish()
}

/// What tells each row of the conversation apart from what it was: what it says, and how it is set among the others (a head above
/// it, a fold that it is the line of, the room above it). The end of the turn that can be tried again has a button that no other has,
/// and is measured again when it has not.
fn signatures(log: &chat::ChatLog, slots: &[Slot]) -> Vec<u64> {
    let again = log.retry().map(|retry| retry.row);
    log.items
        .iter()
        .enumerate()
        .map(|(at, item)| {
            let mut hasher = DefaultHasher::new();
            signature(item).hash(&mut hasher);
            slots.get(at).map(|slot| (slot.head, slot.gap.to_bits(), slot.shown)).hash(&mut hasher);
            (again == Some(at)).hash(&mut hasher);
            hasher.finish()
        })
        .collect()
}

/// How many of the last rows are messages that wait for their turn: only those can be taken back.
fn waiting_at_end(log: &chat::ChatLog) -> usize {
    log.items.iter().rev().take_while(|item| matches!(item, Item::User { queued: true, .. })).count()
}

/// What is done about a turn that did not end well: the same message is said again.
fn retry_button(theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let view = view.clone();
    named(
        Button::new("chat-retry")
            .label("Retry")
            .outline()
            .compact()
            .with_size(Size::XSmall)
            .h(px(PILL - 2.0))
            .px(px(S3))
            .rounded(px(PILL / 2.0))
            .text_size(px(META))
            .text_color(theme.text)
            .tab_stop(false)
            .tooltip("Say it to the agent again")
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.retry(cx)).ok();
            }),
        || "chat-retry".to_string(),
    )
    .into_any_element()
}

/// What is written of how a conversation ended is a mark and some words.
fn ended(how: How, theme: Theme) -> (&'static str, gpui_kit::Hsla) {
    match how {
        How::Fine => (assets::CHECK, theme.ok),
        How::Stopped => (assets::STOP, theme.warn),
        How::Failed => (assets::ALERT, theme.danger),
    }
}

/// The head of an agent's turn, once for the turn: its face and its name.
fn head_row(who: &str, theme: Theme) -> AnyElement {
    let name = if who.is_empty() { "Agent" } else { who };
    let face = match crate::mark::auto_logo(who) {
        Some(logo) => widgets::Face::Logo(logo),
        None => widgets::Face::Initials(crate::rail::monogram(who)),
    };
    div()
        .w_full()
        .h(px(20.0))
        .flex()
        .items_center()
        .gap(px(S2))
        .child(widgets::disc(16.0, crate::mark::auto_rgb(who), face, None, theme))
        .child(div().text_size(px(META)).font_weight(FontWeight::MEDIUM).text_color(dim(theme)).child(SharedString::from(name.to_string())))
        .into_any_element()
}

/// One thing of the conversation, as a row of the list: in the column, with the room above it that its place asks for and, where it
/// begins a turn of the agent, the head of the turn (see `slots`).
fn row(item: &Item, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, _window: &mut Window, cx: &mut App) -> AnyElement {
    let slot = view.read_with(cx, |this, _| this.slots.get(ix).copied()).ok().flatten().unwrap_or(Slot::ALONE);
    // Among the tools of a run that is shut, and where a question stands for the tool, there is no row.
    let shut = match slot.shown {
        Shown::Hidden => true,
        Shown::Inside(first) => !view.read_with(cx, |this, _| this.is_open(&format!("fold-{first}"), false)).unwrap_or(false),
        _ => false,
    };
    if shut {
        return div().into_any_element();
    }
    let body: AnyElement = match item {
        Item::User { text, queued, files } => {
            let place = queued.then(|| view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map_or(0, |log| log.queue_place(ix))).unwrap_or(0));
            user_row(text, files, place, ix, theme, view)
        }
        Item::Said(text) => said_row(text, ix, theme),
        Item::Thought(text) => thought_row(text, ix, theme, view, cx),
        Item::Tool(tool) => match slot.shown {
            Shown::Run(count) => fold_row(ix, count, theme, view, cx),
            _ => tool_row(tool, ix, theme, mono, view, cx),
        },
        Item::Plan(steps) => plan_row(steps, ix, theme, view, cx),
        Item::Ask(ask) => ask_row(ask, ix, theme, mono, view, cx),
        Item::Footer { how, words, secs } => footer_row(ix, *how, words, *secs, theme, view, cx),
        Item::Note { text, bad } => div()
            .w_full()
            .font_family(mono.clone())
            .text_size(px(META))
            .text_color(if *bad { red(theme) } else { dim(theme) })
            .child(SharedString::from(text.clone()))
            .into_any_element(),
    };
    let head = slot.head.then(|| {
        let who = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map(|log| log.who.clone())).ok().flatten().unwrap_or_default();
        head_row(&who, theme)
    });
    // The tools of a run that was opened are set in a little, under the line of the run.
    let inside = matches!(slot.shown, Shown::Inside(_));
    div()
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(COLUMN))
                .pt(px(slot.gap))
                .flex()
                .flex_col()
                .gap(px(S2))
                .when(inside, |this| this.pl(px(S4)))
                .children(head)
                .child(body),
        )
        .into_any_element()
}

/// The end of a turn, as a quiet line: how it ended, how long it took, and, where it did not end well, the way to try again. The way
/// to copy what the agent said in the turn shows when the pointer is on the line.
fn footer_row(ix: usize, how: How, words: &str, secs: u64, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (icon, color) = ended(how, theme);
    // Only the end of the last turn can be tried again, and only when it did not end well.
    let (again, answer) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat();
            (log.and_then(|log| log.retry()).is_some_and(|retry| retry.row == ix), log.and_then(|log| turn_answer(&log.items, ix)))
        })
        .unwrap_or_default();
    let group: SharedString = format!("footer-{ix}").into();
    div()
        .w_full()
        .min_h(px(24.0))
        .group(group.clone())
        .flex()
        .items_center()
        .gap(px(S2))
        .text_size(px(META))
        .text_color(if how == How::Failed { red(theme) } else { dim(theme) })
        .child(glyph(icon, 12.0, color))
        .child(SharedString::from(format!("{words} \u{b7} {}", seconds(secs))))
        .when(again, |this| this.child(retry_button(theme, view)))
        .when_some(answer, |this, (at, text)| {
            this.child(
                div().opacity(0.0).group_hover(group, |style| style.opacity(1.0)).child(named(
                    div().child(Clipboard::new(("copy-said", at)).value(SharedString::from(text)).tooltip("Copy the answer")),
                    move || format!("chat-copy-{at}"),
                )),
            )
        })
        .into_any_element()
}

fn seconds(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs} s"),
        60..=3599 => format!("{} min {} s", secs / 60, secs % 60),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}

/// How the Markdown of the conversation is set. The library's own typography changed in 0.7.3: paragraphs are 0.75 rem apart
/// where they were 1, a heading takes its size from the text, a code block has a border and more room, a table's cell more
/// padding and a table's text is a fifteenth smaller. What its hooks can put back is put back, so that taking a newer
/// library does not restyle the chat; what they cannot (the room around a heading, the markers and the gaps of a list,
/// inline code, how a table shares its width) is the library's now.
fn prose_style() -> TextViewStyle {
    TextViewStyle::default()
        .paragraph_gap(rems(1.))
        // The sizes that headings had, which are of 14 px whatever the size of the text around them is.
        .heading_font_size(|level, base| match level {
            1 => rems(2.),
            2 => rems(1.5),
            3 => rems(1.25),
            4 => rems(1.125),
            _ => rems(1.),
        }.to_pixels(base))
        // As it was: 12 px all round, no border, and the lines as far apart as those of the prose around it.
        .code_block(StyleRefinement::default().p_3().border_0().line_height(relative(PROSE_LINE)))
        // As it was: 8 px across, 4 up and down, and the size of the prose.
        .table_cell(StyleRefinement::default().px_2().py_1().text_size(px(PROSE)))
}

/// What the agent says: Markdown, with a way to copy the code in it, that shows where the pointer is. What it said in a
/// turn is copied from the end of the turn (see `footer_row`).
fn said_row(text: &str, ix: usize, theme: Theme) -> AnyElement {
    div()
        .w_full()
        .text_size(px(PROSE))
        .text_color(theme.text)
        .line_height(relative(PROSE_LINE))
        .child(TextView::markdown(("said", ix), text.to_string()).style(prose_style()).code_block_actions(move |block, _, _| {
            let code = block.code();
            let mut hasher = DefaultHasher::new();
            code.hash(&mut hasher);
            Clipboard::new(SharedString::from(format!("copy-code-{ix}-{:x}", hasher.finish())))
                .value(code)
                .tooltip("Copy the code")
        }))
        .into_any_element()
}

/// A file, as a card: a picture of it when it is one, else what kind it is.
fn file_card(path: &str, size: Option<u64>, id: (&'static str, usize), theme: Theme) -> Attachment {
    let name = Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned());
    let extension = Path::new(path).extension().map(|extension| extension.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let image = matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp");
    let media = if image {
        AttachmentMedia::new().src(PathBuf::from(path))
    } else {
        AttachmentMedia::new().child(glyph(assets::FILE, 14.0, theme.text_dim))
    };
    let kind = if extension.is_empty() { "File".to_string() } else { extension.to_ascii_uppercase() };
    let about = match size {
        Some(bytes) => format!("{kind} \u{b7} {}", bytes_shown(bytes)),
        None => kind,
    };
    Attachment::new()
        .id(id)
        .with_size(Size::XSmall)
        .tooltip(SharedString::from(path.to_string()))
        .media(media)
        .content(
            AttachmentContent::new()
                .title(AttachmentTitle::new(SharedString::from(name)))
                .description(AttachmentDescription::new(SharedString::from(about))),
        )
}

/// How big a file is, in the words of the one who looks at it.
fn bytes_shown(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.0} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// What the user said, in a bubble of a calm fill that is no wider than four fifths of the column, at its right edge. `queued` is the
/// place of a message that waits for its turn among those that wait: it has a way to be taken back.
fn user_row(text: &str, files: &[String], queued: Option<usize>, ix: usize, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let bubble = div()
        .max_w(relative(0.8))
        .px(px(S3))
        .py(px(S2))
        .rounded(px(CARD))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .text_size(px(PROSE))
        .line_height(relative(PROSE_LINE))
        .text_color(theme.text)
        .whitespace_normal()
        .child(SharedString::from(text.to_string()));
    // What went along is above the words, at the same edge.
    let cards = files.iter().enumerate().map(|(at, path)| div().flex_none().child(file_card(path, None, ("user-file", ix * 100 + at), theme)));
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(S2))
        .opacity(if queued.is_some() { 0.7 } else { 1.0 })
        .when(!files.is_empty(), |this| this.child(div().max_w(relative(0.8)).flex().flex_wrap().justify_end().gap(px(S2)).children(cards)))
        .when(!text.trim().is_empty() || queued.is_some(), |this| this.child(bubble))
        .when_some(queued, |this, place| {
            let (view, said) = (view.clone(), text.to_string());
            this.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .text_size(px(META))
                    .text_color(dim(theme))
                    .child("Waits until the agent is free")
                    .child(named(
                        round_button(("chat-unqueue", ix), assets::CLOSE, theme, 20.0)
                            .tooltip(widgets::tip("Take it back", Some("It is not said to the agent"), None, theme))
                            .on_click(move |_: &ClickEvent, _, cx| {
                                view.update(cx, |this, cx| this.unqueue(place, said.clone(), cx)).ok();
                            }),
                        move || format!("chat-unqueue-{ix}"),
                    )),
            )
        })
        .into_any_element()
}

/// A line that stands for what an agent thought, which opens.
fn thought_row(text: &str, ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    let key = format!("thought-{ix}");
    let open = view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
    let toggle = view.clone();
    let header = div()
        .id(("thought", ix))
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S2))
        .py(px(S1))
        .rounded(px(CARD))
        .cursor_pointer()
        .text_size(px(ROW))
        .text_color(dim)
        .hover(|style| style.bg(theme.pill_hover))
        .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(glyph(assets::THINK, 14.0, dim)))
        .child("Thinking")
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 12.0, theme.text_faint))
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = key.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
        });
    let header = named(header, move || format!("chat-thought-{ix}"));
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(S1))
        .child(div().flex().child(header))
        .when(open, |this| {
            this.child(
                div()
                    .pl(px(S2 + 16.0 + S2))
                    .text_size(px(CODE))
                    .text_color(dim)
                    .line_height(relative(PROSE_LINE))
                    // A text view that has a style of its own no longer takes the colour of what it sits in, so it is told.
                    .child(TextView::markdown(("thinking", ix), text.to_string()).style(prose_style()).text_color(dim)),
            )
        })
        .into_any_element()
}

/// The first line that a tool printed that has something in it: what its row says under its title, while it is shut.
fn first_line(lines: &[Detail]) -> Option<String> {
    lines.iter().find_map(|line| match line {
        Detail::Output(text) if !text.trim().is_empty() => Some(text.trim().to_string()),
        _ => None,
    })
}

/// What the agent did: a line with a picture of what kind of thing it was, its title, what came of it in a line, and how long it took;
/// it opens to show what came of it. While it is at work its picture is the spinner.
fn tool_row(tool: &Tool, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    // By its place in the conversation: an agent may number its tools again in the next turn.
    let key = format!("tool-{ix}");
    // What changed a file is shown, as it is what is looked for; what was printed is not.
    let edits = tool.details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    // How many lines it changed, when all of them are in sight.
    let counts = change_counts(&tool.details);
    // How a command ended is said in the header, where it is seen without opening the card; the card has the lines.
    let exit = exit_of(&tool.details);
    let lines = lines_of(&tool.details);
    let open = !lines.is_empty() && view.read_with(cx, |this, _| this.is_open(&key, edits)).unwrap_or(edits);
    let took = view.read_with(cx, |this, _| this.took.get(&ix).copied()).ok().flatten();
    let mark: AnyElement = match tool.state {
        ToolState::Running => widgets::spinner(14.0, theme.accent, ("tool-spin", ix)),
        ToolState::Done => glyph(kind_icon(&tool.kind), 14.0, dim).into_any_element(),
        ToolState::Failed => glyph(assets::CLOSE, 14.0, theme.danger).into_any_element(),
        ToolState::Stopped => glyph(assets::STOP, 12.0, dim).into_any_element(),
    };
    let time = match (tool.state, took) {
        (ToolState::Stopped, _) => Some("Stopped".to_string()),
        (_, Some(took)) => Some(took_words(took.how_long())),
        _ => None,
    };
    let more = !lines.is_empty();
    let preview = first_line(lines).filter(|_| !open);
    let toggle = view.clone();
    let header = div()
        .id(("tool", ix))
        .w_full()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .px(px(S2))
        .py(px(S1))
        .rounded(px(CARD))
        .when(more, |this| {
            this.cursor_pointer().hover(|style| style.bg(theme.pill_hover)).on_click({
                let key = key.clone();
                move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                }
            })
        })
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(S2))
                .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(mark))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(ROW))
                        .text_color(match tool.state {
                            ToolState::Failed => red(theme),
                            _ => theme.text,
                        })
                        .child(SharedString::from(tool.title.clone())),
                )
                .when_some(counts, |this, counts| this.child(counts_chip(counts, theme, mono)))
                .when_some(exit, |this, code| this.child(exit_chip(code, ix, theme, mono)))
                .when_some(time, |this, time| this.child(div().flex_none().text_size(px(META)).text_color(dim).child(SharedString::from(time))))
                .when(more, |this| this.child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 12.0, theme.text_faint))),
        )
        .when_some(preview, |this, line| {
            this.child(
                div()
                    .pl(px(16.0 + S2))
                    .min_w_0()
                    .truncate()
                    .font_family(mono.clone())
                    .text_size(px(CODE))
                    .text_color(dim)
                    .child(SharedString::from(line)),
            )
        });
    let header = named(header, move || format!("chat-tool-{ix}"));
    let mut card = div().w_full().flex().flex_col().child(header);
    // Where it has more to show than is shown (a change of many lines, or an output that was cut), it has a way to all of it, and back.
    let (kept, left) = if tool.whole.is_empty() { chat::count_lines(lines) } else { tool.whole_lines() };
    let cut = if edits { CUT_DIFF } else { MOST_DETAIL };
    let can_open = !tool.whole.is_empty() || kept + left > cut;
    let all = can_open && view.read_with(cx, |this, _| this.is_open(&format!("all-{ix}"), false)).unwrap_or(false);
    if open {
        let whole: &[Detail] = if tool.whole.is_empty() { lines } else { &tool.whole };
        card = card.child(div().w_full().px(px(S2)).py(px(S1)).child(if all { details_most(whole, usize::MAX, theme, mono) } else { details_most(lines, cut, theme, mono) }));
    }
    let words = if all { "Show less".to_string() } else { all_words(kept, left) };
    card = card.children(all_control(ix, open && can_open, all, words, theme, view));
    card.into_any_element()
}

/// A run of finished tools, as one line that says what they did (`Ran 4 commands, read 2 files`) and opens to show them.
fn fold_row(ix: usize, count: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    let kinds: Vec<String> = view
        .read_with(cx, |this, cx| {
            this.terminal
                .read(cx)
                .chat()
                .map(|log| {
                    log.items
                        .iter()
                        .skip(ix)
                        .take(count)
                        .filter_map(|item| match item {
                            Item::Tool(tool) => Some(tool.kind.clone()),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let key = format!("fold-{ix}");
    let open = view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
    let words = fold_words(&kinds.iter().map(String::as_str).collect::<Vec<_>>());
    let toggle = view.clone();
    let line = div()
        .id(("fold", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S2))
        .py(px(S1))
        .rounded(px(CARD))
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .text_size(px(ROW))
        .text_color(dim)
        .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(glyph(assets::STACK, 14.0, dim)))
        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(words)))
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 12.0, theme.text_faint))
        .on_click(move |_: &ClickEvent, _, cx| {
            toggle.update(cx, |this, cx| this.toggle_fold(ix, count, cx)).ok();
        });
    named(line, move || format!("chat-fold-{ix}")).into_any_element()
}

/// How many lines were added and how many taken away, when what is shown of a change is all of it (a change of which
/// some is not in sight has no count to give).
fn change_counts(lines: &[Detail]) -> Option<(usize, usize)> {
    let edits = lines.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    (edits && !lines.iter().any(|detail| matches!(detail, Detail::More(_)))).then(|| {
        lines.iter().fold((0usize, 0usize), |(added, removed), detail| match detail {
            Detail::Added(_) => (added + 1, removed),
            Detail::Removed(_) => (added, removed + 1),
            _ => (added, removed),
        })
    })
}

/// How a command ended, when it was not with 0: the last of what a tool told of what it did (see `Detail::Exit`).
fn exit_of(details: &[Detail]) -> Option<i32> {
    match details.last() {
        Some(Detail::Exit(code)) => Some(*code),
        _ => None,
    }
}

/// What a card shows of what a tool did: all of it but how it ended, which is the header's.
fn lines_of(details: &[Detail]) -> &[Detail] {
    match details.split_last() {
        Some((Detail::Exit(_), lines)) => lines,
        _ => details,
    }
}

/// `exit 2`, in the colour of an error. A script finds it by `chat-tool-exit-` and the row.
fn exit_chip(code: i32, ix: usize, theme: Theme, mono: &SharedString) -> Div {
    named(
        div()
            .flex_none()
            .text_size(px(META))
            .font_family(mono.clone())
            .text_color(red(theme))
            .child(SharedString::from(format!("exit {code}"))),
        move || format!("chat-tool-exit-{ix}"),
    )
}

/// `+3 −2`, in the colours of the lines it counts.
fn counts_chip((added, removed): (usize, usize), theme: Theme, mono: &SharedString) -> Div {
    div()
        .flex_none()
        .flex()
        .gap(px(S1))
        .text_size(px(META))
        .font_family(mono.clone())
        .child(div().text_color(green(theme)).child(SharedString::from(format!("+{added}"))))
        .child(div().text_color(red(theme)).child(SharedString::from(format!("\u{2212}{removed}"))))
}

/// The lines of what a step printed or changed, as a code view shows them.
fn details(lines: &[Detail], theme: Theme, mono: &SharedString) -> Div {
    details_most(lines, MOST_DETAIL, theme, mono)
}

/// The lines of what a step printed or changed, as a code view shows them. A change is a diff block: the file is its head, the lines it
/// added are green and the lines it took away red. It is a card like the others.
fn details_most(lines: &[Detail], most: usize, theme: Theme, mono: &SharedString) -> Div {
    let dim = dim(theme);
    let shown = lines.iter().take(most);
    div()
        .w_full()
        .flex()
        .flex_col()
        .py(px(S2))
        .rounded(px(CARD))
        .overflow_hidden()
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .font_family(mono.clone())
        .text_size(px(CODE))
        .line_height(relative(1.45))
        .children(shown.map(|line| {
            if let Detail::File(path) = line {
                // The head of a change: which file it is of, with a rule under it.
                return div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .px(px(S3))
                    .pb(px(S2))
                    .mb(px(S1))
                    .border_b_1()
                    .border_color(theme.card_border)
                    .text_color(dim)
                    .child(glyph(assets::FILE, 12.0, dim))
                    .child(div().flex_1().min_w_0().truncate().child(SharedString::from(path.clone())));
            }
            let (mark, text, color, fill, sign) = match line {
                Detail::Output(text) => ("\u{2502}", text.clone(), dim, None, dim),
                Detail::File(path) => ("~", path.clone(), theme.accent, None, theme.accent),
                Detail::Added(text) => ("+", text.clone(), theme.text, Some(theme.ok.opacity(0.14)), theme.ok),
                Detail::Removed(text) => ("\u{2212}", text.clone(), theme.text, Some(theme.danger.opacity(0.14)), theme.danger),
                Detail::Same(text) => (" ", text.clone(), dim, None, dim),
                Detail::Skip(count) => ("\u{2026}", format!("{count} unchanged lines"), dim, None, dim),
                Detail::More(count) => ("\u{2026}", format!("{count} more lines"), dim, None, dim),
                Detail::Left(count) => ("\u{2026}", format!("{count} lines left out"), dim, None, dim),
                Detail::Exit(code) => (" ", format!("exit {code}"), legible_on(theme.danger, over(theme.chip, pane(theme)), theme), None, theme.danger),
            };
            div()
                .w_full()
                .flex()
                .gap(px(S2))
                .px(px(S3))
                .when_some(fill, |this, fill| this.bg(fill))
                .text_color(color)
                .child(div().w(px(S3)).flex_none().text_color(sign).child(mark))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(text)))
        }))
        .when(lines.len() > most, |this| {
            this.child(div().px(px(S3 + S3 + S2)).text_color(dim).child(SharedString::from(format!("\u{2026} {} more lines", lines.len() - most))))
        })
}

/// What the way to the whole of what a tool printed says: how many lines it opens to, of how many that were printed
/// when it cannot hold them all.
fn all_words(kept: usize, left: usize) -> String {
    if left == 0 { format!("Show all {kept} lines") } else { format!("Show {kept} of {} lines", kept + left) }
}

/// The way to the whole of what a tool printed or changed, under the lines that its card shows of it, and the way back. A script
/// finds it by a name that says which way it goes, so that the name of the way that is not offered is not there.
fn all_control(ix: usize, shown: bool, all: bool, words: String, theme: Theme, view: &WeakEntity<ChatView>) -> Option<AnyElement> {
    let (way, other) = if all { ("less", "all") } else { ("all", "less") };
    forget_named(&format!("chat-tool-{other}-{ix}"));
    if !shown {
        forget_named(&format!("chat-tool-{way}-{ix}"));
        return None;
    }
    let key = format!("all-{ix}");
    let toggle = view.clone();
    let control = div()
        .id(("tool-all", ix))
        .flex_none()
        .px(px(S2))
        .py(px(S1))
        .rounded(px(S1))
        .cursor_pointer()
        .text_size(px(META))
        .text_color(legible(theme.accent, theme))
        .hover(|style| style.bg(theme.pill_hover))
        .child(SharedString::from(words))
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = key.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
        });
    Some(div().w_full().flex().px(px(S2)).child(named(control, move || format!("chat-tool-{way}-{ix}"))).into_any_element())
}

/// What it means to do, as a list that is ticked off: a card with a head that says how far it has come (a ring, and `2/3`), which
/// shuts and opens. It is shut once all of it is done, when what is left of it is its head.
fn plan_row(steps: &[Step], ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    let done = steps.iter().filter(|step| step.status == StepStatus::Done).count();
    let percent = (done * 100 / steps.len().max(1)) as u32;
    let key = format!("plan-{ix}");
    let open = view.read_with(cx, |this, _| this.is_open(&key, done < steps.len())).unwrap_or(true);
    let toggle = view.clone();
    let head = div()
        .id(("plan", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S2))
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = key.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
        })
        .child(widgets::ring(percent, 16.0, theme.accent))
        .child(div().text_size(px(ROW)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child("Plan"))
        .child(div().text_size(px(META)).text_color(dim).child(SharedString::from(format!("{done}/{}", steps.len()))))
        .child(div().flex_1())
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 12.0, theme.text_faint));
    div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(CARD))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .child(named(head, move || format!("chat-plan-{ix}")))
        .when(open, |this| {
            this.child(div().flex().flex_col().gap(px(S1)).px(px(S3)).pb(px(S3)).children(steps.iter().map(|step| {
                let (mark, color): (AnyElement, _) = match step.status {
                    StepStatus::Done => (glyph(assets::CHECK, 12.0, theme.ok).into_any_element(), dim),
                    StepStatus::Doing => (widgets::dot(theme.accent, 7.0).into_any_element(), theme.text),
                    StepStatus::Pending => (div().size(px(7.0)).rounded_full().border_1().border_color(theme.text_faint).into_any_element(), dim),
                };
                div()
                    .flex()
                    .items_start()
                    .gap(px(S2))
                    .text_size(px(ROW))
                    .text_color(color)
                    .when(step.status == StepStatus::Doing, |this| this.font_weight(FontWeight::MEDIUM))
                    .child(div().w(px(16.0)).h(px(20.0)).flex_none().flex().items_center().justify_center().child(mark))
                    .child(div().flex_1().min_w_0().child(SharedString::from(step.what.clone())))
            })))
        })
        .into_any_element()
}

/// What was asked and answered: a line with what the answer was, which opens to show what it was about. It is set like the line of a
/// tool, which a permission stands for: the change that was asked to be let is its diff block.
fn answered_row(ask: &Ask, answer: &chat::Answer, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    // Its buttons are gone: a script is not to find them where they were.
    forget_named(&format!("chat-ask-{}-", ask.id));
    let (icon, color) = match (answer.ok, &answer.label) {
        (true, _) => (assets::CHECK, theme.ok),
        (false, Some(_)) => (assets::CLOSE, theme.danger),
        (false, None) => (assets::CLOSE, dim),
    };
    let said = answer.label.clone().unwrap_or_else(|| "Left unanswered".to_string());
    // What a change was is what is looked for, as it is with the tools: it stays open.
    let key = format!("ask-{}", ask.id);
    let edits = ask.details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    let counts = change_counts(&ask.details);
    let more = !ask.details.is_empty();
    let open = more && view.read_with(cx, |this, _| this.is_open(&key, edits)).unwrap_or(edits);
    let (kept, left) = chat::count_lines(&ask.details);
    let cut = if edits { CUT_DIFF } else { MOST_DETAIL };
    let can_open = kept + left > cut;
    let all = can_open && view.read_with(cx, |this, _| this.is_open(&format!("all-{ix}"), false)).unwrap_or(false);
    let toggle = view.clone();
    let header = div()
        .id(("answered", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S2))
        .py(px(S1))
        .rounded(px(CARD))
        .text_size(px(ROW))
        .text_color(dim)
        .when(more, |this| {
            this.cursor_pointer().hover(|style| style.bg(theme.pill_hover)).on_click({
                let key = key.clone();
                move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                }
            })
        })
        .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(glyph(icon, 14.0, color)))
        .map(|header| {
            // What is asked to be let is the tool: the answer is the news.
            if ask.what == AskKind::Permission {
                header
                    .child(div().flex_none().text_color(theme.text).child(SharedString::from(said)))
                    .child(div().min_w_0().truncate().child(SharedString::from(ask.title.clone())))
            } else {
                header
                    .child(div().min_w_0().truncate().text_color(theme.text).child(SharedString::from(ask.title.clone())))
                    .child(div().flex_none().ml_auto().child(SharedString::from(said)))
            }
        })
        .when(more, |this| {
            this.child(
                div()
                    .flex_none()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .when_some(counts, |this, counts| this.child(counts_chip(counts, theme, mono)))
                    .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 12.0, theme.text_faint)),
            )
        });
    let header = named(header, move || format!("chat-answered-{ix}"));
    let words = if all { "Show less".to_string() } else { all_words(kept, left) };
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(header)
        .when(open, |this| {
            this.child(div().w_full().px(px(S2)).py(px(S1)).child(details_most(&ask.details, if all { usize::MAX } else { cut }, theme, mono)))
        })
        .children(all_control(ix, open && can_open, all, words, theme, view))
        .into_any_element()
}

/// What the agent asks: what it wants to do, and the buttons to answer with. Once it is answered it is a line.
///
/// A question that has more to say of its choices (words that go with them), or many of them, or that may take
/// more than one, shows them as rows to choose from; a few short ones are buttons. A question that may be answered
/// in words says that the field below is where.
fn ask_row(ask: &Ask, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (kind, tone) = match ask.what {
        AskKind::Permission => ("Permission", theme.warn),
        AskKind::Question => ("Question", theme.accent),
        AskKind::Plan => ("Plan", theme.accent),
    };
    if let Some(answer) = &ask.answer {
        return answered_row(ask, answer, ix, theme, mono, view, cx);
    }
    let id = ask.id;
    let shape = &ask.shape;
    let picks = view.read_with(cx, |this, _| this.picks_of(id)).unwrap_or_default();
    let as_rows = ask.what == AskKind::Question
        && (shape.multi
            || shape.notes.iter().any(|note| !note.is_empty())
            || ask.offers.len() > 3
            || ask.offers.iter().any(|offer| offer.chars().count() > 26));

    let options: AnyElement = if as_rows {
        div()
            .flex()
            .flex_col()
            .gap(px(S1))
            .children(ask.offers.iter().enumerate().map(|(at, offer)| {
                let note = shape.notes.get(at).filter(|note| !note.is_empty()).cloned();
                let chosen = picks.contains(&at);
                let recommended = shape.pick == Some(at);
                let multi = shape.multi;
                let answer = view.clone();
                let mark: AnyElement = if multi {
                    div()
                        .mt(px(1.0))
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(if chosen { tone } else { theme.text_faint })
                        .when(chosen, |this| this.bg(tone).child(glyph(assets::CHECK, 11.0, theme.on_fill)))
                        .into_any_element()
                } else {
                    div()
                        .mt(px(1.0))
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if recommended { tone } else { theme.text_faint })
                        .when(recommended, |this| this.child(div().size(px(6.0)).rounded_full().bg(tone)))
                        .into_any_element()
                };
                let option = div()
                    .id(("ask-option", id as usize * 64 + at))
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(S3))
                    .px(px(S3))
                    .py(px(S2))
                    .rounded(px(CARD))
                    .border_1()
                    .border_color(if chosen { tone.opacity(0.7) } else { theme.card_border })
                    .bg(if chosen { tone.opacity(0.12) } else { theme.chip })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.pill_hover))
                    .child(mark)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(S2))
                                    .text_size(px(ROW))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(div().min_w_0().child(SharedString::from(offer.clone())))
                                    .when(recommended, |this| {
                                        this.child(
                                            div()
                                                .flex_none()
                                                .px(px(S2))
                                                .rounded(px(S1))
                                                .bg(tone.opacity(TAG_TINT))
                                                .text_size(px(META))
                                                .text_color(legible_on(tone, tag_ground(tone, theme), theme))
                                                .child("Recommended"),
                                        )
                                    }),
                            )
                            .when_some(note, |this, note| {
                                this.child(
                                    div()
                                        .text_size(px(META))
                                        .line_height(relative(1.45))
                                        .text_color(dim(theme))
                                        .child(SharedString::from(note)),
                                )
                            }),
                    )
                    .on_click(move |_: &ClickEvent, _, cx| {
                        answer
                            .update(cx, |this, cx| {
                                if multi {
                                    this.toggle_pick(id, at, ix, cx);
                                } else {
                                    this.answer(id, Some(at), cx);
                                }
                            })
                            .ok();
                    });
                named(option, move || format!("chat-ask-{id}-{at}"))
            }))
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_wrap()
            .gap(px(S2))
            .children(ask.offers.iter().enumerate().map(|(at, offer)| {
                let lowered = offer.to_lowercase();
                let rejects = ["reject", "deny", "no", "don't", "do not", "cancel", "skip"]
                    .iter()
                    .any(|word| lowered == *word || lowered.starts_with(&format!("{word} ")));
                let answer = view.clone();
                let button = Button::new(("ask", id as usize * 64 + at))
                    .label(SharedString::from(offer.clone()))
                    .with_size(Size::Small)
                    .h(px(28.0))
                    .px(px(S3))
                    .text_size(px(ROW))
                    .font_weight(FontWeight::MEDIUM)
                    .tab_stop(false)
                    .map(|button| {
                        if rejects {
                            button.ghost()
                        } else if shape.pick == Some(at) || (shape.pick.is_none() && at == 0 && ask.what != AskKind::Question) {
                            button.primary()
                        } else {
                            button.outline()
                        }
                    })
                    .on_click(move |_: &ClickEvent, _, cx| {
                        answer.update(cx, |this, cx| this.answer(id, Some(at), cx)).ok();
                    });
                named(button, move || format!("chat-ask-{id}-{at}"))
            }))
            .into_any_element()
    };

    // What it asks: the first paragraph is the question, the others are what is to be known to answer it.
    let mut paragraphs = ask.title.split("\n\n").map(str::trim).filter(|part| !part.is_empty());
    let question = paragraphs.next().unwrap_or_default().to_string();
    let more: Vec<String> = paragraphs.map(str::to_string).collect();

    // What the card has below the choices: sending what is chosen, and letting go.
    let skip = {
        let answer = view.clone();
        named(
            Button::new(("ask-skip", id as usize))
                .label("Skip")
                .with_size(Size::Small)
                .h(px(28.0))
                .px(px(S3))
                .text_size(px(ROW))
                .outline()
                .tab_stop(false)
                .on_click(move |_: &ClickEvent, _, cx| {
                    answer.update(cx, |this, cx| this.answer(id, None, cx)).ok();
                }),
            move || format!("chat-ask-{id}-skip"),
        )
    };
    let send = shape.multi.then(|| {
        let answer = view.clone();
        let count = picks.len();
        named(
            Button::new(("ask-send", id as usize))
                .label(SharedString::from(if count == 0 { "Send".to_string() } else { format!("Send {count}") }))
                .with_size(Size::Small)
                .h(px(28.0))
                .px(px(S4))
                .text_size(px(ROW))
                .font_weight(FontWeight::MEDIUM)
                .primary()
                .tab_stop(false)
                .on_click(move |_: &ClickEvent, _, cx| {
                    answer.update(cx, |this, cx| this.submit_pick(id, None, cx)).ok();
                }),
            move || format!("chat-ask-{id}-send"),
        )
    });
    let has_choices = !ask.offers.is_empty();

    div()
        .id(("ask", ix))
        .w_full()
        .flex()
        .flex_col()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S3))
        .rounded(px(CARD))
        .bg(tone.opacity(CARD_TINT))
        .border_1()
        .border_color(theme.card_border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(S2))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(META))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(legible_on(tone, ask_ground(tone, theme), theme))
                        .child(kind),
                )
                .when_some(shape.step, |this, (at, of)| {
                    this.child(
                        div().flex_none().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(format!("{} of {of}", at + 1))),
                    )
                })
                .when_some(shape.head.clone(), |this, head| {
                    this.child(
                        div()
                            .ml_auto()
                            .max_w(px(200.0))
                            .truncate()
                            .px(px(S2))
                            .py(px(1.0))
                            .rounded(px(S1))
                            .bg(theme.card_border)
                            .text_size(px(META))
                            .text_color(dim(theme))
                            .child(SharedString::from(head)),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(S1))
                .child(
                    div()
                        .text_size(px(PROSE))
                        .line_height(relative(1.4))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(SharedString::from(question)),
                )
                .children(more.into_iter().map(|part| {
                    div()
                        .text_size(px(ROW))
                        .line_height(relative(1.45))
                        .text_color(dim(theme))
                        .child(SharedString::from(part))
                })),
        )
        .when(!ask.details.is_empty(), |this| {
            this.child(details(&ask.details, theme, mono))
        })
        .when(has_choices, |this| this.child(options))
        .when_some(shape.free.clone().filter(|_| true), |this, words| {
            this.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .text_size(px(META))
                    .text_color(dim(theme))
                    .child(glyph(assets::CHEVRON_DOWN, 12.0, theme.text_faint))
                    .child(SharedString::from(if has_choices { format!("Or write your own below \u{b7} {words}") } else { "Write the answer below".to_string() })),
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(S2))
                .children(send)
                .when(ask.what == AskKind::Question, |this| this.child(skip)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Assets;
    use gpui_kit::AssetSource as _;

    #[test]
    fn a_row_that_is_different_is_not_the_same_row() {
        let said = Item::Said("one".to_string());
        assert_eq!(signature(&said), signature(&Item::Said("one".to_string())));
        assert_ne!(signature(&said), signature(&Item::Said("one two".to_string())));
        let tool = |state, details: Vec<Detail>| Item::Tool(Tool { id: "t".into(), title: "Read".into(), kind: "read".into(), state, details, whole: Vec::new() });
        assert_ne!(signature(&tool(ToolState::Running, vec![])), signature(&tool(ToolState::Done, vec![])));
        assert_ne!(
            signature(&tool(ToolState::Done, vec![])),
            signature(&tool(ToolState::Done, vec![Detail::Output("x".into())]))
        );
        // The same words of another kind are not the same.
        assert_ne!(signature(&Item::Said("x".into())), signature(&Item::Thought("x".into())));
    }

    #[test]
    fn a_row_that_has_more_to_open_to_is_not_the_same_row_and_the_way_to_it_says_how_much_there_is() {
        let tool = |whole: Vec<Detail>| {
            Item::Tool(Tool { id: "t".into(), title: "Run".into(), kind: "execute".into(), state: ToolState::Done, details: vec![], whole })
        };
        assert_ne!(signature(&tool(vec![])), signature(&tool(vec![Detail::Output("x".into())])));
        assert_eq!(all_words(60, 0), "Show all 60 lines");
        assert_eq!(all_words(240, 4760), "Show 240 of 5000 lines");
    }

    #[test]
    fn how_a_command_ended_is_the_last_thing_a_tool_told_and_no_line_of_its_card() {
        let printed = vec![Detail::Output("boom".into()), Detail::Left(3), Detail::Output("end".into())];
        let ended = [printed.clone(), vec![Detail::Exit(2)]].concat();
        assert_eq!((exit_of(&ended), lines_of(&ended)), (Some(2), &printed[..]));
        // A command that ended with no code to tell has all that it printed in its card, and no code.
        assert_eq!((exit_of(&printed), lines_of(&printed)), (None, &printed[..]));
        let nothing: [Detail; 0] = [];
        assert_eq!((exit_of(&nothing), lines_of(&nothing)), (None, &nothing[..]));
        // A code alone is a row with an exit and a card with nothing to open.
        assert_eq!((exit_of(&[Detail::Exit(1)]), lines_of(&[Detail::Exit(1)]).len()), (Some(1), 0));
        // A row that has a code is not the row that has none.
        let tool = |details| Item::Tool(Tool { id: "t".into(), title: "Run".into(), kind: "execute".into(), state: ToolState::Done, details, whole: Vec::new() });
        assert_ne!(signature(&tool(printed)), signature(&tool(ended)));
    }

    #[test]
    fn how_long_it_took_is_said_in_the_units_that_fit() {
        assert_eq!(seconds(0), "0 s");
        assert_eq!(seconds(59), "59 s");
        assert_eq!(seconds(61), "1 min 1 s");
        assert_eq!(seconds(3600), "1 h 0 min");
        assert_eq!(seconds(3 * 3600 + 25 * 60 + 9), "3 h 25 min");
    }

    #[test]
    fn the_arrow_up_brings_back_what_was_sent_and_the_arrow_down_goes_forward_again() {
        let mut recall = Recall::default();
        assert_eq!(recall.older("", 0), None, "nothing was sent: the arrow is the editor's");
        recall.push("first");
        recall.push("second");
        recall.push("second");
        assert_eq!(recall.said, ["first", "second"], "the same twice in a row is kept once");
        // In an empty field the last message comes back, and from there the one before it; at the oldest it stays.
        assert_eq!(recall.older("", 0).as_deref(), Some("second"));
        assert_eq!(recall.older("second", 6).as_deref(), Some("first"));
        assert_eq!(recall.older("first", 5).as_deref(), Some("first"));
        // Down goes forward again, and past the last the field is empty as it was.
        assert_eq!(recall.newer("first", 5).as_deref(), Some("second"));
        assert_eq!(recall.newer("second", 6).as_deref(), Some(""));
        assert_eq!(recall.newer("", 0), None, "it is the editor's again");
        // A field with words in it is not replaced, and what was brought back and then changed is written, not brought back.
        assert_eq!(recall.older("typing", 6), None);
        assert_eq!(recall.older("   ", 3).as_deref(), Some("second"), "blank is empty");
        assert_eq!(recall.older("second and more", 15), None);
        assert_eq!(recall.newer("second and more", 15), None);
        // What was sent after goes first again.
        recall.push("third");
        assert_eq!(recall.older("", 0).as_deref(), Some("third"));
    }

    #[test]
    fn escape_leaves_what_was_brought_back_as_it_is() {
        let mut recall = Recall::default();
        recall.push("one");
        recall.push("two");
        assert!(!recall.leave(""), "nothing was brought back: Escape is not the history's");
        assert_eq!(recall.older("", 0).as_deref(), Some("two"));
        assert!(recall.leave("two"));
        assert_eq!(recall.newer("two", 3), None, "it is written now, and the arrows are the editor's");
        assert_eq!(recall.older("two", 0), None);
        assert!(!recall.leave("two"), "it was left once");
    }

    #[test]
    fn a_message_of_several_lines_is_moved_in_by_the_arrows_until_the_caret_is_at_its_edge() {
        let mut recall = Recall::default();
        recall.push("old");
        recall.push("two\nlines");
        assert_eq!(recall.older("", 0).as_deref(), Some("two\nlines"));
        // The caret is at the end, on the second line: up moves it up a line, which is the editor's.
        assert_eq!(recall.older("two\nlines", 9), None);
        // On the first line it goes on to the message before; and down from the last line goes forward.
        assert_eq!(recall.older("two\nlines", 3).as_deref(), Some("old"));
        assert_eq!(recall.newer("old", 3).as_deref(), Some("two\nlines"));
        assert_eq!(recall.newer("two\nlines", 1), None, "down from the first line moves down a line");
        assert_eq!(recall.newer("two\nlines", 9).as_deref(), Some(""));
    }

    #[test]
    fn only_a_few_dozen_messages_are_kept() {
        let mut recall = Recall::default();
        for n in 0..MOST_RECALLED + 10 {
            recall.push(&format!("message {n}"));
        }
        recall.push("  \n ");
        assert_eq!(recall.said.len(), MOST_RECALLED);
        let last = format!("message {}", MOST_RECALLED + 9);
        assert_eq!(recall.said.last(), Some(&last));
        assert_eq!(recall.said.first().map(String::as_str), Some("message 10"));
        assert_eq!(recall.older("", 0), Some(last));
    }

    #[test]
    fn the_caret_goes_to_the_end_of_what_was_brought_back() {
        assert_eq!(end_of(""), Position::new(0, 0));
        assert_eq!(end_of("ab"), Position::new(0, 2));
        assert_eq!(end_of("ab\ncd \u{e9}\u{1f600}"), Position::new(1, 5), "characters, not bytes");
        assert_eq!(end_of("a\n"), Position::new(1, 0));
    }

    #[test]
    fn text_that_is_added_to_a_draft_stands_apart_from_it_by_one_blank_line() {
        // Nothing is written: the text is all there is.
        assert_eq!(added("", "Review:\n"), "Review:\n");
        assert_eq!(added("  \n", "@src/a.rs "), "@src/a.rs ");
        // Words are written: a blank line, whatever the draft ends with of one.
        assert_eq!(added("why is it slow", "```\nx\n```\n"), "\n\n```\nx\n```\n");
        assert_eq!(added("why is it slow\n", "x"), "\nx");
        assert_eq!(added("why is it slow\n\n", "x"), "x");
        assert_eq!(added("why is it slow\n\n\n", "x"), "x");
        // What is written is what it is: a blank that ends it is not taken for a break, and nothing of it is touched.
        assert_eq!(added("why is it slow ", "x"), "\n\nx");
        let draft = "a\n\nb";
        assert_eq!(format!("{draft}{}", added(draft, "c")), "a\n\nb\n\nc");
    }

    #[test]
    fn a_picture_on_the_clipboard_is_found_and_words_are_left_to_the_field() {
        let bytes = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
        let png = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes.clone());
        assert_eq!(picture_on(&ClipboardItem::new_image(&png)), Some(Picture { bytes, extension: "png" }));
        assert_eq!(picture_on(&ClipboardItem::new_string("words".to_string())), None, "words are pasted as words");
        // What a page copies has the words and a picture of them: the words are what was meant.
        let both = ClipboardItem { entries: vec![ClipboardEntry::from("a caption".to_string()), ClipboardEntry::Image(png.clone())] };
        assert_eq!(picture_on(&both), None);
        let empty = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, Vec::new());
        assert_eq!(picture_on(&ClipboardItem::new_image(&empty)), None, "a picture of no bytes is nothing");
        let jpeg = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Jpeg, vec![1]);
        assert_eq!(picture_on(&ClipboardItem::new_image(&jpeg)).map(|picture| picture.extension), Some("jpg"));
        assert_eq!(picture_on(&ClipboardItem { entries: vec![] }), None);
    }

    #[test]
    fn a_pasted_picture_is_kept_as_a_file_that_goes_along_like_a_dropped_one() {
        let dir = std::env::temp_dir().join(format!("cursio-pasted-test-{}", std::process::id()));
        let picture = Picture { bytes: vec![0x89, b'P', b'N', b'G', 9], extension: "png" };
        let path = keep_picture(&picture, &dir).unwrap();
        assert!(path.starts_with(&dir) && path.extension().is_some_and(|extension| extension == "png"), "{path:?}");
        assert_eq!(std::fs::read(&path).unwrap(), picture.bytes);
        // The same picture is the one file, and another picture is another.
        assert_eq!(keep_picture(&picture, &dir).unwrap(), path);
        let other = Picture { bytes: vec![1, 2, 3], extension: "png" };
        assert_ne!(keep_picture(&other, &dir).unwrap(), path);
        // A file that a write that was cut short left is written again.
        std::fs::write(&path, [0x89]).unwrap();
        keep_picture(&picture, &dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), picture.bytes);
        // The folder and the file are the user's alone.
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o077, 0);
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_end_of_a_turn_that_can_be_tried_again_is_measured_again_when_it_cannot_any_more() {
        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
        log.apply(chat::Event::User { text: "go".into(), queued: false, files: vec![] });
        log.apply(chat::Event::Started);
        log.apply(chat::Event::Done { how: How::Failed, words: "failed".into(), secs: 1 });
        let row = log.retry().expect("it failed").row;
        let failed = signatures(&log, &slots(&log.items));
        // Said again, it is the turn that is at work, and what failed has no button: it is not the same row.
        log.apply(chat::Event::User { text: "go".into(), queued: false, files: vec![] });
        log.apply(chat::Event::Started);
        let after = signatures(&log, &slots(&log.items));
        assert_ne!(after[row], failed[row], "the button is gone from it");
        // Only the rows at the end that wait can be taken back.
        assert_eq!(waiting_at_end(&log), 0);
        log.apply(chat::Event::User { text: "one".into(), queued: true, files: vec![] });
        log.apply(chat::Event::User { text: "two".into(), queued: true, files: vec![] });
        assert_eq!(waiting_at_end(&log), 2);
        log.apply(chat::Event::Unqueued { at: 0 });
        assert_eq!(waiting_at_end(&log), 1);
    }

    #[test]
    fn what_is_asked_of_probes_is_named_by_what_it_is() {
        // The names that scripted runs click by are made of the ask and the offer.
        assert_eq!(format!("chat-ask-{}-{}", 3, 1), "chat-ask-3-1");
        assert_eq!(crate::probe::slug("Allow once", || "x".to_string()), "allow-once");
    }

    fn tool(id: &str, title: &str, kind: &str, state: ToolState) -> Item {
        Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state, details: Vec::new(), whole: Vec::new() })
    }

    fn user(text: &str) -> Item {
        Item::User { text: text.into(), queued: false, files: Vec::new() }
    }

    fn footer() -> Item {
        Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
    }

    fn permission(title: &str, answered: bool) -> Item {
        Item::Ask(Ask {
            id: 1,
            what: AskKind::Permission,
            title: title.into(),
            details: Vec::new(),
            offers: vec!["Allow".into()],
            shape: Default::default(),
            answer: answered.then(|| chat::Answer { label: Some("Allowed".into()), ok: true }),
        })
    }

    #[test]
    fn a_turn_of_the_agent_has_one_head_and_is_set_apart_from_the_turn_before() {
        let items = vec![user("a"), Item::Said("x".into()), tool("1", "Read", "read", ToolState::Done), Item::Said("y".into()), footer(), user("b"), Item::Said("z".into()), footer()];
        let slots = slots(&items);
        let heads: Vec<usize> = (0..items.len()).filter(|&at| slots[at].head).collect();
        assert_eq!(heads, vec![1, 6], "the first thing the agent does after the user speaks has the head, and no other");
        assert_eq!(slots[0].gap, 0.0, "the first row has nothing above it");
        assert_eq!(slots[1].gap, S4, "the head is near what was said to it");
        assert_eq!(slots[2].gap, S3);
        assert_eq!(slots[4].gap, S2, "the end of a turn is close to what it ends");
        assert_eq!(slots[5].gap, S5, "the user begins a new turn");
    }

    #[test]
    fn a_run_of_three_finished_tools_is_one_line_and_two_are_not() {
        let done = |at: usize| tool(&at.to_string(), "Read", "read", ToolState::Done);
        let two = slots(&[user("a"), done(1), done(2), Item::Said("x".into())]);
        assert!(two.iter().all(|slot| slot.shown == Shown::Plain), "two are as they are");
        let items = vec![user("a"), done(1), done(2), done(3), done(4), Item::Said("x".into())];
        let slots = slots(&items);
        assert_eq!(slots[1].shown, Shown::Run(4));
        assert!(slots[2..=4].iter().all(|slot| slot.shown == Shown::Inside(1)));
        assert_eq!(slots[3].gap, S1, "the tools in a run are a tight list");
        assert_eq!(slots[5].shown, Shown::Plain);
        assert_eq!(slots[5].gap, S3, "what is said after a run is as far from it as from any work");
        assert!(slots[1].head, "the line of the run begins the turn");
    }

    #[test]
    fn a_tool_that_waits_for_leave_or_failed_or_is_at_work_is_never_folded() {
        let done = |at: usize| tool(&at.to_string(), "Read", "read", ToolState::Done);
        for odd in [tool("x", "Run", "execute", ToolState::Failed), tool("x", "Run", "execute", ToolState::Running), tool("x", "Run", "execute", ToolState::Stopped)] {
            let slots = slots(&[done(1), done(2), odd, done(3), done(4)]);
            assert!(slots.iter().all(|slot| slot.shown == Shown::Plain), "{slots:?}");
        }
        // A tool that a question asks to let has no row: the question is its row, answered or not.
        for answered in [false, true] {
            let items = vec![done(1), done(2), tool("w", "Edit a.rs", "edit", ToolState::Done), permission("Edit a.rs", answered), done(3)];
            let slots = slots(&items);
            assert_eq!(slots[2].shown, Shown::Hidden);
            assert!(slots.iter().enumerate().all(|(at, slot)| at == 2 || slot.shown == Shown::Plain), "no run of three is made around it");
        }
        // A tool that printed something keeps its row beside the question.
        let mut printed = tool("w", "Edit a.rs", "edit", ToolState::Done);
        if let Item::Tool(tool) = &mut printed {
            tool.details.push(Detail::Output("ok".into()));
        }
        assert_eq!(slots(&[printed, permission("Edit a.rs", true)])[0].shown, Shown::Plain);
        // The question of another tool is not for it.
        let slots = slots(&[tool("w", "Edit a.rs", "edit", ToolState::Done), permission("Edit b.rs", false)]);
        assert_eq!(slots[0].shown, Shown::Plain);
    }

    #[test]
    fn a_row_that_is_set_otherwise_is_not_the_same_row() {
        let (a, b) = (vec![user("a"), Item::Said("x".into())], vec![Item::Said("x".into())]);
        let signature_of = |items: Vec<Item>| {
            let log = chat::ChatLog { items, ..Default::default() };
            let slots = slots(&log.items);
            *signatures(&log, &slots).last().unwrap()
        };
        assert_ne!(signature_of(a), signature_of(b), "the same words with a head over them are measured again");
    }

    #[test]
    fn what_a_run_did_is_said_by_the_kinds_of_its_tools() {
        assert_eq!(fold_words(&["execute", "execute", "read", "execute", "read", "execute"]), "Ran 4 commands, read 2 files");
        assert_eq!(fold_words(&["edit", "move", "delete"]), "Changed 3 files");
        assert_eq!(fold_words(&["search", "fetch", "think", "other", "mcp"]), "Searched 1 time, fetched 1 page, thought 1 time, used 2 other tools");
        assert_eq!(fold_words(&[]), "");
    }

    #[test]
    fn a_tool_has_the_picture_of_its_kind() {
        for kind in ["execute", "read", "edit", "delete", "move", "search", "fetch", "think", "other", "", "anything else"] {
            assert!(Assets.load(kind_icon(kind)).unwrap().is_some(), "{kind}");
        }
        assert_ne!(kind_icon("execute"), kind_icon("read"));
        assert_eq!(kind_icon("edit"), kind_icon("delete"));
        assert_eq!(kind_icon("other"), kind_icon("something new"));
    }

    #[test]
    fn what_the_agent_said_in_a_turn_is_copied_from_the_end_of_it() {
        let items = vec![user("a"), Item::Said("one".into()), footer(), user("b"), Item::Said("two".into()), tool("1", "Read", "read", ToolState::Done), Item::Said("three".into()), footer()];
        assert_eq!(turn_answer(&items, 2), Some((1, "one".to_string())));
        assert_eq!(turn_answer(&items, 7), Some((6, "two\n\nthree".to_string())), "the button is named by the last of the messages");
        assert_eq!(turn_answer(&[user("a"), footer()], 1), None, "a turn that said nothing has nothing to copy");
    }

    #[test]
    fn what_a_tool_took_is_noted_when_it_is_seen_and_kept() {
        let mut took = HashMap::new();
        let running = [user("a"), tool("1", "Run", "execute", ToolState::Running)];
        note_times(&mut took, &running);
        assert!(took.get(&1).is_some_and(|took| took.took.is_none()), "it is at work");
        let done = [user("a"), tool("1", "Run", "execute", ToolState::Done)];
        note_times(&mut took, &done);
        let fixed = took[&1].took.expect("it stopped");
        note_times(&mut took, &done);
        assert_eq!(took[&1].took, Some(fixed), "a time that was taken stays");
        // A tool that was never seen at work has none, and neither has another that comes to its place.
        let mut other = HashMap::new();
        note_times(&mut other, &done);
        assert!(other.is_empty());
        note_times(&mut took, &[user("a"), tool("2", "Run", "execute", ToolState::Done)]);
        assert!(took.is_empty(), "the times of a conversation that went are not lent to the next");
    }

    #[test]
    fn how_long_a_tool_took_is_said_in_few_words() {
        assert_eq!(took_words(Duration::from_millis(300)), "<1 s");
        assert_eq!(took_words(Duration::from_millis(2340)), "2.3 s");
        assert_eq!(took_words(Duration::from_secs(12)), "12 s");
        assert_eq!(took_words(Duration::from_secs(75)), "1 min 15 s");
    }

    #[test]
    fn contrast_is_counted_as_the_web_counts_it() {
        let (black, white) = (gpui_kit::black(), gpui_kit::white());
        assert!((contrast(black, white) - 21.0).abs() < 0.01);
        assert!((contrast(white, white) - 1.0).abs() < 0.001);
        assert!((contrast(white, black) - contrast(black, white)).abs() < 0.001, "it does not matter which is the ink");
        // Ink that lets the ground through is read on what it comes to.
        assert!(contrast(black.opacity(0.5), white) < contrast(black, white));
    }

    #[test]
    fn the_words_of_the_conversation_can_be_read_on_its_pane_in_both_themes() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            assert!(contrast(theme.text, pane(theme)) >= READABLE, "{appearance:?}: text");
            assert!(contrast(dim(theme), pane(theme)) >= READABLE, "{appearance:?}: the quiet words");
            assert!(contrast(legible(theme.accent, theme), pane(theme)) >= READABLE, "{appearance:?}: a word in the accent");
        }
        // What does not pass is not used for words: the text is taken where the dim one would not do.
        let theme = Theme::new(Appearance::Light);
        assert_eq!(legible(gpui_kit::rgb(0xd0d0d0).into(), theme), theme.text);
    }

    #[test]
    fn a_colour_that_carries_words_is_deepened_only_as_far_as_its_ground_asks() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            // What stands behind the head of a card that asks, the tag of one of its choices, the field, and the pane.
            for tone in [theme.accent, theme.warn] {
                let (card, tag) = (ask_ground(tone, theme), tag_ground(tone, theme));
                assert!(contrast(legible_on(tone, card, theme), card) >= READABLE, "{appearance:?}: the head of a card");
                assert!(contrast(legible_on(tone, tag, theme), tag) >= READABLE, "{appearance:?}: the tag of a choice");
            }
            for ink in [theme.danger, theme.ok, theme.warn] {
                let field = field_ground(theme);
                assert!(contrast(legible_on(ink, field, theme), field) >= READABLE, "{appearance:?}: on the field");
            }
            assert!(contrast(red(theme), pane(theme)) >= READABLE, "{appearance:?}: the red of a failure");
            assert!(contrast(green(theme), pane(theme)) >= READABLE, "{appearance:?}: the green of a change");
        }
        // What can be read already is left as it is; what cannot is moved off its own colour, and then can.
        let dark = Theme::new(Appearance::Dark);
        assert_eq!(legible_on(dark.accent, pane(dark), dark), dark.accent);
        let light = Theme::new(Appearance::Light);
        let card = ask_ground(light.accent, light);
        assert!(contrast(light.accent, card) < READABLE, "the accent on a tinted card is what the light theme gets wrong");
        let moved = legible_on(light.accent, card, light);
        assert_ne!(moved, light.accent);
        assert!(contrast(moved, card) >= READABLE);
    }

    #[test]
    fn a_fill_that_lets_some_of_the_ground_through_comes_to_a_colour_between_them() {
        let (ground, top): (gpui_kit::Hsla, gpui_kit::Hsla) = (gpui_kit::rgb(0x202020).into(), gpui_kit::rgb(0xe0e0e0).into());
        let red = |colour: gpui_kit::Hsla| colour.to_rgb().r;
        assert!((red(over(top, ground)) - red(top)).abs() < 0.001, "nothing lets through: it is the fill");
        assert!((red(over(top.opacity(0.0), ground)) - red(ground)).abs() < 0.001, "all lets through: it is the ground");
        let half = red(over(top.opacity(0.5), ground));
        assert!(red(ground) < half && half < red(top));
    }
}

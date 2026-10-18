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
use crate::actions::{FindNext, FindPrevious, OfferAccept, OfferClose, OfferDown, OfferUp, OpenFind};
use crate::activity;
use crate::assets;
use crate::chat::{self, Ask, AskKind, How, Item, Tool, ToolState};
use crate::chat_msgs::{self, Action};
use crate::chat_offer::{self, Kind as OfferKind, Offer};
use crate::chat_options;
use crate::chat_states::{self, States, Way};
use crate::chat_tools;
use crate::design::{self, Surface as _, Tone};
use crate::field::{Field, FieldEvent};
use crate::highlight;
use crate::probe::{forget_named, named};
use crate::terminal::Terminal;
use crate::theme::{Appearance, Theme, mix};
use crate::widgets::{self, round_button};
use crate::workspace::glyph;
use gpui_kit::component::attachment::{Attachment, AttachmentContent, AttachmentDescription, AttachmentMedia, AttachmentTitle};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::input::{Escape, InputEvent, MoveDown, MoveUp, Paste, Position, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::shimmer::ShimmerText;
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::component::{Icon, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    Anchor, AnyElement, App, AppContext as _, ClickEvent, ClipboardEntry, ClipboardItem, Context, Div, Entity, EntityInputHandler as _, EventEmitter, ExternalPaths, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, PathPromptOptions, Render, SharedString, StatefulInteractiveElement, Styled,
    HighlightStyle, StyleRefinement, StyledText, Subscription, WeakEntity, Window, div, relative, rems,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod ask_card;
mod ask_dock;
mod context;
mod cursor;
mod edit_box;
mod family_bar;
mod feed_bar;
mod field;
mod find;
mod glide;
mod govern;
mod handoff_bar;
mod mermaid;
mod model_search;
mod motion;
mod notes;
mod omp_settings;
mod pictures;
mod rest;
mod rich;
mod selection;
mod slash;
mod slots;
mod strip;
mod turn;
mod undo;
mod unread;
mod user_box;
pub(crate) mod visual;
// These tests run in GPUI's test context, which the kit has only with its test support: the offscreen shape.
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod queue_tests;

// The scale that the conversation is set on. Every room between rows, every padding and every gap is one of these five steps, so
// that the rhythm is the same wherever it is looked at: a tight list (S1), the gap inside a row (S2), the gap between the rows of a
// turn (S3), the margin of the column (S4) and the gap between turns (S5). Sizes and radii are chosen once, here, for the same reason.
const S1: f32 = 4.0;
const S2: f32 = 8.0;
const S3: f32 = 12.0;
const S4: f32 = 16.0;
const S5: f32 = 24.0;
/// The widest the column of the conversation is (Cursor's 780): a pane that is wider than this keeps the column in its middle instead
/// of stretching the lines. A pane that is narrower has all of it.
const COLUMN: f32 = 780.0;
/// How big what is said is, and how far apart its lines are (a multiple of its size): Cursor's 13 points and 1.5.
const PROSE: f32 = 13.0;
const PROSE_LINE: f32 = 1.5;
/// How big code and what a tool printed are: in the mono font, a little under the prose.
const CODE: f32 = 12.0;
/// How big the title of a row of what the agent did is, and the small print under and beside the rows.
const ROW: f32 = 12.0;
const META: f32 = 11.0;
/// The radius of every card (a tool's lines, a plan, a question, a bubble, the field), and the height of the pill, which is the one
/// shape of what is small (a chip, a status, a count).
const CARD: f32 = 10.0;
const PILL: f32 = 24.0;
/// The height of a chip in the strip under the field, and of what is small beside it. The controls of the bar in the card are
/// `slots::HEIGHT`, the Send button's.
const CHIP: f32 = 26.0;
/// The widest the name of the computer is in the chip of the strip under the field: a longer name is cut, and the menu has all of it.
const COMPUTER_MAX: f32 = 140.0;
/// How many characters of the note under a value the menu of a setting shows: it is one line in a menu that is 320 points wide at most.
/// (The menus of the model and of the mode do not cut a note: they wrap it or have it as a tooltip.)
const MENU_NOTE_WORDS: usize = 42;
/// How high a row of one line is in a menu: what the kit gives every row. A row of a menu that Cursio draws is at least this high, so that
/// a line is a line whatever is said of it, and a script or a test reads the height of a row as the number of lines it has.
const MENU_ROW: f32 = 26.0;
/// How big the name of a value is in a menu (a model, a level, a mode), and the line it is set on where a second line stands under it.
const MENU_WORDS: f32 = 12.5;
const MENU_WORDS_LINE: f32 = 18.0;
/// How high a line of the small print of a menu is: given, so that how tall a note is says how many lines it has.
const MENU_SMALL_LINE: f32 = 15.0;
/// How wide the menu of the model is: it holds the longest of the names of models that agents have, and no more.
const MODEL_MENU_MIN: f32 = 260.0;
const MODEL_MENU_MAX: f32 = 340.0;
/// How wide the menu of the mode is: as wide as the longest note of the seven agents (85 characters, omp's Plan) needs for two lines in
/// a font as wide as the one the window tests are drawn in (every character 0.6 of its size), with some room to spare: 340 was two
/// points short of two lines for it there. A real font is narrower than that, and the note has more room still.
const MODE_MENU_MIN: f32 = 260.0;
const MODE_MENU_MAX: f32 = 352.0;
/// What the padding of a row and the place of its check take of the width of a menu: a line of words is told how wide it may be (a
/// menu is as wide as its widest row, and a row that is told nothing is as wide as its words are long).
const MENU_ROW_AROUND: f32 = 44.0;
/// The dot of a mode, and how wide its note may be: what is left of the menu when the padding, the dot and its gap are taken.
const MODE_DOT: f32 = 6.0;
const MODE_NOTE_MAX: f32 = MODE_MENU_MAX - MENU_ROW_AROUND - MODE_DOT - S2;
/// The marker of a chip of an option that is on, or of a mode that edits without asking: the size of the dot of a mode in its menu.
const CHIP_MARK: f32 = MODE_DOT;
/// How many characters of the command that failed its suggestion shows (the one line it begins with), and the most that a chip of a
/// suggestion is wide: a longer one is cut in its words, and the cross at its end is never pushed out.
const SUGGESTION_COMMAND: usize = 26;
const SUGGESTION_MAX: f32 = 380.0;
/// The switch of a row of a menu, as wide and as high as the small switch that Settings draws, and how far its thumb is from its edge.
const SWITCH_W: f32 = 28.0;
const SWITCH_H: f32 = 16.0;
const SWITCH_INSET: f32 = 2.0;
/// How wide a menu of an option is at the most: what it says of the option, under its name, is as wide as that leaves.
const OTHER_MENU_MAX: f32 = 320.0;
/// The brain that follows the name of a model that thinks (one of the pictures a mark can have, as the shield is), and how big it is.
const BRAIN: &str = "cursio/mark-brain.svg";
const BRAIN_SIZE: f32 = 13.0;
/// The height of the bar of the find (Command-F) that is set over the conversation.
const FIND_BAR: f32 = 34.0;
/// The shield that says how freely the agent acts (one of the pictures a mark can have).
const SHIELD: &str = "cursio/mark-shield.svg";
/// How many lines of a change are shown before the way to all of them.
const CUT_DIFF: usize = 12;
/// The room above the first row of the list for the drawer of to-dos, which is docked there over the list and is as high as its head when it is shut.
const TODOS_ROOM: f32 = 40.0;
/// The most rows of the card of what a turn changed that are shown, once the person has asked for them all: the rest are counted.
const MOST_EDITED: usize = 100;
/// The most lines of what a step printed that are shown.
const MOST_DETAIL: usize = 48;
/// The most files that go along with one message.
const MOST_FILES: usize = 8;
/// What the chat says when something the user did could not be said to the agent, and why (see `ChatView::tell`).
const NOT_SENT_RECONNECTING: &str = "not sent: reconnecting";
const NOT_SENT_SIGNING_IN: &str = "not sent: signing in";
const NOT_SENT_TOO_LONG: &str = "not sent: too long";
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
    /// How many lines it has, when it is a text that is small enough to have been counted when it was attached: the weight that it adds
    /// to the message, said on its card.
    lines: Option<usize>,
    /// What it stands for when it is not a file of the project but what an `@` mention read for the message (the changes, the terminal,
    /// a page): it is shown as a pill with its name, and it is the file that goes along.
    pill: Option<context::Pill>,
}

/// The most of a file that is read to count its lines when it is attached: a file that is longer is said by its size alone.
const COUNT_LINES_UP_TO: u64 = 1 << 20;

/// How many lines a text has, as an editor counts them (a last line that has no end still counts), or none when what is given is not a
/// text: a NUL among its first bytes is how a file is told from a picture or a program.
fn lines_in(bytes: &[u8]) -> Option<usize> {
    if bytes[..bytes.len().min(8192)].contains(&0) {
        return None;
    }
    let ends = bytes.iter().filter(|&&byte| byte == b'\n').count();
    Some(ends + usize::from(bytes.last().is_some_and(|&last| last != b'\n')))
}

/// The lines of the file at `path`, which is `size` bytes long, when it is worth counting them (a text that is not too long).
fn count_lines(path: &Path, size: u64) -> Option<usize> {
    if size == 0 || size > COUNT_LINES_UP_TO {
        return None;
    }
    lines_in(&std::fs::read(path).ok()?)
}

/// How many of the messages that were sent the arrow up can bring back.
const MOST_RECALLED: usize = 40;

/// The messages that were sent in this chat, oldest first, and which of them the field holds because the arrows brought it
/// back. It lives as long as the conversation is shown, and is kept apart from what the agent was told: a message that was
/// taken back out of the queue was sent all the same, and comes back to be written again.
#[derive(Default, Clone)]
pub(crate) struct Recall {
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

static SESSION_DRAFT_CLAIMS: std::sync::Mutex<Vec<(String, u32, WeakEntity<Terminal>)>> = std::sync::Mutex::new(Vec::new());

/// Claims `key` for `pane_id` unless another live Thread already holds that session key and this pane is a fresh (unresumed)
/// Thread whose stand-in returned a duplicate session id.
fn claim_session_draft_key(key: &str, pane_id: u32, is_resumed: bool, terminal: &Entity<Terminal>, cx: &App) -> bool {
    let mut claims = SESSION_DRAFT_CLAIMS.lock().unwrap_or_else(|e| e.into_inner());
    claims.retain(|(_, _, weak)| {
        weak.upgrade().is_some_and(|other| {
            let t = other.read(cx);
            !t.lost && t.exited.is_none() && t.chat().is_some_and(|log| !log.over)
        })
    });
    if !is_resumed && claims.iter().any(|(k, owner_id, _)| k == key && *owner_id != pane_id) {
        return false;
    }
    if is_resumed {
        claims.retain(|(k, owner_id, _)| k != key || *owner_id == pane_id);
    }
    if !claims.iter().any(|(k, owner_id, _)| k == key && *owner_id == pane_id) {
        claims.push((key.to_string(), pane_id, terminal.downgrade()));
    }
    true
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

/// The picture before a row of the offers: what kind of thing it is, as the pill of a mention shows it.
fn offer_icon(offer: &Offer) -> &'static str {
    match offer {
        Offer::Command(_) => assets::COMMAND,
        Offer::Skill(_) => assets::ZAP,
        Offer::OmpSettings => assets::SETTINGS,
        Offer::File(_) => assets::FILE,
        Offer::Folder(_) => assets::FOLDER,
        Offer::Context(chat_offer::Context::Terminal) => assets::PROMPT,
        Offer::Context(_) => assets::GIT_BRANCH,
        Offer::Url(_) => assets::GLOBE,
        Offer::Symbol(_) => assets::FILE_CODE,
        Offer::Hint(hint) => match hint.word {
            "folder:" => assets::FOLDER,
            "symbol:" => assets::FILE_CODE,
            _ => assets::GLOBE,
        },
        Offer::Builtin(_) | Offer::Pick(_) => assets::COMMAND,
        Offer::TerminalOnly(_) => assets::PROMPT,
    }
}

/// The files or folders that were copied in the Finder, when that is what is on the clipboard: their paths, whatever the clipboard says
/// beside them (the Finder puts their names there as words, which are not what the person means).
fn paths_on(item: &ClipboardItem) -> Option<Vec<PathBuf>> {
    item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::ExternalPaths(paths) if !paths.paths().is_empty() => Some(paths.paths().to_vec()),
        _ => None,
    })
}

/// What a paste puts on the quick-entry bar when the clipboard holds files or a picture: the files that were copied in the Finder, or a
/// copied picture kept as a file among the pasted ones. None where it holds neither, and the field pastes words as it does.
pub(crate) fn files_on(item: &ClipboardItem) -> Option<Vec<PathBuf>> {
    if let Some(paths) = paths_on(item) {
        return Some(paths);
    }
    let picture = picture_on(item)?;
    keep_picture(&picture, &pasted_dir()).ok().map(|path| vec![path])
}

/// Paths as words of a message, as a paste of them is: one after the other with a space between, a path that has a space in it in quotes.
pub(crate) fn path_words(paths: &[PathBuf]) -> String {
    let words: Vec<String> = paths
        .iter()
        .map(|path| {
            let text = path.to_string_lossy();
            if text.contains(char::is_whitespace) { format!("\"{text}\"") } else { text.into_owned() }
        })
        .collect();
    words.join(" ")
}

/// Whether the file is a picture, as the agents that take pictures are given one: by its ending.
pub(crate) fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|extension| matches!(extension.to_string_lossy().to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp"))
}

/// Why a file is not attached, when it is not: it is over the most that goes with any message, or it is a picture (`picture` is set only
/// where the agent takes none, which the window knows from `Event::Takes`). None when it is to go.
fn refusal_words(name: &str, size: u64, picture: bool, who: &str) -> Option<String> {
    if size > chat::MOST_FILE {
        Some(format!("{name} is larger than {} MB, so it was not attached", chat::MOST_FILE >> 20))
    } else if picture {
        let who = if who.is_empty() { "The agent" } else { who };
        Some(format!("{who} takes no pictures, so {name} was not attached"))
    } else {
        None
    }
}

/// What shows over the chip of a picture while the pointer rests on it: the picture, larger than the chip can show it, and under it the
/// name of its file where the chip calls it something else (a pasted picture is `Pasted image`).
struct PicturePreview {
    path: PathBuf,
    caption: Option<String>,
    theme: Theme,
}

impl Render for PicturePreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::{ObjectFit, StyledImage as _, img};
        // The gap from the pointer is part of what a tooltip is given (see `widgets::Tip`).
        div().p(px(12.0)).child(
            div()
                .p(px(S1))
                .rounded(px(CARD))
                .tone(&self.theme, Tone::Floating)
                .child(img(self.path.clone()).w(px(280.0)).h(px(200.0)).rounded(px(S2)).object_fit(ObjectFit::Contain))
                .children(self.caption.clone().map(|name| {
                    named(
                        div().w(px(280.0)).pt(px(S1)).truncate().text_size(px(META)).text_color(dim(self.theme)).child(SharedString::from(name)),
                        || "chat-picture-name".to_string(),
                    )
                })),
        )
    }
}

/// The tooltip of a picture's chip: the picture itself, and the name of its file where the chip calls it something else (see `PicturePreview`).
fn picture_tip(path: PathBuf, caption: Option<String>, theme: Theme) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static {
    move |_, cx| {
        let (path, caption) = (path.clone(), caption.clone());
        cx.new(|_| PicturePreview { path, caption, theme }).into()
    }
}

/// Where the pictures that were pasted are kept: among the temporary files of the user, which the system clears in time.
fn pasted_dir() -> PathBuf {
    std::env::temp_dir().join("cursio-pasted")
}

/// Where what an `@` mention read (the changes, the terminal, a page) is kept, the same way.
fn context_dir() -> PathBuf {
    std::env::temp_dir().join("cursio-context")
}

/// A pasted picture as a file in `dir`, which is what goes along with a message (and what a dropped picture already is).
/// It is named by what it is made of, so that the same picture pasted twice is the one file, and is private to the user:
/// a screenshot is not for others to read. A file of that name that is not whole (a write that was cut short) is written again.
/// Among the temporary files, where everyone can write, another user can make the folder first: one that is not the user's own or
/// that others can write in is refused, before anything is read from it or written in it.
fn keep_picture(picture: &Picture, dir: &Path) -> std::io::Result<PathBuf> {
    keep_file(&picture.bytes, "pasted", picture.extension, dir)
}

/// Whether this file is a picture that was pasted into the field (`keep_picture`): it is in the folder of those, under the name that the
/// window made for it.
fn is_pasted(path: &str, dir: &Path) -> bool {
    let path = Path::new(path);
    path.parent() == Some(dir) && path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with("pasted-"))
}

/// What each file of one message is called on its card where it is a picture that was pasted. The window made its name from what the
/// picture is made of (`pasted-49bc0fdce6a1.png`), which says nothing to the one who pasted it: the card says `Pasted image`, and
/// `Pasted image 2`, `Pasted image 3` for the ones after the first, in the order they stand, so that the first keeps its name when
/// another comes. Every other file is none: it is called by the name it has. The tooltip of the picture says the real one (`with_preview`).
fn pasted_names(paths: &[&str], dir: &Path) -> Vec<Option<String>> {
    let mut seen = 0;
    paths
        .iter()
        .map(|path| {
            is_pasted(path, dir).then(|| {
                seen += 1;
                if seen == 1 { "Pasted image".to_string() } else { format!("Pasted image {seen}") }
            })
        })
        .collect()
}

/// What goes along with a message as a file in `dir`, named `stem-` and what it is made of: see `keep_picture`, which is this for
/// a picture, and is the way of every file that the window makes for a message.
fn keep_file(bytes: &[u8], stem: &str, extension: &str, dir: &Path) -> std::io::Result<PathBuf> {
    use std::io::Write as _;
    use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let folder = std::fs::symlink_metadata(dir)?;
    // SAFETY: geteuid takes nothing and cannot fail.
    if !folder.is_dir() || folder.uid() != unsafe { libc::geteuid() } || folder.mode() & 0o077 != 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "the folder for pasted pictures is not the user's alone"));
    }
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let path = dir.join(format!("{stem}-{:012x}.{extension}", hasher.finish() & 0xffff_ffff_ffff));
    if std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() == bytes.len() as u64) {
        return Ok(path);
    }
    let _ = std::fs::remove_file(&path);
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?.write_all(bytes)?;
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
    /// The card at the end of a turn that changed files was asked to show the changes (the list of them, which the window has).
    Review,
    /// A message's `Fork from here` button (`msg-fork-{ix}`): branch a new chat pane seeded up to turn `ix`.
    ForkFrom(usize),
    /// The strip under the field asked for the checkpoints of the project the session works in (the window lists them).
    Checkpoints,
    /// Open a localhost / preview URL in the built-in Browser dock.
    OpenBrowser(String),
    /// The path on a row of a tool (a file that was read or changed) was pressed: show that file in the window's Files.
    OpenFile(PathBuf),
    /// Restart the conversation in-place as a fresh session of the same agent, seeded with the turns before `keep` (`say` is `None`
    /// for the arrow, which puts the message in the field, and `Some((words, files))` for an inline edit's Send).
    RestartFrom { keep: usize, say: Option<(String, Vec<String>)> },
    /// Open, on a row of the roster of the panes this chat started (`family_bar`): go to that pane.
    FamilyOpen(u32),
    /// Stop, on a row of that roster: interrupt that pane.
    FamilyStop(u32),
    /// An answer written under the row of a pane of that roster that asks: type it into that pane.
    FamilyAnswer(u32, String),
    /// A button that a plugin put in the footer was pressed (see `ComposerAction`): the window runs the plugin's command for this pane.
    PluginAction { plugin: String, action: String },
    /// `Resume thread` in the band of a conversation whose program ended (see `chat_states::ended`): the same agent is started again in
    /// this pane, going back to the session given (none: a new conversation begins in the same place).
    ResumeThread(Option<String>),
}

impl EventEmitter<ChatEvent> for ChatView {}

/// A button that a plugin put in the footer of the composer, as the window tells the chat of it: whose it is, what it is called, and
/// which picture. A press is `ChatEvent::PluginAction`; what the plugin answers with can be words put in the field (`add_text`), and
/// nothing is ever sent for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerAction {
    pub plugin: String,
    /// The name of the plugin, which the tooltip and the overflow's line say the button is whose.
    pub plugin_name: String,
    pub action: String,
    pub title: String,
    pub icon: &'static str,
    /// What the scripts call the button: `composer-plugin-ID-ACTION`.
    pub probe: String,
}

/// How the button that sends or stops got to be as it is: whether it is lit and whether it stops now, whether it was lit before the last
/// change, and how many changes there were. Each change begins its own animation (see `widgets::eased`), which has to know where the
/// fill came from while it lasts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Morph {
    now: (bool, bool),
    from_lit: bool,
    epoch: u32,
}

impl Morph {
    /// The button as it is drawn now: it is a change from the last look when `lit` or `stopping` is not what it was.
    fn look(self, lit: bool, stopping: bool) -> Morph {
        if (lit, stopping) == self.now {
            return self;
        }
        Morph { now: (lit, stopping), from_lit: self.now.0, epoch: self.epoch + 1 }
    }
}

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
    /// The rows of the list from `from` on: which item and block each is of, and what tells it from what it was.
    rows: Vec<RowEntry>,
    /// Cached blocks of `Item::Said(text)` by item index, so cutting into blocks and allocating `SharedString`s runs only for changed blocks.
    said_blocks: RefCell<HashMap<usize, CachedSaid>>,
    sigs: Vec<u64>,
    /// How many of the last rows were messages that wait their turn, when it was last looked at: only those can be taken back.
    waiting: usize,
    /// How each item is set among the others, when it was last looked at (see `slots`).
    slots: Vec<Slot>,
    /// From which rows the head of the agent is wanted on the next turn of the agent (see `slots`): the conversation was there before
    /// this window began to show it, or the agent in the pane was another.
    heads: Vec<usize>,
    /// Whom the conversation was with when it was last looked at, to see that it is somebody else now.
    who: String,
    /// Whether something was said from here since the conversation began: when there is a turn of the agent that nobody here asked for,
    /// it is a conversation that was taken up again.
    spoke: bool,
    /// How long the tools took that were seen at work, by their place among the items.
    took: HashMap<usize, Took>,
    /// How the calls belong to each other (the calls of child agents are in the call that began the child), when it was last looked at.
    tree: chat_tools::Tree,
    /// Whether the plan over the field is open to its steps: of this conversation, for as long as it is shown.
    strip_open: bool,
    /// How many messages the agent wrote while the reader was away from the end of the conversation.
    unread: usize,
    /// How much of the conversation was told when it was last looked at.
    told: u64,
    /// The steps whose details are shown against what is usual for them, and the thoughts that are open.
    flipped: HashSet<String>,
    /// What opens and shuts, as each was when it was last looked at: a change that is seen as it comes is a move, and moves for a moment
    /// (see `motion::Disclosures`). A cell, as the rows look at it while they are built and have the view by `&`.
    moves: RefCell<motion::Disclosures>,
    /// What the body of each thought is going through as the thought ends: it folds to its first line and then goes (see `motion::Folds`).
    thoughts: RefCell<motion::Folds>,
    /// The lines of the queue as they were at the last draw of the strip, and those that left since (see `motion::Queue`).
    queue_moves: RefCell<motion::Queue>,
    /// The lines of work that the user opened or shut, by the place of their first row: what they chose, which is what stays when the
    /// turn is over and the work would be shut (see `Slot::shut`).
    folds: HashMap<usize, bool>,
    /// When the end of a turn was seen to come, by its place among the items: the time of day that is said under the answer. The
    /// turns that were there before the window showed the conversation have none.
    stamps: HashMap<usize, SystemTime>,
    /// The rows that came a moment ago, by their place: what each was when it came, and when. They fade in, once, and only where motion
    /// is wanted (see `note_arrivals`).
    arrived: HashMap<usize, (u64, Instant)>,
    /// Whether there is nothing written yet.
    empty: bool,
    /// Whether the ring was shown round the field (it has the keyboard, and the keyboard is what was used last: `field::ring_shown`), and
    /// how many times that changed: the ring fades from one state to the other, once for each change (see `widgets::eased`). The same
    /// for the send button, which is lit when there is something to send.
    ring: (bool, u32),
    morph: Morph,
    /// What the field says when nothing is written: whom it speaks to, or what it is wanted for.
    says: String,
    /// The card that asks, over the field: what the user did in it so far, where the keyboard is when it is in it, and its field (see
    /// `ask_dock`).
    ask: ask_dock::AskState,
    /// The files that go along with the message that is being written.
    files: Vec<Attached>,
    /// The messages that were sent here, for the arrow up to bring back.
    recall: Recall,
    /// Whether the agent is on this computer, where the files are: a file is sent as where it is.
    local: bool,
    /// What the computer is called that the agent is on, as the settings name it, when it is not this one (the window says so with
    /// `set_machine`): the strip under the field names it.
    machine: Option<String>,
    /// What is offered for the word that is being written, if there is a word to complete.
    offering: Option<Offering>,
    /// The sheet of omp's settings over this thread, while it is open (see `omp_settings`).
    omp_sheet: Option<omp_settings::Open>,
    /// Pictures that were not attached because the agent takes none (see `Event::Takes`): each is offered as a path instead, as a pill
    /// over the field, until it is taken, or the message is sent.
    path_offers: Vec<String>,
    /// What is shown while the conversation goes back to a session, and when it cannot (see `chat_states`).
    states: Entity<States>,
    /// The files of the project of the agent, by their paths from where it works: asked for at the first `@`.
    index: Option<Arc<Vec<String>>>,
    /// Where the files in `index` are, and where they are being looked for.
    indexed_for: Option<PathBuf>,
    indexing_for: Option<PathBuf>,
    /// What the composer learnt for its `@` and `/` words besides the files: folders, symbols, skills, and what is being read for a pill.
    mentions: context::Mentions,
    /// What the user gave leave to for the rest of this session ("Always allow"): the kinds of call, as `govern::category` words them. A
    /// permission of one of these kinds is answered as soon as it arrives. The window keeps it, not the agent: it is gone with the chat.
    session_allowed_tools: HashSet<String>,
    /// What was answered without the user, and what the user accepted into the plan (see `govern`).
    govern: govern::State,
    /// How much of the conversation a hand-off or a fork carries, and the changes that go with it (see `handoff_bar`).
    handoff: handoff_bar::State,
    /// The first item that is built into a row. In a very long conversation the ones before it are left out until the reader asks for
    /// them (see `chat_msgs::first_from`), so that a conversation of thousands of items costs what its last rows cost. 0 is all of it.
    from: usize,
    /// The reader asked for earlier rows, or a jump went to one: the first built item stays where it is while the conversation grows,
    /// where otherwise the rows at the top are let go as the end moves on (see `sync`).
    widened: bool,
    /// The message that was copied a moment ago, and when: its button says so for a while (see `COPIED`).
    copied: Option<(usize, Instant)>,
    /// Where the keyboard is when it is in the buttons under a message, by the row: made when the row is first drawn and kept, because
    /// a place for the keyboard that is made again each frame is never where the keyboard was.
    strips: RefCell<HashMap<usize, FocusHandle>>,
    /// The sheet over the conversation in which a turn is taken back, while there is one (see `undo`), and how many were opened, to tell
    /// a reading that comes for a sheet that was shut since from the one that is wanted.
    undo: Option<undo::Undoing>,
    undid: u64,
    /// Per-hunk accept/reject decisions (`(tool_id, hunk_index) -> HunkState`).
    hunk_states: HashMap<(String, usize), chat_tools::HunkState>,
    /// Footer indices of turns whose changes were marked `Keep All` or reverted.
    kept_turns: HashMap<usize, chat_tools::HunkState>,
    /// Pending confirmation pill when `Revert to here` encounters dirty files that would conflict (`(ix, keep, conflicts)`).
    revert_confirm: Option<(usize, usize, Vec<String>)>,
    /// The question under a message whose revert was asked for, while what putting the files back would change is read and until the person
    /// answers (see `begin_revert`); and how many were asked, to tell a reading that comes for a question that was let go of since.
    revert_ask: Option<RevertAsk>,
    revert_asks: u64,
    /// His message that is being edited where it stands, while there is one (see `edit_box`).
    editing: Option<Edit>,
    /// Unsent edits of earlier user messages (`ix -> SavedEdit`), kept when an edit box is closed after a change.
    edit_drafts: std::collections::BTreeMap<usize, crate::scrollsave::SavedEdit>,
    /// Message index whose edit box should be reopened as soon as its row is loaded and editable.
    pending_open_edit: Option<usize>,
    /// Context file paths suggested as small quiet chips above the composer before they are attached.
    pub suggested_files: Vec<String>,
    /// Recent failed command `(command, exit_code)` suggested as a small quiet chip above the composer.
    pub suggested_error: Option<FailedRun>,
    /// Suggestions that were already accepted or dismissed in this session.
    dismissed_suggestions: HashSet<String>,
    /// Whether the `ChatLog.todos` Phases & Todos drawer above the composer is expanded.
    todos_open: bool,
    /// Whether the `ChatLog.subagents` Roster popover/bar above the composer is expanded.
    subagents_open: bool,
    /// Subagent ids that the user explicitly cancelled from the roster bar.
    cancelled_subagents: HashSet<String>,
    /// The roster of the panes that this chat started (see `family_bar`).
    family: family_bar::Roster,
    /// The feed of what those panes did, when this chat's agent is a manager (see `feed_bar`).
    feed: feed_bar::Strip,
    /// Cached `(cwd, branch)` for `header_bar` so rendering does not hit the filesystem on every frame.
    cached_branch: Option<(String, Option<String>)>,
    /// Cached `(items_len, mcp_servers)` for `header_bar` so rendering only scans new items.
    cached_mcp_servers: (usize, Vec<String>),
    /// What the chat is given of Cursio's own tools, in words for the tip of the pill under the field; none where it is given none. Read from
    /// the config when the chat is made: a chat that runs keeps the tools it began with.
    tools: Option<String>,
    /// What the pills over the field know of the changes of the conversation (see `cursor::Pills`).
    pills: cursor::Pills,
    /// Where the rows of the list were drawn the last time: what tells which message of the user sticks to the top (see `cursor::Spans`).
    spans: cursor::Seen,
    /// What is selected in the conversation, in an answer of the agent or in his words, with the bar that floats over it (see `cursor::Picked`).
    picked: Option<cursor::Picked>,
    /// What is selected in his words, which the kit's selection does not hold (see `selection::HisWords`).
    his_pick: Option<selection::HisPick>,
    /// Command-F in the chat: what is looked for and which rows say it (see `find`), the field that it is typed in, and how much of the
    /// conversation was told when the rows were last looked at.
    find: find::Find,
    find_field: Entity<Field>,
    find_told: u64,
    /// The field that heads the menu of the model while that menu is open (`model_search`): where the words of a script's `type` go
    /// when the keyboard is in it. Only a pointer: the field goes with its menu.
    model_search: Option<WeakEntity<Field>>,
    prefill_seq: u64,
    draft_task: Option<gpui_kit::Task<()>>,
    draft_keys: Vec<String>,
    draft_edited: bool,
    /// Waiting brief prelude to prepend once to the next user message sent after an arrow revert (`ChatEvent::RestartFrom { say: None }`).
    restart_prelude: Option<String>,
    /// Whether this view was just created by an in-place restart/switch and is waiting for the new `cursio acp` session to report `ready`.
    restarting: bool,
    /// Message sent by the user while `restarting` before `Hello { ready: true }` arrived.
    pending_restart_say: Option<(String, Vec<String>)>,
    /// What was in the composer right before `revert_to_here` replaced it, so the new view's composer keeps `cmd-z` undo history.
    prior_draft: Option<String>,
    pub(super) render_summary: RenderSummary,
    /// What the bar under the field left behind its overflow when it was last drawn (see `slots`): the menu of the overflow lists that.
    behind: slots::Behind,
    _subscriptions: Vec<Subscription>,
    /// Where the reader last watched the end of this conversation, or last spoke: news at or after this item gets the `"New"` line.
    read_mark: Option<usize>,
    /// The buttons that plugins put in the footer of the field, as the window last told them (`set_plugin_actions`).
    plugin_actions: Vec<ComposerAction>,
    /// The end of the list, which glides while the reader follows it (see `glide`).
    glide: glide::State,
    /// The room under the end of the list while a turn is at work (see `rest`).
    rest: rest::State,
    dropped_queue_seq: u64,
    /// Whether the config said yes to checkpoints (`checkpoints = true`) when the thread was made. Not said is not yes here: a thread keeps
    /// them unless the config says no, and the strip under the field has its Checkpoints chip, before any turn changed a file, only for a yes.
    checkpoints: bool,
}

/// Cached conversation-wide summaries keyed by `ChatLog::told` so per-frame `render` does not scan all items.
#[derive(Clone, Default)]
pub(super) struct RenderSummary {
    pub told: u64,
    pub len: usize,
    pub last_footer: Option<usize>,
    pub last_plan: Option<usize>,
    pub running_subagents: usize,
    pub localhost_url: Option<(String, String)>,
    pub derived_suggestions: (Vec<String>, Option<FailedRun>),
    pub context_breakdown: (u64, u64, u64),
    pub queued_rows: Vec<(usize, String, Vec<String>)>,
    pub open_ask: Option<(usize, chat::Ask)>,
    prefix_cut: usize,
    prefix_chars: (u64, u64),
    prefix_localhost_url: Option<(String, String)>,
}

impl RenderSummary {
    fn compute(log: &chat::ChatLog, tree: &chat_tools::Tree) -> Self {
        let last_footer = log.items.iter().rposition(|item| matches!(item, Item::Footer { .. }));
        let last_plan = log.items.iter().rposition(|item| matches!(item, Item::Plan(_)));
        let running_subagents = if log.working.is_some() { tree.running(&log.items) } else { 0 };
        let localhost_url = cursor::session_localhost_url(&log.items);
        let derived_suggestions = derive_suggestions(log);
        let context_breakdown = cursor::context_breakdown(&log.items);
        let mut queued_rows = Vec::new();
        for item in &log.items {
            if let Item::User { text, queued: true, files } = item {
                queued_rows.push((queued_rows.len(), text.clone(), files.clone()));
            }
        }
        let open_ask = log.items.iter().enumerate().rev().find_map(|(ix, item)| match item {
            Item::Ask(ask) if ask.answer.is_none() => Some((ix, ask.clone())),
            _ => None,
        });
        Self {
            told: log.told,
            len: log.items.len(),
            last_footer,
            last_plan,
            running_subagents,
            localhost_url,
            derived_suggestions,
            context_breakdown,
            queued_rows,
            open_ask,
            prefix_cut: 0,
            prefix_chars: (0, 0),
            prefix_localhost_url: None,
        }
    }

    fn compute_from(log: &chat::ChatLog, tree: &chat_tools::Tree, turn_cut: usize, prev: &Self) -> Self {
        if turn_cut == 0 || prev.len < turn_cut || log.items.len() < turn_cut {
            return Self::compute(log, tree);
        }
        let tail = &log.items[turn_cut..];
        let simple_tail = tail.iter().all(|item| matches!(item, Item::User { queued: false, .. } | Item::Said(_) | Item::Thought(_)));
        if !simple_tail || !prev.queued_rows.is_empty() || prev.open_ask.is_some() || prev.running_subagents > 0 {
            return Self::compute(log, tree);
        }
        let (prefix_chars, prefix_localhost_url, last_footer, last_plan) = if prev.prefix_cut == turn_cut {
            (prev.prefix_chars, prev.prefix_localhost_url.clone(), prev.last_footer, prev.last_plan)
        } else {
            let prefix = &log.items[..turn_cut];
            (
                cursor::context_chars(prefix),
                cursor::session_localhost_url(prefix),
                prefix.iter().rposition(|item| matches!(item, Item::Footer { .. })),
                prefix.iter().rposition(|item| matches!(item, Item::Plan(_))),
            )
        };
        let localhost_url = cursor::session_localhost_url(tail).or_else(|| prefix_localhost_url.clone());
        let context_breakdown = cursor::context_breakdown_with_prefix(tail, prefix_chars);
        Self {
            told: log.told,
            len: log.items.len(),
            last_footer,
            last_plan,
            running_subagents: 0,
            localhost_url,
            derived_suggestions: prev.derived_suggestions.clone(),
            context_breakdown,
            queued_rows: Vec::new(),
            open_ask: None,
            prefix_cut: turn_cut,
            prefix_chars,
            prefix_localhost_url,
        }
    }
}

/// What putting the files back would change, as far as git has said, for the question under a message (see `ChatView::begin_revert`).
#[derive(Clone, Debug, PartialEq)]
enum Preview {
    /// Git is being asked.
    Reading,
    /// The files that would change, each with the lines that would be put in and taken out.
    Ready(Vec<(String, usize, usize)>),
    /// Git could not say, and why.
    Failed(String),
}

/// What the question about the files goes on to do once it is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Then {
    /// The arrow back under the message: the conversation goes back to it, and its words are in the field.
    Revert,
    /// The edit box (`edit_box`): the conversation is cut before the message, and what was written in the box is said as the next one.
    Send,
}

/// The question that is asked under the message at `ix` before the conversation is taken back to it (`id` tells it from the ones before).
struct RevertAsk {
    ix: usize,
    id: u64,
    preview: Preview,
    /// What is done when it is answered: the bar has two buttons for the arrow and three for the box.
    then: Then,
}

/// His message that is open as the box that edits it (`edit_box`), one at a time. The words are in a text area of their own: the field
/// under the conversation keeps its draft.
struct Edit {
    /// The item that is edited: his message.
    ix: usize,
    field: Entity<TextareaState>,
    /// The files that go along with it: the message's own, less the ones that were taken off.
    files: Vec<String>,
    /// Whether the keyboard was in the words when the window was last drawn (`render` asks): the ring round the box is drawn then.
    keyed: bool,
    /// What the box listens to in its text area: Return sends, and each change draws it again at the height of its words.
    _listening: Subscription,
}

#[cfg(test)]
fn sync_stamps(stamps: &mut HashMap<usize, SystemTime>, items: &[Item], now: SystemTime) {
    sync_stamps_from(stamps, items, 0, now);
}

fn sync_stamps_from(stamps: &mut HashMap<usize, SystemTime>, items: &[Item], from: usize, now: SystemTime) {
    if from == 0 {
        stamps.retain(|&at, _| matches!(items.get(at), Some(Item::Footer { .. } | Item::User { queued: false, .. })));
    } else {
        stamps.retain(|&at, _| at < from || matches!(items.get(at), Some(Item::Footer { .. } | Item::User { queued: false, .. })));
    }
    let start = from.min(items.len());
    for (offset, item) in items[start..].iter().enumerate() {
        let at = start + offset;
        if matches!(item, Item::Footer { .. } | Item::User { queued: false, .. }) {
            stamps.entry(at).or_insert(now);
        }
    }
}

impl ChatView {
    pub fn new(terminal: Entity<Terminal>, theme: Theme, mono: SharedString, local: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(field::REST_ROWS, field::MAX_ROWS)
                .submit_on_enter(true)
                .placeholder("Ask anything")
        });
        let focus = gpui_kit::Focusable::focus_handle(&composer, cx);
        let count = terminal.read(cx).chat().map_or(0, |log| log.items.len());
        // A long conversation is built from its last rows on: the way to the rest is the first row (see `chat_msgs::first_from`).
        let from = terminal.read(cx).chat().map_or(0, |log| chat_msgs::first_from(&log.items));
        // A conversation that is there before the window shows it is one that was taken up again: its first turn has the head of the agent.
        let heads = if count > 0 { vec![0] } else { Vec::new() };
        let who = terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default();
        let tree = terminal.read(cx).chat().map(|log| chat_tools::Tree::of(&log.items)).unwrap_or_default();
        let slots = terminal.read(cx).chat().map(|log| slots_with_tree(&log.items, &heads, &tree)).unwrap_or_default();
        let sigs = terminal.read(cx).chat().map(|log| signatures_from_with_tree(log, &slots, from, &tree)).unwrap_or_default();
        let render_summary = terminal.read(cx).chat().map(|log| RenderSummary::compute(log, &tree)).unwrap_or_default();
        let said_blocks = RefCell::new(HashMap::new());
        let rows = terminal
            .read(cx)
            .chat()
            .map(|log| build_rows_range(log, &slots, &sigs, from, from..log.items.len(), render_summary.last_footer, &said_blocks))
            .unwrap_or_default();
        let list_count = rows.len() + usize::from(from > 0);
        let list = cx.new(|cx| MessageScrollerState::new(list_count, cx));
        let mut took = HashMap::new();
        if let Some(log) = terminal.read(cx).chat().filter(|log| log.working.is_some()) {
            note_times(&mut took, &log.items);
        }
        let waiting = terminal.read(cx).chat().map_or(0, waiting_at_end);
        let told = terminal.read(cx).chat().map_or(0, |log| log.told);
        let states = cx.new(|cx| States::new(terminal.clone(), look_of(theme), mono.clone(), local, cx));
        let find_field = cx.new(|cx| Field::new("Find in this thread", theme, 13.0, window, cx));
        let (ask, ask_typing) = ask_dock::AskState::new(theme, window, cx);
        let told_at_first = terminal.read(cx).chat().map_or(0, |log| log.told);
        let read_mark = terminal
            .read(cx)
            .chat()
            .filter(|log| log.ready || !log.items.is_empty())
            .map(|log| log.items.len());
        let subscriptions = vec![
            ask_typing,
            cx.subscribe(&states, |_, _, way: &Way, cx| {
                cx.emit(match way {
                    Way::Terminal => ChatEvent::OpenTerminal,
                    Way::NewChat => ChatEvent::NewChat,
                    Way::Resume(session) => ChatEvent::ResumeThread(session.clone()),
                })
            }),
            // What is typed in the bar of Command-F is looked for as it is typed.
            cx.subscribe(&find_field, |this, _, _: &FieldEvent, cx| this.find_changed(cx)),
            cx.subscribe_in(&composer, window, |this, _, event: &InputEvent, window, cx| match event {
                // Return sends; Shift and Return begin another line.
                InputEvent::PressEnter { shift: false, .. } => this.send(window, cx),
                InputEvent::Change => {
                    let empty = this.composer.read(cx).value().trim().is_empty();
                    if empty != this.empty {
                        this.empty = empty;
                        cx.notify();
                    }
                    this.draft_edited = true;
                    this.draft_touch(cx);
                    this.offer(cx);
                }
                InputEvent::Focus => cx.emit(ChatEvent::Focused),
                InputEvent::Blur => this.draft_save_now(cx),
                _ => {}
            }),
            // What the program tells, and what the pane does, change what is shown.
            cx.observe_in(&terminal, window, |this, _, window, cx| {
                this.sync(cx);
                this.find_refresh(cx);
                this.draft_restore(window, cx);
                this.address(window, cx);
                this.ask_sync(window, cx);
                this.auto_allow(cx);
                this.handoff_refresh(cx);
                cx.notify();
            }),
            cx.on_app_quit(|this, cx| {
                this.draft_save_now(cx);
                async {}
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
        let config = crate::config::Config::load().0;
        let mut view = ChatView {
            terminal,
            theme,
            mono,
            composer,
            focus,
            list,
            rows,
            said_blocks,
            sigs,
            waiting,
            slots,
            heads,
            who,
            spoke: false,
            took,
            tree,
            strip_open: false,
            unread: 0,
            told,
            flipped: HashSet::new(),
            moves: RefCell::default(),
            thoughts: RefCell::default(),
            queue_moves: RefCell::default(),
            folds: HashMap::new(),
            stamps: HashMap::new(),
            arrived: HashMap::new(),
            empty: true,
            ring: (false, 0),
            morph: Morph::default(),
            says: String::new(),
            ask,
            files: Vec::new(),
            recall: Recall::default(),
            local,
            machine: None,
            offering: None,
            omp_sheet: None,
            path_offers: Vec::new(),
            states,
            index: None,
            indexed_for: None,
            indexing_for: None,
            mentions: context::Mentions::default(),
            session_allowed_tools: HashSet::new(),
            govern: govern::State::default(),
            handoff: handoff_bar::State::default(),
            from,
            widened: false,
            copied: None,
            strips: RefCell::new(HashMap::new()),
            undo: None,
            undid: 0,
            hunk_states: HashMap::new(),
            kept_turns: HashMap::new(),
            revert_confirm: None,
            revert_ask: None,
            revert_asks: 0,
            editing: None,
            edit_drafts: std::collections::BTreeMap::new(),
            pending_open_edit: None,
            suggested_files: Vec::new(),
            suggested_error: None,
            dismissed_suggestions: HashSet::new(),
            todos_open: true,
            subagents_open: true,
            cancelled_subagents: HashSet::new(),
            family: family_bar::Roster::default(),
            feed: feed_bar::Strip::default(),
            cached_branch: None,
            cached_mcp_servers: (0, Vec::new()),
            tools: cursor::tools_words(config.chat_tools),
            pills: cursor::Pills::default(),
            spans: cursor::Seen::default(),
            picked: None,
            his_pick: None,
            find: find::Find::default(),
            find_field,
            find_told: told_at_first,
            model_search: None,
            prefill_seq: 0,
            draft_task: None,
            draft_keys: Vec::new(),
            draft_edited: false,
            restart_prelude: None,
            restarting: false,
            pending_restart_say: None,
            prior_draft: None,
            render_summary,
            behind: Default::default(),
            _subscriptions: subscriptions,
            read_mark,
            plugin_actions: Vec::new(),
            glide: glide::State::default(),
            rest: rest::State::default(),
            dropped_queue_seq: 0,
            checkpoints: config.checkpoints == Some(true),
        };
        if let Some(log) = view.terminal.read(cx).chat() {
            let texts: Vec<String> = log
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::User { text, queued: false, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect();
            for text in texts {
                view.recall.push(&text);
            }
        }
        view.draft_restore(window, cx);
        view.address(window, cx);
        view
    }

    /// What the empty field says: whom it is that is written to. A question that can be answered in words has a field of its own in its
    /// card (see `ask_dock`): the field here is for what the user says to the agent, whatever is asked.
    fn address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (has_commands, prefill, dropped) = match self.terminal.read(cx).chat() {
            Some(log) => (!log.commands.is_empty(), log.editor_prefill.clone(), log.dropped_queue.clone()),
            None => Default::default(),
        };
        if let Some((seq, text)) = prefill
            && seq > self.prefill_seq
        {
            self.prefill_seq = seq;
            self.empty = text.trim().is_empty();
            self.composer.update(cx, |input, cx| input.set_value(text, window, cx));
        }
        if let Some((seq, texts)) = dropped
            && seq > self.dropped_queue_seq
        {
            self.dropped_queue_seq = seq;
            let mut draft = self.composer.read(cx).value().to_string();
            for text in &texts {
                if !text.is_empty() {
                    let more = added(&draft, text);
                    draft.push_str(&more);
                }
            }
            self.composer.update(cx, |input, cx| {
                input.set_value(draft.clone(), window, cx);
                input.set_cursor_position(end_of(&draft), window, cx);
            });
            self.empty = draft.trim().is_empty();
            self.draft_edited = true;
            self.draft_save_now(cx);
        }
        // What can be asked for while writing is said where it is written, as long as the field is empty.
        let placeholder = hint_words(has_commands, self.local);
        if placeholder != self.says {
            self.composer.update(cx, |input, cx| input.set_placeholder(placeholder.clone(), window, cx));
            self.says = placeholder;
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.states.update(cx, |states, cx| states.set_look(look_of(theme), cx));
        if let Some(open) = &self.omp_sheet {
            open.sheet.update(cx, |sheet, cx| sheet.set_theme(theme, cx));
        }
        cx.notify();
    }

    /// Says which computer of the settings the agent is on, for the strip under the field to name; `None` is this one.
    pub fn set_machine(&mut self, machine: Option<String>, cx: &mut Context<Self>) {
        if self.machine != machine {
            self.machine = machine;
            cx.notify();
        }
    }

    /// What the error rows say, for the `chat` step of a script (the words of a row are not among the probes): a line for each end of a turn
    /// that failed, with the one thing that the newest offers (the older ones have no button), and the line that counts the failures where the
    /// ends of the tries that were tried again are folded (see `chat::Fold`).
    pub fn errors_describe(&self, cx: &App) -> Vec<String> {
        let Some(log) = self.terminal.read(cx).chat() else {
            return Vec::new();
        };
        let set = chat::folds(&log.items);
        let newest = log.retry().map(|retry| retry.row);
        let now = crate::limits::now();
        log.items
            .iter()
            .enumerate()
            .filter_map(|(ix, item)| {
                let Item::Footer { how: How::Failed, words, .. } = item else {
                    return None;
                };
                Some(match set[ix] {
                    chat::Fold::Earlier => format!("error {ix}: folded into the line that counts the failures"),
                    chat::Fold::Failures(times) => format!("error {ix}: {}", chat_states::words::failed_times(times)),
                    chat::Fold::Plain | chat::Fold::Again => {
                        let plain = chat_states::plain_error_with(words, None, now);
                        let action = plain.action.filter(|_| newest == Some(ix)).map_or("none", |action| action.label());
                        format!("error {ix}: {} | {action}{}", plain.line, if plain.details.is_empty() { "" } else { " | more" })
                    }
                })
            })
            .collect()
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
        // The sheet of omp's settings is over the thread: what is typed is for its search, or for the field that it has open.
        if let Some(open) = &self.omp_sheet {
            open.sheet.update(cx, |sheet, cx| sheet.type_text(text, window, cx));
            return;
        }
        // Where the keyboard is in the field of a card that asks, the words are for it.
        if self.ask.field.read(cx).focus.is_focused(window) {
            self.ask.field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // And where it is in the field that heads the menu of the model, what is typed is what is searched for, not the message.
        if let Some(field) = self.model_search.as_ref().and_then(WeakEntity::upgrade).filter(|field| field.read(cx).focus.is_focused(window)) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // Where the keyboard is in the box that edits his message, the words are for it, not for the field under the conversation.
        if let Some(field) = self.editing.as_ref().map(|edit| edit.field.clone())
            && gpui_kit::Focusable::focus_handle(&field, cx).is_focused(window)
        {
            let text = text.to_string();
            field.update(cx, |input, cx| input.replace(text, window, cx));
            self.sync_open_edit_draft(cx);
            self.draft_save_now(cx);
            return;
        }
        // And where it is in the place to answer a pane that this chat started, the words are that answer.
        if let Some(field) = self.family_field_in_use(window, cx) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        let text = text.to_string();
        self.composer.update(cx, |input, cx| input.replace(text, window, cx));
        self.empty = self.composer.read(cx).value().trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// Puts text at the end of what is written, for the person to add to and send from here: a blank line stands
    /// between them when something is written (see `added`), what was written stays, and the caret is after the new
    /// text. When the box that edits an earlier message is open, the words go to that box instead. Nothing is sent,
    /// and what is put there is not an answer to what the agent asked.
    pub fn add_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        if let Some((ix, field)) = self.editing.as_ref().map(|edit| (edit.ix, edit.field.clone())) {
            let draft = field.read(cx).value().to_string();
            let more = added(&draft, text);
            field.update(cx, |input, cx| {
                input.set_cursor_position(end_of(&draft), window, cx);
                input.insert(more, window, cx);
                input.focus(window, cx);
            });
            self.sync_open_edit_draft(cx);
            self.draft_save_now(cx);
            self.remeasure_message(ix, cx);
            cx.notify();
            return;
        }
        let draft = self.composer.read(cx).value().to_string();
        let more = added(&draft, text);
        self.composer.update(cx, |input, cx| {
            // At the end, not where the caret is: a draft that is written is added to, not broken into.
            input.set_cursor_position(end_of(&draft), window, cx);
            input.insert(more, window, cx);
        });
        self.empty = self.composer.read(cx).value().trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// The buttons that plugins put in the footer of the field: the window tells them when the plugins change and when the chat is made.
    /// They stand at the end of the left of the bar and are the first to go behind its overflow.
    pub fn set_plugin_actions(&mut self, actions: Vec<ComposerAction>, cx: &mut Context<Self>) {
        if self.plugin_actions != actions {
            self.plugin_actions = actions;
            cx.notify();
        }
    }

    /// What is written, for a test to read.
    pub fn draft(&self, cx: &App) -> String {
        self.composer.read(cx).value().to_string()
    }

    /// What is written in the open message-edit box (`(message_index, words)`), when one is open.
    pub fn editing_draft(&self, cx: &App) -> Option<(usize, String)> {
        self.editing
            .as_ref()
            .map(|edit| (edit.ix, edit.field.read(cx).value().to_string()))
    }

    fn current_draft_keys(&self, cx: &App) -> Vec<String> {
        let machine = self.machine.as_deref().unwrap_or("");
        let term = self.terminal.read(cx);
        let mut keys = Vec::new();
        if let Some(session) = term.session().filter(|s| !s.is_empty()) {
            let session_key = format!("chat-session:{machine}:{session}");
            let is_resumed = term.resumed_from().is_some()
                || term.revive.is_some()
                || term.chat().is_some_and(|log| log.resumed.is_some());
            if claim_session_draft_key(&session_key, term.pane_id(), is_resumed, &self.terminal, cx) {
                keys.push(session_key);
            }
        }
        keys.push(format!("chat-pane:{machine}:{}", term.pane_id()));
        if let Some(old) = term.revive {
            keys.push(format!("chat-pane:{machine}:{old}"));
        }
        keys
    }

    fn draft_touch(&mut self, cx: &mut Context<Self>) {
        if self.draft_task.is_some() {
            return;
        }
        self.draft_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let _ = this.update(cx, |this, cx| {
                this.draft_task = None;
                this.draft_save_now(cx);
            });
        }));
    }

    pub(crate) fn draft_save_now(&self, cx: &App) {
        let mut keys = self.current_draft_keys(cx);
        for old in &self.draft_keys {
            if !keys.contains(old) {
                keys.push(old.clone());
            }
        }
        let text = self.composer.read(cx).value().to_string();
        let files: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        let mut edits_map = self.edit_drafts.clone();
        let mut open_edit = None;
        if let Some(edit) = &self.editing {
            let ix = edit.ix;
            let words = edit.field.read(cx).value().to_string();
            let edit_files = edit.files.clone();
            let orig = self.terminal.read(cx).chat().and_then(|log| log.said_at(ix));
            let unchanged = orig.is_some_and(|(orig_text, orig_files)| words == orig_text && edit_files == orig_files);
            if (words.trim().is_empty() && edit_files.is_empty()) || unchanged {
                edits_map.remove(&ix);
            } else {
                edits_map.insert(ix, crate::scrollsave::SavedEdit { ix, text: words, files: edit_files });
                open_edit = Some(ix);
            }
        }
        let draft = crate::scrollsave::ChatDraft {
            text,
            files,
            edits: edits_map.into_values().collect(),
            open_edit,
        };
        let _ = crate::scrollsave::write_chat_draft_in(&crate::config::data_dir(), &keys, &draft);
    }

    fn restore_pending_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.pending_open_edit else { return };
        if self.editing.is_some() {
            self.pending_open_edit = None;
            return;
        }
        let can_open = self
            .terminal
            .read(cx)
            .chat()
            .is_some_and(|log| log.items.get(ix).is_some_and(|item| edit_box::editable(item, &chat_msgs::Now::of(log))));
        if can_open {
            self.pending_open_edit = None;
            self.open_edit(ix, window, cx);
        }
    }

    fn draft_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.restore_pending_edit(window, cx);
        if self.draft_edited || !self.empty || !self.files.is_empty() {
            return;
        }
        let keys = self.current_draft_keys(cx);
        if !keys.is_empty() && keys.iter().all(|k| self.draft_keys.contains(k)) {
            return;
        }
        for key in &keys {
            if !self.draft_keys.contains(key) {
                self.draft_keys.push(key.clone());
            }
        }
        let Some(saved) = crate::scrollsave::read_chat_draft_in(&crate::config::data_dir(), &keys) else {
            return;
        };
        if !saved.text.trim().is_empty() {
            self.composer.update(cx, |input, cx| {
                input.set_value(saved.text.clone(), window, cx);
                input.set_cursor_position(end_of(&saved.text), window, cx);
            });
            self.empty = false;
        }
        for path_str in saved.files {
            if self.files.len() >= MOST_FILES || self.files.iter().any(|file| file.path == path_str) {
                continue;
            }
            let path = Path::new(&path_str);
            let size = std::fs::metadata(path).map_or(0, |meta| meta.len());
            let lines = count_lines(path, size);
            self.files.push(Attached { path: path_str, size, lines, pill: None });
        }
        for edit in saved.edits {
            self.edit_drafts.entry(edit.ix).or_insert(edit);
        }
        if saved.open_edit.is_some() && self.editing.is_none() {
            self.pending_open_edit = saved.open_edit;
        }
        self.restore_pending_edit(window, cx);
    }

    /// What the list is told when the conversation changes: rows that came, and rows that are not as they
    /// were.
    fn sync(&mut self, cx: &mut Context<Self>) {
        // The box that edits his message holds only while its message is still one that can be edited (a turn that began, or a list that was
        // cut under it, closes it).
        if let Some(ix) = self.editing.as_ref().map(|edit| edit.ix) {
            let holds = self
                .terminal
                .read(cx)
                .chat()
                .is_some_and(|log| log.items.get(ix).is_some_and(|item| edit_box::editable(item, &chat_msgs::Now::of(log))));
            if !holds {
                self.close_edit(None, cx);
            }
        }
        // While a session replay is still in progress (`State::Loading`), the list of messages is hidden by `States`
        // (`hides_the_list`), so we skip rebuilding `slots`, `tree` and `sigs` on intermediate batches and run once
        // when `Hello { ready: true }` arrives.
        if self.states.read(cx).hides_the_list(cx) {
            return;
        }
        let Some(log) = self.terminal.read(cx).chat() else {
            return;
        };
        if log.ready && !log.over {
            self.restarting = false;
            if let Some((text, files)) = self.pending_restart_say.take() {
                let _ = self.terminal.read(cx).send_chat(&chat::Input::Say { text, files });
            }
        }
        if log.told == self.told {
            return;
        }
        let told = log.told;
        // Whom it is with, and where the head of the agent is wanted: from where the agent became another, and from the first turn of a
        // conversation that nobody here began.
        if !log.who.is_empty() && log.who != self.who {
            if !self.who.is_empty() && !log.items.is_empty() {
                self.heads.push(log.items.len());
            }
            self.who = log.who.clone();
        }
        if self.sigs.is_empty() && !log.items.is_empty() && !self.spoke && self.heads.first() != Some(&0) {
            self.heads.insert(0, 0);
        }
        let from = self.from;
        let seen = from + self.sigs.len();
        let grew_cleanly = log.items.len() >= self.slots.len() && self.waiting == 0;
        let turn_cut = if grew_cleanly && !self.slots.is_empty() {
            let last = log.items[..self.slots.len()].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).unwrap_or(0);
            // A question that says again the one before it is set with the tries before it: their ends are folded by what comes after.
            chat::first_try(&log.items, last)
        } else {
            0
        };
        self.tree = chat_tools::Tree::of_from(&log.items, turn_cut, &self.tree);
        let mut slots = slots_from(&log.items, &self.heads, &self.tree, turn_cut, &self.slots, self.read_mark);
        let prev_last_plan = self.render_summary.last_plan;
        let prev_last_footer = self.render_summary.last_footer;
        self.render_summary = RenderSummary::compute_from(log, &self.tree, turn_cut, &self.render_summary);
        let now_last_plan = self.render_summary.last_plan;
        let now_last_footer = self.render_summary.last_footer;
        let can_incremental_from_cut = grew_cleanly
            && turn_cut > from
            && self.sigs.len() > turn_cut - from
            && prev_last_plan == now_last_plan
            && prev_last_footer == now_last_footer;
        let sigs = if can_incremental_from_cut {
            signatures_from_cut(log, &slots, from, &self.tree, turn_cut, &self.sigs, now_last_plan)
        } else {
            signatures_from_with_tree(log, &slots, from, &self.tree)
        };
        let waiting = std::mem::replace(&mut self.waiting, waiting_at_end(log));
        let before = std::mem::replace(&mut self.sigs, sigs.clone());
        // The rows are those of the items from `from` on, so that the ones that came are the items from here.
        if widgets::moves() {
            let now = widgets::now();
            note_arrivals(&mut self.arrived, before.len(), &sigs, now);
            // A message that waited and was taken has a row now, where it has no more than the line over the field before.
            note_taken(&mut self.arrived, &log.items, &self.slots, &slots, from, &sigs, now);
        }
        // The end of a turn that comes now is stamped with the time it came, whether it is that of this turn or of a replay; so is what the
        // user says (the time of day in the pill that shows over it while it is pointed at).
        let stamp_from = if grew_cleanly { turn_cut } else { 0 };
        sync_stamps_from(&mut self.stamps, &log.items, stamp_from, crate::sessions::wall_now());
        if let Some(new_items) = log.items.get(seen..) {
            for item in new_items {
                if let Item::User { text, queued: false, .. } = item {
                    self.recall.push(text);
                }
            }
        }
        // What belongs to a message that is gone is let go of: a handle of the focus for each message that ever had its buttons drawn
        // would be kept for good, and the tick of Copied would be on the message that has its place now.
        if log.items.len() < seen {
            self.strips.borrow_mut().retain(|at, _| *at < log.items.len());
            self.said_blocks.borrow_mut().retain(|at, _| *at < log.items.len());
            if self.copied.is_some_and(|(at, _)| at >= log.items.len()) {
                self.copied = None;
            }
        }
        note_times_from(&mut self.took, &log.items, stamp_from);
        if log.working.is_none() {
            for seen in self.took.values_mut() {
                if seen.took.is_none() {
                    seen.took = Some(seen.began.elapsed());
                }
            }
        }
        // What the agent wrote since the last look, and any message taken from the queue into the transcript, count for a reader who is away
        // from the end of the conversation: away is further than a row from it (see `motion::at_the_end`). A turn that the reader sent straight
        // into the transcript goes to the end whatever they were reading; a message taken from the queue and what the agent does go there only
        // while the reader is at the end.
        let (came, arrived, took_queued) = motion::arrived_drawn(&log.items, seen, waiting, self.waiting);
        // The end that the reader is at is the end of what is drawn: the messages that wait, at the end of the items, have no row.
        let end = last_drawn(&slots).and_then(|last| self.spans.borrow().end_of(last));
        let goes = motion::goes_to_end(came, end);
        self.told = told;
        let scrolled_up = self.list.read(cx).is_scrolled_up();
        // What waited was taken back: only the rows from the first that is not as it was are told as new, and what was opened stays
        // open. Any other loss of rows is that it began again.
        let shrank = sigs.len() < before.len();
        let kept = if shrank { before.iter().zip(&sigs).take_while(|(then, now)| then == now).count() } else { 0 };
        let taken_back = shrank && before.len() - kept <= waiting;
        self.unread = if shrank && !taken_back {
            0
        } else {
            motion::unread_after(self.unread, arrived, scrolled_up && !goes)
        };
        let at_end = !scrolled_up;
        let window_active = cx.active_window().is_some() || std::env::var_os("CURSIO_SCRIPT").is_some();
        let mark = if shrank && !taken_back {
            log.items.len()
        } else {
            let prev = self.read_mark.unwrap_or(log.items.len()).min(log.items.len());
            if log.items.len() != seen || came == motion::Came::You {
                unread::mark_after(prev, log.items.len(), at_end, window_active, came)
            } else {
                prev
            }
        };
        self.read_mark = Some(mark);
        let began = shrank && !taken_back || (before.is_empty() && from == 0 && log.items.len() > chat_msgs::FIRST);
        // The rows that are left out are looked for again when it began again, and when the conversation has grown to twice what is
        // built while the reader is at its end and has not asked for more: the top is let go, as it is far from sight (see `window`).
        let target = (began || (!self.widened && sigs.len() >= 2 * chat_msgs::FIRST)).then(|| chat_msgs::first_from(&log.items));
        // The reader is at the end (or has not looked yet: the list that has not been laid out is not following anything, and is not
        // scrolled up either).
        let moves_on = !began && target.is_some_and(|target| target > from) && !self.list.read(cx).is_scrolled_up();
        let view_from = target.filter(|_| began || moves_on).unwrap_or(from);
        let fresh_at = unread::first_unread(&log.items, mark).map(|first| unread::carrier(&log.items, &slots, first).max(view_from));
        let again = log.retry().map(|retry| retry.row);
        for at in 0..slots.len() {
            let wanted = fresh_at == Some(at);
            if slots[at].fresh != wanted {
                slots[at].fresh = wanted;
                if at >= from
                    && let Some(sig) = self.sigs.get_mut(at - from)
                {
                    *sig = signature_at(log, &slots, &self.tree, at, &log.items[at], again, now_last_plan);
                }
            }
        }
        let cut_fresh_same = self
            .slots
            .get(..turn_cut)
            .is_some_and(|old| old.iter().zip(&slots[..turn_cut]).all(|(a, b)| a.fresh == b.fresh));
        let rebuilt = target.filter(|_| began || moves_on).map(|target| (target, signatures_from_with_tree(log, &slots, target, &self.tree)));
        self.slots = slots;
        // The row that is the way to the earlier ones is the first of the list while rows are left out.
        let lead = usize::from(from > 0);
        if let Some((target, rows)) = rebuilt {
            if shrank && !taken_back {
                // It began again: all of it is to be told as new, and what was opened is shut.
                self.flipped.clear();
                self.folds.clear();
                self.stamps.clear();
                self.strips.borrow_mut().clear();
                self.said_blocks.borrow_mut().clear();
                self.copied = None;
                self.moves.get_mut().clear();
                self.thoughts.get_mut().clear();
                self.heads.clear();
                self.spoke = false;
                self.widened = false;
                self.hunk_states.clear();
                self.kept_turns.clear();
                self.revert_confirm = None;
                self.revert_ask = None;
                self.cancelled_subagents.clear();
            }
            self.arrived.clear();
            self.from = target;
            self.sigs = rows;
            self.rows = build_rows_range(log, &self.slots, &self.sigs, target, target..log.items.len(), now_last_footer, &self.said_blocks);
            let count = self.rows.len() + usize::from(target > 0);
            self.list.update(cx, |list, cx| list.reset(count, cx));
            return;
        }
        let now_rows = if can_incremental_from_cut && cut_fresh_same {
            let keep_rows = self.rows.partition_point(|entry| entry.ix < turn_cut);
            let mut out = Vec::with_capacity(keep_rows + (log.items.len() - turn_cut));
            out.extend_from_slice(&self.rows[..keep_rows]);
            out.extend(build_rows_range(log, &self.slots, &self.sigs, from, turn_cut..log.items.len(), now_last_footer, &self.said_blocks));
            out
        } else {
            build_rows_range(log, &self.slots, &self.sigs, from, from..log.items.len(), now_last_footer, &self.said_blocks)
        };
        let before_rows = std::mem::replace(&mut self.rows, now_rows);
        if taken_back {
            let kept_rows = before_rows.iter().zip(&self.rows).take_while(|(a, b)| a.same_layout(**b)).count();
            self.list.update(cx, |list, cx| list.splice(lead + kept_rows..lead + before_rows.len(), self.rows.len() - kept_rows, cx));
            return;
        }
        if self.rows.len() >= before_rows.len()
            && before_rows.iter().zip(&self.rows).all(|(a, b)| a.ix == b.ix && a.part == b.part)
        {
            let mut changed_ranges: Vec<std::ops::Range<usize>> = Vec::new();
            for (r, (old, now)) in before_rows.iter().zip(&self.rows).enumerate() {
                if !old.same_layout(*now) {
                    let row = lead + r;
                    if let Some(last) = changed_ranges.last_mut().filter(|range| range.end == row) {
                        last.end = row + 1;
                    } else {
                        changed_ranges.push(row..row + 1);
                    }
                }
            }
            let added = self.rows.len() - before_rows.len();
            if added == 1 {
                // The one row that is added to the parts of an answer that was cut into rows already is a row that came (see `glide`).
                let continues = before_rows.last().is_some_and(|last| last.parts_len > 1 && last.ix == self.rows[before_rows.len()].ix);
                self.glide.grew(lead + before_rows.len(), continues, widgets::now());
            }
            if added > 0 || !changed_ranges.is_empty() {
                self.list.update(cx, |list, cx| {
                    if added > 0 {
                        list.append(added, cx);
                    }
                    for range in changed_ranges {
                        list.remeasure_items(range, cx);
                    }
                    // The reader is a scroll of less than a row from the end, or has said something: the list goes with what came.
                    if (added > 0 || took_queued) && scrolled_up && goes {
                        list.scroll_to_end(cx);
                    }
                });
            }
        } else {
            let kept_rows = before_rows.iter().zip(&self.rows).take_while(|(a, b)| a.same_layout(**b)).count();
            let old_len = before_rows.len();
            let new_len = self.rows.len();
            self.list.update(cx, |list, cx| {
                list.splice(lead + kept_rows..lead + old_len, new_len - kept_rows, cx);
                if scrolled_up && goes {
                    list.scroll_to_end(cx);
                }
            });
        }
    }

    /// Sends what is written to the agent. A question that waits is let go of first (`Skipped`) and the words go on as a steer: the card
    /// has its own field for an answer in words (see `ask_dock`).
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().trim().to_string();
        // `/settings` in a thread of omp is omp's settings, in this window: it is not said to the agent.
        if text == "/settings" && self.files.is_empty() && self.is_omp_thread(cx) {
            self.leave_the_command(window, cx);
            self.toggle_omp_settings(window, cx);
            return;
        }
        let (ready, over) = self.terminal.read(cx).chat().map_or((false, true), |log| (log.ready, log.over));
        if (!ready && !self.restarting) || over {
            return;
        }
        // What a mention names is still being read: the message waits for it, as it is not to go without what it names.
        if !self.mentions.reading.is_empty() {
            return;
        }
        // Files alone can be sent. When the field is empty and queued messages wait while the agent is idle (for instance, a queue that
        // came back on `session/load` after a crash), Return or Send starts the front queued message; not while a question waits (the
        // card has the keyboard then).
        if text.is_empty() && self.files.is_empty() {
            let first_waiting = self.terminal.read(cx).chat().and_then(|log| {
                if log.asked().is_some() || log.working.is_some() {
                    return None;
                }
                log.items.iter().find_map(|item| match item {
                    Item::User { text, queued: true, .. } => Some(text.clone()),
                    _ => None,
                })
            });
            if let Some(queued_text) = first_waiting
                && self.tell(&chat::Input::SendNow { at: 0, text: queued_text }, cx)
            {
                cx.notify();
            }
            return;
        }
        // A command of the window's own (`/model`, `/new`) is run here and is not said to the agent, which would take it for words.
        if ready && self.files.is_empty() && self.run_typed(&text, window, cx) {
            return;
        }
        // What is written leaves the field only once it was sent: while the link to the session server is down or being mended it
        // stays where it is, with its files, and the chat says so (see `tell`).
        if !self.ask_gives_way(cx) {
            return;
        }
        let waits = self
            .terminal
            .read(cx)
            .chat()
            .is_some_and(|log| log.working.is_some() || waiting_at_end(log) > 0);
        let sent = {
            let files: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
            let saved_prelude = self.restart_prelude.clone();
            let outbound = crate::chat_restart::take_prelude(&mut self.restart_prelude, &text);
            let sent = if !ready && self.restarting {
                if chat::too_long_to_say(&chat::Input::Say { text: outbound.clone(), files: files.clone() }) {
                    self.terminal.update(cx, |terminal, cx| terminal.note(NOT_SENT_TOO_LONG, cx));
                    false
                } else {
                    self.pending_restart_say = Some((outbound, files));
                    true
                }
            } else {
                self.tell(&chat::Input::Say { text: outbound, files }, cx)
            };
            if sent {
                self.files.clear();
                self.path_offers.clear();
                self.spoke = true;
                self.recall.push(&text);
            } else {
                self.restart_prelude = saved_prelude;
            }
            sent
        };
        if !sent {
            return;
        }
        self.clear_field(window, cx);
        // What was said straight into the conversation is at the end of it; what waits in the strip above the field leaves a
        // scrolled-up reader where they are. Either way, whatever was above has been seen enough to reply to.
        if let Some(len) = self.terminal.read(cx).chat().map(|log| log.items.len()) {
            let prev = self.read_mark.unwrap_or(len).min(len);
            self.read_mark = Some(unread::mark_after(prev, len, true, true, motion::Came::You));
        }
        self.sync(cx);
        if !waits {
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        }
        self.empty = true;
        cx.notify();
    }

    /// The field is emptied, and its draft with it: what was written was sent, or was run as a command (`slash`).
    fn clear_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.recall.at = None;
        self.draft_task = None;
        self.composer.update(cx, |input, cx| input.set_value("", window, cx));
        self.empty = true;
        self.draft_save_now(cx);
        self.draft_edited = false;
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
        self.say_again(retry.text, retry.files, cx);
    }

    /// Switches the active account profile for the session's agent and retries the failed turn.
    fn switch_account_and_retry(&mut self, profile: String, cx: &mut Context<Self>) {
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default();
        if let Some(product) = crate::accounts::product_for_command(&[], &who) {
            let _ = crate::accounts::use_profile(product, &profile);
        }
        self.retry(cx);
    }

    /// Words and files that were told once are told again, as a new turn at the end of the conversation: nothing before it is rewritten
    /// (an agent cannot take back what it did). It is what Retry does for a turn that did not end well.
    fn say_again(&mut self, text: String, files: Vec<String>, cx: &mut Context<Self>) {
        if !self.tell(&chat::Input::Say { text: text.clone(), files }, cx) {
            return;
        }
        self.recall.push(&text);
        self.spoke = true;
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
    }

    /// Says something to the agent. Whether it was sent: when it was not (the link to the session server is down or being mended,
    /// or a sign-in goes on: see `Terminal::send_chat`) the chat says so in a note, and whoever meant to say it keeps what it had.
    fn tell(&mut self, input: &chat::Input, cx: &mut Context<Self>) -> bool {
        #[cfg(all(test, feature = "offscreen"))]
        window_tests::told(input);
        // What the program cannot take as one command is not sent: it would be dropped there, and the words would be gone from the field.
        if chat::too_long_to_say(input) {
            self.terminal.update(cx, |terminal, cx| terminal.note(NOT_SENT_TOO_LONG, cx));
            return false;
        }
        if self.terminal.read(cx).send_chat(input) {
            return true;
        }
        let why = if self.terminal.read(cx).signing_in() { NOT_SENT_SIGNING_IN } else { NOT_SENT_RECONNECTING };
        self.terminal.update(cx, |terminal, cx| terminal.note(why, cx));
        false
    }

    // ---- what is done with a message (see `chat_msgs`) ----

    /// The message at `ix` goes to the clipboard as the words it shows, and its button says so for a moment.
    fn copy_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        let item = self.terminal.read(cx).chat().and_then(|log| log.items.get(ix));
        let Some(text) = item.and_then(chat_msgs::copy_text) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some((ix, widgets::now()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED).await;
            this.update(cx, |this, cx| {
                if this.copied.is_some_and(|(_, since)| widgets::now().saturating_duration_since(since) >= COPIED) {
                    this.copied = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The conversation goes on in a session of its own, seeded up to turn `ix`.
    fn fork_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::ForkFrom(ix));
    }

    /// Computes how many items to keep in the transcript when reverting or forking at item `ix`.
    /// For a user message (`Item::User`), `Revert to here` rolls back that user turn and all subsequent turns (putting the user's
    /// words back into the composer), whereas for an assistant message (`Item::Said`), it keeps up to the end of that assistant turn.
    pub(crate) fn turn_keep_for_revert(items: &[Item], ix: usize) -> usize {
        if matches!(items.get(ix), Some(Item::User { .. })) {
            return ix;
        }
        Self::turn_end_after(items, ix)
    }

    /// Computes the exclusive end index of the turn containing `ix` (including its `Footer` and `Checkpoint` if present).
    pub(crate) fn turn_end_after(items: &[Item], ix: usize) -> usize {
        if ix >= items.len() {
            return items.len();
        }
        for (at, item) in items.iter().enumerate().skip(ix + 1) {
            if matches!(item, Item::User { .. }) {
                return at;
            }
        }
        items.len()
    }

    /// Rolls back both the conversation transcript to turn `ix` and the working tree checkpoint (or file patches) for the reverted turns.
    /// If dirty files on disk would conflict with a checkpoint, displays a confirmation pill first (`revert-confirm-{ix}`). It is two
    /// halves with his words between them: the files (`revert_files`), his words into the field, and the cut of the list (`cut_to`).
    /// The edit box (`edit_send`) takes the same two halves and says its own words after them instead.
    pub(crate) fn revert_to_here(&mut self, ix: usize, force_overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal.read(cx).chat().is_some_and(|log| !log.over && (log.working.is_some() || log.asked().is_some())) {
            if self.local {
                cx.emit(ChatEvent::RestartFrom { keep: ix, say: None });
            }
            return;
        }
        // What he said is read before anything is changed: the cut takes it from the list.
        let user_restore = self.terminal.read(cx).chat().and_then(|log| log.said_at(ix));
        let Some(keep) = self.revert_files(ix, force_overwrite, cx) else { return };
        self.editing = None;
        if let Some((text, files)) = user_restore {
            self.prior_draft = Some(self.draft(cx));
            self.attach(&files.iter().map(PathBuf::from).collect::<Vec<_>>(), cx);
            self.composer.update(cx, |input, cx| {
                input.replace_all(text.clone(), window, cx);
                input.set_cursor_position(end_of(&text), window, cx);
            });
            self.empty = text.trim().is_empty();
        }
        self.cut_to(keep, cx);
        if self.local {
            cx.emit(ChatEvent::RestartFrom { keep, say: None });
        } else {
            let _ = self.terminal.read(cx).send_chat(&chat::Input::Truncate { keep });
        }
    }

    /// The first half of taking the conversation back to the message at `ix`: the files of the turns that are cut go back to how they were
    /// before it (from the checkpoints of the turns; where there are none, from the hunks of what the agent edited), on this computer.
    /// Where dirty files would be overwritten and `force_overwrite` is not said, nothing is changed and the pill that asks is shown instead.
    /// The place where the list is cut (`keep`) once the files are done, and the questions are let go of; none where a question was put,
    /// or where there is no conversation.
    fn revert_files(&mut self, ix: usize, force_overwrite: bool, cx: &mut Context<Self>) -> Option<usize> {
        let (cwd, keep, checkpoints, patch_hunks) = self.terminal.read(cx).chat().map(|log| {
            let cwd = if log.cwd.is_empty() {
                self.terminal.read(cx).cwd.clone().unwrap_or_default()
            } else {
                PathBuf::from(&log.cwd)
            };
            let keep = Self::turn_keep_for_revert(&log.items, ix);
            // The checkpoints in the reverted range `keep..` (or at the turn of `ix` if `keep == log.items.len()`): the preview of the
            // revert (`begin_revert`) asks for the same ones.
            let checkpoints = crate::chat_checkpoint::turns_to_undo(&log.items, keep);
            let mut patch_hunks = Vec::new();
            for (at, item) in log.items.iter().enumerate().skip(crate::chat_checkpoint::undo_from(&log.items, keep)) {
                if let Item::Tool(tool) = item {
                    let id = if tool.id.is_empty() { at.to_string() } else { tool.id.clone() };
                    let (_, said) = chat_tools::words(tool, tool.state);
                    let fallback = (!said.is_empty()).then_some(said);
                    for hunk in chat_tools::hunks_of(tool) {
                        if self.hunk_state(&id, hunk.index) != chat_tools::HunkState::Rejected {
                            patch_hunks.push((fallback.clone(), hunk));
                        }
                    }
                }
            }
            (cwd, keep, checkpoints, patch_hunks)
        })?;

        if self.local {
            if !checkpoints.is_empty() {
                // Check checkpoints from newest to oldest, accounting for changes undone by newer turns in the batch.
                let readings = crate::chat_checkpoint::read_many(&checkpoints);
                let mut all_conflicts = Vec::new();
                for (_, reading) in &readings {
                    for c in &reading.conflicts {
                        if !all_conflicts.contains(c) {
                            all_conflicts.push(c.clone());
                        }
                    }
                }
                if !all_conflicts.is_empty() && !force_overwrite {
                    self.revert_confirm = Some((ix, keep, all_conflicts));
                    cx.notify();
                    return None;
                }
                for (turn, reading) in readings {
                    let overwrite = if force_overwrite { reading.conflicts.clone() } else { Vec::new() };
                    let _ = crate::chat_checkpoint::undo(&turn.root, &reading.start, &reading.end, &overwrite);
                }
            } else if !patch_hunks.is_empty() {
                let any_exists = patch_hunks.iter().any(|(fallback, hunk)| {
                    hunk.path.as_deref().or(fallback.as_deref()).is_some_and(|raw| {
                        let cleaned = raw.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
                        let direct = Path::new(cleaned);
                        if direct.is_absolute() { direct.exists() } else { cwd.join(direct).exists() }
                    })
                });
                if any_exists {
                    if !force_overwrite {
                        if let Err(err) = chat_tools::revert_turn_hunks(&cwd, &patch_hunks) {
                            self.revert_confirm = Some((ix, keep, vec![format!("{err} (Revert transcript only)")]));
                            cx.notify();
                            return None;
                        }
                    } else {
                        let _ = chat_tools::revert_nonconflicting_turn_hunks(&cwd, &patch_hunks);
                    }
                }
            }
        }

        self.revert_confirm = None;
        self.revert_ask = None;
        Some(keep)
    }

    /// What is carried over when the pane's chat session is replaced in-place (`switch_agent_in_pane` / `restart_pane_from`).
    pub(crate) fn carry_over(&self, cx: &App) -> (String, Option<String>, Vec<PathBuf>, Recall) {
        (
            self.draft(cx),
            self.prior_draft.clone(),
            self.files.iter().map(|f| PathBuf::from(&f.path)).collect(),
            self.recall.clone(),
        )
    }

    pub(crate) fn restore_after_restart(
        &mut self,
        carry: (String, Option<String>, Vec<PathBuf>, Recall),
        prelude: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (draft, prior_draft, files, recall) = carry;
        self.restarting = true;
        self.restart_prelude = prelude;
        self.prior_draft = prior_draft.clone();
        self.draft_edited = true;
        self.recall = recall;
        if !files.is_empty() {
            self.attach(&files, cx);
        }
        self.composer.update(cx, |input, cx| {
            if let Some(prior) = prior_draft {
                input.set_value(prior, window, cx);
                input.replace_all(draft.clone(), window, cx);
            } else {
                input.set_value(draft.clone(), window, cx);
            }
            input.set_cursor_position(end_of(&draft), window, cx);
        });
        self.empty = draft.trim().is_empty();
        self.sync(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The second half: the list is cut before the item `keep` in the window at once, as the program is told to cut its own (the
    /// `Truncate` that says so is sent by whoever calls this, which knows what to do when it cannot be: the arrow goes on, the box stops).
    fn cut_to(&mut self, keep: usize, cx: &mut Context<Self>) {
        self.kept_turns.retain(|&t, _| t < keep);
        self.edit_drafts.retain(|&at, _| at < keep);
        self.cached_mcp_servers = (0, Vec::new());
        self.terminal.update(cx, |terminal, cx| {
            terminal.chat_spent(chat::ChatLog::TRUNCATE_TAG + keep, cx);
        });
        self.draft_save_now(cx);
        self.sync(cx);
        cx.notify();
    }

    /// "Revert" under the message at `ix` was clicked. Where the files of the turns that taking the conversation back to it would undo were
    /// kept (they have a checkpoint), git is asked what putting them back would change, and the answer is a question under the message
    /// (`revert_bar`): nothing is taken back until it is confirmed. Where nothing was kept, there is nothing to tell, and the conversation is
    /// taken back at once, as it always was.
    pub(crate) fn begin_revert(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let turns = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| crate::chat_checkpoint::turns_to_undo(&log.items, Self::turn_keep_for_revert(&log.items, ix)))
            .unwrap_or_default();
        if !self.local || turns.is_empty() {
            self.revert_to_here(ix, false, window, cx);
            return;
        }
        // A box that was open for another message is let go of: the conversation is about to go back.
        self.close_edit(None, cx);
        self.ask_files(ix, Then::Revert, turns, cx);
    }

    /// The question about the files under the message at `ix` (`revert_bar`): git is asked in the background what putting the files of
    /// `turns` back would change, and the bar says it when it has. `then` is what answering it goes on to do.
    fn ask_files(&mut self, ix: usize, then: Then, turns: Vec<crate::chat_checkpoint::Turn>, cx: &mut Context<Self>) {
        self.revert_asks += 1;
        let id = self.revert_asks;
        self.revert_confirm = None;
        self.revert_ask = Some(RevertAsk { ix, id, preview: Preview::Reading, then });
        cx.spawn(async move |this, cx| {
            let said = cx.background_executor().spawn(async move { crate::chat_checkpoint::preview_turns(&turns) }).await;
            this.update(cx, |this, cx| this.revert_read(id, said, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    /// Git has said what a revert would change, for the question that was asked as `id`; a question that was let go of since is not told.
    fn revert_read(&mut self, id: u64, said: Result<Vec<(String, usize, usize)>, String>, cx: &mut Context<Self>) {
        let Some(ask) = self.revert_ask.as_mut().filter(|ask| ask.id == id) else { return };
        ask.preview = match said {
            Ok(files) => Preview::Ready(files),
            Err(why) => Preview::Failed(why),
        };
        cx.notify();
    }

    /// "Confirm revert": the conversation goes back to the message that was asked about, and its files with it (`revert_to_here` asks once
    /// more about the files that were changed since the turns ended). There is nothing to confirm until git has said what would change.
    fn confirm_revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.revert_ask.as_ref().is_some_and(|ask| ask.preview != Preview::Reading) {
            return;
        }
        if let Some(ask) = self.revert_ask.take() {
            match ask.then {
                Then::Revert => self.revert_to_here(ask.ix, false, window, cx),
                Then::Send => self.edit_answer(ask.ix, true, false, window, cx),
            }
        }
    }

    /// "Keep files and send", the second button of the question under the edit box: the files stay as they are, and the words are said from
    /// where the message stood. It needs nothing that git says.
    fn keep_files_and_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ask) = self.revert_ask.take_if(|ask| ask.then == Then::Send) {
            self.edit_answer(ask.ix, false, false, window, cx);
        }
    }

    /// "Cancel": the question is let go of, and nothing is taken back.
    fn cancel_revert(&mut self, cx: &mut Context<Self>) {
        if self.revert_ask.take().is_some() {
            cx.notify();
        }
    }

    // ---- his message, edited where it stands (see `edit_box`) ----

    fn sync_open_edit_draft(&mut self, cx: &App) {
        let Some(edit) = &self.editing else { return };
        let ix = edit.ix;
        let words = edit.field.read(cx).value().to_string();
        let files = edit.files.clone();
        let orig = self.terminal.read(cx).chat().and_then(|log| log.said_at(ix));
        let unchanged = orig.is_some_and(|(orig_text, orig_files)| words == orig_text && files == orig_files);
        if (words.trim().is_empty() && files.is_empty()) || unchanged {
            self.edit_drafts.remove(&ix);
        } else {
            self.edit_drafts.insert(ix, crate::scrollsave::SavedEdit { ix, text: words, files });
        }
    }

    /// A press on his message that can be edited: its box becomes the box that edits it, with its words and its files, the keyboard in it and
    /// the caret at the end of the words. One at a time: another that was open is let go of first. Whether a box was opened.
    pub(crate) fn open_edit(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.editing.as_ref().is_some_and(|edit| edit.ix == ix) {
            return false;
        }
        let said = self
            .terminal
            .read(cx)
            .chat()
            .filter(|log| log.items.get(ix).is_some_and(|item| edit_box::editable(item, &chat_msgs::Now::of(log))))
            .and_then(|log| log.said_at(ix));
        let Some((orig_text, orig_files)) = said else { return false };
        self.close_edit(None, cx);
        let (text, files) = match self.edit_drafts.get(&ix) {
            Some(saved) => (saved.text.clone(), saved.files.clone()),
            None => (orig_text, orig_files),
        };
        // A question about taking some message back is not this box's: it goes.
        self.revert_ask = None;
        self.revert_confirm = None;
        // The text area is the field's kind, built as the field is (see `new`) but of its own: it grows with its words up to the most rows and
        // scrolls inside after them, and Return sends.
        let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, edit_box::MOST_ROWS).submit_on_enter(true));
        field.update(cx, |input, cx| {
            input.set_value(text.clone(), window, cx);
            input.set_cursor_position(end_of(&text), window, cx);
        });
        let listening = cx.subscribe_in(&field, window, |this, _, event: &InputEvent, window, cx| match event {
            // Return sends; Shift and Return begin another line.
            InputEvent::PressEnter { shift: false, .. } => this.send_edit(window, cx),
            InputEvent::Change => this.edit_changed(cx),
            _ => {}
        });
        field.update(cx, |input, cx| input.focus(window, cx));
        self.editing = Some(Edit { ix, field, files, keyed: false, _listening: listening });
        if self.edit_drafts.contains_key(&ix) {
            self.draft_save_now(cx);
        }
        self.remeasure_message(ix, cx);
        cx.notify();
        true
    }

    /// The box lets go of its message, which is shown as it was said; if its words were changed (and not emptied on purpose),
    /// they stay as that message's edit draft for when it is edited again. Where a window is at hand the keyboard goes back to
    /// the field under the conversation.
    fn close_edit(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.sync_open_edit_draft(cx);
        let Some(edit) = self.editing.take() else { return };
        self.draft_save_now(cx);
        if self.revert_ask.as_ref().is_some_and(|ask| ask.ix == edit.ix && ask.then == Then::Send) {
            self.revert_ask = None;
        }
        if self.revert_confirm.as_ref().is_some_and(|(at, _, _)| *at == edit.ix) {
            self.revert_confirm = None;
        }
        self.remeasure_message(edit.ix, cx);
        if let Some(window) = window {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// The row of the message at `ix` is measured again: what it shows changed its height (a box opened, grew with its words, or went).
    fn remeasure_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(rows) = self.list_rows_of(ix) {
            self.list.update(cx, |list, cx| list.remeasure_items(rows, cx));
        }
    }

    /// The words in the box changed: it is as high as they are now, and Send is lit or muted by whether anything is left to say.
    fn edit_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_open_edit_draft(cx);
        self.draft_touch(cx);
        if let Some(ix) = self.editing.as_ref().map(|edit| edit.ix) {
            self.remeasure_message(ix, cx);
        }
        cx.notify();
    }

    /// A file is taken off the message in the box (the `x` of its chip): it does not go along when the words are said again.
    fn edit_drop(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(edit) = self.editing.as_mut().filter(|edit| at < edit.files.len()) else { return };
        edit.files.remove(at);
        let ix = edit.ix;
        self.sync_open_edit_draft(cx);
        self.draft_save_now(cx);
        self.remeasure_message(ix, cx);
        cx.notify();
    }

    /// Whether the box has something to say: words, or files that were left on it.
    fn edit_has_words(&self, cx: &App) -> bool {
        self.editing.as_ref().is_some_and(|edit| !edit.files.is_empty() || !edit.field.read(cx).value().trim().is_empty())
    }

    /// Send in the box, by its button or by Return in its words: what is written there, with the files that are left on it, goes to
    /// `edit_send`. Nothing while the question about the files is open: its buttons are the answer, and Return does not pick one of them.
    fn send_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ix, words, files)) = self.editing.as_ref().map(|edit| (edit.ix, edit.field.read(cx).value().to_string(), edit.files.clone())) else {
            return;
        };
        if self.revert_ask.as_ref().is_some_and(|ask| ask.ix == ix) || self.revert_confirm.as_ref().is_some_and(|(at, _, _)| *at == ix) {
            return;
        }
        self.edit_send(ix, words, files, window, cx);
    }

    /// Send, as the box means it: the words are said again from where the message stood. Where the turns that the cut takes kept the files that
    /// they changed, and the files are on this computer, the person is asked about them first, under the box (`ask_files`: put them back,
    /// keep them, or let it be); else the list is cut and the words are said at once.
    pub(crate) fn edit_send(&mut self, ix: usize, words: String, files: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let words = words.trim().to_string();
        if words.is_empty() && files.is_empty() {
            return;
        }
        let plan = self
            .terminal
            .read(cx)
            .chat()
            .filter(|log| log.items.get(ix).is_some_and(|item| edit_box::editable(item, &chat_msgs::Now::of(log))))
            .map(|log| edit_box::edit_plan(&log.items, ix, self.local));
        let Some(plan) = plan else {
            // The message is not there to be said again any more (a turn began, or the list changed under the box).
            self.close_edit(Some(window), cx);
            return;
        };
        if plan.files_at_stake.is_empty() {
            self.edit_commit(ix, words, files, false, false, window, cx);
        } else {
            self.ask_files(ix, Then::Send, plan.files_at_stake, cx);
        }
    }

    /// The person answered the question about the files under the box: what is in the box now is said, and the files go back (`put_back`,
    /// and over the files that were changed since the turns ended when `force_overwrite`) or stay.
    fn edit_answer(&mut self, ix: usize, put_back: bool, force_overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        let said = self
            .editing
            .as_ref()
            .filter(|edit| edit.ix == ix)
            .map(|edit| (edit.field.read(cx).value().trim().to_string(), edit.files.clone()));
        let Some((words, files)) = said.filter(|(words, files)| !words.is_empty() || !files.is_empty()) else { return };
        self.edit_commit(ix, words, files, put_back, force_overwrite, window, cx);
    }

    /// The end of Send, in one step: the files go back or stay, the list is cut before the message (his old message goes with the cut), the
    /// box is gone, and the words are sent as the next message of the same session. No frame comes between them, so none shows the old
    /// message again before what replaces it. Whether it went: where the words cannot be said (too long, or the link to the program is down)
    /// nothing is cut, the box stays as it is, and the chat says why.
    #[allow(clippy::too_many_arguments)]
    fn edit_commit(&mut self, ix: usize, words: String, files: Vec<String>, put_back: bool, force_overwrite: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let say = chat::Input::Say { text: words.clone(), files: files.clone() };
        if chat::too_long_to_say(&say) {
            self.terminal.update(cx, |terminal, cx| terminal.note(NOT_SENT_TOO_LONG, cx));
            return false;
        }
        let keep = if put_back {
            match self.revert_files(ix, force_overwrite, cx) {
                Some(keep) => keep,
                None => return false,
            }
        } else {
            let Some(plan) = self.terminal.read(cx).chat().map(|log| edit_box::edit_plan(&log.items, ix, self.local)) else { return false };
            self.revert_confirm = None;
            self.revert_ask = None;
            plan.keep
        };
        if self.local {
            self.edit_drafts.remove(&ix);
            self.editing = None;
            self.cut_to(keep, cx);
            self.recall.push(&words);
            self.spoke = true;
            window.focus(&self.focus, cx);
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
            cx.emit(ChatEvent::RestartFrom { keep, say: Some((words, files)) });
            cx.notify();
            return true;
        }
        if !self.tell(&chat::Input::Truncate { keep }, cx) {
            return false;
        }
        self.edit_drafts.remove(&ix);
        self.editing = None;
        self.cut_to(keep, cx);
        if !self.tell(&say, cx) {
            // The cut went and the words did not: they are not lost, they are in the field to be said again.
            self.add_text(&words, window, cx);
            return false;
        }
        self.recall.push(&words);
        self.spoke = true;
        window.focus(&self.focus, cx);
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        cx.notify();
        true
    }

    /// What a script can see of the question under a message: nothing, `reading`, or what git said (the words that the bar says).
    #[allow(dead_code)]
    pub fn revert_line(&self) -> String {
        match self.revert_ask.as_ref() {
            None => "revert not asked".to_string(),
            Some(RevertAsk { ix, preview: Preview::Reading, .. }) => format!("revert asked at {ix}: reading"),
            Some(RevertAsk { ix, preview: Preview::Ready(files), .. }) => format!("revert asked at {ix}: {}", crate::chat_checkpoint::preview_words(files)),
            Some(RevertAsk { ix, preview: Preview::Failed(why), .. }) => format!("revert asked at {ix}: failed: {why}"),
        }
    }

    /// The first list row of the item at `ix`.
    pub(super) fn list_row_of(&self, ix: usize) -> Option<usize> {
        if ix < self.from {
            return None;
        }
        let lead = usize::from(self.from > 0);
        let pos = self.rows.partition_point(|entry| entry.ix < ix);
        if self.rows.get(pos).is_some_and(|entry| entry.ix == ix) {
            Some(lead + pos)
        } else {
            chat_msgs::row_of(ix, self.from)
        }
    }

    /// The range of list rows belonging to the item at `ix`.
    pub(super) fn list_rows_of(&self, ix: usize) -> Option<std::ops::Range<usize>> {
        self.list_rows_range(ix, 1)
    }

    /// The range of list rows belonging to the items `first..first + count`.
    pub(super) fn list_rows_range(&self, first: usize, count: usize) -> Option<std::ops::Range<usize>> {
        if first < self.from || count == 0 {
            return None;
        }
        let lead = usize::from(self.from > 0);
        let start = self.rows.partition_point(|entry| entry.ix < first);
        let end = self.rows.partition_point(|entry| entry.ix < first + count);
        if start < end {
            Some((lead + start)..(lead + end))
        } else {
            chat_msgs::row_of(first, self.from).map(|row| row..row + count)
        }
    }

    /// The list goes to the item at `ix`. Rows that were left out are built first, with a step of what is before it for company.
    fn reveal(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.from {
            self.widen_to(ix.saturating_sub(chat_msgs::STEP), cx);
        }
        if let Some(row) = self.list_row_of(ix) {
            let part_offset = if self.find.is_open() && !self.find.query().trim().is_empty() {
                self.terminal
                    .read(cx)
                    .chat()
                    .and_then(|log| match log.items.get(ix) {
                        Some(Item::Said(text)) => {
                            let cached = ensure_said(&self.said_blocks, ix, text);
                            cached.split.then(|| first_matching_part(&cached.blocks, self.find.query()))
                        }
                        _ => None,
                    })
                    .unwrap_or(0)
            } else {
                0
            };
            let target = row + part_offset;
            self.list.update(cx, |list, cx| {
                list.scroll_to_item(target, cx);
            });
        }
        cx.notify();
    }

    /// The way to the rows that were left out was clicked: the next step of them is built, or all of them.
    fn show_earlier(&mut self, all: bool, cx: &mut Context<Self>) {
        let len = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let to = if all { 0 } else { chat_msgs::window(len, self.from, chat_msgs::STEP).start };
        self.widen_to(to, cx);
    }

    /// The rows from the item `to` on are built, where those from `self.from` on were. The new ones go in under the way to them, and the
    /// list is put to stand on the row that was the first of the content, so that what the reader looks at stays where it was looked at.
    fn widen_to(&mut self, to: usize, cx: &mut Context<Self>) {
        let old = self.from;
        if to >= old {
            return;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let fresh_at = self
            .read_mark
            .and_then(|mark| unread::first_unread(&log.items, mark))
            .map(|first| unread::carrier(&log.items, &self.slots, first).max(to));
        let mut fresh_moved = false;
        for (at, slot) in self.slots.iter_mut().enumerate() {
            let wanted = fresh_at == Some(at);
            if slot.fresh != wanted {
                slot.fresh = wanted;
                fresh_moved = true;
            }
        }
        let sigs = signatures_from_with_tree(log, &self.slots, to, &self.tree);
        let added_rows = build_rows_range(log, &self.slots, &sigs, to, to..old, self.render_summary.last_footer, &self.said_blocks);
        let added_count = added_rows.len();
        self.rows = if fresh_moved {
            build_rows_range(
                log,
                &self.slots,
                &sigs,
                to,
                to..log.items.len(),
                self.render_summary.last_footer,
                &self.said_blocks,
            )
        } else {
            let mut rows = added_rows;
            rows.append(&mut self.rows);
            rows
        };
        self.sigs = sigs;
        self.from = to;
        self.widened = true;
        self.arrived.clear();
        let anchor = chat_msgs::row_after(1, to + added_count, to);
        self.list.update(cx, |list, cx| {
            // The way to the rows goes with the last of them.
            list.splice(if to == 0 { 0..1 } else { 1..1 }, added_count, cx);
            list.scroll_to_item(anchor, cx);
        });
        cx.notify();
    }

    // ---- Command-F: finding words in the conversation (see `find`) ----

    /// Opens the bar of the find over the conversation (Command-F, or the button in the head of the chat), with the keyboard in it and what
    /// was looked for last selected, so that typing replaces it. Where it is open already, the keyboard comes back to it.
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find.is_open() {
            self.find_update(false, cx, |find, items| find.open(items));
        }
        let focus = self.find_field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.find_field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
    }

    /// Shuts the bar: the rows that it lit are as they were, and the keyboard goes back to the field to write in.
    fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find.is_open() {
            return;
        }
        self.find_update(false, cx, |find, _| find.close());
        window.focus(&self.focus, cx);
    }

    /// What is typed in the bar is another: the rows that say it are looked for, and the list goes to the one that is looked at.
    fn find_changed(&mut self, cx: &mut Context<Self>) {
        let query = self.find_field.read(cx).text().to_string();
        if self.find.is_open() && query != self.find.query() {
            self.find_update(true, cx, |find, items| find.ask(items, &query));
        }
    }

    /// Enter, the arrows and Command-G: the next match, or the one before it. The list goes to it.
    fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.find_update(true, cx, |find, _| {
            find.step(forward);
        });
    }

    /// The conversation changed under an open bar: the rows that say the words are looked for again, and the list stays where it is (it is
    /// the reader's, and the agent may be writing).
    fn find_refresh(&mut self, cx: &mut Context<Self>) {
        let Some(told) = self.terminal.read(cx).chat().map(|log| log.told) else { return };
        if self.find.is_open() && told != self.find_told {
            self.find_update(false, cx, |find, items| find.refresh(items));
        }
    }

    /// Changes what the find holds, and shows what that comes to: the rows that were opened for the match that is left are shut, those for
    /// the match that comes are opened and the list goes to it, when `scroll` says that the person asked for it.
    fn find_update(&mut self, scroll: bool, cx: &mut Context<Self>, change: impl FnOnce(&mut find::Find, &[Item])) {
        let was = self.find.item();
        if let Some(log) = self.terminal.read(cx).chat() {
            change(&mut self.find, &log.items);
            self.find_told = log.told;
        }
        let now = self.find.item();
        self.find_rows(was, now, cx);
        if let Some(ix) = now.filter(|_| scroll) {
            self.reveal(ix, cx);
        }
        cx.notify();
    }

    /// The row of a match is shown whole while it is the one looked at (`found_open`, `found_in_run`): when the match moves from `was` to
    /// `now`, the rows that this changes are measured again, which are those of the line of work that each is in.
    fn find_rows(&mut self, was: Option<usize>, now: Option<usize>, cx: &mut Context<Self>) {
        if was == now {
            return;
        }
        for ix in [was, now].into_iter().flatten() {
            let (first, count) = match self.slots.get(ix).map(|slot| slot.shown) {
                Some(Shown::Inside(first)) => (first, if let Some(Shown::Run(count)) = self.slots.get(first).map(|slot| slot.shown) { count } else { 1 }),
                _ => (ix, 1),
            };
            if let Some(rows) = self.list_rows_range(first, count) {
                self.list.update(cx, |list, cx| {
                    list.remeasure_items(rows, cx);
                });
            }
        }
    }

    /// Whether the disclosure with this key is that of a thought, a tool or a plan that the find looks at: it is open for as long as it is
    /// the match, so that what was found can be seen. A click on it still counts for after the find has gone on.
    fn found_open(&self, key: &str) -> bool {
        let number = ["tool-", "thought-", "plan-", "user-"].iter().find_map(|prefix| key.strip_prefix(prefix)).and_then(|number| number.parse::<usize>().ok());
        number.is_some() && number == self.find.item()
    }

    /// Whether the rows of the run of work that begins at `first` have the match that the find looks at in them.
    fn found_in_run(&self, first: usize) -> bool {
        self.find.item().is_some_and(|ix| ix == first || matches!(self.slots.get(ix).map(|slot| slot.shown), Some(Shown::Inside(at)) if at == first))
    }

    /// What the find says, in a line (for the scripts): whether the bar is open, what is looked for and where it is among the matches.
    #[allow(dead_code)]
    pub fn find_line(&self) -> String {
        if !self.find.is_open() {
            return "find shut".to_string();
        }
        format!("find {:?} {} at item {:?}", self.find.query(), self.find.label(), self.find.item())
    }

    /// Types in the bar of the find, as the input method would.
    #[allow(dead_code)]
    pub fn find_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.find_field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// The bar of the find over the list: a search icon, the field, how many rows say the words and which of them is shown, the arrows that go
    /// through them and the way to shut it. Enter and Down go on, Shift and Enter and Up go back, Escape shuts it. It is a row above the list and
    /// not a card over it, as the Pinned chip is, so that it covers no message.
    fn find_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.find.is_open() {
            return None;
        }
        let theme = self.theme;
        let count = div()
            .flex_none()
            .px(px(S1))
            .text_size(px(META))
            .text_color(if self.find.nothing_found() { theme.warn } else { dim(theme) })
            .child(SharedString::from(self.find.label()));
        type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
        let button = |id: &'static str, icon: &'static str, label: &'static str, key: &'static str, click: ClickHandler| {
            named(
                round_button(id, icon, theme, STRIP)
                    .tooltip(widgets::tip(label, None, Some(key.to_string()), theme))
                    .on_click(click),
                move || id.to_string(),
            )
        };
        let bar = div()
            .id("chat-find-bar")
            .w_full()
            .max_w(px(COLUMN))
            .h(px(FIND_BAR))
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .rounded(px(CARD))
            .bg(field_ground(theme))
            .border_1()
            .border_color(theme.card_border)
            // Enter and the arrows go through the matches and Escape shuts the bar, as they do in the find of a terminal; the field leaves
            // them to whoever holds it (see `app::field_keys`), and none of them gets on to the chat's own keys while the bar has the keyboard.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let keys = &event.keystroke;
                match keys.key.as_str() {
                    "escape" => this.close_find(window, cx),
                    "enter" => this.find_step(!keys.modifiers.shift, cx),
                    "down" => this.find_step(true, cx),
                    "up" => this.find_step(false, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(glyph(assets::SEARCH, 14.0, theme.text_faint))
            .child(named(div().flex_1().min_w_0().child(self.find_field.clone()), || "chat-find-input".to_string()))
            .child(named(count, || "chat-find-count".to_string()))
            .child(button(
                "chat-find-prev",
                assets::CHEVRON_UP,
                "Previous match",
                "Shift Enter",
                Box::new(cx.listener(|this, _: &ClickEvent, _, cx| this.find_step(false, cx))),
            ))
            .child(button(
                "chat-find-next",
                assets::CHEVRON_DOWN,
                "Next match",
                "Enter",
                Box::new(cx.listener(|this, _: &ClickEvent, _, cx| this.find_step(true, cx))),
            ))
            .child(button(
                "chat-find-close",
                assets::CLOSE,
                "Close",
                "Esc",
                Box::new(cx.listener(|this, _: &ClickEvent, window, cx| this.close_find(window, cx))),
            ));
        // Above the list, a row of its own like that of the Env chip: it covers no message.
        Some(
            div()
                .flex_none()
                .w_full()
                .flex()
                .justify_center()
                .px(px(S4))
                .pt(px(S2))
                .child(named(bar, || "chat-find-bar".to_string()))
                .into_any_element(),
        )
    }

    /// The button in the head of the chat that opens the bar of the find (Command-F does it too).
    fn find_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let button = round_button("chat-find-open", assets::SEARCH, theme, CHIP)
            .border_1()
            .border_color(if self.find.is_open() { theme.accent } else { theme.card_border })
            .tooltip(widgets::tip("Find in this thread", None, Some("\u{2318}F".to_string()), theme))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_find(window, cx)));
        named(div().flex_none().child(button), || "chat-find-open".to_string()).into_any_element()
    }

    /// The strip at the top right of the chat column: the Find button. The `Env` pill that stood beside it is gone: where a session runs is
    /// said once, in the strip under the field, and only when it is not plain.
    fn header_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.terminal.read(cx).chat()?;

        Some(
            div()
                .flex_none()
                .w_full()
                .flex()
                .justify_center()
                .px(px(S4))
                .pt(px(S2))
                .child(
                    div()
                        .w_full()
                        .max_w(px(COLUMN))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(S2))
                        .child(self.find_button(cx)),
                )
                .into_any_element(),
        )
    }

    /// A message that waits for its turn is taken back out of the queue: it is not told to the agent. `at` is its place among
    /// those that wait; the words go with it, for the one that was meant to be taken if the queue has moved since.
    pub(crate) fn unqueue(&mut self, at: usize, text: String, cx: &mut Context<Self>) -> bool {
        if !self.tell(&chat::Input::Unqueue { at, text }, cx) {
            return false;
        }
        self.terminal.update(cx, |terminal, cx| {
            terminal.chat_spent(chat::ChatLog::UNQUEUE_TAG + at, cx);
        });
        self.sync(cx);
        cx.notify();
        true
    }

    /// Reorders a queued message (`from` -> `to` among waiting messages).
    pub(crate) fn queue_move(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if from == to || !self.tell(&chat::Input::QueueMove { from, to }, cx) {
            return;
        }
        let packed = chat::ChatLog::QUEUE_SWAP_TAG + ((from & 0xfff) << 12) + (to & 0xfff);
        self.terminal.update(cx, |terminal, cx| {
            terminal.chat_spent(packed, cx);
        });
        self.sync(cx);
        cx.notify();
    }

    /// Pulls a queued message (`place` among waiting messages) back into the composer for editing.
    pub(crate) fn queue_edit(&mut self, place: usize, text: String, files: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.unqueue(place, text.clone(), cx) {
            return;
        }
        self.attach(&files.iter().map(PathBuf::from).collect::<Vec<_>>(), cx);
        self.composer.update(cx, |input, cx| {
            input.replace_all(text.clone(), window, cx);
            input.set_cursor_position(end_of(&text), window, cx);
        });
        self.empty = text.trim().is_empty();
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// "Send now" on the message that waits at `place` among those that wait: the program asks the agent to stop what it is doing and
    /// says this message first (`Engine::send_now`); the others stay queued, in their order. The window moves nothing itself: it is told
    /// of each move, as of everything else that goes on in the program.
    pub(crate) fn queue_send_now(&mut self, place: usize, text: String, cx: &mut Context<Self>) {
        if !self.tell(&chat::Input::SendNow { at: place, text }, cx) {
            return;
        }
        self.sync(cx);
        cx.notify();
    }

    /// "Send now" from the menu of the message at row `ix`, when it is one that waits.
    fn send_now_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(Item::User { text, queued: true, .. }) = log.items.get(ix) else { return };
        let (place, text) = (log.queue_place(ix), text.clone());
        self.queue_send_now(place, text, cx);
    }

    /// ⌘V with a picture on the clipboard (a screenshot) and no words: the picture goes along with the next message, as a
    /// file that is written for it, as a dropped picture does. Whether the key was the picture's; with words on the
    /// clipboard it is the field's. Only where the files are the agent's too.
    ///
    /// Files that were copied in the Finder (and folders) paste as their paths, where the person would otherwise get their names alone.
    fn paste_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.local {
            return false;
        }
        let item = cx.read_from_clipboard();
        if let Some(paths) = item.as_ref().and_then(paths_on) {
            let words = path_words(&paths);
            self.composer.update(cx, |input, cx| input.insert(words, window, cx));
            return true;
        }
        let Some(picture) = item.as_ref().and_then(picture_on) else { return false };
        let Ok(path) = keep_picture(&picture, &pasted_dir()) else { return false };
        self.attach(&[path], cx);
        true
    }

    /// Paths that were dropped on the field: files go along with the message, a folder is its path in the words, as a paste of one is.
    fn drop_paths(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) = paths.iter().cloned().partition(|path| path.is_dir());
        if !folders.is_empty() {
            let words = path_words(&folders);
            self.composer.update(cx, |input, cx| input.insert(words, window, cx));
        }
        self.attach(&files, cx);
    }

    /// A picture that was not attached is offered as its path, in the words of the message.
    fn use_path_offer(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.path_offers.len() {
            let path = self.path_offers.remove(ix);
            let words = path_words(&[PathBuf::from(path)]);
            self.composer.update(cx, |input, cx| input.insert(words, window, cx));
            cx.notify();
        }
    }

    /// Where the agent works is where the pane is; what the conversation says of it is for reading, and is the way to it when the
    /// pane does not know.
    fn agent_root(&self, cx: &App) -> Option<PathBuf> {
        self.terminal.read(cx).cwd.clone().or_else(|| {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            self.terminal.read(cx).chat().and_then(|log| crate::projects::expand_root(&log.cwd, home.as_deref()))
        })
    }

    /// A path that a row of a tool said is pressed: the window is asked to show that file (`turn::open_target` says which, from where
    /// the agent works). Where the agent is on another computer the file is not on this one, and nothing is asked.
    fn open_said_path(&mut self, said: &str, cx: &mut Context<Self>) {
        if !self.local {
            return;
        }
        let root = self.agent_root(cx).unwrap_or_default();
        if let Some((path, _line)) = turn::open_target(&root, said) {
            cx.emit(ChatEvent::OpenFile(path));
        }
    }

    /// What is written is read again: what is offered goes with the word that the caret is at the end of. At a `/` that begins the
    /// message: what the window does for the thread itself, the commands of the agent, and the skills and commands that the agents keep
    /// in their folders on this computer, each with whose it is, and, once something is typed, the commands that only the agent's own
    /// screen has (`chat_offer::offers`). After the name of a command of the window's own that lists values (`/model `): the values.
    /// At an `@` (where the agent is on this computer): the files and folders of the project, and the changes, the nearest terminal, a
    /// page and a symbol, which go along as pills.
    fn offer(&mut self, cx: &mut Context<Self>) {
        let (text, cursor) = {
            let composer = self.composer.read(cx);
            (composer.value().to_string(), composer.cursor())
        };
        // A question that waits is answered in the field, and the message is not what is written.
        let restarting = self.restarting;
        let (talk, usable) = match self.terminal.read(cx).chat() {
            Some(log) if (log.ready || restarting) && !log.over && log.asked().is_none() => (chat_offer::Talk::of(log), true),
            _ => (chat_offer::Talk::default(), false),
        };
        let who = talk.who.clone();
        let root = self.agent_root(cx);
        let word = if usable { chat_offer::word_at(&text, cursor) } else { None };
        let argument = if usable && word.is_none() { chat_offer::argument_at(&text, cursor) } else { None };
        let rows = match &word {
            Some(word) if word.kind == OfferKind::Command => {
                self.want_skills(root.as_deref(), &who, cx);
                let skills = self.mentions.skills.clone().unwrap_or_default();
                let rows = chat_offer::offers(&talk, &skills, &word.typed, OFFERS_MOST);
                // In a thread of omp the window's own `/settings` is among them, in the place of omp's command of that name.
                let rows = if self.is_omp_thread(cx) { chat_offer::with_omp_settings(rows, &word.typed, OFFERS_MOST) } else { rows };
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
                let lowered = word.typed.to_ascii_lowercase();
                if lowered.starts_with("sym") {
                    self.want_symbols(&root, cx);
                }
                let git = self.is_repo(&root);
                let terminal = (lowered.is_empty() || "terminal".starts_with(&lowered)) && self.mentions.terminal.as_ref().is_some_and(|source| source(cx, 1).is_some());
                let ready = self.indexed_for.as_ref() == Some(&root);
                let files: &[String] = match &self.index {
                    Some(index) if ready => index.as_slice(),
                    _ => &[],
                };
                let folders: &[String] = match &self.mentions.folders {
                    Some(list) if ready => list.as_slice(),
                    _ => &[],
                };
                let symbols: &[chat_offer::Symbol] = match &self.mentions.symbols {
                    Some(list) if self.mentions.symbols_for.as_ref() == Some(&root) => list.as_slice(),
                    _ => &[],
                };
                chat_offer::mentions(&chat_offer::Sources { files, folders, symbols, git, terminal }, &word.typed, OFFERS_MOST)
            }
            _ => Vec::new(),
        };
        // What follows `/model ` is not a word of its own: the values of the command are what is offered, and the one it fits is chosen.
        let (word, rows) = match argument {
            Some((which, argument)) => {
                let picks = chat_offer::picks(&talk, which, &argument.typed);
                (Some(argument), picks.into_iter().take(OFFERS_MOST).map(Offer::Pick).collect())
            }
            None => (word, rows),
        };
        self.offering = match word {
            Some(word) if !rows.is_empty() => Some(Offering { word, rows, at: 0 }),
            _ => None,
        };
        cx.notify();
    }

    /// Whether the folder is in a clone, which is when its changes can be named; asked of the disk once for each folder.
    fn is_repo(&mut self, root: &Path) -> bool {
        if let Some((was, yes)) = &self.mentions.repo
            && was == root
        {
            return *yes;
        }
        let yes = crate::disk::root_of(root).join(".git").exists();
        self.mentions.repo = Some((root.to_path_buf(), yes));
        yes
    }

    /// The files of where the agent works are looked for, once, when the first `@` is typed, and the folders that they are in.
    fn want_index(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.indexed_for.as_deref() == Some(root) || self.indexing_for.as_deref() == Some(root) {
            return;
        }
        self.indexing_for = Some(root.to_path_buf());
        let root = root.to_path_buf();
        cx.spawn(async move |this, cx| {
            let (index, folders) = cx
                .background_executor()
                .spawn(async move {
                    let index = crate::disk::index(&root);
                    let folders = chat_offer::folders_of(&index);
                    (index, folders)
                })
                .await;
            this.update(cx, |this, cx| {
                this.index = Some(Arc::new(index));
                this.mentions.folders = Some(Arc::new(folders));
                this.indexed_for = this.indexing_for.take();
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// The functions and types of the source are read, once, when the first `@symbol:` is typed, from the files that the index has.
    fn want_symbols(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.mentions.symbols_for.as_deref() == Some(root) || self.mentions.symbolling.as_deref() == Some(root) {
            return;
        }
        // The index is read first; the offers are made again when it is there, and this is asked again then.
        let Some(index) = self.index.clone().filter(|_| self.indexed_for.as_deref() == Some(root)) else { return };
        self.mentions.symbolling = Some(root.to_path_buf());
        let root = root.to_path_buf();
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { context::scan_symbols(&root, &index) }).await;
            this.update(cx, |this, cx| {
                this.mentions.symbols = Some(Arc::new(found));
                this.mentions.symbols_for = this.mentions.symbolling.take();
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// The skills and commands that the agents keep in their folders are looked for, once, when the first `/` is typed. Where the agent
    /// is on another computer they are not the ones that it has: none are offered.
    fn want_skills(&mut self, root: Option<&Path>, who: &str, cx: &mut Context<Self>) {
        if self.mentions.skills.is_some() || self.mentions.skilling {
            return;
        }
        if !self.local {
            self.mentions.skills = Some(Arc::default());
            return;
        }
        self.mentions.skilling = true;
        let root = root.map(crate::disk::root_of);
        let who = who.to_string();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let home = std::env::var_os("HOME").map(PathBuf::from)?;
                    Some(chat_offer::skills(&crate::library::discover_native(root.as_deref(), &home), &who))
                })
                .await
                .unwrap_or_default();
            this.update(cx, |this, cx| {
                this.mentions.skills = Some(Arc::new(found));
                this.mentions.skilling = false;
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// What `@terminal` reads is given by the window, which knows the panes that are beside this one.
    pub fn set_terminal_source(&mut self, source: context::TerminalSource) {
        self.mentions.terminal = Some(source);
    }

    /// The last lines of the nearest terminal go along with the message, as a pill.
    fn read_terminal(&mut self, cx: &mut Context<Self>) {
        let made = match self.mentions.terminal.as_ref().and_then(|source| source(cx, context::TERMINAL_LINES)) {
            Some((title, tail)) => context::terminal_snapshot(&title, &tail),
            None => Err("there is no terminal beside this thread".to_string()),
        };
        self.context_made(context::Kind::Terminal, made, cx);
    }

    /// What a mention names is read, away from the keys (a program may be waited for), and goes along with the message as a pill. While
    /// it is read the pill says so, and the message is held back: it is not sent without what it names.
    fn read_context(&mut self, want: context::Want, cx: &mut Context<Self>) {
        let Some(root) = self.agent_root(cx).filter(|_| self.local) else { return };
        let (kind, words) = (want.kind(), want.words());
        if self.mentions.reading.iter().any(|(was, same)| *was == kind && *same == words) {
            return;
        }
        self.mentions.reading.push((kind, words.clone()));
        let files = self.index.clone();
        cx.spawn(async move |this, cx| {
            let made = cx.background_executor().spawn(async move { context::read(&root, &want, files.as_deref().map_or(&[][..], |list| list.as_slice())) }).await;
            this.update(cx, |this, cx| {
                if let Some(at) = this.mentions.reading.iter().position(|(was, same)| *was == kind && *same == words) {
                    this.mentions.reading.remove(at);
                }
                this.context_made(kind, made, cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// What was read for a mention goes along as a pill, or the conversation says why it could not.
    fn context_made(&mut self, kind: context::Kind, made: Result<context::Snapshot, String>, cx: &mut Context<Self>) {
        match made {
            Ok(snapshot) => self.keep_context(snapshot, cx),
            Err(why) => self.terminal.update(cx, |terminal, cx| terminal.note(&format!("@{}: {why}", kind.word()), cx)),
        }
        cx.notify();
    }

    /// What a mention read is written to a private file, which is what goes along with the message, under a pill with its name.
    fn keep_context(&mut self, snapshot: context::Snapshot, cx: &mut Context<Self>) {
        let word = snapshot.kind.word();
        let bytes = snapshot.text.into_bytes();
        let path = match keep_file(&bytes, word, snapshot.kind.extension(), &context_dir()) {
            Ok(path) => path,
            Err(why) => {
                self.terminal.update(cx, |terminal, cx| terminal.note(&format!("@{word}: it could not be kept for the message: {why}"), cx));
                return;
            }
        };
        let Some(text) = path.to_str().map(str::to_string) else { return };
        if self.files.iter().any(|file| file.path == text) {
            return;
        }
        if self.files.len() >= MOST_FILES {
            self.terminal.update(cx, |terminal, cx| terminal.note(&format!("@{word}: {MOST_FILES} files are the most that go along with a message"), cx));
            return;
        }
        let lines = lines_in(&bytes);
        self.files.push(Attached { path: text, size: bytes.len() as u64, lines, pill: Some(context::Pill { kind: snapshot.kind, label: snapshot.label }) });
        self.draft_edited = true;
        self.draft_save_now(cx);
    }

    /// The arrows choose among the offers, and go round at the ends.
    fn offer_step(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(offering) = self.offering.as_mut() {
            let count = offering.rows.len() as isize;
            offering.at = (offering.at as isize + by).rem_euclid(count.max(1)) as usize;
            cx.notify();
        }
    }

    /// The chosen offer is put in place of the word that was being written. A file goes along with the message; so does what a
    /// mention names, as a pill, once it is read; and a skill of another agent, as its file.
    fn offer_accept(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Offering { word, rows, at: chosen }) = self.offering.take() else {
            return;
        };
        let Some(offer) = rows.get(at.unwrap_or(chosen)).cloned() else {
            return;
        };
        // What the window runs (a command of its own, a value of one, a screen of the agent's) is run and not written into the field.
        if self.accept_slash(&offer, window, cx) {
            return;
        }
        let text = self.composer.read(cx).value().to_string();
        // The editor counts in UTF-16 units.
        let units = |upto: usize| text.get(..upto).map_or(0, |head| head.encode_utf16().count());
        let range = units(word.range.start)..units(word.range.end);
        // omp's settings are not put in the field: the word that was begun is taken away and the sheet opens (see `omp_settings`).
        let said = if matches!(offer, Offer::OmpSettings) { String::new() } else { offer.text() };
        self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), &said, window, cx));
        window.focus(&self.focus, cx);
        match &offer {
            Offer::File(path) => {
                if let Some(root) = self.indexed_for.clone() {
                    self.attach(&[root.join(path)], cx);
                }
            }
            Offer::Folder(path) => self.read_context(context::Want::Folder(path.clone()), cx),
            Offer::Context(chat_offer::Context::Diff) => self.read_context(context::Want::Diff { branch: false }, cx),
            Offer::Context(chat_offer::Context::BranchDiff) => self.read_context(context::Want::Diff { branch: true }, cx),
            Offer::Context(chat_offer::Context::Terminal) => self.read_terminal(cx),
            Offer::Url(url) => self.read_context(context::Want::Url(url.clone()), cx),
            Offer::Symbol(symbol) => self.read_context(context::Want::Symbol(symbol.clone()), cx),
            Offer::Skill(skill) if skill.foreign => self.attach(std::slice::from_ref(&skill.path), cx),
            Offer::Skill(_) | Offer::Command(_) | Offer::Hint(_) | Offer::Builtin(_) | Offer::Pick(_) | Offer::TerminalOnly(_) => {}
            Offer::OmpSettings => self.open_omp_settings(window, cx),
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

    /// The list of offers, over what stands over the field: as wide as the card, a panel as it is (14), and 8 points over what is highest
    /// of what stands on it. `lift` is how much of the working line is over the card's top edge, which the list clears.
    fn offers_list(&self, lift: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(offering) = self.offering.as_ref() else {
            forget_named("chat-offers");
            return None;
        };
        let theme = self.theme;
        let top = if offering.at < OFFERS_SHOWN { 0 } else { offering.at + 1 - OFFERS_SHOWN };
        // A quiet head over each part of the list, where it has more than one (see `Offer::section`).
        let parted = offering.rows.iter().filter_map(Offer::section).collect::<Vec<_>>().windows(2).any(|pair| pair[0] != pair[1]);
        let mut under = None;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (at, offer) in offering.rows.iter().enumerate().skip(top).take(OFFERS_SHOWN) {
            if let Some(section) = offer.section().filter(|section| parted && under != Some(*section)) {
                rows.push(self.offer_head(section));
            }
            under = offer.section();
            let chosen = at == offering.at;
            let (title, note) = (offer.title(), offer.note());
            rows.push(named(
                div()
                    .id(("offer", at))
                    .h(px(OFFER_ROW))
                    .px(px(S3))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(S3))
                    .rounded(px(design::R_CONTROL))
                    .cursor_pointer()
                    .when(chosen, |this| this.selected_tone(&theme, Tone::Floating))
                    .hover_tone(&theme, Tone::Floating)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.offer_accept(Some(at), window, cx)))
                    // What kind of thing it is, as the pill of a mention shows it.
                    .child(div().flex_none().child(glyph(offer_icon(offer), 14.0, dim(theme))))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(ROW))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(
                                matches!(offer, Offer::Command(_) | Offer::Skill(_) | Offer::Symbol(_) | Offer::OmpSettings | Offer::Builtin(_) | Offer::TerminalOnly(_)),
                                |this| this.font_family(self.mono.clone()),
                            )
                            .text_color(theme.text)
                            .child(SharedString::from(title)),
                    )
                    // Whose a skill is: Claude, Cursor, Codex, omp or the project's.
                    .children(offer.badge().map(|badge| {
                        div()
                            .flex_none()
                            .px(px(S1 + 1.0))
                            .rounded(px(S1))
                            .bg(theme.pill_active)
                            .text_size(px(10.0))
                            .line_height(relative(1.5))
                            .text_color(dim(theme))
                            .child(SharedString::from(badge.to_string()))
                    }))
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
            .into_any_element());
        }
        Some(
            named(div(), || "chat-offers".to_string())
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .bottom(relative(1.0))
                .mb(px(S2 + lift))
                .p(px(S1))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .rounded(px(design::R_PANEL))
                .tone(&theme, Tone::Floating)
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
    ///
    /// What the agent cannot be given is not attached, and a line says so: a file over the most that goes with a message (`chat::MOST_FILE`),
    /// and a picture where the agent takes none, which is offered as its path instead (`path_offers`).
    pub fn attach(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if !self.local {
            return;
        }
        let (who, no_images) = self.terminal.read(cx).chat().map_or((String::new(), false), |log| (log.who.clone(), log.no_images));
        for path in paths {
            let (Some(text), Ok(meta)) = (path.to_str(), std::fs::metadata(path)) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let name = path.file_name().map_or_else(|| text.to_string(), |name| name.to_string_lossy().into_owned());
            if let Some(words) = refusal_words(&name, meta.len(), no_images && is_picture(path), &who) {
                if no_images && is_picture(path) && meta.len() <= chat::MOST_FILE && !self.path_offers.iter().any(|offered| offered == text) {
                    self.path_offers.push(text.to_string());
                }
                self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                continue;
            }
            if self.files.len() < MOST_FILES && !self.files.iter().any(|file| file.path == text) {
                self.files.push(Attached { path: text.to_string(), size: meta.len(), lines: count_lines(path, meta.len()), pill: None });
                self.draft_edited = true;
            }
        }
        self.draft_save_now(cx);
        cx.notify();
    }

    /// A file is not to go along after all.
    fn detach(&mut self, at: usize, cx: &mut Context<Self>) {
        if at < self.files.len() {
            self.files.remove(at);
            self.draft_edited = true;
            self.draft_save_now(cx);
            cx.notify();
        }
    }

    /// What goes along, for a test to read.
    pub fn attached(&self) -> Vec<String> {
        self.files.iter().map(|file| file.path.clone()).collect()
    }

    /// What the cards of the pictures that were pasted say, for a test to read: a line for the field and one for each message that has
    /// some (`field: ["Pasted image"]`, `message 3: ["Pasted image", "Pasted image 2"]`). A file that is no pasted picture is not told.
    pub fn pasted_lines(&self, cx: &App) -> Vec<String> {
        let dir = pasted_dir();
        let called = |paths: Vec<&str>| pasted_names(&paths, &dir).into_iter().flatten().collect::<Vec<_>>();
        let mut lines = Vec::new();
        let field = called(self.files.iter().map(|file| file.path.as_str()).collect());
        if !field.is_empty() {
            lines.push(format!("field: {field:?}"));
        }
        if let Some(log) = self.terminal.read(cx).chat() {
            for (ix, item) in log.items.iter().enumerate() {
                if let Item::User { files, .. } = item {
                    let sent = called(files.iter().map(String::as_str).collect());
                    if !sent.is_empty() {
                        lines.push(format!("message {ix}: {sent:?}"));
                    }
                }
            }
        }
        lines
    }

    /// Sets explicit context file paths to suggest as dashed pills above the composer.
    #[allow(dead_code)]
    pub fn set_suggested_files(&mut self, files: Vec<String>, cx: &mut Context<Self>) {
        self.suggested_files = files;
        self.dismissed_suggestions.clear();
        cx.notify();
    }

    /// Sets an explicit failed command `(command, exit_code)` to suggest as a dashed pill above the composer.
    #[allow(dead_code)]
    pub fn set_suggested_error(&mut self, error: Option<FailedRun>, cx: &mut Context<Self>) {
        self.suggested_error = error;
        cx.notify();
    }

    /// Computes up to 3 active context suggestions (files not yet attached, and optional recent failed command).
    pub fn active_suggestions(&self, cx: &App) -> (Vec<String>, Option<FailedRun>) {
        let (derived_files, derived_err) = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
                    self.render_summary.derived_suggestions.clone()
                } else {
                    derive_suggestions(log)
                }
            })
            .unwrap_or_default();

        let error = self
            .suggested_error
            .clone()
            .or(derived_err)
            .filter(|(cmd, code)| !self.dismissed_suggestions.contains(&error_key(cmd, *code)));

        let max_files = if error.is_some() { 2 } else { 3 };
        let mut files = Vec::new();
        for candidate in self.suggested_files.iter().chain(derived_files.iter()) {
            let trimmed = candidate.trim();
            if trimmed.is_empty() || self.dismissed_suggestions.contains(trimmed) {
                continue;
            }
            let already_attached = self.files.iter().any(|f| {
                f.path == trimmed
                    || Path::new(&f.path).file_name() == Path::new(trimmed).file_name() && f.path.ends_with(trimmed)
            });
            if already_attached || files.iter().any(|existing: &String| existing == trimmed) {
                continue;
            }
            files.push(trimmed.to_string());
            if files.len() >= max_files {
                break;
            }
        }
        (files, error)
    }

    /// Accepts a suggested file chip (`chat-suggest-file-{ix}`), promoting it into an attached file pill.
    pub(crate) fn accept_suggested_file(&mut self, path: String, cx: &mut Context<Self>) {
        self.dismissed_suggestions.insert(path.clone());
        self.suggested_files.retain(|item| item != &path);
        let (resolved, size) = if Path::new(&path).is_relative() {
            let base = {
                let term = self.terminal.read(cx);
                term.chat()
                    .map(|c| c.cwd.as_str())
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .or_else(|| term.cwd.clone())
            };
            match base
                .map(|b| b.join(&path))
                .and_then(|cand| std::fs::metadata(&cand).ok().map(|meta| (cand, meta.len())))
            {
                Some((cand, len)) => (cand.to_string_lossy().into_owned(), len),
                None => (path, 0),
            }
        } else {
            let len = std::fs::metadata(&path).map_or(0, |meta| meta.len());
            (path, len)
        };
        if self.files.len() < MOST_FILES && !self.files.iter().any(|file| file.path == resolved) {
            let lines = count_lines(Path::new(&resolved), size);
            self.files.push(Attached { path: resolved, size, lines, pill: None });
            self.draft_edited = true;
            self.draft_save_now(cx);
        }
        cx.notify();
    }

    /// Accepts the failed-command chip (`chat-suggest-error`), inserting its context into the composer draft.
    pub(crate) fn accept_suggested_error(&mut self, cmd: String, code: Option<i32>, window: &mut Window, cx: &mut Context<Self>) {
        self.dismissed_suggestions.insert(error_key(&cmd, code));
        self.suggested_error = None;
        let words = match code {
            Some(code) => format!("Fix `{cmd}` (exit {code})"),
            None => format!("Fix `{cmd}`"),
        };
        self.add_text(&words, window, cx);
    }

    /// Turns a suggestion away without taking it (the cross of its chip): `key` is the path of a file, or `err:{command}:{exit}` for the
    /// failed command. It stays away as one that was taken does, until the files that are suggested are set again.
    pub(crate) fn dismiss_suggestion(&mut self, key: String, cx: &mut Context<Self>) {
        if key.starts_with("err:") {
            self.suggested_error = None;
        } else {
            self.suggested_files.retain(|item| item != &key);
        }
        self.dismissed_suggestions.insert(key);
        cx.notify();
    }

    /// The tone of the active composer mode: what its chip is tinted with. The field itself has no tint of the mode.
    pub(crate) fn active_mode_tone(&self, cx: &App) -> ModeTone {
        let Some(log) = self.terminal.read(cx).chat() else {
            return ModeTone::Quiet;
        };
        let Some(setting) = log.settings.iter().find(|s| s.category == "mode" || s.id == "mode") else {
            return ModeTone::Quiet;
        };
        mode_tone_of(&setting.current, setting.current_name())
    }

    /// The files that go along with what is being written, as cards above the field, each with a way to take it
    /// back, followed by up to 3 small quiet suggestion chips, each with a cross (`chat-suggest-file-{ix}`, `chat-suggest-error`).
    fn files_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let asked_only = self
            .terminal
            .read(cx)
            .chat()
            .and_then(|log| log.asked())
            .is_some_and(|ask| ask.shape.free.is_none());
        let (suggested_files, suggested_error) = if asked_only {
            (Vec::new(), None)
        } else {
            self.active_suggestions(cx)
        };
        if self.files.is_empty() && self.mentions.reading.is_empty() && self.path_offers.is_empty() && suggested_files.is_empty() && suggested_error.is_none() {
            return None;
        }
        let theme = self.theme;
        let dim = dim(theme);
        let view = cx.entity().downgrade();
        let called = pasted_names(&self.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), &pasted_dir());
        let cards = self.files.iter().enumerate().map(|(at, file)| {
            let view = view.clone();
            let remove = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| this.detach(at, cx)).ok();
            };
            // What a mention read is a pill with its name; a file is a card.
            match &file.pill {
                Some(pill) => {
                    let card = context_card(pill, &file.path, Some(file.size), file.lines, ("chat-context", at), theme)
                        .on_click(remove.clone())
                        .on_remove(remove);
                    named(div().flex_none().child(card), move || format!("chat-context-{at}")).into_any_element()
                }
                None => {
                    let card = file_card(&file.path, called[at].as_deref(), Some(file.size), file.lines, ("chat-file", at), theme)
                        .on_click(remove.clone())
                        .on_remove(remove);
                    named(with_preview(card, &file.path, ("chat-file-chip", at), theme), move || format!("chat-file-{at}")).into_any_element()
                }
            }
        });
        // What a mention names is being read: its pill is there as a dashed outline until it is.
        let reading = self.mentions.reading.iter().enumerate().map(|(at, (kind, words))| {
            let label = format!("Reading @{}\u{2026}", kind.word());
            let tip = words.clone();
            named(
                div()
                    .id(("chat-context-reading", at))
                    .flex_none()
                    .h(px(PILL))
                    .px(px(S2))
                    .max_w(px(260.0))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .rounded(px(6.0))
                    .border_1()
                    .border_dashed()
                    .border_color(theme.card_border)
                    .tooltip(widgets::tip_with(label.clone(), tip, theme))
                    .child(glyph(kind.icon(), 12.0, dim))
                    .child(div().min_w_0().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(label))),
                move || format!("chat-context-reading-{at}"),
            )
            .into_any_element()
        });
        let labels = chip_labels(&suggested_files);
        let file_suggestions = suggested_files.into_iter().zip(labels).enumerate().map(|(ix, (path, label))| {
            let (accept_view, dismiss_view) = (view.clone(), view.clone());
            let (tip_path, click_path, key) = (path.clone(), path.clone(), path);
            let parts = vec![
                glyph(assets::FILE_TEXT, 12.0, dim).into_any_element(),
                div().min_w_0().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(label)).into_any_element(),
            ];
            suggestion_chip(
                ("chat-suggest-file", ix),
                format!("chat-suggest-file-{ix}"),
                parts,
                "Attach suggested file",
                tip_path,
                move |_: &ClickEvent, _, cx| {
                    accept_view.update(cx, |this, cx| this.accept_suggested_file(click_path.clone(), cx)).ok();
                },
                move |_: &ClickEvent, _, cx| {
                    dismiss_view.update(cx, |this, cx| this.dismiss_suggestion(key.clone(), cx)).ok();
                },
                theme,
            )
        });
        // A picture that was not attached, offered as its path: a pill with no fill at rest and a tone under the pointer, which puts the path in the words.
        let path_offers = self.path_offers.iter().enumerate().map(|(ix, path)| {
            let view = view.clone();
            let name = Path::new(path).file_name().map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
            let label = format!("Add the path of {name}");
            named(
                div()
                    .id(("chat-path-offer", ix))
                    .flex_none()
                    .h(px(PILL))
                    .px(px(S2))
                    .max_w(px(260.0))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .hover_tone(&theme, Tone::Sunken)
                    .on_click(move |_: &ClickEvent, window, cx| {
                        view.update(cx, |this, cx| this.use_path_offer(ix, window, cx)).ok();
                    })
                    .child(glyph(assets::FILE, 12.0, dim))
                    .child(div().min_w_0().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(label))),
                move || format!("chat-path-offer-{ix}"),
            )
            .into_any_element()
        });
        // A command that failed, as a chip of the quiet kind: what it adds in short words, the command cut to the one line that it begins with
        // (a heredoc is many) in mono, and the exit code as a dim suffix. The command is all of it in the tip and in what a click adds.
        let error_suggestion = suggested_error.map(|(cmd, code)| {
            let (accept_view, dismiss_view) = (view.clone(), view.clone());
            let (accept_cmd, key) = (cmd.clone(), error_key(&cmd, code));
            let line = suggestion_command(&cmd);
            let command = div().min_w_0().truncate().font_family(self.mono.clone()).text_size(px(META)).text_color(dim).child(SharedString::from(line));
            let mut parts = vec![
                glyph(assets::PROMPT, 12.0, dim).into_any_element(),
                div().flex_none().text_size(px(META)).text_color(dim).child("Add the error of").into_any_element(),
                named(command, || "chat-suggest-error-command".to_string()).into_any_element(),
            ];
            // The code is said where the tool gave one: a code that was made up would be a fact that nobody told.
            parts.extend(code.map(|code| div().flex_none().text_size(px(META)).text_color(theme.text_faint).child(SharedString::from(format!("exit {code}"))).into_any_element()));
            suggestion_chip(
                "chat-suggest-error",
                "chat-suggest-error".to_string(),
                parts,
                "Add failed command context",
                code.map_or_else(|| format!("{cmd} failed"), |code| format!("{cmd} exited with {code}")),
                move |_: &ClickEvent, window, cx| {
                    accept_view.update(cx, |this, cx| this.accept_suggested_error(accept_cmd.clone(), code, window, cx)).ok();
                },
                move |_: &ClickEvent, _, cx| {
                    dismiss_view.update(cx, |this, cx| this.dismiss_suggestion(key.clone(), cx)).ok();
                },
                theme,
            )
        });
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .pt(px(4.0))
                .pb(px(8.0))
                .pr(px(6.0))
                .children(cards)
                .children(reading)
                .children(path_offers)
                .children(file_suggestions)
                .children(error_suggestion)
                .into_any_element(),
        )
    }

    /// Where an ask was answered from, when it was not here (the rail): its line says so.
    fn answered_from(&self, ask: u64, cx: &App) -> Option<String> {
        self.terminal.read(cx).chat().and_then(|log| log.answered_from_of(ask)).map(str::to_string)
    }

    /// Changes a setting of the session: the agent is asked, and what it says is what it is.
    fn set(&mut self, id: String, value: String, cx: &mut Context<Self>) {
        self.tell(&chat::Input::Set { id, value }, cx);
    }

    // ---- what can be changed

    /// The chips of the settings, as the controls of the bar under the field (see `slots`), in the order that the bar draws them: the
    /// model, which is ONE chip with how much it thinks inside it (`Claude Sonnet 4.5 · High`) and one menu for both, then how much of
    /// the agent's plan is left where it has told (`left_entry`, which is no setting and opens nothing: the bar drops it first where the
    /// room is short), how freely the agent acts, which is there only when the agent has modes, and then any other setting that is not as
    /// it is by default, one chip each: the bar tells what differs, not everything, and the rest are only in the list behind the three
    /// dots. All chips are one family (`setting_chip`). What there is to show and in what words is `chat_options::footer`'s to say: this
    /// draws it. A chip opens the menu of its setting, and where the bar has no room for the chip, the overflow lists that same menu (the
    /// model is never left out, so it has no listing).
    fn settings_row(&self, cx: &mut Context<Self>) -> Option<Vec<slots::Entry>> {
        let log = self.terminal.read(cx).chat()?;
        if !log.ready || log.over {
            return None;
        }
        let theme = self.theme;
        let (who, settings) = (log.who.clone(), log.settings.clone());
        let footer = chat_options::footer(&who, &settings);
        let view = cx.entity().downgrade();
        let bare = theme.pill_hover.opacity(0.0);
        // What a chip is known by to the window is the place of its setting among the others, told by the id that the agent gave it.
        let at_of = |id: &str| settings.iter().position(|setting| setting.id == id).unwrap_or(settings.len());
        let mut entries = Vec::new();
        if let Some(control) = &footer.model {
            // An agent that says nothing of its models has itself to show in this chip: it is named as the model all the same.
            let id = if control.id.is_empty() { "model" } else { control.id.as_str() };
            let name = chip_words(control.chip.clone()).text_color(theme.text);
            let mut parts = vec![
                widgets::disc(14.0, crate::mark::auto_rgb(&control.mark), agent_face(&control.mark), None, theme).into_any_element(),
                named(name, || "chat-model-name".to_string()).into_any_element(),
            ];
            if let Some(level) = level_words(control) {
                // Where the chip is wider than its row it is the name that is cut, never how much the model thinks.
                let level = div().flex_none().text_color(theme.text_faint).child(SharedString::from(format!("\u{b7} {level}")));
                parts.push(named(level, || "chat-model-level".to_string()).into_any_element());
            }
            let chip = if control.rows.is_empty() && control.levels.is_empty() {
                // Nothing to choose from: the name of the agent is a label, with no caret and no menu (to go on with another agent is the
                // door at its name in the head).
                self.badge_chip(cx, at_of(&control.id), id, parts)
            } else {
                let menu = model_menu(control, theme, &view);
                self.setting_chip(cx, at_of(&control.id), id, parts, bare, theme.pill_hover, menu)
            };
            // The model is also the picker of the model: the name that the card's control has in words that do not depend on how an agent
            // calls its settings.
            entries.push(slots::Entry::new(slots::Slot::Model, named(chip, || "chat-model-picker".to_string()).into_any_element()));
        }
        // How much of the plan is left, after the model, where the agent has told (what the rail and the card read last: nothing is read for
        // this) and is on this computer, whose limits those are.
        if self.local && self.machine.is_none() {
            entries.extend(self.left_entry(&who, crate::limits::said_for(&who).as_ref()));
        }
        if let Some(control) = &footer.mode
            && let Some(setting) = settings.iter().find(|setting| setting.id == control.id)
        {
            // A chip like the others, whatever the mode: plain words. What it says besides its words is how freely the agent acts there
            // (`mode_lead`): a mode that edits without asking has a small quiet marker before them, and one that does what it likes has the
            // colour of a warning and its shield, so that it is not missed.
            let tone = mode_tone_of(&setting.current, setting.current_name());
            let (ink, fill, hover) = mode_chip_look(tone, theme);
            let mut parts = Vec::new();
            match mode_lead(&setting.current, setting.current_name()) {
                ModeLead::Shield => parts.push(glyph(SHIELD, 13.0, ink).into_any_element()),
                ModeLead::Mark => parts.push(chip_mark(&setting.id, theme).into_any_element()),
                ModeLead::Nothing => {}
            }
            parts.push(chip_words(control.bar.clone()).text_color(ink).into_any_element());
            let chip = self.setting_chip(cx, at_of(&setting.id), &setting.id, parts, fill, hover, mode_menu(control, theme, &view));
            // The mode has no title in its menu (the chip says what it is), and in a list among others it needs one.
            let rows = mode_menu(control, theme, &view);
            let listed = move |menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>| {
                rows(menu.item(quiet_label("Mode", "chat-more-mode".to_string(), theme)), window, cx)
            };
            // And the mode is the option of the mode.
            entries.push(slots::Entry::new(slots::Slot::Mode, named(chip, || "chat-opt-mode".to_string()).into_any_element()).listed(listed));
        }
        for (place, control) in footer.others.iter().enumerate() {
            let Some(words) = &control.chip else {
                // The option is as it is by default: the bar says nothing of it, and the list behind the three dots has it all the same, in
                // the agent's order among the others that are shown.
                entries.push(slots::Entry::new(slots::Slot::Menu(place), div().into_any_element()).listed(other_menu(control, theme, &view)));
                continue;
            };
            let mut parts = Vec::new();
            if control.marked {
                parts.push(chip_mark(&control.id, theme).into_any_element());
            }
            parts.push(chip_words(words.clone()).into_any_element());
            let chip = self.setting_chip(cx, at_of(&control.id), &control.id, parts, bare, theme.pill_hover, other_menu(control, theme, &view));
            entries.push(slots::Entry::new(slots::Slot::Other(place), chip.into_any_element()).listed(other_menu(control, theme, &view)));
        }
        if entries.is_empty() {
            return None;
        }
        Some(entries)
    }

    /// A chip of a setting: what it shows (`parts`), in the fill it has and the fill it has when it is pointed at, that opens `menu` and is
    /// known as `chat-setting-{id}`. It has a caret always: that is what says it is a menu. No tip on it: it would be drawn over the menu,
    /// which has the name of the setting at its head. The chip is as wide as what it shows, whatever the pane: it is never made narrower
    /// to fit (a lint of the layout reads a chip that is narrower than its words as squeezed), and the bar it is in leaves it behind its
    /// overflow instead (`slots`). Only the chip of the model that is wider than the whole row is cut, with an ellipsis (`chip_words`), so
    /// that it cannot push the send out of the card.
    #[allow(clippy::too_many_arguments)]
    fn setting_chip(
        &self,
        cx: &mut Context<Self>,
        at: usize,
        id: &str,
        parts: Vec<AnyElement>,
        fill: gpui_kit::Hsla,
        hover: gpui_kit::Hsla,
        menu: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Div {
        let theme = self.theme;
        let look = ButtonCustomVariant::new(cx).color(fill).foreground(dim(theme)).hover(hover).active(theme.pill_active);
        let button = Button::new(("setting", at))
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(slots::HEIGHT))
            .px(px(S2))
            .rounded(px(slots::HEIGHT / 2.0))
            .text_size(px(META))
            .dropdown_caret(true)
            .tab_stop(false)
            .children(parts);
        let id = id.to_string();
        let chip = button.dropdown_menu_with_anchor(Anchor::BottomLeft, menu);
        named(div().flex_none().max_w_full().child(chip), move || format!("chat-setting-{id}"))
    }

    /// The chip after the model that says how much of the plan is left, for the agent `who` that has told `said`: its words only (no caret
    /// and no menu: it is read, not pressed), the tip when the pointer rests on it, and none where nothing was told. A control of the bar
    /// like the others, but the first to go where the room is short, and it has no place behind the overflow (`slots::plan`).
    fn left_entry(&self, who: &str, said: Option<&crate::limits::Said>) -> Option<slots::Entry> {
        let chip = left_chip(said)?;
        let theme = self.theme;
        let (ink, fill) = left_chip_look(chip.danger, theme);
        let name = crate::sessions::Product::named(who).map_or(who, |product| product.name());
        let body = div()
            .id("chat-plan-left")
            .flex_none()
            .h(px(slots::HEIGHT))
            .px(px(S2))
            .flex()
            .items_center()
            .rounded(px(slots::HEIGHT / 2.0))
            .bg(fill)
            .text_size(px(META))
            .text_color(ink)
            .whitespace_nowrap()
            .child(SharedString::from(chip.words))
            .tooltip(widgets::tip_with(format!("{name}: plan left"), chip.tip, theme));
        Some(slots::Entry::new(slots::Slot::Left, named(body, || "chat-plan-left".to_string()).into_any_element()))
    }

    /// What the chip of the model is for an agent that has no model to choose and no levels: the same chip, as high and as wide as its
    /// words, but a label: no caret, no fill, nothing under the pointer and no menu, so that it does not promise what it cannot do.
    fn badge_chip(&self, cx: &mut Context<Self>, at: usize, id: &str, parts: Vec<AnyElement>) -> Div {
        let theme = self.theme;
        let bare = theme.pill_hover.opacity(0.0);
        let look = ButtonCustomVariant::new(cx).color(bare).foreground(dim(theme)).hover(bare).active(bare);
        let badge = Button::new(("setting", at))
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(slots::HEIGHT))
            .px(px(S2))
            .rounded(px(slots::HEIGHT / 2.0))
            .text_size(px(META))
            .tab_stop(false)
            .children(parts);
        let id = id.to_string();
        named(div().flex_none().max_w_full().child(badge), move || format!("chat-setting-{id}"))
    }

    /// Asks the agent to stop what it is doing, if it is doing something or waits to be answered.
    fn stop(&mut self, cx: &mut Context<Self>) {
        let busy = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
        if busy {
            self.tell(&chat::Input::Cancel, cx);
        }
    }

    /// Opens what a row has to show, or closes it.
    fn toggle(&mut self, key: &str, row: usize, cx: &mut Context<Self>) {
        if !self.flipped.remove(key) {
            self.flipped.insert(key.to_string());
        }
        self.moves.get_mut().touched(key, widgets::now());
        self.thoughts.get_mut().touched(key);
        if let Some(rows) = self.list_rows_of(row) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn hunk_state(&self, tool_id: &str, h: usize) -> chat_tools::HunkState {
        self.hunk_states.get(&(tool_id.to_string(), h)).copied().unwrap_or_default()
    }

    pub(crate) fn turn_change_state(&self, footer_ix: usize) -> chat_tools::HunkState {
        self.kept_turns.get(&footer_ix).copied().unwrap_or_default()
    }

    fn find_tool_hunk(&self, tool_id: &str, h: usize, cx: &App) -> Option<(PathBuf, Option<String>, chat_tools::ToolHunk)> {
        let term = self.terminal.read(cx);
        let log = term.chat()?;
        let cwd = if log.cwd.is_empty() { term.cwd.clone().unwrap_or_default() } else { PathBuf::from(&log.cwd) };
        let tool = log.items.iter().enumerate().find_map(|(ix, item)| match item {
            Item::Tool(tool) if tool.id == tool_id || (tool.id.is_empty() && ix.to_string() == tool_id) => Some(tool),
            _ => None,
        })?;
        let (_, said) = chat_tools::words(tool, tool.state);
        let fallback = (!said.is_empty()).then_some(said);
        let hunks = chat_tools::hunks_of(tool);
        let hunk = hunks.into_iter().find(|one| one.index == h)?;
        Some((cwd, fallback, hunk))
    }

    pub(crate) fn accept_hunk(&mut self, tool_id: String, h: usize, root: usize, cx: &mut Context<Self>) {
        let prev = self.hunk_state(&tool_id, h);
        if prev == chat_tools::HunkState::Accepted {
            return;
        }
        if prev == chat_tools::HunkState::Rejected && self.local
            && let Some((cwd, fallback, hunk)) = self.find_tool_hunk(&tool_id, h, cx)
            && let Some(raw_path) = hunk.path.as_deref().or(fallback.as_deref())
        {
            let candidate = cwd.join(raw_path.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"')));
            if (candidate.exists() || Path::new(raw_path).is_absolute())
                && let Err(err) = chat_tools::apply_hunk(&cwd, fallback.as_deref(), &hunk, false)
            {
                self.terminal.update(cx, |terminal, cx| terminal.note(&err, cx));
                return;
            }
        }
        self.hunk_states.insert((tool_id, h), chat_tools::HunkState::Accepted);
        if let Some(rows) = self.list_rows_of(root) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn reject_hunk(&mut self, tool_id: String, h: usize, root: usize, cx: &mut Context<Self>) {
        if self.hunk_state(&tool_id, h) == chat_tools::HunkState::Rejected {
            return;
        }
        if self.local
            && let Some((cwd, fallback, hunk)) = self.find_tool_hunk(&tool_id, h, cx)
            && let Some(raw_path) = hunk.path.as_deref().or(fallback.as_deref())
        {
            let cleaned = raw_path.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
            let direct = Path::new(cleaned);
            let exists = if direct.is_absolute() {
                direct.exists()
            } else {
                cwd.join(direct).exists()
                    || cleaned
                        .strip_prefix("a/")
                        .or_else(|| cleaned.strip_prefix("b/"))
                        .is_some_and(|s| cwd.join(s).exists())
            };
            if exists
                && let Err(err) = chat_tools::revert_hunk(&cwd, fallback.as_deref(), &hunk)
            {
                self.terminal.update(cx, |terminal, cx| terminal.note(&err, cx));
                return;
            }
        }
        self.hunk_states.insert((tool_id, h), chat_tools::HunkState::Rejected);
        if let Some(rows) = self.list_rows_of(root) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn keep_turn_changes(&mut self, footer_ix: usize, cx: &mut Context<Self>) {
        let tool_hunks: Vec<(String, usize, usize)> = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                let end = footer_ix.min(log.items.len());
                let start = log.items[..end]
                    .iter()
                    .rposition(|item| matches!(item, Item::User { queued: false, .. }))
                    .map_or(0, |at| at + 1);
                let mut out = Vec::new();
                for (at, item) in log.items[start..end].iter().enumerate() {
                    let row_ix = start + at;
                    if let Item::Tool(tool) = item {
                        let id = if tool.id.is_empty() { row_ix.to_string() } else { tool.id.clone() };
                        for hunk in chat_tools::hunks_of(tool) {
                            out.push((id.clone(), hunk.index, row_ix));
                        }
                    }
                }
                out
            })
            .unwrap_or_default();
        for (id, h, row_ix) in tool_hunks {
            if self.hunk_state(&id, h) == chat_tools::HunkState::Pending {
                self.hunk_states.insert((id, h), chat_tools::HunkState::Accepted);
                if let Some(rows) = self.list_rows_of(row_ix) {
                    self.list.update(cx, |list, cx| {
                        list.remeasure_items(rows, cx);
                    });
                }
            }
        }
        self.kept_turns.insert(footer_ix, chat_tools::HunkState::Accepted);
        if let Some(rows) = self.list_rows_of(footer_ix) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn revert_turn_changes(&mut self, footer_ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Check if this turn has an associated git checkpoint right after its footer.
        let checkpoint_turn = self.terminal.read(cx).chat().and_then(|log| match log.items.get(footer_ix + 1) {
            Some(Item::Checkpoint { turn, scope, root, files }) if *files > 0 => Some(crate::chat_checkpoint::Turn {
                root: PathBuf::from(root),
                scope: scope.clone(),
                n: *turn,
            }),
            _ => None,
        });
        if let Some(turn) = checkpoint_turn
            && let Ok(reading) = crate::chat_checkpoint::read(&turn)
        {
            if !reading.conflicts.is_empty() {
                self.open_undo(turn, window, cx);
                return;
            }
            if let Ok(report) = crate::chat_checkpoint::undo(&turn.root, &reading.start, &reading.end, &[]) {
                let said = Item::Undone {
                    turn: turn.n,
                    again: false,
                    words: crate::chat_checkpoint::restored_words(&report),
                    root: turn.root.to_string_lossy().into_owned(),
                    around: None,
                };
                self.terminal.update(cx, |terminal, cx| terminal.chat_put(said, cx));
                self.kept_turns.insert(footer_ix, chat_tools::HunkState::Rejected);
                cx.notify();
                return;
            }
        }

        // Otherwise revert the turn's file patches directly on disk (inverse patch application with conflict check).
        let (cwd, pending_hunks, all_ids) = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                let cwd = if log.cwd.is_empty() {
                    self.terminal.read(cx).cwd.clone().unwrap_or_default()
                } else {
                    PathBuf::from(&log.cwd)
                };
                let end = footer_ix.min(log.items.len());
                let start = log.items[..end]
                    .iter()
                    .rposition(|item| matches!(item, Item::User { queued: false, .. }))
                    .map_or(0, |at| at + 1);
                let mut hunks = Vec::new();
                let mut ids = Vec::new();
                for (at, item) in log.items[start..end].iter().enumerate() {
                    let row_ix = start + at;
                    if let Item::Tool(tool) = item {
                        let id = if tool.id.is_empty() { row_ix.to_string() } else { tool.id.clone() };
                        let (_, said) = chat_tools::words(tool, tool.state);
                        let fallback = (!said.is_empty()).then_some(said);
                        for hunk in chat_tools::hunks_of(tool) {
                            let idx = hunk.index;
                            if self.hunk_state(&id, idx) != chat_tools::HunkState::Rejected {
                                hunks.push((fallback.clone(), hunk));
                            }
                            ids.push((id.clone(), idx, row_ix));
                        }
                    }
                }
                (cwd, hunks, ids)
            })
            .unwrap_or_default();

        if self.local && !pending_hunks.is_empty() {
            let any_exists = pending_hunks.iter().any(|(fallback, hunk)| {
                hunk.path.as_deref().or(fallback.as_deref()).is_some_and(|raw| {
                    let cleaned = raw.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
                    let direct = Path::new(cleaned);
                    if direct.is_absolute() {
                        direct.exists()
                    } else {
                        cwd.join(direct).exists()
                            || cleaned
                                .strip_prefix("a/")
                                .or_else(|| cleaned.strip_prefix("b/"))
                                .is_some_and(|s| cwd.join(s).exists())
                    }
                })
            });
            if any_exists
                && let Err(err) = chat_tools::revert_turn_hunks(&cwd, &pending_hunks)
            {
                self.terminal.update(cx, |terminal, cx| terminal.note(&err, cx));
                return;
            }
        }
        for (id, h, row_ix) in all_ids {
            self.hunk_states.insert((id, h), chat_tools::HunkState::Rejected);
            if let Some(rows) = self.list_rows_of(row_ix) {
                self.list.update(cx, |list, cx| {
                    list.remeasure_items(rows, cx);
                });
            }
        }
        self.kept_turns.insert(footer_ix, chat_tools::HunkState::Rejected);
        if let Some(rows) = self.list_rows_of(footer_ix) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    /// Whether what a row shows is shown: what is usual for it (`usual`), turned over if the user did.
    fn is_open(&self, key: &str, usual: bool) -> bool {
        usual != self.flipped.contains(key) || self.found_open(key)
    }

    /// `is_open`, and the move that the disclosure is in, when it is in one: it was seen to change a moment ago, whether the user pressed it
    /// or it shut of itself (a thought that ended), and motion is wanted (see `motion::Disclosures`).
    fn disclosure(&self, key: &str, usual: bool, tempo: widgets::Tempo) -> (bool, Option<motion::Moving>) {
        let open = self.is_open(key, usual);
        (open, self.looked(key, open, tempo))
    }

    /// The move that a disclosure is in that is `open` as of now, when it is in one.
    fn looked(&self, key: &str, open: bool, tempo: widgets::Tempo) -> Option<motion::Moving> {
        self.moves.borrow_mut().look(key, open, tempo, widgets::now(), widgets::moves())
    }

    /// What the body of the thought `key` is going through, as of now, when it is `open` or shut: the stages of its fold after it ended.
    fn folding(&self, key: &str, open: bool) -> motion::Stage {
        self.thoughts.borrow_mut().look(key, motion::clock(), open, widgets::moves())
    }

    /// Whether the rows of the run of work that begins at `first` are shown: what the user chose, and, where they did not choose,
    /// what the turn makes of it (`shut`: see `Slot::shut`).
    fn run_open(&self, first: usize, shut: bool) -> bool {
        self.fold_open(first, shut) || self.found_in_run(first)
    }

    /// Whether the run that begins at `first` is open as its line was left by a click (or by what it is when it is not clicked), whatever the
    /// find opens for the match that it looks at.
    fn fold_open(&self, first: usize, shut: bool) -> bool {
        self.folds.get(&first).copied().unwrap_or(!shut)
    }

    /// What tells the fade-in of the row at `ix` from that of the row that was in its place before, while it is on: the row came a
    /// moment ago, and motion is wanted. A row that came longer ago, or was there when the window began, is as it is.
    fn arrival(&self, ix: usize) -> Option<usize> {
        // `arrived` is by the place among the rows that are built, which begin at `from`.
        let (sig, at) = self.arrived.get(&ix.checked_sub(self.from)?)?;
        (widgets::moves() && widgets::now().saturating_duration_since(*at) < ARRIVED).then(|| fade_key(ix, *sig))
    }

    /// Opens a run of work that is one line (`first` is its line, it is of `count` rows), or shuts it. The rows in it were not rows
    /// while it was shut: they are measured as they are now.
    fn toggle_fold(&mut self, first: usize, count: usize, cx: &mut Context<Self>) {
        let shut = self.slots.get(first).is_some_and(|slot| slot.shut);
        let open = self.fold_open(first, shut);
        self.folds.insert(first, !open);
        self.moves.get_mut().touched(&format!("fold-{first}"), widgets::now());
        if let Some(rows) = self.list_rows_range(first, count) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    // ---- the line under the messages

    /// The plan of the turn, pinned over the field while the agent is at it and it has steps to take (`chat_tools::strip`), and only while the
    /// card of the plan in the conversation is out of sight (`strip_wants`): how far it has come and which step is at work, in a line, that
    /// opens to all of it (`rich::plan_strip`). It is gone when the plan is done, the card says how it came out.
    fn plan_strip(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let found = self.terminal.read(cx).chat().and_then(|log| {
            let strip = chat_tools::strip(&log.items, log.working.is_some())?;
            match log.items.get(strip.item) {
                Some(Item::Plan(steps)) => Some((strip, steps.clone())),
                _ => None,
            }
        });
        let wanted = found.as_ref().is_some_and(|(strip, _)| {
            let card_in_view = self.spans.borrow_mut().watch(strip.item);
            strip::strip_wants(card_in_view, true, false).plan
        });
        let Some((strip, steps)) = found.filter(|_| wanted) else {
            forget_named("plan-strip");
            forget_named("plan-toggle");
            return None;
        };
        Some(rich::plan_strip(&strip, &steps, self.strip_open, self.theme, &cx.entity().downgrade()))
    }

    /// Opens the plan over the field to all its steps, or shuts it to a line. What was chosen stays for this conversation.
    fn toggle_strip(&mut self, cx: &mut Context<Self>) {
        self.strip_open = !self.strip_open;
        if self.terminal.read(cx).chat().is_some_and(|log| !log.todos.is_empty()) {
            self.set_todos_open(!self.todos_open);
        }
        cx.notify();
    }

    /// Toggles the Phases & Todos drawer (`chat-todos-drawer`) between expanded and collapsed.
    pub(crate) fn toggle_todos(&mut self, cx: &mut Context<Self>) {
        self.set_todos_open(!self.todos_open);
        cx.notify();
    }

    /// Opens or shuts the drawer of to-dos. Where motion is wanted a drawer that shuts keeps its body for as long as the move takes, so
    /// that the body can go the way it came (the drawer is looked at as a disclosure, see `todos_drawer`).
    fn set_todos_open(&mut self, open: bool) {
        self.moves.get_mut().touched("todos", widgets::now());
        self.todos_open = open;
    }

    /// Toggles the Subagents Roster (`chat-subagents-roster`) between expanded and collapsed.
    pub(crate) fn toggle_subagents(&mut self, cx: &mut Context<Self>) {
        self.subagents_open = !self.subagents_open;
        cx.notify();
    }

    /// Sends a steer prompt for a running subagent (`chat-subagent-steer-{id}`) or prefills the composer draft.
    pub(crate) fn steer_subagent(&mut self, id: String, agent: String, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.composer.read(cx).value().trim().to_string();
        if draft.is_empty() {
            let prompt = format!("Steer {agent}#{id}: ");
            self.add_text(&prompt, window, cx);
            let _ = self.terminal.read(cx).send_chat(&chat::Input::Say {
                text: format!("Steer {agent}#{id}"),
                files: Vec::new(),
            });
            self.terminal.update(cx, |terminal, cx| terminal.note(&format!("Steering subagent {agent}#{id}"), cx));
        } else {
            let _ = self.terminal.read(cx).send_chat(&chat::Input::SteerSubagent {
                id: id.clone(),
                message: draft.clone(),
            });
            let prompt = format!("[Steer {agent}#{id}] {draft}");
            let _ = self.terminal.read(cx).send_chat(&chat::Input::Say {
                text: prompt.clone(),
                files: Vec::new(),
            });
            self.terminal.update(cx, |terminal, cx| terminal.note(&prompt, cx));
            self.composer.update(cx, |input, cx| input.set_value("", window, cx));
            self.empty = true;
        }
        cx.notify();
    }

    /// Cancels a running subagent (`chat-subagent-cancel-{id}`) and records a cancellation note.
    pub(crate) fn cancel_subagent(&mut self, id: String, agent: String, cx: &mut Context<Self>) {
        self.cancelled_subagents.insert(id.clone());
        let _ = self.terminal.read(cx).send_chat(&chat::Input::CancelSubagent { id: id.clone() });
        self.terminal.update(cx, |terminal, cx| {
            terminal.note(&format!("Stopped subagent {agent}#{id}"), cx);
        });
        cx.notify();
    }

    /// Sends a goal lifecycle command (`pause`, `resume`, `drop`, `create`) to the agent (`chat-goal-pause`, `chat-goal-resume`, `chat-goal-clear`).
    pub(crate) fn goal_op(&mut self, op: &str, objective: Option<String>, cx: &mut Context<Self>) {
        let _ = self.terminal.read(cx).send_chat(&chat::Input::Goal {
            op: op.to_string(),
            objective,
        });
        cx.notify();
    }

    /// One quiet line above the composer (`chat-goal-line`) when `ChatLog.goal` is `Some`: objective, state, spent tokens/budget/time,
    /// and pause / resume / clear controls.
    fn goal_line(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let goal = self.terminal.read(cx).chat().and_then(|log| log.goal.clone())?;
        let theme = self.theme;
        let dim_col = dim(theme);
        let view = cx.entity().downgrade();
        let state_str = if goal.status.is_empty() { "active" } else { goal.status.as_str() };
        let tone = if goal.is_paused() {
            theme.waiting
        } else if goal.is_done() {
            theme.done
        } else {
            theme.text_dim
        };
        let toggle_btn = if goal.is_paused() {
            let v = view.clone();
            Some(named(
                div()
                    .id("chat-goal-resume-btn")
                    .px(px(S1))
                    .py(px(1.0))
                    .rounded(px(3.0))
                    .cursor_pointer()
                    .text_color(legible(theme.accent, theme))
                    .hover(|s| s.bg(theme.pill_hover))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        v.update(cx, |this, cx| this.goal_op("resume", None, cx)).ok();
                    })
                    .child("Resume"),
                || "chat-goal-resume".to_string(),
            ))
        } else if !goal.is_done() {
            let v = view.clone();
            Some(named(
                div()
                    .id("chat-goal-pause-btn")
                    .px(px(S1))
                    .py(px(1.0))
                    .rounded(px(3.0))
                    .cursor_pointer()
                    .text_color(dim_col)
                    .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        v.update(cx, |this, cx| this.goal_op("pause", None, cx)).ok();
                    })
                    .child("Pause"),
                || "chat-goal-pause".to_string(),
            ))
        } else {
            None
        };
        let clear_v = view;
        let clear_btn = named(
            div()
                .id("chat-goal-clear-btn")
                .px(px(S1))
                .py(px(1.0))
                .rounded(px(3.0))
                .cursor_pointer()
                .text_color(theme.text_faint)
                .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                .on_click(move |_: &ClickEvent, _, cx| {
                    clear_v.update(cx, |this, cx| this.goal_op("drop", None, cx)).ok();
                })
                .child("Clear"),
            || "chat-goal-clear".to_string(),
        );
        Some(
            named(
                div()
                    .w_full()
                    .min_w_0()
                    .mb(px(S1))
                    .px(px(S3))
                    .py(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .rounded(px(S1))
                    .bg(theme.chip)
                    .text_size(px(META))
                    .child(glyph(assets::ZAP, 12.0, tone))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(format!("Goal \u{b7} {state_str}"))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(dim_col)
                            .child(SharedString::from(goal.objective.clone())),
                    )
                    .when_some(goal.budget_words(), |this, bw| {
                        this.child(
                            div()
                                .flex_none()
                                .font_family(self.mono.clone())
                                .text_color(theme.text_faint)
                                .child(SharedString::from(bw)),
                        )
                    })
                    .children(toggle_btn)
                    .child(clear_btn),
                || "chat-goal-line".to_string(),
            )
            .into_any_element(),
        )
    }

    /// Collapsible Phases & Todos drawer above the composer (`chat-todos-drawer`) when `ChatLog.todos` is non-empty.
    fn todos_drawer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let phases = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| log.todos.clone())
            .unwrap_or_default();
        if phases.is_empty() {
            forget_named("chat-todos-");
            forget_named("chat-todo-");
            return None;
        }
        let moving = self.looked("todos", self.todos_open, widgets::Tempo::DRAWER);
        if !self.todos_open && moving.is_none() {
            forget_named("chat-todo-");
        }
        Some(rich::todos_drawer(&phases, self.todos_open, moving, self.theme, &self.mono, &cx.entity().downgrade()))
    }

    /// Collapsible Subagents Roster bar/popover above the composer (`chat-subagents-pill` / `chat-subagents-roster`) when `ChatLog.subagents` is non-empty.
    fn subagents_roster(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut agents = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| log.subagents.clone())
            .unwrap_or_default();
        if agents.is_empty() {
            forget_named("chat-subagents-");
            forget_named("chat-subagent-");
            return None;
        }
        for sub in &mut agents {
            if self.cancelled_subagents.contains(&sub.id) {
                sub.status = crate::acp::plan::AgentStatus::Aborted;
                if let Some(glance) = &mut sub.glance {
                    glance.tool = None;
                }
            }
        }
        if !self.subagents_open {
            forget_named("chat-subagents-roster");
            forget_named("chat-subagent-");
        }
        Some(rich::subagents_roster(&agents, self.subagents_open, self.theme, &self.mono, &cx.entity().downgrade()))
    }

    /// Follow-up messages that wait for their turn while the agent works, docked as a top cap of the composer card.
    fn queued_strip(&self, rounded_top: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let dim = dim(theme);
        let view = cx.entity().downgrade();
        let rows: Vec<(usize, String, Vec<String>)> = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
                    self.render_summary.queued_rows.clone()
                } else {
                    log.items
                        .iter()
                        .enumerate()
                        .filter_map(|(ix, item)| match item {
                            Item::User { text, queued: true, files } => Some((log.queue_place(ix), text.clone(), files.clone())),
                            _ => None,
                        })
                        .collect()
                }
            })
            .unwrap_or_default();
        let summaries: Vec<String> = rows.iter().map(|(_, text, files)| queued_summary(text, files.len())).collect();
        let mut gone = self.queue_moves.borrow_mut().look(&summaries, widgets::now(), widgets::moves()).to_vec();
        if rows.is_empty() && gone.is_empty() {
            forget_named("chat-queued-strip");
            return None;
        }
        let total = rows.len();
        let all_gone = rows.is_empty();
        let mut entries: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(n, (place, text, files))| {
                let summary = queued_summary(&text, files.len());
                let carried = queued_files(&text, files.len());
                let group: SharedString = format!("queued-{n}").into();
                let menu = queue_menu(n, place, total, text.clone(), files, &view);
                // The one next thing, and a menu for the rest, show when the pointer is on the row: at rest a row is the words that wait.
                let ways = div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .opacity(0.0)
                    .group_hover(group.clone(), |style| style.opacity(1.0))
                    .child(send_now_button(("queue-send-now", n), place, text, theme, &view))
                    .child(named(
                        div().flex_none().child(more_button(("queue-more", n), theme, cx).dropdown_menu_with_anchor(Anchor::BottomRight, menu)),
                        move || format!("queue-more-{n}"),
                    ));
                div()
                    .id(("queued-row", n))
                    .group(group)
                    .w_full()
                    .h(px(QUEUED_ROW))
                    .px(px(S3))
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .text_size(px(META))
                    .text_color(dim)
                    .hover(move |style| style.bg(theme.pill_hover))
                    .child(glyph(assets::STEER, 12.0, theme.text_faint))
                    .child(div().flex_1().min_w_0().truncate().child(SharedString::from(summary)))
                    .children(carried.map(|words| div().flex_none().text_color(theme.text_faint).child(SharedString::from(words))))
                    .child(ways)
                    .into_any_element()
            })
            .collect();
        // A line that left is put back where it stood, to shrink and clear away there while the lines under it come up.
        gone.sort_by_key(|line| line.at);
        for line in &gone {
            let row = motion::gone_row(line, theme);
            entries.insert(line.at.min(entries.len()), row);
        }
        // As wide as the card and of its tone, with no stroke: the strip rounds with the card where nothing is over it, and ends in a line of
        // one point where it meets the card.
        let strip = div()
            .id("chat-queued-strip")
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(rounded_top, |this| this.rounded_t(px(design::R_PANEL)))
            .bg(field_ground(theme))
            .children(entries)
            .child(named(dock_divider(theme), || "chat-queued-divider".to_string()));
        let strip = named(strip, || "chat-queued-strip".to_string());
        // When the last line has left there is nothing for the strip to hold: it clears with it.
        Some(widgets::eased(all_gone, strip, "chat-queued-strip-gone", widgets::Tempo::LEAVE.time, |strip, done| {
            strip.opacity(1.0 - widgets::Tempo::LEAVE.curve.at(done))
        }))
    }

    /// What is going on, as a pill on the top edge of the field: it is starting, it is at work (for how long, and how to stop it), it
    /// waits to be answered, it is over. Nothing when nothing is.
    fn edge(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let log = self.terminal.read(cx).chat()?;
        // The pill shrinks, and what does not fit is cut, where the pane is narrow: what is at work gives way to how many agents run and to
        // how to stop (a pill that cannot shrink ran out of the pane's edge). It is the card's own tone, with no stroke: over the pane it
        // stands off it as the card does, and on the card's top edge it is one with the card, a lip on it.
        let pill = named(div().id("chat-edge"), || "chat-edge".to_string())
            .min_w_0()
            .overflow_hidden()
            .h(px(CHIP))
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .rounded(px(CHIP / 2.0))
            .bg(field_ground(theme))
            .text_size(px(META))
            .text_color(dim(theme));
        // A conversation that is over has no field: a band stands in its place and says it (see `chat_states::ended`), and no pill says it twice.
        if log.over {
            return None;
        }
        let term = self.terminal.read(cx);
        if term.reconnecting || term.lost {
            let text = if term.reconnecting { "Reconnecting\u{2026}" } else { "Disconnected" };
            let dot = if term.reconnecting {
                widgets::spinner(12.0, theme.warn, "chat-reconnect-spin")
            } else {
                widgets::dot(theme.danger, 6.0).into_any_element()
            };
            return Some(
                named(pill.child(dot).child(text), || "chat-reconnecting-line".to_string()).into_any_element(),
            );
        }
        // Starting, unless it is the user who is waited for (the way to sign in to the agent is asked before it is up). Where nothing is
        // said yet the conversation itself says it (see `starting_view`).
        let open_ask = if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
            self.render_summary.open_ask.clone()
        } else {
            log.items.iter().enumerate().rev().find_map(|(ix, item)| match item {
                Item::Ask(ask) if ask.answer.is_none() => Some((ix, ask.clone())),
                _ => None,
            })
        };
        if !log.ready && open_ask.is_none() {
            if log.items.is_empty() {
                return None;
            }
            let who = if log.who.is_empty() { "the agent" } else { &log.who };
            return Some(
                pill.child(widgets::spinner(12.0, theme.working(), "chat-start"))
                    .child(SharedString::from(format!("Starting {who}\u{2026}")))
                    .into_any_element(),
            );
        }
        // What waits for the user is said by the card over the field and by the dot of the tab, and by nothing else (see `ask_dock`).
        if log.asked().is_some() {
            forget_named("chat-subagents");
            return None;
        }
        let Some(working) = log.working.as_ref() else {
            forget_named("chat-subagents");
            return None;
        };
        #[cfg(feature = "offscreen")]
        let secs = if widgets::deterministic_clock() { 0 } else { working.for_how_long().as_secs() };
        #[cfg(not(feature = "offscreen"))]
        let secs = working.for_how_long().as_secs();
        // One thing shimmers at a time: the verb of what it is doing, when it says one (`Reading`, `Searching`, `Editing`), else the word
        // that it is at work.
        let verb = working.doing.as_deref().map(doing_parts).filter(|(verb, _)| !verb.is_empty());
        let label = if widgets::moves() && verb.is_none() {
            ShimmerText::new("Working").id("chat-working").duration(widgets::Dur::SHIMMER).spread(widgets::SHIMMER_SPREAD).font_weight(FontWeight::MEDIUM).into_any_element()
        } else {
            div().font_weight(FontWeight::MEDIUM).text_color(theme.text).child("Working").into_any_element()
        };
        Some(
            pill.child(widgets::dot_grid(12.0, theme.working(), "chat-working-spin"))
                .child(label)
                .when_some(verb, |this, (verb, rest)| {
                    let verb: AnyElement = if widgets::moves() {
                        ShimmerText::new(verb.to_string()).id("chat-doing").duration(widgets::Dur::SHIMMER).spread(widgets::SHIMMER_SPREAD).into_any_element()
                    } else {
                        SharedString::from(verb.to_string()).into_any_element()
                    };
                    this.child(
                        div()
                            .min_w_0()
                            .max_w(px(280.0))
                            .flex()
                            .gap(px(S1))
                            .child("\u{b7}")
                            .child(div().flex_none().child(verb))
                            .when(!rest.is_empty(), |this| this.child(div().min_w_0().truncate().child(SharedString::from(rest.to_string())))),
                    )
                })
                .children(chat_tools::running_words(if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
                    self.render_summary.running_subagents
                } else {
                    self.tree.running(&log.items)
                }).map(|words| {
                    named(div().flex_none().child(SharedString::from(format!("\u{b7} {words}"))), || "chat-subagents".to_string())
                }))
                .child(div().flex_none().child(SharedString::from(format!("\u{b7} {secs}s"))))
                .child(div().flex_none().child("\u{b7} esc to stop"))
                .into_any_element(),
        )
    }
}

/// What the pill over the field says that the agent is doing, in the two parts it is set in: the first word, which is the verb
/// (`Reading`, `Searching`, `Editing`) and shimmers while motion is wanted, and the rest of it.
fn doing_parts(doing: &str) -> (&str, &str) {
    let doing = doing.trim();
    match doing.split_once(char::is_whitespace) {
        Some((verb, rest)) => (verb, rest.trim_start()),
        None => (doing, ""),
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // Controls that only some rows have are made again by the rows that are drawn now, and are not known where they were.
        forget_named("chat-unqueue-");
        forget_named("chat-send-now-");
        forget_named("chat-goal-");
        forget_named("chat-subagent-tree-stop-");
        forget_named("queue-up-");
        forget_named("queue-down-");
        forget_named("queue-edit-");
        forget_named("queue-send-now-");
        forget_named("queue-remove-");
        forget_named("queue-more-");
        forget_named("chat-send-now-");
        forget_named("chat-find-");
        forget_named("chat-retry");
        forget_named("chat-error-");
        forget_named("msg-");
        forget_named("chat-copy-");
        forget_named("chat-footer-");
        forget_named("chat-code-");
        forget_named("chat-tool-");
        forget_named("chat-fold-");
        forget_named("chat-thought-");
        forget_named("chat-visual-");
        forget_named("chat-earlier");
        forget_named("turn-undo-");
        forget_named("undo-");
        forget_named("chat-hunk-accept-");
        forget_named("chat-hunk-reject-");
        forget_named("turn-changes-");
        forget_named("turn-keep-all-");
        forget_named("turn-revert-");
        forget_named("revert-");
        forget_named("turn-open-changes-");
        forget_named("chat-file-");
        forget_named("chat-context-");
        forget_named("chat-ask-");
        forget_named("chat-answered-");
        forget_named("chat-drift-");
        forget_named("chat-suggest-");
        forget_named("chat-stop-spinner");
        forget_named("chat-sticky-");
        forget_named("chat-todos-");
        forget_named("chat-todo-");
        forget_named("chat-subagents-");
        forget_named("chat-subagent-");
        forget_named("chat-latest");
        forget_named("chat-said-");
        forget_named("chat-edit-");
        forget_named("chat-edits-more-");
        forget_named("offer-");
        forget_named("omp-");
        // The chips of the settings and the rows of their menus are named by the id that the agent gave the setting (`effort`, `thinking`,
        // `reasoning_effort`, or none, for the chip of an agent that says nothing of its options), and the model's chip has its name and how
        // much it thinks in it: a level that the chip does not say any more, or a mode that the agent no longer has, is not where it was.
        forget_named("chat-setting-");
        forget_named("chat-model-");
        forget_named("chat-opt-");
        // The words, the dot, the note and the brain of the rows of those menus (`chat-menu-mode-plan-note`): they go with the menu, as its rows do.
        forget_named("chat-menu-");
        forget_named("chat-reconnecting-line");
        forget_named("chat-new-line");
        // Back at the end of the conversation, there is nothing in it that was not seen.
        if self.unread > 0 && !self.list.read(cx).is_scrolled_up() {
            self.unread = 0;
        }
        let view = cx.entity().downgrade();
        let terminal = self.terminal.clone();
        let mono = self.mono.clone();
        let (covered, hides) = (self.states.read(cx).covers(cx), self.states.read(cx).hides_the_list(cx));
        // A list of offers over the empty room cuts its mark in half where it is tall (a pi Thread's, which has the most commands, at 760 points of
        // window): while one is open the room is left out, and it is there again when the list goes.
        let room_under_offers = self.offering.is_some() && self.states.read(cx).fresh(cx);
        if room_under_offers {
            forget_named("chat-state-");
        }
        let restarting = self.restarting;
        let (who, cwd, usable, nothing, starting, working, hints) = terminal
            .read(cx)
            .chat()
            .map(|log| {
                (
                    log.who.clone(),
                    log.cwd.clone(),
                    (log.ready || restarting) && !log.over,
                    log.ready && !log.over && log.items.is_empty(),
                    !log.ready && !log.over && log.items.is_empty() && log.asked().is_none(),
                    log.working.is_some(),
                    (!log.commands.is_empty(), self.local),
                )
            })
            .unwrap_or_default();

        // The end of the list glides in its box while the reader follows it and motion is wanted (see `glide`).
        self.find_end(cx);
        // While a turn is at work the end of the list rests above the card, with room under it, and the room goes when the turn ends (see `rest`).
        let up = self.list.read(cx).is_scrolled_up();
        let room = self.room_now(working, up, window);
        let marks = self.rest.marks.clone();
        let has_todos = terminal.read(cx).chat().is_some_and(|log| !log.todos.is_empty());
        let rows = {
            let (terminal, view, mono) = (terminal.clone(), view.clone(), mono.clone());
            let unread = self.unread;
            let scrolled_up = self.list.read(cx).is_scrolled_up();
            // The count is read here: the list holds its state while it lays rows out, and the closure of the rows cannot ask it.
            let list_count = self.list.read(cx).item_count();
            // While the earlier rows are left out, the first row of the list is the way to them and the items are the rows after it.
            let (built, earlier) = (self.from, chat_msgs::earlier(self.from));
            let seen = self.spans.clone();
            let jump = ButtonCustomVariant::new(cx)
                .color(theme.accent)
                .foreground(theme.on_fill)
                .hover(mix(theme.accent, gpui_kit::white(), 0.14))
                .active(mix(theme.accent, gpui_kit::black(), 0.14));
            let row_at = move |at: usize, window: &mut Window, cx: &mut App| -> AnyElement {
                if built > 0 && at == 0 {
                    return earlier_row(earlier, theme, &view);
                }
                let idx = at - usize::from(built > 0);
                let entry = view
                    .read_with(cx, |this, _| this.rows.get(idx).copied())
                    .ok()
                    .flatten()
                    .or_else(|| chat_msgs::item_at(at, built).map(|ix| RowEntry { ix, part: 0, parts_len: 1, sig: 0 }));
                let Some(entry) = entry else {
                    return div().into_any_element();
                };
                if entry.parts_len > 1 {
                    let is_end = entry.part + 1 == entry.parts_len;
                    let part = cursor::recorded_part(
                        said_part_row(entry.ix, entry.part, entry.parts_len, theme, &mono, &view, window, cx),
                        entry.ix,
                        is_end,
                        &seen,
                        &view,
                    );
                    return glide::tail(part, entry, at, &view, cx);
                }
                let item = terminal.read(cx).chat().and_then(|log| log.items.get(entry.ix)).cloned();
                match item {
                    Some(item) => glide::tail(cursor::recorded(row(&item, entry.ix, theme, &mono, &view, window, cx), entry.ix, &seen, &view), entry, at, &view, cx),
                    None => div().into_any_element(),
                }
            };
            MessageScroller::new("chat-list", self.list.clone(), move |at, window, cx| rest::under(row_at(at, window, cx), at + 1 == list_count, room))
            // Each row brings the room above it (see `slots`), and stands in a column of its own that is as wide as a line
            // is read at ease (`COLUMN`), in the middle of a pane that is wider.
            .with_row_style(StyleRefinement::default().pb(px(0.0)).px(px(S4)))
            .with_list_style(StyleRefinement::default().pt(px(S4 + if has_todos { TODOS_ROOM } else { 0.0 })).pb(px(S5)))
            .with_jump_button_label("Back to the latest")
            // The pill comes up and goes down over `Tempo::LEAVE`; where motion is not wanted it is there or not.
            .with_jump_button_transition(if widgets::moves() { widgets::Tempo::LEAVE.time } else { Duration::ZERO })
            .with_jump_button_renderer(move |button| {
                let button = button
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
                    .label(if unread > 0 { format!("{unread} new") } else { "Latest".to_string() });
                if scrolled_up {
                    named(named(button, || "chat-latest".to_string()), move || format!("chat-latest-{unread}"))
                } else {
                    button
                }
            })
        };

        let has_waiting_queue = !working
            && self
                .terminal
                .read(cx)
                .chat()
                .is_some_and(|log| log.items.iter().any(|item| matches!(item, Item::User { queued: true, .. })));
        let sending = (!self.empty || !self.files.is_empty() || has_waiting_queue) && usable;
        // While the agent works or waits to be answered and there is nothing to send, the button is the way to stop it, as Escape is.
        let busy = working || terminal.read(cx).chat().is_some_and(|log| log.asked().is_some());
        let stopping = busy && !sending;
        let clip = (self.local && usable).then(|| {
            named(
                round_button("chat-attach", assets::PLUS, theme, slots::HEIGHT)
                    .tooltip(widgets::tip("Attach files", None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_files(cx))),
                || "chat-attach".to_string(),
            )
        });
        let clip = clip.map(|clip| named(clip, || "chat-attach-menu".to_string()));
        // Dictation is the window's: a tap on the button listens, and the words are typed where the keyboard is.
        let voice = usable.then(|| {
            named(
                round_button("chat-voice", assets::MIC, theme, slots::HEIGHT)
                    .tooltip(widgets::tip("Dictate", None, None, theme))
                    .on_click(|_: &ClickEvent, _, _| crate::summon::send(crate::summon::Command::Dictate)),
                || "chat-voice".to_string(),
            )
        });
        let files = self.files_row(cx);
        let action = {
            let lit = sending || stopping;
            // The button is muted when there is nothing to send and in the accent when there is: it changes from one to the other, not in a
            // blink. Send and Stop are one button that is a little smaller at the moment it becomes the other, and grows to its size.
            self.morph = self.morph.look(lit, stopping);
            let epoch = self.morph.epoch;
            // A lit button is the colour of the words with the ground of the pane for its arrow; pointed at and pressed it goes away from the
            // arrow, not towards it, so that the arrow is read on every fill it has.
            let (lit_hover, lit_press) = crate::controls::deep_states(theme.text, pane(theme));
            let colours_of = |lit: bool, stopping: bool| {
                if stopping {
                    widgets::Colours {
                        fill: crate::design::fill(&theme, crate::design::Tone::Raised),
                        text: theme.text,
                        hover: theme.pill_hover,
                        press: theme.pill_active,
                    }
                } else {
                    widgets::Colours {
                        fill: if lit { theme.text } else { mix(theme.chip, theme.text, 0.07) },
                        text: if lit { pane(theme) } else { dim(theme) },
                        hover: if lit { lit_hover } else { theme.pill_hover },
                        press: if lit { lit_press } else { theme.pill_active },
                    }
                }
            };
            let colours = colours_of(lit, stopping);
            let (id, other, icon, target) = if stopping {
                ("chat-stop", "chat-send", assets::SQUARE, STOP_TARGET)
            } else {
                ("chat-send", "chat-stop", assets::SEND, SEND)
            };
            forget_named(other);
            forget_named("chat-stop-spinner");
            // Stop is a 24 pt target with a quiet filled square (no second spinner on the button: the transcript edge has the working indicator).
            let icon_size = if stopping { 9.0 } else { 14.0 };
            let button = div()
                .id(id)
                .relative()
                .size(px(target))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(colours.fill)
                .cursor_pointer()
                .hover(move |style| style.bg(colours.hover))
                .active(move |style| style.bg(colours.press))
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
                })
                .child(glyph(icon, icon_size, colours.text));
            let button = if stopping {
                button
                    .tooltip(widgets::tip("Stop", None, Some("Esc".to_string()), theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.stop(cx)))
            } else {
                button
                    .tooltip(widgets::tip("Send", Some("Enter sends, Shift and Enter begin a new line"), Some("\u{21a9}".to_string()), theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(window, cx)))
            };
            // Only a button that changed fades; the first one is as it is.
            let from = colours_of(self.morph.from_lit, stopping);
            let faded = if epoch == 0 {
                button.into_any_element()
            } else {
                widgets::eased(widgets::moves(), button, ("chat-send-fill", epoch as usize), widgets::Dur::FAST, move |button, time| {
                    button.bg(mix(from.fill, colours.fill, widgets::settle(time))).size(px(widgets::scaled(target, SEND_FROM, time)))
                })
            };
            // The button is as big as its target (24 pt for Stop, 28 pt for Send).
            named(div().flex_none().size(px(target)).flex().items_center().justify_center().child(faded), move || id.to_string())
        };
        // What goes along the bottom control bar of the composer, with no rule above it (the field is one card): the `+` attachment
        // button, the model and the setting chips (mode, effort) on the left, and the ring of the context, the voice and the Send/Stop
        // button on the right, one row of 28 point controls (`slots`). Nothing in it is made smaller to fit, and nothing wraps: what the
        // room is too short for is listed behind the overflow, the send and the model last, so that no label is cut short in a narrow pane.
        // Nothing above the bar (the text has its own room under it) and `field::BOTTOM` under, as the numbers of `field.rs` say.
        let bar = self.bar(clip.map(IntoElement::into_any_element), voice.map(IntoElement::into_any_element), action.into_any_element(), usable && !working, cx);
        let bottom = div().w_full().min_w_0().px(px(field::SIDE_CONTROLS)).pb(px(field::BOTTOM)).child(bar);
        // The text stands `field::SIDE` from the edge of the card: what the kit leaves at the side of its smallest textarea is part of that.
        let input = div()
            .min_w_0()
            .px(px(field::SIDE - field::KIT_SIDE))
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
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                // The bar over a selection is up: Escape takes it away, and does not stop the agent.
                if this.close_selection_bar(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                if this.recall_leave(cx) {
                    cx.stop_propagation();
                    return;
                }
                // The box that edits his message is open: Escape closes it, and does not stop the agent.
                if this.editing.is_some() {
                    this.close_edit(Some(window), cx);
                    cx.stop_propagation();
                    return;
                }
                if this.empty && this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some()) {
                    this.stop(cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                if this.paste_picture(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // The smallest size is the one that has nothing above and below the text; the line is `field::LINE`, not the kit's 20 points.
            .child(
                Textarea::new(&self.composer)
                    .appearance(false)
                    .bordered(false)
                    .disabled(!usable)
                    .xsmall()
                    .text_size(px(PROSE))
                    .line_height(px(field::LINE)),
            );
        let input = named(input, || "chat-input".to_string());
        // What is going on, and the plan and queued follow-ups, sit on or docked to the top of the composer card; the pills of the changes
        // stand over it, the strip with the branch and the ring under it, and the prompt that is being answered, with the drawer of to-dos
        // under it, sticks to the top of the list.
        let pins = self.header_bar(cx);
        let finding = self.find_bar(cx);
        let todos = self.todos_drawer(cx);
        let sticky = self.sticky_card(cx);
        let selection = self.selection_menu(window, cx);
        // What asks the user something is one card over the field, and nothing else stacks there while it is open: not the pills of the
        // changes, the hand-off, the goal, the agents that run, nor the plan (what waits in the queue stays, it is the user's own).
        let asking = self.ask_dock(window, cx);
        let calm = asking.is_none();
        let subagents = self.subagents_roster(cx).filter(|_| calm);
        let family = self.family_bar(window, cx).filter(|_| calm);
        let feed = self.feed_bar(cx).filter(|_| calm);
        let status = self.edge(cx);
        let footer = self.footer_bar(cx);
        // The line over the field stands in for a card of the conversation (the plan's while the agent works, the changes' once it has
        // ended) and watches whether the card is in sight: the first to say which card it is, is the one that is asked.
        self.spans.borrow_mut().unwatch();
        self.watch_end(cx);
        let above = self.pills_above(working, cx).filter(|_| calm);
        let goal = self.goal_line(cx).filter(|_| calm);
        let strip = self.plan_strip(cx).filter(|_| calm);
        let queued = self.queued_strip(strip.is_none(), cx);
        let has_cap = strip.is_some() || queued.is_some();
        let (status_above, edge) = if has_cap || subagents.is_some() || family.is_some() || feed.is_some() {
            (
                status.map(|pill| div().w_full().px(px(S3)).mb(px(S1)).flex().items_center().gap(px(S2)).child(pill)),
                None,
            )
        } else {
            (
                None,
                status.map(|pill| {
                    div()
                        .absolute()
                        .top(px(-CHIP / 2.0))
                        .left(px(S3))
                        .right(px(S3))
                        .flex()
                        .items_center()
                        .gap(px(S2))
                        .child(pill)
                }),
            )
        };
        // The list of what can be named stands 8 points over what is highest over the card: the working line where it is above the strips,
        // and where it is on the card's top edge (half of it over the card) the list clears it, not only the card.
        let offers = self.offers_list(if edge.is_some() { CHIP / 2.0 } else { 0.0 }, cx);
        // The composer is one card, as thin as Cursor's: its fill is its edge, with no frame at rest and no tint of the mode. While the
        // keyboard has the field, a ring of one point in the accent is drawn over that edge, and fades in and out. It is an overlay of its
        // own, so that it takes no room: nothing inside the card moves for the ring, nor for the outline of a file dragged over it.
        let ringed = field::ring_shown(self.focus.is_focused(window), window.last_input_was_keyboard());
        if ringed != self.ring.0 {
            self.ring = (ringed, self.ring.1 + 1);
        }
        // The box that edits his message has its ring while the keyboard is in its words (the rows are drawn after this, and read it).
        let in_words = self.editing.as_ref().is_some_and(|edit| gpui_kit::Focusable::focus_handle(&edit.field, cx).is_focused(window));
        if let Some(edit) = self.editing.as_mut() {
            edit.keyed = in_words;
        }
        let epoch = self.ring.1;
        let (hidden, ring) = composer_border_colors(self.active_mode_tone(cx), theme);
        let (from, to) = if ringed { (hidden, ring) } else { (ring, hidden) };
        let top_area = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .pt(px(field::TOP))
            .pb(px(field::GAP))
            .children(files.map(|files| div().px(px(field::SIDE)).child(files)))
            .child(input)
            // The text is one line thin and the card is not: a click on what is round the text (above it, between it and the controls)
            // gives the field the focus, as a click on the card does in Cursor, where the whole card is the field.
            .when(usable, |this| {
                this.cursor_text().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| window.focus(&this.focus, cx)),
                )
            });
        // The card is a panel (14), and what docks to it is one too (the plan, the queued lines, the roster of the agents, the list of
        // offers): the corner on the outside of each is the card's own. Under a strip the card's top is square, so that the two are one shape.
        let radius = design::R_PANEL;
        let outline = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .when(has_cap, |this| this.rounded_b(px(radius)))
            .when(!has_cap, |this| this.rounded(px(radius)))
            .border_1()
            .border_color(to)
            // A file that is dragged over the field is outlined, the whole of it, in the colour that says where it will go.
            .when(self.local, |this| this.drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(theme.accent).border_2()));
        // Known by name while it is drawn, so that a script can see that the keyboard has the field.
        let outline = if ringed { named(outline, || "chat-ring".to_string()) } else { outline };
        let outline = if epoch == 0 {
            outline.into_any_element()
        } else {
            widgets::eased(widgets::moves(), outline, ("chat-ring", epoch as usize), widgets::Dur::FAST, move |outline, time| {
                outline.border_color(mix(from, to, widgets::settle(time)))
            })
        };
        let field = div()
            .w_full()
            .min_w_0()
            // Never thinner than an empty field is: a line of text over a row of the controls.
            .min_h(px(field::height(field::REST_ROWS, 1, field::LINE)))
            .relative()
            .flex()
            .flex_col()
            .when(has_cap, |this| this.rounded_b(px(radius)))
            .when(!has_cap, |this| this.rounded(px(radius)))
            .bg(field_ground(theme))
            .when(self.local, |this| {
                this.on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| this.drop_paths(dropped.paths(), window, cx)))
            })
            .child(top_area)
            .child(bottom)
            .child(outline);
        // Known by name, so that a script can see that what is in the field stays in it (the lint of the layout reads it).
        let field = named(field, || "chat-field".to_string());
        // A conversation whose program ended has no field: a band stands where it was, with the line that says how it ended and the way
        // on (see `chat_states::ended`). It is as wide and as high as the card was, and what is round the card (the strips on it, the
        // row under it) stays, so that the list above it does not move.
        let rest = field::height(field::REST_ROWS, 1, field::LINE);
        let field = match self.states.update(cx, |states, cx| states.band(has_cap, rest, cx)) {
            Some(band) => band,
            None => field.into_any_element(),
        };
        let composer = in_column(
            div()
                .flex()
                .flex_col()
                .children(asking)
                .children(above)
                .children(goal)
                .children(subagents)
                .children(family)
                .children(feed)
                // What stands on the card, with the working line when it is over the strips: the list of offers is as wide as it is, and ends
                // 8 points over the top of it.
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .relative()
                        .flex()
                        .flex_col()
                        .children(offers)
                        .children(status_above)
                        .child(div().w_full().min_w_0().relative().flex().flex_col().children(strip).children(queued).child(field).children(edge)),
                )
                // Under the card, with no card of its own: where the session is, what it is given, how full its context is.
                .children(footer),
        )
        .flex_none()
        .px(px(S4))
        .pb(px(S2));

        named(
            div()
                .size_full()
                .min_h_0()
                .flex()
                .flex_col()
                .key_context(if self.ask.permit { "Chat Permit" } else { "Chat" })
                // Command-F, Command-G and Shift-Command-G are the window's find of a terminal; with the keyboard in the chat they are the
                // chat's own (asked before the window is: the one that stops it takes it).
                .capture_action(cx.listener(|this, _: &OpenFind, window, cx| {
                    // With the sheet of omp's settings open it is the sheet's search that Command-F goes to.
                    if let Some(open) = &this.omp_sheet {
                        open.sheet.update(cx, |sheet, cx| sheet.look(window, cx));
                    } else {
                        this.open_find(window, cx);
                    }
                    cx.stop_propagation();
                }))
                .capture_action(cx.listener(|this, _: &FindNext, _, cx| {
                    if this.find.is_open() {
                        this.find_step(true, cx);
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, _: &FindPrevious, _, cx| {
                    if this.find.is_open() {
                        this.find_step(false, cx);
                        cx.stop_propagation();
                    }
                }))
                // Ctrl-C stops the agent, as it does on the screen of the program; the field has no use for it.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    let keys = &event.keystroke;
                    let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt && !keys.modifiers.shift;
                    // The bar over a selection is up: Escape takes it away wherever the keyboard is in the chat (a press that selected has put it in
                    // the words that were pressed), and stops there: it is not the stop of the agent.
                    if keys.key == "escape" && plain && this.close_selection_bar(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // The box that edits his message is open: Escape closes it wherever the keyboard is in the chat, and stops there.
                    if keys.key == "escape" && plain && this.editing.is_some() {
                        this.close_edit(Some(window), cx);
                        cx.stop_propagation();
                        return;
                    }
                    // Escape, with nothing written, lets go of the question that waits; it is the card's own key when the card has the
                    // keyboard, and this is the field's (see `ask_dock`).
                    if keys.key == "escape" && plain && this.empty && this.terminal.read(cx).chat().is_some_and(|log| log.asked().is_some()) {
                        this.ask_act(ask_card::Act::Skip, window, cx);
                        cx.stop_propagation();
                        return;
                    }
                    // A permission waits and the keyboard is not in its card: Tab brings it there (`app.rs` leaves Tab to the chat while one
                    // waits), at the primary button, or at the first for Shift-Tab. The card's own keys go on from there.
                    if keys.key == "tab"
                        && !keys.modifiers.control
                        && !keys.modifiers.platform
                        && !keys.modifiers.alt
                        && this.ask.permit
                        && !this.ask.focus.contains_focused(window, cx)
                        && this.ask_take_keyboard(keys.modifiers.shift, window, cx)
                    {
                        cx.stop_propagation();
                        return;
                    }
                    // Escape stops it too, when there is nothing written that it would be taken for.
                    let escape = keys.key == "escape"
                        && plain
                        && this.empty
                        && this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
                    let interrupt = keys.key == "c" && keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt;
                    if escape || interrupt {
                        this.stop(cx);
                        cx.stop_propagation();
                    }
                    // Option-Command-L opens the plan over the field, or shuts it (Option-Command-P is the tab's pin).
                    if keys.key == "l" && keys.modifiers.platform && keys.modifiers.alt && !keys.modifiers.control && !keys.modifiers.shift {
                        this.toggle_strip(cx);
                        cx.stop_propagation();
                    }
                    // Control-1..9 (or Option-1..9) picks a row of the question that waits without leaving the field.
                    if (keys.modifiers.control || keys.modifiers.alt)
                        && !keys.modifiers.platform
                        && !keys.modifiers.shift
                        && let Some(digit) = keys.key.as_bytes().first().copied().filter(|_| keys.key.len() == 1 && (b'1'..=b'9').contains(&keys.key.as_bytes()[0]))
                    {
                        let at = (digit - b'1') as usize;
                        if this.ask_reaches(at, cx) {
                            this.ask.draft.keys = true;
                            this.ask_act(ask_card::Act::Row(at), window, cx);
                            cx.stop_propagation();
                        }
                    }
                }))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .flex()
                        .flex_col()
                        // The pinned chip has a line above the list (see `pins_chip`), so that it covers none of it.
                        .when(!hides, |this| {
                            this.children(pins).children(finding).child(
                                named(div().flex_1().min_h_0().relative(), || "chat-transcript".to_string())
                                    // A selection, in what the agent said or in his words, is finished where the pointer is let go.
                                    .on_mouse_up(gpui_kit::MouseButton::Left, cx.listener(|this, event: &gpui_kit::MouseUpEvent, window, cx| this.look_at_selection(event.position, window, cx)))
                                    .child(cursor::top_of_list(&self.spans))
                                    .child(rest::card_mark(&marks, &view))
                                    .child(rows)
                                    .child(cursor::end_of_list(&self.spans, &view))
                                    // The message that is being answered sticks to the top, with the drawer of to-dos docked under it.
                                    .when(sticky.is_some() || todos.is_some(), |this| {
                                        this.child(
                                            in_column(div().flex().flex_col().gap(px(S1)).children(sticky).children(todos))
                                                .absolute()
                                                .top_0()
                                                .left_0()
                                                .right_0()
                                                .px(px(S4))
                                                .pt(px(S2)),
                                        )
                                    }),
                            )
                        })
                        .when(nothing && !covered, |this| this.child(greeting(&who, &cwd, hints, theme)))
                        .when(starting && !covered, |this| this.child(starting_view(&who, theme)))
                        .when(!room_under_offers, |this| this.child(self.states.clone())),
                )
                .child(rest::pane_mark(&marks, &view))
                .child(composer)
                .children(selection)
                .children(self.omp_sheet.as_ref().map(|open| open.sheet.clone())),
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
                .child("Write below.")
                .children(reach),
        )
        .into_any_element()
}

/// A value that is cut where it is long, with an ellipsis, for a chip.
fn short(value: &str, most: usize) -> String {
    if value.chars().count() > most {
        let mut cut: String = value.chars().take(most.saturating_sub(1)).collect();
        cut.push('\u{2026}');
        cut
    } else {
        value.to_string()
    }
}

/// What the conversation shows while the agent is starting and nothing is said yet: its mark, and that it is on its way up.
fn starting_view(who: &str, theme: Theme) -> AnyElement {
    let name = if who.is_empty() { "the agent".to_string() } else { who.to_string() };
    let (face, tint) = if who.is_empty() { (widgets::Face::Glyph(assets::BOT), 0x6b7280) } else { (agent_face(who), crate::mark::auto_rgb(who)) };
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(S3))
        .px(px(S5))
        .child(widgets::disc(36.0, tint, face, None, theme))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(S2))
                .text_size(px(ROW))
                .text_color(dim(theme))
                .child(widgets::spinner(12.0, theme.working(), "chat-starting"))
                .child(SharedString::from(format!("Starting {name}\u{2026}"))),
        )
        .into_any_element()
}

/// The words on a chip. They give way before the chip is pushed out of its row: where it has become narrower than they are they are cut
/// with an ellipsis, on the one line that they are on.
fn chip_words(text: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(text.into())
}

/// The command of a failed run as the chip of its suggestion says it: the one line that it begins with (a heredoc is many), cut at
/// `SUGGESTION_COMMAND` characters, and an ellipsis where there was more than that line.
fn suggestion_command(cmd: &str) -> String {
    let cmd = cmd.trim();
    let first = cmd.lines().next().unwrap_or_default().trim();
    let cut = short(first, SUGGESTION_COMMAND);
    if cut.ends_with('\u{2026}') || cmd.lines().count() < 2 { cut } else { format!("{cut}\u{2026}") }
}

/// What each of the suggested files is called on its chip: the name of the file, and where another has the same name as much of the
/// folders before it as tells them apart (`src/chat.rs` and `docs/chat.rs`), which is the shortest tail of the path that no other path
/// has too. A file that stands at the root next to one of the same name in a folder is the bare name, and the other has its folder.
fn chip_labels(paths: &[String]) -> Vec<String> {
    use std::path::Component;
    let parts: Vec<Vec<&str>> = paths
        .iter()
        .map(|path| {
            Path::new(path)
                .components()
                .filter_map(|part| match part {
                    Component::Normal(name) => name.to_str(),
                    _ => None,
                })
                .collect()
        })
        .collect();
    let tail = |at: usize, count: usize| parts[at][parts[at].len().saturating_sub(count)..].join("/");
    (0..paths.len())
        .map(|at| {
            if parts[at].is_empty() {
                return paths[at].clone();
            }
            let most = parts[at].len();
            let count = (1..=most).find(|&count| (0..paths.len()).all(|other| other == at || tail(other, count) != tail(at, count)));
            tail(at, count.unwrap_or(most))
        })
        .collect()
}

/// A suggestion above the field, as a quiet chip of the family of the bar: no outline and no colour of its own, a tone under the pointer,
/// what it would add in short words (`parts`), and at its end a cross to turn it away. Two parts side by side and not one in the other, so
/// that a click on the cross is not also a click on the chip: the body takes the suggestion (`id`, which is the id a script clicks) and
/// the cross turns it away (`dismiss`, known as `{name}-dismiss`). The whole chip is known as `name`.
#[allow(clippy::too_many_arguments)]
fn suggestion_chip(
    id: impl Into<gpui_kit::ElementId>,
    name: String,
    parts: Vec<AnyElement>,
    title: &str,
    tip: String,
    accept: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: Theme,
) -> AnyElement {
    let id: gpui_kit::ElementId = id.into();
    let body = div()
        .id(id.clone())
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .gap(px(S1))
        .pl(px(S2))
        .cursor_pointer()
        .tooltip(widgets::tip_with(title.to_string(), tip, theme))
        .on_click(accept)
        .children(parts);
    let cross = named(
        div()
            .id((id.clone(), "dismiss"))
            .flex_none()
            .size(px(PILL))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .cursor_pointer()
            .hover_tone(&theme, Tone::Raised)
            .on_click(dismiss)
            .child(glyph(assets::CLOSE, 10.0, theme.text_faint)),
        {
            let name = name.clone();
            move || format!("{name}-dismiss")
        },
    );
    let chip = div()
        .id((id, "chip"))
        .flex_none()
        .h(px(PILL))
        .max_w(px(SUGGESTION_MAX))
        .flex()
        .items_center()
        .rounded(px(6.0))
        .hover_tone(&theme, Tone::Sunken)
        .child(body)
        .child(cross);
    named(div().flex_none().child(chip), move || name.clone()).into_any_element()
}

/// The small marker that says of a chip that what it names is on, or that the mode edits without asking: a quiet dot before the words, in
/// the colour of the words under it, and no fill of another colour. Named `chat-opt-{id}-mark`.
fn chip_mark(id: &str, theme: Theme) -> Div {
    let id = id.to_string();
    named(widgets::dot(theme.text_dim, CHIP_MARK), move || format!("chat-opt-{id}-mark"))
}

/// What stands before the words of the chip of the mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModeLead {
    /// Nothing: a mode that asks before it changes anything, or cannot, is plain words like any other chip.
    Nothing,
    /// The small quiet marker: it makes the edits that are asked of it without asking about each.
    Mark,
    /// The shield, with the colour of a warning on the chip (`mode_chip_look`): it does what it likes.
    Shield,
}

/// What the chip of the mode with this value and this name wears before its words, by how freely the agent acts in it (`risk_of`).
fn mode_lead(value: &str, name: &str) -> ModeLead {
    match risk_of(value, name) {
        Risk::Careful => ModeLead::Nothing,
        Risk::Edits => ModeLead::Mark,
        Risk::Free => ModeLead::Shield,
    }
}

/// How much the model thinks, as the chip of the model says it after the model's name: the agent's own word for the level with a
/// capital, and nothing where the menu says there is no level to choose (an omp model that is not marked as reasoning has an Off and an
/// Auto and no more: the chip must not say `Thinking off` of a model that does not think).
fn level_words(control: &chat_options::ModelControl) -> Option<String> {
    if control.levels_note.is_some() {
        return None;
    }
    let mut level = control.level.as_deref()?.chars();
    let first = level.next()?;
    Some(first.to_uppercase().chain(level).collect())
}

/// How freely the agent acts in a mode, as the chip of the mode says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Risk {
    /// It asks before it changes anything, or it cannot: the way of the default, of planning and of reading only.
    Careful,
    /// It makes the edits that are asked of it, and asks for the rest.
    Edits,
    /// It does what it likes without asking.
    Free,
}

/// How freely the agent acts in the mode with this value and this name. The agents word it as they like (`bypassPermissions`,
/// `acceptEdits`, `plan`, `read-only`, `workspace-write`, `full-access`), so it is the words that tell; a mode that is not known by
/// them is taken to be careful, which is what a chip that says nothing alarming should mean when nothing is known.
fn risk_of(value: &str, name: &str) -> Risk {
    let words = format!("{value} {name}").to_lowercase().replace(['-', '_'], " ");
    let has = |any: &[&str]| any.iter().any(|word| words.contains(word));
    if has(&["bypass", "full access", "danger", "yolo", "dont ask", "dontask", "don't ask", "auto approve", "accept all", "allow all", "never ask", "no approval"]) {
        Risk::Free
    } else if has(&["accept edits", "acceptedits", "auto edit", "autoedit", "workspace write", "auto accept"])
        || words.split(|ch: char| !ch.is_ascii_alphanumeric()).any(|word| word == "auto")
    {
        Risk::Edits
    } else {
        Risk::Careful
    }
}

/// What kind the active mode setting of the composer is, by its words. Only one kind has a colour on its chip, the one that says risk
/// (`Free`); every other is the one neutral look of the chips of the bar (`mode_chip_look`), and `mode_lead` says what else a chip wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeTone {
    /// A mode that none of the others names (`Default`).
    Quiet,
    /// Asking, chatting, reading.
    Ask,
    /// Planning, or an architect.
    Plan,
    /// Writing a spec.
    Spec,
    /// Debugging.
    Debug,
    /// Editing, or the agent that does what it is asked.
    Edit,
    /// Leave to do what it likes without asking (see `Risk::Free`): the colour of a warning, filled, so that it is not missed.
    Free,
}

impl ModeTone {
    /// Every tone, for a test to go through them.
    #[cfg(test)]
    const ALL: [ModeTone; 7] = [ModeTone::Quiet, ModeTone::Ask, ModeTone::Plan, ModeTone::Spec, ModeTone::Debug, ModeTone::Edit, ModeTone::Free];

    /// The colour of the tone, which its chip is tinted with: the colour of a warning for the mode that does what it likes, and none for
    /// every other, which are plain words like any chip of the bar (the hues that told the kinds apart, Ask green, Plan yellow, Spec cyan,
    /// Debug red and Edit in the accent, were five colours on one chip for what the words say already).
    fn hue(self, theme: Theme) -> Option<gpui_kit::Hsla> {
        match self {
            ModeTone::Free => Some(theme.warn),
            ModeTone::Quiet | ModeTone::Ask | ModeTone::Plan | ModeTone::Spec | ModeTone::Debug | ModeTone::Edit => None,
        }
    }
}

/// What a mode is, by the words of its value and its name (the agents word them as they like: `plan`, `Plan Mode`, `acceptEdits`,
/// `read-only`, `bypassPermissions`). Leave to act without asking is told first, as the chip has always told it: what is dangerous
/// is not given the colour of a calm kind because of one of its words.
pub(crate) fn mode_tone_of(value: &str, name: &str) -> ModeTone {
    let words = format!("{value} {name}").to_lowercase();
    let has = |any: &[&str]| words.split(|ch: char| !ch.is_ascii_alphanumeric()).any(|word| any.contains(&word));
    let risk = risk_of(value, name);
    if risk == Risk::Free {
        ModeTone::Free
    } else if has(&["plan", "planning", "architect"]) {
        ModeTone::Plan
    } else if has(&["spec"]) {
        ModeTone::Spec
    } else if has(&["debug"]) {
        ModeTone::Debug
    } else if has(&["ask", "chat", "read", "readonly"]) {
        ModeTone::Ask
    } else if risk == Risk::Edits || has(&["edit", "edits", "agent", "code", "build", "auto"]) {
        ModeTone::Edit
    } else {
        ModeTone::Quiet
    }
}

/// How the chip of a mode looks: the ink of its words, its fill, and its fill when it is pointed at. It is the look of every chip of the
/// bar (no fill, the same ink and the same hover) except the mode that does what it likes, which has the colour of a warning. The words
/// are fitted to the stronger of the two fills that can lie under them (`legible_on`), so that they are read in every scheme, at rest and
/// when pointed at.
fn mode_chip_look(tone: ModeTone, theme: Theme) -> (gpui_kit::Hsla, gpui_kit::Hsla, gpui_kit::Hsla) {
    let ground = field_ground(theme);
    match tone.hue(theme) {
        None => (dim(theme), theme.pill_hover.opacity(0.0), theme.pill_hover),
        Some(hue) => (legible_on(hue, over(hue.opacity(0.24), ground), theme), hue.opacity(0.14), hue.opacity(0.24)),
    }
}

/// What the chip after the model says of the plan: the words (`limits::left_words`), what resting the pointer on it says
/// (`limits::left_tip`), and whether it is in the tone of a warning, which it is from nine in ten used: the rail's `Level::Danger`, the
/// one level of its colours that this takes (the chip is quiet until the plan is nearly gone).
#[derive(Clone, Debug, PartialEq, Eq)]
struct LeftChip {
    words: String,
    tip: String,
    danger: bool,
}

/// The chip for what an agent has told of its plan, which is none where it has told nothing.
fn left_chip(said: Option<&crate::limits::Said>) -> Option<LeftChip> {
    let said = said?;
    let danger = crate::rail::Level::of(crate::limits::tightest(said)?) == crate::rail::Level::Danger;
    Some(LeftChip { words: crate::limits::left_words(said)?, tip: crate::limits::left_tip(said)?, danger })
}

/// The ink and the fill of that chip: quiet words on no fill, as a label of the bar is, and where the plan is nearly gone the colour that
/// the bars of the rail have for that (`limit_tone`) on a faint fill of the same, with the words fitted to be read on it.
fn left_chip_look(danger: bool, theme: Theme) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    if !danger {
        return (dim(theme), theme.pill_hover.opacity(0.0));
    }
    let fill = theme.danger.opacity(0.14);
    (legible_on(theme.danger, over(fill, field_ground(theme)), theme), fill)
}

/// Returns `(hidden, shown)`: the colours of the ring round the composer card, as it is before the keyboard has the field and while it
/// has it. The answer is the same for every tone of the mode, on purpose: the mode is said by its chip (`mode_chip_look`), and a card that
/// changed its edge with the mode too would say it twice. The ring is `Theme::focus`, the text's own colour at the alpha that reads 3 : 1
/// on the field (the accent is for what you can press); `hidden` is the same with no opacity, so that the ring comes and goes without
/// another colour passing through it.
pub(crate) fn composer_border_colors(_tone: ModeTone, theme: Theme) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    (gpui_kit::Hsla { a: 0.0, ..theme.focus }, theme.focus)
}

/// A command that failed, as the field offers to add it: the words of the command, and the code it ended with where the tool said one.
type FailedRun = (String, Option<i32>);

/// What the field remembers of a failed command that was turned away or taken, so that it is not offered again: the command and its code.
fn error_key(cmd: &str, code: Option<i32>) -> String {
    format!("err:{cmd}:{}", code.map_or_else(String::new, |code| code.to_string()))
}

/// The failed command that the field offers to add to the message, which is the latest one that nothing has mended. The tools are read from
/// the last: the first that did not fail (it is done, still at work, or was stopped) ends the search, because the agent went on from whatever
/// broke before it and that is old news. A call that was refused before it ran (it failed with no code and printed nothing: a wrong argument,
/// an unknown tool) never was a command that ended, so it is not offered, and a tool that failed and is no command (a read) is no error to
/// add; the search goes past both, since the command before them is still the last that broke. The code is the tool's own, or none.
fn offered_error(items: &[Item]) -> Option<FailedRun> {
    for tool in items.iter().rev().filter_map(|item| if let Item::Tool(tool) = item { Some(tool) } else { None }) {
        if tool.state != chat::ToolState::Failed {
            return None;
        }
        let code = tool.details.iter().find_map(|detail| if let chat::Detail::Exit(code) = detail { Some(*code) } else { None });
        let printed = tool.details.iter().chain(&tool.whole).any(|detail| matches!(detail, chat::Detail::Output(_)));
        let ran = code.is_some() || printed;
        if !ran || (tool.kind != "execute" && code.is_none()) {
            continue;
        }
        let (_, said) = chat_tools::words(tool, tool.state);
        let command = if said.trim().is_empty() { tool.title.trim() } else { said.trim() };
        if !command.is_empty() {
            return Some((command.to_string(), code));
        }
    }
    None
}

/// Extracts up to 3 recent file paths from the chat transcript, and the failed command that is still worth adding (`offered_error`).
fn derive_suggestions(log: &chat::ChatLog) -> (Vec<String>, Option<FailedRun>) {
    let mut files = Vec::new();
    for item in log.items.iter().rev() {
        let Item::Tool(tool) = item else { continue };
        for detail in &tool.details {
            if let Detail::File(path) = detail {
                let p = path.trim();
                if !p.is_empty() && !files.iter().any(|existing| existing == p) && files.len() < 3 {
                    files.push(p.to_string());
                }
            }
        }
        if matches!(tool.kind.as_str(), "read" | "edit" | "write") && files.len() < 3 {
            let (_, said) = chat_tools::words(tool, tool.state);
            let token = said
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_matches(|c: char| matches!(c, '`' | '\'' | '"' | ',' | ';'));
            let clean = token.split(':').next().unwrap_or(token).trim();
            if !clean.is_empty()
                && (clean.contains('.') || clean.contains('/'))
                && !files.iter().any(|existing| existing == clean)
            {
                files.push(clean.to_string());
            }
        }
        if files.len() >= 3 {
            break;
        }
    }
    (files, offered_error(&log.items))
}

/// What the field says before anything is written in it: what it is for, and what can be asked for while writing (the files of the
/// project, where the agent is on this computer; the commands that the agent has).
fn hint_words(commands: bool, files: bool) -> String {
    let mut words = "Ask anything".to_string();
    if files {
        words.push_str(", @ for files");
    }
    if commands {
        words.push_str(", / for commands");
    }
    words
}

/// The face of an agent: its logo when it is a program that is known, else its letters.
fn agent_face(who: &str) -> widgets::Face {
    match crate::mark::auto_logo(who) {
        Some(logo) => widgets::Face::Logo(logo),
        None => widgets::Face::Initials(crate::rail::monogram(who)),
    }
}

/// The menu of an option that has none of its own (the sandbox, how the agent asks, Fast mode, what an agent adds), which says each thing
/// once. A choice among values has its name at the head and, under it, what the option is for in the agent's words (`OtherControl::note`,
/// the one head note); then its values, the one that is in use checked, each with a note of its own only where the agent gave it one that
/// is not the option's and not another row's (`chat_options::notes_of`), on one line and cut short where it is long. A plain on/off is one
/// row, a switch with the option's own words and what it is for under them. A value is named `chat-setting-{id}-{value}` for a script to
/// choose it by, and the row of a switch `chat-setting-{id}-switch`. (The model has a menu of its own with how much it thinks in it,
/// `model_menu`, and the mode has the one of its kind, `mode_menu`.)
fn other_menu(
    control: &chat_options::OtherControl,
    theme: Theme,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let control = control.clone();
    let view = view.clone();
    move |mut menu, _, _| {
        menu = menu.min_w(px(260.0)).max_w(px(OTHER_MENU_MAX)).max_h(px(360.0)).scrollable(true);
        match &control.kind {
            chat_options::OtherKind::Switch { on, on_value, off_value } => {
                let next = if *on { off_value } else { on_value };
                menu = menu.item(switch_item(&view, &control, *on, next, theme));
            }
            chat_options::OtherKind::Values if !control.rows.is_empty() => {
                menu = menu.item(PopupMenuItem::label(SharedString::from(control.name.clone())));
                if let Some(note) = &control.note {
                    menu = menu.item(head_note(&control.id, note, theme));
                }
                for row in &control.rows {
                    menu = menu.item(value_item(&view, &control.id, &row.value, &row.title, row.note.as_deref().unwrap_or(""), row.current));
                }
            }
            chat_options::OtherKind::Values => {}
        }
        menu
    }
}

/// What an option is for, under its name at the head of its menu: small, in the faint colour, as long as it is on as many lines, and no
/// row (it cannot be chosen). It is told how wide it may be, as the notes of the other menus are (`note_item`). Named
/// `chat-menu-{id}-note`.
fn head_note(id: &str, note: &str, theme: Theme) -> PopupMenuItem {
    let (key, note) = (format!("chat-menu-{id}-note"), SharedString::from(note.to_string()));
    PopupMenuItem::element(move |_, _| {
        let words = div()
            .w_full()
            .min_w_0()
            .max_w(px(OTHER_MENU_MAX - MENU_ROW_AROUND))
            .text_size(px(META))
            .line_height(px(MENU_SMALL_LINE))
            .text_color(theme.text_faint)
            .child(note.clone());
        named(words, {
            let key = key.clone();
            move || key.clone()
        })
    })
    .disabled(true)
}

/// The row of an option that is a plain on/off: its name on one line and, under it, what it is for in the agent's words (said here once,
/// and not again by an On and an Off), and at the right a switch that shows how it is now. A click on the row sends the other value
/// (`next`) and shuts the menu, as a click on any row does. Named `chat-setting-{id}-switch`, its parts `chat-menu-{id}-switch-title`,
/// `-note` and `-track`.
fn switch_item(view: &WeakEntity<ChatView>, control: &chat_options::OtherControl, on: bool, next: &str, theme: Theme) -> PopupMenuItem {
    let key = format!("chat-setting-{}-switch", control.id);
    let stem = format!("chat-menu-{}-switch", control.id);
    let (view, id, next) = (view.clone(), control.id.clone(), next.to_string());
    let (title, note) = (SharedString::from(control.name.clone()), control.note.clone().map(SharedString::from));
    PopupMenuItem::element(move |_, _| {
        let title = named(div().text_size(px(MENU_WORDS)).line_height(px(MENU_WORDS_LINE)).child(title.clone()), {
            let stem = stem.clone();
            move || format!("{stem}-title")
        });
        let note = note.clone().map(|note| {
            let stem = stem.clone();
            named(
                div().max_w(px(OTHER_MENU_MAX - MENU_ROW_AROUND - SWITCH_W - S2)).text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(theme.text_dim).child(note),
                move || format!("{stem}-note"),
            )
        });
        let track = named(switch_look(on, theme).mt(px((MENU_WORDS_LINE - SWITCH_H) / 2.0)), {
            let stem = stem.clone();
            move || format!("{stem}-track")
        });
        let row = div()
            .w_full()
            .min_h(px(MENU_ROW))
            .py(px(S1))
            .flex()
            .items_start()
            .gap(px(S2))
            .child(div().flex_1().min_w_0().flex().flex_col().child(title).children(note))
            .child(track);
        named(row, {
            let key = key.clone();
            move || key.clone()
        })
    })
    .on_click(move |_, _, cx| {
        view.update(cx, |this, cx| this.set(id.clone(), next.clone(), cx)).ok();
    })
}

/// A switch as Settings draws the small one, for a row that is clicked as a whole: a well with a lit thumb at its left where it is off, the
/// deep accent with a white thumb at its right where it is on (`design` and `theme::library_colors`: what is on is the accent made deep).
fn switch_look(on: bool, theme: Theme) -> Div {
    let thumb = SWITCH_H - 2.0 * SWITCH_INSET;
    let track = div().flex_none().w(px(SWITCH_W)).h(px(SWITCH_H)).rounded_full().p(px(SWITCH_INSET)).flex().items_center();
    if on {
        track.bg(theme.pick).justify_end().child(widgets::dot(theme.on_pick, thumb))
    } else {
        track.bg(theme.sunken).child(widgets::dot(theme.text_faint, thumb))
    }
}

/// The menu of the chip of the model, which is the menu of how much it thinks as well. It has no title: the chip says what it is. A
/// model is ONE line (its name, and a brain after the name where the agent says that it thinks), in groups where the agent has them,
/// each told by a quiet label; what the agent says of a model is the tooltip of its row and never a line under it. Then, set apart,
/// the levels of how much it thinks (and the agent's note where it has none to choose). A part that the agent has nothing for is not there.
/// A list of more than eight models has a field at its head to search it with (`model_search`). A value is named
/// `chat-setting-{id}-{value}`, as it is in every menu of a setting. (Going on with another agent is the door of the head's name.)
fn model_menu(
    control: &chat_options::ModelControl,
    theme: Theme,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let control = Arc::new(control.clone());
    let view = view.clone();
    move |menu, window, cx| {
        // A menu that is searched is as wide as it may be from the start, so that it does not narrow and widen as words are typed.
        let least = if control.searchable { MODEL_MENU_MAX } else { MODEL_MENU_MIN };
        let menu = menu.min_w(px(least)).max_w(px(MODEL_MENU_MAX)).max_h(px(360.0)).scrollable(true);
        let fill = {
            let (control, view) = (control.clone(), view.clone());
            move |menu: PopupMenu, query: &str| model_items(menu, &control, query, theme, &view)
        };
        if control.searchable { model_search::with_field(menu, window, cx, theme, view.clone(), fill) } else { fill(menu, "") }
    }
}

/// What the menu of the model lists for what is typed in its field (`model_search::plan` says what that is), as the rows of the menu.
fn model_items(
    mut menu: PopupMenu,
    control: &chat_options::ModelControl,
    query: &str,
    theme: Theme,
    view: &WeakEntity<ChatView>,
) -> PopupMenu {
    use model_search::Line;
    let lines = model_search::plan(control, query);
    let levels_id = control.levels_id.as_deref().unwrap_or("effort");
    for line in &lines {
        menu = menu.item(match line {
            Line::Group(name) => quiet_label(name, format!("chat-model-group-{}", crate::probe::slug(name, || "group".to_string())), theme),
            Line::Model(row) => choice_item(view, &control.id, &row.value, &row.title, row.tip.as_deref(), row.current, row.thinks, theme),
            Line::Rule => PopupMenuItem::separator(),
            Line::Thinking => quiet_label("Thinking", "chat-model-thinking".to_string(), theme),
            Line::Level(level) => choice_item(view, levels_id, &level.value, &level.label, level.tip.as_deref(), level.current, false, theme),
            Line::Note(note) => note_item(note, theme),
            Line::Nothing => quiet_label("No model has these words", "chat-model-nothing".to_string(), theme),
        });
    }
    menu
}

/// The menu of the mode. Each value is the dot of its kind's colour (`ModeTone`) and its name on one line, and under the name, as far
/// as the agent has words for it, what it means, in small print on as many lines as it takes, which are two for the longest of the notes
/// that the agents have: the menu is as wide as that takes (`MODE_MENU_MIN` to `MODE_MENU_MAX`) and a note is never cut with an ellipsis.
/// It has no title: the chip says what it is. A value is named `chat-setting-{id}-{value}`, as it is in every menu of a setting.
fn mode_menu(
    control: &chat_options::ModeControl,
    theme: Theme,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let control = control.clone();
    let view = view.clone();
    move |mut menu, _, _| {
        menu = menu.min_w(px(MODE_MENU_MIN)).max_w(px(MODE_MENU_MAX)).max_h(px(360.0)).scrollable(true);
        for row in &control.rows {
            menu = menu.item(mode_item(&view, &control.id, row, theme));
        }
        menu
    }
}

/// The colour of the dot before a mode in its menu: what the chip of the mode says by its lead (`mode_lead`). A mode that asks has a dot
/// that is not seen (its place is kept, so that the names stand in one line), one that edits without asking has the quiet marker of its
/// chip, and one that does what it likes the colour of a warning.
fn mode_dot(value: &str, name: &str, theme: Theme) -> gpui_kit::Hsla {
    match mode_lead(value, name) {
        ModeLead::Nothing => gpui_kit::transparent_black(),
        ModeLead::Mark => theme.text_dim,
        ModeLead::Shield => theme.warn,
    }
}

/// A value of the mode: a dot before its name, which is one line, and under the name what it means. The dot is in the middle of the line
/// of the name, not of the row; the note begins where the name does and is as wide as the menu lets it be (it is told how wide, as the
/// note under the levels is: see `note_item`). The parts are `chat-menu-{id}-{value}-dot`, `-title` and `-note`: under `chat-menu-`, which the
/// chat forgets when it is drawn (see `render`), so that a shut menu leaves no box of its parts, and not under `chat-setting-`, which is the
/// rows' (a script counts the rows of a menu by that beginning).
fn mode_item(view: &WeakEntity<ChatView>, id: &str, row: &chat_options::ModeRow, theme: Theme) -> PopupMenuItem {
    let slug = crate::probe::slug(&row.value, || "value".to_string());
    let hue = mode_dot(&row.value, &row.title, theme);
    let key = format!("chat-setting-{id}-{slug}");
    let stem = format!("chat-menu-{id}-{slug}");
    let (view, id, value) = (view.clone(), id.to_string(), row.value.clone());
    let (title, note) = (SharedString::from(row.title.clone()), SharedString::from(row.note.clone()));
    PopupMenuItem::element(move |_, _| {
        let title = named(div().text_size(px(MENU_WORDS)).line_height(px(MENU_WORDS_LINE)).child(title.clone()), {
            let stem = stem.clone();
            move || format!("{stem}-title")
        });
        let note = (!note.is_empty()).then(|| {
            let stem = stem.clone();
            named(
                div().max_w(px(MODE_NOTE_MAX)).text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(theme.text_dim).child(note.clone()),
                move || format!("{stem}-note"),
            )
        });
        let dot = named(widgets::dot(hue, MODE_DOT).mt(px((MENU_WORDS_LINE - MODE_DOT) / 2.0)), {
            let stem = stem.clone();
            move || format!("{stem}-dot")
        });
        let row = div()
            .w_full()
            .min_h(px(MENU_ROW))
            .py(px(S1))
            .flex()
            .items_start()
            .gap(px(S2))
            .child(dot)
            .child(div().flex_1().min_w_0().flex().flex_col().child(title).children(note));
        named(row, {
            let key = key.clone();
            move || key.clone()
        })
    })
    .checked(row.current)
    .on_click(move |_, _, cx| {
        view.update(cx, |this, cx| this.set(id.clone(), value.clone(), cx)).ok();
    })
}

/// A value in the menu of a setting that has none of its own: its words, and in small print under them what the agent says it means (one
/// line, cut short where it is long: it never runs against the edge of the menu), a check where it is the one in use, and
/// `chat-setting-{id}-{value}` for a script to choose it by. A click asks the agent to change the setting `id` to it.
fn value_item(view: &WeakEntity<ChatView>, id: &str, value: &str, title: &str, note: &str, current: bool) -> PopupMenuItem {
    let key = format!("chat-setting-{}-{}", id, crate::probe::slug(value, || "value".to_string()));
    let (view, id, value) = (view.clone(), id.to_string(), value.to_string());
    let (title, note) = (title.to_string(), note.to_string());
    PopupMenuItem::element(move |_, _| {
        let column = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .child(div().text_size(px(12.5)).truncate().child(SharedString::from(title.clone())))
            .when(!note.is_empty() && note != title, |this| {
                this.child(div().w_full().min_w_0().text_size(px(11.0)).opacity(0.62).truncate().child(SharedString::from(short(&note, MENU_NOTE_WORDS))))
            });
        named(column, {
            let key = key.clone();
            move || key.clone()
        })
    })
    .checked(current)
    .on_click(move |_, _, cx| {
        view.update(cx, |this, cx| this.set(id.clone(), value.clone(), cx)).ok();
    })
}

/// A value in the menu of the model or of how much it thinks, on ONE line: its name at 12.5, a brain after it where the model thinks
/// (the agent's own say, `ModelRow::thinks`), a check where it is the one in use, and what the agent says it means as the tooltip of the
/// row, never a second line. The row is as high as every row of a menu is, whatever is said of it. Named `chat-setting-{id}-{value}`, and
/// its parts `chat-menu-{id}-{value}-title` and `-brain` (forgotten with the menu: see `mode_item`), for a script to choose it by. A click
/// asks the agent to change the setting `id` to it.
#[allow(clippy::too_many_arguments)]
fn choice_item(
    view: &WeakEntity<ChatView>,
    id: &str,
    value: &str,
    title: &str,
    tip: Option<&str>,
    current: bool,
    thinks: bool,
    theme: Theme,
) -> PopupMenuItem {
    let slug = crate::probe::slug(value, || "value".to_string());
    let key = format!("chat-setting-{id}-{slug}");
    // The parts are named for the setting they are in as well as for the value: a level of `default` is not the model `default`.
    let stem = format!("chat-menu-{id}-{slug}");
    let (view, id, value) = (view.clone(), id.to_string(), value.to_string());
    let (title, tip) = (SharedString::from(title.to_string()), tip.map(str::to_string));
    PopupMenuItem::element(move |_, _| {
        let words = named(div().min_w_0().text_size(px(MENU_WORDS)).truncate().child(title.clone()), {
            let stem = stem.clone();
            move || format!("{stem}-title")
        });
        let brain = named(div().flex_none().size(px(BRAIN_SIZE)).child(glyph(BRAIN, BRAIN_SIZE, theme.text_faint)), {
            let stem = stem.clone();
            move || format!("{stem}-brain")
        });
        let row = div()
            .id(SharedString::from(key.clone()))
            .w_full()
            .min_h(px(MENU_ROW))
            .flex()
            .items_center()
            .gap(px(S2 - 2.0))
            .child(words)
            .when(thinks, |this| this.child(brain))
            .when_some(tip.clone(), |this, tip| this.tooltip(widgets::tip_of(tip, None, theme)));
        named(row, {
            let key = key.clone();
            move || key.clone()
        })
    })
    .checked(current)
    .on_click(move |_, _, cx| {
        view.update(cx, |this, cx| this.set(id.clone(), value.clone(), cx)).ok();
    })
}

/// A label among the rows of a menu (the name of a group of models, the label of the levels): small, in the faint colour, on the line of a
/// row, and no row: it is not lit when it is pointed at, the arrows go over it and a click on it does nothing. Named `key`.
fn quiet_label(words: &str, key: String, theme: Theme) -> PopupMenuItem {
    let words = SharedString::from(words.to_string());
    PopupMenuItem::element(move |_, _| {
        named(div().w_full().text_size(px(META)).text_color(theme.text_faint).child(words.clone()), {
            let key = key.clone();
            move || key.clone()
        })
    })
    .disabled(true)
}

/// A line of small print among the values of a menu that is not one of them and cannot be chosen: what the agent does not say, in
/// Cursio's words. It is as long as it is, on as many lines: the menu is at most 340 pt wide and its rows keep 44 pt of that for their
/// padding and the place of a check, so the words are told how wide they may be, or a line that is a little too long for the menu is
/// not wrapped but cut off at its edge.
fn note_item(note: &str, theme: Theme) -> PopupMenuItem {
    let note = note.to_string();
    PopupMenuItem::element(move |_, _| {
        let words = div()
            .w_full()
            .min_w_0()
            .max_w(px(MODEL_MENU_MAX - MENU_ROW_AROUND))
            .text_size(px(META))
            .line_height(px(MENU_SMALL_LINE))
            .text_color(theme.text_faint)
            .child(SharedString::from(note.clone()));
        named(words, || "chat-model-levels-note".to_string())
    })
    .disabled(true)
}

// ---- how the rows are set among each other --------------------------------------------------

/// How an item is shown among the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Shown {
    /// As a row of its own.
    #[default]
    Plain,
    /// As the line of the work of a turn (`Worked for 6m 34s`), which opens to show what is in it: this many rows, itself the first of
    /// them. When it is open, the row is the line and, under it, what the item is.
    Run(usize),
    /// One of the rows of a run, which is at this place: shut, unless the line of the run was opened.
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

/// How an item is set in the list: the room above it, whether the head of the agent goes above it, and, for the work of a turn, how it
/// is folded.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    gap: f32,
    head: bool,
    shown: Shown,
    /// For the line of a run and the rows in it: whether it is shut unless the user opened it. It is when the turn is over and the
    /// agent said something after the work; while the turn goes on, or when the work is all there is of it, it is open.
    shut: bool,
    /// For the line of a run: how long the agent worked, in seconds, when that is a thing to say of the run (the turn is over and
    /// this is the only run of work in it); the line says what the run did, in words, where it is not.
    worked: Option<u64>,
    /// The turn the row is of: the row after the message that the user said which began it. The rows of a turn have the pointer in
    /// common.
    turn: usize,
    /// Whether the `"New"` line stands above this row (`unread::carrier`).
    fresh: bool,
    /// For the end of a turn that failed and was tried again: how it is folded into the line that counts the tries (`chat::Fold`).
    fold: chat::Fold,
}

impl Slot {
    /// A row by itself, as when nothing is known of the ones around it.
    const ALONE: Slot = Slot { gap: 0.0, head: false, shown: Shown::Plain, shut: false, worked: None, turn: 0, fresh: false, fold: chat::Fold::Plain };
}

fn kind_of(item: &Item) -> Kind {
    match item {
        Item::User { .. } => Kind::User,
        Item::Said(_) => Kind::Voice,
        Item::Thought(_) | Item::Tool(_) => Kind::Work,
        Item::Plan(_) | Item::Ask(_) => Kind::Card,
        // What stands under the end of a turn belongs to it: the turn after it begins as it does after the end.
        Item::Footer { .. } | Item::Checkpoint { .. } | Item::Undone { .. } => Kind::End,
        Item::Note { .. } => Kind::Note,
    }
}

/// Whether the tool at `at` is the one that the question after it asks to let, and has nothing to show of its own: the question is
/// the row of both, since it has the change that is to be made, and the way to answer. A tool that printed something keeps its row.
fn paired(items: &[Item], at: usize) -> bool {
    matches!((items.get(at), items.get(at + 1)), (Some(Item::Tool(tool)), Some(Item::Ask(ask)))
        if ask.what == AskKind::Permission && ask.title == tool.title && tool.details.is_empty() && tool.whole.is_empty())
}

/// Whether the item at `at` is an ask that waits for the user: it has no row, since the card that asks it is docked over the field
/// (see `ask_card`), and the row it will be is the one line that is left of it once it is answered.
fn waits(items: &[Item], at: usize) -> bool {
    matches!(items.get(at), Some(Item::Ask(ask)) if ask.answer.is_none())
}

/// Whether the item at `at` is a message that waits for its turn: it has no row in the conversation, since the line over the field is where
/// it is shown (`queued_strip`), once; its row comes when the agent takes it (`Event::Started`), at the end of what has been said.
fn parked(items: &[Item], at: usize) -> bool {
    items.get(at).is_some_and(is_parked)
}

fn is_parked(item: &Item) -> bool {
    matches!(item, Item::User { queued: true, .. })
}

/// The last item that has a row: where the conversation ends for the eye, since the messages that wait at the end of the items have none.
fn last_drawn(slots: &[Slot]) -> Option<usize> {
    slots.iter().rposition(|slot| !matches!(slot.shown, Shown::Hidden))
}

/// Whether the item at `at` is of the work of a turn, which is folded into one line: a thought, or a tool (whatever came of it) that no
/// question stands for. What the agent says, plans or asks is not work: it is read, and stays where it is (but for what it said while
/// it worked in a turn that is over, which the fold takes in: see `turn::folded_narration`).
fn works(items: &[Item], at: usize) -> bool {
    match items.get(at) {
        Some(Item::Thought(_)) => true,
        Some(Item::Tool(_)) => !paired(items, at),
        _ => false,
    }
}

/// The room above a row: a turn is set apart from the one before, the first row of an agent's turn is near the words it answers,
/// what the agent did is a tight list, and the rest is a step of its own. `starts`: it is the first row of the agent's turn.
fn gap_above(before: Option<Kind>, kind: Kind, starts: bool) -> f32 {
    match (before, kind) {
        (None, _) => 0.0,
        (_, Kind::User) => S5,
        (Some(Kind::End), _) if starts => S5,
        _ if starts => S4,
        (_, Kind::End) | (Some(Kind::Note), _) | (_, Kind::Note) => S2,
        (Some(Kind::Work), Kind::Work) => S1,
        _ => S3,
    }
}

/// How each item is set: the work of a turn is a run, one line (a thought, tools: whatever the agent did between what it said), the
/// head of the agent where one is wanted (`heads`: the rows from which the agent's first turn has one, because the agent was
/// another before, or the conversation was there before), and the room above each row. A row that has no place of its own (a tool in a
/// shut run, one that a question stands for, a message that waits for its turn) takes none, and does not change what the ones around it
/// are set by.
#[cfg(test)]
fn slots(items: &[Item], heads: &[usize]) -> Vec<Slot> {
    let tree = chat_tools::Tree::of(items);
    slots_with_tree(items, heads, &tree)
}

fn slots_with_tree(items: &[Item], heads: &[usize], tree: &chat_tools::Tree) -> Vec<Slot> {
    slots_from(items, heads, tree, 0, &[], None)
}

/// Recomputes `slots` from `from` onward when earlier turns are unchanged.
/// `from` must be the start of a turn (a non-queued `Item::User` or `0`), and the first of the tries of its question (`chat::first_try`):
/// the ends of the tries before it are folded by what comes after them, so they are set again with it.
fn slots_from(items: &[Item], heads: &[usize], tree: &chat_tools::Tree, from: usize, prev: &[Slot], read_mark: Option<usize>) -> Vec<Slot> {
    let count = items.len();
    if from > 0
        && from <= prev.len()
        && from <= count
        && matches!(items.get(from), Some(Item::User { queued: false, .. }))
        && heads.iter().all(|&h| h <= from)
        && chat::first_try(items, from) == from
    {
        let tail_len = count - from;
        let mut shown = vec![Shown::Plain; tail_len];
        let mut shut = vec![false; tail_len];
        let mut worked = vec![None; tail_len];
        let mut turns = vec![0usize; tail_len];
        let mut began = prev[from - 1].turn;
        if matches!(items.get(from - 1), Some(Item::User { queued: false, .. })) {
            began = from;
        }
        for (offset, item) in items[from..].iter().enumerate() {
            let at = from + offset;
            turns[offset] = began;
            if matches!(item, Item::User { queued: false, .. }) {
                began = at + 1;
            }
        }
        let nested: Vec<bool> = (from..count).map(|at| tree.parent(at).is_some()).collect();
        let narration = turn::folded_narration(&items[from..]);
        let folds = chat::folds(&items[from..]);
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut offset = 0;
        while offset < tail_len {
            let at = from + offset;
            if paired(items, at) || nested[offset] || waits(items, at) || parked(items, at) || folds[offset] == chat::Fold::Again {
                shown[offset] = Shown::Hidden;
            }
            let mut end = offset;
            while end < tail_len && ((works(items, from + end) && (end > offset || !nested[end])) || narration.get(end).copied().unwrap_or(false)) {
                end += 1;
            }
            if end > offset {
                runs.push((offset, end));
            }
            offset = end.max(offset + 1);
        }
        let mut after: Vec<(bool, Option<u64>)> = vec![(false, None); tail_len + 1];
        for (offset, item) in items[from..].iter().enumerate().rev() {
            after[offset] = match item {
                Item::Said(_) => (true, after[offset + 1].1),
                Item::Footer { secs, .. } => {
                    #[cfg(feature = "offscreen")]
                    let secs = if widgets::deterministic_clock() { (*secs).max(1) } else { *secs };
                    #[cfg(not(feature = "offscreen"))]
                    let secs = *secs;
                    (false, Some(secs))
                }
                Item::User { queued: false, .. } => (false, None),
                _ => after[offset + 1],
            };
        }
        let mut in_turn: HashMap<usize, usize> = HashMap::new();
        for &(first, _) in &runs {
            *in_turn.entry(turns[first]).or_default() += 1;
        }
        for &(first, end) in &runs {
            let (said, over) = after[end];
            let alone = in_turn[&turns[first]] == 1;
            shown[first] = Shown::Run(end - first);
            shown[first + 1..end].fill(Shown::Inside(from + first));
            for (inside, hidden) in shown[first + 1..end].iter_mut().zip(&nested[first + 1..end]) {
                if *hidden {
                    *inside = Shown::Hidden;
                }
            }
            shut[first..end].fill(over.is_some() && said);
            worked[first] = over.filter(|_| alone);
        }
        let mut out = Vec::with_capacity(count);
        out.extend_from_slice(&prev[..from]);
        let before_in_prefix = items[..from]
            .iter()
            .zip(&prev[..from])
            .rev()
            .find_map(|(item, slot)| (!matches!(slot.shown, Shown::Hidden | Shown::Inside(_))).then(|| kind_of(item)));
        let heads_used = prev[..from].iter().filter(|slot| slot.head).count();
        let mut before = before_in_prefix;
        let mut wanted = heads.iter().copied().skip(heads_used).peekable();
        for (offset, (item, shown)) in items[from..].iter().zip(shown).enumerate() {
            let at = from + offset;
            out.push(match shown {
                Shown::Hidden => Slot { shown, turn: turns[offset], ..Slot::ALONE },
                Shown::Inside(_) => Slot { gap: S1, shown, shut: shut[offset], turn: turns[offset], ..Slot::ALONE },
                _ => {
                    let kind = kind_of(item);
                    let starts = matches!(kind, Kind::Voice | Kind::Work | Kind::Card) && matches!(before, None | Some(Kind::User | Kind::End));
                    let mut head = false;
                    while starts && wanted.next_if(|from_h| *from_h <= at).is_some() {
                        head = true;
                    }
                    let gap = gap_above(before, kind, starts);
                    before = Some(kind);
                    Slot { gap, head, shown, shut: shut[offset], worked: worked[offset], turn: turns[offset], fresh: false, fold: folds[offset] }
                }
            });
        }
        for slot in &mut out[..from] {
            slot.fresh = false;
        }
        if let Some(first) = read_mark.and_then(|mark| unread::first_unread(items, mark)) {
            let at = unread::carrier(items, &out, first);
            if let Some(slot) = out.get_mut(at) {
                slot.fresh = true;
            }
        }
        return out;
    }
    let mut shown = vec![Shown::Plain; count];
    let mut shut = vec![false; count];
    let mut worked = vec![None; count];
    // The turn of each row: where what the user said last ends.
    let mut turns = vec![0usize; count];
    let mut began = 0;
    for (at, item) in items.iter().enumerate() {
        turns[at] = began;
        if matches!(item, Item::User { queued: false, .. }) {
            began = at + 1;
        }
    }
    // The calls of child agents are inside the call that began the child: they are no rows of the list, and do not begin a run of work
    // (the call is the work; the run goes on over them).
    let nested: Vec<bool> = (0..count).map(|at| tree.parent(at).is_some()).collect();
    // A question that says again the one before it (`Try again`) has no row: its answer goes under the question that was asked first, and the
    // ends of the tries that failed are one line.
    let folds = chat::folds(items);
    // The runs of work: a thought or a tool, and the next, with nothing else between but what the agent said while it worked, in a turn
    // that is over (the fold takes that in: only the answer stays out of it).
    let narration = turn::folded_narration(items);
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while at < count {
        if paired(items, at) || nested[at] || waits(items, at) || parked(items, at) || folds[at] == chat::Fold::Again {
            shown[at] = Shown::Hidden;
        }
        let mut end = at;
        while (works(items, end) && (end > at || !nested[end])) || narration.get(end).copied().unwrap_or(false) {
            end += 1;
        }
        if end > at {
            runs.push((at, end));
        }
        at = end.max(at + 1);
    }
    // What follows a place in the same turn, for each place, found from the end back in one pass (a look ahead from each run would
    // read the rest of a long turn once for every run in it): whether the agent said something, which is what a turn is for, and
    // whether the turn is over (its footer, which says how long it took).
    let mut after: Vec<(bool, Option<u64>)> = vec![(false, None); count + 1];
    for (at, item) in items.iter().enumerate().rev() {
        after[at] = match item {
            Item::Said(_) => (true, after[at + 1].1),
            Item::Footer { secs, .. } => {
                #[cfg(feature = "offscreen")]
                let secs = if widgets::deterministic_clock() { (*secs).max(1) } else { *secs };
                #[cfg(not(feature = "offscreen"))]
                let secs = *secs;
                (false, Some(secs))
            }
            Item::User { queued: false, .. } => (false, None),
            _ => after[at + 1],
        };
    }
    let mut in_turn: HashMap<usize, usize> = HashMap::new();
    for &(first, _) in &runs {
        *in_turn.entry(turns[first]).or_default() += 1;
    }
    for &(first, end) in &runs {
        let (said, over) = after[end];
        let alone = in_turn[&turns[first]] == 1;
        shown[first] = Shown::Run(end - first);
        shown[first + 1..end].fill(Shown::Inside(first));
        for (inside, hidden) in shown[first + 1..end].iter_mut().zip(&nested[first + 1..end]) {
            if *hidden {
                *inside = Shown::Hidden;
            }
        }
        shut[first..end].fill(over.is_some() && said);
        worked[first] = over.filter(|_| alone);
    }
    let mut before: Option<Kind> = None;
    let mut wanted = heads.iter().copied().peekable();
    let mut slots = Vec::with_capacity(count);
    for (at, (item, shown)) in items.iter().zip(shown).enumerate() {
        slots.push(match shown {
            Shown::Hidden => Slot { shown, turn: turns[at], ..Slot::ALONE },
            Shown::Inside(_) => Slot { gap: S1, shown, shut: shut[at], turn: turns[at], ..Slot::ALONE },
            _ => {
                let kind = kind_of(item);
                let starts = matches!(kind, Kind::Voice | Kind::Work | Kind::Card) && matches!(before, None | Some(Kind::User | Kind::End));
                // A head that is wanted from a row is the first turn of the agent from there that begins.
                let mut head = false;
                while starts && wanted.next_if(|from| *from <= at).is_some() {
                    head = true;
                }
                let gap = gap_above(before, kind, starts);
                before = Some(kind);
                Slot { gap, head, shown, shut: shut[at], worked: worked[at], turn: turns[at], fresh: false, fold: folds[at] }
            }
        });
    }
    if let Some(first) = read_mark.and_then(|mark| unread::first_unread(items, mark)) {
        let at = unread::carrier(items, &slots, first);
        if let Some(slot) = slots.get_mut(at) {
            slot.fresh = true;
        }
    }
    slots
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
        #[cfg(feature = "offscreen")]
        if widgets::deterministic_clock() {
            // A golden picture is the same every time: every tool in it took as long as `Dur::SLOW`.
            return widgets::Dur::SLOW;
        }
        self.took.unwrap_or_else(|| self.began.elapsed())
    }
}

/// Takes note of the tools and thoughts that are at work, and of those that stopped being at work since the last look, by their place.
fn note_times(took: &mut HashMap<usize, Took>, items: &[Item]) {
    note_times_from(took, items, 0);
}

fn note_times_from(took: &mut HashMap<usize, Took>, items: &[Item], from: usize) {
    let count = items.len();
    let start = from.min(count);
    for (offset, item) in items[start..].iter().enumerate() {
        let at = start + offset;
        let (id, running) = match item {
            Item::Tool(tool) => {
                let mut hasher = DefaultHasher::new();
                tool.id.hash(&mut hasher);
                (hasher.finish(), tool.state == ToolState::Running)
            }
            Item::Thought(_) => {
                let mut hasher = DefaultHasher::new();
                ("thought", at).hash(&mut hasher);
                (hasher.finish(), at + 1 == count)
            }
            _ => continue,
        };
        match took.get_mut(&at).filter(|seen| seen.id == id) {
            Some(seen) => {
                if !running && seen.took.is_none() {
                    seen.took = Some(seen.began.elapsed());
                }
            }
            None if running => {
                took.insert(at, Took { id, began: Instant::now(), took: None });
            }
            None => {
                took.remove(&at);
            }
        }
    }
}

/// A thought that took less than this is said to have been brief, and not given a time: the owner's "a second or two".
const BRIEFLY: Duration = Duration::from_secs(2);

/// What the header of a thought row says: `Thinking` while the agent thinks (no seconds that run, no dots), and once the thought is over
/// how long it took in Cursor's words, `Thought 10s`, or `Thought briefly` when it took less than `BRIEFLY`; after them the title that the
/// thought gave itself, when it gave one (`Thought 10s · Mapping the loader`; see `turn::thought_title`). Nothing else says these words.
fn thought_words(thinking: bool, took: Option<Duration>, title: Option<&str>) -> String {
    let head = match (thinking, took) {
        (true, _) => "Thinking".to_string(),
        (false, Some(took)) if took < BRIEFLY => "Thought briefly".to_string(),
        (false, Some(took)) => format!("Thought {}", turn::duration_words(took.as_secs())),
        (false, None) => "Thought".to_string(),
    };
    match title {
        Some(title) => format!("{head} \u{b7} {title}"),
        None => head,
    }
}

/// How long a tool took, in as few words as are plain: under a second, a second and a tenth, or the words that all times have (`turn::duration_words`).
fn took_words(took: Duration) -> String {
    let secs = took.as_secs_f32();
    if secs < 1.0 {
        "<1 s".to_string()
    } else if secs < 10.0 {
        format!("{secs:.1} s")
    } else {
        turn::duration_words(took.as_secs())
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

/// What a run of items did, counted: its tools that are not steps of a child agent (`child` says, by the place of an item among all
/// of them, which are; `first` is the place of the first of `items`) and its thoughts. The words of the count are the model's
/// (`activity::fold_line`): the rail, the Board and the tabs say what a whole turn did with the same ones.
fn run_tally(items: &[Item], first: usize, child: impl Fn(usize) -> bool) -> activity::Tally {
    let mut tally = activity::Tally::default();
    for (at, item) in items.iter().enumerate() {
        match item {
            Item::Tool(_) if child(first + at) => {}
            Item::Tool(tool) => activity::count_tool(&mut tally, tool),
            Item::Thought(_) => tally.note(activity::Verb::Think),
            _ => {}
        }
    }
    tally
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

/// A file that a turn changed, as the card at the end of the turn lists it: where it is, how many lines went in and how many came out of
/// it in all the changes of the turn, and what the changes were.
#[derive(Clone, Debug, PartialEq)]
struct Edited {
    path: String,
    added: usize,
    removed: usize,
    lines: Vec<Detail>,
}

/// The files that the turn which the footer at `footer` ends changed, in the order they were first changed: a file that was changed
/// more than once is one, with the lines of all the changes. What a change shows of itself is what the agent told (a long change is cut,
/// see `Detail::More`), so the counts are of the lines that were told.
fn turn_edits(items: &[Item], footer: usize) -> Vec<Edited> {
    let end = footer.min(items.len());
    let start = items[..end].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1);
    let mut files: Vec<Edited> = Vec::new();
    for item in &items[start..end] {
        let Item::Tool(tool) = item else { continue };
        let mut at: Option<usize> = None;
        for detail in &tool.details {
            match detail {
                Detail::File(path) => {
                    at = Some(files.iter().position(|file| &file.path == path).unwrap_or_else(|| {
                        files.push(Edited { path: path.clone(), added: 0, removed: 0, lines: Vec::new() });
                        files.len() - 1
                    }));
                    files[at.unwrap()].lines.push(detail.clone());
                }
                Detail::Added(_) | Detail::Removed(_) | Detail::Same(_) | Detail::Skip(_) | Detail::More(_) => {
                    if let Some(file) = at.and_then(|at| files.get_mut(at)) {
                        match detail {
                            Detail::Added(_) => file.added += 1,
                            Detail::Removed(_) => file.removed += 1,
                            _ => {}
                        }
                        file.lines.push(detail.clone());
                    }
                }
                _ => {}
            }
        }
    }
    files
}

/// What `turn_edits` tells of each file without the lines that it copies: where the file is, how many lines went in and how many came
/// out, the same files in the same order. It is what tells, at every change of the conversation, whether the card at the end of a
/// turn is as it was: a look at the turn, and no copy of what a long diff shows.
fn turn_counts(items: &[Item], footer: usize) -> Vec<(&str, usize, usize)> {
    let end = footer.min(items.len());
    let start = items[..end].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1);
    let mut files: Vec<(&str, usize, usize)> = Vec::new();
    let mut place: HashMap<&str, usize> = HashMap::new();
    for item in &items[start..end] {
        let Item::Tool(tool) = item else { continue };
        let mut at: Option<usize> = None;
        for detail in &tool.details {
            match detail {
                Detail::File(path) => {
                    at = Some(*place.entry(path.as_str()).or_insert_with(|| {
                        files.push((path.as_str(), 0, 0));
                        files.len() - 1
                    }));
                }
                Detail::Added(_) => {
                    if let Some(at) = at {
                        files[at].1 += 1;
                    }
                }
                Detail::Removed(_) => {
                    if let Some(at) = at {
                        files[at].2 += 1;
                    }
                }
                _ => {}
            }
        }
    }
    files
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

/// What the words of the conversation are read on, as one colour: the background of the pane that the chat lies in, which is the
/// terminal's in every scheme (`Theme::derive` lays the card in it). Cursio's own two looks used to have a grey of their own here,
/// and that grey was not the colour of the pane around it: what was filled with it (the field, a block, the foot of the list) showed
/// as a band against the rest of the conversation.
fn pane(theme: Theme) -> gpui_kit::Hsla {
    crate::theme::to_hsla(theme.term.bg)
}

/// What a block of code is filled with: a little of the text over the pane.
fn block_ground(theme: Theme) -> gpui_kit::Hsla {
    mix(pane(theme), theme.text, 0.05)
}

/// What a card in the pane is filled with where it has to be told from the pane without a frame (what the user said): the pane is the
/// `Raised` tone, so a card in it is one lit step above it. Solid.
fn card_ground(theme: Theme) -> gpui_kit::Hsla {
    design::selected(&theme, Tone::Raised)
}

/// What a well in the pane is filled with: what a command printed, the lines of a diff, a file that was read. The `Sunken` tone: darker
/// than the pane on a dark scheme and on a light one. Solid.
fn well_ground(theme: Theme) -> gpui_kit::Hsla {
    design::fill(&theme, Tone::Sunken)
}

/// The colours of the code in a block, fitted to the ground that the block is filled with, in every scheme: that ground is the pane's,
/// whose colour is the scheme's own, so no palette that was measured on a grey of its own can be right for it.
fn code_palette(theme: Theme) -> highlight::Palette {
    highlight::palette_on(&theme, block_ground(theme))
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
    // They are also set on the chips, pills and user cards (the pane with a little of the text over it), which is the harder ground in some schemes
    // (Solarized Dark reads 4.2 to 1 there): the dim text moves towards the plain text by as little as makes it readable on all of them.
    let (pane, chip, pill) = (pane(theme), over(mix(theme.chip, theme.text, 0.07), pane(theme)), over(theme.pill_active, pane(theme)));
    // The card of what the user said and the well of what a tool printed are grounds that words are quiet on as well.
    let (card, well) = (card_ground(theme), well_ground(theme));
    let reads = |ink: gpui_kit::Hsla| {
        [pane, chip, pill, card, well].into_iter().all(|ground| contrast(ink, ground) >= READABLE)
    };
    (0..=10).map(|step| mix(theme.text_dim, theme.text, step as f32 / 10.0)).find(|ink| reads(*ink)).unwrap_or(theme.text)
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

/// How much of its tone a card that says something is tinted by.
const CARD_TINT: f32 = 0.07;

/// The red of a failure and the green of a change that was made, as words on the pane.
fn red(theme: Theme) -> gpui_kit::Hsla {
    legible_on(theme.danger, pane(theme), theme)
}

fn green(theme: Theme) -> gpui_kit::Hsla {
    legible_on(theme.ok, pane(theme), theme)
}

/// What the field is, as one colour: its fill over the pane (`Theme::field_ground`, which the ring of the keyboard is held to 3 : 1 on
/// too, so that the theme's surface and this one are one definition). What is written in the field and on its pills is read on it.
fn field_ground(theme: Theme) -> gpui_kit::Hsla {
    theme.field_ground()
}

/// The one line that stands where two of the pieces over the card meet and are of one tone, or of two that cannot be told apart (the
/// queued lines over the card, the open plan over what is under it, the head of the roster over its list): one point, 6 per cent of the
/// text's colour over the ground of the card, the most that a line may be. `design::divider` is the same over a tone of the ladder; the
/// card is the chip over the pane, which is no rung of it, so the line is mixed here over what the card is filled with.
fn dock_divider(theme: Theme) -> Div {
    div().flex_none().w_full().h(px(1.0)).bg(mix(field_ground(theme), theme.text, 0.06))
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
        Item::Checkpoint { turn, files, .. } => (8u8, turn, files).hash(&mut hasher),
        Item::Undone { turn, again, words, around, .. } => (9u8, turn, again, words, around.is_some()).hash(&mut hasher),
    }
    hasher.finish()
}

/// What tells each row of the conversation apart from what it was: what it says, and how it is set among the others (a head above
/// it, a fold that it is the line of, the room above it). The end of the turn that can be tried again has a button that no other has,
/// and is measured again when it has not.
#[cfg(test)]
fn signatures(log: &chat::ChatLog, slots: &[Slot]) -> Vec<u64> {
    signatures_from(log, slots, 0)
}

/// The same for the items from `from` on, which are the ones that are built into rows (see `ChatView::from`). `slots` is of all the
/// items, so that how a row is set does not depend on how many rows before it are built.
#[cfg(test)]
fn signatures_from(log: &chat::ChatLog, slots: &[Slot], from: usize) -> Vec<u64> {
    let tree = chat_tools::Tree::of(&log.items);
    signatures_from_with_tree(log, slots, from, &tree)
}

fn signature_at(
    log: &chat::ChatLog,
    slots: &[Slot],
    tree: &chat_tools::Tree,
    at: usize,
    item: &Item,
    again: Option<usize>,
    last_plan: Option<usize>,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    signature(item).hash(&mut hasher);
    slots.get(at).map(|slot| (slot.head, slot.gap.to_bits(), slot.shown, slot.shut, slot.worked, slot.fresh, slot.fold)).hash(&mut hasher);
    // The card of what a turn changed is part of the row that ends the turn.
    if matches!(item, Item::Footer { .. }) {
        turn_counts(&log.items, at).hash(&mut hasher);
        cursor::finished_children(&log.items, at).hash(&mut hasher);
    }
    (again == Some(at)).hash(&mut hasher);
    // The last plan is open while it is at work, and the ones before are shut: it is set otherwise when another comes.
    if matches!(item, Item::Plan(_)) {
        (last_plan == Some(at)).hash(&mut hasher);
    }
    // A thought is open while it is the active thought at the end of a working turn, and auto-collapses once completed.
    if matches!(item, Item::Thought(_)) {
        (log.working.is_some() && at + 1 == log.items.len()).hash(&mut hasher);
    }
    // A call that started a child is as tall as what it holds, and as the turn it is of: its row is measured again when they change.
    if let Item::Tool(tool) = item {
        if chat_tools::starts_child(tool) {
            tree.signature(&log.items, at).hash(&mut hasher);
        }
        (tree.state(&log.items, at) as u8).hash(&mut hasher);
    }
    hasher.finish()
}

fn signatures_from_with_tree(log: &chat::ChatLog, slots: &[Slot], from: usize, tree: &chat_tools::Tree) -> Vec<u64> {
    let again = log.retry().map(|retry| retry.row);
    let last_plan = log.items.iter().rposition(|item| matches!(item, Item::Plan(_)));
    log.items
        .iter()
        .enumerate()
        .skip(from)
        .map(|(at, item)| signature_at(log, slots, tree, at, item, again, last_plan))
        .collect()
}

fn signatures_from_cut(
    log: &chat::ChatLog,
    slots: &[Slot],
    from: usize,
    tree: &chat_tools::Tree,
    turn_cut: usize,
    prev_sigs: &[u64],
    last_plan: Option<usize>,
) -> Vec<u64> {
    let keep = turn_cut.saturating_sub(from);
    if keep == 0 || prev_sigs.len() <= keep {
        return signatures_from_with_tree(log, slots, from, tree);
    }
    let again = log.retry().map(|retry| retry.row);
    let mut out = Vec::with_capacity(log.items.len().saturating_sub(from));
    out.extend_from_slice(&prev_sigs[..keep]);
    for (offset, item) in log.items[turn_cut..].iter().enumerate() {
        let at = turn_cut + offset;
        out.push(signature_at(log, slots, tree, at, item, again, last_plan));
    }
    out
}

/// How high a line of the queue of messages is.
const QUEUED_ROW: f32 = 28.0;

/// What a queued message says in its line: the first line of its words, or how many files it carries when it has no words.
fn queued_summary(text: &str, files: usize) -> String {
    if !text.trim().is_empty() {
        text.lines().next().unwrap_or_default().trim().to_string()
    } else {
        format!("{files} attached {}", if files == 1 { "file" } else { "files" })
    }
}

/// What the line of a queued message says of the files that go along with its words: the message had them in its card of the conversation,
/// which it has no more while it waits. A message of files alone says how many in its summary.
fn queued_files(text: &str, files: usize) -> Option<String> {
    (files > 0 && !text.trim().is_empty()).then(|| format!("{files} {}", if files == 1 { "file" } else { "files" }))
}

/// How many of the last rows are messages that wait for their turn: only those can be taken back.
fn waiting_at_end(log: &chat::ChatLog) -> usize {
    log.items.iter().rev().take_while(|item| matches!(item, Item::User { queued: true, .. })).count()
}

/// What is done about a turn that did not end well: the same message is said again.
fn retry_button(theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    let look = ButtonCustomVariant::new(cx)
        .color(crate::design::fill(&theme, crate::design::Tone::Raised))
        .foreground(theme.text)
        .hover(theme.pill_hover)
        .active(theme.pill_active);
    named(
        Button::new("chat-retry")
            .label(chat_states::words::TRY_AGAIN)
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(PILL - 2.0))
            .px(px(S3))
            .rounded(px(crate::design::R_SMALL))
            .text_size(px(META))
            .tab_stop(false)
            .tooltip(chat_states::words::TRY_AGAIN_TIP)
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.retry(cx)).ok();
            }),
        || "chat-retry".to_string(),
    )
    .into_any_element()
}

/// A button of an error row as `retry_button` is: the same raised step of the pane, the same size, nothing that it does yet.
fn error_button(button: Button, theme: Theme, cx: &App) -> Button {
    let look = ButtonCustomVariant::new(cx)
        .color(crate::design::fill(&theme, crate::design::Tone::Raised))
        .foreground(theme.text)
        .hover(theme.pill_hover)
        .active(theme.pill_active);
    button
        .custom(look)
        .compact()
        .with_size(Size::XSmall)
        .h(px(PILL - 2.0))
        .px(px(S3))
        .rounded(px(crate::design::R_SMALL))
        .text_size(px(META))
        .tab_stop(false)
}

/// One line in the transcript for a turn that failed: a mark of the danger tone, what happened in plain words (`chat_states::plain_error`)
/// and, on the last turn only, the one thing to do about it (`Try again`, `Switch model`, `Switch account` or `Sign in`, and `Copy request ID`
/// where the service gave one). What the program said is behind `more`. An older error keeps its line and has no button: the newest owns it.
/// Nothing is red but the mark.
#[allow(clippy::too_many_arguments)]
fn turn_error_line(
    ix: usize,
    words: &str,
    again: bool,
    who: &str,
    model_setting: Option<chat::Setting>,
    expanded: bool,
    actions: AnyElement,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    cx: &App,
) -> AnyElement {
    let next_profile = crate::accounts::product_for_command(&[], who)
        .and_then(crate::accounts::another_ready_profile)
        .map(|p| p.profile);
    let plain = chat_states::plain_error_with(words, next_profile.as_deref(), crate::limits::now());
    let request_id = chat_states::extract_request_id(chat_states::clean_error_words(words));
    let (icon, danger) = ended(How::Failed, theme);
    let more = (!plain.details.is_empty()).then(|| {
        let view = view.clone();
        let label = if expanded { chat_states::words::LESS } else { chat_states::words::MORE };
        named(
            div()
                .id(("chat-error-more", ix))
                .flex_none()
                .cursor_pointer()
                .text_size(px(META))
                .text_color(dim(theme))
                .hover(move |style| style.text_color(theme.text))
                .child(label)
                .on_click(move |_: &ClickEvent, _, cx| {
                    view.update(cx, |this, cx| this.toggle(&format!("err-{ix}"), ix, cx)).ok();
                }),
            move || format!("chat-error-more-{ix}"),
        )
        .into_any_element()
    });
    let mut action_els: Vec<AnyElement> = Vec::new();
    if again {
        // A way to sign in that the agent has is its own screen; an agent that Cursio does not know has none, and says only what happened.
        let action = match plain.action.clone() {
            Some(chat_states::Action::SignIn) if crate::sessions::Product::named(who).is_none() => Some(chat_states::Action::TryAgain),
            action => action,
        };
        if let Some(action) = action {
            let label = action.label();
            match action {
                chat_states::Action::SwitchModel => {
                    // The menu is the one of the chip of the model: the models that the agent has, without how much it thinks. An agent that
                    // has no model to choose has nothing to pick from, and the line then offers what every line does.
                    let settings: Vec<chat::Setting> = model_setting.into_iter().collect();
                    match chat_options::footer(who, &settings).model.filter(|control| !control.rows.is_empty()) {
                        Some(control) => {
                            let chip = error_button(Button::new(("chat-error-model", ix)).label(label), theme, cx)
                                .dropdown_caret(true)
                                .dropdown_menu_with_anchor(Anchor::BottomLeft, model_menu(&control, theme, view));
                            action_els.push(named(div().flex_none().child(chip), || "chat-error-model".to_string()).into_any_element());
                        }
                        None => action_els.push(retry_button(theme, view, cx)),
                    }
                }
                chat_states::Action::SwitchAccount { profile } => {
                    let view = view.clone();
                    action_els.push(
                        named(
                            error_button(Button::new(("chat-error-switch-account", ix)).label(label), theme, cx).on_click(move |_: &ClickEvent, _, cx| {
                                view.update(cx, |this, cx| this.switch_account_and_retry(profile.clone(), cx)).ok();
                            }),
                            || "chat-error-switch-account".to_string(),
                        )
                        .into_any_element(),
                    );
                }
                chat_states::Action::SignIn => {
                    let view = view.clone();
                    action_els.push(
                        named(
                            error_button(Button::new(("chat-error-sign-in", ix)).label(label), theme, cx).on_click(move |_: &ClickEvent, _, cx| {
                                view.update(cx, |_, cx| cx.emit(ChatEvent::OpenTerminal)).ok();
                            }),
                            || "chat-error-sign-in".to_string(),
                        )
                        .into_any_element(),
                    );
                }
                chat_states::Action::TryAgain => action_els.push(retry_button(theme, view, cx)),
            }
        }
        if let Some(req_id) = request_id {
            action_els.push(
                named(
                    error_button(Button::new(("chat-error-copy-id", ix)).label(chat_states::words::COPY_REQUEST_ID), theme, cx).on_click(move |_: &ClickEvent, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(req_id.clone()));
                    }),
                    || "chat-error-copy-request-id".to_string(),
                )
                .into_any_element(),
            );
        }
    }
    let line = named(
        div()
            .w_full()
            .min_h(px(24.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(S2))
            .text_size(px(META))
            // The mark and the sentence wrap as one: a sentence longer than the room goes on under its own first line, beside the mark, and
            // the mark is never left alone on a line (a long first sentence in a narrow pane).
            .child(
                div()
                    .min_w_0()
                    .max_w_full()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .child(div().flex_none().child(glyph(icon, 12.0, danger)))
                    .child(div().min_w_0().text_color(if again { theme.text } else { dim(theme) }).child(SharedString::from(plain.line))),
            )
            .children(more)
            .children(action_els)
            .child(actions),
        move || format!("chat-error-line-{ix}"),
    );
    // What the program said, as it said it, under the line.
    let said = (expanded && !plain.details.is_empty()).then(|| {
        named(
            div()
                .w_full()
                .pl(px(S4 + S1))
                .text_size(px(META - 0.5))
                .text_color(dim(theme))
                .font_family(mono.clone())
                .child(SharedString::from(plain.details)),
            move || format!("chat-error-details-{ix}"),
        )
    });
    div().w_full().flex().flex_col().gap(px(S1)).child(line).children(said).into_any_element()
}

/// How long a button that copied says so.
const COPIED: Duration = widgets::Dur::CONFIRM;
/// How big the buttons under a message are.
const STRIP: f32 = 24.0;
/// How big the button that sends or stops is, and how much of that it is at the moment that it becomes the other.
const SEND: f32 = 28.0;
const STOP_TARGET: f32 = 24.0;
const SEND_FROM: f32 = 0.92;

/// The place of the footer that ends the turn which the message at `ix` is the last answer of: the first footer after it, with no
/// other answer and no message that was sent in between. None for what is not an answer, for an answer that the agent goes on from, and
/// for one whose turn is not over.
fn turn_end(items: &[Item], ix: usize) -> Option<usize> {
    if !matches!(items.get(ix), Some(Item::Said(_))) {
        return None;
    }
    for (at, item) in items.iter().enumerate().skip(ix + 1) {
        match item {
            Item::Footer { .. } => return Some(at),
            Item::Said(_) | Item::User { queued: false, .. } => return None,
            _ => {}
        }
    }
    None
}

/// Whether the message at `ix` is the last that the agent said in the last turn that is over. The buttons under it are shown there
/// all the time, as the copy and the time of day are at the end of that turn, where they are most wanted.
#[cfg(test)]
fn closes_last_turn(items: &[Item], ix: usize) -> bool {
    turn_end(items, ix).is_some_and(|end| items.iter().rposition(|item| matches!(item, Item::Footer { .. })) == Some(end))
}

/// What the buttons of a message need to know of the conversation, read once for the buttons under an answer (`message_strip`) and
/// for the corner of his box (`message_corner`).
struct StripFacts {
    actions: Vec<Action>,
    copied: bool,
    /// The buttons are shown whether or not the pointer is on the message: it is the last answer of the last turn that is over, or
    /// the message that began that turn.
    for_good: bool,
    focus: FocusHandle,
    confirm: Option<Vec<String>>,
    stamp: Option<String>,
    asking: Option<Preview>,
    /// What the question under the message goes on to do: the arrow back, or the edit box that is open on it.
    then: Then,
    /// A press on his message opens the box that edits it (`edit_box::editable`).
    can_edit: bool,
}

/// What the conversation says of the message at `ix` for its buttons; None where there is no conversation to read.
fn strip_facts(ix: usize, item: &Item, view: &WeakEntity<ChatView>, cx: &App) -> Option<StripFacts> {
    let by_user = matches!(item, Item::User { .. });
    view.read_with(cx, |this, cx| {
        let log = this.terminal.read(cx).chat()?;
        let actual = log.items.get(ix).unwrap_or(item);
        let actions = chat_msgs::actions(actual, chat_msgs::in_flight(log, ix), chat_msgs::Now::of(log));
        let copied = this.copied.is_some_and(|(at, since)| at == ix && widgets::now().saturating_duration_since(since) < COPIED);
        let focus = this.strips.borrow_mut().entry(ix).or_insert_with(|| cx.focus_handle()).clone();
        let confirm = this.revert_confirm.as_ref().and_then(|(at, _, conflicts)| (*at == ix).then(|| conflicts.clone()));
        // What the user said is stamped with the time it was sent; what the agent said, with the time its turn ended.
        let end_of_turn = turn_end(&log.items, ix);
        let stamped = if by_user { Some(ix) } else { end_of_turn };
        let stamp = stamped.and_then(|at| this.stamps.get(&at)).map(|at| clock_words(*at, crate::sessions::utc_offset(*at)));
        let asking = this.revert_ask.as_ref().filter(|ask| ask.ix == ix).map(|ask| ask.preview.clone());
        let then = match this.revert_ask.as_ref().filter(|ask| ask.ix == ix) {
            Some(ask) => ask.then,
            None if this.editing.as_ref().is_some_and(|edit| edit.ix == ix) => Then::Send,
            None => Then::Revert,
        };
        let can_edit = by_user && edit_box::editable(actual, &chat_msgs::Now::of(log));
        let last_footer = if this.render_summary.told == log.told && this.render_summary.len == log.items.len() {
            this.render_summary.last_footer
        } else {
            log.items.iter().rposition(|item| matches!(item, Item::Footer { .. }))
        };
        let for_good = if by_user { user_box::begins_last_turn(&log.items, ix) } else { end_of_turn.is_some() && end_of_turn == last_footer };
        Some(StripFacts { actions, copied, for_good, focus, confirm, stamp, asking, then, can_edit })
    })
    .ok()
    .flatten()
}

/// The picture on the button of an action: Copy shows a tick for a moment after it copied.
fn action_icon(action: Action, copied: bool) -> &'static str {
    match action {
        Action::Copy if copied => assets::CHECK,
        Action::Copy => "icons/copy.svg",
        Action::Revert => assets::UNDO,
        Action::Fork => assets::GIT_BRANCH,
        Action::SendNow => assets::PLAY,
    }
}

/// What the button of an action does when it is pressed, for the message at `ix`.
fn do_action(view: &WeakEntity<ChatView>, action: Action, ix: usize, window: &mut Window, cx: &mut App) {
    view.update(cx, |this, cx| match action {
        Action::Copy => this.copy_message(ix, cx),
        Action::Revert => this.begin_revert(ix, window, cx),
        Action::Fork => this.fork_message(ix, cx),
        Action::SendNow => this.send_now_message(ix, cx),
    })
    .ok();
}

/// What shows where the pointer is on the message (`group` is its column) or the keyboard is among its buttons. It stays in the layout
/// and in the tab order, so that nothing moves when it shows and the keyboard can reach it (an element that is not drawn is no stop of the
/// keyboard): it is faded in, and not drawn late.
fn when_pointed(element: gpui_kit::Stateful<Div>, group: SharedString) -> gpui_kit::Stateful<Div> {
    element.opacity(0.0).group_hover(group, |style| style.opacity(1.0)).in_focus(|style| style.opacity(1.0))
}

/// The buttons under what the agent said: copy and fork (`chat_msgs::actions` says which a message has now). They are in the
/// row all the time, so that nothing moves when they show: they are faded in while the pointer is over the message (`group` is its
/// column) or the keyboard is among them, and are there for good under the last answer of a turn that is over. A script knows each as
/// `msg-NAME-N`, N being the place of the message among the items; the copy is also `chat-copy-N`, the name that the copy at the end of a
/// turn had. The copy is the first of the buttons and the strip starts at the column, so that the buttons of every message stand at one x;
/// the time that its turn ended is quiet at the other end. What the user said has its buttons in the corner of its box instead (`user_row`).
fn message_strip(ix: usize, item: &Item, theme: Theme, view: &WeakEntity<ChatView>, group: SharedString, cx: &App) -> Option<AnyElement> {
    let StripFacts { actions, copied, for_good, focus, confirm, stamp, asking, then, .. } = strip_facts(ix, item, view, cx)?;
    if actions.is_empty() {
        return None;
    }
    let buttons: Vec<AnyElement> = actions
        .into_iter()
        .enumerate()
        .map(|(n, action)| {
            let (name, label, about) = (action.name(), action.label(), action.about());
            let on = view.clone();
            let button = round_button(("msg-action", ix * 8 + n), action_icon(action, copied), theme, STRIP)
                .tab_stop(true)
                .tooltip(widgets::tip(label, about, None, theme))
                .on_click(move |_: &ClickEvent, window, cx| do_action(&on, action, ix, window, cx));
            let button = named(button, move || format!("msg-{name}-{ix}"));
            // The copy under an answer is the one copy that there is for it now, and has the name of the one at the end of the turn.
            let button = if action == Action::Copy { named(button, move || format!("chat-copy-{ix}")) } else { button };
            let lit = action == Action::Copy && copied;
            div().flex_none().rounded_full().when(lit, |this| this.bg(theme.pill_active)).child(button).into_any_element()
        })
        .collect();
    // The time is quiet words, and no button: at the far end of the strip.
    let time = stamp.map(|stamp| {
        let at = div().flex_none().ml_auto().text_size(px(META)).text_color(theme.text_faint).child(SharedString::from(stamp));
        named(at, move || format!("msg-time-{ix}")).into_any_element()
    });
    // While a question is under the message, its buttons stay in sight.
    let questions = revert_questions(ix, confirm, asking, then, theme, view);
    let line = div()
        .id(("msg-strip", ix))
        .track_focus(&focus)
        .w_full()
        .h(px(STRIP))
        .mt(px(-S2))
        .flex()
        .items_center()
        .gap(px(2.0))
        .when(!for_good && questions.is_none(), |this| when_pointed(this, group))
        .children(buttons)
        .when(copied, |this| this.child(div().px(px(S1)).text_size(px(META)).text_color(theme.text_faint).child("Copied")))
        .children(time);
    match questions {
        Some(questions) => Some(div().w_full().flex().flex_col().child(line).child(questions).into_any_element()),
        None => Some(line.into_any_element()),
    }
}

/// Where the corner of his box stands: the box's own padding is `S3` at the right and `S2` at the bottom, and a button is round and holds
/// a picture of half its size, so the picture ends where the words end (the button is 6 points from the box's edge) and the middle of the
/// button is the middle of the last line of the words.
const CORNER_RIGHT: f32 = S3 - (STRIP - STRIP / 2.0) / 2.0;
const CORNER_BOTTOM: f32 = S2 - (STRIP - PROSE * PROSE_LINE) / 2.0;

/// A round button of the corner of his box: what `widgets::round_button` is, but on the lit tone of the box and not of the pane's, so
/// the tone it takes while it is pointed at is the one more step (`design::pressed`) that the arrow of the sticky card takes. It is a
/// stop of the keyboard: the corner is shown when the keyboard is among its buttons.
fn corner_button(id: (&'static str, usize), icon: &'static str, theme: Theme, cx: &App) -> Button {
    let pointed = user_box::pointed(&theme);
    let look = ButtonCustomVariant::new(cx).color(gpui_kit::transparent_black()).foreground(dim(theme)).hover(pointed).active(pointed);
    Button::new(id)
        .icon(Icon::empty().path(icon))
        // The library draws the picture at three quarters of the size it is given: this makes it half of the button.
        .with_size(Size::Size(px(STRIP * 2.0 / 3.0)))
        .rounded(px(STRIP / 2.0))
        .size(px(STRIP))
        .p_0()
        .cursor_pointer()
        .tab_stop(true)
        .custom(look)
}

/// The corner of his box: the time that he said it, quiet, and the buttons of his message (`chat_msgs::actions`), at the right, as wide as
/// `user_box::CORNER_ROOM` at the most. It is in the layout all the time, so that the box keeps its height with or without it: it is
/// faded in while the pointer is over the message or the keyboard is among its buttons, and is there for good under the last turn that is
/// over (`StripFacts::for_good`). No frame and no fill but the tone that a button takes while it is pointed at. A press on a button is its
/// own: it does not open or cut the box under it.
fn message_corner(ix: usize, facts: &StripFacts, has_questions: bool, theme: Theme, view: &WeakEntity<ChatView>, group: SharedString, cx: &App) -> gpui_kit::Stateful<Div> {
    // The corner is on the box, which is a lit step of its own in every scheme: its quiet words and the tone of a lit button follow it.
    let theme = user_box::corner_theme(theme);
    let pointed = user_box::pointed(&theme);
    let buttons = facts.actions.iter().copied().enumerate().map(|(n, action)| {
        let (name, label, about) = (action.name(), action.label(), action.about());
        let on = view.clone();
        let mut button = corner_button(("msg-action", ix * 8 + n), action_icon(action, facts.copied), theme, cx).on_click(move |_: &ClickEvent, window, cx| {
            cx.stop_propagation();
            do_action(&on, action, ix, window, cx);
        });
        button.interactivity().tooltip(widgets::tip(label, about, None, theme));
        let button = named(button, move || format!("msg-{name}-{ix}"));
        let lit = action == Action::Copy && facts.copied;
        div().flex_none().rounded_full().when(lit, |this| this.bg(pointed)).child(button).into_any_element()
    });
    let time = facts.stamp.clone().map(|stamp| {
        let at = div().flex_none().mr(px(S1)).text_size(px(META)).text_color(dim(theme)).child(SharedString::from(stamp));
        named(at, move || format!("msg-time-{ix}")).into_any_element()
    });
    let corner = div()
        .id(("msg-corner", ix))
        .track_focus(&facts.focus)
        .h(px(STRIP))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(2.0))
        .children(time)
        .children(buttons);
    if facts.for_good || has_questions { corner } else { when_pointed(corner, group) }
}

/// What stands under a message while taking it back is asked about or is in the way: what git says that putting the files back would
/// change (`revert_bar`) and, where dirty files would be overwritten, the pill that asks whether to go on. None when nothing is asked.
fn revert_questions(ix: usize, confirm: Option<Vec<String>>, asking: Option<Preview>, then: Then, theme: Theme, view: &WeakEntity<ChatView>) -> Option<AnyElement> {
    let bar = asking.map(|preview| revert_bar(ix, &preview, then, theme, view));
    let pill = confirm.map(|conflicts| revert_pill(ix, &conflicts, then, theme, view));
    (bar.is_some() || pill.is_some()).then(|| div().w_full().flex().flex_col().children(bar).children(pill).into_any_element())
}

/// The pill that says which dirty files would be overwritten by taking the conversation back (`revert-confirm-N` goes on and overwrites
/// them, `revert-cancel-N` lets it be). Under the edit box (`then` is `Then::Send`) going on says the edited words after it.
fn revert_pill(ix: usize, conflicts: &[String], then: Then, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let on_confirm = view.clone();
    let on_cancel = view.clone();
    let summary = if conflicts.len() == 1 {
        format!("Dirty file conflicts: {}", conflicts[0])
    } else {
        format!("{} dirty files would be overwritten", conflicts.len())
    };
    div()
        .mt(px(S1))
        .px(px(S2))
        .py(px(S1))
        .rounded(px(CARD))
        .bg(theme.warn.opacity(0.12))
        .border_1()
        .border_color(theme.warn.opacity(0.32))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(S2))
        .text_size(px(META))
        .child(div().min_w_0().truncate().text_color(theme.warn).child(SharedString::from(summary)))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(S1))
                .child(named(
                    div()
                        .id(("revert-confirm", ix))
                        .px(px(S2))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(theme.warn.opacity(0.22))
                        .text_color(theme.text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.warn.opacity(0.34)))
                        .on_click(move |_: &ClickEvent, window, cx| {
                            on_confirm
                                .update(cx, |this, cx| match then {
                                    Then::Revert => this.revert_to_here(ix, true, window, cx),
                                    Then::Send => this.edit_answer(ix, true, true, window, cx),
                                })
                                .ok();
                        })
                        .child(if then == Then::Send { "Overwrite & send" } else { "Overwrite & Revert" }),
                    move || format!("revert-confirm-{ix}"),
                ))
                .child(named(
                    div()
                        .id(("revert-cancel", ix))
                        .px(px(S2))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(theme.pill_hover)
                        .text_color(theme.text_dim)
                        .cursor_pointer()
                        .on_click(move |_: &ClickEvent, _, cx| {
                            on_cancel
                                .update(cx, |this, cx| {
                                    this.revert_confirm = None;
                                    cx.notify();
                                })
                                .ok();
                        })
                        .child("Cancel"),
                    move || format!("revert-cancel-{ix}"),
                )),
        )
        .into_any_element()
}

/// The question under a message whose revert was asked for (`msg-revert-confirm-N`): what putting the files back would change as git said it
/// ("Revert 3 files (+12 -5)", or "Files already match this checkpoint"), the first of the files with the lines each would take and give,
/// the way to go on (`msg-revert-yes-N`, once git has said) and the way to let it be (`msg-revert-cancel-N`). Under the edit box
/// (`then` is `Then::Send`) it has a button between the two, which says the words and leaves the files (`msg-revert-keep-N`), and the way on
/// says what it does in its words: "Revert files and send".
fn revert_bar(ix: usize, preview: &Preview, then: Then, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let (words, tone, files, ready) = match preview {
        Preview::Reading => ("Checking what would change\u{2026}".to_string(), dim(theme), &[][..], false),
        Preview::Ready(files) if files.is_empty() => (crate::chat_checkpoint::preview_words(files), dim(theme), &[][..], true),
        Preview::Ready(files) => (crate::chat_checkpoint::preview_words(files), theme.warn, &files[..], true),
        Preview::Failed(why) => (format!("Could not tell which files would change: {why}"), theme.warn, &[][..], true),
    };
    let button = |id: &'static str, label: &'static str, fill: gpui_kit::Hsla, hover: gpui_kit::Hsla, ink: gpui_kit::Hsla, live: bool| {
        let on = view.clone();
        let button = div()
            .id((id, ix))
            .px(px(S2))
            .py(px(2.0))
            .rounded(px(4.0))
            .bg(fill)
            .text_color(ink)
            .when(!live, |this| this.opacity(0.45))
            .when(live, |this| {
                this.cursor_pointer().hover(move |style| style.bg(hover)).on_click(move |_: &ClickEvent, window, cx| {
                    on.update(cx, |this, cx| match id {
                        "msg-revert-yes" => this.confirm_revert(window, cx),
                        "msg-revert-keep" => this.keep_files_and_send(window, cx),
                        _ => this.cancel_revert(cx),
                    })
                    .ok();
                })
            })
            .child(label);
        named(button, move || format!("{id}-{ix}"))
    };
    let shown = files.iter().take(REVERT_FILES_SHOWN);
    let more = files.len().saturating_sub(REVERT_FILES_SHOWN);
    let list = (!files.is_empty()).then(|| {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .text_size(px(META))
            .text_color(dim(theme))
            .children(shown.map(|(path, added, removed)| {
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .child(div().min_w_0().flex_1().truncate().child(SharedString::from(path.clone())))
                    .child(div().flex_none().text_color(green(theme)).child(SharedString::from(format!("+{added}"))))
                    .child(div().flex_none().text_color(red(theme)).child(SharedString::from(format!("\u{2212}{removed}"))))
            }))
            .when(more > 0, |this| this.child(div().child(SharedString::from(format!("and {more} more")))))
    });
    let bar = div()
        .mt(px(S1))
        .px(px(S2))
        .py(px(S1))
        .rounded(px(CARD))
        .bg(theme.warn.opacity(0.12))
        .border_1()
        .border_color(theme.warn.opacity(0.32))
        .flex()
        .flex_col()
        .gap(px(S1))
        .text_size(px(META))
        .child(
            div()
                .w_full()
                .flex()
                // Three buttons do not fit beside the words in a narrow pane, and a row of buttons that has no room does not wrap them: they
                // go under the words, at the right.
                .when(then == Then::Send, |row| row.flex_col().gap(px(S1)))
                .when(then == Then::Revert, |row| row.items_center().justify_between().gap(px(S2)))
                .child(div().min_w_0().truncate().text_color(tone).child(SharedString::from(words)))
                .child(
                    div()
                        .flex_none()
                        .when(then == Then::Send, |buttons| buttons.self_end())
                        .flex()
                        .items_center()
                        .gap(px(S1))
                        .child(button(
                            "msg-revert-yes",
                            if then == Then::Send { "Revert files and send" } else { "Confirm revert" },
                            theme.warn.opacity(0.22),
                            theme.warn.opacity(0.34),
                            theme.text,
                            ready,
                        ))
                        .children((then == Then::Send).then(|| button("msg-revert-keep", "Keep files and send", theme.pill_hover, theme.pill_active, theme.text, true)))
                        .child(button("msg-revert-cancel", "Cancel", theme.pill_hover, theme.pill_active, theme.text_dim, true)),
                ),
        )
        .children(list);
    named(bar, move || format!("msg-revert-confirm-{ix}")).into_any_element()
}

/// How many of the files that a revert would change are named in its question before the rest are counted.
const REVERT_FILES_SHOWN: usize = 5;

/// The small round button that opens a menu: three dots, no outline, a tone under it while the pointer is on it.
fn more_button(id: (&'static str, usize), theme: Theme, cx: &App) -> Button {
    let look = ButtonCustomVariant::new(cx).color(gpui_kit::transparent_black()).foreground(theme.text_faint).hover(theme.pill_hover).active(theme.pill_active);
    Button::new(id).custom(look).compact().with_size(Size::XSmall).h(px(20.0)).w(px(20.0)).px(px(0.0)).rounded(px(10.0)).tab_stop(false).child(glyph(assets::MORE, 14.0, theme.text_faint))
}

/// The one thing that a message that waits offers: to be said now. The agent is asked to stop what it is doing, and this goes first;
/// the other messages stay where they are. A quiet word that is drawn when the pointer is on the message, not a button with an outline.
fn send_now_button(id: (&'static str, usize), place: usize, text: String, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let (view, n) = (view.clone(), id.1);
    named(
        Button::new(id)
            .label("Send now")
            .ghost()
            .compact()
            .with_size(Size::XSmall)
            .h(px(PILL - 2.0))
            .px(px(S2))
            .rounded(px(PILL / 2.0))
            .text_size(px(META))
            .text_color(theme.text)
            .tab_stop(false)
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.queue_send_now(place, text.clone(), cx)).ok();
            }),
        move || format!("{}-{n}", id.0),
    )
    .into_any_element()
}

/// What the menu on a row of the queue offers besides "Send now": to change the words (they go back to the field), to go before the
/// message above or after the one below, or to be taken back out of the queue. `n` is the row, `place` its place among those that wait.
fn queue_menu(
    n: usize,
    place: usize,
    total: usize,
    text: String,
    files: Vec<String>,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let view = view.clone();
    move |mut menu, _, _| {
        let mut rows = vec![("Edit", "queue-edit")];
        if place > 0 {
            rows.push(("Move up", "queue-up"));
        }
        if place + 1 < total {
            rows.push(("Move down", "queue-down"));
        }
        rows.push(("Take it back", "queue-remove"));
        for (label, name) in rows {
            let (view, text, files) = (view.clone(), text.clone(), files.clone());
            menu = menu.item(
                PopupMenuItem::element(move |_, _| named(div().w_full().text_size(px(12.5)).child(label), move || format!("{name}-{n}")))
                    .on_click(move |_, window, cx| {
                        view.update(cx, |this, cx| match name {
                            "queue-edit" => this.queue_edit(place, text.clone(), files.clone(), window, cx),
                            "queue-up" => this.queue_move(place, place - 1, cx),
                            "queue-down" => this.queue_move(place, place + 1, cx),
                            _ => {
                                this.unqueue(place, text.clone(), cx);
                            }
                        })
                        .ok();
                    }),
            );
        }
        menu
    }
}

/// What the menu beside the copy of a message offers: the words, or the Markdown.
/// Centres `inner` in the conversation column (`max_w(px(COLUMN))`), so that the rows of the list and the composer below them share one width.
fn in_column(inner: Div) -> Div {
    div().w_full().flex().justify_center().child(inner.w_full().max_w(px(COLUMN)).min_w_0())
}

/// The first row of a long conversation while its earlier rows are not built: how many there are, the way to the next of them and,
/// when they are not too many to be all drawn at once, the way to all of them.
fn earlier_row(earlier: Option<chat_msgs::Earlier>, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let Some(earlier) = earlier else { return div().into_any_element() };
    let fill = mix(theme.chip, theme.text, 0.07);
    let pill = |id: &'static str, words: String, all: bool| {
        let view = view.clone();
        named(
            div()
                .id(id)
                .h(px(PILL))
                .px(px(S3))
                .flex_none()
                .flex()
                .items_center()
                .rounded(px(PILL / 2.0))
                .bg(fill)
                .cursor_pointer()
                .hover(move |style| style.bg(theme.pill_hover))
                .text_size(px(META))
                .text_color(dim(theme))
                .child(SharedString::from(words))
                .on_click(move |_: &ClickEvent, _, cx| {
                    view.update(cx, |this, cx| this.show_earlier(all, cx)).ok();
                }),
            move || id.to_string(),
        )
    };
    in_column(
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(S2))
            .pb(px(S3))
            // Also known by how many rows are left out, which is what a script reads to see that the window moved.
            .child(named(pill("chat-earlier", earlier.words(), false), move || format!("chat-earlier-of-{}", earlier.hidden)))
            .when(earlier.all, |this| this.child(pill("chat-earlier-all", "Show all".to_string(), true))),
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
/// begins a turn of the agent that has one, the head of the turn (see `slots`).
fn row(item: &Item, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, _window: &mut Window, cx: &mut App) -> AnyElement {
    let slot = view.read_with(cx, |this, _| this.slots.get(ix).copied()).ok().flatten().unwrap_or(Slot::ALONE);
    // Whether the work that this row is of, or the line of, is shown, and the move that its opening or shutting is in: the line and the
    // rows under it are one disclosure, and move as one.
    let shown_run = |first: usize, cx: &App| {
        view.read_with(cx, |this, _| {
            let open = this.run_open(first, slot.shut);
            (open, this.looked(&format!("fold-{first}"), open, widgets::Tempo::OPEN))
        })
        .unwrap_or((!slot.shut, None))
    };
    let (run_is_open, moving) = match slot.shown {
        Shown::Run(_) => shown_run(ix, cx),
        Shown::Inside(first) => shown_run(first, cx),
        _ => (false, None),
    };
    // Among the rows of a run that is shut, and where a question stands for the tool, there is no row (but for the time that the run takes
    // to shut).
    let hidden = match slot.shown {
        Shown::Hidden => true,
        Shown::Inside(_) => !run_is_open && moving.is_none(),
        _ => false,
    };
    // A message that waits for its turn is the line over the field and no row of the conversation, whatever the slot says of it.
    if hidden || is_parked(item) {
        return div().into_any_element();
    }
    let open_run = matches!(slot.shown, Shown::Run(_)) && run_is_open;
    // What can be done with a message is its buttons, which show while the pointer is over the message (its whole column is the group) or
    // the keyboard is among them: in the corner of his box, and in a row under the agent's answer.
    let group: SharedString = format!("msg-{ix}").into();
    let own = |cx: &mut App| -> AnyElement {
        match item {
            Item::User { text, files, .. } => user_row(text, files, ix, item, theme, view, group.clone(), cx),
            Item::Said(text) => {
                // What the agent is saying now, as the last thing of a turn that goes on, may end in a block that is not closed: it is shown as written.
                let writing = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() && ix + 1 == log.items.len())).unwrap_or(false);
                said_row(text, ix, writing, theme, mono, view, cx)
            }
            Item::Thought(text) => thought_row(text, ix, theme, view, cx),
            Item::Tool(tool) => tool_row(tool, ix, ix, theme, mono, view, cx),
            Item::Plan(steps) => plan_row(steps, ix, theme, view, cx),
            Item::Ask(ask) => ask_dock::row(ask, ix, theme, view, cx),
            Item::Footer { how, words, secs } => footer_row(ix, *how, words, *secs, slot.fold, theme, mono, view, cx),
            Item::Note { text, bad } => notes::row(ix, text, *bad, theme),
            Item::Checkpoint { turn, scope, root, files } => {
                // The line at the end of a turn that changed files has the way back (`Undo All`, through this very checkpoint): a second
                // line with another one would say it twice, so this one has no height (the item is still there for the line to use).
                let yields = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().is_some_and(|log| turn::checkpoint_yields(&log.items, ix))).unwrap_or(false);
                if yields {
                    div().w_full().h(px(0.0)).into_any_element()
                } else {
                    undo::checkpoint_row(ix, crate::chat_checkpoint::Turn { root: root.into(), scope: scope.clone(), n: *turn }, *files, theme, view, cx)
                }
            }
            Item::Undone { words, .. } => undo::undone_row(words, theme),
        }
    };
    // Where motion is wanted, a row that has just come fades in.
    let arrival = view.read_with(cx, |this, _| this.arrival(ix)).ok().flatten();
    // The line of a run is the row of its first thing; when the run is open, the thing itself is under the line, set in a little (no
    // rule down its edge: the room it is set in says it is inside).
    let body: AnyElement = match slot.shown {
        // A run of one that is open of itself (a turn that goes on, no line of how long it took) is its row and nothing over it: a line
        // that says what the row says would say it twice (a thought that is being thought would be `Thought` over `Thinking`).
        Shown::Run(count) if turn::is_bare(count, open_run, slot.shut, slot.worked) => own(cx),
        Shown::Run(count) => {
            let line = fold_row(ix, count, open_run, moving, slot.worked, theme, view, cx);
            let inner = (open_run || moving.is_some())
                .then(|| motion::reveal(div().relative().w_full().pl(px(S4)).child(own(cx)), ("chat-open", ix), moving, widgets::Tempo::OPEN));
            div().w_full().flex().flex_col().gap(px(S1)).child(line).children(inner).into_any_element()
        }
        _ => own(cx),
    };
    let head = slot.head.then(|| {
        let who = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map(|log| log.who.clone())).ok().flatten().unwrap_or_default();
        head_row(&who, theme)
    });
    // The rows of a run that was opened are set in a little, under the line of the run.
    let inside = matches!(slot.shown, Shown::Inside(_));
    // The words that a fold has taken in have no buttons on the line of the fold.
    let strip = if matches!(item, Item::Said(_)) && !matches!(slot.shown, Shown::Run(_)) { message_strip(ix, item, theme, view, group.clone(), cx) } else { None };
    let top_gap = if slot.fresh { 0.0 } else { slot.gap };
    // A row that says what Command-F looks for is lit (see `find_light`).
    let lit = view.read_with(cx, |this, _| this.find.hit(ix)).ok().flatten().map(|hit| find_light(hit, top_gap, ix, theme));
    let outer = in_column(
        div()
            .relative()
            .pt(px(top_gap))
            .group(group)
            .flex()
            .flex_col()
            .gap(px(S2))
            .when(inside, |this| this.pl(px(S4)))
            .children(head)
            .child(body)
            .children(strip)
            .children(lit),
    );
    // What the agent ends a turn with, what it asks, and what the user said come up from a little below as they clear (see `motion::arrive`;
    // a message that the agent took from the queue comes up from the line over the field as that line goes); a tool row and the header line
    // of a group appear whole in one frame (`fades`); the rest fades in.
    let come = match item {
        Item::Footer { .. } | Item::Ask(_) | Item::User { .. } => motion::arrive(outer, arrival),
        _ if !fades(item, slot.shown) => outer.into_any_element(),
        // What the list glides in comes whole: the glide is its coming (see `glide`).
        _ => fade_in(outer, arrival.filter(|_| !view.read_with(cx, |this, _| this.glides(ix)).unwrap_or(false))),
    };
    // The line of a run is as it is when the run opens: it is the rows under it that come, each as the line of the run opens or shuts them.
    let row = match slot.shown {
        Shown::Inside(_) => motion::reveal(come, ("chat-fold-row", ix), moving, widgets::Tempo::OPEN),
        _ => come,
    };
    with_new_line(row, slot.fresh, slot.gap, inside, theme)
}

/// How high the `"New"` divider line is above the first unread item.
const NEW_LINE_ROW: f32 = 28.0;

/// The `"New"` line above the first unread item (or the fold of its shut run): 28 points high, the word `"New"` in the accent at
/// the reading edge, and a quiet rule of tone only (`design::divider`, no border) on its side, with no motion.
fn new_line_row(theme: Theme) -> AnyElement {
    named(
        div()
            .w_full()
            .h(px(NEW_LINE_ROW))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(
                div()
                    .text_size(px(META))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(relative(1.0))
                    .text_color(theme.text_dim)
                    .child("New"),
            )
            .child(div().flex_1().min_w_0().child(design::divider(&theme, Tone::Raised))),
        || "chat-new-line".to_string(),
    )
    .into_any_element()
}

fn with_new_line(row: AnyElement, fresh: bool, gap: f32, inside: bool, theme: Theme) -> AnyElement {
    if !fresh {
        return row;
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .pt(px(gap))
        .child(in_column(div().w_full().when(inside, |this| this.pl(px(S4))).child(new_line_row(theme))))
        .child(row)
        .into_any_element()
}

/// What lights the row of an item that says the words that Command-F looks for: a faint wash of the accent on each, and on the one that is
/// looked at a ring of it a pixel wide. It lies over the row and takes no room, so that no row changes its height for it (the list has
/// measured them), and it takes no click. `top` is the room above the row, which is not part of it.
fn find_light(hit: find::Hit, top: f32, ix: usize, theme: Theme) -> AnyElement {
    let current = hit == find::Hit::Current;
    let light = div()
        .absolute()
        .top(px(top))
        .bottom_0()
        .left(px(-S2))
        .right(px(-S2))
        .rounded(px(CARD))
        .bg(theme.accent.opacity(if current { 0.10 } else { 0.05 }));
    if current {
        named(light.border_1().border_color(theme.accent.opacity(0.8)), move || format!("chat-find-hit-{ix}")).into_any_element()
    } else {
        light.into_any_element()
    }
}

/// How long a row that came, or rows that were opened, are told to move in: twice what the longest of their moves takes
/// (`Dur::NORMAL`), so that it is over when the row is looked at as an ordinary one.
const ARRIVED: Duration = widgets::Dur::SLOWER;

/// Notes the rows that came with the last look at the conversation (those after the `before` that were there), for them to fade in,
/// with what each was when it came; and forgets those that came longer ago than `ARRIVED`. A row that is scrolled back to later, or
/// is set otherwise as the agent goes on writing it, is not one that came: it does not fade again.
fn note_arrivals(arrived: &mut HashMap<usize, (u64, Instant)>, before: usize, sigs: &[u64], now: Instant) {
    arrived.retain(|_, (_, at)| now.saturating_duration_since(*at) < ARRIVED);
    for (at, sig) in sigs.iter().enumerate().skip(before) {
        arrived.insert(at, (*sig, now));
    }
}

/// Notes the rows of messages that waited for their turn and were taken by the agent: they had no row (see `parked`) at the last look, and
/// have one now (`was` are the slots as they were, `slots` as they are). Each comes as a row that came, in its place among the rows that
/// are built, which begin at `from` (`sigs` are of those), as the line of it in the queue goes.
fn note_taken(arrived: &mut HashMap<usize, (u64, Instant)>, items: &[Item], was: &[Slot], slots: &[Slot], from: usize, sigs: &[u64], now: Instant) {
    for (at, (old, new)) in was.iter().zip(slots).enumerate().skip(from) {
        let taken = matches!(old.shown, Shown::Hidden) && !matches!(new.shown, Shown::Hidden) && matches!(items.get(at), Some(Item::User { queued: false, .. }));
        if let Some(sig) = sigs.get(at - from).filter(|_| taken) {
            arrived.insert(at - from, (*sig, now));
        }
    }
}

/// What tells one fade from another that is in the same place: the place of the row, and what it was (or how many were opened) when
/// the fade began. The library keeps an animation for as long as its id is that of what is painted.
fn fade_key(place: usize, was: u64) -> usize {
    let mut hasher = DefaultHasher::new();
    (place, was).hash(&mut hasher);
    hasher.finish() as usize
}

/// Whether a row that has just arrived fades in. A tool row (`Item::Tool`) and the header line of a group (`Shown::Run`) appear whole in
/// one frame (study §1 E1, E2); a thought's header row is not isolated in the recording's frames, and the other rows keep their fade. The
/// answer's own streamed text (`Item::Said`) is not touched by the chunk fade: whether Cursor fades the text of an answer is not in the
/// recording.
fn fades(item: &Item, shown: Shown) -> bool {
    !matches!(item, Item::Tool(_)) && !matches!(shown, Shown::Run(_))
}

/// The row, fading in over `Tempo::COME` when it has a `key` (it just came, and motion is wanted), and as it is when it has none.
fn fade_in(row: Div, key: Option<usize>) -> AnyElement {
    match key {
        Some(key) => widgets::eased(true, row, ("chat-row-in", key), widgets::Tempo::COME.time, move |row: Div, time| row.opacity(widgets::Tempo::COME.curve.at(time))),
        None => row.into_any_element(),
    }
}

/// The end of a turn, as a quiet line under the answer: how it ended when it did not end well, with the way to try again, then the way to
/// copy what the agent said in the turn and the time of day it was said. Those two show when the pointer is on the line, and always
/// on the last answer, where they are most wanted. A turn that ended well and is not to be tried again has neither: the buttons under its
/// last answer have the copy and the time (`message_strip`), and a second pair here would only say it twice. What is left of it is the
/// card of what it changed, or a row with no height when it changed nothing. A script knows the row as `chat-footer-N`.
///
/// The end of a turn that failed and was tried again has no error of its own: the last of them is one line that says how many tries failed
/// (`Failed 2 times`, `chat-error-count-N`), and the newest try, under it, has its error in full (`fold`: see `chat::Fold`). What each of
/// those turns changed is still the card above its line.
#[allow(clippy::too_many_arguments)]
fn footer_row(ix: usize, how: How, words: &str, secs: u64, fold: chat::Fold, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (icon, color) = ended(how, theme);
    // Only the end of the last turn can be tried again, and only when it did not end well.
    let (again, answer, last, stamp, edits, finished, who, model_setting, expanded) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat();
            let last = log.is_some_and(|log| {
                let last_footer = if this.render_summary.told == log.told && this.render_summary.len == log.items.len() {
                    this.render_summary.last_footer
                } else {
                    log.items.iter().rposition(|item| matches!(item, Item::Footer { .. }))
                };
                last_footer == Some(ix)
            });
            let stamp = this.stamps.get(&ix).map(|at| clock_words(*at, crate::sessions::utc_offset(*at)));
            let edits = log.map(|log| turn_edits(&log.items, ix)).unwrap_or_default();
            let finished = log.map_or(0, |log| cursor::finished_children(&log.items, ix));
            let who = log.map(|log| log.who.clone()).unwrap_or_default();
            let model_setting = log
                .and_then(|log| log.settings.iter().find(|s| s.category == "model" || s.id == "model").cloned());
            let expanded = this.is_open(&format!("err-{ix}"), false);
            (
                log.and_then(|log| log.retry()).is_some_and(|retry| retry.row == ix),
                log.and_then(|log| turn_answer(&log.items, ix)),
                last,
                stamp,
                edits,
                finished,
                who,
                model_setting,
                expanded,
            )
        })
        .unwrap_or_default();
    // What the turn changed is a card above the line, when it changed files; and what its background tasks came to is a line of words.
    let card = (!edits.is_empty()).then(|| edits_card(ix, &edits, theme, mono, view, cx));
    let tasks = cursor::finished_words(finished).map(|words| cursor::finished_line(ix, words, theme));
    // Files that it changed which its plan does not speak of are a banner over the card, on the last turn only (see `govern`).
    let drift = if edits.is_empty() {
        None
    } else {
        view.read_with(cx, |this, cx| this.strays_of(ix, cx)).ok().flatten().and_then(|strays| govern::drift_banner(ix, &strays, theme, mono, view))
    };
    if (how == How::Fine && !again) || fold == chat::Fold::Earlier {
        let row = if card.is_none() && tasks.is_none() && drift.is_none() {
            div().w_full().h(px(0.0))
        } else {
            div().w_full().flex().flex_col().gap(px(S2)).children(drift).children(card).children(tasks)
        };
        return named(row, move || format!("chat-footer-{ix}")).into_any_element();
    }
    let group: SharedString = format!("footer-{ix}").into();
    let actions = div()
        .flex()
        .items_center()
        .gap(px(S1))
        .when_some(answer, |this, (at, text)| {
            this.child(named(
                div().child(Clipboard::new(("copy-said", at)).value(SharedString::from(text)).tooltip("Copy the answer")),
                move || format!("chat-copy-{at}"),
            ))
        })
        .when_some(stamp, |this, stamp| this.child(div().px(px(S1)).text_color(theme.text_faint).child(SharedString::from(stamp))));
    let actions = if last {
        actions.into_any_element()
    } else {
        div().opacity(0.0).group_hover(group.clone(), |style| style.opacity(1.0)).child(actions).into_any_element()
    };
    let line = if let (How::Failed, chat::Fold::Failures(times)) = (how, fold) {
        // The tries that failed before the one under it: one line, and what the newest of them said is its own line below.
        named(
            div()
                .group(group)
                .w_full()
                .min_h(px(24.0))
                .flex()
                .items_center()
                .gap(px(S2))
                .text_size(px(META))
                .text_color(dim(theme))
                .child(glyph(icon, 12.0, color))
                .child(div().min_w_0().child(SharedString::from(chat_states::words::failed_times(times))))
                .child(actions),
            move || format!("chat-error-count-{ix}"),
        )
        .into_any_element()
    } else if how == How::Failed {
        div().group(group).child(turn_error_line(ix, words, again, &who, model_setting, expanded, actions, theme, mono, view, cx)).into_any_element()
    } else if how == How::Stopped {
        let stop_words = chat_states::stopped_line_words(words);
        named(
            div()
                .w_full()
                .min_h(px(24.0))
                .group(group)
                .flex()
                .items_center()
                .gap(px(S2))
                .text_size(px(META))
                .text_color(dim(theme))
                .child(glyph(icon, 12.0, color))
                .child(div().min_w_0().child(SharedString::from(stop_words)))
                .when(again, |this| this.child(retry_button(theme, view, cx)))
                .child(actions),
            move || format!("chat-stopped-line-{ix}"),
        )
        .into_any_element()
    } else {
        div()
            .w_full()
            .min_h(px(24.0))
            .group(group)
            .flex()
            .items_center()
            .gap(px(S2))
            .text_size(px(META))
            .text_color(dim(theme))
            .when(how != How::Fine, |this| {
                this.child(glyph(icon, 12.0, color)).child(div().min_w_0().child(SharedString::from(format!("{words} \u{b7} {}", turn::duration_words(secs)))))
            })
            .when(again, |this| this.child(retry_button(theme, view, cx)))
            .child(actions)
            .into_any_element()
    };
    named(div().w_full().flex().flex_col().gap(px(S2)).children(drift).children(card).children(tasks).child(line), move || format!("chat-footer-{ix}")).into_any_element()
}

/// The one line at the end of a turn that changed files: `3 Files Changed +19 −3`, which a press opens to a row for each file (the badge
/// of its language, its bare name, plain counts, and a press on it shows what was changed in it), and at its right the three things to
/// do with the changes: `Review` them in the list of the window, `Undo All` (take the turn's changes back) and `Keep All`. It is one lit
/// step of the pane, with no frame, and open: what the turn did is in sight and a press on the title shuts it (and what a person shut
/// stays shut). With more than five files only four have a row and the fifth row, `Show 2 more`, looks like theirs and lists the rest
/// where they are (`turn::card_rows`); a card opened up to `MOST_EDITED` ends with words that say where the others are. `Undo All` is
/// what `Revert Turn` was and what the checkpoint line's `Undo` was (`turn::checkpoint_yields`): one way back, not two.
fn edits_card(ix: usize, files: &[Edited], theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    let (added, removed) = files.iter().fold((0, 0), |(added, removed), file| (added + file.added, removed + file.removed));
    let key = format!("edits-{ix}");
    let open = view.read_with(cx, |this, _| this.is_open(&key, true)).unwrap_or(true);
    let more_key = format!("edits-more-{ix}");
    let more_open = view.read_with(cx, |this, _| this.is_open(&more_key, false)).unwrap_or(false);
    let turn_state = view.read_with(cx, |this, _| this.turn_change_state(ix)).unwrap_or_default();
    let title = turn::changed_words(files.len());
    let chevron = |open: bool| glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 12.0, theme.text_faint);
    let (shut, keep_view, revert_view, review) = (view.clone(), view.clone(), view.clone(), view.clone());
    let kept = turn_state == chat_tools::HunkState::Accepted;
    let reverted = turn_state == chat_tools::HunkState::Rejected;
    let card = card_ground(theme);
    // What can be done is words that are buttons: a tone under `Review`, the other two with nothing round them until they are pointed at.
    let word = |id: (&'static str, usize), label: &'static str, kind: widgets::Kind, ink: Option<gpui_kit::Hsla>| {
        let button = widgets::button(id, label, kind, theme).h(px(24.0)).px(px(S3)).rounded(px(design::R_SMALL)).text_size(px(META)).tab_stop(false);
        match ink {
            Some(ink) => button.text_color(ink),
            None => button,
        }
    };
    let header = div()
        .w_full()
        .min_h(px(32.0))
        .px(px(S3))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(S2))
        .text_size(px(ROW))
        .child(named(
            div()
                .id(("edits", ix))
                .flex_1()
                .min_w(px(140.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .gap(px(S2))
                .cursor_pointer()
                .on_click({
                    let key = key.clone();
                    move |_: &ClickEvent, _, cx| {
                        let key = key.clone();
                        shut.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                    }
                })
                .child(div().w(px(12.0)).flex_none().child(chevron(open)))
                .child(div().flex_none().font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(title)))
                .child(counts_chip((added, removed), theme, mono)),
            move || format!("turn-changes-{ix}"),
        ))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(S1))
                .child(named(
                    named(
                        named(
                            word(("review", ix), "Review", widgets::Kind::Secondary, None).on_click(move |_: &ClickEvent, _, cx| {
                                review.update(cx, |_, cx| cx.emit(ChatEvent::Review)).ok();
                            }),
                            move || format!("chat-review-{ix}"),
                        ),
                        move || format!("turn-open-changes-{ix}"),
                    ),
                    move || format!("turn-edits-open-{ix}"),
                ))
                .child(named(
                    named(
                        word(("turn-revert", ix), if reverted { "Undone" } else { "Undo All" }, widgets::Kind::Quiet, Some(if reverted { red(theme) } else { dim }))
                            .on_click(move |_: &ClickEvent, window, cx| {
                                revert_view.update(cx, |this, cx| this.revert_turn_changes(ix, window, cx)).ok();
                            }),
                        move || format!("turn-revert-{ix}"),
                    ),
                    move || format!("turn-edits-revert-{ix}"),
                ))
                .child(named(
                    named(
                        word(("turn-keep", ix), if kept { "Kept" } else { "Keep All" }, widgets::Kind::Quiet, Some(if kept { green(theme) } else { theme.text }))
                            .on_click(move |_: &ClickEvent, _, cx| {
                                keep_view.update(cx, |this, cx| this.keep_turn_changes(ix, cx)).ok();
                            }),
                        move || format!("turn-keep-all-{ix}"),
                    ),
                    move || format!("turn-edits-keep-{ix}"),
                )),
        );
    let rows = open.then(|| {
        let dirs = cursor::dirs_shown(&files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>());
        let plan = turn::card_rows(files.len(), more_open, MOST_EDITED);
        let shown = files.iter().take(plan.shown).enumerate().map(|(at, file)| {
            let key = format!("edit-{ix}-{at}");
            let diff = view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
            let name = file.path.rsplit('/').next().unwrap_or(&file.path).to_string();
            // A badge for the languages that have one; the others keep the picture of a file.
            let lead: AnyElement = match cursor::kind_of(&file.path) {
                Some(kind) => cursor::file_badge(kind, theme, card).into_any_element(),
                None => {
                    let icon = if highlight::Lang::from_path(std::path::Path::new(&file.path)).is_some() { assets::FILE_CODE } else { assets::FILE };
                    glyph(icon, 13.0, dim).into_any_element()
                }
            };
            let toggle = view.clone();
            // The row is lit one step more than the card is, when it is pointed at: the card is itself one step up from the pane.
            let on = design::pressed(&theme, Tone::Raised);
            let line = div()
                .id(("edited", ix * 1000 + at))
                .w_full()
                .h(px(28.0))
                .px(px(S3))
                .flex()
                .items_center()
                .gap(px(S2))
                .rounded(px(design::R_SMALL))
                .cursor_pointer()
                .hover(move |style| style.bg(on))
                .text_size(px(ROW))
                .on_click(move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                })
                .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(lead))
                // The name is always in sight; the folder, which is only there where two files have the same name, gives way to it.
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .overflow_hidden()
                        .child(div().min_w_0().truncate().text_color(dim).child(SharedString::from(dirs[at].clone())))
                        .child(div().flex_none().text_color(theme.text).child(SharedString::from(name))),
                )
                .child(cursor::plain_counts((file.added, file.removed), theme, mono))
                .child(chevron(diff));
            let line = named(line, move || format!("chat-edit-{ix}-{at}"));
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(line)
                .when(diff, |this| {
                    let body = div().w_full().px(px(S2)).pb(px(S2)).child(details_most(&file.lines, MOST_DETAIL, theme, mono));
                    this.child(named(body, move || format!("chat-edit-diff-{ix}-{at}")))
                })
        });
        // The last row is the one that lists the rest, which has the look of a file's row (its height, its tone under the pointer, a quiet
        // picture where the file's badge is); once the rest is listed, what is left past the cap is words, since only `Review` has them.
        let more = plan.more.map(|more| {
            if more_open {
                return div().w_full().px(px(S3)).py(px(S1)).text_size(px(META)).text_color(dim).child(SharedString::from(turn::more_words(more))).into_any_element();
            }
            let toggle = view.clone();
            let key = more_key.clone();
            let on = design::pressed(&theme, Tone::Raised);
            let line = div()
                .id(("edits-more", ix))
                .w_full()
                .h(px(28.0))
                .px(px(S3))
                .flex()
                .items_center()
                .gap(px(S2))
                .rounded(px(design::R_SMALL))
                .cursor_pointer()
                .hover(move |style| style.bg(on))
                .text_size(px(ROW))
                .text_color(dim)
                .on_click(move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                })
                .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(glyph(assets::MORE, 13.0, theme.text_faint)))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(turn::show_more_words(more))));
            named(line, move || format!("chat-edits-more-{ix}")).into_any_element()
        });
        div().w_full().flex().flex_col().pb(px(S1)).children(shown).children(more)
    });
    named(
        div().w_full().flex().flex_col().rounded(px(design::R_CONTROL)).bg(card).overflow_hidden().child(header).children(rows),
        move || format!("chat-turn-edits-{ix}"),
    )
    .into_any_element()
}

/// How long the agent worked, as the line of its work says it: `Worked for 6m 34s`.
fn worked_words(secs: u64) -> String {
    format!("Worked for {}", turn::duration_words(secs))
}

/// The time of day at a moment for someone whose clock is `offset` seconds ahead of UTC: `14:53`.
fn clock_words(at: SystemTime, offset: i64) -> String {
    let secs = at.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64) + offset;
    let day = secs.rem_euclid(86_400);
    format!("{:02}:{:02}", day / 3600, day % 3600 / 60)
}

// ---- what the agent says ----------------------------------------------------------------------

/// A part of what the agent said, as it is set. The library sets Markdown well enough for paragraphs, tables and rules, and not
/// well enough for what is looked at most: a heading that is more than bold, a list that stands in from the text with its markers
/// quiet, a quotation with its bar, a block of code with a head and a line that does not wrap. So the text is cut into these parts,
/// the library sets the paragraphs of each and the rest is set here.
#[derive(Clone, Debug, PartialEq, Hash)]
enum Block {
    /// Paragraphs, and whatever else the library sets.
    Prose(String),
    /// A heading of this level (1 to 6).
    Heading(u8, String),
    /// Lines of code between fences, with the language that the opening fence names (empty when it names none).
    Code { lang: String, code: String },
    /// A quotation, without the marks that make it one.
    Quote(String),
    /// A list: each of its items, one after the other, whatever the depth.
    List(Vec<Bullet>),
}

/// One item of a list: how far in it stands (0 for the first level), what stands before it (a dot, or `3.` as it was written) and
/// what it says, which may go on over lines.
#[derive(Clone, Debug, PartialEq, Hash)]
struct Bullet {
    depth: usize,
    marker: String,
    text: String,
}

#[derive(Clone, Debug)]
struct SharedBullet {
    depth: usize,
    marker: SharedString,
    text: SharedString,
}

#[derive(Clone, Debug)]
enum SharedBlock {
    Prose(SharedString),
    Heading(u8, SharedString),
    Code { lang: String, code: String },
    Quote(SharedString),
    List(Arc<[SharedBullet]>),
}

impl SharedBlock {
    fn from_block(block: Block) -> Self {
        match block {
            Block::Prose(words) => Self::Prose(SharedString::from(words)),
            Block::Heading(level, words) => Self::Heading(level, SharedString::from(words)),
            Block::Code { lang, code } => Self::Code { lang, code },
            Block::Quote(words) => Self::Quote(SharedString::from(words)),
            Block::List(bullets) => Self::List(
                bullets
                    .into_iter()
                    .map(|b| SharedBullet {
                        depth: b.depth,
                        marker: SharedString::from(b.marker),
                        text: SharedString::from(b.text),
                    })
                    .collect::<Vec<_>>()
                    .into(),
            ),
        }
    }

    fn matches_block(&self, block: &Block) -> bool {
        match (self, block) {
            (Self::Prose(a), Block::Prose(b)) => a.as_ref() == b.as_str(),
            (Self::Heading(la, a), Block::Heading(lb, b)) => la == lb && a.as_ref() == b.as_str(),
            (Self::Code { lang: la, code: ca }, Block::Code { lang: lb, code: cb }) => la == lb && ca == cb,
            (Self::Quote(a), Block::Quote(b)) => a.as_ref() == b.as_str(),
            (Self::List(a), Block::List(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b).all(|(sa, sb)| {
                        sa.depth == sb.depth
                            && sa.marker.as_ref() == sb.marker.as_str()
                            && sa.text.as_ref() == sb.text.as_str()
                    })
            }
            _ => false,
        }
    }

    fn contains_query(&self, needle_lower: &str) -> bool {
        if needle_lower.is_empty() {
            return false;
        }
        match self {
            Self::Prose(words) | Self::Heading(_, words) | Self::Quote(words) => {
                chat_msgs::plain_of(words.as_ref()).to_lowercase().contains(needle_lower)
            }
            Self::Code { code, .. } => code.to_lowercase().contains(needle_lower),
            Self::List(items) => items
                .iter()
                .any(|b| chat_msgs::plain_of(b.text.as_ref()).to_lowercase().contains(needle_lower)),
        }
    }
}

fn first_matching_part(blocks: &[SharedBlock], query: &str) -> usize {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return 0;
    }
    blocks.iter().position(|b| b.contains_query(&needle)).unwrap_or(0)
}

/// How many blocks or bytes an answer may have before each block is given a row of its own in the list: a short answer fits in one
/// screen and draws in under a millisecond as a single row (keeping its hover group, find ring and cross-block mouse selection whole),
/// while a longer answer is virtualized block by block so only the blocks in sight are laid out and painted.
const SPLIT_BLOCKS: usize = 12;
const SPLIT_BYTES: usize = 1_200;

fn should_split_said(text: &str, cut: &[Block]) -> bool {
    cut.len() > 1 && (cut.len() > SPLIT_BLOCKS || text.len() > SPLIT_BYTES)
}

#[derive(Clone, Debug)]
struct CachedSaid {
    len: usize,
    hash: u64,
    split: bool,
    ends_open: bool,
    blocks: Arc<[SharedBlock]>,
    block_sigs: Arc<[u64]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RowEntry {
    ix: usize,
    part: usize,
    parts_len: usize,
    sig: u64,
}

impl RowEntry {
    fn same_layout(self, other: Self) -> bool {
        self.ix == other.ix
            && self.part == other.part
            && (self.part + 1 == self.parts_len) == (other.part + 1 == other.parts_len)
            && self.sig == other.sig
    }
}

fn hash_of<T: Hash + ?Sized>(value: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn ensure_said(cache: &RefCell<HashMap<usize, CachedSaid>>, ix: usize, text: &str) -> CachedSaid {
    let len = text.len();
    let hash = hash_of(&text);
    if let Some(found) = cache.borrow().get(&ix).filter(|c| c.len == len && c.hash == hash) {
        return found.clone();
    }
    let cut = row_blocks(text);
    let split = should_split_said(text, &cut);
    let raw = if split { cut } else { blocks(text) };
    let ends_open = visual::ends_open(text);
    let prev = cache.borrow().get(&ix).cloned();
    let mut shared = Vec::with_capacity(raw.len());
    let mut sigs = Vec::with_capacity(raw.len());
    for (at, block) in raw.into_iter().enumerate() {
        let sig = hash_of(&block);
        if let Some((prev_block, prev_sig)) = prev
            .as_ref()
            .and_then(|p| p.blocks.get(at).zip(p.block_sigs.get(at).copied()))
            .filter(|(prev_block, prev_sig)| *prev_sig == sig && prev_block.matches_block(&block))
        {
            shared.push(prev_block.clone());
            sigs.push(prev_sig);
        } else {
            shared.push(SharedBlock::from_block(block));
            sigs.push(sig);
        }
    }
    let entry = CachedSaid {
        len,
        hash,
        split,
        ends_open,
        blocks: shared.into(),
        block_sigs: sigs.into(),
    };
    cache.borrow_mut().insert(ix, entry.clone());
    entry
}

fn build_rows_range(
    log: &chat::ChatLog,
    slots: &[Slot],
    sigs: &[u64],
    from: usize,
    range: std::ops::Range<usize>,
    last_footer: Option<usize>,
    said_blocks: &RefCell<HashMap<usize, CachedSaid>>,
) -> Vec<RowEntry> {
    let mut out = Vec::with_capacity(range.len());
    let start = range.start.max(from).min(log.items.len());
    let end = range.end.min(log.items.len());
    for ix in start..end {
        let item = &log.items[ix];
        let slot = slots.get(ix).copied().unwrap_or(Slot::ALONE);
        let item_sig = sigs.get(ix - from).copied().unwrap_or(0);
        if let Item::Said(text) = item
            && matches!(slot.shown, Shown::Plain)
        {
            let cached = ensure_said(said_blocks, ix, text);
            if cached.split {
                let parts_len = cached.blocks.len();
                let writing = log.working.is_some() && ix + 1 == log.items.len();
                let closes_last = turn_end(&log.items, ix).is_some_and(|foot| last_footer == Some(foot));
                for (part, &block_sig) in cached.block_sigs.iter().enumerate() {
                    let is_first = part == 0;
                    let is_last = part + 1 == parts_len;
                    let mut hasher = DefaultHasher::new();
                    block_sig.hash(&mut hasher);
                    if is_first {
                        (slot.head, slot.gap.to_bits(), slot.shown, slot.fresh).hash(&mut hasher);
                    }
                    if is_last {
                        (writing && cached.ends_open, closes_last, log.working.is_some()).hash(&mut hasher);
                    }
                    out.push(RowEntry {
                        ix,
                        part,
                        parts_len,
                        sig: hasher.finish(),
                    });
                }
                continue;
            }
        }
        out.push(RowEntry {
            ix,
            part: 0,
            parts_len: 1,
            sig: item_sig,
        });
    }
    out
}

/// The fence that a line opens, and the language it names: three or more backticks or tildes, with spaces before them.
fn fence_open(line: &str) -> Option<(String, String)> {
    let line = line.trim_start_matches(' ');
    let mark = line.chars().next().filter(|ch| matches!(ch, '`' | '~'))?;
    let length = line.chars().take_while(|ch| *ch == mark).count();
    if length < 3 {
        return None;
    }
    let rest = &line[length..];
    // A backtick fence has no backtick in what it says of the language (that would be a span of code on a line).
    if mark == '`' && rest.contains('`') {
        return None;
    }
    Some((mark.to_string().repeat(length), rest.split_whitespace().next().unwrap_or_default().to_string()))
}

/// Whether the line ends the block of code that the fence opened: the same mark, at least as many, and nothing after it.
fn fence_close(line: &str, fence: &str) -> bool {
    let line = line.trim();
    !line.is_empty() && line.len() >= fence.len() && line.chars().all(|ch| fence.starts_with(ch))
}

/// The level and the words of a heading that stands on a line (`## Words`), without the hashes at either end.
fn heading_of(line: &str) -> Option<(u8, String)> {
    let line = line.trim_start_matches(' ');
    let level = line.chars().take_while(|ch| *ch == '#').count();
    let rest = line[level..].strip_prefix(' ')?;
    ((1..=6).contains(&level) && !rest.trim().is_empty()).then(|| (level as u8, rest.trim().trim_end_matches('#').trim_end().to_string()))
}

/// How many spaces a line begins with, and what is after them.
fn indented(line: &str) -> (usize, &str) {
    let rest = line.trim_start_matches(' ');
    (line.len() - rest.len(), rest)
}

/// The marker of a list item and its words, when the line is one: `-`, `*` or `+`, or a number and `.` or `)`, and a space.
fn item_of(line: &str) -> Option<(String, &str)> {
    let (_, rest) = indented(line);
    let bullet = |mark: char| rest.strip_prefix(mark).and_then(|after| after.strip_prefix(' ')).map(|words| ("\u{2022}".to_string(), words));
    if let Some(found) = bullet('-').or_else(|| bullet('*')).or_else(|| bullet('+')) {
        return Some(found);
    }
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if (1..=9).contains(&digits) {
        let (number, after) = rest.split_at(digits);
        let mark = after.chars().next().filter(|ch| matches!(ch, '.' | ')'))?;
        let words = after[1..].strip_prefix(' ')?;
        return Some((format!("{number}{mark}"), words));
    }
    None
}

/// The box of a task that the words of an item begin with: `[ ]` is one that is open, `[x]` and `[X]` one that is done, and a blank or
/// the end of the words comes after it. What a list of tasks is written with; the box is a character (`\u{2610}`, `\u{2611}`) and the
/// words after it are what is left. A `[x]` anywhere else in an item is what it says.
fn task_box(words: &str) -> Option<(char, &str)> {
    let boxed = match words.get(..3)? {
        "[ ]" => '\u{2610}',
        "[x]" | "[X]" => '\u{2611}',
        _ => return None,
    };
    let rest = &words[3..];
    (rest.is_empty() || rest.starts_with(' ')).then(|| (boxed, rest.trim_start()))
}

/// Whether this marker of an item is the box of a task (see `task_item`).
fn is_task_box(marker: &str) -> bool {
    matches!(marker, "\u{2610}" | "\u{2611}")
}

/// The marker and the words of an item, with the box of a task for its marker where it begins with one: the box takes the place of a
/// bullet, and stands before the words of a numbered item, which keeps its number. An item that is no task is as it was.
fn task_item(marker: String, words: &str) -> (String, String) {
    match task_box(words) {
        Some((boxed, rest)) if marker.ends_with(['.', ')']) => (marker, format!("{boxed} {rest}").trim_end().to_string()),
        Some((boxed, rest)) => (boxed.to_string(), rest.to_string()),
        None => (marker, words.to_string()),
    }
}

/// The words of a line of a quotation, without its mark; none when the line is not one.
fn quoted(line: &str) -> Option<&str> {
    let (spaces, rest) = indented(line);
    let after = rest.strip_prefix('>').filter(|_| spaces <= 3)?;
    Some(after.strip_prefix(' ').unwrap_or(after))
}

/// How many container marks (a quotation's `>`, an item's `-` `*` `+`, `3.` or `3)`) may stand in front of the words of one line
/// and be left to the library to nest. It reads a line of them in a time that grows with the square of their number (4 KB of
/// `- - - ...` is a third of a second, 16 KB is five seconds, on the thread that draws), and a page that a model quotes can hold
/// such a line, so what is past the eighth is set as plain text.
const MOST_MARKS: usize = 8;

/// The most bytes of text that one text view is handed (see `pieces`): the library's time must stay a bound for what no container
/// makes slow either (`*a*a*a ...` grows in the same way).
const MOST_PIECE: usize = 16 << 10;

/// Where in `line` the first mark that is past `allowed` of them begins, when there is one: the marks at the front of the line, with
/// no more than a code block's room between them (more than four columns is not a nesting), each a `>`, a `-` `*` `+` before a blank,
/// or one to nine digits with a `.` or `)` before a blank. The place is that of the character that makes it a mark (the dot of `3.`).
fn first_mark_past(line: &str, allowed: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let blank = |at: usize| bytes.get(at).is_none_or(|byte| matches!(byte, b' ' | b'\t'));
    let (mut at, mut seen) = (0, 0);
    loop {
        let mut room = 0;
        while let Some(byte) = bytes.get(at).filter(|byte| matches!(byte, b' ' | b'\t')) {
            room += if *byte == b'\t' { 4 } else { 1 };
            at += 1;
        }
        let mark = match bytes.get(at) {
            Some(b'>') => at,
            Some(b'-' | b'*' | b'+') if blank(at + 1) => at,
            Some(digit) if digit.is_ascii_digit() => {
                let end = at + bytes[at..].iter().take_while(|byte| byte.is_ascii_digit()).count();
                if end - at > 9 || !matches!(bytes.get(end), Some(b'.' | b')')) || !blank(end + 1) {
                    return None;
                }
                end
            }
            _ => return None,
        };
        if room > 4 {
            return None;
        }
        if seen == allowed {
            return Some(mark);
        }
        seen += 1;
        at = mark + 1;
    }
}

/// A line with the marks that are past `MOST_MARKS` set as plain text: the first of them has a backslash before it (`\-`, `\>`,
/// `3\.`), which the library reads as the character itself, and what follows it is words in the middle of a line, where it reads
/// no mark. `taken` is how many marks were cut from the front of the line already (the `>` of a quotation's line, the `-` of an item).
fn marks_capped(line: &str, taken: usize) -> std::borrow::Cow<'_, str> {
    match first_mark_past(line, MOST_MARKS.saturating_sub(taken)) {
        Some(at) => std::borrow::Cow::Owned(format!("{}\\{}", &line[..at], &line[at..])),
        None => std::borrow::Cow::Borrowed(line),
    }
}

/// Every line of a text, capped as `marks_capped` does, for what goes to the library without being cut into parts first.
fn capped_lines(text: &str) -> String {
    text.lines().map(|line| marks_capped(line, 0)).collect::<Vec<_>>().join("\n")
}

/// A text in pieces of at most `MOST_PIECE` bytes, to be handed to the library one at a time. A piece ends where a line does: at the
/// last blank line of its second half when it has one (the library puts a gap there anyway), else at its last line end, else (a line
/// longer than a piece) after its last space, else at the last whole character. What is shorter than a piece is one.
fn pieces(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while rest.len() > MOST_PIECE {
        let mut end = MOST_PIECE;
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        let window = &rest[..end];
        let cut = window
            .rfind("\n\n")
            .map(|at| at + 2)
            .filter(|cut| *cut >= end / 2)
            .or_else(|| window.rfind('\n').map(|at| at + 1))
            .or_else(|| window.rfind(' ').map(|at| at + 1))
            .unwrap_or(end);
        let (piece, tail) = rest.split_at(cut);
        out.push(piece);
        rest = tail;
    }
    out.push(rest);
    out
}

/// What the agent said, cut into the parts that are set one way each (see `Block`). A block of code that is not closed (it is still
/// being said) goes to the end of the text.
fn blocks(text: &str) -> Vec<Block> {
    fn flush(prose: &mut Vec<std::borrow::Cow<str>>, out: &mut Vec<Block>) {
        let joined = prose.join("\n");
        if !joined.trim().is_empty() {
            out.push(Block::Prose(joined.trim_matches('\n').to_string()));
        }
        prose.clear();
    }
    let mut out = Vec::new();
    let mut prose: Vec<std::borrow::Cow<str>> = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some((fence, lang)) = fence_open(line) {
            flush(&mut prose, &mut out);
            let mut code = Vec::new();
            for next in lines.by_ref() {
                if fence_close(next, &fence) {
                    break;
                }
                code.push(next);
            }
            out.push(Block::Code { lang, code: code.join("\n") });
        } else if let Some((level, words)) = heading_of(line) {
            flush(&mut prose, &mut out);
            out.push(Block::Heading(level, marks_capped(&words, 0).into_owned()));
        } else if let Some(first) = quoted(line) {
            flush(&mut prose, &mut out);
            // A line of a quotation has lost its first mark, which counts as one of the eight.
            let mut quote = vec![marks_capped(first, 1)];
            while let Some(more) = lines.peek().and_then(|next| quoted(next)) {
                quote.push(marks_capped(more, 1));
                lines.next();
            }
            out.push(Block::Quote(quote.join("\n")));
        } else if item_of(line).is_some() {
            flush(&mut prose, &mut out);
            let mut bullets: Vec<Bullet> = Vec::new();
            let mut stops: Vec<usize> = Vec::new();
            let mut next = Some(line);
            while let Some(line) = next {
                let (spaces, rest) = indented(line);
                if let Some((marker, words)) = item_of(line) {
                    while stops.last().is_some_and(|last| *last > spaces) {
                        stops.pop();
                    }
                    if stops.last() != Some(&spaces) {
                        stops.push(spaces);
                    }
                    let depth = stops.len() - 1;
                    let marker = if depth > 0 && marker == "\u{2022}" { "\u{25e6}".to_string() } else { marker };
                    let (marker, words) = task_item(marker, words.trim());
                    bullets.push(Bullet { depth, marker, text: marks_capped(&words, 1).into_owned() });
                } else if let Some(last) = bullets.last_mut() {
                    // What goes on under an item, in a little, is more of it.
                    last.text.push('\n');
                    last.text.push_str(&marks_capped(rest.trim_end(), 0));
                }
                // The list goes on while there are items, and lines in a little under them, with blank lines between: it ends at a line
                // that is neither, and at a fence or a heading, which are blocks of their own.
                next = None;
                let mut ahead = lines.clone();
                let mut blanks = 0;
                while ahead.peek().is_some_and(|line| line.trim().is_empty()) {
                    ahead.next();
                    blanks += 1;
                }
                if let Some(candidate) = ahead.peek().copied() {
                    let (spaces, rest) = indented(candidate);
                    let goes_on = (item_of(candidate).is_some() || spaces >= 2) && fence_open(candidate).is_none() && heading_of(candidate).is_none() && !rest.is_empty();
                    if goes_on {
                        for _ in 0..blanks {
                            lines.next();
                        }
                        next = lines.next();
                    }
                }
            }
            out.push(Block::List(bullets));
        } else {
            prose.push(marks_capped(line, 0));
        }
    }
    flush(&mut prose, &mut out);
    out
}

/// Cuts what the agent said into blocks for the rows of a long answer: each paragraph or table is its own `Block::Prose`, while a
/// fenced code block (even with blank lines inside), a nested list, a quotation and a heading each stay one block.
fn row_blocks(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    for block in blocks(text) {
        match block {
            Block::Prose(words) => {
                let mut para: Vec<&str> = Vec::new();
                for line in words.lines() {
                    if line.trim().is_empty() {
                        if !para.is_empty() {
                            out.push(Block::Prose(para.join("\n")));
                            para.clear();
                        }
                    } else {
                        para.push(line);
                    }
                }
                if !para.is_empty() {
                    out.push(Block::Prose(para.join("\n")));
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// How the library sets the paragraphs that are left to it: a gap of ten points between them, a hierarchy of headings where there are
/// some in what is left to it (the ones that stand alone are cut out and set here), the code that stands in a line as a chip a little
/// smaller than the words round it. The library's own typography changed in 0.7.3; what is not chosen here is put back as it was
/// (a code block the library still sets, a table's cell), so that taking a newer library does not restyle the chat. What no hook
/// reaches (the markers and the gaps of a list, how a table shares its width) is the library's now.
pub(crate) fn prose_style(theme: Theme) -> TextViewStyle {
    TextViewStyle::default()
        .paragraph_gap(rems(10.0 / 16.0))
        .heading_font_size(|level, _| px(heading_size(level)))
        .inline_code(HighlightStyle {
            color: Some(theme.text),
            background_color: Some(mix(pane(theme), theme.text, 0.12)),
            font_weight: Some(FontWeight::NORMAL),
            ..Default::default()
        })
        // As it was: 12 px all round, no border, and the lines as far apart as those of the prose around it.
        .code_block(StyleRefinement::default().p_3().border_0().line_height(relative(PROSE_LINE)))
        // As it was: 8 px across, 4 up and down, and the size of the prose.
        .table_cell(StyleRefinement::default().px_2().py_1().text_size(px(PROSE)))
        // The head row is in the quiet words of the look: the library's own grey was one grey for every look, 2.25 : 1 on Cursio Dark and 2.10 : 1
        // on Tokyo Night, and the names that say what the numbers are nearly vanished.
        .table_head(StyleRefinement::default().text_color(dim(theme)))
}

/// How big a heading of this level is: a step for each level, as far as the words that it stands over.
fn heading_size(level: u8) -> f32 {
    match level {
        1 => 20.0,
        2 => 17.0,
        3 => 15.5,
        _ => PROSE,
    }
}

/// What tells a part of what the agent said from every other part of the conversation, for the views that keep what they were shown
/// (a selection, a scroll, the way to copy): the row it is in in the top bits, its place in the row below them, and the low 20 bits
/// left for the items of a list (`item_id`). (The ids were `row * 1000 + place` with the place cut at 999: the thousandth part of a long
/// message and the ones after it were one view.)
fn part_id(row: usize, at: usize) -> usize {
    (((row as u64 & 0xF_FFFF) << 44) | ((at as u64 & 0xFF_FFFF) << 20)) as usize
}

/// The row that a part's id (see `part_id`) was made in.
fn row_of_part(id: usize) -> usize {
    ((id as u64) >> 44) as usize
}

/// What tells an item of a list from the others of the list and of the conversation: the id of the list and the place of the item.
fn item_id(list: usize, at: usize) -> usize {
    list | (at & 0xF_FFFF)
}

#[allow(clippy::too_many_arguments)]
fn shared_block_view(
    block: &SharedBlock,
    ix: usize,
    at: usize,
    open_block: bool,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    cx: &App,
) -> AnyElement {
    let id = part_id(ix, at);
    match block {
        SharedBlock::Prose(words) => prose_view_shared(("said", id), words.clone(), theme),
        SharedBlock::Heading(level, words) => div()
            .w_full()
            .when(at > 0, |this| this.mt(px(S2)))
            .text_size(px(heading_size(*level)))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(relative(1.3))
            .child(prose_view_shared(("said-head", id), words.clone(), theme))
            .into_any_element(),
        SharedBlock::Quote(words) => div()
            .w_full()
            .pl(px(S3))
            .border_l_2()
            .border_color(mix(pane(theme), theme.text, 0.3))
            .text_color(dim(theme))
            .child(prose_view_shared(("said-quote", id), words.clone(), theme))
            .into_any_element(),
        SharedBlock::List(bullets) => shared_list_view(bullets, id, theme),
        SharedBlock::Code { lang, code } => match visual::Visual::of_fence(lang) {
            Some(kind) => visual::card(kind, lang, code, id, open_block, theme, mono, view, cx),
            None => code_view(lang, code, id, theme, mono, view, cx),
        },
    }
}

/// What the agent says: Markdown, set in the parts that `blocks` cuts it into. What it said in a turn is copied from the end of the turn
/// (see `footer_row`); a block of code has a way to copy itself, and a block of a diagram, a picture or a table is a card with the
/// drawing of it (see `visual`). `writing` is the agent still saying it: a block that is not closed yet is shown as its source.
fn said_row(text: &str, ix: usize, writing: bool, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let cached = view
        .read_with(cx, |this, _| ensure_said(&this.said_blocks, ix, text))
        .ok();
    let (parts, ends_open): (Arc<[SharedBlock]>, bool) = match cached {
        Some(c) => (c.blocks, c.ends_open),
        None => (
            blocks(text).into_iter().map(SharedBlock::from_block).collect::<Vec<_>>().into(),
            visual::ends_open(text),
        ),
    };
    let open_at = (writing && ends_open).then(|| parts.len().saturating_sub(1));
    let body = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .text_size(px(PROSE))
        .text_color(theme.text)
        .line_height(relative(PROSE_LINE))
        .children((0..parts.len()).map(|at| {
            shared_block_view(&parts[at], ix, at, open_at == Some(at), theme, mono, view, cx)
        }));
    named(body, move || format!("chat-said-{ix}")).into_any_element()
}

/// One block of a long answer of the agent (`parts_len > 1`), as its own row of the virtual list: the first block carries the room and
/// head of the item, each block after it stands 10 points below the one before (matching `said_row`), and the last block carries the
/// action strip under the message.
#[allow(clippy::too_many_arguments)]
fn said_part_row(
    ix: usize,
    part: usize,
    parts_len: usize,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    _window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some((slot, block, open_block, arrival, hit, who)) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat()?;
            let Item::Said(text) = log.items.get(ix)? else { return None };
            let cached = ensure_said(&this.said_blocks, ix, text);
            let block = cached.blocks.get(part)?.clone();
            let writing = log.working.is_some() && ix + 1 == log.items.len();
            let open_block = writing && cached.ends_open && part + 1 == parts_len;
            let slot = this.slots.get(ix).copied().unwrap_or(Slot::ALONE);
            let arrival = (part == 0 && !this.glides(ix)).then(|| this.arrival(ix)).flatten();
            let hit = this
                .find
                .hit(ix)
                .filter(|_| first_matching_part(&cached.blocks, this.find.query()) == part);
            let who = (part == 0 && slot.head).then(|| log.who.clone());
            Some((slot, block, open_block, arrival, hit, who))
        })
        .ok()
        .flatten()
    else {
        return div().into_any_element();
    };
    let one = div()
        .w_full()
        .text_size(px(PROSE))
        .text_color(theme.text)
        .line_height(relative(PROSE_LINE))
        .child(shared_block_view(&block, ix, part, open_block, theme, mono, view, cx));
    let body = if part == 0 {
        named(one, move || format!("chat-said-{ix}")).into_any_element()
    } else {
        one.into_any_element()
    };
    let head = who.map(|who| head_row(&who, theme));
    let group: SharedString = format!("msg-{ix}").into();
    let strip = (part + 1 == parts_len)
        .then(|| message_strip(ix, &Item::Said(String::new()), theme, view, group.clone(), cx))
        .flatten();
    let fresh = part == 0 && slot.fresh;
    let top_gap = if part == 0 {
        if fresh { 0.0 } else { slot.gap }
    } else {
        10.0
    };
    let lit = hit.map(|hit| find_light(hit, top_gap, ix, theme));
    let outer = in_column(
        div()
            .relative()
            .pt(px(top_gap))
            .group(group)
            .flex()
            .flex_col()
            .gap(px(S2))
            .children(head)
            .child(body)
            .children(strip)
            .children(lit),
    );
    with_new_line(fade_in(outer, arrival), fresh, slot.gap, false, theme)
}

/// Paragraphs of Markdown, set by the library, with the way to copy a block of code that it sets itself.
fn prose_view_shared(id: (&'static str, usize), words: SharedString, theme: Theme) -> AnyElement {
    let ix = id.1;
    let build = move |id: gpui_kit::ElementId, words: SharedString| {
        TextView::markdown(id, words)
            .style(prose_style(theme))
            .markdown_block_parser(pictures::parse_block)
            .markdown_block_renderer(pictures::BLOCK, move |node, _, _| pictures::block(node, theme))
            .on_link_click(|url, _, _, cx| {
                if crate::links::allowed(url) || crate::links::local_file(url).is_some() {
                    crate::links::open(url, cx);
                }
            })
            .code_block_actions(move |block, _, _| {
                let code = block.code();
                let mut hasher = DefaultHasher::new();
                code.hash(&mut hasher);
                Clipboard::new(SharedString::from(format!("copy-code-{ix}-{:x}", hasher.finish()))).value(code).tooltip("Copy the code")
            })
    };
    if words.len() <= MOST_PIECE {
        return build(id.into(), words).into_any_element();
    }
    in_pieces(id, words.as_ref(), |id, words| build(id, SharedString::from(words)))
}

/// Words for the library, one text view for each of the pieces that `pieces` cuts them into: the piece after the one above it, with
/// the gap that the library leaves between paragraphs. Words no longer than a piece are the one view that they always were. The
/// views are told apart by the id of the whole and the place of the piece; a selection of words goes on within a piece and stops
/// at its end (the views know nothing of each other), which only a text of more than 16 KiB in one block can meet.
pub(crate) fn in_pieces(id: (&'static str, usize), words: &str, view: impl Fn(gpui_kit::ElementId, String) -> TextView) -> AnyElement {
    let parts = pieces(words);
    if let [only] = parts[..] {
        return view(id.into(), only.to_string()).into_any_element();
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .children(parts.into_iter().enumerate().map(|(at, piece)| {
            let named = if at == 0 { id.into() } else { gpui_kit::ElementId::named_usize(format!("{}-{at}", id.0), id.1) };
            view(named, piece.to_string())
        }))
        .into_any_element()
}

/// A list: each item stands in from the text by its depth, its marker is quiet, and the items are a little apart.
fn shared_list_view(bullets: &[SharedBullet], id: usize, theme: Theme) -> AnyElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(S1))
        .children(bullets.iter().enumerate().map(|(at, bullet)| {
            div()
                .w_full()
                .flex()
                .gap(px(S1))
                .pl(px(S2 + bullet.depth as f32 * S4))
                // The box of a task is read as a word of the item, in the colour of its words, and the other markers are quiet.
                .child(div().min_w(px(S4)).flex_none().text_color(if is_task_box(&bullet.marker) { theme.text } else { theme.text_faint }).child(bullet.marker.clone()))
                .child(div().flex_1().min_w_0().child(prose_view_shared(("said-item", item_id(id, at)), bullet.text.clone(), theme)))
        }))
        .into_any_element()
}

// ---- a block of code ---------------------------------------------------------------------------

/// How many lines of a block of code are shown before the way to more, and how many each step of that way adds. A block of fifty
/// thousand lines is a log that was pasted in: its first lines are what is read and the rest is a click away, so that its row is as
/// cheap to draw as that of a function.
const CODE_FIRST: usize = 200;
const CODE_STEP: usize = 1000;
/// The most blocks of code whose colours are kept between frames, and the most bytes of text that they hold between them.
const LIT_BLOCKS: usize = 48;
const LIT_BYTES: usize = 8 * 1024 * 1024;

/// How many of `total` lines are shown when the person has opened `steps` steps of more.
fn code_shown(total: usize, steps: usize) -> usize {
    total.min(CODE_FIRST + steps * CODE_STEP)
}

/// What the control for more says: how many lines the next step brings.
fn code_more_words(left: usize) -> String {
    let next = left.min(CODE_STEP);
    format!("Show {next} more line{}", if next == 1 { "" } else { "s" })
}

/// A line of a block of code, ready to be drawn: its text (a tab is four spaces), the colours of its words as runs of that text, and
/// what the whole line is tinted by when it is a line of a diff that was added or taken away.
#[derive(Clone)]
struct CodeLine {
    text: SharedString,
    runs: Arc<[(std::ops::Range<usize>, HighlightStyle)]>,
    tint: Option<gpui_kit::Hsla>,
}

/// A line of code made ready from its spans. The runs of plain text are left out, so that a block that is not coloured has none.
fn code_line(text: &str, spans: &[highlight::Span], palette: &highlight::Palette) -> CodeLine {
    let (shown, tabs): (SharedString, Vec<usize>) = if text.is_empty() {
        (SharedString::from(" "), Vec::new())
    } else if text.contains('\t') {
        let mut out = String::with_capacity(text.len() + 8);
        // Where the tabs of the line are, and not a place for every byte of it: a line of a megabyte was eight megabytes of places.
        let mut tabs = Vec::new();
        for (at, ch) in text.char_indices() {
            if ch == '\t' {
                tabs.push(at);
                out.push_str("    ");
            } else {
                out.push(ch);
            }
        }
        (SharedString::from(out), tabs)
    } else {
        (SharedString::from(text.to_string()), Vec::new())
    };
    // Where a place of the text is in the line with its tabs spread (the spans are on those edges): every tab before it is three bytes more.
    let place = |ix: usize| ix + 3 * tabs.partition_point(|&tab| tab < ix);
    let mut runs = Vec::new();
    let mut tint = None;
    for span in spans {
        if matches!(span.kind, highlight::Kind::Added | highlight::Kind::Removed) {
            tint = Some(palette.color(span.kind).opacity(0.12));
        }
        if !palette.is_text(span.kind) {
            runs.push((place(span.range.start)..place(span.range.end), HighlightStyle { color: Some(palette.color(span.kind)), ..Default::default() }));
        }
    }
    CodeLine { text: shown, runs: runs.into(), tint }
}

/// A block of code that was drawn lately, with what was made of its text.
struct Lit {
    key: u64,
    growing: highlight::Growing,
    palette: highlight::Palette,
    /// The lines made so far, from the first: the ones that are shown, and not those behind the way to more.
    lines: Vec<CodeLine>,
}

thread_local! {
    /// The blocks of code that were drawn lately, so that a frame that draws a block again makes nothing, and the next frame of a block that
    /// has a line more (an agent is writing it) makes only that line. The newest is last.
    static LIT: std::cell::RefCell<Vec<Lit>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What `code_view` draws of a block: its lines that are shown, how many there are in all, and the colours.
struct CodePlan {
    palette: highlight::Palette,
    lines: Vec<CodeLine>,
    total: usize,
}

/// The lines to draw of a block of code, with their colours. The text is lexed once (the lines that are finished are kept while the
/// block grows: see `highlight::Growing`), a line is made ready once for the palette that it is drawn in, and only the lines that are
/// shown are made, so that what this costs does not depend on how long the block is. A block is known by its row, its language and
/// the beginning of its text, so that two panes do not take each other's.
fn code_plan(lang: &str, code: &str, id: usize, theme: Theme, steps: usize) -> CodePlan {
    let palette = code_palette(theme);
    let language = highlight::Lang::from_fence(lang);
    let key = {
        let mut hasher = DefaultHasher::new();
        (id, lang).hash(&mut hasher);
        hasher.finish()
    };
    LIT.with(|lit| {
        let mut lit = lit.borrow_mut();
        let mut one = match lit.iter().position(|one| {
            one.key == key && (code.starts_with(one.growing.text()) || one.growing.text().starts_with(code))
        }) {
            Some(at) => lit.remove(at),
            None => Lit { key, growing: language.map_or_else(highlight::Growing::unlit, highlight::Growing::new), palette, lines: Vec::new() },
        };
        one.growing.update(code);
        if one.palette != palette {
            one.palette = palette;
            one.lines.clear();
        } else {
            let kept = one.growing.kept();
            one.lines.truncate(kept);
        }
        let total = one.growing.len();
        let shown = code_shown(total, steps);
        while one.lines.len() < shown {
            let (text, spans) = one.growing.line(one.lines.len()).unwrap_or(("", &[]));
            let line = code_line(text, spans, &palette);
            one.lines.push(line);
        }
        let lines = one.lines[..shown].to_vec();
        lit.push(one);
        // The oldest go when there are too many, or they hold too much between them (the newest stays).
        let mut bytes: usize = lit.iter().map(|one| one.growing.text().len()).sum();
        while lit.len() > 1 && (lit.len() > LIT_BLOCKS || bytes > LIT_BYTES) {
            bytes -= lit.remove(0).growing.text().len();
        }
        CodePlan { palette, lines, total }
    })
}

/// The lines of a plan as elements: a row of a fixed height for each, with the colours of its words, and the tint of a line of a diff.
fn code_lines(plan: &CodePlan) -> Vec<Div> {
    plan.lines
        .iter()
        .map(|line| {
            div()
                .h(px(CODE * 1.55))
                .when_some(line.tint, |this, tint| this.bg(tint))
                .child(StyledText::new(line.text.clone()).with_highlights(line.runs.iter().cloned()))
        })
        .collect()
}

/// What a block of code is under its head: the lines, which do not wrap but scroll along when they are longer than the room, and the
/// strip with the way to more lines (and to fewer again) when there are more than are shown. A card that sets code under a head of its
/// own (a picture or a table in its source: see `visual`) has it too.
struct CodeInside {
    lines: AnyElement,
    foot: Option<AnyElement>,
    ground: gpui_kit::Hsla,
}

/// The lines of a block of code and the way to more of them. The words are in the colours of `highlight`, and a block of more than
/// `CODE_FIRST` lines shows that many, with a control under them for more (and for fewer again).
fn code_inside(lang: &str, code: &str, id: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> CodeInside {
    let dim = dim(theme);
    let row = row_of_part(id);
    // How many steps of more are open: `code-ID-1`, `code-ID-2` ... a step is open only if the one before it is.
    let steps = (1..).take_while(|step| view.read_with(cx, |this, _| this.is_open(&format!("code-{id}-{step}"), false)).unwrap_or(false)).count();
    let plan = code_plan(lang, code, id, theme, steps);
    let shown = plan.lines.len();
    let left = plan.total - shown;
    let more = (left > 0).then(|| {
        let toggle = view.clone();
        let key = format!("code-{id}-{}", steps + 1);
        let control = div()
            .id(("code-more", id))
            .flex_none()
            .px(px(S2))
            .py(px(S1))
            .rounded(px(S1))
            .cursor_pointer()
            .text_color(legible(theme.accent, theme))
            .hover(|style| style.bg(theme.pill_hover))
            .child(SharedString::from(code_more_words(left)))
            .on_click(move |_: &ClickEvent, _, cx| {
                let key = key.clone();
                toggle.update(cx, |this, cx| this.toggle(&key, row, cx)).ok();
            });
        named(control, move || format!("chat-code-more-{id}"))
    });
    let fewer = (steps > 0).then(|| {
        let toggle = view.clone();
        let control = div()
            .id(("code-less", id))
            .flex_none()
            .px(px(S2))
            .py(px(S1))
            .rounded(px(S1))
            .cursor_pointer()
            .text_color(dim)
            .hover(|style| style.bg(theme.pill_hover))
            .child("Show fewer lines")
            .on_click(move |_: &ClickEvent, _, cx| {
                toggle
                    .update(cx, |this, cx| {
                        for step in 1..=steps {
                            this.toggle(&format!("code-{id}-{step}"), row, cx);
                        }
                    })
                    .ok();
            });
        named(control, move || format!("chat-code-less-{id}"))
    });
    if more.is_none() {
        forget_named(&format!("chat-code-more-{id}"));
    }
    if fewer.is_none() {
        forget_named(&format!("chat-code-less-{id}"));
    }
    let text = plan.palette.text;
    let foot = more.is_some() || fewer.is_some();
    let lines = div()
        .id(("code-lines", id))
        .w_full()
        .overflow_x_scroll()
        .child(
            div()
                .min_w_full()
                .flex_none()
                .px(px(S3))
                .py(px(S2))
                .font_family(mono.clone())
                .text_size(px(CODE))
                .text_color(text)
                .whitespace_nowrap()
                .children(code_lines(&plan)),
        )
        .into_any_element();
    let foot = foot.then(|| {
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(S2))
            .px(px(S2))
            .py(px(S1))
            .border_t_1()
            .border_color(theme.card_border)
            .text_size(px(META))
            .children(more)
            .children(fewer)
            .into_any_element()
    });
    CodeInside { lines, foot, ground: plan.palette.ground }
}

/// A block of code: a head with the language on the left and the way to copy on the right, then the lines (see `code_inside`).
fn code_view(lang: &str, code: &str, id: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    let row = row_of_part(id);
    let inside = code_inside(lang, code, id, theme, mono, view, cx);
    let copy = Clipboard::new(SharedString::from(format!("copy-block-{id}")))
        .value(SharedString::from(code.to_string()))
        .tooltip("Copy the code");
    let card = div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(CARD))
        .bg(inside.ground)
        .border_1()
        .border_color(theme.card_border)
        .overflow_hidden()
        .child(
            div()
                .w_full()
                .h(px(28.0))
                .px(px(S3))
                .flex()
                .items_center()
                .border_b_1()
                .border_color(theme.card_border)
                .text_size(px(META))
                .text_color(dim)
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(lang.to_string())))
                .child(named(div().flex_none().child(copy), move || format!("chat-code-copy-{row}"))),
        )
        .child(inside.lines)
        .children(inside.foot);
    // A script finds the block, to look at its colours, by this name.
    named(card, move || format!("chat-code-{id}")).into_any_element()
}

/// The chip of a file in a box that is no wider than it: a picture's chip shows the picture, larger, where the pointer rests on it.
fn with_preview(card: Attachment, path: &str, id: (&'static str, usize), theme: Theme) -> gpui_kit::Stateful<Div> {
    let chip = div().id(id).flex_none().child(card);
    // A picture that was pasted is called by what it is on its chip, and its tooltip says the name that its file has.
    let caption = is_pasted(path, &pasted_dir()).then(|| Path::new(path).file_name().map(|name| name.to_string_lossy().into_owned())).flatten();
    if is_picture(Path::new(path)) { chip.tooltip(picture_tip(PathBuf::from(path), caption, theme)) } else { chip }
}

/// A file, as a card: a picture of it when it is one, else what kind it is. What it weighs in the message that it goes along with is a
/// badge beside its name (see `weight_words`), so that the weight is seen before the message is sent.
fn file_card(path: &str, called: Option<&str>, size: Option<u64>, lines: Option<usize>, id: (&'static str, usize), theme: Theme) -> Attachment {
    // What a mention read for a message that was sent is still a pill of its kind, under the message, and not a file with a made-up name.
    if let Some(kind) = context::kind_of_file(path, &context_dir()) {
        return context_card(&context::Pill { kind, label: kind.title().to_string() }, path, size, lines, id, theme);
    }
    // A pasted picture is called by what it is (`pasted_names`) and not by the name that the window made for its file.
    let name = called
        .map(str::to_string)
        .unwrap_or_else(|| Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned()));
    let extension = Path::new(path).extension().map(|extension| extension.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let image = matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp");
    let media = if image {
        AttachmentMedia::new().src(PathBuf::from(path))
    } else {
        AttachmentMedia::new().child(glyph(assets::FILE, 14.0, theme.text_dim))
    };
    let kind = if extension.is_empty() { "File".to_string() } else { extension.to_ascii_uppercase() };
    // A picture shows itself where it is rested on (see `with_preview`), instead of saying where it is.
    attachment_card(name, if image { String::new() } else { path.to_string() }, media, kind, size, lines, id, theme)
}

/// What an `@` mention read for the message (the changes, the terminal, a folder, a page, a symbol), as a card like a file's: the
/// picture of its kind, its name, and what it weighs. It is the file that was written for it that goes along.
fn context_card(pill: &context::Pill, path: &str, size: Option<u64>, lines: Option<usize>, id: (&'static str, usize), theme: Theme) -> Attachment {
    let media = AttachmentMedia::new().child(glyph(pill.kind.icon(), 14.0, theme.text_dim));
    attachment_card(pill.label.clone(), format!("{} \u{b7} {path}", pill.kind.title()), media, pill.kind.title().to_string(), size, lines, id, theme)
}

/// The card of anything that goes along with a message: its media, its name, and under it what kind it is and what it weighs.
#[allow(clippy::too_many_arguments)]
fn attachment_card(name: String, tip: String, media: AttachmentMedia, kind: String, size: Option<u64>, lines: Option<usize>, id: (&'static str, usize), theme: Theme) -> Attachment {
    // Known to a script by its card's name and `-weight-` and its place.
    let badge = weight_words(size, lines).map(|words| {
        named(
            div()
                .flex_none()
                .px(px(S1 + 1.0))
                .rounded(px(S1))
                .bg(theme.pill_active)
                .text_size(px(10.0))
                .line_height(relative(1.5))
                .text_color(dim(theme))
                .child(SharedString::from(words)),
            move || format!("{}-weight-{}", id.0, id.1),
        )
    });
    let title = div().max_w_full().min_w_0().flex().items_center().gap(px(S1)).child(AttachmentTitle::new(SharedString::from(name))).children(badge);
    Attachment::new()
        .id(id)
        .with_size(Size::XSmall)
        .when(!tip.is_empty(), |card| card.tooltip(SharedString::from(tip)))
        .media(media)
        .content(
            AttachmentContent::new()
                .child(title)
                .description(AttachmentDescription::new(SharedString::from(about_words(&kind, size, lines)))),
        )
}

/// What a file weighs in the message that it goes along with, as the badge beside its name says it: its lines, when they were counted
/// (`140 lines`), else its size (`12 KB`); nothing when neither is known (a file that was sent a while ago is not looked at again).
fn weight_words(size: Option<u64>, lines: Option<usize>) -> Option<String> {
    match (lines, size) {
        (Some(1), _) => Some("1 line".to_string()),
        (Some(lines), _) => Some(format!("{lines} lines")),
        (None, Some(bytes)) => Some(bytes_shown(bytes)),
        (None, None) => None,
    }
}

/// The small print under the name of a file: what kind it is, and its size where the badge says its lines instead.
fn about_words(kind: &str, size: Option<u64>, lines: Option<usize>) -> String {
    match (size, lines) {
        (Some(bytes), Some(_)) => format!("{kind} \u{b7} {}", bytes_shown(bytes)),
        _ => kind.to_string(),
    }
}

/// How big a file is, in the words of the one who looks at it.
fn bytes_shown(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.0} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// What the user said, in a quiet card of its own across the column, less the room that `user_box::INSET` leaves at the left (so that it stands
/// at the right edge), his words left-aligned in it, with what went along above it. A message that waits for its turn has no card: it is
/// the line over the field until the agent takes it (see `parked`). The buttons of the message are in the corner of the card, at the
/// bottom right, and the words leave them room at the end of their last line; what is asked about taking the message back is under the
/// card. Words of more than three and a half lines are cut there and fade into the card's own tone; a press opens the card (`msg-fold-N`),
/// and a second one cuts it again.
#[allow(clippy::too_many_arguments)]
fn user_row(text: &str, files: &[String], ix: usize, item: &Item, theme: Theme, view: &WeakEntity<ChatView>, group: SharedString, cx: &App) -> AnyElement {
    // Open for editing, the box is the one that edits (`edit_row`): in the message's own place and width.
    let editing = view
        .read_with(cx, |this, cx| {
            this.editing.as_ref().filter(|edit| edit.ix == ix).map(|edit| (edit.field.clone(), edit.files.clone(), edit.keyed, this.edit_has_words(cx)))
        })
        .ok()
        .flatten();
    if let Some(editing) = editing {
        return edit_row(ix, item, editing, theme, view, cx);
    }
    let facts = strip_facts(ix, item, view, cx).filter(|facts| !facts.actions.is_empty());
    let can_edit = facts.as_ref().is_some_and(|facts| facts.can_edit);
    let questions = facts.as_ref().and_then(|facts| revert_questions(ix, facts.confirm.clone(), facts.asking.clone(), facts.then, theme, view));
    let corner = facts.as_ref().map(|facts| message_corner(ix, facts, questions.is_some(), theme, view, group, cx));
    // Files alone have no card to hold the corner: it is under their cards, at the right.
    let has_words = !text.trim().is_empty();
    let (in_card, under) = if has_words { (corner, None) } else { (None, corner) };
    let cut = has_words && user_box::user_fold(text);
    let shut = cut && !view.read_with(cx, |this, _| this.is_open(&user_box::key(ix), false)).unwrap_or(false);
    // A tone that is told from the pane in every scheme (`user_box::ground`), and no frame: a hairline just inside the edge of the box, in the
    // colour of the text, tells it over a desktop where the tone alone is lost, and takes no room.
    let ground = user_box::ground(&theme);
    let (fade_from, fade_to) = user_box::fade(&theme);
    let pointed = user_box::pointed(&theme);
    let card = has_words.then(|| {
        let words = if in_card.is_some() { user_box::with_corner_room(text) } else { text.to_string() };
        let spoken = div()
            .w_full()
            .text_size(px(PROSE))
            .line_height(relative(PROSE_LINE))
            .text_color(theme.text)
            .whitespace_normal()
            .when(shut, |this| this.max_h(px(user_box::CUT_HEIGHT)).overflow_hidden())
            .child(selection::HisWords::new(ix, SharedString::from(words), view.read_with(cx, |this, _| this.his_selected(ix)).ok().flatten(), theme.term.selection, view.clone()));
        // The words that run on past the cut are not cut off at its edge but let go of: they fade into the card's own tone.
        let fade = div().absolute().left_0().right_0().bottom(px(S2)).h(px(user_box::FADE)).bg(gpui_kit::linear_gradient(
            180.0,
            gpui_kit::linear_color_stop(fade_from, 0.0),
            gpui_kit::linear_color_stop(fade_to, 1.0),
        ));
        let card = div()
            .id(("msg-user", ix))
            .relative()
            .w_full()
            .px(px(S3))
            .py(px(S2))
            .rounded(px(design::R_CONTROL))
            .bg(ground)
            .shadow(user_box::edge_shadow(&theme))
            .child(spoken)
            .when(shut, |this| this.child(fade))
            .children(in_card.map(|corner| div().absolute().right(px(CORNER_RIGHT)).bottom(px(CORNER_BOTTOM)).child(corner)));
        // A press on a box that can be edited opens the edit (a press that moved, or that selected words, is not one); a cut box that cannot
        // (the agent works) opens and shuts as it did. The press target of a cut box is `msg-fold-N` either way.
        let card = if can_edit {
            let on = view.clone();
            let pressed = card
                .cursor_text()
                .hover(move |style| style.bg(pointed))
                .on_click(move |event: &ClickEvent, window, cx| {
                    let (down, up) = press_and_release(event);
                    let selected = gpui_kit::base::TextSelection::has_selection(window, cx);
                    on.update(cx, |this, cx| {
                        if edit_box::is_a_click(down, up, selected || this.his_selects()) {
                            this.open_edit(ix, window, cx);
                        }
                    })
                    .ok();
                });
            if cut { named(pressed, move || format!("msg-fold-{ix}")) } else { pressed }
        } else if cut {
            let (on, key) = (view.clone(), user_box::key(ix));
            let pressed = card.cursor_pointer().on_click(move |_: &ClickEvent, _, cx| {
                on.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
            });
            named(pressed, move || format!("msg-fold-{ix}"))
        } else {
            card
        };
        div().w_full().pl(px(user_box::INSET)).child(named(card, move || format!("msg-box-{ix}")))
    });
    // What went along is above the words, at the same edge.
    let called = pasted_names(&files.iter().map(String::as_str).collect::<Vec<_>>(), &pasted_dir());
    let cards = files
        .iter()
        .enumerate()
        .map(|(at, path)| with_preview(file_card(path, called[at].as_deref(), None, None, ("user-file", ix * 100 + at), theme), path, ("user-file-chip", ix * 100 + at), theme));
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(S2))
        .when(!files.is_empty(), |this| this.child(div().w_full().pl(px(user_box::INSET)).flex().flex_wrap().justify_end().gap(px(S2)).children(cards)))
        .children(card)
        .children(under)
        .children(questions.map(|questions| div().w_full().child(questions)))
        .into_any_element()
}

/// Where a press of the pointer began and where it was let go, in window points: what tells a click from a drag (`edit_box::is_a_click`).
/// A touch or a key that clicks has gone nowhere.
fn press_and_release(event: &ClickEvent) -> ((f32, f32), (f32, f32)) {
    match event {
        ClickEvent::Mouse(click) => (
            (f32::from(click.down.position.x), f32::from(click.down.position.y)),
            (f32::from(click.up.position.x), f32::from(click.up.position.y)),
        ),
        _ => ((0.0, 0.0), (0.0, 0.0)),
    }
}

/// What the kit's text area pads its words by, across and down (`Size::Medium`): the box that edits his message lets the area out over its own
/// padding by this, so that the words are where they were in the message.
const EDIT_PAD_X: f32 = 10.0;
const EDIT_PAD_Y: f32 = 8.0;

/// His message while it is edited where it stands (`ChatView::open_edit`): in the place and the width of the box that it was, on the box's
/// own tone with no frame of its own, its words a text area that grows to ten rows and scrolls after them, the files that go along as
/// chips above the words (each with the `x` that takes it off), and at the bottom right, inside the box, Cancel (Esc) and Send (Return;
/// Shift and Return begin a new line). Where the files of the turns after it were kept, the question about them is under the box (see
/// `revert_bar`). A script knows the box as `msg-edit-box-N`, the
/// buttons as `msg-edit-send-N` and `msg-edit-cancel-N`, and a chip as `msg-edit-file-N-M`.
fn edit_row(ix: usize, item: &Item, editing: (Entity<TextareaState>, Vec<String>, bool, bool), theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (field, files, keyed, has_words) = editing;
    let facts = strip_facts(ix, item, view, cx);
    let questions = facts.as_ref().and_then(|facts| revert_questions(ix, facts.confirm.clone(), facts.asking.clone(), facts.then, theme, view));
    let called = pasted_names(&files.iter().map(String::as_str).collect::<Vec<_>>(), &pasted_dir());
    let chips = files.iter().enumerate().map(|(at, path)| {
        let on = view.clone();
        let chip = file_card(path, called[at].as_deref(), None, None, ("msg-edit-file", ix * 100 + at), theme).on_remove(move |_: &ClickEvent, _, cx| {
            on.update(cx, |this, cx| this.edit_drop(at, cx)).ok();
        });
        named(with_preview(chip, path, ("msg-edit-file-chip", ix * 100 + at), theme), move || format!("msg-edit-file-{ix}-{at}")).into_any_element()
    });
    // A press on a button of the box does not take the keyboard from the words, nor begin a selection.
    let keep_words = |_: &gpui_kit::MouseDownEvent, window: &mut Window, cx: &mut App| {
        window.prevent_default();
        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
    };
    let cancel = {
        let on = view.clone();
        named(
            div()
                .id(("msg-edit-cancel", ix))
                .flex_none()
                .h(px(PILL))
                .px(px(S2))
                .flex()
                .items_center()
                .rounded(px(design::R_SMALL))
                .text_size(px(META))
                .text_color(dim(theme))
                .cursor_pointer()
                .hover(move |style| style.bg(theme.pill_hover).text_color(theme.text))
                .tooltip(widgets::tip("Cancel", None, Some("Esc".to_string()), theme))
                .on_mouse_down(MouseButton::Left, keep_words)
                .on_click(move |_: &ClickEvent, window, cx| {
                    on.update(cx, |this, cx| this.close_edit(Some(window), cx)).ok();
                })
                .child("Cancel"),
            move || format!("msg-edit-cancel-{ix}"),
        )
    };
    let send = {
        let (on, fills) = (view.clone(), design::primary(&theme));
        named(
            div()
                .id(("msg-edit-send", ix))
                .flex_none()
                .h(px(PILL))
                .px(px(S3))
                .flex()
                .items_center()
                .rounded(px(design::R_SMALL))
                .text_size(px(META))
                .font_weight(FontWeight::MEDIUM)
                .bg(fills.fill)
                .text_color(fills.ink)
                // With nothing in the box there is nothing to say again: the button is muted, as Send is under the field.
                .when(!has_words, |this| this.opacity(0.45))
                .when(has_words, |this| {
                    this.cursor_pointer()
                        .hover(move |style| style.bg(fills.hover))
                        .active(move |style| style.bg(fills.pressed))
                        .tooltip(widgets::tip("Send", Some("Shift and Enter begin a new line"), Some("\u{21a9}".to_string()), theme))
                        .on_mouse_down(MouseButton::Left, keep_words)
                        .on_click(move |_: &ClickEvent, window, cx| {
                            on.update(cx, |this, cx| this.send_edit(window, cx)).ok();
                        })
                })
                .child("Send"),
            move || format!("msg-edit-send-{ix}"),
        )
    };
    let on_escape = view.clone();
    let card = div()
        .id(("msg-edit", ix))
        .relative()
        .w_full()
        .px(px(S3))
        .py(px(S2))
        .flex()
        .flex_col()
        .gap(px(S2))
        .rounded(px(design::R_CONTROL))
        // The box has the tone that his message has, and no frame: the ring is drawn only while the keyboard is in its words.
        .bg(user_box::ground(&theme))
        .shadow(user_box::edge_shadow(&theme))
        .when(keyed, move |this| this.shadow(design::focus_ring(&theme)))
        // Escape closes the box and stops there: it is not the stop of the agent.
        .capture_action(move |_: &Escape, window, cx| {
            on_escape.update(cx, |this, cx| this.close_edit(Some(window), cx)).ok();
            cx.stop_propagation();
        })
        .when(!files.is_empty(), |this| this.child(div().w_full().flex().flex_wrap().gap(px(S2)).children(chips)))
        // The text area keeps a padding of its own around its words (`Size::Medium`: 10 across and 8 down); it is let out over the box's padding
        // by as much, so that the words stand where they stood in the card and do not move when the box opens.
        .child(div().min_w_0().mx(px(-EDIT_PAD_X)).my(px(-EDIT_PAD_Y)).child(Textarea::new(&field).appearance(false).bordered(false).text_size(px(PROSE))))
        .child(div().w_full().flex().items_center().justify_end().gap(px(S1)).child(cancel).child(send));
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(S2))
        .child(div().w_full().pl(px(user_box::INSET)).child(named(card, move || format!("msg-edit-box-{ix}"))))
        .children(questions.map(|questions| div().w_full().child(questions)))
        .into_any_element()
}

/// Cuts the capped words of a thought into what sits above the last line (`before`, empty when the thought is a single line so far),
/// whether a paragraph gap separates `before` from the last line (`para_gap`), the last line itself (`last`), and the byte length of
/// the settled prefix before `last` (`prefix_len`, which stays constant while `last` grows mid-line and advances only when a new line
/// begins after a newline, so a line fades once as a whole and never blinks when a chunk cuts a word and re-wraps it).
fn split_thought_tail(words: &str) -> (&str, bool, &str, usize) {
    let trimmed = words.trim_end_matches('\n');
    match trimmed.rfind('\n') {
        Some(nl) => {
            let raw_before = &trimmed[..=nl];
            let before = raw_before.trim_end_matches('\n');
            let para_gap = !before.is_empty() && raw_before.ends_with("\n\n");
            let last = &trimmed[nl + 1..];
            (before, para_gap, last, raw_before.len())
        }
        None => ("", false, trimmed, 0),
    }
}

/// Whether a thought has words to open to when its header is pressed.
fn thought_has_words(text: &str) -> bool {
    !capped_lines(text).trim().is_empty() || turn::thought_title(text).is_some()
}

/// A line that stands for what an agent thought: open while the thought is the active last item of a turn at work (`Thinking`). When the
/// thought ends the line says how long it took (`Thought 10s`) in the same frame, and the body folds as Cursor's does: to its first line in
/// 100 ms, which is held for 430 ms as a preview, and then away in 40 ms (`motion::Fold`), with nothing faded. A press opens it again, from
/// wherever the body is; the press of the reader on a body that is at rest is the disclosure's own move (`motion::reveal`).
fn thought_row(text: &str, ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    let more = thought_has_words(text);
    let key = format!("thought-{ix}");
    let (open, moving, stage, thinking, took) = view
        .read_with(cx, |this, cx| {
            let active = this
                .terminal
                .read(cx)
                .chat()
                .is_some_and(|log| log.working.is_some() && ix + 1 == log.items.len());
            let took = this.took.get(&ix).map(|took| took.how_long());
            if !more {
                return (false, None, motion::Stage::Gone, active, took);
            }
            // A thought is open while it is thought and shuts of itself when it ends: that is a move like any other.
            let (open, moving) = this.disclosure(&key, active, widgets::Tempo::OPEN);
            (open, moving, this.folding(&key, open), active, took)
        })
        .unwrap_or((false, None, motion::Stage::Gone, false, None));
    let toggle = view.clone();
    let words = thought_words(thinking, took, turn::thought_title(text).as_deref());
    let label: AnyElement = if thinking && widgets::moves() {
        ShimmerText::new(words).id(("thought-shimmer", ix)).duration(widgets::Dur::SHIMMER).spread(widgets::SHIMMER_SPREAD).into_any_element()
    } else {
        SharedString::from(words).into_any_element()
    };
    let show_body = more && (open || moving.is_some() || stage != motion::Stage::Gone);
    if !more {
        forget_named(&format!("chat-thought-chevron-{ix}"));
    }
    if !show_body {
        forget_named(&format!("chat-thought-body-{ix}"));
        forget_named(&format!("chat-thought-line-{ix}"));
    }
    // Hangs out to the left by the room that it has round its words, as the line of a run and a tool do (see `fold_row`). No fill at rest:
    // the tone of the pane taken a step towards the text when it is pointed at.
    let header = div()
        .id(("thought", ix))
        .min_w_0()
        .min_h(px(24.0))
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S2))
        .ml(px(-S2))
        .rounded(px(design::R_SMALL))
        .text_size(px(ROW))
        .text_color(dim)
        .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(glyph(assets::THINK, 14.0, dim)))
        .child(div().min_w_0().truncate().child(label))
        .when(more, |this| {
            this.cursor_pointer()
                .hover_tone(&theme, Tone::Raised)
                .child(named(
                    div().flex_none().child(rich::chevron(open, moving, ("thought-chevron", ix), theme)),
                    move || format!("chat-thought-chevron-{ix}"),
                ))
                .on_click(move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                })
        })
        .when(!more, |this| this.child(div().w(px(12.0)).flex_none()));
    let header = named(header, move || format!("chat-thought-{ix}"));
    // The gap between the line and its body is the top of the body, so that it goes with the body when the body folds.
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(div().flex().child(header))
        .when(show_body, |this| {
            let build_view = move |id: gpui_kit::ElementId, words: String| {
                TextView::markdown(id, words)
                    .style(prose_style(theme))
                    .markdown_block_parser(pictures::parse_block)
                    .markdown_block_renderer(pictures::BLOCK, move |node, _, _| pictures::block(node, theme))
                    .text_color(dim)
                    .on_link_click(|url, _, _, cx| {
                        if crate::links::allowed(url) || crate::links::local_file(url).is_some() {
                            crate::links::open(url, cx);
                        }
                    })
            };
            let capped = capped_lines(text);
            let (before, para_gap, last, prefix_len) = split_thought_tail(&capped);
            let last_line = named(
                div().w_full().child(in_pieces(("thinking-last", ix), last, build_view)),
                move || format!("chat-thought-line-{ix}"),
            );
            let last_el = widgets::eased(
                thinking && widgets::moves(),
                last_line,
                ("thought-chunk", fade_key(ix, prefix_len as u64)),
                widgets::Tempo::CHUNK_IN.time,
                |line: Div, done| line.opacity(motion::chunk_alpha(widgets::Tempo::CHUNK_IN.time.mul_f32(done))),
            );
            let pieces = if before.is_empty() {
                last_el
            } else {
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .when(para_gap, |col| col.gap(px(10.0)))
                    .child(in_pieces(("thinking", ix), before, build_view))
                    .child(last_el)
                    .into_any_element()
            };
            let content = div()
                .pt(px(S1))
                .pl(px(16.0 + S2))
                .text_size(px(CODE))
                .text_color(dim)
                .line_height(relative(PROSE_LINE))
                // A text view that has a style of its own no longer takes the colour of what it sits in, so it is told.
                .child(pieces);
            // A body in a stage of its fold is the fold's; a body at rest that the reader opens or shuts moves as every disclosure does.
            let body = match stage {
                motion::Stage::Open | motion::Stage::Gone if moving.is_some() => {
                    motion::reveal(content, ("thought-body", ix), moving, widgets::Tempo::OPEN)
                }
                stage => motion::folding(content, ix, stage, S1 + CODE * PROSE_LINE),
            };
            this.child(named(div().relative().w_full().child(body), move || format!("chat-thought-body-{ix}")))
        })
        .into_any_element()
}

/// The first line that a tool printed that has something in it: what its row says under its title, while it is shut.
#[cfg(test)]
fn first_line(lines: &[Detail]) -> Option<String> {
    lines.iter().find_map(|line| match line {
        Detail::Output(text) if !text.trim().is_empty() => Some(text.trim().to_string()),
        _ => None,
    })
}

/// The language of the file that a `read` tool printed, from the path in its title ("Read src/main.rs"). It is none for any other kind of
/// tool, and for a title with no path in it of a language that is known: then what it printed is plain, as before.
fn read_lang(tool: &Tool) -> Option<highlight::Lang> {
    if tool.kind != "read" {
        return None;
    }
    let bare = |c: char| matches!(c, '`' | '\'' | '"' | ',' | ':' | ';' | '(' | ')');
    tool.title.split_whitespace().find_map(|word| highlight::Lang::from_path(std::path::Path::new(word.trim_matches(bare))))
}

/// How many bytes at the start of a printed line are the number that the tool put before the file's own line ("  12\t...", "12\u{2192}..."),
/// as `cat -n` prints a file. They are not code: they are left as they are and the colours begin after them.
fn number_width(line: &str) -> usize {
    let digits = line.trim_start_matches(' ');
    let count = digits.bytes().take_while(u8::is_ascii_digit).count();
    match digits[count..].chars().next() {
        Some(sign @ ('\t' | '\u{2192}')) if count > 0 => line.len() - digits.len() + count + sign.len_utf8(),
        _ => 0,
    }
}

/// The lines of a file that a tool printed, in colour: one `highlight::Highlighter` goes through them in order, so that a comment or
/// a string that goes on over a line is still one, with the colours fitted to the ground of the card that shows them.
struct Reading {
    lines: highlight::Highlighter,
    palette: highlight::Palette,
}

impl Reading {
    fn new(lang: highlight::Lang, theme: Theme) -> Reading {
        Reading { lines: highlight::Highlighter::new(lang), palette: highlight::palette_on(&theme, over(theme.chip, pane(theme))) }
    }

    /// A printed line as an element, with the colours of its words (those after the number that the tool put before it, if it did).
    fn line(&mut self, text: &str) -> AnyElement {
        let skip = number_width(text);
        let spans = self.lines.line(&text[skip..]);
        let runs: Vec<_> = spans
            .iter()
            .filter(|span| !self.palette.is_text(span.kind))
            .map(|span| (span.range.start + skip..span.range.end + skip, HighlightStyle { color: Some(self.palette.color(span.kind)), ..Default::default() }))
            .collect();
        StyledText::new(SharedString::from(text.to_string())).with_highlights(runs).into_any_element()
    }
}

/// What the agent did: a line with a picture of what kind of thing it was, its title, what came of it in a line, and how long it took;
/// it opens to show what came of it. While it is at work its picture is the spinner.
fn tool_row(tool: &Tool, ix: usize, root: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    // The kinds of tool that have a look of their own are set in `rich`; the others are set as they always were.
    if let Some(row) = rich::row(tool, (ix, root, 0), theme, mono, view, cx) {
        return row;
    }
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
    // A change is a line until it is pressed, as it is in `rich`: the diff is one press away.
    let (open, moving) = if lines.is_empty() { (false, None) } else { view.read_with(cx, |this, _| this.disclosure(&key, false, widgets::Tempo::OPEN)).unwrap_or((false, None)) };
    let took = view.read_with(cx, |this, _| this.took.get(&ix).copied()).ok().flatten();
    // The picture of its kind, at work as well (what says that it is at work is its verb, see `rich::verb_el`).
    let mark: AnyElement = match tool.state {
        ToolState::Running | ToolState::Done => glyph(kind_icon(&tool.kind), 14.0, dim).into_any_element(),
        ToolState::Failed => glyph(assets::CLOSE, 14.0, theme.danger).into_any_element(),
        ToolState::Stopped => glyph(assets::STOP, 12.0, dim).into_any_element(),
    };
    let time = rich::time_words(tool.state, took.map(|took| took.how_long()));
    let more = !lines.is_empty();
    let lang = read_lang(tool);
    let (verb, said) = chat_tools::words(tool, tool.state);
    let failed = tool.state == ToolState::Failed;
    let toggle = view.clone();
    let mut said_meta: Vec<AnyElement> = counts.map(|counts| counts_chip(counts, theme, mono).into_any_element()).into_iter().collect();
    said_meta.extend(exit.map(|code| exit_chip(code, ix, theme, mono).into_any_element()));
    said_meta.extend(time.map(|time| div().flex_none().text_size(px(META)).text_color(dim).child(SharedString::from(time)).into_any_element()));
    let header = div()
        .id(("tool", ix))
        .w_full()
        .min_h(px(20.0))
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S2))
        .py(px(S1))
        .rounded(px(design::R_SMALL))
        .when(more, |this| {
            this.cursor_pointer().hover_tone(&theme, Tone::Raised).on_click({
                let key = key.clone();
                move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, root, cx)).ok();
                }
            })
        })
        .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(mark))
        .child(rich::verb_el(verb, tool.state, ix, theme))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(ROW))
                .text_color(if failed { red(theme) } else { theme.text })
                .child(SharedString::from(said)),
        )
        .children(said_meta)
        .when(more, |this| this.child(rich::chevron(open, moving, ("tool-chevron", ix), theme)))
        // A row with nothing to open keeps the room of the chevron, so that the times of the rows are in one column.
        .when(!more, |this| this.child(div().w(px(12.0)).flex_none()));
    let header = named(header, move || format!("chat-tool-{ix}"));
    // The header has room round its picture and words for the fill that comes when it is pointed at, and the card hangs out to the left
    // by as much (and is as wide as the room is, not wider on the right), so that the picture is at the edge of the rows and the lines
    // that it opens to are in line with it.
    let mut card = div().relative().flex().flex_col().ml(px(-S2)).child(header);
    // Where it has more to show than is shown (a change of many lines, or an output that was cut), it has a way to all of it, and back.
    let (kept, left) = if tool.whole.is_empty() { chat::count_lines(lines) } else { tool.whole_lines() };
    let cut = if edits { CUT_DIFF } else { MOST_DETAIL };
    let can_open = opens_to_more(lines, &tool.whole, cut);
    let all = can_open && view.read_with(cx, |this, _| this.is_open(&format!("all-{ix}"), false)).unwrap_or(false);
    if open || moving.is_some() {
        let whole: &[Detail] = if tool.whole.is_empty() { lines } else { &tool.whole };
        let content = named(
            div()
                .w_full()
                .px(px(S2))
                .py(px(S1))
                .child(if all { details_lit(whole, usize::MAX, theme, mono, lang) } else { details_lit(lines, cut, theme, mono, lang) }),
            move || format!("chat-tool-body-{ix}"),
        );
        card = card.child(motion::reveal(content, ("tool-body", ix), moving, widgets::Tempo::OPEN));
    } else {
        forget_named(&format!("chat-tool-body-{ix}"));
    }
    let words = if all { "Show less".to_string() } else { all_words(kept, left) };
    card.children(all_control(ix, root, open && can_open, all, words, theme, view)).into_any_element()
}

/// The work of a turn, as one quiet line: how long the agent worked (`Worked for 6m 34s`) when that is the whole of the turn's work,
/// else what it did (`Ran 4 commands, read 2 files`); it opens to show the rows that are in it. `count` rows are in it, the one that
/// the line is of the first of them.
#[allow(clippy::too_many_arguments)]
fn fold_row(ix: usize, count: usize, open: bool, moving: Option<motion::Moving>, worked: Option<u64>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    let tally = view
        .read_with(cx, |this, cx| {
            this.terminal
                .read(cx)
                .chat()
                .map(|log| {
                    let rest = log.items.get(ix..).unwrap_or(&[]);
                    run_tally(&rest[..count.min(rest.len())], ix, |at| this.tree.parent(at).is_some())
                })
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let words = activity::fold_line(worked.map(worked_words), &tally);
    let toggle = view.clone();
    // The line has room round its words for the fill that comes when it is pointed at, and hangs out to the left by as much, so that
    // its words start where the words of the answer and the face over them start.
    // It may be narrower than its words (they are cut short with an ellipsis): a flex item is never narrower than what it holds unless it says so (`min_w_0`).
    let line = div()
        .id(("fold", ix))
        .flex()
        .items_center()
        .min_w_0()
        .gap(px(S1))
        .px(px(S2))
        .ml(px(-S2))
        .py(px(S1))
        .rounded(px(CARD))
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .text_size(px(ROW))
        .text_color(dim)
        .child(div().min_w_0().truncate().child(SharedString::from(words)))
        .child(rich::chevron(open, moving, ("fold-chevron", ix), theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            toggle.update(cx, |this, cx| this.toggle_fold(ix, count, cx)).ok();
        });
    div().w_full().min_w_0().flex().child(named(line, move || format!("chat-fold-{ix}"))).into_any_element()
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

/// The lines of what a step printed or changed, as a code view shows them. A change is a diff block: the file is its head, the lines it
/// added are green and the lines it took away red. It is a card like the others.
fn details_most(lines: &[Detail], most: usize, theme: Theme, mono: &SharedString) -> Div {
    details_lit(lines, most, theme, mono, None)
}

/// `details_most`, where what a tool printed is the text of a file of a known language: its lines are in the colours of that language.
fn details_lit(lines: &[Detail], most: usize, theme: Theme, mono: &SharedString, lang: Option<highlight::Lang>) -> Div {
    let dim = dim(theme);
    let well = well_ground(theme);
    let shown = lines.iter().take(most);
    let mut reading = lang.map(|lang| Reading::new(lang, theme));
    // A well: the sunken tone, no frame. The lines that were added and taken away are the well with a little of green and of red in
    // it (solid, not a tint laid over it).
    div()
        .w_full()
        .flex()
        .flex_col()
        .py(px(S2))
        .rounded(px(CARD))
        .overflow_hidden()
        .bg(well)
        .font_family(mono.clone())
        .text_size(px(CODE))
        .line_height(relative(1.45))
        .children(shown.map(|line| {
            if let Detail::File(path) = line {
                // The head of a change: which file it is of, the room of a line under it and no rule.
                return div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .px(px(S3))
                    .pb(px(S2))
                    .text_color(dim)
                    .child(glyph(assets::FILE, 12.0, dim))
                    .child(div().flex_1().min_w_0().truncate().child(SharedString::from(path.clone())));
            }
            let (mark, text, mut color, fill, sign) = match line {
                Detail::Output(text) => ("\u{2502}", text.clone(), dim, None, dim),
                Detail::File(path) => ("~", path.clone(), theme.text, None, dim),
                Detail::Added(text) => ("+", text.clone(), theme.text, Some(mix(well, theme.ok, 0.16)), theme.ok),
                Detail::Removed(text) => ("\u{2212}", text.clone(), theme.text, Some(mix(well, theme.danger, 0.16)), theme.danger),
                Detail::Same(text) => (" ", text.clone(), dim, None, dim),
                Detail::Skip(count) => ("\u{2026}", format!("{count} unchanged lines"), dim, None, dim),
                Detail::More(count) => ("\u{2026}", format!("{count} more lines"), dim, None, dim),
                Detail::Left(count) => ("\u{2026}", format!("{count} lines left out"), dim, None, dim),
                Detail::Exit(code) => (" ", format!("exit {code}"), legible_on(theme.danger, well, theme), None, theme.danger),
            };
            // What a file's own lines say is read in the colour of the text, and its words in theirs.
            let body: AnyElement = match (line, reading.as_mut()) {
                (Detail::Output(_), Some(reading)) => {
                    color = reading.palette.text;
                    reading.line(&text)
                }
                _ => SharedString::from(text).into_any_element(),
            };
            div()
                .w_full()
                .flex()
                .gap(px(S2))
                .px(px(S3))
                .when_some(fill, |this, fill| this.bg(fill))
                .text_color(color)
                .child(div().w(px(S3)).flex_none().text_color(sign).child(mark))
                .child(div().flex_1().min_w_0().truncate().child(body))
        }))
        .when(lines.len() > most, |this| {
            this.child(div().px(px(S3 + S3 + S2)).text_color(dim).child(SharedString::from(format!("\u{2026} {} more lines", lines.len() - most))))
        })
}

/// Whether the full view of a tool card (`whole` when told, else `shown`) has at least one line that the card at rest
/// (the first `cut` entries of `shown`) does not already show.
pub(super) fn opens_to_more(shown: &[Detail], whole: &[Detail], cut: usize) -> bool {
    let shown = lines_of(shown);
    let full = if whole.is_empty() { shown } else { lines_of(whole) };
    let at_rest = chat::count_lines(&shown[..shown.len().min(cut)]).0;
    let in_full = chat::count_lines(full).0;
    in_full > at_rest
}

/// What the way to the whole of what a tool printed says: how many lines it opens to, of how many that were printed
/// when it cannot hold them all.
fn all_words(kept: usize, left: usize) -> String {
    if left == 0 { format!("Show all {kept} lines") } else { format!("Show {kept} of {} lines", kept + left) }
}

/// The way to the whole of what a tool printed or changed, under the lines that its card shows of it, and the way back. A script
/// finds it by a name that says which way it goes, so that the name of the way that is not offered is not there.
fn all_control(ix: usize, root: usize, shown: bool, all: bool, words: String, theme: Theme, view: &WeakEntity<ChatView>) -> Option<AnyElement> {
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
        .rounded(px(design::R_SMALL))
        .cursor_pointer()
        .text_size(px(META))
        .text_color(legible(theme.accent, theme))
        .hover_tone(&theme, Tone::Raised)
        .child(SharedString::from(words))
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = key.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, root, cx)).ok();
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
    // The last plan is the one at work: it is open while it has steps to take. The plans before it are a line each.
    let latest = view
        .read_with(cx, |this, cx| {
            this.terminal.read(cx).chat().is_some_and(|log| {
                let last_plan = if this.render_summary.told == log.told && this.render_summary.len == log.items.len() {
                    this.render_summary.last_plan
                } else {
                    log.items.iter().rposition(|item| matches!(item, Item::Plan(_)))
                };
                last_plan == Some(ix)
            })
        })
        .unwrap_or(true);
    let more = !steps.is_empty();
    let open = more && view.read_with(cx, |this, _| this.is_open(&key, latest && done < steps.len())).unwrap_or(true);
    let toggle = view.clone();
    let head = div()
        .id(("plan", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S2))
        .child(widgets::ring(percent, 16.0, if !steps.is_empty() && done == steps.len() { theme.ok } else { theme.text_dim }))
        .child(div().text_size(px(ROW)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child("Plan"))
        .child(div().text_size(px(META)).text_color(dim).child(SharedString::from(format!("{done}/{}", steps.len()))))
        .child(div().flex_1())
        .when(more, |this| {
            this.cursor_pointer()
                .hover(|style| style.bg(theme.pill_hover))
                .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 12.0, theme.text_faint))
                .on_click(move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                })
        });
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
                    StepStatus::Doing => (widgets::dot(theme.working(), 7.0).into_any_element(), theme.text),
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
        let tool = |state, details: Vec<Detail>| Item::Tool(Tool { id: "t".into(), title: "Read".into(), kind: "read".into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None });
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
            Item::Tool(Tool { id: "t".into(), title: "Run".into(), kind: "execute".into(), state: ToolState::Done, details: vec![], whole, parent: None, agent: None, args: None })
        };
        assert_ne!(signature(&tool(vec![])), signature(&tool(vec![Detail::Output("x".into())])));
        assert_eq!(all_words(60, 0), "Show all 60 lines");
        assert_eq!(all_words(240, 4760), "Show 240 of 5000 lines");
    }

    #[test]
    fn opens_to_more_is_only_true_when_the_full_view_has_a_line_not_in_the_card_at_rest() {
        let out = |n: usize| (0..n).map(|i| Detail::Output(format!("line {i}"))).collect::<Vec<_>>();
        let add = |n: usize| (0..n).map(|i| Detail::Added(format!("line {i}"))).collect::<Vec<_>>();
        let capped = |head: usize, left: usize, tail: usize| {
            let mut lines = out(head);
            lines.push(Detail::Left(left));
            lines.extend(out(tail));
            lines
        };
        let cases = [
            // 1. Empty.
            ("empty", vec![], vec![], MOST_DETAIL, false),
            // 2. No whole: shorter and longer than the cut.
            ("no whole shorter than cut", out(7), vec![], MOST_DETAIL, false),
            ("no whole at cut", out(MOST_DETAIL), vec![], MOST_DETAIL, false),
            ("no whole longer than cut", out(60), vec![], MOST_DETAIL, true),
            // 3. Whole equal to the card (e.g. 7-line command where whole has the same 7 lines).
            ("whole equal to card", out(7), out(7), MOST_DETAIL, false),
            // 4. Whole longer than the card (capped at 16 lines with 4 left out, whole has 20 lines).
            ("whole longer than card", capped(6, 4, 10), out(20), MOST_DETAIL, true),
            // 5. Whole longer than the cut.
            ("whole longer than cut", capped(6, 44, 10), out(60), MOST_DETAIL, true),
            // 6. Change shorter and longer than CUT_DIFF (12).
            ("change shorter than CUT_DIFF with equal whole", add(8), add(8), CUT_DIFF, false),
            ("change at CUT_DIFF with no whole", add(CUT_DIFF), vec![], CUT_DIFF, false),
            ("change longer than CUT_DIFF with no whole", add(30), vec![], CUT_DIFF, true),
            ("change longer than CUT_DIFF with whole", add(CUT_DIFF), add(30), CUT_DIFF, true),
            // 7. Left markers with no extra lines in whole (cannot reveal the omitted lines).
            ("Left marker with empty whole", capped(6, 50, 10), vec![], MOST_DETAIL, false),
            ("Left marker with identical whole", capped(6, 50, 10), capped(6, 50, 10), MOST_DETAIL, false),
        ];
        for (name, shown, whole, cut, expected) in &cases {
            assert_eq!(opens_to_more(shown, whole, *cut), *expected, "{name}");
        }
    }

    #[test]
    fn a_thought_with_no_words_does_not_open_while_a_thought_with_words_does() {
        assert!(!thought_has_words(""));
        assert!(!thought_has_words("   \n\t\n  "));
        assert!(thought_has_words("Checking the call sites of opens_to_more."));
        assert!(thought_has_words("**Planning**\nChecking the call sites."));
        assert!(thought_has_words("# Heading\n"));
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
        let tool = |details| Item::Tool(Tool { id: "t".into(), title: "Run".into(), kind: "execute".into(), state: ToolState::Done, details, whole: Vec::new(), parent: None, agent: None, args: None });
        assert_ne!(signature(&tool(printed)), signature(&tool(ended)));
    }

    #[test]
    fn the_shut_row_of_a_command_says_the_first_line_that_it_printed_that_has_something_in_it() {
        let said = |text: &str| Detail::Output(text.to_string());
        // What Claude Code ran and what it printed: the line itself (the fence that it came in is taken off in `acp::dialect`).
        assert_eq!(first_line(&[said("EFFORT=xhigh")]), Some("EFFORT=xhigh".to_string()));
        assert_eq!(first_line(&[said(""), said("   "), said("  second  "), said("third")]), Some("second".to_string()));
        // A command that printed nothing and ended badly has no line to say, and nor has one that has not printed yet.
        assert_eq!(first_line(&[Detail::Exit(2)]), None);
        assert_eq!(first_line(&[]), None);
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
    fn files_copied_in_the_finder_paste_as_their_paths_and_not_as_their_names() {
        let copied = ClipboardItem {
            entries: vec![
                ClipboardEntry::ExternalPaths(ExternalPaths(vec![PathBuf::from("/Users/me/notes.txt"), PathBuf::from("/Users/me/My Folder")].into())),
                // The Finder puts the names beside them as words, which are not what the person means.
                ClipboardEntry::from("notes.txt".to_string()),
            ],
        };
        let paths = paths_on(&copied).expect("the paths");
        assert_eq!(path_words(&paths), "/Users/me/notes.txt \"/Users/me/My Folder\"", "a path with a space is in quotes");
        assert_eq!(paths_on(&ClipboardItem::new_string("words".to_string())), None, "words are pasted as words");
        assert_eq!(paths_on(&ClipboardItem { entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths::default())] }), None);
        // A picture copied in the Finder is a file there: its path is what is pasted, as for any other.
        assert_eq!(picture_on(&copied), None);
    }

    #[test]
    fn a_file_that_cannot_go_along_says_why_and_a_picture_is_what_an_agent_that_takes_none_refuses() {
        assert_eq!(refusal_words("a.txt", 10, false, "Pi"), None);
        assert_eq!(refusal_words("a.png", 10, true, "Pi").as_deref(), Some("Pi takes no pictures, so a.png was not attached"));
        assert_eq!(refusal_words("a.png", 10, true, "").as_deref(), Some("The agent takes no pictures, so a.png was not attached"));
        assert_eq!(refusal_words("big.mov", chat::MOST_FILE + 1, false, "Pi").as_deref(), Some("big.mov is larger than 50 MB, so it was not attached"));
        assert_eq!(refusal_words("big.mov", chat::MOST_FILE, false, "Pi"), None, "the most is allowed");
        for name in ["a.PNG", "b.jpg", "c.jpeg", "d.gif", "e.webp"] {
            assert!(is_picture(Path::new(name)), "{name}");
        }
        assert!(!is_picture(Path::new("notes.md")) && !is_picture(Path::new("png")));
    }

    #[test]
    fn every_row_of_the_offers_has_the_picture_of_its_kind() {
        use chat_offer::{Context, Hint};
        let hint = |word| Offer::Hint(Hint { word, about: "" });
        assert_eq!(offer_icon(&Offer::File("a".into())), assets::FILE);
        assert_eq!(offer_icon(&Offer::Folder("a".into())), assets::FOLDER);
        assert_eq!(offer_icon(&Offer::Context(Context::Terminal)), assets::PROMPT);
        assert_eq!(offer_icon(&Offer::Context(Context::Diff)), assets::GIT_BRANCH);
        assert_eq!(offer_icon(&Offer::Url("u".into())), assets::GLOBE);
        assert_eq!(offer_icon(&hint("folder:")), assets::FOLDER);
        assert_eq!(offer_icon(&hint("symbol:")), assets::FILE_CODE);
        assert_eq!(offer_icon(&hint("url:")), assets::GLOBE);
        assert_eq!(offer_icon(&Offer::OmpSettings), assets::SETTINGS);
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
    fn the_parts_of_what_the_agent_said_are_told_apart_however_many_a_message_has() {
        // A message of 1,200 paragraphs, a list of 1,200 items in it, and the rows around: no two share an id, as the views keep
        // their selection by it.
        let mut parts = std::collections::HashSet::new();
        let mut items = std::collections::HashSet::new();
        for row in [0usize, 1, 2, 999, 1000, 4_000] {
            for at in 0..1_200 {
                assert!(parts.insert(part_id(row, at)), "part {at} of row {row} has the id of another");
            }
        }
        for row in [3usize, 4] {
            let list = part_id(row, 5);
            for at in 0..1_200 {
                assert!(items.insert(item_id(list, at)), "item {at} of the list at row {row} has the id of another");
            }
        }
    }

    #[test]
    fn the_row_that_a_part_was_made_in_is_read_back_from_its_id() {
        // A block of code keeps what is open of it under its row: the ids are not `row * 1000 + place` any more, and a row that is read
        // as that is another row (or none).
        for row in [0usize, 1, 2, 999, 1000, 4_000, 123_456] {
            for at in [0usize, 1, 5, 999, 1_000, 1_199, 70_000] {
                assert_eq!(row_of_part(part_id(row, at)), row, "part {at} of row {row}");
            }
        }
    }

    #[test]
    fn a_folder_for_pictures_that_others_can_write_in_is_no_place_to_keep_one() {
        use std::os::unix::fs::PermissionsExt as _;
        // Among the temporary files, where everyone can write, another user can make the folder before the window does: a folder that
        // is not the user's alone is refused, and nothing is written in it.
        let dir = std::env::temp_dir().join(format!("cursio-pasted-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        let picture = Picture { bytes: vec![0x89, b'P', b'N', b'G', 7], extension: "png" };
        let kept = keep_picture(&picture, &dir);
        assert!(kept.is_err(), "kept in a folder that anyone can write in: {kept:?}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing was written there");
        // The same folder, shut to others, is a place for it.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let written = keep_picture(&picture, &dir).unwrap();
        // A symlink in place of the picture is removed and replaced with a real file rather than followed.
        let target = std::env::temp_dir().join(format!("cursio-pasted-target-{}", std::process::id()));
        std::fs::write(&target, b"do not clobber").unwrap();
        std::fs::remove_file(&written).unwrap();
        std::os::unix::fs::symlink(&target, &written).unwrap();
        assert_eq!(keep_picture(&picture, &dir).unwrap(), written);
        assert_eq!(std::fs::read(&target).unwrap(), b"do not clobber");
        assert!(std::fs::symlink_metadata(&written).unwrap().is_file());
        std::fs::remove_file(&target).ok();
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
        let failed = signatures(&log, &slots(&log.items, &[]));
        // Said again, it is the turn that is at work, and what failed has no button: it is not the same row.
        log.apply(chat::Event::User { text: "go".into(), queued: false, files: vec![] });
        log.apply(chat::Event::Started);
        let after = signatures(&log, &slots(&log.items, &[]));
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
        Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None })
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
    fn a_turn_of_the_agent_has_a_head_only_where_one_is_wanted_and_is_set_apart_from_the_turn_before() {
        let items = vec![user("a"), tool("1", "Read", "read", ToolState::Done), Item::Said("x".into()), Item::Said("y".into()), footer(), user("b"), Item::Said("z".into()), footer()];
        let slots_of = |heads: &[usize]| slots(&items, heads);
        let heads_in = |slots: &[Slot]| (0..items.len()).filter(|&at| slots[at].head).collect::<Vec<usize>>();
        assert_eq!(heads_in(&slots_of(&[])), Vec::<usize>::new(), "the agent of a conversation that began here has no head: it is in the field");
        assert_eq!(heads_in(&slots_of(&[0])), vec![1], "a conversation that was taken up again has one on its first turn, and no other");
        assert_eq!(heads_in(&slots_of(&[5])), vec![6], "an agent that became another has one on its first turn after that");
        let slots = slots_of(&[]);
        assert_eq!(slots[0].gap, 0.0, "the first row has nothing above it");
        assert_eq!(slots[1].gap, S4, "the first row of the agent is near what was said to it");
        assert_eq!(slots[2].gap, S3, "what it says after its work is a step of its own");
        assert_eq!(slots[4].gap, S2, "the end of a turn is close to what it ends");
        assert_eq!(slots[5].gap, S5, "the user begins a new turn");
        assert_eq!(slots[1].turn, 1);
        assert_eq!(slots[6].turn, 6, "the rows of a turn have the row that began it in common");
    }

    #[test]
    fn the_work_of_a_turn_is_one_line_that_is_shut_when_the_turn_is_over_and_the_agent_said_something_after_it() {
        let done = |at: usize| tool(&at.to_string(), "Read", "read", ToolState::Done);
        // Thoughts and tools are the work, as many as there are in a row, and what the agent says is not.
        let items = vec![user("a"), Item::Thought("hm".into()), done(1), done(2), Item::Said("x".into()), footer()];
        let slots = slots(&items, &[]);
        assert_eq!(slots[1].shown, Shown::Run(3));
        assert!(slots[2..=3].iter().all(|slot| slot.shown == Shown::Inside(1)));
        assert_eq!(slots[3].gap, S1, "the rows in a run are a tight list");
        assert!(slots[1..=3].iter().all(|slot| slot.shut), "the turn is over and there is an answer");
        assert_eq!(slots[1].worked, Some(1), "the only work of the turn is told by how long the turn took");
        assert_eq!(slots[4].shown, Shown::Plain);
        assert_eq!(slots[4].gap, S3, "what is said after a run is as far from it as from any work");
        assert!(slots[1].gap > 0.0 && slots[1].turn == 1);
        // A single tool is a line as well.
        assert_eq!(super::slots(&[user("a"), done(1), Item::Said("x".into()), footer()], &[])[1].shown, Shown::Run(1));
        // While the turn goes on it is open, and says what it did.
        let going = super::slots(&[user("a"), done(1), done(2), Item::Said("x".into())], &[]);
        assert!(going[1..=2].iter().all(|slot| !slot.shut) && going[1].worked.is_none(), "{going:?}");
        // When the work is all there is of the turn, it is open: there is nothing under it to read instead.
        let bare = super::slots(&[user("a"), done(1), done(2), footer()], &[]);
        assert!(bare[1..=2].iter().all(|slot| !slot.shut), "{bare:?}");
        assert_eq!(bare[1].worked, Some(1));
        // What the agent said while it worked goes into the line once the turn is over, and only the answer, the last it said, stays out.
        let split = super::slots(&[user("a"), done(1), Item::Said("one".into()), done(2), Item::Said("two".into()), footer()], &[]);
        assert_eq!((split[1].shown, split[2].shown, split[3].shown, split[4].shown), (Shown::Run(3), Shown::Inside(1), Shown::Inside(1), Shown::Plain));
        assert!(split[1..=3].iter().all(|slot| slot.shut), "the turn is over and there is an answer");
        assert_eq!(split[1].worked, Some(1), "the work is one line, so it says how long the turn took");
        // While the turn goes on, what is said between the work is read where it is: a line of work for each stretch, none of them says
        // how long the turn was, and none is shut.
        let live = super::slots(&[user("a"), done(1), Item::Said("one".into()), done(2), Item::Said("two".into())], &[]);
        assert_eq!((live[1].shown, live[2].shown, live[3].shown), (Shown::Run(1), Shown::Plain, Shown::Run(1)));
        assert!(live.iter().all(|slot| !slot.shut && slot.worked.is_none()));
        // A note, a plan or a question between the words and the work keeps them apart: the words are read where they are.
        let apart = super::slots(&[user("a"), done(1), Item::Said("one".into()), Item::Note { text: "n".into(), bad: false }, done(2), Item::Said("two".into()), footer()], &[]);
        assert_eq!((apart[1].shown, apart[2].shown, apart[4].shown), (Shown::Run(1), Shown::Plain, Shown::Run(1)));
        // A turn is the user's message to the next one: the work of another turn is not of this.
        let two = super::slots(&[user("a"), done(1), Item::Said("x".into()), footer(), user("b"), done(2)], &[]);
        assert!(two[1].shut && !two[5].shut);
    }

    #[test]
    fn a_tool_that_a_question_stands_for_is_not_in_a_run() {
        let done = |at: usize| tool(&at.to_string(), "Read", "read", ToolState::Done);
        // A tool that a question asks to let has no row: the question is its row, answered or not.
        for answered in [false, true] {
            let items = vec![user("a"), done(1), done(2), tool("w", "Edit a.rs", "edit", ToolState::Done), permission("Edit a.rs", answered), done(3)];
            let slots = slots(&items, &[]);
            assert_eq!(slots[3].shown, Shown::Hidden);
            assert_eq!(slots[1].shown, Shown::Run(2), "the run is what comes before it");
            assert_eq!(slots[5].shown, Shown::Run(1), "and what comes after it is another");
        }
        // A tool that printed something keeps its row beside the question.
        let mut printed = tool("w", "Edit a.rs", "edit", ToolState::Done);
        if let Item::Tool(tool) = &mut printed {
            tool.details.push(Detail::Output("ok".into()));
        }
        assert_eq!(slots(&[printed, permission("Edit a.rs", true)], &[])[0].shown, Shown::Run(1));
        // The question of another tool is not for it.
        let slots = slots(&[tool("w", "Edit a.rs", "edit", ToolState::Done), permission("Edit b.rs", false)], &[]);
        assert_eq!(slots[0].shown, Shown::Run(1));
    }

    #[test]
    fn a_row_that_is_set_otherwise_is_not_the_same_row() {
        let (a, b) = (vec![user("a"), Item::Said("x".into())], vec![Item::Said("x".into())]);
        let signature_of = |items: Vec<Item>, heads: &[usize]| {
            let log = chat::ChatLog { items, ..Default::default() };
            let slots = slots(&log.items, heads);
            *signatures(&log, &slots).last().unwrap()
        };
        assert_ne!(signature_of(a.clone(), &[]), signature_of(b, &[]), "the same words after something said are measured again");
        assert_ne!(signature_of(a.clone(), &[]), signature_of(a, &[0]), "the same words with a head over them are measured again");
    }

    #[test]
    fn how_freely_the_agent_acts_is_told_by_the_words_of_its_mode() {
        for (value, name, risk) in [
            ("bypassPermissions", "Bypass Permissions", Risk::Free),
            ("full-access", "Full Access", Risk::Free),
            ("dangerously-skip-permissions", "", Risk::Free),
            ("acceptEdits", "Accept Edits", Risk::Edits),
            ("workspace-write", "Workspace Write", Risk::Edits),
            ("auto", "Auto", Risk::Edits),
            ("plan", "Plan Mode", Risk::Careful),
            ("default", "Default", Risk::Careful),
            ("read-only", "Read Only", Risk::Careful),
            ("something-new", "Something new", Risk::Careful),
            ("", "", Risk::Careful),
        ] {
            assert_eq!(risk_of(value, name), risk, "{value} / {name}");
        }
        // Words that merely contain the letters of one are not it.
        assert_eq!(risk_of("author", "Author"), Risk::Careful);
    }

    fn model_setting(current: &str, name: &str) -> chat::Setting {
        let choice = |value: &str, name: &str| chat::Choose { value: value.to_string(), name: name.to_string(), note: String::new(), group: String::new() };
        chat::Setting {
            id: "model".to_string(),
            name: "Model".to_string(),
            category: "model".to_string(),
            current: current.to_string(),
            choices: vec![choice("other", "Another one"), choice(current, name)],
            note: String::new(),
        }
    }

    /// Whose mark the chip of the model wears, as `chat_options::footer` says it.
    fn model_mark(who: &str, model: &chat::Setting) -> String {
        chat_options::footer(who, std::slice::from_ref(model)).model.expect("a model").mark
    }

    #[test]
    fn the_chip_of_the_model_wears_the_mark_of_the_model_and_the_agents_where_the_model_has_none() {
        // The model has a mark of its own, whichever agent runs it, whether it is its name or its value that says so.
        assert_eq!(model_mark("Claude Code", &model_setting("deepseek-official", "deepseek-official")), "deepseek-official");
        assert_eq!(model_mark("OpenCode", &model_setting("anthropic/claude-sonnet-4", "Claude Sonnet 4")), "Claude Sonnet 4");
        assert_eq!(model_mark("omp", &model_setting("deepseek-chat", "Chat")), "deepseek-chat");
        assert_eq!(model_mark("Claude Code", &model_setting("m1", "Gemini 2.5 Pro")), "Gemini 2.5 Pro");
        // A model that has none is the agent's: the name that Claude Code gives its own, or one that nothing knows.
        for (value, name) in [("default", "Default (recommended)"), ("opus", "Opus"), ("m1", "Model One"), ("", "")] {
            assert_eq!(model_mark("Claude Code", &model_setting(value, name)), "Claude Code", "{value} / {name}");
        }
        // So the face of the chip is the model's logo for a model that has one, and for the others the agent's.
        assert_eq!(crate::mark::auto_logo(&model_mark("Claude Code", &model_setting("deepseek-official", "deepseek-official"))), Some("cursio/logo-deepseek.svg"));
        assert_eq!(crate::mark::auto_logo(&model_mark("Claude Code", &model_setting("opus", "Opus"))), Some("cursio/logo-claude.svg"));
    }

    #[test]
    fn the_chip_of_the_model_says_how_much_it_thinks_in_the_words_of_the_agent_and_nothing_where_there_is_no_level_to_choose() {
        use crate::chat_options::fixtures;
        let level = |who: &str, said: &serde_json::Value| level_words(&chat_options::footer(who, &fixtures::learned(said)).model.expect("a chip of the model"));
        // The agent's own word for the level, with a capital.
        assert_eq!(level("omp", &fixtures::omp_reasoning()).as_deref(), Some("High"));
        assert_eq!(level("Codex", &fixtures::codex()).as_deref(), Some("Medium"));
        assert_eq!(level("Cursor", &fixtures::cursor_select()).as_deref(), Some("High"));
        assert_eq!(level("Pi", &fixtures::pi()).as_deref(), Some("Medium"));
        // Where what the agent does is its default, there is nothing to say.
        for (who, said) in [("Claude", fixtures::claude_code()), ("OpenCode", fixtures::opencode()), ("dsh", fixtures::dsh())] {
            assert_eq!(level(who, &said), None, "{who}");
        }
        // A level that was chosen is said: Claude's `Low` is one.
        let mut low = fixtures::learned(&fixtures::claude_code());
        low.iter_mut().find(|setting| setting.id == "effort").expect("Claude Code has an effort").current = "low".into();
        assert_eq!(level_words(&chat_options::footer("Claude", &low).model.expect("a chip of the model")).as_deref(), Some("Low"));
        // omp's model that is marked as one that does not reason has an Off and an Auto, and its chip does not say `Thinking off` of it.
        assert_eq!(level("omp", &fixtures::omp_non_reasoning()), None);
        // A switch is on or it is off, and says so.
        assert_eq!(level("Cursor", &fixtures::cursor_boolean()).as_deref(), Some("Thinking on"));
    }

    #[test]
    fn the_field_says_what_can_be_asked_for_in_it_and_nothing_that_cannot() {
        assert_eq!(hint_words(true, true), "Ask anything, @ for files, / for commands");
        assert_eq!(hint_words(false, true), "Ask anything, @ for files");
        assert_eq!(hint_words(true, false), "Ask anything, / for commands");
        assert_eq!(hint_words(false, false), "Ask anything");
        assert_eq!(short("a long name of a model", 10), "a long na\u{2026}");
        assert_eq!(short("short", 10), "short");
    }

    fn edit(id: &str, lines: Vec<Detail>) -> Item {
        Item::Tool(Tool { id: id.into(), title: "Edit".into(), kind: "edit".into(), state: ToolState::Done, details: lines, whole: Vec::new(), parent: None, agent: None, args: None })
    }

    #[test]
    fn what_a_turn_changed_is_the_files_of_its_tools_with_the_lines_of_all_the_changes_to_each() {
        let a = vec![Detail::File("src/a.rs".into()), Detail::Same("x".into()), Detail::Removed("old".into()), Detail::Added("new".into()), Detail::Added("newer".into())];
        let b = vec![Detail::File("b.rs".into()), Detail::Added("1".into()), Detail::More(40)];
        let again = vec![Detail::File("src/a.rs".into()), Detail::Removed("newer".into())];
        let items = vec![
            user("before"),
            edit("0", vec![Detail::File("old.rs".into()), Detail::Added("not of this turn".into())]),
            footer(),
            user("a"),
            edit("1", a),
            tool("2", "Read", "read", ToolState::Done),
            edit("3", b),
            edit("4", again),
            Item::Said("done".into()),
            footer(),
        ];
        let files = turn_edits(&items, 9);
        assert_eq!(files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["src/a.rs", "b.rs"], "in the order they were first changed, once each");
        assert_eq!((files[0].added, files[0].removed), (2, 2), "the lines of both changes of the file");
        assert_eq!((files[1].added, files[1].removed), (1, 0));
        assert!(files[0].lines.contains(&Detail::Removed("newer".into())) && files[1].lines.contains(&Detail::More(40)));
        let (added, removed) = files.iter().fold((0, 0), |(added, removed), file| (added + file.added, removed + file.removed));
        assert_eq!((added, removed), (3, 2), "the card says the sum");
        assert_eq!(turn_edits(&items, 2).len(), 1, "the turn before is its own");
        assert!(turn_edits(&[user("a"), tool("1", "Run", "execute", ToolState::Done), footer()], 2).is_empty(), "a turn that changed nothing has no card");
    }

    #[test]
    fn the_signature_of_the_end_of_a_turn_has_what_the_turn_changed_in_it() {
        let ends = |items: Vec<Item>| {
            let log = chat::ChatLog { items, ..Default::default() };
            let slots = slots(&log.items, &[]);
            *signatures(&log, &slots).last().unwrap()
        };
        let plain = ends(vec![user("a"), footer()]);
        let edited = ends(vec![user("a"), edit("1", vec![Detail::File("a.rs".into()), Detail::Added("x".into())]), footer()]);
        assert_ne!(plain, edited, "the row that ends a turn that changed files has a card, and is measured again");
    }

    /// `slots` as it was made before it was linear: for each run, a look over the rest of the turn for what follows it, and a count
    /// of the runs of its turn. It is the oracle of the test of the one that is.
    fn slots_the_old_way(items: &[Item], heads: &[usize]) -> Vec<Slot> {
        let count = items.len();
        let mut shown = vec![Shown::Plain; count];
        let mut shut = vec![false; count];
        let mut worked = vec![None; count];
        let mut turns = vec![0usize; count];
        let mut began = 0;
        for (at, item) in items.iter().enumerate() {
            turns[at] = began;
            if matches!(item, Item::User { queued: false, .. }) {
                began = at + 1;
            }
        }
        // What the agent said while it worked in a turn that is over, which the fold takes in (`turn::folded_narration`), found with a
        // look over the rest of the turn from each thing it said: the turn ends in a footer, and the first thing after it that is not
        // more of its words is work.
        let narration: Vec<bool> = (0..count)
            .map(|at| {
                if !matches!(items[at], Item::Said(_)) {
                    return false;
                }
                let next = items[at + 1..].iter().position(|item| !matches!(item, Item::Said(_))).map(|place| at + 1 + place);
                let over = items[at + 1..].iter().find_map(|item| match item {
                    Item::Footer { .. } => Some(true),
                    Item::User { queued: false, .. } => Some(false),
                    _ => None,
                });
                over == Some(true) && next.is_some_and(|next| works(items, next))
            })
            .collect();
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut at = 0;
        while at < count {
            if paired(items, at) || waits(items, at) || parked(items, at) {
                shown[at] = Shown::Hidden;
            }
            let mut end = at;
            while works(items, end) || narration.get(end).copied().unwrap_or(false) {
                end += 1;
            }
            if end > at {
                runs.push((at, end));
            }
            at = end.max(at + 1);
        }
        for &(first, end) in &runs {
            let (mut said, mut over) = (false, None);
            for item in &items[end..] {
                match item {
                    Item::Said(_) => said = true,
                    Item::Footer { secs, .. } => {
                        over = Some(*secs);
                        break;
                    }
                    Item::User { queued: false, .. } => break,
                    _ => {}
                }
            }
            let alone = runs.iter().filter(|(other, _)| turns[*other] == turns[first]).count() == 1;
            shown[first] = Shown::Run(end - first);
            shown[first + 1..end].fill(Shown::Inside(first));
            shut[first..end].fill(over.is_some() && said);
            worked[first] = over.filter(|_| alone);
        }
        let mut before: Option<Kind> = None;
        let mut wanted = heads.iter().copied().peekable();
        let mut slots = Vec::with_capacity(count);
        for (at, (item, shown)) in items.iter().zip(shown).enumerate() {
            slots.push(match shown {
                Shown::Hidden => Slot { shown, turn: turns[at], ..Slot::ALONE },
                Shown::Inside(_) => Slot { gap: S1, shown, shut: shut[at], turn: turns[at], ..Slot::ALONE },
                _ => {
                    let kind = kind_of(item);
                    let starts = matches!(kind, Kind::Voice | Kind::Work | Kind::Card) && matches!(before, None | Some(Kind::User | Kind::End));
                    let mut head = false;
                    while starts && wanted.next_if(|from| *from <= at).is_some() {
                        head = true;
                    }
                    let gap = gap_above(before, kind, starts);
                    before = Some(kind);
                    Slot { gap, head, shown, shut: shut[at], worked: worked[at], turn: turns[at], fresh: false, fold: chat::Fold::Plain }
                }
            });
        }
        slots
    }

    /// `signatures` as it was made before the card of a turn was counted without copying its lines: through `turn_edits`.
    fn signatures_the_old_way(log: &chat::ChatLog, slots: &[Slot]) -> Vec<u64> {
        let again = log.retry().map(|retry| retry.row);
        let tree = chat_tools::Tree::of(&log.items);
        let last_plan = log.items.iter().rposition(|item| matches!(item, Item::Plan(_)));
        let active_thought = log
            .working
            .is_some()
            .then(|| log.items.iter().rposition(|item| !matches!(item, Item::User { queued: true, .. })))
            .flatten()
            .filter(|&at| matches!(log.items.get(at), Some(Item::Thought(_))));
        log.items
            .iter()
            .enumerate()
            .map(|(at, item)| {
                let mut hasher = DefaultHasher::new();
                signature(item).hash(&mut hasher);
                slots.get(at).map(|slot| (slot.head, slot.gap.to_bits(), slot.shown, slot.shut, slot.worked, slot.fresh, slot.fold)).hash(&mut hasher);
                if matches!(item, Item::Footer { .. }) {
                    turn_edits(&log.items, at).iter().map(|file| (&file.path, file.added, file.removed)).collect::<Vec<_>>().hash(&mut hasher);
                    // The background tasks that the turn saw through, counted back from its end to the message that began it.
                    let mut finished = 0usize;
                    for earlier in log.items[..at].iter().rev() {
                        match earlier {
                            Item::User { queued: false, .. } => break,
                            Item::Tool(tool) if chat_tools::starts_child(tool) && tool.state == ToolState::Done => finished += 1,
                            _ => {}
                        }
                    }
                    finished.hash(&mut hasher);
                }
                (again == Some(at)).hash(&mut hasher);
                if matches!(item, Item::Plan(_)) {
                    (last_plan == Some(at)).hash(&mut hasher);
                }
                if matches!(item, Item::Thought(_)) {
                    (active_thought == Some(at)).hash(&mut hasher);
                }
                if let Item::Tool(tool) = item {
                    if chat_tools::starts_child(tool) {
                        tree.signature(&log.items, at).hash(&mut hasher);
                    }
                    (tree.state(&log.items, at) as u8).hash(&mut hasher);
                }
                hasher.finish()
            })
            .collect()
    }

    /// A day of an agent's work as one conversation: a turn for each number of `units`, each unit a run of work (an edit and a
    /// thought) and the words that follow it, a note now and then, a message that waits for its turn in the second turn; every turn but
    /// the last has its end.
    fn a_day_of_work(units: &[usize]) -> Vec<Item> {
        let mut items = Vec::new();
        let mut id = 0;
        for (turn, &count) in units.iter().enumerate() {
            items.push(user("a task"));
            for unit in 0..count {
                id += 1;
                let lines = vec![
                    Detail::File(format!("src/file{}.rs", id % 40)),
                    Detail::Same("x".into()),
                    Detail::Removed("old".into()),
                    Detail::Added("new".into()),
                    Detail::Added("newer".into()),
                    Detail::Skip(3),
                    Detail::Added("more".into()),
                    Detail::More(2),
                ];
                items.push(edit(&id.to_string(), lines));
                items.push(Item::Thought("thinking".into()));
                items.push(Item::Said(format!("step {unit}")));
                if unit % 3 == 0 {
                    items.push(Item::Note { text: "a note".into(), bad: false });
                }
                if turn == 1 && unit == count / 2 {
                    items.push(Item::User { text: "and then".into(), queued: true, files: Vec::new() });
                }
            }
            if turn + 1 < units.len() {
                items.push(Item::Footer { how: How::Fine, words: "done".into(), secs: 10 + turn as u64 });
            }
        }
        items
    }

    #[test]
    fn the_slots_and_the_signatures_of_a_long_conversation_are_what_the_slow_way_made_and_take_no_time() {
        // A day of work, 3,000 runs in five turns (one of them is over and has a single run, the last is going on): the same slots
        // as before.
        let day = a_day_of_work(&[2000, 700, 300, 1, 1]);
        assert!(day.len() > 10_000, "{} rows", day.len());
        for heads in [vec![], vec![0], vec![0, 7, 9000]] {
            assert_eq!(slots(&day, &heads), slots_the_old_way(&day, &heads), "heads {heads:?}");
        }
        // What the card of a turn is told by is what `turn_edits` makes of the turn, less its lines.
        let counted_as_copied = |items: &[Item]| {
            let mut ends = 0;
            for (at, item) in items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Footer { .. })) {
                let copied = turn_edits(items, at);
                let copied: Vec<_> = copied.iter().map(|file| (file.path.as_str(), file.added, file.removed)).collect();
                assert_eq!(turn_counts(items, at), copied, "the card of the turn that ends at row {at} ({item:?})");
                ends += 1;
            }
            assert!(ends > 0);
        };
        counted_as_copied(&day);
        let log = chat::ChatLog { items: day, ..Default::default() };
        let all = slots(&log.items, &[0]);
        assert!(all.iter().any(|slot| slot.worked.is_some()) && all.iter().any(|slot| slot.shut), "the log has what the test is of");
        assert_eq!(signatures(&log, &all), signatures_the_old_way(&log, &all), "a row is measured again when it was, and not else");
        // The little ones that have all the kinds of rows: a question that stands for a tool, a message that waits, a plan, a note, a
        // turn that is one run, and one that is going on; the first rows of it, all the way to its end.
        let zoo = vec![
            user("first"),
            Item::Thought("hmm".into()),
            tool("1", "Read", "read", ToolState::Done),
            tool("2", "Edit", "edit", ToolState::Done),
            permission("Edit", false),
            Item::Said("words".into()),
            edit("3", vec![Detail::File("a.rs".into()), Detail::Added("x".into())]),
            edit(
                "7",
                vec![
                    Detail::Added("before any file".into()),
                    Detail::File("b.rs".into()),
                    Detail::Added("y".into()),
                    Detail::Removed("z".into()),
                    Detail::File("a.rs".into()),
                    Detail::Added("w".into()),
                    Detail::Same("s".into()),
                    Detail::File("b.rs".into()),
                    Detail::Removed("v".into()),
                    Detail::More(4),
                ],
            ),
            Item::User { text: "queued".into(), queued: true, files: Vec::new() },
            Item::Plan(Vec::new()),
            Item::Note { text: "n".into(), bad: true },
            footer(),
            user("second"),
            tool("4", "Run", "execute", ToolState::Running),
            Item::Said("again".into()),
            tool("5", "Run", "execute", ToolState::Done),
            footer(),
            user("third"),
            Item::Thought("alone in its turn".into()),
            footer(),
            user("fourth"),
            tool("6", "Run", "execute", ToolState::Running),
        ];
        counted_as_copied(&zoo);
        for end in 0..=zoo.len() {
            for heads in [vec![], vec![0, 11]] {
                assert_eq!(slots(&zoo[..end], &heads), slots_the_old_way(&zoo[..end], &heads), "the first {end} rows, heads {heads:?}");
            }
        }
        // Ten times as much, in one turn, as a long day of an agent's streaming is: what `sync` does at each piece of it is bounded.
        let huge = chat::ChatLog { items: a_day_of_work(&[30_000, 1]), ..Default::default() };
        assert!(huge.items.len() > 100_000);
        let began = Instant::now();
        let slotted = slots(&huge.items, &[0]);
        let told = signatures(&huge, &slotted);
        let took = began.elapsed();
        eprintln!("slots and signatures of {} rows with 30,000 runs: {took:?}", huge.items.len());
        assert_eq!(told.len(), huge.items.len());
        // The slow way took 1.6 s here on an idle Mac, this takes 33 ms, and a Mac with other builds going took 0.6 s for it: the bound is
        // between the two, so that a quadratic comes back as a failure and a busy machine does not.
        assert!(took < widgets::ms(1200), "{took:?} for {} rows", huge.items.len());
    }

    #[test]
    fn how_long_the_agent_worked_and_when_it_said_so_are_told_in_few_words() {
        assert_eq!(worked_words(0), "Worked for 1s");
        assert_eq!(worked_words(45), "Worked for 45s");
        assert_eq!(worked_words(394), "Worked for 6m 34s");
        assert_eq!(worked_words(600), "Worked for 10m");
        assert_eq!(worked_words(3_600), "Worked for 1h");
        assert_eq!(worked_words(3_725), "Worked for 1h 2m");
        let at = UNIX_EPOCH + Duration::from_secs(14 * 3600 + 53 * 60 + 12);
        assert_eq!(clock_words(at, 0), "14:53");
        assert_eq!(clock_words(at, 3600), "15:53");
        assert_eq!(clock_words(at, -15 * 3600), "23:53", "the day before, on the clock");
        assert_eq!(clock_words(UNIX_EPOCH, 0), "00:00");
    }

    #[test]
    fn only_the_rows_that_come_fade_in_and_each_fade_is_told_from_the_others() {
        let start = Instant::now();
        let mut arrived = HashMap::new();
        // The rows that were there are not noted; those that come are, with what they were when they came.
        note_arrivals(&mut arrived, 2, &[10, 11, 12, 13], start);
        assert_eq!(arrived.keys().copied().collect::<std::collections::BTreeSet<_>>(), [2, 3].into());
        assert_eq!(arrived[&3].0, 13);
        // A look that brings nothing, or shows a row written further, notes no new row and keeps what is a moment old.
        note_arrivals(&mut arrived, 4, &[10, 11, 12, 99], start + ARRIVED / 3);
        assert_eq!(arrived.len(), 2);
        assert_eq!(arrived[&3].0, 13, "the row that went on being written is not one that came again");
        // What came longer ago than the fade takes is forgotten, so that a row that is scrolled back to does not fade again.
        note_arrivals(&mut arrived, 5, &[10, 11, 12, 99, 5], start + ARRIVED + widgets::ms(1));
        assert!(arrived.is_empty());
        // Rows are not told from one another by their place alone, nor by what they were alone.
        assert_ne!(fade_key(3, 7), fade_key(4, 7));
        assert_ne!(fade_key(3, 7), fade_key(3, 8));
        assert_eq!(fade_key(3, 7), fade_key(3, 7));
        assert!(ARRIVED > widgets::Tempo::COME.time && ARRIVED > widgets::Tempo::OPEN.time, "the moves are over before the row is looked at as an ordinary one");
    }

    #[test]
    fn tool_rows_and_group_headers_have_no_arrival_fade_while_other_rows_do() {
        let tool = tool("t1", "Read a.rs", "read", ToolState::Done);
        let thought = Item::Thought("Mapping the loader".into());
        let said = Item::Said("Here is the answer.".into());
        let plan = Item::Plan(Vec::new());
        assert!(!fades(&tool, Shown::Plain), "a tool row never fades");
        assert!(!fades(&tool, Shown::Inside(0)), "a tool row inside an open run never fades");
        assert!(!fades(&tool, Shown::Run(3)), "a tool row heading a run never fades");
        assert!(!fades(&thought, Shown::Run(1)), "a group header line (Shown::Run) never fades");
        assert!(!fades(&said, Shown::Run(2)), "any row whose slot is Shown::Run never fades");
        assert!(fades(&thought, Shown::Plain), "a thought row when not Shown::Run keeps its fade");
        assert!(fades(&thought, Shown::Inside(0)), "a thought row inside an open run keeps its fade");
        assert!(fades(&said, Shown::Plain), "an answer row keeps its arrival fade");
        assert!(fades(&plan, Shown::Plain), "a plan row keeps its arrival fade");
        assert!(fades(&user("hi"), Shown::Plain));
        assert!(fades(&footer(), Shown::Plain));
    }

    #[test]
    fn a_streamed_thought_line_keeps_its_chunk_key_as_it_grows_mid_word_and_advances_on_a_new_line() {
        let (before, para_gap, last, prefix_a) = split_thought_tail("Checking the session load");
        assert_eq!((before, para_gap, last, prefix_a), ("", false, "Checking the session load", 0));
        // A chunk that extends the same line mid-word keeps the same prefix length, so the line does not blink.
        let (before, para_gap, last, prefix_b) = split_thought_tail("Checking the session loader and wire types");
        assert_eq!((before, para_gap, last, prefix_b), ("", false, "Checking the session loader and wire types", 0));
        assert_eq!(fade_key(1, prefix_a as u64), fade_key(1, prefix_b as u64));
        // A new paragraph advances the prefix length and notes the paragraph gap.
        let (before, para_gap, last, prefix_c) = split_thought_tail("**Mapping**\n\nSecond line cut mid-wo");
        assert_eq!((before, para_gap, last, prefix_c), ("**Mapping**", true, "Second line cut mid-wo", 13));
        let (_, _, last_grown, prefix_d) = split_thought_tail("**Mapping**\n\nSecond line cut mid-word and wrapped");
        assert_eq!((last_grown, prefix_d), ("Second line cut mid-word and wrapped", 13));
        assert_ne!(fade_key(1, prefix_a as u64), fade_key(1, prefix_c as u64));
    }

    fn waiting(text: &str) -> Item {
        Item::User { text: text.into(), queued: true, files: Vec::new() }
    }

    #[test]
    fn the_line_of_a_message_that_waits_says_its_words_and_how_many_files_go_along_with_them() {
        assert_eq!((queued_summary("fix the build\nthen the docs", 0), queued_files("fix the build", 0)), ("fix the build".to_string(), None));
        assert_eq!((queued_summary("fix the build", 2), queued_files("fix the build", 2)), ("fix the build".to_string(), Some("2 files".to_string())));
        assert_eq!(queued_files("see this", 1).as_deref(), Some("1 file"));
        // Files alone are said once: in the summary, and not again beside it.
        assert_eq!((queued_summary("  ", 3), queued_files("  ", 3)), ("3 attached files".to_string(), None));
    }

    #[test]
    fn a_message_that_waits_for_its_turn_has_no_row_and_what_is_around_it_is_set_as_without_it() {
        let said = vec![user("a"), tool("1", "Read", "read", ToolState::Done), Item::Said("x".into()), footer()];
        let mut at_the_end = said.clone();
        at_the_end.extend([waiting("later"), waiting("and then")]);
        let (with, without) = (slots(&at_the_end, &[]), slots(&said, &[]));
        assert_eq!(&with[..said.len()], &without[..], "what was said is set as it was said");
        for slot in &with[said.len()..] {
            assert_eq!(*slot, Slot { shown: Shown::Hidden, turn: slot.turn, ..Slot::ALONE }, "no row, and no room above it");
        }
        // In the middle of what the agent does it is no row either, and the row after it has what it would have had.
        let in_the_middle = slots(&[user("a"), Item::Said("x".into()), waiting("later"), Item::Said("y".into())], &[]);
        let plain = slots(&[user("a"), Item::Said("x".into()), Item::Said("y".into())], &[]);
        assert_eq!((in_the_middle[0], in_the_middle[1], in_the_middle[3]), (plain[0], plain[1], plain[2]));
        assert_eq!(in_the_middle[2].shown, Shown::Hidden);
        assert_eq!(in_the_middle[2].turn, in_the_middle[1].turn, "a message that waits does not begin a turn");
    }

    #[test]
    fn the_slots_made_from_the_last_turn_on_leave_a_message_that_waits_without_a_row_as_the_slots_of_all_do() {
        let trees = |items: &[Item]| chat_tools::Tree::of(items);
        let first = vec![user("a"), Item::Said("x".into()), footer()];
        let base = slots_with_tree(&first, &[], &trees(&first));
        let mut items = first.clone();
        items.extend([user("b"), Item::Said("y".into()), waiting("later"), waiting("and then")]);
        let from_the_turn = slots_from(&items, &[], &trees(&items), first.len(), &base, None);
        assert_eq!(from_the_turn, slots_with_tree(&items, &[], &trees(&items)));
        assert!(matches!((from_the_turn[5].shown, from_the_turn[6].shown), (Shown::Hidden, Shown::Hidden)));
    }

    #[test]
    fn the_end_that_is_looked_at_is_the_last_row_that_is_drawn() {
        let items = vec![user("a"), Item::Said("x".into()), waiting("later"), waiting("and then")];
        assert_eq!(last_drawn(&slots(&items, &[])), Some(1), "the messages that wait at the end have no row to be the end");
        assert_eq!(last_drawn(&slots(&items[..2], &[])), Some(1));
        assert_eq!(last_drawn(&[]), None);
    }

    #[test]
    fn a_message_that_was_taken_from_the_queue_comes_as_a_row_that_came_and_nothing_else_does() {
        let (at, sigs): (Instant, Vec<u64>) = (Instant::now(), (100..110).collect());
        let queue = vec![user("a"), Item::Said("x".into()), footer(), waiting("later"), waiting("and then")];
        let was = slots(&queue, &[]);
        let mut taken = queue.clone();
        taken[3] = user("later");
        let now = slots(&taken, &[]);
        let mut arrived = HashMap::new();
        note_taken(&mut arrived, &taken, &was, &now, 0, &sigs, at);
        assert_eq!(arrived.keys().copied().collect::<Vec<_>>(), [3], "the message that was taken, and not the one that still waits");
        assert_eq!(arrived[&3].0, 103, "with what it is, as the others that came");
        // The rows that are built begin at `from`: its place is among them.
        let mut built = HashMap::new();
        note_taken(&mut built, &taken, &was, &now, 2, &sigs[2..], at);
        assert_eq!(built.keys().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(built[&1].0, 103);
        // A row that had none for another reason (a question that waited and was answered) is not a message that was taken.
        let (asked, answered) = (vec![user("a"), permission("Edit", false)], vec![user("a"), permission("Edit", true)]);
        let mut none = HashMap::new();
        note_taken(&mut none, &answered, &slots(&asked, &[]), &slots(&answered, &[]), 0, &sigs, at);
        assert!(none.is_empty());
        // A message that goes on waiting comes to nothing.
        note_taken(&mut none, &queue, &was, &was, 0, &sigs, at);
        assert!(none.is_empty());
    }

    #[test]
    fn what_the_agent_said_is_cut_into_the_parts_that_are_set_one_way_each() {
        let text = "Intro line\n\n## A heading\nSome *words* here.\n\n- one\n- two\n  more of two\n    - nested\n3. third\n\n> quoted\n> again\n\n```rust\nfn main() {}\n\n    let x = 1;\n```\nAfter.";
        let parts = blocks(text);
        assert_eq!(parts[0], Block::Prose("Intro line".into()));
        assert_eq!(parts[1], Block::Heading(2, "A heading".into()));
        assert_eq!(parts[2], Block::Prose("Some *words* here.".into()));
        let Block::List(bullets) = &parts[3] else { panic!("{parts:?}") };
        assert_eq!(bullets.len(), 4);
        assert_eq!((bullets[0].depth, bullets[0].marker.as_str(), bullets[0].text.as_str()), (0, "\u{2022}", "one"));
        assert_eq!(bullets[1].text, "two\nmore of two", "a line in a little under an item is more of it");
        assert_eq!((bullets[2].depth, bullets[2].marker.as_str(), bullets[2].text.as_str()), (1, "\u{25e6}", "nested"));
        assert_eq!((bullets[3].depth, bullets[3].marker.as_str()), (0, "3."), "a number stands as it was written");
        assert_eq!(parts[4], Block::Quote("quoted\nagain".into()));
        assert_eq!(parts[5], Block::Code { lang: "rust".into(), code: "fn main() {}\n\n    let x = 1;".into() });
        assert_eq!(parts[6], Block::Prose("After.".into()));
        assert_eq!(parts.len(), 7);
        // Code that is still being said runs to the end, a fence of tildes is a fence, and a heading in code is code.
        assert_eq!(blocks("```\n# not a heading\nstill"), vec![Block::Code { lang: String::new(), code: "# not a heading\nstill".into() }]);
        assert_eq!(blocks("~~~sh\nls\n~~~"), vec![Block::Code { lang: "sh".into(), code: "ls".into() }]);
        // A line that only looks like the start of one of them is a paragraph's.
        assert_eq!(blocks("#hashtag and -dash and 1.5 and ```inline``` code"), vec![Block::Prose("#hashtag and -dash and 1.5 and ```inline``` code".into())]);
        assert!(blocks("").is_empty());
    }

    /// How many container marks (a quote's `>`, an item's `-` `*` `+`, `3.` or `3)`) the library would read in front of the words of
    /// this line, counted by taking them off one by one (which is not how `marks_capped` finds them).
    fn marks_in(line: &str) -> usize {
        let mut rest = line.trim_start_matches([' ', '\t']);
        let mut marks = 0;
        loop {
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            let blank = |after: &str| after.is_empty() || after.starts_with([' ', '\t']);
            rest = if let Some(after) = rest.strip_prefix('>') {
                after
            } else if let Some(after) = rest.strip_prefix(['-', '*', '+']).filter(|after| blank(after)) {
                after
            } else if let Some(after) = rest[digits..].strip_prefix(['.', ')']).filter(|after| (1..=9).contains(&digits) && blank(after)) {
                after
            } else {
                return marks;
            };
            rest = rest.trim_start_matches([' ', '\t']);
            marks += 1;
        }
    }

    /// The most marks that the library is handed in front of the words of a line of any part of `parts`: a quotation's lines and the
    /// first line of an item have lost their first one, which counts.
    fn most_marks_in(parts: &[Block]) -> usize {
        let mut most = 0;
        for part in parts {
            match part {
                Block::Prose(words) | Block::Heading(_, words) => most = most.max(words.lines().map(marks_in).max().unwrap_or(0)),
                Block::Quote(words) => most = most.max(words.lines().map(|line| 1 + marks_in(line)).max().unwrap_or(0)),
                Block::List(bullets) => {
                    for bullet in bullets {
                        let mut lines = bullet.text.lines();
                        most = most.max(lines.next().map_or(0, |line| 1 + marks_in(line))).max(lines.map(marks_in).max().unwrap_or(0));
                    }
                }
                Block::Code { .. } => {}
            }
        }
        most
    }

    #[test]
    fn a_line_that_nests_marks_deeper_than_eight_is_handed_to_the_library_with_the_rest_set_as_plain_text() {
        // The worst inputs of the review (each is one line that a page the model quotes can hold, and ends in a word so that it is
        // not a rule): a list in a list, numbers, a quotation in a quotation, and all of them mixed, in the places a line is set.
        let inputs = [
            "- ".repeat(2000) + "x",
            "- ".repeat(8000) + "x",
            "1. ".repeat(4000) + "x",
            "* ".repeat(2000) + "x",
            "+ ".repeat(2000) + "x",
            "2) ".repeat(4000) + "x",
            ">".repeat(32_000) + "x",
            "> ".repeat(8000) + "x",
            "- > 1. ".repeat(3000) + "x",
            "> - 1) ".repeat(3000) + "x",
            "-\t".repeat(4000) + "x",
            format!("# {}x", "- ".repeat(3000)),
            format!("some words\n{}x\nmore words", "> ".repeat(4000)),
            format!("- an item\n  {}x\n- {}x", "> ".repeat(3000), "- ".repeat(3000)),
            format!("> {}x\n>{}x", "- ".repeat(3000), ">".repeat(3000)),
        ];
        for text in &inputs {
            let (started, head) = (Instant::now(), text.chars().take(24).collect::<String>());
            let parts = blocks(text);
            let took = started.elapsed();
            assert!(most_marks_in(&parts) <= MOST_MARKS, "{} marks stay in {head:?} ...", most_marks_in(&parts));
            assert!(took < widgets::ms(250), "{took:?} for {head:?} ...: the part of the words that Cursio does is linear");
        }
        // What is past the eighth is plain text: the same words, the one mark written with a backslash, and nothing else changed.
        let Block::List(bullets) = &blocks(&("- ".repeat(40) + "x"))[0] else { panic!("a list") };
        assert_eq!(bullets[0].text, "- ".repeat(7) + "\\" + &"- ".repeat(32) + "x", "the item's own mark is the first of eight");
        assert_eq!(blocks(&("> ".repeat(10) + "x")), vec![Block::Quote("> ".repeat(7) + "\\> > x")], "a quotation's own mark is the first of eight");
        assert_eq!(
            blocks(&format!("{}x", "1. ".repeat(10))),
            vec![Block::List(vec![Bullet { depth: 0, marker: "1.".into(), text: "1. ".repeat(7) + "1\\. 1. x" }])],
            "a number is written with the backslash before its dot",
        );
        assert_eq!(blocks(&format!("# {}x", "- ".repeat(10))), vec![Block::Heading(1, "- ".repeat(8) + "\\- - x")]);
        assert_eq!(blocks("a\n1\\. 2) 3) 4) 5) 6) 7) 8) 9) x"), vec![Block::Prose("a\n1\\. 2) 3) 4) 5) 6) 7) 8) 9) x".into())]);
        // Up to eight is left to the library as it was: a quotation of five levels, a list of seven in one line, a line of prose.
        assert_eq!(blocks("> > > > > x"), vec![Block::Quote("> > > > x".into())]);
        assert_eq!(blocks("a - b > c 1. d"), vec![Block::Prose("a - b > c 1. d".into())]);
        assert_eq!(blocks("- - - - - - - x"), vec![Block::List(vec![Bullet { depth: 0, marker: "\u{2022}".into(), text: "- - - - - - x".into() }])]);
    }

    #[test]
    fn a_text_for_the_library_is_cut_in_pieces_of_at_most_16_kib_at_the_end_of_a_line() {
        assert_eq!(pieces(""), vec![""]);
        assert_eq!(pieces("a\nb"), vec!["a\nb"]);
        let whole = "x".repeat(MOST_PIECE);
        assert_eq!(pieces(&whole), vec![whole.as_str()], "as long as a piece is one");
        // Lines of 100 bytes: every piece ends where a line does, and nothing is lost.
        let lines = ("l".repeat(99) + "\n").repeat(1000);
        let parts = pieces(&lines);
        assert!(parts.len() >= 7 && parts.iter().all(|piece| piece.len() <= MOST_PIECE && piece.ends_with('\n')), "{:?}", parts.iter().map(|p| p.len()).collect::<Vec<_>>());
        assert_eq!(parts.concat(), lines);
        // Paragraphs: the cut falls between two of them, when there is a place for it in the second half of a piece.
        let paragraphs = ("p".repeat(1500) + "\nq\n\n").repeat(30);
        let parts = pieces(&paragraphs);
        assert!(parts.len() >= 3 && parts.iter().all(|piece| piece.len() <= MOST_PIECE && piece.ends_with("\n\n")));
        assert_eq!(parts.concat(), paragraphs);
        // One line longer than a piece goes at a space, and a word longer than one, or a text of two-byte letters, at a letter.
        let line = "word ".repeat(10_000);
        let parts = pieces(&line);
        assert!(parts.len() >= 3 && parts.iter().all(|piece| piece.len() <= MOST_PIECE && piece.ends_with(' ')));
        assert_eq!(parts.concat(), line);
        let blob = "\u{e9}".repeat(40_000);
        let parts = pieces(&blob);
        assert!(parts.len() >= 5 && parts.iter().all(|piece| piece.len() <= MOST_PIECE));
        assert_eq!(parts.concat(), blob);
        // It takes no time at the size that a conversation's message can have (the engine keeps a megabyte of them).
        let big = "a line of words\n".repeat(70_000);
        let started = Instant::now();
        let parts = pieces(&big);
        assert!(started.elapsed() < widgets::ms(250), "{:?}", started.elapsed());
        assert_eq!(parts.concat().len(), big.len());
        assert!(parts.len() >= 68);
    }

    #[test]
    fn what_the_agent_thought_is_capped_as_what_it_said_is() {
        let thought = format!("Planning\n\n{}x\n- fine", "> ".repeat(500));
        let capped = capped_lines(&thought);
        assert!(capped.lines().all(|line| marks_in(line) <= MOST_MARKS), "{capped:.80}");
        assert!(capped.starts_with(&format!("Planning\n\n{}\\> ", "> ".repeat(8))), "{capped:.80}");
        assert!(capped.ends_with("x\n- fine"));
        assert_eq!(capped_lines("one\ntwo"), "one\ntwo");
    }

    #[test]
    fn a_long_prose_is_one_part_and_is_cut_into_pieces_when_its_words_are_handed_over() {
        let text = ("a sentence of some length. ".repeat(40) + "\n\n").repeat(40);
        let parts = blocks(&text);
        assert_eq!(parts.len(), 1, "the parts are by what they are; the pieces are cut when the words are handed over");
        let Block::Prose(words) = &parts[0] else { panic!("prose") };
        assert!(words.len() > MOST_PIECE && pieces(words).len() >= 2);
    }

    /// A call of the edit tool that changed `path` by these many lines.
    fn edit_of(id: &str, path: &str, added: usize, removed: usize) -> Item {
        let Item::Tool(mut edit) = tool(id, &format!("Edit {path}"), "edit", ToolState::Done) else { unreachable!() };
        edit.details.push(Detail::File(path.into()));
        edit.details.extend((0..added).map(|n| Detail::Added(format!("new {n}"))));
        edit.details.extend((0..removed).map(|n| Detail::Removed(format!("old {n}"))));
        Item::Tool(edit)
    }

    #[test]
    fn a_run_is_said_in_the_words_that_the_rail_says_of_the_same_turn() {
        // One turn of one run, the way a tool-heavy agent has it: the chat's line over the run and the card that the rail, the Board and
        // a tab's hover give the finished agent come to the same words, because one function says them.
        let items = vec![
            user("fix the lexer"),
            Item::Thought("where is it".into()),
            tool("1", "Read src/lexer.rs", "read", ToolState::Done),
            tool("2", "Read src/token.rs", "read", ToolState::Done),
            tool("3", "grep TODO", "search", ToolState::Done),
            edit_of("4", "src/lexer.rs", 15, 2),
            edit_of("5", "src/token.rs", 3, 1),
            tool("6", "cargo test", "execute", ToolState::Done),
            Item::Said("Fixed.".into()),
            footer(),
        ];
        let tally = run_tally(&items[1..8], 1, |_| false);
        let fold = activity::fold_line(Some(worked_words(45)), &tally);
        assert_eq!(fold, "Worked for 45s \u{b7} explored 2 files, 1 search, ran 1 command \u{b7} +18 -3 in 2 files");
        let doing = activity::of_items(&items, false);
        let done = activity::View { state: Some(crate::wire::AgentState::Done), doing: Some(&doing), message: Some("Fixed."), quiet: Duration::ZERO };
        assert_eq!(done.card().head, "Done \u{b7} explored 2 files, 1 search, ran 1 command \u{b7} +18 -3 in 2 files");
        assert_eq!(done.line(), "Done \u{b7} +18 -3 in 2 files");
        // Said without the time and the state they are the same sentence.
        assert_eq!(activity::fold_line(None, &tally), "Explored 2 files, 1 search, ran 1 command \u{b7} +18 -3 in 2 files");
        assert_eq!(doing.tally.words(), activity::fold_line(None, &tally));
        // What a child agent did is not counted in the run of its parent.
        let child = |at: usize| at == 2;
        assert_eq!(run_tally(&items[1..5], 1, child).words(), "Explored 1 file, 1 search");
        // A run that only thought says nothing but its time.
        assert_eq!(activity::fold_line(Some(worked_words(12)), &run_tally(&items[1..2], 1, |_| false)), "Worked for 12s");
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
        assert_eq!(took_words(widgets::ms(300)), "<1 s");
        assert_eq!(took_words(widgets::ms(2340)), "2.3 s");
        assert_eq!(took_words(Duration::from_secs(12)), "12s");
        assert_eq!(took_words(Duration::from_secs(75)), "1m 15s");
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
            // What stands behind the field, and the pane.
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
        // A tag that is the accent a little, over a card that is the accent a little, over the pane: as the cards of a question once were.
        let tag = over(light.accent.opacity(0.16), over(light.chip, over(light.accent.opacity(CARD_TINT), pane(light))));
        assert!(contrast(light.accent, tag) < READABLE, "the accent on a tinted tag is what the light theme gets wrong");
        let moved = legible_on(light.accent, tag, light);
        assert_ne!(moved, light.accent);
        assert!(contrast(moved, tag) >= READABLE);
    }

    #[test]
    fn the_head_of_a_table_is_in_the_quiet_words_of_the_look_and_is_read_on_the_pane_in_all_sixteen_looks() {
        let schemes = crate::theme::schemes::all();
        assert_eq!(schemes.len(), 16);
        for scheme in schemes {
            let theme = Theme::from_scheme(scheme);
            let ink = prose_style(theme).table_head.text.color.unwrap_or_else(|| panic!("{}: the head of a table has an ink of the look's own", scheme.name));
            assert_eq!(ink, dim(theme), "{}: it is the quiet words of the look", scheme.name);
            let ratio = contrast(ink, pane(theme));
            assert!(ratio >= READABLE, "{}: the head of a table is {ratio:.2} : 1 on the pane, under {READABLE}", scheme.name);
        }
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

    // ---- the colours of a block of code ----

    #[test]
    fn what_a_read_tool_printed_is_read_in_the_language_of_the_file_in_its_title() {
        let tool = |title: &str, kind: &str| Tool { id: "t".into(), title: title.into(), kind: kind.into(), state: ToolState::Done, details: vec![], whole: vec![], parent: None, agent: None, args: None };
        assert_eq!(read_lang(&tool("Read src/main.rs", "read")), Some(highlight::Lang::Rust));
        assert_eq!(read_lang(&tool("Read `Cargo.toml`", "read")), Some(highlight::Lang::Toml));
        assert_eq!(read_lang(&tool("Reading \"web/app.tsx\":", "read")), Some(highlight::Lang::TypeScript));
        assert_eq!(read_lang(&tool("Read File", "read")), None);
        assert_eq!(read_lang(&tool("Read notes.unheard", "read")), None);
        assert_eq!(read_lang(&tool("Run cat src/main.rs", "execute")), None, "only a reading is a file's text");
    }

    #[test]
    fn the_number_a_tool_put_before_a_line_of_a_file_is_not_read_as_code() {
        assert_eq!(number_width("fn main() {}"), 0);
        assert_eq!(number_width("     1\tfn main() {}"), 7);
        assert_eq!(number_width("12\u{2192}let x = 1;"), 2 + '\u{2192}'.len_utf8());
        assert_eq!(number_width("  \tindented"), 0);
        assert_eq!(number_width("2026 was a year"), 0, "digits that no tab or arrow follows are the text's own");
        let theme = Theme::new(Appearance::Dark);
        let mut reading = Reading::new(highlight::Lang::Rust, theme);
        let _ = reading.line("     1\tlet x = \"a\";");
        let _ = reading.line("");
    }

    #[test]
    fn a_block_is_filled_with_the_ground_that_its_colours_are_fitted_to() {
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let ground = block_ground(theme);
            let palette = code_palette(theme);
            assert_eq!(palette.ground, ground, "{}", scheme.id);
            for (what, ink) in [("text", palette.text), ("keyword", palette.keyword), ("string", palette.string), ("number", palette.number)] {
                assert!(contrast(ink, ground) >= READABLE, "{}: {what} in a block is {:.2}", scheme.id, contrast(ink, ground));
            }
        }
    }

    #[test]
    fn a_long_block_shows_its_first_lines_and_a_step_of_more_at_a_time() {
        assert_eq!(code_shown(0, 0), 0);
        assert_eq!(code_shown(120, 0), 120);
        assert_eq!(code_shown(250, 0), CODE_FIRST);
        assert_eq!(code_shown(250, 1), 250);
        assert_eq!(code_shown(50_000, 0), CODE_FIRST);
        assert_eq!(code_shown(50_000, 3), CODE_FIRST + 3 * CODE_STEP);
        assert_eq!(code_more_words(1), "Show 1 more line");
        assert_eq!(code_more_words(30), "Show 30 more lines");
        assert_eq!(code_more_words(49_800), format!("Show {CODE_STEP} more lines"));
    }

    #[test]
    fn a_line_of_code_is_made_ready_with_the_colours_of_its_words_and_its_tabs_spread() {
        let theme = Theme::new(Appearance::Dark);
        let palette = code_palette(theme);
        let make = |lang, text: &str| code_line(text, &highlight::spans(lang, text), &palette);
        let words = |line: &CodeLine| -> Vec<String> { line.runs.iter().map(|(range, _)| line.text[range.clone()].to_string()).collect() };
        let line = make(highlight::Lang::Rust, "\tlet x = \"a\";");
        assert_eq!(&*line.text, "    let x = \"a\";");
        assert_eq!(words(&line), ["let", "\"a\""]);
        assert_eq!(line.runs[0].1.color, Some(palette.keyword));
        assert_eq!(line.runs[1].1.color, Some(palette.string));
        assert!(line.tint.is_none());
        // Characters of more than a byte, and a tab before them, keep the words in their places.
        let line = make(highlight::Lang::Rust, "\t// \u{65e5}\u{672c} \"\u{e9}\"");
        assert_eq!(words(&line), ["// \u{65e5}\u{672c} \"\u{e9}\""]);
        // An empty line is a space, so that it has something to draw, and has no colours.
        let line = make(highlight::Lang::Rust, "");
        assert_eq!(&*line.text, " ");
        assert!(line.runs.is_empty());
        // A line of a diff that was added or taken away is tinted, and one that was not is not.
        let added = make(highlight::Lang::Diff, "+new");
        assert!(added.tint.is_some() && added.runs.len() == 1 && added.runs[0].1.color == Some(palette.added));
        let removed = make(highlight::Lang::Diff, "-old");
        assert!(removed.tint.is_some() && removed.runs[0].1.color == Some(palette.removed));
        let context = make(highlight::Lang::Diff, " same");
        assert!(context.tint.is_none() && context.runs.is_empty());
    }

    #[test]
    fn the_words_of_a_line_with_many_tabs_are_where_they_were_once_the_tabs_are_spread() {
        let theme = Theme::new(Appearance::Dark);
        let palette = code_palette(theme);
        let text = "\tlet\tx = \"\u{e9}\\t\";\t\t// \u{65e5}\u{672c}\t";
        let spans = highlight::spans(highlight::Lang::Rust, text);
        let line = code_line(text, &spans, &palette);
        assert_eq!(&*line.text, text.replace('\t', "    "));
        let coloured: Vec<_> = spans.iter().filter(|span| !palette.is_text(span.kind)).collect();
        assert!(coloured.len() >= 3, "{coloured:?}");
        assert_eq!(line.runs.len(), coloured.len());
        for (run, span) in line.runs.iter().zip(coloured) {
            assert_eq!(&line.text[run.0.clone()], text[span.range.clone()].replace('\t', "    "), "{span:?}");
        }
    }

    #[test]
    fn a_block_that_names_no_language_is_not_coloured_and_is_cut_into_lines_like_the_rest() {
        let plan = code_plan("mermaid", "graph TD\n  A --> B\n", 10_001, Theme::new(Appearance::Dark), 0);
        assert_eq!(plan.total, 2);
        assert!(plan.lines.iter().all(|line| line.runs.is_empty()));
        assert_eq!(&*plan.lines[1].text, "  A --> B");
        // Said again with more in it, it is still plain.
        let plan = code_plan("mermaid", "graph TD\n  A --> B\n  B --> C\n", 10_001, Theme::new(Appearance::Dark), 0);
        assert_eq!(plan.total, 3);
        assert!(plan.lines.iter().all(|line| line.runs.is_empty()));
    }

    #[test]
    fn a_block_in_a_language_is_coloured_and_follows_the_theme_both_ways() {
        let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
        let code = "fn main() { let n = 1; }\n";
        let colour = |plan: &CodePlan| plan.lines[0].runs[0].1.color;
        let in_dark = code_plan("rust", code, 20_001, dark, 0);
        assert_eq!(in_dark.total, 1);
        assert_eq!(colour(&in_dark), Some(code_palette(dark).keyword));
        let in_light = code_plan("rust", code, 20_001, light, 0);
        assert_eq!(colour(&in_light), Some(code_palette(light).keyword));
        assert_ne!(colour(&in_dark), colour(&in_light));
        assert_eq!(colour(&code_plan("rust", code, 20_001, dark, 0)), colour(&in_dark));
    }

    #[test]
    fn a_block_that_arrives_in_pieces_is_coloured_as_it_would_have_been_whole_and_costs_little() {
        let theme = Theme::new(Appearance::Dark);
        let line = "    let value = compute(\"text\", 0x1F, &items[i]); // note\n";
        let text = line.repeat(2000);
        let (mut so_far, mut at, mut sizes) = (String::new(), 0, [37usize, 113, 5, 211].iter().cycle());
        let (started, mut pieces) = (Instant::now(), 0);
        let mut plan = None;
        while at < text.len() {
            let end = (at + sizes.next().unwrap()).min(text.len());
            so_far.push_str(&text[at..end]);
            at = end;
            pieces += 1;
            // Every line is shown here (two steps of more are open), so each is made as it arrives.
            plan = Some(code_plan("rust", &so_far, 30_001, theme, 2));
        }
        let took = started.elapsed();
        let plan = plan.unwrap();
        let whole = code_plan("rust", &text, 30_002, theme, 2);
        assert_eq!((plan.total, plan.lines.len()), (2000, 2000));
        for (ix, (said, fresh)) in plan.lines.iter().zip(&whole.lines).enumerate() {
            let runs = |line: &CodeLine| line.runs.iter().map(|(range, style)| (range.clone(), style.color)).collect::<Vec<_>>();
            assert_eq!((&said.text, runs(said)), (&fresh.text, runs(fresh)), "line {ix}");
        }
        eprintln!("2,000 lines in {pieces} pieces, every line made as it came: {took:?}");
        assert!(took < Duration::from_secs(3), "{took:?}");
    }

    #[test]
    fn a_block_of_fifty_thousand_lines_costs_no_more_to_draw_than_its_first_screens() {
        let theme = Theme::new(Appearance::Dark);
        let text = "2026-10-13 04:44:30 INFO request served in 12 ms path=/api/items?id=7\n".repeat(50_000);
        fn least<T>(mut work: impl FnMut() -> T) -> (T, Duration) {
            let mut best: Option<(T, Duration)> = None;
            for _ in 0..5 {
                let started = Instant::now();
                let out = work();
                let took = started.elapsed();
                if best.as_ref().is_none_or(|(_, prev)| took < *prev) {
                    best = Some((out, took));
                }
            }
            best.unwrap()
        }
        let started = Instant::now();
        let plan = code_plan("rust", &text, 40_001, theme, 0);
        let first = started.elapsed();
        assert_eq!((plan.total, plan.lines.len()), (50_000, CODE_FIRST));
        let (again, second) = least(|| code_plan("rust", &text, 40_001, theme, 0));
        let (elements, built) = least(|| code_lines(&again));
        assert_eq!(elements.len(), CODE_FIRST);
        // One step of more is a thousand lines more, and the rest are still behind the way to more.
        let (more, step) = least(|| code_plan("rust", &text, 40_001, theme, 1));
        assert_eq!(more.lines.len(), CODE_FIRST + CODE_STEP);
        eprintln!("50,000 lines: first plan {first:?}, the same again {second:?}, {} elements built in {built:?}, one step of more {step:?}", elements.len());
        assert!(first < Duration::from_secs(2) && second < widgets::ms(250) && built < widgets::ms(250) && step < widgets::ms(500));
    }

    #[test]
    fn the_blocks_that_are_kept_are_bounded_and_the_newest_stays() {
        let theme = Theme::new(Appearance::Dark);
        for id in 0..LIT_BLOCKS * 2 {
            code_plan("rust", &format!("let n = {id};\n"), 50_000 + id, theme, 0);
        }
        assert!(LIT.with(|lit| lit.borrow().len()) <= LIT_BLOCKS);
        // The last one is still there, and said again it is the same block.
        let plan = code_plan("rust", &format!("let n = {};\n", LIT_BLOCKS * 2 - 1), 50_000 + LIT_BLOCKS * 2 - 1, theme, 0);
        assert_eq!(plan.total, 1);
        // Two blocks that are one row of two panes, with the same beginning, do not take each other's lines.
        let one = code_plan("rust", "let a = 1;\nlet b = 2;\n", 60_001, theme, 0);
        let other = code_plan("rust", "let a = 1;\nlet c = 3;\nlet d = 4;\n", 60_001, theme, 0);
        let one_again = code_plan("rust", "let a = 1;\nlet b = 2;\n", 60_001, theme, 0);
        assert_eq!((one.total, other.total, one_again.total), (2, 3, 2));
        assert_eq!(&*one_again.lines[1].text, "let b = 2;");
        assert_eq!(&*other.lines[1].text, "let c = 3;");
    }

    // ---- a long conversation: only its last rows are built ----

    /// A conversation of `turns` turns of four items each: what the user said, a tool, an answer of about `size` bytes, the end.
    fn long_log(turns: usize, size: usize) -> chat::ChatLog {
        let mut items = Vec::new();
        for turn in 0..turns {
            items.push(user(&format!("question {turn}")));
            items.push(tool(&format!("t{turn}"), "Read src/main.rs", "read", ToolState::Done));
            items.push(Item::Said(format!("answer {turn}: {}", "words, `code` and more words. ".repeat(size / 30 + 1))));
            items.push(footer());
        }
        chat::ChatLog { items, ..Default::default() }
    }

    #[test]
    fn the_signatures_of_the_built_rows_are_the_end_of_those_of_all_the_items() {
        let log = long_log(30, 200);
        let slots = slots(&log.items, &[]);
        let all = signatures(&log, &slots);
        for from in [0, 1, 7, 60, 119, 120, 500] {
            assert_eq!(signatures_from(&log, &slots, from), all.get(from..).unwrap_or_default(), "from {from}");
        }
    }

    #[test]
    fn a_look_at_a_conversation_of_five_thousand_items_costs_what_its_built_part_costs() {
        let log = long_log(1_250, 1_200);
        assert_eq!(log.items.len(), 5_000);
        // The least of nine, so that a machine that is busy does not say that the work is more than it is.
        fn least(mut work: impl FnMut()) -> Duration {
            (0..9).map(|_| {
                let started = Instant::now();
                work();
                started.elapsed()
            })
            .min()
            .unwrap()
        }
        let slots_all = slots(&log.items, &[]);
        let from = chat_msgs::first_from(&log.items);
        let slots_took = least(|| drop(slots(&log.items, &[])));
        let (mut whole, mut built) = (Duration::MAX, Duration::MAX);
        for _ in 0..3 {
            whole = whole.min(least(|| drop(signatures_from(&log, &slots_all, 0))));
            built = built.min(least(|| drop(signatures_from(&log, &slots_all, from))));
            if built * 4 < whole {
                break;
            }
        }
        let times = least(|| note_times(&mut HashMap::new(), &log.items));
        let text: usize = log.items.iter().map(|item| if let Item::Said(text) = item { text.len() } else { 0 }).sum();
        eprintln!(
            "5,000 items ({} KB of answers): slots {slots_took:?}, signatures of all {whole:?}, of the {} built from item {from} {built:?}, \
             times of tools {times:?}; the rows are {} bytes of signatures against {}",
            text / 1024,
            log.items.len() - from,
            (log.items.len() - from) * 8,
            log.items.len() * 8,
        );
        assert!(log.items.len() - from <= chat_msgs::FIRST + chat_msgs::STEP);
        assert!(built * 4 < whole, "the built part ({built:?}) is a fraction of all ({whole:?})");
    }

    // ---- the chat's words and grounds, in every scheme ----

    #[test]
    fn what_the_conversation_writes_is_read_on_what_it_is_written_on_in_every_scheme() {
        // Every scheme is looked at, and all that is wrong in all of them is said at once.
        let mut wrong: Vec<String> = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let ground = pane(theme);
            let on = |ink: gpui_kit::Hsla, ground: gpui_kit::Hsla| contrast(over(ink, ground), ground);
            let mut check = |what: &str, ink: gpui_kit::Hsla, ground: gpui_kit::Hsla, least: f32| {
                let got = on(ink, ground);
                if got < least {
                    wrong.push(format!("{}: {what} is {got:.2}, less than {least}", scheme.name));
                }
            };
            // Body text, the quiet words (what is said under and beside the rows), and the words in colour.
            for (what, ink) in [("text", theme.text), ("quiet words", dim(theme)), ("words in the accent", legible(theme.accent, theme)), ("red", red(theme)), ("green", green(theme))] {
                check(&format!("{what} on the pane"), ink, ground, READABLE);
            }
            // What is only a mark or a rule (the chevrons, the line of a quote, a step that is not yet done).
            check("a mark in the faint colour on the pane", theme.text_faint, ground, 3.0);
            // The field: its words and its quiet words on its fill.
            let field = field_ground(theme);
            check("text on the field", theme.text, field, READABLE);
            check("quiet words on the field", dim(theme), field, READABLE);
            // The ring of the keyboard round it: drawn, so only seen, and `Theme::focus` is held to that.
            check("the ring of the keyboard on the field", theme.focus, field, 3.0);
            // What is written on the card of a question, on a row of it that is picked, and on the key that is its letter; and on the
            // chips under the field.
            let card = over(ask_card::ground(theme), ground);
            let picked = over(ask_card::lit(theme, crate::theme::SELECTED_STEP), ground);
            check("text on the card that asks", theme.text, card, READABLE);
            check("quiet words on the card that asks", dim(theme), card, READABLE);
            check("text on a picked row of the card", theme.text, picked, READABLE);
            check("quiet words on a picked row of the card", dim(theme), picked, READABLE);
            check("the letter of a row", theme.text_faint, over(ask_card::lit(theme, crate::theme::HOVER_STEP), ground), 3.0);
            let chip = over(mix(theme.chip, theme.text, 0.07), ground);
            check("quiet words on a chip", dim(theme), chip, READABLE);
            // The send button: what is drawn on the accent, a picture and so only 3 to 1.
            check("the arrow on the send button", theme.on_fill, theme.accent, 3.0);
            // The buttons under a message are dim on the pane; the one that is lit has the fill of a pressed pill under it.
            check("a lit button under a message", dim(theme), over(theme.pill_active, ground), 3.0);
            check("text on a user card", theme.text, over(theme.pill_active, ground), READABLE);
            check("quiet words on a user card", dim(theme), over(theme.pill_active, ground), READABLE);
        }
        assert!(wrong.is_empty(), "{} things are not read:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn what_a_thought_took_is_noted_while_it_runs_and_kept_when_it_ends_and_said_in_words() {
        let mut took = HashMap::new();
        let active = [user("a"), Item::Thought("hmm".to_string())];
        note_times(&mut took, &active);
        assert!(took.get(&1).is_some_and(|seen| seen.took.is_none()), "an active thought at the end of the items is timed");
        let finished = [user("a"), Item::Thought("hmm".to_string()), Item::Said("done".to_string())];
        note_times(&mut took, &finished);
        let fixed = took[&1].took.expect("the thought stopped when the next item arrived");
        note_times(&mut took, &finished);
        assert_eq!(took[&1].took, Some(fixed), "a completed thought keeps its recorded duration");
    }

    #[test]
    fn a_thought_says_thinking_while_it_thinks_and_how_long_it_took_after_in_cursors_words() {
        let ms = widgets::ms;
        let secs = Duration::from_secs;
        // While it thinks: no seconds that run, no dots (study E4: "Thinking" in the frames, and "Thought 10s" the frame after).
        assert_eq!(thought_words(true, None, None), "Thinking");
        assert_eq!(thought_words(true, Some(Duration::ZERO), None), "Thinking");
        assert_eq!(thought_words(true, Some(secs(3)), None), "Thinking", "the seconds that run are not said");
        assert_eq!(thought_words(true, Some(secs(3)), Some("Mapping the loader")), "Thinking \u{b7} Mapping the loader");
        // After it: briefly for a second or two, then the time as every time of the chat is said, with no "for".
        assert_eq!(thought_words(false, Some(ms(120)), None), "Thought briefly");
        assert_eq!(thought_words(false, Some(ms(940)), None), "Thought briefly");
        assert_eq!(thought_words(false, Some(ms(1999)), None), "Thought briefly");
        assert_eq!(thought_words(false, Some(secs(2)), None), "Thought 2s");
        assert_eq!(thought_words(false, Some(secs(10)), None), "Thought 10s");
        assert_eq!(thought_words(false, Some(secs(54)), None), "Thought 54s");
        assert_eq!(thought_words(false, Some(secs(394)), None), "Thought 6m 34s", "a long one is said as the line of work says it");
        assert_eq!(thought_words(false, Some(secs(3)), Some("Mapping the loader")), "Thought 3s \u{b7} Mapping the loader");
        assert_eq!(thought_words(false, None, None), "Thought");
        let said = [thought_words(true, Some(secs(3)), None), thought_words(false, Some(secs(3)), None)].join(" ");
        assert!(!said.contains("for") && !said.contains('\u{2026}'), "no \"for\" and no dots: {said}");
    }

    #[test]
    fn a_thought_row_is_measured_again_when_it_stops_being_the_active_thought_at_the_end_of_a_turn() {
        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::User { text: "a".into(), queued: false, files: Vec::new() });
        log.apply(chat::Event::Thought { text: "plan first".into() });
        log.apply(chat::Event::Working { doing: Some("thinking".into()), secs: 1 });
        let active_slots = slots(&log.items, &[]);
        let active_sigs = signatures(&log, &active_slots);
        log.items.push(tool("t1", "Read src/main.rs", "read", ToolState::Running));
        let next_slots = slots(&log.items, &[]);
        let next_sigs = signatures(&log, &next_slots);
        assert_ne!(active_sigs[1], next_sigs[1], "the thought row is remeasured when it auto-collapses");
    }

    #[test]
    fn the_mode_tints_no_edge_of_the_composer_and_derived_context_suggestions_reflect_recent_tools() {
        assert_eq!(mode_tone_of("default", "Default"), ModeTone::Quiet);
        assert_eq!(mode_tone_of("acceptEdits", "Accept Edits"), ModeTone::Edit);
        assert_eq!(mode_tone_of("plan", "Plan Mode"), ModeTone::Plan);
        assert_eq!(mode_tone_of("auto", "Auto"), ModeTone::Edit);
        assert_eq!(mode_tone_of("bypassPermissions", "Bypass Permissions"), ModeTone::Free);

        let theme = Theme::new(Appearance::Dark);
        let quiet = composer_border_colors(ModeTone::Quiet, theme);
        for tone in ModeTone::ALL {
            assert_eq!(composer_border_colors(tone, theme), quiet, "{tone:?} leaves the edge of the card as it is: the mode is the chip's to say");
        }

        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::ToolBegan {
            id: "r1".into(),
            title: "Read src/chat_ui.rs".into(),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        });
        log.apply(chat::Event::ToolEnded {
            id: "r1".into(),
            title: "Read src/chat_ui.rs".into(),
            ok: true,
            details: vec![Detail::File("src/chat_ui.rs".into())],
            stopped: false,
        });
        log.apply(chat::Event::ToolBegan {
            id: "e1".into(),
            title: "cargo test --locked".into(),
            kind: "execute".into(),
            parent: None,
            agent: None,
            args: None,
        });
        log.apply(chat::Event::ToolEnded {
            id: "e1".into(),
            title: "cargo test --locked".into(),
            ok: false,
            details: vec![Detail::Exit(101)],
            stopped: false,
        });
        let (files, err) = derive_suggestions(&log);
        assert_eq!(files, vec!["src/chat_ui.rs".to_string()]);
        assert_eq!(err, Some(("cargo test --locked".to_string(), Some(101))));
    }

    /// A tool as the conversation holds it once it is over (or not): what it was called, its kind, how it stands and what it printed.
    fn tool_item(title: &str, kind: &str, state: chat::ToolState, details: Vec<Detail>) -> Item {
        Item::Tool(chat::Tool { id: title.into(), title: title.into(), kind: kind.into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None })
    }

    /// A command that ran and failed with a code, having printed a line.
    fn failed_run(command: &str, code: i32) -> Item {
        tool_item(command, "execute", chat::ToolState::Failed, vec![Detail::Output("error: it broke".into()), Detail::Exit(code)])
    }

    /// A call that was refused before it ran: it failed, said no code and printed nothing.
    fn refused_call(title: &str) -> Item {
        tool_item(title, "execute", chat::ToolState::Failed, Vec::new())
    }

    /// A call that went well.
    fn good_call(title: &str, kind: &str) -> Item {
        tool_item(title, kind, chat::ToolState::Done, Vec::new())
    }

    /// A row of the tables below: what the Thread is called, the tools it holds, and the command that is offered (if any) with its code.
    type Offered = (&'static str, Vec<Item>, Option<FailedRun>);

    #[test]
    fn a_failed_command_that_a_later_call_mended_is_not_offered() {
        let table: Vec<Offered> = vec![
            ("a good call after it", vec![failed_run("cargo build", 101), good_call("Read Cargo.toml", "read")], None),
            ("a good command after it", vec![failed_run("cargo build", 101), good_call("cargo build", "execute")], None),
            (
                "the owner's thread: a refused call, then eight good ones",
                std::iter::once(refused_call("opencode in pane")).chain((0..8).map(|n| good_call(&format!("pane_read {n}"), "execute"))).collect(),
                None,
            ),
            (
                "a command that failed with a code, then eight good calls",
                std::iter::once(failed_run("cargo build", 101)).chain((0..8).map(|n| good_call(&format!("pane_read {n}"), "execute"))).collect(),
                None,
            ),
            ("a call that is still at work after it", vec![failed_run("cargo build", 101), tool_item("cargo build", "execute", chat::ToolState::Running, Vec::new())], None),
            ("a call that was stopped after it", vec![failed_run("cargo build", 101), tool_item("sleep 60", "execute", chat::ToolState::Stopped, Vec::new())], None),
            ("a good call between two that failed: only the last one stands", vec![failed_run("cargo build", 101), good_call("Read a.rs", "read"), failed_run("cargo test", 2)], Some(("cargo test".to_string(), Some(2)))),
            ("a failure, a good call and a refused call: the refused one is passed over and the good one ends it", vec![failed_run("cargo build", 101), good_call("Read a.rs", "read"), refused_call("pane_send")], None),
        ];
        for (when, items, wanted) in table {
            assert_eq!(offered_error(&items), wanted, "{when}");
        }
    }

    #[test]
    fn a_refused_call_is_not_offered_as_an_error() {
        let table: Vec<Offered> = vec![
            ("a refused call is all it did", vec![refused_call("opencode in pane")], None),
            ("two refused calls", vec![refused_call("pane_send"), refused_call("pane_send")], None),
            ("a refused call, and a good call after it", vec![refused_call("pane_send"), good_call("pane_read", "execute")], None),
            ("a command that failed, then a refused call: the command is what broke last", vec![failed_run("cargo test", 101), refused_call("pane_send")], Some(("cargo test".to_string(), Some(101)))),
            ("a refused call, then a command that failed", vec![refused_call("pane_send"), failed_run("cargo test", 101)], Some(("cargo test".to_string(), Some(101)))),
            (
                "a call that failed in a tool that is no command and printed nothing",
                vec![tool_item("Read nothing.rs", "read", chat::ToolState::Failed, Vec::new())],
                None,
            ),
        ];
        for (when, items, wanted) in table {
            assert_eq!(offered_error(&items), wanted, "{when}");
        }
    }

    #[test]
    fn the_last_failed_command_is_still_offered() {
        let said = |text: &str| Item::User { text: text.into(), queued: false, files: Vec::new() };
        let table: Vec<Offered> = vec![
            ("nothing was done", Vec::new(), None),
            ("it is the only thing the agent did", vec![failed_run("cargo test", 101)], Some(("cargo test".to_string(), Some(101)))),
            ("what was asked and what was said come between", vec![said("run it"), failed_run("cargo test", 101)], Some(("cargo test".to_string(), Some(101)))),
            ("two commands failed: the last one", vec![failed_run("cargo build", 101), failed_run("cargo test", 2)], Some(("cargo test".to_string(), Some(2)))),
            (
                "a failed read comes after it: it is no command, so the command before it is still the last that broke",
                vec![failed_run("cargo test", 101), tool_item("Read a.rs", "read", chat::ToolState::Failed, vec![Detail::Output("no such file".into())])],
                Some(("cargo test".to_string(), Some(101))),
            ),
            ("a code and nothing printed", vec![tool_item("cargo test", "execute", chat::ToolState::Failed, vec![Detail::Exit(7)])], Some(("cargo test".to_string(), Some(7)))),
            (
                "the tool printed and gave no code: it is offered, and no code is made up for it",
                vec![tool_item("cargo test", "execute", chat::ToolState::Failed, vec![Detail::Output("test result: FAILED".into())])],
                Some(("cargo test".to_string(), None)),
            ),
        ];
        for (when, items, wanted) in table {
            assert_eq!(offered_error(&items), wanted, "{when}");
        }
    }

    #[test]
    fn what_is_turned_away_is_remembered_by_the_command_and_by_the_code_that_it_had_or_had_not() {
        assert_eq!(error_key("cargo test", Some(101)), "err:cargo test:101");
        assert_eq!(error_key("cargo test", None), "err:cargo test:");
        assert_ne!(error_key("cargo test", None), error_key("cargo test", Some(0)), "no code is not a code of nought");
    }

    #[test]
    fn a_mode_is_given_the_colour_of_its_kind_by_the_words_it_goes_by() {
        for (value, name, tone) in [
            ("ask", "Ask", ModeTone::Ask),
            ("chat", "Chat", ModeTone::Ask),
            ("read-only", "Read Only", ModeTone::Ask),
            ("plan", "Plan Mode", ModeTone::Plan),
            ("architect", "Architect", ModeTone::Plan),
            ("spec", "Spec", ModeTone::Spec),
            ("debug", "Debug", ModeTone::Debug),
            ("edit", "Edit", ModeTone::Edit),
            ("auto", "Auto", ModeTone::Edit),
            ("agent", "Agent", ModeTone::Edit),
            ("code", "Code", ModeTone::Edit),
            ("acceptEdits", "Accept Edits", ModeTone::Edit),
            ("workspace-write", "Workspace Write", ModeTone::Edit),
            ("build", "Build", ModeTone::Edit),
            ("bypassPermissions", "Bypass Permissions", ModeTone::Free),
            ("dontAsk", "Don't Ask", ModeTone::Free),
            ("dontAsk", "Skip prompts", ModeTone::Free),
            ("full-access", "Full Access", ModeTone::Free),
            ("default", "Default (read-only)", ModeTone::Ask),
            ("mode", "Ask/Chat", ModeTone::Ask),
            ("mode", "Default (plan)", ModeTone::Plan),
            ("default", "Default", ModeTone::Quiet),
            ("something-new", "Something new", ModeTone::Quiet),
            ("", "", ModeTone::Quiet),
        ] {
            assert_eq!(mode_tone_of(value, name), tone, "{value} / {name}");
        }
    }

    #[test]
    fn the_ring_of_the_field_is_the_focus_colour_in_every_mode_and_in_every_scheme_and_is_nothing_before_it_comes() {
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            for tone in ModeTone::ALL {
                let (hidden, ring) = composer_border_colors(tone, theme);
                assert_eq!(ring, theme.focus, "{tone:?} rings in the text's own colour when the keyboard has the field ({})", scheme.id);
                assert_ne!(ring, theme.accent, "the accent is for what you can press, not for where the keyboard is ({})", scheme.id);
                assert_eq!(hidden.a, 0.0, "{tone:?} has no line at all before the ring comes ({})", scheme.id);
                assert_eq!((hidden.h, hidden.s, hidden.l), (ring.h, ring.s, ring.l), "the ring fades in from nothing, not from another colour ({})", scheme.id);
            }
        }
    }

    #[test]
    fn the_words_of_every_mode_chip_are_read_on_its_fill_in_every_scheme() {
        let mut wrong: Vec<String> = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let field = field_ground(theme);
            for tone in ModeTone::ALL {
                let (ink, fill, hover) = mode_chip_look(tone, theme);
                for (what, ground) in [("fill", over(fill, field)), ("fill when pointed at", over(hover, field))] {
                    let got = contrast(ink, ground);
                    if got < READABLE {
                        wrong.push(format!("{}: the words of a {tone:?} mode on its {what} are {got:.2}", scheme.name));
                    }
                }
            }
            // The time in the pill that floats over what the user said is read on the pill.
            let stamp = contrast(legible_on(dim(theme), theme.overlay, theme), theme.overlay);
            if stamp < READABLE {
                wrong.push(format!("{}: the time of a message on its pill is {stamp:.2}", scheme.name));
            }
        }
        assert!(wrong.is_empty(), "{} things are not read:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn the_pill_over_the_field_splits_what_the_agent_is_doing_into_its_verb_and_the_rest() {
        assert_eq!(doing_parts("Reading src/main.rs"), ("Reading", "src/main.rs"));
        assert_eq!(doing_parts("  Searching   the web "), ("Searching", "the web"));
        assert_eq!(doing_parts("thinking"), ("thinking", ""));
        assert_eq!(doing_parts("   "), ("", ""));
        assert_eq!(doing_parts(""), ("", ""));
    }

    #[test]
    fn the_button_that_sends_or_stops_begins_an_animation_for_each_change_and_remembers_where_its_fill_came_from() {
        let first = Morph::default();
        assert_eq!(first.look(false, false), first, "a button that is as it was is not a change");
        let lit = first.look(true, false);
        assert_eq!((lit.now, lit.from_lit, lit.epoch), ((true, false), false, 1), "something to send lights it: its fill fades from muted");
        assert_eq!(lit.look(true, false), lit);
        let stop = lit.look(true, true);
        assert_eq!((stop.now, stop.from_lit, stop.epoch), ((true, true), true, 2), "Send becomes Stop while lit: the fill stays, the button grows");
        let idle = stop.look(false, false);
        assert_eq!((idle.from_lit, idle.epoch), (true, 3));
    }

    #[test]
    fn the_pane_is_the_terminals_background_in_every_scheme_and_no_grey_of_its_own() {
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            assert_eq!(pane(theme), crate::theme::to_hsla(theme.term.bg), "{}", scheme.id);
        }
        // Cursio's own two looks had a grey of their own (0x23232a, 0xe0e0e1) that was no colour of the pane around the conversation.
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            assert_eq!(pane(theme), crate::theme::to_hsla(theme.term.bg), "{appearance:?}");
            for old in [0x23232a, 0xe0e0e1] {
                let grey: gpui_kit::Hsla = gpui_kit::rgb(old).into();
                assert_ne!(pane(theme), grey, "{appearance:?}: the pane is not the old grey {old:06x}");
            }
        }
    }

    #[test]
    fn the_footer_that_ends_the_turn_of_an_answer_is_the_first_after_it_with_nothing_said_between() {
        let user = |text: &str, queued: bool| Item::User { text: text.into(), files: Vec::new(), queued };
        let said = |text: &str| Item::Said(text.into());
        let fine = || Item::Footer { how: How::Fine, words: String::new(), secs: 1 };
        // 0 the user, 1 a first answer, 2 a thought, 3 a second answer, 4 the end, 5 the user again, 6 an answer whose turn goes on.
        let thought = Item::Thought("hmm".into());
        let items = vec![user("a", false), said("one"), thought, said("two"), fine(), user("b", false), said("three")];
        assert_eq!(turn_end(&items, 1), None, "the agent goes on from the first answer");
        assert_eq!(turn_end(&items, 3), Some(4), "a thought or a tool between does not end the turn, the footer does");
        assert_eq!(turn_end(&items, 0), None, "what the user said is not an answer");
        assert_eq!(turn_end(&items, 4), None, "an end is not an answer");
        assert_eq!(turn_end(&items, 6), None, "its turn is not over");
        assert_eq!(turn_end(&items, 99), None, "there is no such item");
        // A message that waits its turn does not end the one that goes on; one that was sent does.
        let queued = vec![said("one"), user("later", true), fine()];
        assert_eq!(turn_end(&queued, 0), Some(2));
        let sent = vec![said("one"), user("now", false), fine()];
        assert_eq!(turn_end(&sent, 0), None);
        // Only the end of the last turn that is over keeps the buttons in sight.
        let two = vec![user("a", false), said("x"), fine(), user("b", false), said("y"), fine()];
        assert!(!closes_last_turn(&two, 1) && closes_last_turn(&two, 4));
        assert!(closes_last_turn(&items, 3), "the only end there is is the last");
        assert!(!closes_last_turn(&items, 1) && !closes_last_turn(&items, 6), "an answer that the agent goes on from, or whose turn goes on");
    }

    #[test]
    fn what_a_chip_says_is_cut_and_model_parentheticals_are_compacted() {
        let long = "a very long name of a value that goes on and on";
        let setting = chat::Setting {
            id: "sandbox".into(),
            name: "Sandbox".into(),
            category: "other".into(),
            current: "a".into(),
            choices: vec![chat::Choose { value: "a".into(), name: long.into(), note: String::new(), group: String::new() }],
            note: String::new(),
        };
        let label = chat_options::chip_label(&setting);
        let most = chat_options::CHIP_WORDS;
        assert_eq!(label, format!("Sandbox: {}", short(long, most)));
        assert_eq!(label.chars().count(), "Sandbox: ".len() + most);
        assert!(label.ends_with('\u{2026}'));
        assert_eq!(most, 22);
        assert_eq!(short("Opus 4.5", most), "Opus 4.5", "a short name is as it is");
    }

    #[test]
    fn a_tool_that_was_seen_to_end_keeps_the_time_it_took_and_one_at_work_goes_on_counting() {
        let began = Instant::now().checked_sub(Duration::from_secs(10)).expect("up for more than ten seconds");
        let ended = Took { id: 1, began, took: Some(Duration::from_secs(4)) };
        assert_eq!(ended.how_long(), Duration::from_secs(4));
        let at_work = Took { id: 1, began, took: None };
        assert!(at_work.how_long() >= Duration::from_secs(10), "{:?}", at_work.how_long());
    }

    #[test]
    fn sync_stamps_only_stamps_sent_user_messages_and_footers_even_after_queued_items_shift() {
        let mut stamps = HashMap::new();
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        let t1 = SystemTime::UNIX_EPOCH + Duration::from_secs(200);
        let t2 = SystemTime::UNIX_EPOCH + Duration::from_secs(300);

        let items_with_queue = vec![
            Item::User { text: "First".into(), files: Vec::new(), queued: false },
            Item::Said("Working...".into()),
            Item::User { text: "Follow up".into(), files: Vec::new(), queued: true },
        ];
        sync_stamps(&mut stamps, &items_with_queue, t0);
        assert_eq!(stamps.get(&0), Some(&t0));
        assert!(!stamps.contains_key(&2), "queued message is not stamped until sent");

        // Agent appends another item before the queued message, then finishes and sends the queued message.
        let items_after_turn = vec![
            Item::User { text: "First".into(), files: Vec::new(), queued: false },
            Item::Said("Working...".into()),
            Item::Said("Done.".into()),
            Item::Footer { how: How::Fine, words: String::new(), secs: 2 },
            Item::User { text: "Follow up".into(), files: Vec::new(), queued: true },
        ];
        sync_stamps(&mut stamps, &items_after_turn, t1);
        assert_eq!(stamps.get(&0), Some(&t0), "existing stamp preserved");
        assert_eq!(stamps.get(&3), Some(&t1), "footer stamped when it arrives");
        assert!(!stamps.contains_key(&2), "said item at old index 2 has no stale stamp");
        assert!(!stamps.contains_key(&4), "still-queued user message is not stamped");

        let items_sent = vec![
            Item::User { text: "First".into(), files: Vec::new(), queued: false },
            Item::Said("Working...".into()),
            Item::Said("Done.".into()),
            Item::Footer { how: How::Fine, words: String::new(), secs: 2 },
            Item::User { text: "Follow up".into(), files: Vec::new(), queued: false },
        ];
        sync_stamps(&mut stamps, &items_sent, t2);
        assert_eq!(stamps.get(&3), Some(&t1), "footer keeps its original stamp");
        assert_eq!(stamps.get(&4), Some(&t2), "unqueued user message receives its sent timestamp");
    }

    #[test]
    fn incremental_tree_and_slots_on_ten_thousand_items_match_full_rebuild_and_only_touch_the_active_turn() {
        let mut log = long_log(2_500, 120);
        assert_eq!(log.items.len(), 10_000);
        let heads = vec![0];
        let base_tree = chat_tools::Tree::of(&log.items);
        let base_slots = slots_with_tree(&log.items, &heads, &base_tree);

        // Append a new active turn at item 10_000.
        let turn_cut = log.items.len();
        log.items.push(Item::User { text: "New streaming turn".into(), queued: false, files: Vec::new() });
        log.items.push(Item::Thought("Planning incremental step".into()));
        log.items.push(Item::Tool(Tool {
            id: "call-10000".into(),
            title: "Read src/chat_ui.rs".into(),
            kind: "read".into(),
            state: ToolState::Running,
            details: vec![Detail::Output("line 1".into())],
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
        }));
        log.items.push(Item::Said("Streaming chunk 1".into()));

        let inc_tree = chat_tools::Tree::of_from(&log.items, turn_cut, &base_tree);
        let full_tree = chat_tools::Tree::of(&log.items);
        for at in 0..log.items.len() {
            assert_eq!(inc_tree.parent(at), full_tree.parent(at), "parent at {at}");
            assert_eq!(inc_tree.state(&log.items, at), full_tree.state(&log.items, at), "state at {at}");
        }

        let inc_slots = slots_from(&log.items, &heads, &inc_tree, turn_cut, &base_slots, None);
        let full_slots = slots_with_tree(&log.items, &heads, &full_tree);
        assert_eq!(inc_slots, full_slots);

        // Operation count check: the incremental tail slice is only the 4 items of the active turn (< 50), not all 10,004 items.
        let tail_examined = log.items.len() - turn_cut;
        assert_eq!(tail_examined, 4);
        assert!(tail_examined < 50);
    }

    #[test]
    fn row_blocks_splits_paragraphs_and_keeps_code_lists_tables_quotes_and_headings_whole() {
        let text = "\
# Section One

First paragraph line one.
First paragraph line two.

Second paragraph after a blank line.

```rust
fn main() {
    let x = 1;

    let y = 2;
}
```

- first item
  - nested item a
    - nested item b

- second item after blank line

> quoted line one
> quoted line two

| Col A | Col B |
| --- | --- |
| 1 | 2 |
| 3 | 4 |

Final paragraph";
        let got = row_blocks(text);
        assert_eq!(
            got,
            vec![
                Block::Heading(1, "Section One".into()),
                Block::Prose("First paragraph line one.\nFirst paragraph line two.".into()),
                Block::Prose("Second paragraph after a blank line.".into()),
                Block::Code {
                    lang: "rust".into(),
                    code: "fn main() {\n    let x = 1;\n\n    let y = 2;\n}".into(),
                },
                Block::List(vec![
                    Bullet { depth: 0, marker: "\u{2022}".into(), text: "first item".into() },
                    Bullet { depth: 1, marker: "\u{25e6}".into(), text: "nested item a".into() },
                    Bullet { depth: 2, marker: "\u{25e6}".into(), text: "nested item b".into() },
                    Bullet { depth: 0, marker: "\u{2022}".into(), text: "second item after blank line".into() },
                ]),
                Block::Quote("quoted line one\nquoted line two".into()),
                Block::Prose("| Col A | Col B |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |".into()),
                Block::Prose("Final paragraph".into()),
            ]
        );
    }

    #[test]
    fn streaming_said_reuses_shared_string_pointers_for_earlier_blocks_and_splits_past_threshold() {
        let cache = RefCell::new(HashMap::new());
        let mut text = String::new();
        for i in 0..15 {
            text.push_str(&format!("Paragraph {i} has several words of Markdown prose that stay unchanged once finished.\n\n"));
        }
        text.push_str("Growing tail paragraph word1");
        let first = ensure_said(&cache, 1, &text);
        assert!(first.split, "16 blocks should be split into per-block list rows");
        assert_eq!(first.blocks.len(), 16);

        text.push_str(" word2 word3");
        let second = ensure_said(&cache, 1, &text);
        assert_eq!(second.blocks.len(), 16);
        for at in 0..15 {
            let (SharedBlock::Prose(a), SharedBlock::Prose(b)) = (&first.blocks[at], &second.blocks[at]) else {
                panic!("expected prose block at {at}");
            };
            assert_eq!(
                a.as_ptr(),
                b.as_ptr(),
                "unchanged block {at} must keep the exact SharedString pointer so TextView skips Markdown re-parse"
            );
            assert_eq!(first.block_sigs[at], second.block_sigs[at]);
        }
        assert_ne!(first.block_sigs[15], second.block_sigs[15], "growing tail block updates its signature");
    }

    #[test]
    fn build_rows_range_splits_long_said_and_grows_only_its_last_row_until_turn_ends() {
        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::Started);
        log.items.push(user("explain the loader"));
        log.items.push(Item::Said("Short answer.".into()));
        let mut long = String::new();
        for i in 0..14 {
            long.push_str(&format!("## Section {i}\n\nParagraph {i} with enough words to cross the split threshold.\n\n"));
        }
        long.push_str("Tail paragraph word1");
        log.items.push(Item::Said(long.clone()));

        let cache = RefCell::new(HashMap::new());
        let tree = chat_tools::Tree::of(&log.items);
        let slots = slots_with_tree(&log.items, &[], &tree);
        let sigs = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_a = build_rows_range(&log, &slots, &sigs, 0, 0..log.items.len(), None, &cache);

        // Item 0 (User) = 1 row, Item 1 (short Said) = 1 row, Item 2 (long Said, 29 blocks) = 29 rows.
        assert_eq!(rows_a[0].ix, 0);
        assert_eq!(rows_a[0].parts_len, 1);
        assert_eq!(rows_a[1].ix, 1);
        assert_eq!(rows_a[1].parts_len, 1);
        let said_rows_a: Vec<_> = rows_a.iter().copied().filter(|r| r.ix == 2).collect();
        assert_eq!(said_rows_a.len(), 29);

        // Stream grows the last block: only the last row's layout signature changes.
        long.push_str(" word2 word3");
        log.items[2] = Item::Said(long.clone());
        let sigs_b = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_b = build_rows_range(&log, &slots, &sigs_b, 0, 0..log.items.len(), None, &cache);
        assert_eq!(rows_b.len(), rows_a.len());
        for i in 0..rows_a.len() - 1 {
            assert!(rows_a[i].same_layout(rows_b[i]), "row {i} must not remeasure when only the last block grows");
        }
        assert!(!rows_a.last().unwrap().same_layout(*rows_b.last().unwrap()), "last row must remeasure when its block grows");

        // Turn ends (`working = None`): only the final row of the split message changes its signature.
        log.working = None;
        let sigs_c = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_c = build_rows_range(&log, &slots, &sigs_c, 0, 0..log.items.len(), None, &cache);
        assert_eq!(rows_c.len(), rows_b.len());
        for i in 0..rows_b.len() - 1 {
            assert!(rows_b[i].same_layout(rows_c[i]), "earlier block row {i} must stay untouched when the message ends");
        }
        assert!(!rows_b.last().unwrap().same_layout(*rows_c.last().unwrap()), "final block row updates when the message ends");
    }

    #[test]
    fn fold_and_find_work_across_split_said_rows() {
        let done_tool = |id: &str, title: &str, kind: &str| {
            Item::Tool(Tool {
                id: id.into(),
                title: title.into(),
                kind: kind.into(),
                state: ToolState::Done,
                details: Vec::new(),
                whole: Vec::new(),
                parent: None,
                agent: None,
                args: None,
            })
        };
        let mut log = chat::ChatLog::default();
        log.items.push(user("run checks"));
        log.items.push(done_tool("r1", "Read a.rs", "read"));
        log.items.push(done_tool("r2", "Read b.rs", "read"));
        let mut long = String::new();
        for i in 0..14 {
            long.push_str(&format!("Paragraph {i} talks about alpha and beta in detail.\n\n"));
        }
        long.push_str("Final paragraph mentions the needle_token_xyz at the end.");
        log.items.push(Item::Said(long));

        let cache = RefCell::new(HashMap::new());
        let tree = chat_tools::Tree::of(&log.items);
        let mut slots = slots_with_tree(&log.items, &[], &tree);
        assert_eq!(slots[1].shown, Shown::Run(2));
        assert_eq!(slots[2].shown, Shown::Inside(1));

        // When the tool run fold is shut vs opened (`Slot::shut`), the split `Item::Said` at ix = 3 keeps its 15 block rows.
        let sigs_shut = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_shut = build_rows_range(&log, &slots, &sigs_shut, 0, 0..log.items.len(), None, &cache);
        slots[1].shut = false;
        let sigs_open = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_open = build_rows_range(&log, &slots, &sigs_open, 0, 0..log.items.len(), None, &cache);
        assert_eq!(rows_shut.len(), rows_open.len());
        for r in rows_shut.iter().zip(&rows_open).filter(|(a, _)| a.ix == 3) {
            assert!(r.0.same_layout(*r.1), "toggling a tool fold must not invalidate split Said block rows");
        }

        // Find-in-chat locates the exact block part containing the query inside a split `Item::Said`.
        let mut find = find::Find::default();
        find.open(&log.items);
        find.ask(&log.items, "needle_token_xyz");
        assert_eq!(find.item(), Some(3));
        let cached = ensure_said(&cache, 3, match &log.items[3] { Item::Said(s) => s, _ => unreachable!() });
        assert_eq!(first_matching_part(&cached.blocks, find.query()), 14);
    }

    #[test]
    fn the_summary_that_goes_on_from_the_cut_of_a_turn_says_what_a_whole_pass_says() {
        let mut read = tool("t1", "Read a.rs", "read", ToolState::Done);
        if let Item::Tool(call) = &mut read {
            call.details.push(Detail::File("src/a.rs".into()));
        }
        let mut log = chat::ChatLog::default();
        log.items.push(user("first"));
        log.items.push(read);
        log.items.push(Item::Said("Open http://localhost:3000/app to see it.".into()));
        log.items.push(footer());
        log.items.push(user("second"));
        log.told = 5;
        let tree = chat_tools::Tree::of(&log.items);
        let mut previous = RenderSummary::compute(&log, &tree);
        assert_eq!(previous.last_footer, Some(3));

        // The turn that goes on says more each time: the first step has no prefix kept yet, the ones after it use the one that was kept.
        let said = [
            "Looking",
            "Looking at the loader now, it reads the title.\n\nThen it falls back to the first ask.",
            "Now it runs on http://localhost:4000 instead, and says so.",
        ];
        for (at, words) in said.iter().enumerate() {
            log.items.truncate(5);
            log.items.push(Item::Said((*words).into()));
            log.told = 6 + at as u64;
            let tree = chat_tools::Tree::of(&log.items);
            let from_cut = RenderSummary::compute_from(&log, &tree, 4, &previous);
            let whole = RenderSummary::compute(&log, &tree);
            assert_eq!(from_cut.told, whole.told, "step {at}");
            assert_eq!(from_cut.len, whole.len, "step {at}");
            assert_eq!(from_cut.last_footer, whole.last_footer, "step {at}");
            assert_eq!(from_cut.last_plan, whole.last_plan, "step {at}");
            assert_eq!(from_cut.running_subagents, whole.running_subagents, "step {at}");
            assert_eq!(from_cut.localhost_url, whole.localhost_url, "step {at}");
            assert_eq!(from_cut.derived_suggestions, whole.derived_suggestions, "step {at}");
            assert_eq!(from_cut.context_breakdown, whole.context_breakdown, "step {at}");
            assert_eq!(from_cut.queued_rows, whole.queued_rows, "step {at}");
            assert_eq!(from_cut.open_ask.as_ref().map(|(ix, _)| *ix), whole.open_ask.as_ref().map(|(ix, _)| *ix), "step {at}");
            if at > 0 {
                assert_eq!(from_cut.prefix_cut, 4, "step {at}: the prefix of the turn is the one that was kept");
            }
            previous = from_cut;
        }
        assert_eq!(previous.localhost_url.as_ref().map(|(_, label)| label.as_str()), Some("127.0.0.1:4000"), "the newest page named wins");

        // A turn that has a call in it is not a simple one: the summary is made whole again, with the call in it.
        log.items.push(tool("t2", "Run the tests", "execute", ToolState::Failed));
        log.told += 1;
        let tree = chat_tools::Tree::of(&log.items);
        let after_call = RenderSummary::compute_from(&log, &tree, 4, &previous);
        let whole = RenderSummary::compute(&log, &tree);
        assert_eq!(after_call.derived_suggestions, whole.derived_suggestions);
        assert_eq!(after_call.context_breakdown, whole.context_breakdown);
        assert_eq!(after_call.prefix_cut, 0, "a whole pass keeps no prefix");
    }

    #[test]
    fn slots_from_and_signatures_mark_the_carrier_slot_fresh_in_both_full_and_incremental_paths() {
        let mut log = chat::ChatLog::default();
        log.items.push(user("first"));
        log.items.push(Item::Said("first answer".into()));
        log.items.push(footer());
        let first_len = log.items.len();
        let base_tree = chat_tools::Tree::of(&log.items);
        let base_slots = slots_from(&log.items, &[], &base_tree, 0, &[], Some(first_len));
        assert!(base_slots.iter().all(|slot| !slot.fresh), "nothing is unread at first_len");

        // Second turn arrives with a shut run (`Thought` at 4, `Tool` at 5) followed by `Said` at 6 and `Footer` at 7.
        log.items.push(user("second"));
        log.items.push(Item::Thought("looking".into()));
        log.items.push(tool("t1", "Read a.rs", "read", ToolState::Done));
        log.items.push(Item::Said("second answer".into()));
        log.items.push(footer());
        let tree = chat_tools::Tree::of(&log.items);

        // Mark at `first_len` (before the second turn's `User`) or at `5` (inside the shut run `4..6`): both carry the line on slot `4`.
        for mark in [first_len, 5] {
            let full = slots_from(&log.items, &[], &tree, 0, &[], Some(mark));
            let inc = slots_from(&log.items, &[], &tree, first_len, &base_slots, Some(mark));
            assert_eq!(inc, full, "incremental tail and full path agree for mark {mark}");
            assert!(full[4].fresh, "carrier slot 4 (shut run head) is fresh for mark {mark}");
            assert_eq!(full.iter().filter(|slot| slot.fresh).count(), 1);
        }

        // Signature at slot 4 changes when `fresh` flips from true to false (so the list remeasures the row).
        let marked = slots_from(&log.items, &[], &tree, first_len, &base_slots, Some(first_len));
        let cleared = slots_from(&log.items, &[], &tree, first_len, &marked, Some(log.items.len()));
        assert!(cleared.iter().all(|slot| !slot.fresh), "moving the mark to the end clears fresh");
        let sigs_marked = signatures_from_with_tree(&log, &marked, 0, &tree);
        let sigs_cleared = signatures_from_with_tree(&log, &cleared, 0, &tree);
        assert_ne!(sigs_marked[4], sigs_cleared[4], "slot.fresh is part of signature_at");
    }

    // ---- the chip of how much of the plan is left (plan_left_in_pickers)

    /// What an agent has told: this much of the 5 hours and of the week used, at this pace, and told a while ago when `old` is.
    fn told_used(five: u32, week: u32, pace: crate::limits::Pace, old: Option<&str>) -> crate::limits::Said {
        let part = |percent: u32, resets_in: &str, at: &str| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace, resets_in: resets_in.into(), at: at.into() };
        crate::limits::Said {
            five: Some(part(five, "31m", "13:29")),
            week: Some(part(week, "3d 4h", "Tue 08:59")),
            resets: Some("13:29".into()),
            old: old.map(str::to_string),
        }
    }

    #[test]
    fn the_chip_says_what_is_left_of_the_window_that_runs_out_first_with_its_tip_and_there_is_none_where_nothing_was_told() {
        let chip = left_chip(Some(&told_used(8, 45, crate::limits::Pace::On, None))).expect("a chip for an agent that has told");
        assert_eq!(chip.words, "55% left");
        assert_eq!(chip.tip, "5-hour: 92% left, resets in 31m (13:29). Weekly: 55% left, resets Tue 08:59");
        assert!(!chip.danger);
        let old = left_chip(Some(&told_used(8, 45, crate::limits::Pace::On, Some("as of 12 min ago")))).unwrap();
        assert_eq!(old.words, "55% left, as of 12 min ago", "a figure told a while ago says so on the chip");
        assert!(old.tip.ends_with(". As of 12 min ago"), "{}", old.tip);
        assert_eq!(left_chip(None), None, "an agent that has not told has no chip");
        let nothing = crate::limits::Said { five: None, week: None, resets: None, old: None };
        assert_eq!(left_chip(Some(&nothing)), None, "and one that told of no window has none");
    }

    #[test]
    fn the_chip_is_in_the_tone_of_a_warning_from_nine_in_ten_used_and_not_before() {
        for (five, week, danger) in [(0, 0, false), (50, 50, false), (74, 40, false), (89, 10, false), (89, 89, false), (90, 10, true), (10, 90, true), (99, 99, true)] {
            let chip = left_chip(Some(&told_used(five, week, crate::limits::Pace::On, None))).unwrap();
            assert_eq!(chip.danger, danger, "5h {five}, week {week}");
        }
        // How fast it is being used is the amber of the rail's bars; this chip warns at nine in ten and at nothing else.
        assert!(!left_chip(Some(&told_used(60, 60, crate::limits::Pace::Over, None))).unwrap().danger, "over its pace is not the chip's warning");
        // And it is the rail's own level that says so, so that the two cannot drift apart.
        for used in 0..=100 {
            let said = told_used(used, 0, crate::limits::Pace::On, None);
            let level = crate::rail::Level::of(said.five.as_ref().unwrap());
            assert_eq!(left_chip(Some(&said)).unwrap().danger, level == crate::rail::Level::Danger, "{used} used");
        }
    }

    #[test]
    fn the_words_of_the_chip_are_quiet_and_read_in_every_scheme_and_in_the_rails_red_where_the_plan_is_nearly_gone() {
        let mut wrong: Vec<String> = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let field = field_ground(theme);
            let (quiet, no_fill) = left_chip_look(false, theme);
            assert_eq!(no_fill.a, 0.0, "{}: no fill while there is plenty", scheme.id);
            assert_eq!(quiet, dim(theme), "{}: the ink of every quiet label of the bar", scheme.id);
            let (ink, fill) = left_chip_look(true, theme);
            assert!(fill.a > 0.0 && fill.h == theme.danger.h, "{}: nearly gone is filled with the red of the rail's bars", scheme.id);
            for (what, ink, ground) in [("quiet", quiet, field), ("nearly gone", ink, over(fill, field))] {
                let got = contrast(ink, ground);
                if got < READABLE {
                    wrong.push(format!("{}: the {what} chip is {got:.2}", scheme.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{} things are not read:\n{}", wrong.len(), wrong.join("\n"));
    }

    // ---- the chips of the bar are one family (chat_footer_codex)

    #[test]
    fn every_mode_chip_has_the_one_neutral_look_of_the_chips_of_the_bar_but_the_one_that_says_risk() {
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let neutral = mode_chip_look(ModeTone::Quiet, theme);
            assert_eq!(neutral.1.a, 0.0, "{}: a plain mode has no fill", scheme.id);
            for tone in ModeTone::ALL {
                let look = mode_chip_look(tone, theme);
                if tone == ModeTone::Free {
                    assert!(look.1.a > 0.0 && look.1.h == theme.warn.h, "{}: the mode that does what it likes is filled with the colour of a warning", scheme.id);
                } else {
                    assert_eq!(look, neutral, "{}: {tone:?} is the one neutral look, not a colour of its own", scheme.id);
                }
            }
        }
    }

    #[test]
    fn a_mode_chip_has_a_marker_only_where_the_agent_edits_without_asking_and_the_shield_only_where_it_does_what_it_likes() {
        for (value, name, lead) in [
            ("default", "Default", ModeLead::Nothing),
            ("plan", "Plan Mode", ModeLead::Nothing),
            ("read-only", "Read-only", ModeLead::Nothing),
            ("ask", "Ask", ModeLead::Nothing),
            ("something-new", "Something new", ModeLead::Nothing),
            ("workspace-write", "Workspace access", ModeLead::Mark),
            ("agent", "Auto review", ModeLead::Mark),
            ("acceptEdits", "Accept Edits", ModeLead::Mark),
            ("autoEdit", "Auto Edit", ModeLead::Mark),
            ("agent-full-access", "Full access", ModeLead::Shield),
            ("bypassPermissions", "Bypass Permissions", ModeLead::Shield),
            ("yolo", "YOLO", ModeLead::Shield),
        ] {
            assert_eq!(mode_lead(value, name), lead, "{value} / {name}");
        }
        // The menu says what the chip says: a dot that is not seen, the quiet dot, the warning colour.
        let theme = Theme::new(Appearance::Dark);
        assert_eq!(mode_dot("read-only", "Read-only", theme).a, 0.0);
        assert_eq!(mode_dot("agent", "Auto review", theme), theme.text_dim);
        assert_eq!(mode_dot("agent-full-access", "Full access", theme), theme.warn);
    }

    #[test]
    fn a_pasted_picture_is_called_pasted_image_on_its_card_and_the_ones_after_the_first_have_a_number() {
        let dir = Path::new("/tmp/cursio-pasted");
        let names = |paths: &[&str]| pasted_names(paths, dir);
        // One picture is `Pasted image`; every other file has no name given and is called by its own.
        assert_eq!(names(&["/tmp/cursio-pasted/pasted-49bc0fdce6a1.png"]), [Some("Pasted image".to_string())]);
        assert_eq!(names(&["/work/app/src/chat.rs"]), [None]);
        assert!(names(&[]).is_empty());
        // Several are numbered from the second, in the order they stand, and the first keeps its name when another comes.
        assert_eq!(
            names(&["/tmp/cursio-pasted/pasted-aaaaaaaaaaaa.png", "/work/app/notes.md", "/tmp/cursio-pasted/pasted-bbbbbbbbbbbb.jpg", "/tmp/cursio-pasted/pasted-cccccccccccc.png"]),
            [Some("Pasted image".to_string()), None, Some("Pasted image 2".to_string()), Some("Pasted image 3".to_string())]
        );
        // A file that only looks like one is not: another folder, another name, a folder of the same name elsewhere.
        assert_eq!(
            names(&["/work/pasted-49bc0fdce6a1.png", "/tmp/cursio-pasted/screenshot.png", "/tmp/other/cursio-pasted/pasted-49bc0fdce6a1.png", "/tmp/cursio-pasted/sub/pasted-1.png"]),
            [None, None, None, None]
        );
        assert!(is_pasted("/tmp/cursio-pasted/pasted-0.png", dir) && !is_pasted("pasted-0.png", dir));
    }

    #[test]
    fn a_task_in_a_list_is_a_box_before_its_words_and_never_the_brackets_it_was_written_with() {
        let item = |depth: usize, marker: &str, text: &str| Bullet { depth, marker: marker.into(), text: text.into() };
        let tasks = blocks("- [x] a task that is done\n- [ ] one that is not\n- [X] a capital X is done too\n  - [ ] a nested one\n* [x] with a star");
        assert_eq!(
            tasks,
            vec![Block::List(vec![
                item(0, "\u{2611}", "a task that is done"),
                item(0, "\u{2610}", "one that is not"),
                item(0, "\u{2611}", "a capital X is done too"),
                item(1, "\u{2610}", "a nested one"),
                item(0, "\u{2611}", "with a star"),
            ])]
        );
        assert!(tasks.iter().all(|block| match block {
            Block::List(items) => items.iter().all(|item| is_task_box(&item.marker) && !item.text.contains('[')),
            _ => false,
        }));
        // A numbered item keeps its number and has the box before its words.
        assert_eq!(blocks("1. [x] first\n2. [ ] second"), vec![Block::List(vec![item(0, "1.", "\u{2611} first"), item(0, "2.", "\u{2610} second")])]);
        // A box with no words after it is a box.
        assert_eq!(blocks("- [ ]"), vec![Block::List(vec![item(0, "\u{2610}", "")])]);
        // What is not a box at the start of an item is what it says: in the middle of the words, stuck to them, of another letter, in
        // code, in a line that is no item, in a line that goes on under an item.
        assert_eq!(blocks("- see [x] here"), vec![Block::List(vec![item(0, "\u{2022}", "see [x] here")])]);
        assert_eq!(blocks("- [x]stuck"), vec![Block::List(vec![item(0, "\u{2022}", "[x]stuck")])]);
        assert_eq!(blocks("- [y] another letter"), vec![Block::List(vec![item(0, "\u{2022}", "[y] another letter")])]);
        assert_eq!(blocks("- `[x]` in code"), vec![Block::List(vec![item(0, "\u{2022}", "`[x]` in code")])]);
        assert_eq!(blocks("[x] not an item"), vec![Block::Prose("[x] not an item".into())]);
        assert_eq!(blocks("- one\n  [x] goes on"), vec![Block::List(vec![item(0, "\u{2022}", "one\n[x] goes on")])]);
        assert_eq!(blocks("```\n- [x] code\n```"), vec![Block::Code { lang: String::new(), code: "- [x] code".into() }]);
        assert_eq!(task_item("\u{2022}".into(), "plain words"), ("\u{2022}".to_string(), "plain words".to_string()));
    }

    #[test]
    fn the_command_of_a_failed_run_is_one_line_of_the_chip_whatever_it_was() {
        assert_eq!(suggestion_command("cargo test --locked"), "cargo test --locked", "a short command is as it is");
        assert_eq!(suggestion_command("  cargo test --locked \n"), "cargo test --locked", "and is not given an ellipsis for the line that ends it");
        assert_eq!(
            suggestion_command("python3 - <<'PY'\nimport os\nprint(os.getcwd())\nPY"),
            "python3 - <<'PY'\u{2026}",
            "a heredoc is the line that opens it and an ellipsis, never its lines"
        );
        let long = suggestion_command("cargo test --locked --release --features offscreen chat_options chat_ui card");
        assert_eq!(long.chars().count(), SUGGESTION_COMMAND, "{long}");
        assert!(long.ends_with('\u{2026}') && !long.contains('\n'));
        assert_eq!(suggestion_command(""), "");
    }

    #[test]
    fn two_suggested_files_of_one_name_show_the_folders_that_tell_them_apart_and_only_those() {
        let labels = |paths: &[&str]| chip_labels(&paths.iter().map(|path| path.to_string()).collect::<Vec<_>>());
        assert!(labels(&[]).is_empty());
        // Names that differ are the names.
        assert_eq!(labels(&["src/chat.rs"]), ["chat.rs"]);
        assert_eq!(labels(&["src/chat.rs", "src/acp.rs"]), ["chat.rs", "acp.rs"]);
        // One name twice: the nearest folder tells them apart.
        assert_eq!(labels(&["src/chat.rs", "docs/chat.rs"]), ["src/chat.rs", "docs/chat.rs"]);
        assert_eq!(labels(&["src/chat.rs", "docs/chat.rs", "README.md"]), ["src/chat.rs", "docs/chat.rs", "README.md"]);
        // Where the nearest folder is the same too, the next one is told, and no more than it takes.
        assert_eq!(labels(&["a/src/mod.rs", "b/src/mod.rs", "c.rs"]), ["a/src/mod.rs", "b/src/mod.rs", "c.rs"]);
        assert_eq!(labels(&["src/a/mod.rs", "src/b/mod.rs"]), ["a/mod.rs", "b/mod.rs"]);
        assert_eq!(labels(&["x/a/mod.rs", "y/a/mod.rs", "z/b/mod.rs"]), ["x/a/mod.rs", "y/a/mod.rs", "b/mod.rs"]);
        // A file at the root beside one of its name in a folder is the bare name, and the other has its folder.
        assert_eq!(labels(&["chat.rs", "src/chat.rs"]), ["chat.rs", "src/chat.rs"]);
        // Whole paths are cut from the front all the same, and the path of the project is not part of what tells them apart.
        assert_eq!(
            labels(&["/Users/me/app/src/chat.rs", "/Users/me/app/docs/chat.rs", "/Users/me/app/README.md"]),
            ["src/chat.rs", "docs/chat.rs", "README.md"]
        );
        // Nothing that is a name is its own path, and the same path twice is not made into two.
        assert_eq!(labels(&["/"]), ["/"]);
        assert_eq!(labels(&["src/chat.rs", "src/chat.rs"]), ["src/chat.rs", "src/chat.rs"]);
    }

    #[test]
    fn slots_from_incremental_hides_unanswered_ask_matching_full_slots() {
        let mut log = chat::ChatLog::default();
        log.items.push(user("first"));
        log.items.push(Item::Said("first answer".into()));
        log.items.push(footer());
        let first_len = log.items.len();
        let base_tree = chat_tools::Tree::of(&log.items);
        let base_slots = slots_from(&log.items, &[], &base_tree, 0, &[], None);

        log.items.push(user("second"));
        log.items.push(Item::Ask(chat::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Run rm".into(),
            details: Vec::new(),
            offers: Vec::new(),
            shape: Default::default(),
            answer: None,
        }));
        let tree = chat_tools::Tree::of(&log.items);
        let full = slots_from(&log.items, &[], &tree, 0, &[], None);
        let inc = slots_from(&log.items, &[], &tree, first_len, &base_slots, None);
        assert_eq!(inc, full, "incremental slots_from must mark unanswered Item::Ask as Shown::Hidden like full slots_from");
    }
}


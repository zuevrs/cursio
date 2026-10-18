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
mod rows;
use rows::*;
mod cards;
use cards::*;
mod code_blocks;
pub(crate) use code_blocks::{in_pieces, prose_style};
use code_blocks::*;
mod list_slots;
use list_slots::*;
mod render;
use render::*;
mod view_draft;
mod view_edit;
mod view_find;
mod view_offers;
mod view_hunks;
mod view_strips;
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


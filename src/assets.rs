//! The few icons the window chrome draws, drawn here so the binary does not
//! carry an icon catalogue. The shapes follow the Lucide style: 24 px grid,
//! 2 px round strokes, and some of them are Lucide's own (https://lucide.dev,
//! ISC License, Copyright (c) for portions of Lucide are held by Cole Bemis
//! 2013-2022 as part of Feather (MIT). All other copyright (c) for Lucide are
//! held by Lucide Contributors 2022).
//!
//! The logos of the programs that agents are (`assets/logos`) are another
//! matter: they are other people's, taken from Lobe Icons (MIT), and are shown
//! only to say which program runs where. See `assets/logos/NOTICE`.

use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

macro_rules! icon {
    ($name:literal, $body:literal) => {
        (
            concat!("cursio/", $name, ".svg"),
            concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</svg>"
            ),
        )
    };
}

// The program pictures of `mark::programs` are made with the same frame.
pub(crate) use icon;

/// The logo of a program, filled, from `assets/logos`.
macro_rules! logo {
    ($name:literal) => {
        (concat!("cursio/logo-", $name, ".svg"), include_str!(concat!("../assets/logos/", $name, ".svg")))
    };
}

pub const PLUS: &str = "icons/plus.svg";
pub const CLOSE: &str = "icons/close.svg";
pub const SPLIT_RIGHT: &str = "cursio/split-right.svg";
pub const SPLIT_DOWN: &str = "cursio/split-down.svg";
pub const LAPTOP: &str = "cursio/laptop.svg";
pub const PROMPT: &str = "cursio/prompt.svg";
/// A prompt in a box (Lucide's square-terminal): the pane head's switch to the Terminal, drawn on the grid of the speech bubble that
/// switches to the Thread (the outer 18 points, 2 point strokes) so that the two marks of one button are the same size.
pub const TERMINAL: &str = "cursio/terminal.svg";
pub const SEARCH: &str = "cursio/search.svg";
/// A star, as an outline and filled: the mark of a favourite model in the list of models (`chat_ui::model_stars`).
pub const STAR: &str = "cursio/star.svg";
pub const STAR_FILLED: &str = "cursio/star-filled.svg";
pub const COMMAND: &str = "cursio/command.svg";
pub const BOT: &str = "icons/bot.svg";
pub const ZAP: &str = "cursio/zap.svg";
/// A plug (Lucide's plug): the chip of the strip of tabs that stands for the plugin chips there was no room for, with their count.
pub const PLUG: &str = "cursio/plug.svg";
pub const CHEVRON_UP: &str = "icons/chevron-up.svg";
pub const CHEVRON_DOWN: &str = "icons/chevron-down.svg";
pub const SERVER: &str = "cursio/server.svg";
pub const ALERT: &str = "icons/triangle-alert.svg";
pub const ARC: &str = "cursio/arc.svg";
pub const SWAP: &str = "cursio/swap.svg";
pub const CHECK: &str = "icons/check.svg";
pub const SEND: &str = "icons/arrow-up.svg";
pub const OPEN: &str = "cursio/open.svg";
pub const STOP: &str = "cursio/stop.svg";
pub const UNDO: &str = "icons/undo-2.svg";
pub const SCAN: &str = "cursio/scan.svg";
pub const FOLDER: &str = "icons/folder.svg";
pub const FOLDER_OPEN: &str = "icons/folder-open.svg";
pub const FILE: &str = "cursio/file.svg";
pub const CHEVRON_RIGHT: &str = "icons/chevron-right.svg";
pub const SETTINGS: &str = "cursio/settings.svg";
pub const PENCIL: &str = "cursio/pencil.svg";
pub const PIN: &str = "cursio/pin.svg";
pub const CHAT: &str = "cursio/chat.svg";
pub const EYE: &str = "icons/eye.svg";
pub const MORE: &str = "icons/ellipsis.svg";
/// A dash: what takes one off. The kit's own file, like the ones above that start with `icons/`.
pub const MINUS: &str = "icons/minus.svg";

/// What a tool call is, by its kind in the conversation (see `chat_ui::kind_icon`): the page of a fetch, a thought, any other
/// tool.
pub const GLOBE: &str = "icons/globe.svg";
pub const THINK: &str = "cursio/think.svg";
pub const WRENCH: &str = "cursio/wrench.svg";
/// A filled square: what the send button becomes while the agent is at work, to stop it.
pub const SQUARE: &str = "cursio/square.svg";
/// The panels' own: a play (go back to a session), a branch, and the looks of the files by what they are.
pub const PLAY: &str = "cursio/play.svg";
pub const GIT_BRANCH: &str = "cursio/git-branch.svg";
pub const SQUARE_PEN: &str = "cursio/square-pen.svg";
pub const FILE_CODE: &str = "cursio/file-code.svg";
pub const FILE_TEXT: &str = "cursio/file-text.svg";
pub const FILE_IMAGE: &str = "cursio/file-image.svg";
pub const FILE_CONFIG: &str = "cursio/file-config.svg";
pub const FILE_LOCK: &str = "cursio/file-lock.svg";
/// A padlock, on its own: what says that a project is locked (`workspace/project_lock.rs`), beside its name in the chip and in the sidebar's
/// group, and before the row that locks it. It is the shape that `FILE_LOCK` is (Lucide's lock): the file's name is only where it came from.
pub const LOCK: &str = FILE_LOCK;
/// A page with a grid on it (Lucide's file-spreadsheet): a file of rows and columns, in the Files tree and on the pill that shows a text as a table.
pub const FILE_TABLE: &str = "cursio/file-table.svg";
/// Pages one over the other (Lucide's file-stack): a PDF, in the Files tree.
pub const FILE_PDF: &str = "cursio/file-pdf.svg";
pub const CHEVRONS_UP: &str = "cursio/chevrons-up.svg";
pub const CHEVRONS_DOWN: &str = "cursio/chevrons-down.svg";
/// The Control sign of a key chip (`controls::chord`): the Mac's own sign, U+2303, is a small caret in every font there is, San Francisco's too,
/// and `^⌥C` in a key box reads as a caret and an Option sign (P2-10 of the third audit). A chevron as wide as the signs beside it, a little
/// heavier than the stroke of the set and on the middle of the capitals, is not read as a caret.
pub const CONTROL: &str = "cursio/control.svg";
/// An arrow that turns down and to the right: a message that waits and steers the conversation when the agent is free.
pub const STEER: &str = "cursio/steer.svg";
/// A window with a column down its left side, and with one down its right: the sessions' panel and the files' and changes'.
pub const PANEL_LEFT: &str = "cursio/panel-left.svg";
pub const PANEL_RIGHT: &str = "cursio/panel-right.svg";
/// The layout button of the tabs (Lucide's list and panel-top, which the kit's default set does not carry): a list, one line under the
/// other, is where the button of the strip takes the tabs; a window with a band across its top is where the button of the list takes them
/// back. The list has no frame and the panel has its band, so neither is taken for the Sessions sign (`PANEL_LEFT`) beside it.
pub const LIST: &str = "cursio/list.svg";
pub const PANEL_TOP: &str = "cursio/panel-top.svg";
/// Back, forward and reload: the head of the browser panel (the kit's own).
pub const ARROW_LEFT: &str = "icons/arrow-left.svg";
pub const ARROW_RIGHT: &str = "icons/arrow-right.svg";
pub const RELOAD: &str = "icons/rotate-cw.svg";
/// A pane made as large as its tab, and put back (Lucide's maximize-2 and minimize-2).
pub const MAXIMIZE: &str = "cursio/maximize.svg";
pub const MINIMIZE: &str = "cursio/minimize.svg";
/// A microphone (Lucide's mic): the button of the field that dictates what is said into it.
pub const MIC: &str = "cursio/mic.svg";
/// The Board of what the agents are doing, in the bar (Lucide's square-kanban: the kit's default set has no kanban glyph).
pub const KANBAN: &str = "cursio/kanban.svg";
/// The checkpoints of the turns, in the bar (Lucide's history: a clock hand going back round an arrow).
pub const HISTORY: &str = "cursio/history.svg";
/// The schedules, in the bar (Lucide's calendar-clock: a day with a clock on it).
pub const CALENDAR_CLOCK: &str = "cursio/calendar-clock.svg";
/// What narrows a list to a few (Lucide's filter: a funnel): the menu of agents in the head of the Sessions panel.
pub const FILTER: &str = "cursio/filter.svg";
/// A file to make (Lucide's file-plus): the foot of the Files panel.
pub const FILE_PLUS: &str = "cursio/file-plus.svg";
/// A folder to make (Lucide's folder-plus): the foot of the Files panel.
pub const FOLDER_PLUS: &str = "cursio/folder-plus.svg";
/// A hexagon (Lucide's hexagon): what the head of a pane tells Node, and what runs on it, by (`mark::program_glyph`).
pub const HEXAGON: &str = "cursio/hexagon.svg";
/// A crown (Lucide's crown): the badge of an agent that the person marked as a manager, and the card of it in the Board.
pub const CROWN: &str = "cursio/crown.svg";
/// A box with a lid and a short bar to take it by (drawn here, on the grid of the others, not traced from any set): a session put
/// away, in the hover buttons of its row. The lid is wider than the box, as a lid is.
pub const ARCHIVE: &str = "cursio/archive.svg";
/// The box of `ARCHIVE` with an arrow coming out of it, in place of the bar: what the same button is on a session that is put away already,
/// as the filled pin is for a pin that is on.
pub const UNARCHIVE: &str = "cursio/unarchive.svg";
/// The pin of `PIN` with its head filled in: the outline says "can be pinned" and this one says "is pinned", and one file cannot say
/// both, because the outline's frame says `fill="none"` for everything in it.
pub const PINNED: &str = "cursio/pinned.svg";
/// A pane with a small one in its lower right corner (Lucide's picture-in-picture-2): the pane pops out of the split as a float.
pub const PIP: &str = "cursio/pip.svg";
/// The same with an arrow that goes back into the split (Lucide's picture-in-picture): the float goes back where it came from.
pub const PIP_BACK: &str = "cursio/pip-back.svg";
/// A clipboard with an arrow into it (Lucide's clipboard-paste): the line that pastes.
pub const PASTE: &str = "cursio/paste.svg";
/// Two stacked sheets (Lucide's copy): the line that copies a selection.
pub const COPY: &str = "cursio/copy.svg";
/// An eraser (Lucide's eraser): the line that clears the screen and the scrollback.
pub const ERASER: &str = "cursio/eraser.svg";
/// Nothing drawn, in the place of an icon: a menu in which some lines have a picture keeps the words of the others under theirs.
pub const BLANK: &str = "cursio/blank.svg";
/// A bin (Lucide's trash-2): the small button on the row of a custom look in the picker of looks, which deletes the look's file.
pub const TRASH: &str = "cursio/trash.svg";
/// A bell with a stroke through it (Lucide's bell-off): a tab that is muted, in its menu and on its chip or row (`workspace/tab_mute.rs`).
pub const BELL_OFF: &str = "cursio/bell-off.svg";

const ICONS: &[(&str, &str)] = &[
    icon!(
        "crown",
        r#"<path d="M11.562 3.266a.5.5 0 0 1 .876 0L15.39 8.87a1 1 0 0 0 1.516.294L21.183 5.5a.5.5 0 0 1 .798.519l-2.834 10.246a1 1 0 0 1-.956.734H5.81a1 1 0 0 1-.957-.734L2.02 6.02a.5.5 0 0 1 .798-.519l4.276 3.664a1 1 0 0 0 1.516-.294z"/><path d="M5 21h14"/>"#
    ),
    icon!(
        "hexagon",
        r#"<path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/>"#
    ),
    icon!("filter", r#"<polygon points="22 3 2 3 10 12.46 10 19 14 21 14 12.46 22 3"/>"#),
    icon!(
        "file-plus",
        r#"<path d="M14.5 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7.5L14.5 2z"/><path d="M14 2v6h6"/><path d="M12 18v-6"/><path d="M9 15h6"/>"#
    ),
    icon!(
        "folder-plus",
        r#"<path d="M12 10v6"/><path d="M9 13h6"/><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#
    ),
    icon!(
        "kanban",
        r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M8 7v7"/><path d="M12 7v4"/><path d="M16 7v9"/>"#
    ),
    icon!(
        "history",
        r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>"#
    ),
    icon!(
        "calendar-clock",
        r#"<path d="M16 14v2.2l1.6 1"/><path d="M16 2v4"/><path d="M21 7.5V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h3.5"/><path d="M3 10h5"/><path d="M8 2v4"/><circle cx="16" cy="16" r="6"/>"#
    ),
    icon!(
        "mic",
        r#"<path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" x2="12" y1="19" y2="22"/>"#
    ),
    icon!("maximize", r#"<polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" x2="14" y1="3" y2="10"/><line x1="3" x2="10" y1="21" y2="14"/>"#),
    icon!("minimize", r#"<polyline points="4 14 10 14 10 20"/><polyline points="20 10 14 10 14 4"/><line x1="14" x2="21" y1="10" y2="3"/><line x1="3" x2="10" y1="21" y2="14"/>"#),
    icon!("square", r#"<rect width="12" height="12" x="6" y="6" rx="2.5" fill="currentColor"/>"#),
    // A bulb: a thought.
    icon!(
        "think",
        r#"<path d="M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5"/><path d="M9 18h6"/><path d="M10 22h4"/>"#
    ),
    // A wrench: a tool of no kind in particular.
    icon!(
        "wrench",
        r#"<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/>"#
    ),
    // Layers: several calls that are told as one.
    icon!(
        "stack",
        r#"<path d="M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z"/><path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65"/><path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65"/>"#
    ),
    // A speech bubble: the conversation, as against the screen.
    icon!("chat", r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#),
    // A paper clip: a file that goes along.
    icon!(
        "clip",
        r#"<path d="m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"/>"#
    ),
    // Four corners: a frame to be drawn round part of the screen.
    icon!(
        "scan",
        r#"<path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/><circle cx="12" cy="12" r="2.5"/>"#
    ),
    icon!(
        "file",
        r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>"#
    ),
    // A gear: the settings.
    icon!(
        "settings",
        r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#
    ),
    // A pencil: to name something.
    icon!(
        "pencil",
        r#"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>"#
    ),
    icon!(
        "split-right",
        r#"<rect width="18" height="18" x="3" y="3" rx="3"/><path d="M12 3v18"/>"#
    ),
    icon!(
        "split-down",
        r#"<rect width="18" height="18" x="3" y="3" rx="3"/><path d="M3 12h18"/>"#
    ),
    icon!(
        "laptop",
        r#"<rect width="14" height="10" x="5" y="5" rx="2"/><path d="M2.5 19h19"/>"#
    ),
    icon!("prompt", r#"<path d="m5 8 5 4-5 4"/><path d="M13 17h6"/>"#),
    icon!("terminal", r#"<path d="m7 11 2-2-2-2"/><path d="M11 13h4"/><rect width="18" height="18" x="3" y="3" rx="2" ry="2"/>"#),
    icon!("search", r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#),
    icon!("star", r#"<path d="m12 2.5 2.9 6.2 6.6.8-4.9 4.6 1.3 6.7L12 17.5l-5.9 3.3 1.3-6.7L2.5 9.5l6.6-.8z"/>"#),
    icon!("star-filled", r#"<path fill="currentColor" d="m12 2.5 2.9 6.2 6.6.8-4.9 4.6 1.3 6.7L12 17.5l-5.9 3.3 1.3-6.7L2.5 9.5l6.6-.8z"/>"#),
    icon!(
        "command",
        r#"<path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3"/>"#
    ),
    icon!(
        "zap",
        r#"<path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"/>"#
    ),
    icon!(
        "plug",
        r#"<path d="M12 22v-5"/><path d="M9 8V2"/><path d="M15 8V2"/><path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"/>"#
    ),
    icon!(
        "pin",
        r#"<path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>"#
    ),
    icon!(
        "server",
        r#"<rect width="20" height="8" x="2" y="2" rx="2" ry="2"/><rect width="20" height="8" x="2" y="14" rx="2" ry="2"/><path d="M6 6h.01"/><path d="M6 18h.01"/>"#
    ),
    icon!(
        "swap",
        r#"<path d="M8 3 4 7l4 4"/><path d="M4 7h16"/><path d="m16 21 4-4-4-4"/><path d="M20 17H4"/>"#
    ),
    icon!("open", r#"<path d="M7 7h10v10"/><path d="M7 17 17 7"/>"#),
    icon!("stop", r#"<rect width="12" height="12" x="6" y="6" rx="2.5"/>"#),
    // A third of a ring, which turns round a circle of 36 points: an agent
    // at work.
    (
        "cursio/arc.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="36" height="36" viewBox="0 0 36 36" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M18 2A16 16 0 0 1 31.86 26"/></svg>"#,
    ),
    // The pictures a mark can have (Lucide).
    icon!(
        "mark-bot",
        r#"<path d="M12 8V4H8"/><rect width="16" height="12" x="4" y="8" rx="2"/><path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>"#
    ),
    icon!(
        "mark-sparkles",
        r#"<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z"/><path d="M20 2v4"/><path d="M22 4h-4"/><circle cx="4" cy="20" r="2"/>"#
    ),
    icon!(
        "mark-brain",
        r#"<path d="M12 18V5"/><path d="M15 13a4.17 4.17 0 0 1-3-4 4.17 4.17 0 0 1-3 4"/><path d="M17.598 6.5A3 3 0 1 0 12 5a3 3 0 1 0-5.598 1.5"/><path d="M17.997 5.125a4 4 0 0 1 2.526 5.77"/><path d="M18 18a4 4 0 0 0 2-7.464"/><path d="M19.967 17.483A4 4 0 1 1 12 18a4 4 0 1 1-7.967-.517"/><path d="M6 18a4 4 0 0 1-2-7.464"/><path d="M6.003 5.125a4 4 0 0 0-2.526 5.77"/>"#
    ),
    icon!(
        "mark-cpu",
        r#"<path d="M12 20v2"/><path d="M12 2v2"/><path d="M17 20v2"/><path d="M17 2v2"/><path d="M2 12h2"/><path d="M2 17h2"/><path d="M2 7h2"/><path d="M20 12h2"/><path d="M20 17h2"/><path d="M20 7h2"/><path d="M7 20v2"/><path d="M7 2v2"/><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="8" y="8" width="8" height="8" rx="1"/>"#
    ),
    icon!(
        "mark-zap",
        r#"<path d="M15.914 4a1.5 1.5 0 00-2.474-1.561l-9 9A1.5 1.5 0 005.5 14h4.002a.5.5 0 01.471.666L8.086 20a1.5 1.5 0 002.475 1.56l9-9A1.5 1.5 0 0018.5 10h-3.997a.5.5 0 01-.472-.667z"/>"#
    ),
    icon!(
        "mark-flame",
        r#"<path d="M12 3q1 4 4 6.5t3 5.5a1 1 0 0 1-14 0 5 5 0 0 1 1-3 1 1 0 0 0 5 0c0-2-1.5-3-1.5-5q0-2 2.5-4"/>"#
    ),
    icon!(
        "mark-rocket",
        r#"<path d="M12 15v5s3.03-.55 4-2c1.08-1.62 0-5 0-5"/><path d="M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09"/><path d="M9 12a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.4 22.4 0 0 1-4 2z"/><path d="M9 12H4s.55-3.03 2-4c1.62-1.08 5 .05 5 .05"/>"#
    ),
    icon!(
        "mark-bug",
        r#"<path d="M12 20v-9"/><path d="M14 7a4 4 0 0 1 4 4v3a6 6 0 0 1-12 0v-3a4 4 0 0 1 4-4z"/><path d="M14.12 3.88 16 2"/><path d="M21 21a4 4 0 0 0-3.81-4"/><path d="M21 5a4 4 0 0 1-3.55 3.97"/><path d="M22 13h-4"/><path d="M3 21a4 4 0 0 1 3.81-4"/><path d="M3 5a4 4 0 0 0 3.55 3.97"/><path d="M6 13H2"/><path d="m8 2 1.88 1.88"/><path d="M9 7.13V6a3 3 0 1 1 6 0v1.13"/>"#
    ),
    icon!(
        "mark-branch",
        r#"<path d="M15 6a9 9 0 0 0-9 9V3"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/>"#
    ),
    icon!(
        "mark-database",
        r#"<ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 5V19A9 3 0 0 0 21 19V5"/><path d="M3 12A9 3 0 0 0 21 12"/>"#
    ),
    icon!(
        "mark-shield",
        r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/>"#
    ),
    icon!(
        "mark-flask",
        r#"<path d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2"/><path d="M6.453 15h11.094"/><path d="M8.5 2h7"/>"#
    ),
    icon!(
        "mark-star",
        r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z"/>"#
    ),
    icon!(
        "mark-heart",
        r#"<path d="M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5"/>"#
    ),
    icon!(
        "mark-ghost",
        r#"<path d="M15 10v1"/><path d="M7.528 20.472a1.6 1.6 0 012.277 0l1.057 1.056a1.6 1.6 0 002.276 0l1.057-1.056a1.6 1.6 0 012.277 0l1.114 1.114a1.4 1.4 0 002.414-1V10a8 8 0 00-16 0v10.586a1.4 1.4 0 002.414 1z"/><path d="M9 10v1"/>"#
    ),
    // A play: go back to it.
    icon!("play", r#"<polygon points="6 3 20 12 6 21 6 3"/>"#),
    // A branch of git.
    icon!(
        "git-branch",
        r#"<line x1="6" x2="6" y1="3" y2="15"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/>"#
    ),
    // A page with code in it.
    icon!(
        "file-code",
        r#"<path d="M10 12.5 8 15l2 2.5"/><path d="m14 12.5 2 2.5-2 2.5"/><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6"/>"#
    ),
    // A page with lines of words.
    icon!(
        "file-text",
        r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>"#
    ),
    // A picture.
    icon!(
        "file-image",
        r#"<rect width="18" height="18" x="3" y="3" rx="2" ry="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/>"#
    ),
    // Braces: a file of settings or of data.
    icon!(
        "file-config",
        r#"<path d="M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2 2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1"/><path d="M16 21h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1"/>"#
    ),
    // A padlock: a file that tools lock the versions in.
    icon!(
        "file-lock",
        r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#
    ),
    // A page with a grid on it: a file of rows and columns.
    icon!(
        "file-table",
        r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M8 13h2"/><path d="M14 13h2"/><path d="M8 17h2"/><path d="M14 17h2"/>"#
    ),
    // Pages one over the other: a PDF.
    icon!(
        "file-pdf",
        r#"<path d="M11 21a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1"/><path d="M16 16a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1"/><path d="M21 6a2 2 0 0 0-.586-1.414l-2-2A2 2 0 0 0 17 2h-3a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h6a1 1 0 0 0 1-1z"/>"#
    ),
    // Two chevrons up or down: fold or unfold all of a list.
    icon!("chevrons-up", r#"<path d="m17 11-5-5-5 5"/><path d="m17 18-5-5-5 5"/>"#),
    icon!("chevrons-down", r#"<path d="m7 6 5 5 5-5"/><path d="m7 13 5 5 5-5"/>"#),
    // A chevron up, wide and a little heavy: the Control sign of a key chip, on the middle of the capitals beside it (drawn at 14 points its
    // legs are 1.5 points thick and it is 10.5 wide, as wide as the Option sign).
    icon!("control", r#"<path stroke-width="2.6" d="M3 15.5l9-9 9 9"/>"#),

    // An arrow that turns down and to the right (Lucide's corner-down-right): what steers a conversation.
    icon!("steer", r#"<path d="m15 10 5 5-5 5"/><path d="M4 4v7a4 4 0 0 0 4 4h12"/>"#),
    // A window with a column down its left side, and one down its right: the panels beside the panes (Lucide's panel-left
    // and panel-right).
    icon!("panel-left", r#"<rect width="18" height="18" x="3" y="3" rx="3"/><path d="M9.5 3v18"/>"#),
    icon!("panel-right", r#"<rect width="18" height="18" x="3" y="3" rx="3"/><path d="M14.5 3v18"/>"#),
    // Three lines, each with a dot before it (Lucide's list), and a window with a band across the top (Lucide's panel-top, on the
    // frame of the panel signs above, its band at 9.5 as theirs are): the layout button of the tabs, in the strip and in the list.
    icon!(
        "list",
        r#"<path d="M3 5h.01"/><path d="M3 12h.01"/><path d="M3 19h.01"/><path d="M8 5h13"/><path d="M8 12h13"/><path d="M8 19h13"/>"#
    ),
    icon!("panel-top", r#"<rect width="18" height="18" x="3" y="3" rx="3"/><path d="M3 9.5h18"/>"#),
    // A pen on a square (Lucide's square-pen): a new task in the bar.
    icon!(
        "square-pen",
        r#"<path d="M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z"/>"#
    ),
    // A lid over a box, with a bar to take it by: a session put away. Drawn here: the lid is 18 wide, the box 14, the bar 4.
    icon!(
        "archive",
        r#"<rect width="18" height="5" x="3" y="4" rx="1.5"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9"/><path d="M10 13h4"/>"#
    ),
    // The box of "archive" with the bar left out and an arrow up out of it: a session that is put away, to take out again.
    icon!(
        "unarchive",
        r#"<rect width="18" height="5" x="3" y="4" rx="1.5"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9"/><path d="m9.5 15.5 2.5-2.5 2.5 2.5"/><path d="M12 13v5"/>"#
    ),
    // The pin of "pin", its head filled: a session that is pinned. The stem stays a stroke.
    icon!(
        "pinned",
        r#"<path d="M12 17v5"/><path fill="currentColor" d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>"#
    ),
    // Lucide's picture-in-picture-2: the pane's own frame with the float's small one in its corner.
    icon!("pip", r#"<path d="M21 9V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v10c0 1.1.9 2 2 2h4"/><rect width="10" height="7" x="12" y="13" rx="2"/>"#),
    // Lucide's picture-in-picture: the frame with an arrow back into it.
    icon!(
        "pip-back",
        r#"<path d="M2 10h6V4"/><path d="m2 4 6 6"/><path d="M21 10V7a2 2 0 0 0-2-2h-7"/><path d="M3 14v2a2 2 0 0 0 2 2h3"/><rect x="12" y="14" width="10" height="7" rx="1"/>"#
    ),
    // Lucide's clipboard-paste.
    icon!(
        "paste",
        r#"<path d="M11 14h10"/><path d="M16 4h2a2 2 0 0 1 2 2v1.344"/><path d="m17 18 4-4-4-4"/><path d="M8 4H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 1.793-1.113"/><rect x="8" y="2" width="8" height="4" rx="1"/>"#
    ),
    // Lucide's copy.
    icon!("copy", r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#),
    // Lucide's eraser.
    icon!(
        "eraser",
        r#"<path d="M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21"/><path d="m5.082 11.09 8.828 8.828"/>"#
    ),
    // Nothing: the frame of an icon with no shape in it (see `BLANK`).
    icon!("blank", ""),
    // Lucide's trash-2: what takes a custom look away in the picker of looks (see `TRASH`).
    icon!(
        "trash",
        r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/>"#
    ),
    // Lucide's bell-off: a tab that is muted (see `BELL_OFF`).
    icon!(
        "bell-off",
        r#"<path d="M8.7 3A6 6 0 0 1 18 8a21.3 21.3 0 0 0 .6 5"/><path d="M17 17H3s3-2 3-9a4.67 4.67 0 0 1 .3-1.7"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/><path d="m2 2 20 20"/>"#
    ),
];

/// What the programs that agents are look like, to tell them apart by.
const LOGOS: &[(&str, &str)] = &[
    logo!("claude"),
    logo!("codex"),
    logo!("gemini"),
    logo!("grok"),
    logo!("cursor"),
    logo!("deepseek"),
    logo!("opencode"),
    logo!("copilot"),
    logo!("qwen"),
    logo!("kimi"),
    logo!("goose"),
    logo!("amp"),
    logo!("cline"),
    logo!("devin"),
    logo!("junie"),
    logo!("openhands"),
    logo!("mistral"),
    logo!("trae"),
    // pi and omp are not in Lobe Icons: each is the project's own mark (see `assets/logos/NOTICE`).
    logo!("pi"),
    logo!("omp"),
];

/// A ring of 24 points that is `percent` full, clockwise from the top, as a plan is that has come so far: the track is faint, the
/// arc is in the colour of the text it stands by. It is made when it is asked for (`cursio/ring-50.svg`), so that no more than
/// the fractions that are used are ever made.
fn ring(percent: u32) -> String {
    let whole = 2.0 * std::f32::consts::PI * 9.0;
    let arc = whole * percent.min(100) as f32 / 100.0;
    let filled = if percent == 0 {
        String::new()
    } else {
        format!(r#"<circle cx="12" cy="12" r="9" stroke-dasharray="{arc:.2} {whole:.2}" transform="rotate(-90 12 12)"/>"#)
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round"><circle cx="12" cy="12" r="9" stroke-opacity="0.28"/>{filled}</svg>"#
    )
}

/// The fraction of a ring that a path asks for, when it is the path of one.
fn ring_of(path: &str) -> Option<u32> {
    path.strip_prefix("cursio/ring-")?.strip_suffix(".svg")?.parse().ok()
}

/// Our icons first, the component library's defaults for anything else.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(percent) = ring_of(path) {
            return Ok(Some(Cow::Owned(ring(percent).into_bytes())));
        }
        if let Some((_, svg)) = ICONS.iter().chain(LOGOS).chain(crate::mark::programs::ICONS).find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(svg.as_bytes())));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<SharedString> = ICONS
            .iter()
            .chain(LOGOS)
            .chain(crate::mark::programs::ICONS)
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect();
        names.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_is_made_as_full_as_its_path_says() {
        assert_eq!(ring_of("cursio/ring-45.svg"), Some(45));
        assert_eq!(ring_of("cursio/ring-.svg"), None);
        assert_eq!(ring_of("cursio/arc.svg"), None);
        let empty = ring(0);
        assert!(empty.contains("stroke-opacity") && !empty.contains("stroke-dasharray"), "nothing is drawn over the track");
        let half = ring(50);
        assert!(half.contains("stroke-dasharray=\"28.27 56.55\""), "{half}");
        // Past the end it is all there, not more.
        assert_eq!(ring(100), ring(400));
        let loaded = Assets.load("cursio/ring-100.svg").unwrap().expect("a ring is loaded by its path");
        assert!(std::str::from_utf8(&loaded).unwrap().starts_with("<svg"));
    }

    /// One family: what is drawn here and what the kit brings are Lucide's outlines, on the 24 grid, in a stroke of 2 with round
    /// ends, so that at one size they weigh the same. What is not says why: the spinner (a circle of 36, a little heavier because
    /// it turns) and the rings of a plan (heavy, because they are drawn small); the filled stop is a shape inside the same frame;
    /// and the logos of the programs are other people's marks, drawn filled, and not icons of the window.
    #[test]
    fn the_icons_are_one_family_of_outlines_on_the_24_grid_in_a_stroke_of_two() {
        for (name, svg) in ICONS {
            if *name == ARC {
                assert!(svg.contains(r#"viewBox="0 0 36 36""#) && svg.contains(r#"stroke-width="2.4""#), "the spinner is as it was said");
                continue;
            }
            assert!(svg.contains(r#"viewBox="0 0 24 24""#), "{name} is not on the 24 grid");
            assert!(svg.contains(r#"fill="none""#) && svg.contains(r#"stroke-width="2""#), "{name} is not an outline of stroke 2");
            assert!(svg.contains(r#"stroke-linecap="round""#) && svg.contains(r#"stroke-linejoin="round""#), "{name} has square ends");
        }
        let square = ICONS.iter().find(|(name, _)| *name == SQUARE).expect("the stop").1;
        assert!(square.contains(r#"fill="currentColor""#), "the stop is a filled square");
        // The kit's own files, that the window draws, are the same family: Lucide's, at the same weight.
        for path in [PLUS, CLOSE, BOT, CHEVRON_UP, CHEVRON_DOWN, ALERT, CHECK, SEND, UNDO, FOLDER, FOLDER_OPEN, CHEVRON_RIGHT, EYE, MORE, GLOBE, MINUS, ARROW_LEFT, ARROW_RIGHT, RELOAD] {
            let svg = Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not in the kit's set"));
            let svg = std::str::from_utf8(&svg).unwrap();
            assert!(svg.contains(r#"stroke-width="2""#) && svg.contains(r#"fill="none""#), "{path} is not an outline of stroke 2");
        }
    }

    #[test]
    fn the_icons_that_are_the_kits_own_are_found_by_their_paths() {
        // They were drawn here once, shape for shape the same; now the kit's file is the one that is drawn.
        for path in [PLUS, CLOSE, BOT, CHEVRON_UP, CHEVRON_DOWN, ALERT, CHECK, SEND, UNDO, FOLDER, FOLDER_OPEN, CHEVRON_RIGHT, EYE, MORE, GLOBE, MINUS] {
            assert!(path.starts_with("icons/"), "{path}");
            let svg = Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not in the kit's set"));
            let svg = std::str::from_utf8(&svg).unwrap().to_string();
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{path}");
        }
    }

    #[test]
    fn the_icons_of_zooming_a_pane_are_there() {
        for path in [MAXIMIZE, MINIMIZE] {
            let svg = Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not drawn"));
            assert!(std::str::from_utf8(&svg).unwrap().contains("stroke=\"currentColor\""), "{path}");
        }
    }

    #[test]
    fn the_icons_of_the_float_and_of_the_pane_menu_are_drawn_here_on_the_grid_of_the_rest() {
        for path in [PIP, PIP_BACK, PASTE, COPY, ERASER] {
            assert!(path.starts_with("cursio/"), "{path} is drawn here, not the kit's");
            let svg = Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not drawn"));
            let svg = std::str::from_utf8(&svg).unwrap();
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\"") && svg.contains("stroke-width=\"2\""), "{path}: {svg}");
        }
    }

    #[test]
    fn the_folded_plugin_chips_have_a_plug_to_stand_for_them() {
        let svg = Assets.load(PLUG).unwrap().unwrap_or_else(|| panic!("{PLUG} is not drawn"));
        let svg = std::str::from_utf8(&svg).unwrap();
        assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{svg}");
    }

    #[test]
    fn the_icons_that_say_what_a_tool_is_are_there() {
        for path in [GLOBE, THINK, WRENCH, PROMPT, FILE, PENCIL, SEARCH, PLAY, GIT_BRANCH, FILE_CODE, FILE_TEXT, FILE_IMAGE, FILE_CONFIG, FILE_LOCK, CHEVRONS_UP, CHEVRONS_DOWN, HEXAGON] {
            assert!(Assets.load(path).unwrap().is_some(), "{path}");
        }
    }

    #[test]
    fn the_board_has_a_picture_of_its_own_and_not_the_kits_four_panels() {
        // The kit's default set has no kanban glyph, so it is drawn here.
        assert!(KANBAN.starts_with("cursio/"), "{KANBAN} is drawn here, not the kit's");
        let svg = Assets.load(KANBAN).unwrap().unwrap_or_else(|| panic!("{KANBAN} is not drawn"));
        let svg = std::str::from_utf8(&svg).unwrap();
        assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{svg}");
        // Three columns of cards in a frame: what a kanban is.
        assert!(svg.contains("<rect") && svg.matches("<path d=\"M").count() == 3, "{svg}");
        assert_ne!(Assets.load(KANBAN).unwrap(), Assets.load("icons/layout-dashboard.svg").unwrap());
    }

    #[test]
    fn the_new_task_pen_on_a_square_is_drawn_here_and_is_not_the_pencil() {
        // The kit's default set has no square-pen glyph, so it is drawn here.
        assert!(SQUARE_PEN.starts_with("cursio/"), "{SQUARE_PEN} is drawn here, not the kit's");
        let svg = Assets.load(SQUARE_PEN).unwrap().unwrap_or_else(|| panic!("{SQUARE_PEN} is not drawn"));
        let svg = std::str::from_utf8(&svg).unwrap();
        assert!(
            svg.contains("fill=\"none\"")
                && svg.contains("stroke=\"currentColor\"")
                && svg.contains("stroke-width=\"2\"")
                && svg.contains("viewBox=\"0 0 24 24\""),
            "{svg}"
        );
        // A square with an open corner and a pen across it: two paths, and not the bare pencil.
        assert_eq!(svg.matches("<path d=\"M").count(), 2, "{svg}");
        assert_ne!(Assets.load(SQUARE_PEN).unwrap(), Assets.load(PENCIL).unwrap());
    }

    #[test]
    fn the_checkpoints_and_the_schedules_have_pictures_of_their_own_that_are_drawn_like_the_rest() {
        // Neither is in the kit's default set, so both are drawn here, as strokes in the colour of the text.
        for path in [HISTORY, CALENDAR_CLOCK] {
            assert!(path.starts_with("cursio/"), "{path} is drawn here, not the kit's");
            let svg = Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not drawn"));
            let svg = std::str::from_utf8(&svg).unwrap();
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{svg}");
        }
        assert_ne!(Assets.load(HISTORY).unwrap(), Assets.load(CALENDAR_CLOCK).unwrap());
        // A hand that goes back round an arrow, and a day with a clock on it.
        assert!(std::str::from_utf8(&Assets.load(HISTORY).unwrap().unwrap()).unwrap().contains("M12 7v5l4 2"));
        assert!(std::str::from_utf8(&Assets.load(CALENDAR_CLOCK).unwrap().unwrap()).unwrap().contains("<circle cx=\"16\" cy=\"16\" r=\"6\"/>"));
    }

    #[test]
    fn the_archive_box_and_the_filled_pin_are_drawn_here_like_the_rest_and_the_filled_pin_is_the_pin() {
        let svg_of = |path: &str| std::str::from_utf8(&Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not drawn"))).unwrap().to_string();
        for path in [ARCHIVE, UNARCHIVE, PINNED] {
            assert!(path.starts_with("cursio/"), "{path} is drawn here, not the kit's");
            let svg = svg_of(path);
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\"") && svg.contains("stroke-width=\"2\""), "{svg}");
            assert!(ICONS.iter().any(|(name, _)| *name == path), "{path} is in the list that the family test reads");
        }
        // The box that a session in the fold is taken out of: the same lid and box, and an arrow (two strokes) where the bar was.
        let (archive, unarchive) = (svg_of(ARCHIVE), svg_of(UNARCHIVE));
        assert_ne!(archive, unarchive);
        assert_eq!((unarchive.matches("<rect").count(), unarchive.matches("<path").count()), (1, 3), "{unarchive}");
        assert!(!unarchive.contains("fill=\"currentColor\""), "the arrow and the box are outlines");
        // A lid, the box under it and a bar: a rectangle and two strokes; and not a copy of the pin, the plus or the box of any other glyph.
        assert_eq!((archive.matches("<rect").count(), archive.matches("<path").count()), (1, 2), "{archive}");
        assert!(!archive.contains("fill=\"currentColor\""), "the box is an outline");
        // The pin that is pinned is the pin: the same body, filled; and the one that can be pinned is the outline.
        let (pin, pinned) = (svg_of(PIN), svg_of(PINNED));
        assert_ne!(pin, pinned);
        assert!(pinned.contains("fill=\"currentColor\"") && !pin.contains("fill=\"currentColor\""));
        let body = |svg: &str| svg.split("<path d=\"").chain(svg.split("<path fill=\"currentColor\" d=\"")).filter_map(|part| part.split('"').next()).find(|d| d.len() > 40).map(str::to_string);
        assert_eq!(body(&pin), body(&pinned), "the same shape in both");
        assert!(body(&pin).is_some());
    }

    #[test]
    fn the_icons_of_the_browser_panels_head_are_the_kits() {
        for path in [ARROW_LEFT, ARROW_RIGHT, RELOAD] {
            assert!(Assets.load(path).unwrap().is_some(), "{path}");
        }
    }
}

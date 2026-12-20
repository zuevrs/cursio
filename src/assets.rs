//! The icons the window draws: one family, the free Stroke Rounded set of Hugeicons (https://hugeicons.com, the package
//! `@hugeicons/core-free-icons` 4.4.0, MIT licence, Copyright (c) Hugeicons; the text is `assets/icons/LICENSE`), as MonoCode draws its own.
//!
//! Each icon is a file of `assets/icons/`: an SVG on the 24 grid whose root says only that the outline is the ink and that its ends are
//! round, and whose shapes say nothing of a stroke. The weight is not in the files: `framed` puts the one width of the family,
//! `ICON_STROKE`, on the root when a picture is asked for, so one number decides how heavy every icon of the window is. A shape that the
//! set does not have is drawn by hand on the same grid, and `assets/icons/SOURCES.tsv` says for each file which it is (the set's own, the
//! copy of it that MonoCode ships, or drawn here); the lints in `assets/lint_tests.rs` keep the files plain (shapes only, no colour of their
//! own) and every file and every constant paired.
//!
//! The kit's own widgets (the check of a menu, the cross of a sheet) ask for their icons by the kit's paths (`icons/check.svg`, Lucide, from
//! `gpui-kit-assets`): `KIT` answers the ones that Cursio has a picture of with Cursio's, so that the window is one family, and the rest
//! are the kit's own as they came.
//!
//! The logos of the programs that agents are (`assets/logos`) are another matter: they are other people's, taken from Lobe Icons (MIT), and
//! are shown only to say which program runs where. See `assets/logos/NOTICE`.

use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub(crate) mod file_icons;
pub(crate) mod sheet;
#[cfg(test)]
mod lint_tests;

/// The weight of every outline icon of the window, in units of the 24 grid. The files say no width of their own: `framed` puts this one on the
/// root when a picture is asked for (the Control sign, `CONTROL`, names a heavier one on its path and keeps it). The set's own weight is 1.5,
/// MonoCode draws it at 1.75, and the Lucide icons that were here were drawn at 2. It was chosen by pictures (build136): the window's own places
/// (the bar, the pane head, the rail, the tab list, the menus, the settings) drawn at 1.5, 1.75 and 2.0 on a screen of 2 pixels to the point and
/// set beside the old window's, and the sheet of every icon at 12, 14 and 16 points. Where a picture changes, its ink is 0.75, 0.86 and 0.97 of
/// the old window's at those three. 1.5 is a hairline at 12 points (0.75 of a point) beside 13 to 15 point text; 2.0 is as heavy as the old pictures
/// although these shapes fill about a tenth more of the grid, and it closes the middle of a dense one (a server, a gear, a calendar with a clock)
/// at 12 points; 1.75 neither thins nor closes. A weight for the 12 point size alone would need a path for each size at every call, so there is none.
pub const ICON_STROKE: f32 = 1.75;

/// An icon of the set: its path in the window and the text of its file, which is not yet framed.
macro_rules! icon_file {
    ($name:literal) => {
        (concat!("cursio/", $name, ".svg"), include_str!(concat!("../assets/icons/", $name, ".svg")))
    };
}

/// The logo of a program, filled, from `assets/logos`.
macro_rules! logo {
    ($name:literal) => {
        (concat!("cursio/logo-", $name, ".svg"), include_str!(concat!("../assets/logos/", $name, ".svg")))
    };
}

pub const PLUS: &str = "cursio/plus.svg";
pub const CLOSE: &str = "cursio/close.svg";
pub const SPLIT_RIGHT: &str = "cursio/split-right.svg";
pub const SPLIT_DOWN: &str = "cursio/split-down.svg";
pub const LAPTOP: &str = "cursio/laptop.svg";
/// A monitor on its stand: what this computer is when it has no battery, and one of the pictures that a computer may be given (`computer_looks`).
pub const DESKTOP: &str = "cursio/desktop.svg";
pub const PROMPT: &str = "cursio/prompt.svg";
/// A prompt in a box: the pane head's switch to the Terminal. Its twin is `CHAT`, the speech bubble that switches to the Thread; the set draws
/// the box 18 points across and the bubble 20, and the two are never shown together, one at a time in the same place.
pub const TERMINAL: &str = "cursio/terminal.svg";
pub const SEARCH: &str = "cursio/search.svg";
/// A star, as an outline and filled: the mark of a favourite model in the list of models (`chat_ui::model_stars`).
pub const STAR: &str = "cursio/star.svg";
pub const STAR_FILLED: &str = "cursio/star-filled.svg";
pub const COMMAND: &str = "cursio/command.svg";
pub const BOT: &str = "cursio/bot.svg";
pub const ZAP: &str = "cursio/zap.svg";
/// A plug: the chip of the strip of tabs that stands for the plugin chips there was no room for, with their count.
pub const PLUG: &str = "cursio/plug.svg";
pub const CHEVRON_UP: &str = "cursio/chevron-up.svg";
pub const CHEVRON_DOWN: &str = "cursio/chevron-down.svg";
pub const SERVER: &str = "cursio/server.svg";
pub const ALERT: &str = "cursio/alert.svg";
pub const ARC: &str = "cursio/arc.svg";
pub const SWAP: &str = "cursio/swap.svg";
pub const CHECK: &str = "cursio/check.svg";
pub const SEND: &str = "cursio/send.svg";
pub const OPEN: &str = "cursio/open.svg";
pub const STOP: &str = "cursio/stop.svg";
pub const UNDO: &str = "cursio/undo.svg";
/// The two thumbs that a person gives a finding of a review: this helped, this did not (`workspace::peek::finding_view`).
pub const THUMBS_UP: &str = "cursio/thumbs-up.svg";
pub const THUMBS_DOWN: &str = "cursio/thumbs-down.svg";
pub const SCAN: &str = "cursio/scan.svg";
/// A pointer arrow where the fourth corner of a frame would be: the Annotate button of the browser, which points at an element of the page and
/// sends it to the Thread as a numbered chip (`browser::annotate`), and the chip itself. Drawn by hand on the grid, beside `SCAN` (Inspect).
pub const ANNOTATE: &str = "cursio/annotate.svg";
pub const FOLDER: &str = "cursio/folder.svg";
pub const FOLDER_OPEN: &str = "cursio/folder-open.svg";
pub const FILE: &str = "cursio/file.svg";
pub const CHEVRON_RIGHT: &str = "cursio/chevron-right.svg";
/// The half of the capsule of Back and Forward that goes back (`workspace/nav_buttons.rs`, b4145): `CHEVRON_RIGHT` turned to the other side, drawn by hand on the grid.
pub const CHEVRON_LEFT: &str = "cursio/chevron-left.svg";
pub const SETTINGS: &str = "cursio/settings.svg";
pub const PENCIL: &str = "cursio/pencil.svg";
pub const PIN: &str = "cursio/pin.svg";
/// A raised hand, palm out: the state of an agent that waits for you, in the Notifications grid (`settings_ui::notify_grid`). Drawn on the grid by hand: no file of the free set is a hand.
pub const HAND: &str = "cursio/hand.svg";
pub const CHAT: &str = "cursio/chat.svg";
pub const EYE: &str = "cursio/eye.svg";
/// A shield: the button of the fixed row of the first menu that says how freely the agent acts (`chat_ui::model_menu::foot_row`). It is the file of the mark that a pane may be given (`mark::GLYPHS`).
pub const SHIELD: &str = "cursio/mark-shield.svg";
pub const MORE: &str = "cursio/more.svg";
/// A dash: what takes one off.
pub const MINUS: &str = "cursio/minus.svg";

/// The page of a fetch, a thought and any other tool: what a call is by its kind in the lists of the plugins and of a TSP session (the rows of a Thread have no picture of
/// their kind since b2486).
pub const GLOBE: &str = "cursio/globe.svg";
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
/// group, and before the row that locks it. It is the shape that `FILE_LOCK` is: the file's name is only where it came from.
pub const LOCK: &str = FILE_LOCK;
/// The same padlock with its shackle lifted on one side: the mode that asks about nothing (`vendors::mode_look::ModeKind::FullAccess`), drawn by hand on the grid of the set from
/// `FILE_LOCK`'s body.
pub const LOCK_OPEN: &str = "cursio/lock-open.svg";
/// Two four-pointed stars, a large one and a small one: what an agent decides for itself (`ModeKind::Auto`: the mode whose own judge says what is asked). It is the file of the
/// mark that a person may give a tab (`mark::GLYPHS`), named once more here for the window's own use.
pub const SPARKLES: &str = "cursio/mark-sparkles.svg";
/// A die with five dots on a rounded square, drawn by hand on the grid of the set: what makes up a name for a new look, at the end of the name's field of the scheme editor.
pub const DICE: &str = "cursio/dice.svg";
/// A page with a grid on it: a file of rows and columns, in the Files tree and on the pill that shows a text as a table.
pub const FILE_TABLE: &str = "cursio/file-table.svg";
pub const CHEVRONS_UP: &str = "cursio/chevrons-up.svg";
/// Two chevrons that point at each other, drawn by hand on the grid of the set (it has no file for it): shut everything that is open, as the tool of the Files tree's head does (b5191).
pub const CHEVRONS_DOWN_UP: &str = "cursio/chevrons-down-up.svg";
pub const CHEVRONS_DOWN: &str = "cursio/chevrons-down.svg";
/// The Control sign of a key chip (`controls::chord`): the Mac's own sign, U+2303, is a small caret in every font there is, San Francisco's too,
/// and `^⌥C` in a key box reads as a caret and an Option sign (P2-10 of the third audit). A chevron as wide as the signs beside it, a little
/// heavier than the stroke of the set and on the middle of the capitals, is not read as a caret. It is the one file that names a width of
/// its own (2.6, on its path), so `framed` leaves it alone.
pub const CONTROL: &str = "cursio/control.svg";
/// An arrow that turns down and to the right: a message that waits and steers the conversation when the agent is free.
pub const STEER: &str = "cursio/steer.svg";
/// A window with a column down its left side, and with one down its right: the sessions' panel and the files' and changes'.
pub const PANEL_LEFT: &str = "cursio/panel-left.svg";
pub const PANEL_RIGHT: &str = "cursio/panel-right.svg";
/// The same window with a bar along its top, and with one along its foot: the sign of the one control of the tabs where they stand along the top or the foot (`strip_hide.rs`, his A1212c), as the
/// two above are the sign of the list at either side.
pub const PANEL_TOP: &str = "cursio/panel-top.svg";
pub const PANEL_BOTTOM: &str = "cursio/panel-bottom.svg";
/// A list, one line under the other: the button of the list of the tabs, and the sign of a list of processes or of plan mode. It has no frame, so it is not taken for the Sessions
/// sign (`PANEL_LEFT`).
pub const LIST: &str = "cursio/list.svg";
/// Back, forward and reload: the head of the browser panel.
pub const ARROW_LEFT: &str = "cursio/arrow-left.svg";
pub const ARROW_RIGHT: &str = "cursio/arrow-right.svg";
pub const RELOAD: &str = "cursio/reload.svg";
/// A pane made as large as its tab, and put back.
pub const MAXIMIZE: &str = "cursio/maximize.svg";
pub const MINIMIZE: &str = "cursio/minimize.svg";
/// A microphone: the button of the field that dictates what is said into it.
pub const MIC: &str = "cursio/mic.svg";
/// The Board of what the agents are doing, in the bar: a frame with three columns of cards.
pub const KANBAN: &str = "cursio/kanban.svg";
/// The checkpoints of the turns, in the bar: a clock hand going back round an arrow.
pub const HISTORY: &str = "cursio/history.svg";
/// The schedules, in the bar: a day with a clock on it.
pub const CALENDAR_CLOCK: &str = "cursio/calendar-clock.svg";
/// What narrows a list to a few (a funnel): the menu of agents in the head of the Sessions panel.
pub const FILTER: &str = "cursio/filter.svg";
/// A file to make: the foot of the Files panel.
pub const FILE_PLUS: &str = "cursio/file-plus.svg";
/// A folder to make: the foot of the Files panel.
pub const FOLDER_PLUS: &str = "cursio/folder-plus.svg";
/// A hexagon: what the head of a pane tells Node, and what runs on it, by (`mark::program_glyph`).
pub const HEXAGON: &str = "cursio/hexagon.svg";
/// A crown: the badge of an agent that the person marked as a manager, and the card of it in the Board.
pub const CROWN: &str = "cursio/crown.svg";
/// A box with a lid and a short bar to take it by: a session put away, in the hover buttons of its row. The lid is wider than the
/// box, as a lid is.
pub const ARCHIVE: &str = "cursio/archive.svg";
/// The box of `ARCHIVE` with an arrow coming out of it, in place of the bar: what the same button is on a session that is put away already,
/// as the filled pin is for a pin that is on.
pub const UNARCHIVE: &str = "cursio/unarchive.svg";
/// The pin of `PIN` with its head filled in: the outline says "can be pinned" and this one says "is pinned", and one file cannot say
/// both, because the root of the outline says `fill="none"` for everything in it; this file puts `fill="currentColor"` on the head.
pub const PINNED: &str = "cursio/pinned.svg";
/// A pane with a small one in its lower right corner: the pane pops out of the split as a float.
pub const PIP: &str = "cursio/pip.svg";
/// The same with an arrow that goes back into the split: the float goes back where it came from.
pub const PIP_BACK: &str = "cursio/pip-back.svg";
/// A clipboard with an arrow into it: the line that pastes.
pub const PASTE: &str = "cursio/paste.svg";
/// Two stacked sheets: the line that copies a selection.
pub const COPY: &str = "cursio/copy.svg";
/// An eraser: the line that clears the screen and the scrollback.
pub const ERASER: &str = "cursio/eraser.svg";
/// Nothing drawn, in the place of an icon: a menu in which some lines have a picture keeps the words of the others under theirs.
pub const BLANK: &str = "cursio/blank.svg";
/// A bin: the small button on the row of a custom look in the picker of looks, which deletes the look's file.
pub const TRASH: &str = "cursio/trash.svg";
/// A bell with a stroke through it: a tab that is muted, in its menu and on its chip or row (`workspace/tab_mute.rs`).
pub const BELL_OFF: &str = "cursio/bell-off.svg";
/// A crescent: the one mark of a tab that is asleep, after its name in every list that shows tabs (`workspace/tab_rest.rs`, `mark::Sleep`).
pub const MOON: &str = "cursio/moon.svg";
/// A short arrow down: the button that takes a Thread back to its end (`jump_button.rs`).
pub const ARROW_DOWN: &str = "cursio/arrow-down.svg";
/// A bell: the rail's button for what has been said to the person (`rail_ui.rs`).
pub const BELL: &str = "cursio/bell.svg";
/// A bell with a dot at its shoulder: the line that marks an agent that was looked at as one that was not (`workspace/card/read_marks.rs`).
pub const BELL_DOT: &str = "cursio/bell-dot.svg";
/// A speaker with two waves: the sound of a scene is on, in the head of a Thread (`workspace/scene_sound_head.rs`).
pub const VOLUME_HIGH: &str = "cursio/volume-high.svg";
/// A speaker with a stroke through it: the sound of a scene is off, in the head of a Thread.
pub const VOLUME_OFF: &str = "cursio/volume-off.svg";
/// A speaker with a plus: the line of the pane's menu that sets the volume of a scene's sound.
pub const VOLUME_UP: &str = "cursio/volume-up.svg";
/// Five upright lines of different heights, as a sound wave drawn: the line of the pane's menu that sets whether a scene has its ambience.
pub const AUDIO_LINES: &str = "cursio/audio-lines.svg";
/// Two upright bars: the way that pauses a spoken conversation, in its strip over the field (`chat_ui/call_strip.rs`).
pub const PAUSE: &str = "cursio/pause.svg";
/// A handset that is put down, with an arrow under it: the way that ends a spoken conversation, in its strip, in the ink of a danger.
pub const CALL_END: &str = "cursio/call-end.svg";
/// Three lines, each with a slider on it: the General page in the list of the settings (`settings_ui::Page::icon`). The bar's gear (`SETTINGS`)
/// is the door into the settings, so the page of what belongs to no one thing does not take it.
pub const SLIDERS_HORIZONTAL: &str = "cursio/sliders-horizontal.svg";
/// A painter's palette: the Appearance page in the list of the settings.
pub const PALETTE: &str = "cursio/palette.svg";
/// A keyboard: the Keyboard page in the list of the settings.
pub const KEYBOARD: &str = "cursio/keyboard.svg";
/// A circle with an i in it: the About page in the list of the settings.
pub const INFORMATION_CIRCLE: &str = "cursio/information-circle.svg";
/// A closed book with its spine and two lines of text on its cover: the way to the docs at the foot of the settings' list (`settings_ui/keys.rs`, `docs_link`).
pub const BOOK: &str = "cursio/book.svg";
/// The bar over the selected words of the field (`chat_ui/format_bar.rs`): a bold B, a slanted I, a U on its line, a struck S, two angle brackets, a chain link, a numbered
/// list, a pair of quotation marks and brackets in a box. Its bulleted list is `LIST`.
pub const BOLD: &str = "cursio/bold.svg";
pub const ITALIC: &str = "cursio/italic.svg";
pub const UNDERLINE: &str = "cursio/underline.svg";
pub const STRIKETHROUGH: &str = "cursio/strikethrough.svg";
pub const CODE: &str = "cursio/code.svg";
pub const LINK: &str = "cursio/link.svg";
pub const LIST_ORDERED: &str = "cursio/list-ordered.svg";
pub const QUOTE: &str = "cursio/quote.svg";
pub const CODE_BLOCK: &str = "cursio/code-block.svg";

/// Every file of `assets/icons/` that a constant above or a mark of `mark::GLYPHS` names, as (path, text). The twelve pictures of a program's
/// tab are the table of `mark::programs`. A file here is framed (the size of the grid and `ICON_STROKE`) when it is loaded.
const ICONS: &[(&str, &str)] = &[
    icon_file!("plus"),
    icon_file!("close"),
    icon_file!("split-right"),
    icon_file!("split-down"),
    icon_file!("laptop"),
    icon_file!("desktop"),
    icon_file!("prompt"),
    icon_file!("terminal"),
    icon_file!("search"),
    icon_file!("star"),
    icon_file!("star-filled"),
    icon_file!("command"),
    icon_file!("bot"),
    icon_file!("zap"),
    icon_file!("plug"),
    icon_file!("chevron-up"),
    icon_file!("chevron-down"),
    icon_file!("server"),
    icon_file!("alert"),
    icon_file!("swap"),
    icon_file!("check"),
    icon_file!("send"),
    icon_file!("open"),
    icon_file!("stop"),
    icon_file!("undo"),
    icon_file!("thumbs-up"),
    icon_file!("thumbs-down"),
    icon_file!("scan"),
    icon_file!("annotate"),
    icon_file!("folder"),
    icon_file!("folder-open"),
    icon_file!("file"),
    icon_file!("chevron-right"),
    icon_file!("chevron-left"),
    icon_file!("settings"),
    icon_file!("pencil"),
    icon_file!("pin"),
    icon_file!("chat"),
    icon_file!("eye"),
    icon_file!("more"),
    icon_file!("minus"),
    icon_file!("globe"),
    icon_file!("think"),
    icon_file!("wrench"),
    icon_file!("square"),
    icon_file!("play"),
    icon_file!("git-branch"),
    icon_file!("square-pen"),
    icon_file!("file-code"),
    icon_file!("file-text"),
    icon_file!("file-image"),
    icon_file!("file-config"),
    icon_file!("file-lock"),
    icon_file!("file-table"),
    icon_file!("chevrons-up"),
    icon_file!("chevrons-down-up"),
    icon_file!("chevrons-down"),
    icon_file!("control"),
    icon_file!("steer"),
    icon_file!("panel-left"),
    icon_file!("panel-right"),
    icon_file!("panel-top"),
    icon_file!("panel-bottom"),
    icon_file!("list"),
    icon_file!("arrow-left"),
    icon_file!("arrow-right"),
    icon_file!("reload"),
    icon_file!("maximize"),
    icon_file!("minimize"),
    icon_file!("mic"),
    icon_file!("kanban"),
    icon_file!("history"),
    icon_file!("calendar-clock"),
    icon_file!("filter"),
    icon_file!("file-plus"),
    icon_file!("folder-plus"),
    icon_file!("hexagon"),
    icon_file!("crown"),
    icon_file!("archive"),
    icon_file!("unarchive"),
    icon_file!("pinned"),
    icon_file!("hand"),
    icon_file!("pip"),
    icon_file!("pip-back"),
    icon_file!("paste"),
    icon_file!("copy"),
    icon_file!("eraser"),
    icon_file!("blank"),
    icon_file!("trash"),
    icon_file!("bell-off"),
    icon_file!("moon"),
    icon_file!("arrow-down"),
    icon_file!("bell"),
    icon_file!("bell-dot"),
    icon_file!("volume-high"),
    icon_file!("volume-off"),
    icon_file!("volume-up"),
    icon_file!("audio-lines"),
    icon_file!("pause"),
    icon_file!("call-end"),
    icon_file!("sliders-horizontal"),
    icon_file!("palette"),
    icon_file!("keyboard"),
    icon_file!("information-circle"),
    icon_file!("book"),
    icon_file!("lock-open"),
    // The pictures a mark can have (`mark::GLYPHS`).
    icon_file!("mark-bot"),
    icon_file!("mark-brain"),
    icon_file!("mark-branch"),
    icon_file!("mark-bug"),
    icon_file!("mark-cpu"),
    icon_file!("mark-database"),
    icon_file!("mark-flame"),
    icon_file!("mark-flask"),
    icon_file!("mark-ghost"),
    icon_file!("mark-heart"),
    icon_file!("mark-rocket"),
    icon_file!("mark-shield"),
    icon_file!("mark-sparkles"),
    icon_file!("mark-star"),
    icon_file!("mark-zap"),
    icon_file!("bold"),
    icon_file!("italic"),
    icon_file!("underline"),
    icon_file!("strikethrough"),
    icon_file!("dice"),
    icon_file!("code"),
    icon_file!("link"),
    icon_file!("list-ordered"),
    icon_file!("quote"),
    icon_file!("code-block"),
];

/// A third of a ring, which turns round a circle of 36 points: an agent at work. It is a shape of code, not a drawing of the set (the
/// turning is its whole point), so it keeps its own frame and `framed` does not touch it.
const ARC_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="36" height="36" viewBox="0 0 36 36" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M18 2A16 16 0 0 1 31.86 26"/></svg>"#;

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
    // droid is the pinwheel of Factory's own favicon in one colour: a trademark of Factory and not under the licence of the set (see `assets/logos/NOTICE`).
    logo!("droid"),
    // hermes is `hermesagent.svg` of Lobe Icons, from a later commit of it than the marks above, its three paths joined into one (see `assets/logos/NOTICE`).
    logo!("hermes"),
    // antigravity is `antigravity.svg` of Lobe Icons, from the same later commit, its one path as it is (see `assets/logos/NOTICE`).
    logo!("antigravity"),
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

/// A thin ring that is `percent` full, for a mark to stand in the middle of (`cursio/ring-thin-50.svg`): the same track and arc as `ring`, drawn at 22 points so that the stroke is one and a half points
/// and the ring is wide enough round a mark of 12, whose corners are 8.5 points from its middle, with a point to spare. Made when it is asked for, as `ring` is.
fn thin_ring(percent: u32) -> String {
    let radius = 10.3_f32;
    let whole = 2.0 * std::f32::consts::PI * radius;
    let arc = whole * percent.min(100) as f32 / 100.0;
    let filled = if percent == 0 {
        String::new()
    } else {
        format!(r#"<circle cx="12" cy="12" r="{radius}" stroke-dasharray="{arc:.2} {whole:.2}" transform="rotate(-90 12 12)"/>"#)
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round"><circle cx="12" cy="12" r="{radius}" stroke-opacity="0.28"/>{filled}</svg>"#
    )
}

/// The fraction of a thin ring that a path asks for, when it is the path of one.
fn thin_ring_of(path: &str) -> Option<u32> {
    path.strip_prefix("cursio/ring-thin-")?.strip_suffix(".svg")?.parse().ok()
}

/// The weight a picture is drawn at: `ICON_STROKE`. An offscreen run (the pictures and scripts of a person who is deciding the weight) may say another in
/// `CURSIO_ICON_STROKE`, so that the same window can be drawn at 1.5, 1.75 and 2.0 and the pictures set side by side; the product has no such door.
fn weight() -> f32 {
    #[cfg(feature = "offscreen")]
    if let Some(said) = std::env::var("CURSIO_ICON_STROKE").ok().and_then(|said| said.parse::<f32>().ok()).filter(|said| (0.5..=4.0).contains(said)) {
        return said;
    }
    ICON_STROKE
}

/// The text of an icon file as the window draws it: the root gets the size of the grid and the weight of the family, which no file says.
fn framed(svg: &str) -> String {
    svg.replacen("<svg ", &format!(r#"<svg width="24" height="24" stroke-width="{}" "#, weight()), 1)
}

/// The kit's paths that its own widgets ask for and that Cursio has a picture of: the kit's path, then ours. The kit's widgets draw a check
/// in a menu, a cross on a sheet, a chevron on a select, and each of those is ours, so a menu from the kit sits in the family. A kit path that
/// is not here is still answered by the kit (`gpui_kit::assets::Assets`), and every row is the same thing in both sets, never a near miss.
const KIT: &[(&str, &str)] = &[
    ("icons/arrow-down.svg", ARROW_DOWN),
    ("icons/arrow-left.svg", ARROW_LEFT),
    ("icons/arrow-right.svg", ARROW_RIGHT),
    ("icons/arrow-up.svg", SEND),
    ("icons/bell.svg", BELL),
    ("icons/bot.svg", BOT),
    ("icons/check.svg", CHECK),
    ("icons/chevron-down.svg", CHEVRON_DOWN),
    ("icons/chevron-right.svg", CHEVRON_RIGHT),
    ("icons/chevron-up.svg", CHEVRON_UP),
    ("icons/close.svg", CLOSE),
    ("icons/copy.svg", COPY),
    ("icons/ellipsis.svg", MORE),
    ("icons/eye.svg", EYE),
    ("icons/folder-open.svg", FOLDER_OPEN),
    ("icons/folder.svg", FOLDER),
    ("icons/globe.svg", GLOBE),
    ("icons/minus.svg", MINUS),
    ("icons/plus.svg", PLUS),
    ("icons/rotate-cw.svg", RELOAD),
    ("icons/search.svg", SEARCH),
    ("icons/triangle-alert.svg", ALERT),
    ("icons/undo-2.svg", UNDO),
];

/// Our icons first, the component library's defaults for anything else.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(percent) = ring_of(path) {
            return Ok(Some(Cow::Owned(ring(percent).into_bytes())));
        }
        if let Some(percent) = thin_ring_of(path) {
            return Ok(Some(Cow::Owned(thin_ring(percent).into_bytes())));
        }
        if path == ARC {
            return Ok(Some(Cow::Borrowed(ARC_SVG.as_bytes())));
        }
        if let Some((_, svg)) = ICONS.iter().chain(crate::mark::programs::ICONS).chain(file_icons::ICONS).find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Owned(framed(svg).into_bytes())));
        }
        if let Some((_, svg)) = LOGOS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(svg.as_bytes())));
        }
        if let Some((_, ours)) = KIT.iter().find(|(kit, _)| *kit == path) {
            return self.load(ours);
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<SharedString> = ICONS
            .iter()
            .chain(LOGOS)
            .chain(crate::mark::programs::ICONS)
            .chain(file_icons::ICONS)
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect();
        if ARC.starts_with(path) {
            names.push(SharedString::from(ARC));
        }
        names.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text that the window draws for a path: what `load` gives, with the weight put on.
    fn drawn(path: &str) -> String {
        let bytes = Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not drawn"));
        String::from_utf8(bytes.into_owned()).unwrap()
    }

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

    #[test]
    fn a_thin_ring_is_made_as_full_as_its_path_says_and_is_no_other_ring() {
        assert_eq!(thin_ring_of("cursio/ring-thin-45.svg"), Some(45));
        assert_eq!(thin_ring_of("cursio/ring-45.svg"), None);
        assert_eq!(ring_of("cursio/ring-thin-45.svg"), None, "the two makers never answer for each other's paths");
        let empty = thin_ring(0);
        assert!(empty.contains("stroke-opacity") && !empty.contains("stroke-dasharray"), "nothing is drawn over the track");
        let half = thin_ring(50);
        assert!(half.contains("stroke-dasharray=\"32.36 64.72\""), "{half}");
        assert_eq!(thin_ring(100), thin_ring(400), "past the end it is all there, not more");
        let loaded = Assets.load("cursio/ring-thin-35.svg").unwrap().expect("a thin ring is loaded by its path");
        assert!(std::str::from_utf8(&loaded).unwrap().contains("stroke-dasharray"));
    }

    /// One family: the outlines of the set, on the 24 grid, in one stroke with round ends, so that at one size they weigh the same. What is
    /// not says why: the spinner (a circle of 36, a little heavier because it turns) and the rings of a plan (heavy, because they are drawn
    /// small); the filled stop is a shape inside the same frame; and the logos of the programs are other people's marks, drawn filled, and
    /// not icons of the window. Since build136 the outlines are Hugeicons' at `ICON_STROKE`; they were Lucide's at a stroke of 2.
    #[test]
    fn the_icons_are_one_family_of_outlines_on_the_24_grid_in_one_stroke() {
        for (name, _) in ICONS.iter().chain(crate::mark::programs::ICONS).chain(file_icons::ICONS) {
            let svg = drawn(name);
            assert!(svg.contains(r#"viewBox="0 0 24 24""#), "{name} is not on the 24 grid");
            assert!(svg.contains(r#"fill="none""#), "{name} is not an outline");
            assert!(svg.contains(&format!(r#"stroke-width="{ICON_STROKE}""#)), "{name} is not drawn at the weight of the family");
            assert!(svg.contains(r#"stroke-linecap="round""#) && svg.contains(r#"stroke-linejoin="round""#), "{name} has square ends");
            assert!(svg.contains(r#"stroke="currentColor""#), "{name} would not take the colour of the text");
        }
        let spinner = drawn(ARC);
        assert!(spinner.contains(r#"viewBox="0 0 36 36""#) && spinner.contains(r#"stroke-width="2.4""#), "the spinner is as it was said");
        let square = drawn(SQUARE);
        assert!(square.contains(r#"fill="currentColor""#), "the stop is a filled square");
    }

    /// The weight is said once, by the frame: no file of the set names one, but the Control sign, which is a caret that has to stand up
    /// between capitals and says 2.6 on its path (the frame's weight would be taken for the Mac's own small caret).
    #[test]
    fn the_weight_is_said_once_by_the_frame_and_only_the_control_sign_names_a_width_of_its_own() {
        assert_eq!(ICON_STROKE, 1.75, "the weight that the pictures of build136 were looked at in");
        for (name, svg) in ICONS.iter().chain(crate::mark::programs::ICONS).chain(file_icons::ICONS) {
            assert_eq!(svg.contains("stroke-width"), *name == CONTROL, "{name}: a file names a width of its own only for the Control sign");
        }
        let plus = drawn(PLUS);
        assert_eq!(plus.matches("stroke-width").count(), 1, "{plus}");
        let control = drawn(CONTROL);
        assert_eq!(control.matches("stroke-width").count(), 2, "{control}");
        assert!(control.contains(r#"stroke-width="2.6""#), "{control}");
        // Putting the weight on is the one change made to a file; the frame is put on the root and nowhere else.
        let plain = ICONS.iter().find(|(name, _)| *name == PLUS).unwrap().1;
        assert_eq!(drawn(PLUS).replace(&format!(r#" width="24" height="24" stroke-width="{ICON_STROKE}""#), ""), plain);
    }

    /// The kit's widgets ask for their icons by the kit's own paths. The ones that Cursio has a picture of are answered with Cursio's, so a
    /// check in a menu of the kit is the check of the rest of the window; every other kit path is still the kit's Lucide, as it came.
    #[test]
    fn the_kits_widgets_draw_our_pictures_where_we_have_them_and_their_own_where_we_have_not() {
        let mut seen = Vec::new();
        for (kit, ours) in KIT {
            assert!(kit.starts_with("icons/") && ours.starts_with("cursio/"), "{kit} {ours}");
            assert_eq!(drawn(kit), drawn(ours), "{kit} is not answered with {ours}");
            assert!(!seen.contains(kit), "{kit} is in the table twice");
            seen.push(*kit);
            let lucide = gpui_kit::assets::Assets.load(kit).unwrap().unwrap_or_else(|| panic!("{kit} is not in the kit's set: a row of KIT needs a kit path"));
            assert_ne!(drawn(kit).as_bytes(), &*lucide, "{kit} is still the kit's own picture");
        }
        let kits_own = drawn("icons/layout-dashboard.svg");
        assert!(kits_own.contains(r#"stroke-width="2""#), "a kit path that is not in KIT is the kit's Lucide at its own weight: {kits_own}");
    }

    #[test]
    fn the_icons_of_zooming_a_pane_are_there() {
        for path in [MAXIMIZE, MINIMIZE] {
            assert!(path.starts_with("cursio/") && drawn(path).contains("stroke=\"currentColor\""), "{path}");
        }
        assert_ne!(drawn(MAXIMIZE), drawn(MINIMIZE), "one grows and one shrinks");
    }

    #[test]
    fn the_icons_of_the_float_and_of_the_pane_menu_are_the_sets_on_the_grid_of_the_rest() {
        for path in [PIP, PIP_BACK, PASTE, COPY, ERASER] {
            assert!(path.starts_with("cursio/"), "{path} is ours, not the kit's");
            let svg = drawn(path);
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{path}: {svg}");
        }
        assert_ne!(drawn(PIP), drawn(PIP_BACK), "the float and its way back are two pictures");
    }

    #[test]
    fn the_folded_plugin_chips_have_a_plug_to_stand_for_them() {
        let svg = drawn(PLUG);
        assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{svg}");
    }

    #[test]
    fn the_icons_that_say_what_a_tool_is_are_there() {
        for path in [GLOBE, THINK, WRENCH, PROMPT, FILE, PENCIL, SEARCH, PLAY, GIT_BRANCH, FILE_CODE, FILE_TEXT, FILE_IMAGE, FILE_CONFIG, FILE_LOCK, CHEVRONS_UP, CHEVRONS_DOWN, HEXAGON] {
            assert!(path.starts_with("cursio/") && Assets.load(path).unwrap().is_some(), "{path}");
        }
        assert_eq!(LOCK, FILE_LOCK, "the padlock of a project is the file's lock, by one name more");
    }

    #[test]
    fn the_board_has_a_picture_of_its_own_and_not_the_kits_four_panels() {
        // The kit's default set has a layout-dashboard (four panels) and no kanban glyph: the Board's is the set's kanban.
        let svg = drawn(KANBAN);
        assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{svg}");
        // A frame, and the three columns of cards in it (one path of three strokes): what a kanban is. It was a rect and three paths in the
        // Lucide drawing; the set draws the frame as a path, so the count is two.
        assert_eq!((svg.matches("<path").count(), svg.matches("<rect").count()), (2, 0), "{svg}");
        assert_ne!(drawn(KANBAN), drawn("icons/layout-dashboard.svg"));
    }

    #[test]
    fn the_new_task_pen_on_a_square_is_not_the_pencil() {
        let svg = drawn(SQUARE_PEN);
        assert!(svg.contains("fill=\"none\"") && svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{svg}");
        // A square with an open corner and a pen across it: two paths, and not the bare pencil (a body and the line that sets its tip off).
        assert_eq!(svg.matches("<path").count(), 2, "{svg}");
        assert_ne!(drawn(SQUARE_PEN), drawn(PENCIL));
    }

    #[test]
    fn the_checkpoints_and_the_schedules_have_pictures_of_their_own_that_are_drawn_like_the_rest() {
        for path in [HISTORY, CALENDAR_CLOCK] {
            assert!(path.starts_with("cursio/"), "{path} is ours, not the kit's");
            let svg = drawn(path);
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{svg}");
        }
        assert_ne!(drawn(HISTORY), drawn(CALENDAR_CLOCK));
        // A ring that is open where an arrow turns it back, with a clock's hands in it: three paths; a day with its two rings, a clock in
        // its corner and the hands in the clock: five. (Before build136 they were Lucide's, found by `M12 7v5l4 2` and a circle at 16 16.)
        assert_eq!(drawn(HISTORY).matches("<path").count(), 3, "{}", drawn(HISTORY));
        assert_eq!(drawn(CALENDAR_CLOCK).matches("<path").count(), 5, "{}", drawn(CALENDAR_CLOCK));
        assert!(drawn(CALENDAR_CLOCK).contains("M16 2V6M8 2V6"), "the two rings that a day hangs on");
    }

    #[test]
    fn the_archive_box_and_the_filled_pin_are_in_the_set_and_the_filled_pin_is_the_pin() {
        for path in [ARCHIVE, UNARCHIVE, PINNED] {
            assert!(path.starts_with("cursio/"), "{path} is ours, not the kit's");
            let svg = drawn(path);
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{svg}");
            assert!(ICONS.iter().any(|(name, _)| *name == path), "{path} is in the list that the family test reads");
        }
        // The box that a session in the fold is taken out of: a box with its lid and an arrow (one path of two strokes) where the bar was.
        let (archive, unarchive) = (drawn(ARCHIVE), drawn(UNARCHIVE));
        assert_ne!(archive, unarchive);
        assert_eq!(unarchive.matches("<path").count(), 3, "{unarchive}");
        assert!(!unarchive.contains("fill=\"currentColor\""), "the arrow and the box are outlines");
        // A lid, a bar and the box under it: three paths, all outlines.
        assert_eq!(archive.matches("<path").count(), 3, "{archive}");
        assert!(!archive.contains("fill=\"currentColor\""), "the box is an outline");
        // The pin that is pinned is the pin: the same body, filled; and the one that can be pinned is the outline.
        let (pin, pinned) = (drawn(PIN), drawn(PINNED));
        assert_ne!(pin, pinned);
        assert!(pinned.contains("fill=\"currentColor\"") && !pin.contains("fill=\"currentColor\""));
        let body = |svg: &str| svg.split(" d=\"").filter_map(|part| part.split('"').next()).find(|d| d.len() > 40).map(str::to_string);
        assert_eq!(body(&pin), body(&pinned), "the same shape in both");
        assert!(body(&pin).is_some());
    }

    #[test]
    fn the_icons_of_the_browser_panels_head_are_ours_and_the_kits_paths_for_them_are_answered_with_ours() {
        for path in [ARROW_LEFT, ARROW_RIGHT, RELOAD] {
            assert!(path.starts_with("cursio/") && Assets.load(path).unwrap().is_some(), "{path}");
        }
        assert_eq!(drawn("icons/rotate-cw.svg"), drawn(RELOAD));
    }
}

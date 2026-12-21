//! The view of one terminal: keyboard, mouse, clipboard and input-method
//! handling around the element that paints the screen.

use crate::actions::{
    ClearScreen, CopyLastOutput, CopySelection, EnterCopyMode, NextPrompt, PasteClipboard, PreviousPrompt, SelectAllText, SelectBlockOutput,
    SelectLastOutput, SendKey,
};
use crate::cmdblocks::long_fold::{self, Screen, Shown};
use crate::cmdblocks::{self, Part, Status, Tick, command_lens, tree_lens};
use crate::cmdblocks::listing_lens;
use crate::complete::{self, Candidate, Choices};
use crate::compose;
use crate::design::{self, Surface as _, Tone};
use crate::element::TerminalElement;
use crate::findbar::{FindBar, FindEvent};
use crate::history;
use crate::keys;
use crate::links::{self, Link};
use crate::menu::Press;
use crate::mouse::{self, Action as MouseAction, Button};
use crate::palette::Command;
use crate::picture_cache::{RenderSlot, RetiredTextures};
use crate::probe;
use crate::procinfo::is_shell;
use crate::session::Proxy;
use crate::suggest::{self, Effect, Suggestion, Typing};
use crate::swap_keys;
use crate::terminal::Terminal;
use crate::theme::{Theme, contrast, mix, over};
use crate::typeahead;
use crate::wheel;
use crate::widgets;
use alacritty_terminal::grid::{Dimensions as _, Scroll};
use alacritty_terminal::index::{Column, Line, Point as GridPoint, Side};
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Term, TermMode};
use gpui_kit::component::scroll::{ScrollableElement as _, Scrollbar, ScrollbarAxis, ScrollbarHandle, ScrollbarMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, App, Bounds, BoxShadow, ClipboardItem, Context, Entity, EventEmitter, ExternalPaths,
    FocusHandle, FontWeight, Hitbox, Hsla, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent,
    ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point,
    Render, ScrollDelta, ScrollEvent, SharedString, Size, StatefulInteractiveElement as _, Styled, Subscription, Task,
    UTF16Selection, Window, div, point, px, size,
};
use std::cell::Cell;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use crate::design::{Form, Lit, Shaped};

mod alt_click;
mod app_link;
mod colour_at;
mod copy_mode_pane;
mod echo;
mod quick_look;
mod screen_links;
pub(crate) mod file_drag;
mod smooth;
mod taken_presses;
// What stands on the rows of a pane is drawn at the offset of the frame that the element works out (b4010).
mod overlay_shift;
mod command_scroll;
mod key_reads;
pub(crate) mod dissolve;
pub(crate) mod resize_glide;

/// How often the history scrolls while a selection is dragged past the edge of the pane.
const DRAG_SCROLL: Duration = Duration::from_millis(16);

/// How many lines the history scrolls at a time for a drag that has gone `beyond` the pane's top edge (positive) or
/// its bottom edge (negative), in points, with rows of `row` points: one for a pointer just past the edge, and one more
/// for each row it is away from it, so that a long way is covered in a short time and a short way can be aimed at.
/// Positive is up into the history, as `Scroll::Delta` is.
pub(crate) fn autoscroll_lines(beyond: f32, row: f32) -> i32 {
    if beyond == 0.0 {
        return 0;
    }
    let away = (beyond.abs() / row.max(1.0)).floor() as i32;
    let lines = (1 + away).min(MOST_LINES_A_TICK);
    if beyond > 0.0 { lines } else { -lines }
}

/// Computes one tick of stationary drag-scrolling when `selecting` is active and `drag_to` lies outside `bounds`.
/// Returns `None` as soon as the button is released (`!selecting`) or the pointer returns inside `bounds`.
pub(crate) fn drag_scroll_step(
    bounds: Bounds<Pixels>,
    cell_height: f32,
    selecting: bool,
    drag_to: Option<Point<Pixels>>,
) -> Option<(Point<Pixels>, i32)> {
    if !selecting {
        return None;
    }
    let position = drag_to?;
    if bounds.contains(&position) {
        return None;
    }
    let beyond = if position.y < bounds.origin.y {
        f32::from(bounds.origin.y - position.y)
    } else if position.y > bounds.origin.y + bounds.size.height {
        -f32::from(position.y - (bounds.origin.y + bounds.size.height))
    } else {
        0.0
    };
    Some((position, autoscroll_lines(beyond, cell_height)))
}

/// Where the hovered-link hint card is anchored inside the pane so it never covers the hovered link or the
/// bottom-left shell prompt.
///
/// Rule: the hint always sits at the right edge (`right = 6.0` pt) in the vertical corner opposite the hovered link's
/// row — at the bottom-right (`top = None, bottom = Some(4.0)`) when the link is in the upper half of the screen
/// (`link_row < screen_rows / 2`), and at the top-right (`top = Some(4.0), bottom = None`) when the link is in the
/// lower half (`link_row >= screen_rows / 2`, including the middle and last rows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LinkHintPlace {
    pub right: f32,
    pub top: Option<f32>,
    pub bottom: Option<f32>,
}

pub(crate) fn link_hint_place(link_row: usize, screen_rows: usize) -> LinkHintPlace {
    let upper_half = link_row < (screen_rows.max(1) / 2).max(1);
    if upper_half {
        LinkHintPlace { right: 6.0, top: None, bottom: Some(4.0) }
    } else {
        LinkHintPlace { right: 6.0, top: Some(4.0), bottom: None }
    }
}

/// The most that one tick of an autoscroll covers: a whole screenful or two, not more.
const MOST_LINES_A_TICK: i32 = 40;

/// Where the terminal was last painted, so that pointer positions can be
/// turned into cells.
#[derive(Clone, Copy, Default)]
pub struct Geometry {
    pub bounds: Bounds<Pixels>,
    pub cell: Size<Pixels>,
    /// How far below its line the rows were drawn (`smooth`): nothing for a pane that moves by whole rows.
    pub shift: f32,
}

/// A terminal as the library's scrollbar sees it: a long page of rows, of
/// which the pane shows a screenful at the bottom, unless it was scrolled
/// back into the history above. The page is measured in the pane's own pixels
/// (a row is as high as a line of text), so that the thumb is as long as the
/// part of the page that is on view, and moving it is scrolling by rows.
#[derive(Clone)]
pub struct HistoryBar {
    term: Arc<FairMutex<Term<Proxy>>>,
    /// The height of a row and of the pane, as they were last painted.
    painted: Rc<Cell<(f32, f32)>>,
}

impl HistoryBar {
    fn new(term: Arc<FairMutex<Term<Proxy>>>) -> Self {
        HistoryBar { term, painted: Rc::new(Cell::new((0.0, 0.0))) }
    }

    /// What the element has just painted: the height of a row and of the pane.
    pub fn measured(&self, row: f32, pane: f32) {
        self.painted.set((row, pane));
    }
}

/// Further down the page than it can be long.
const THE_END: f32 = 1.0e9;

/// What a pane of another Computer says while its first screen is on the way (`TerminalView::loading_line`).
pub(crate) fn loading_words(machine: &str) -> String {
    tr_f!("Loading from {machine}", machine = machine)
}

/// Whether a key is AltGr's, which Windows says as Control and Alt held together, with the character that the key makes on a layout that has the key (`@`, `€`, `ł`): the character is what
/// was pressed, and it reaches the pane as text. Taken for the chord, it would send an Escape and a control code, which no shell takes for the sign. The same holds for the release, which
/// says the same of the key: a program that asked to hear of releases is told of no key that its press did not tell of.
fn types_with_altgr(keystroke: &gpui_kit::Keystroke) -> bool {
    let modifiers = &keystroke.modifiers;
    cfg!(windows) && modifiers.control && modifiers.alt && !modifiers.platform && keystroke.key_char.is_some()
}

/// Whether a press is a dead key's: an accent that waits for the letter that goes under it (`^` or `´` on many layouts). The system says so with the press (`prefer_character_input`, which a press
/// with no modifier but Shift has only for a dead key), and the accent goes to the text, where the letter is made of it and the key after it. Told to a program as a code, the accent would stand
/// alone, and the letter after it would never meet it.
fn is_a_dead_key(event: &KeyDownEvent) -> bool {
    let modifiers = &event.keystroke.modifiers;
    cfg!(windows) && event.prefer_character_input && !modifiers.control && !modifiers.alt && !modifiers.platform && event.keystroke.key_char.is_some()
}

/// A key is let go of in a window, wherever the keyboard is there: the program that saw it pressed in a pane that has lost the keyboard since is told of the release, once, and the pane that has the keyboard now is
/// told of none (`taken_presses`). Heard by the root of a window, before the line of the keyboard hears it, so that a release that comes to a field or to nothing is not lost.
pub(crate) fn hand_over_release(keystroke: &gpui_kit::Keystroke, window: &Window, cx: &mut App) {
    taken_presses::hand_over(keystroke, window, cx);
}

/// A key goes down at the root of a window, before the line of the keyboard hears it. A press that is new (the system does not say that it is held) is no pane's, whatever is written down of an earlier press of the same
/// key: that one was let go of where this app had no keyboard, so its release never came, and the release of this press is told to no pane that heard the old one (`taken_presses::arrived`).
pub(crate) fn press_arrived(event: &KeyDownEvent) {
    taken_presses::arrived(&event.keystroke.key, event.is_held);
}

/// How far, in rows, the top of what the pane shows is from the top of the
/// history.
fn rows_from_top(history: usize, display_offset: usize) -> usize {
    history.saturating_sub(display_offset)
}

/// Where the bar says the page stands, in pixels above the top of the pane (a row is `row` high): the one end of the page while the pane shows the newest rows, however much is
/// added, and otherwise the rows that the top of the view is from the top of the history. The bar shows when this changes, so it is what keeps it away while output arrives (a pane
/// that looks back keeps what it looks at: a line that comes moves the view along with it and the distance stays) and brings it when a person moves about in the history.
fn bar_offset(history: usize, display_offset: usize, row: f32) -> f32 {
    if display_offset == 0 {
        return -THE_END;
    }
    -(rows_from_top(history, display_offset) as f32 * row)
}

/// How far back into the history the pane is to look so that its top is
/// `distance` pixels below the top of the history: the other way round.
fn looked_back_for(history: usize, distance: f32, row: f32) -> usize {
    if row <= 0.0 {
        return 0;
    }
    let rows = (distance / row).round().clamp(0.0, history as f32) as usize;
    history - rows
}

impl ScrollbarHandle for HistoryBar {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        // The bar is laid over the pane and takes its bounds from there.
        Bounds::new(Point::default(), size(px(0.0), px(self.painted.get().1)))
    }

    fn offset(&self) -> Point<Pixels> {
        let (row, _) = self.painted.get();
        let term = self.term.lock();
        let grid = term.grid();
        // The end of the page is the end of it however much is added: it is one place for the bar (it clamps), and so the output that arrives
        // does not make it show; only moving about in the history does.
        point(px(0.0), px(bar_offset(grid.history_size(), grid.display_offset(), row)))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let (row, _) = self.painted.get();
        let mut term = self.term.lock();
        let history = term.grid().history_size();
        let wanted = looked_back_for(history, -f32::from(offset.y), row);
        let now = term.grid().display_offset();
        if wanted != now {
            term.scroll_display(Scroll::Delta(wanted as i32 - now as i32));
        }
    }

    fn content_size(&self) -> Size<Pixels> {
        let (row, pane) = self.painted.get();
        let history = self.term.lock().grid().history_size();
        size(px(0.0), px(pane + history as f32 * row))
    }
}

pub enum TerminalViewEvent {
    /// The user clicked into this pane.
    Focused,
    /// The find bar was closed; this is what it was looking for.
    FindClosed(String),
    /// The user typed into the pane: an answer to whatever it was asking.
    Typed,
    /// What was selected went to the clipboard: how many characters.
    Copied(usize),
    /// The right button was pressed where the pane takes it (a program that
    /// takes the mouse gets it itself, unless Shift is held): the menu of the
    /// pane is wanted there, at this place in the window.
    Menu(Point<Pixels>),
    /// Files were dropped on a pane of another computer: their paths mean nothing in its shell, so they are not typed,
    /// and the window decides what to do with the files.
    Dropped(Vec<PathBuf>),
    /// Files were dropped and the name of one holds a control character: none of the drop is typed, and the pane says so.
    NotTyped,
    /// Something is to be put on an agent's line: the failed command of a block whose "Ask Agent" chip (`block-fix-{id}`) was
    /// pressed, or the words that the bar over the prompt sends to an agent. Carries the text (`ask::text_for` made it).
    AskAgent(String),
    /// ⌘ was held and a path in the output was clicked that names a file that is there on this Mac (`links::file_at`): the window opens it in the
    /// viewer, at the line the output named. Nothing was sent to the program.
    OpenFile { path: PathBuf, line: Option<usize> },
    /// The pane has a few words for its corner that are no trouble: a lens that was asked for found nothing it knows (`not a tree I know`).
    Said(String),
    /// The colour that the pane's padding and head take from its program's screen changed (`ground`): the window draws the pane's card again.
    Ground,
    /// A paste was asked for and the clipboard holds a picture and no words (b858): a terminal takes words only, so nothing was typed. The window
    /// knows what runs in the pane and decides (`Workspace::paste_picture_into_agent`: Ctrl+V where an agent runs, which reads the picture itself).
    PictureOnly,
    /// `Always open this kind` was chosen on the card of a link to another program (`links::apps::trust` has taken the scheme in, and `links::apps::trusted`
    /// lists it): the window writes the layout file, which keeps the list. It carries no scheme because the list is the one place that says which.
    LinkTrusted,
    /// A web link was pressed while the setting `Web links` says `Cursio`: the window opens the address in a tab of its own Browser
    /// (`Workspace::browser_open_url`), as it opens a file in the viewer for `OpenFile`. Nothing was handed to the system.
    OpenWebLink(String),
    /// A key was pressed while the pane stands back in time (`replay`) and it was Escape: the window brings the pane to Now.
    ReplayNow,
}

impl EventEmitter<TerminalViewEvent> for TerminalView {}

/// Where the grey rest of a command was drawn by the last frame, and what it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HintArea {
    /// The grey text and what is drawn beside it (the key cap and its word), in the points of the window.
    pub bounds: Bounds<Pixels>,
    /// Where the text came from.
    pub why: typeahead::Why,
    /// What the text is.
    pub text: String,
}

pub struct TerminalView {
    pub terminal: Entity<Terminal>,
    pub focus: FocusHandle,
    pub theme: Theme,
    pub font_size: Pixels,
    pub font_family: SharedString,
    /// What else of `[font]` the text is drawn with: the height of a line, ligatures, the weight, the fallback families.
    pub look: crate::termfont::Look,
    pub option_as_meta: bool,
    /// Whether a selection is copied the moment the mouse lets go of it.
    pub copy_on_select: bool,
    /// Whether text whose colour is too close to its background is lifted to a gentle contrast floor.
    pub min_contrast: bool,
    /// Whether the text is held to the raised floor of contrast (`theme::RAISED_MIN_CONTRAST`) whatever `min_contrast` says: the programs of the server chose their colours for the other ground than this window's
    /// (`workspace/raised_contrast.rs`, b4939).
    pub raised_contrast: bool,
    /// What the pane keeps for its cursor: the keys of `[terminal]` that are about it (`cursor_shape`, and the blink's).
    pub(crate) cursor: crate::cursor_kit::Cursor,
    /// Whether pasting two or more lines when bracketed paste is off asks for confirmation first.
    pub paste_confirm: bool,
    /// Multi-line text waiting for confirmation before being pasted into a shell without bracketed paste.
    pub(crate) pending_paste: Option<String>,
    /// What the card of that paste says of it, read once when the paste is held: how many lines it has, the first of them under the question, and whether the paste holds a
    /// character that the card writes by its code (`paste_safe`). The card is made again at every frame that is drawn while it stands, and a paste of megabytes is not read
    /// through for each of them.
    paste_card: Option<(usize, SharedString, bool)>,
    /// The setting `App links` (`app_links`): what a press on a link to another program does.
    pub(crate) app_links: crate::config::AppLinks,
    /// The setting `Web links` (`web_links`): where a press on a web link goes, the browser of the system or a tab of Cursio's own Browser (`open_link`).
    pub(crate) web_links: crate::config::WebLinks,
    /// A link to another program that was pressed while the setting is `Ask first` and waits for the person's answer: the card `app_link_sheet` draws.
    pub(crate) pending_link: Option<app_link::PendingLink>,
    /// Whether an Option-click at a prompt takes the cursor of the line to the cell that was clicked (`alt_click_moves_cursor`, b3631): the pane's own copy of the setting.
    pub(crate) alt_click_moves_cursor: bool,
    /// The press of Option and the left button that may become a move of the cursor when the button is let go (`alt_click::alt_click_begins`).
    alt_press: Option<alt_click::AltPress>,
    /// Whether the rest of a command is shown, in grey, after what is typed at
    /// a prompt.
    pub suggest: bool,
    /// The commands that were run, which the rest of a command is taken from.
    pub history: Option<Arc<history::Cache>>,
    /// The line that is being typed at a prompt, and where it began.
    typing: Typing,
    /// A command that was sent with Enter and whose end has not been heard yet: it is noted in Cursio's own record of what
    /// ran (`typeahead::Log`) when the next line is begun.
    sent: Option<typeahead::Sent>,
    /// Where the grey rest of a command was drawn by the last frame and what it is: what the pointer rests on to be told
    /// where it came from (`hint_rest`).
    pub(crate) hint_area: Option<HintArea>,
    /// Whether Tab at a zsh prompt opens a list of what the line can be
    /// completed with.
    pub tab_menu: bool,
    /// The computer the shell is on, when it is not this one: zsh is asked there.
    pub far: Option<Arc<crate::far::Far>>,
    /// The list that Tab opened, while it is open.
    offer: Option<Choices>,
    /// How many times Tab has asked zsh, and the wait for the answer to the last.
    asked: u64,
    asking: Option<Task<()>>,
    pub geometry: Geometry,
    /// What the scrollbar over the pane scrolls: the history of the terminal.
    pub bar: HistoryBar,
    /// Text an input method is composing and has not committed yet.
    pub marked_text: Option<String>,
    /// The keys whose press the program was not told of on a PC (the text had it, the pane took it for itself, the system kept it), for the release of each (`keys::TextKeys`).
    text_keys: keys::TextKeys,
    /// Where the input method's caret is inside what it composes, in UTF-16 units (the end, when it said nothing).
    marked_caret: usize,
    /// The bar for finding text in this pane, while it is open.
    pub find: Option<Entity<FindBar>>,
    find_events: Option<Subscription>,
    /// How the bar reads its query (`Aa`, `.*`), kept from one opening of the bar to the next in this pane.
    find_options: crate::search::Options,
    /// The hybrid bottom prompt bar on this terminal pane, while it is open.
    pub prompt_bar: Option<Entity<crate::workspace::prompt_bar::PromptBar>>,
    prompt_bar_events: Option<Subscription>,
    /// The bar under the pane that goes back through what its screen was, while it is open (`replay`, `Command::ToggleReplayBar`).
    pub(crate) replay: Option<crate::replay::Replay>,
    /// The link under the pointer while ⌘ is held.
    pub hover_link: Option<Link>,
    pointer: Option<Point<Pixels>>,
    /// The rows of the view that each block takes, first to last, as the last frame found them, and the block (the row it
    /// began on) that the pointer is on, whose strip is lit.
    block_spans: Vec<(i32, i32)>,
    hover_block: Option<i32>,
    /// The pane and the strip beside it as the box that the last frame inserted (`strip_bounds`), to ask whether something that blocks the
    /// pointer lies over the pointer's place (`pointer_covered`). None until the pane has been drawn once.
    pub(crate) shield: Option<Hitbox>,
    pub(crate) had_tsp_cards: bool,
    /// Toggled smart output lenses on command blocks, keyed by stable block key.
    active_lenses: std::collections::HashMap<i64, (crate::blocks::OutputLens, String)>,
    /// The tree lens at work on blocks, keyed like `active_lenses`: the tree that was read from the block and which of its lines are closed.
    trees: std::collections::HashMap<i64, TreeOpen>,
    /// What the last frame drew when some blocks are folded: which line of the grid is on each row of the pane. None when none is
    /// (the rows are the lines, less how far the pane is scrolled back). Set by the element that draws it.
    pub(crate) fold: Option<Screen>,

    selecting: bool,
    /// Where the pointer last was while a selection was being dragged, which may be outside the pane.
    drag_to: Option<Point<Pixels>>,
    /// When the history last scrolled for a drag past the edge.
    scrolled_for_drag: Option<Instant>,
    /// Keeps the history scrolling while the pointer rests outside the pane with the button down.
    autoscroll: Option<Task<()>>,
    reported_button: Option<Button>,
    last_reported_cell: Option<(usize, usize)>,
    scroll_remainder: f32,
    /// `[terminal] scroll_speed`: the factor of what one event of the wheel scrolls (1 is as it has always been).
    pub wheel_speed: f32,
    /// `[terminal] smooth_scroll`: whether the pane moves by the pixel under a trackpad, and glides the steps of a wheel with notches over a few frames.
    pub smooth_scroll: bool,
    /// `[terminal] remote_echo`: whether a pane on another computer shows what is typed at once, dim and underlined, while the link is slow
    /// (`echo_ahead`, `echo`). A pane on this Mac never does.
    pub remote_echo: bool,
    /// Lines of eased steps that have not moved yet (positive is up into the history) and the timer that moves them.
    eased: i32,
    easing: Option<Task<()>>,
    /// How far below its row the pane draws its rows, and what is left of the moves that change it (`smooth`): at rest nothing.
    smooth: smooth::Smooth,
    /// How many frames `advance_smooth` has asked for: the tests' proof that a pane at rest asks for none, whatever else in the window does.
    #[cfg(test)]
    smooth_asks: u32,
    /// What `[terminal]` says about the pane's size being dragged (`resize_anchors_bottom`, `resize_slides_rows`, `resize_rewrap`); a pane that was never told
    /// anything smooths nothing, and the element takes every size on the frame it comes.
    pub resize_look: crate::resize_look::ResizeLook,
    /// What is left of the work of a drag of the pane's size, and the picture a re-wrap dissolves from (`resize_glide`): at rest nothing.
    pub(crate) glide: resize_glide::Glide,
    /// When the selection was last copied: its cells flash for a moment (`copy_flash`).
    pub(crate) copy_flash: crate::copy_flash::Flash,
    /// Whether a copy lights the cells that were copied (`copy_flash` of `[terminal]`; on unless the file says not).
    pub(crate) flash_copies: bool,
    /// The pane is in copy mode (`copy_mode`, `view/copy_mode_pane.rs`): the keys move a cursor over what the pane keeps and are not the program's. None otherwise.
    pub(crate) copy_mode: Option<crate::copy_mode::State>,
    /// Whether the colour of text is held to the theme's sixteen (`force_palette` of `[terminal]`; off unless the file says so): `element.rs` asks
    /// `forced_palette` for the colour of the text of each cell, and for nothing else.
    pub force_palette: bool,
    /// The room round the text of the pane at its sides, in points (`terminal.padding_x`): the pane's body is laid out with it, and a block's strip
    /// is drawn in what there is of it left of the text (`strip_room`).
    pub padding: f32,
    /// The room under the last row of the pane's text, in points (`terminal.padding_y`): the body is laid out with it, and the band that
    /// `padding_colour` paints under the cells is as deep.
    pub padding_y: f32,
    /// Where the text stands when the pane is not a whole number of rows tall (`terminal.grid_anchor`, b3505): the spare height is under the last row, or above the first.
    pub anchor: crate::config::GridAnchor,
    /// Which of the lenses over a block's output have their doors shown (`terminal.lens_*`); see `lens_shown`.
    pub lenses: crate::config::LensDoors,
    /// When the bar over the history is drawn (`terminal.scrollbar`); see `scrollbar_layer`.
    pub scrollbar: crate::config::ScrollbarSetting,
    /// What the pane's padding and head are painted with while a program paints its whole screen in one colour (`ground`).
    pub(crate) ground: crate::ground::Ground,
    /// When the edge of the screen is to be looked at again, and the task that draws the pane then (`wake_ground`).
    ground_wake: Option<(Instant, Task<()>)>,
    /// What the pane's selection looks like where the person chose its corners or its colours (`selection_look`); none chosen is the look's own.
    pub(crate) selection_look: crate::selection_look::Keys,
    /// What the last frame drew of the selection (each run with its round corners and the colour of its fill) and how many cells took the colour that
    /// the person gave selected text: the window tests read them.
    #[cfg(test)]
    pub(crate) selection_drawn: Vec<(gpui_kit::Bounds<gpui_kit::Pixels>, [bool; 4], gpui_kit::Hsla)>,
    #[cfg(test)]
    pub(crate) selection_text_cells: usize,
    /// The size (columns, rows) that another window holds this window's pane at while it does, as the last frame found (`size_note`).
    pub(crate) ceded: Option<(u16, u16)>,
    /// Which Option key is Alt (`terminal.option_as_meta`, in a word); `option_as_meta` above is still the old yes or no and `false` is `special`.
    pub option_key: crate::config::OptionKey,
    _subscriptions: Vec<Subscription>,
}

impl TerminalView {
    pub fn new(
        terminal: Entity<Terminal>,
        theme: Theme,
        font_size: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        // The app writes down the keys that are pressed, so that the release of one that was taken before a pane heard it is not told (`taken_presses`).
        taken_presses::install(cx);
        let subscriptions = vec![
            cx.observe(&terminal, |_, _, cx| cx.notify()),
            cx.on_focus(&focus, window, |this, _, cx| {
                this.terminal.read(cx).focus_changed(true);
                cx.emit(TerminalViewEvent::Focused);
                cx.notify();
            }),
            cx.on_blur(&focus, window, |this, _, cx| {
                this.terminal.read(cx).focus_changed(false);
                this.offer = None;
                // What was being composed goes with the keyboard: the input method has another view to ask now, and
                // would never say that this one's text is over.
                this.marked_text = None;
                // A link is offered while the key of it is held (⌘ or Control), and the let-go of the key is heard by the pane that has the keyboard: one that lost it first would keep its underline.
                this.hover_link = None;
                cx.notify();
            }),
            // A key makes a blinking cursor solid again (every key of the window is heard, one that runs an action too); the window coming to
            // the front or going away starts or ends the blink, and a frame of the pane says it.
            cx.observe_keystrokes(|this, _, window, cx| {
                if this.focus.is_focused(window) {
                    this.cursor.touch(crate::cursor_kit::clock(cx));
                    if this.cursor.keys.blink != crate::config::CursorBlink::Off {
                        cx.notify();
                    }
                }
            }),
            cx.observe_window_activation(window, |this, _, cx| {
                if this.cursor.keys.blink != crate::config::CursorBlink::Off {
                    cx.notify();
                }
            }),
        ];
        let bar = HistoryBar::new(terminal.read(cx).term.clone());
        TerminalView {
            terminal,
            focus,
            theme,
            font_size,
            // What a pane is drawn in until its window gives it the config's family: the same answer the config would give.
            font_family: SharedString::from(
                std::env::var("CURSIO_FONT").unwrap_or_else(|_| crate::config::pane_family(None, crate::termfont::installed(cx))),
            ),
            look: crate::termfont::Look::default(),
            option_as_meta: std::env::var("CURSIO_OPTION_AS_META").as_deref() != Ok("0"),
            copy_on_select: false,
            min_contrast: true,
            raised_contrast: false,
            cursor: crate::cursor_kit::Cursor::default(),
            paste_confirm: true,
            pending_paste: None,
            paste_card: None,
            app_links: crate::config::AppLinks::default(),
            web_links: crate::config::WebLinks::default(),
            pending_link: None,
            alt_click_moves_cursor: true,
            alt_press: None,
            suggest: true,
            history: None,
            typing: Typing::default(),
            sent: None,
            hint_area: None,
            tab_menu: false,
            far: None,
            offer: None,
            asked: 0,
            asking: None,
            geometry: Geometry::default(),
            bar,
            marked_text: None,
            text_keys: keys::TextKeys::default(),
            marked_caret: 0,
            find: None,
            find_events: None,
            find_options: crate::search::Options::default(),
            prompt_bar: None,
            prompt_bar_events: None,
            replay: None,
            hover_link: None,
            pointer: None,
            block_spans: Vec::new(),
            hover_block: None,
            shield: None,
            had_tsp_cards: false,
            active_lenses: std::collections::HashMap::new(),
            trees: std::collections::HashMap::new(),
            fold: None,
            selecting: false,
            drag_to: None,
            scrolled_for_drag: None,
            autoscroll: None,
            reported_button: None,
            last_reported_cell: None,
            scroll_remainder: 0.0,
            wheel_speed: 1.0,
            smooth_scroll: false,
            remote_echo: true,
            eased: 0,
            easing: None,
            smooth: smooth::Smooth::default(),
            #[cfg(test)]
            smooth_asks: 0,
            resize_look: crate::resize_look::ResizeLook::OFF,
            glide: resize_glide::Glide::default(),
            copy_flash: crate::copy_flash::Flash::default(),
            flash_copies: true,
            copy_mode: None,
            force_palette: false,
            padding: crate::config::PADDING_USUAL,
            padding_y: crate::config::PADDING_Y_USUAL,
            anchor: crate::config::GridAnchor::default(),
            lenses: crate::config::LensDoors::default(),
            scrollbar: crate::config::ScrollbarSetting::default(),
            ground: crate::ground::Ground::default(),
            ground_wake: None,
            selection_look: crate::selection_look::Keys::default(),
            #[cfg(test)]
            selection_drawn: Vec::new(),
            #[cfg(test)]
            selection_text_cells: 0,
            ceded: None,
            option_key: crate::config::OptionKey::default(),
            _subscriptions: subscriptions,
        }
    }

    /// The pane is drawn again `after` from now, once, so that a change of what its screen's edge says that has to stand for a while is looked at
    /// again even when the program prints nothing more, and so is a size that the program is not told until it has stood still (`smooth_resize`, b3500).
    /// A wake that is due sooner is kept, and a stepped clock asks for none: the next frame is the script's (`widgets::step_mode`).
    pub(crate) fn wake_ground(&mut self, after: Duration, cx: &mut Context<Self>) {
        if crate::widgets::step_mode() {
            return;
        }
        let due = widgets::now() + after;
        if self.ground_wake.as_ref().is_some_and(|(at, _)| *at <= due) {
            return;
        }
        let wake = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(after).await;
            let _ = this.update(cx, |this, cx| {
                this.ground_wake = None;
                cx.notify();
            });
        });
        self.ground_wake = Some((due, wake));
    }

    /// Whether a wake that `wake_ground` asked for has not gone off yet (a window test of the held size reads it).
    #[cfg(test)]
    pub(crate) fn wake_pending(&self) -> bool {
        self.ground_wake.is_some()
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.terminal.update(cx, |terminal, _| terminal.palette = theme.term);
        if let Some(bar) = &self.find {
            bar.update(cx, |bar, cx| bar.set_theme(theme, cx));
        }
        if let Some(bar) = &self.prompt_bar {
            bar.update(cx, |bar, cx| bar.set_theme(theme, cx));
        }
        cx.notify();
    }

    // ---- finding text ----------------------------------------------------

    /// Opens the bar for finding text, or moves the keyboard to it when it is
    /// open. What is selected becomes the thing to look for; without a
    /// selection, `remembered` is what was looked for last.
    pub fn open_find(&mut self, remembered: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(bar) = &self.find {
            bar.update(cx, |bar, cx| bar.focus(window, cx));
            return;
        }
        let query = self
            .terminal
            .read(cx)
            .selection_text()
            .filter(|text| !text.contains('\n') && text.chars().count() <= 200)
            .unwrap_or_else(|| remembered.to_string());
        let terminal = self.terminal.clone();
        let theme = self.theme;
        let options = self.find_options;
        let bar = cx.new(|cx| FindBar::new(terminal, theme, &query, options, window, cx));
        self.find_events = Some(cx.subscribe_in(
            &bar,
            window,
            |this, _, event: &FindEvent, window, cx| match event {
                FindEvent::Close => this.close_find(window, cx),
                FindEvent::Changed => {
                    this.unfold_found(cx);
                    cx.notify()
                }
            },
        ));
        self.find = Some(bar);
        cx.notify();
    }

    /// The match that the find bar is on may be in rows that a fold leaves out: the person asked to look there, so that block is shown
    /// whole (the bar has already scrolled to the match, which is a line of the grid).
    fn unfold_found(&mut self, cx: &mut Context<Self>) {
        let Some(bar) = &self.find else {
            return;
        };
        let line = {
            let bar = bar.read(cx);
            bar.current().and_then(|at| bar.matches().get(at)).map(|hit| hit.start.line.0)
        };
        let Some(line) = line else {
            return;
        };
        let key = self
            .terminal
            .read(cx)
            .fold_screen()
            .and_then(|screen| screen.hidden.iter().find(|stretch| stretch.holds(line)).map(|stretch| stretch.key));
        if let Some(key) = key {
            self.set_fold(key, Some(false), cx);
        }
    }

    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bar) = self.find.take() else {
            return;
        };
        self.find_events = None;
        let query = bar.read(cx).query().to_string();
        self.find_options = bar.read(cx).options();
        window.focus(&self.focus, cx);
        cx.emit(TerminalViewEvent::FindClosed(query));
        cx.notify();
    }

    /// Types into the find bar when it has the keyboard; whether it did is
    /// the answer.
    pub fn type_into_find(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match &self.find {
            Some(bar) if bar.read(cx).has_focus(window, cx) => {
                bar.update(cx, |bar, cx| bar.type_text(text, window, cx));
                true
            }
            _ => false,
        }
    }

    /// Toggles the hybrid bottom prompt bar (`Command::TogglePromptBar`).
    pub fn toggle_prompt_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.prompt_bar.is_some() {
            self.close_prompt_bar(window, cx);
            return;
        }
        let terminal = self.terminal.clone();
        let theme = self.theme;
        let history = self.history.clone();
        let bar = cx.new(|cx| {
            crate::workspace::prompt_bar::PromptBar::new(terminal, theme, history, window, cx)
        });
        self.prompt_bar_events = Some(cx.subscribe_in(
            &bar,
            window,
            |this, _, event: &crate::workspace::prompt_bar::PromptBarEvent, window, cx| match event {
                crate::workspace::prompt_bar::PromptBarEvent::Close => {
                    this.close_prompt_bar(window, cx);
                }
                crate::workspace::prompt_bar::PromptBarEvent::SendToAgent(prompt) => {
                    cx.emit(TerminalViewEvent::AskAgent(prompt.clone()));
                }
            },
        ));
        self.prompt_bar = Some(bar);
        cx.notify();
    }

    pub fn close_prompt_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bar) = self.prompt_bar.take() else {
            return;
        };
        // The pause in the typing goes with the bar: the words that it has not written yet are written now.
        bar.update(cx, |bar, cx| bar.keep_words(cx));
        self.prompt_bar_events = None;
        probe::forget_named("term-prompt-bar");
        probe::forget_named("term-prompt-mode");
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The words that the prompt bar has not written yet are written now: the window that holds this pane is closed (`Workspace::keep_drafts`), or the pane itself (`Workspace::drop_pane_as`),
    /// before the pause in the typing is over.
    pub fn keep_prompt_words(&mut self, cx: &mut Context<Self>) {
        if let Some(bar) = &self.prompt_bar {
            bar.update(cx, |bar, cx| bar.keep_words(cx));
        }
    }

    /// Types into the hybrid prompt bar when it has the keyboard.
    pub fn type_into_prompt_bar(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match &self.prompt_bar {
            Some(bar) if bar.read(cx).has_focus(window, cx) => {
                bar.update(cx, |bar, cx| bar.type_text(text, window, cx));
                true
            }
            _ => false,
        }
    }

    /// Types as an input method does, into the program: for tests.
    pub fn type_input(&mut self, text: &str, cx: &mut Context<Self>) {
        self.narrow_list(text);
        self.note_text(text, cx);
        self.send_typed_text(text, cx);
        cx.notify();
    }

    /// Composes as an input method does while a word is being made up, for tests: `text` is shown at the cursor,
    /// underlined, with the caret `caret` UTF-16 units into it (at its end when it is not given).
    pub fn compose_input(&mut self, text: &str, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        gpui_kit::EntityInputHandler::replace_and_mark_text_in_range(self, None, text, caret.map(|caret| caret..caret), window, cx);
    }

    /// Ends what was composed with `text`, as the input method does when a word is chosen, for tests.
    pub fn commit_input(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        gpui_kit::EntityInputHandler::replace_text_in_range(self, None, text, window, cx);
    }

    /// What was being composed is over, without being typed: the pane went out of sight, or lost the keyboard.
    pub fn end_composition(&mut self, cx: &mut Context<Self>) {
        if self.marked_text.take().is_some() {
            cx.notify();
        }
    }

    /// What an input method is composing here, if anything, for tests.
    pub fn composing(&self) -> Option<&str> {
        self.marked_text.as_deref()
    }

    /// Goes to the next match, if the bar is open: toward older text, or
    /// toward newer. Whether it was open is the answer.
    pub fn find_step(&mut self, older: bool, cx: &mut Context<Self>) -> bool {
        match &self.find {
            Some(bar) => {
                bar.update(cx, |bar, cx| bar.step(older, cx));
                true
            }
            None => false,
        }
    }

    // ---- links -----------------------------------------------------------

    /// The link or the path that is under `position` (a window coordinate), as the pointer has it with ⌘ held: asked also by the window when it makes the menu of the pane,
    /// whose first lines are for what the right button is on (`workspace::menus::link_lines`).
    pub(crate) fn link_under(&self, position: Point<Pixels>, cx: &App) -> Option<Link> {
        let (column, row) = self.cell_at(position, cx);
        // The row that stands for a fold has no text of its own, and what it leaves out is not under the pointer.
        if self.fold.as_ref().is_some_and(|screen| matches!(screen.rows.get(row), Some(Shown::More(_)))) {
            return None;
        }
        let terminal = self.terminal.read(cx);
        let term = terminal.term.lock();
        let offset = term.grid().display_offset() as i32;
        let point = GridPoint::new(Line(self.line_on_row(row, offset)), Column(column));
        // An address or a link the program marked is first; a path of a file that is there is the one after it (`build100_g3`, t6).
        links::link_at(&term, point).filter(|link| self.link_is_live(link)).or_else(|| self.file_link_at(terminal, &term, point))
    }

    /// The path written at a cell that names a file that is there, in the pane's folder or its project (`links::file_at`). Not in a pane of another
    /// computer, nor in one whose program is the way to another computer: the paths on its screen are that computer's, and a file of the same name
    /// here is not the one they mean.
    fn file_link_at<T: alacritty_terminal::event::EventListener>(
        &self,
        terminal: &Terminal,
        term: &alacritty_terminal::term::Term<T>,
        point: GridPoint,
    ) -> Option<Link> {
        if self.far.is_some() || terminal.process.as_deref().is_some_and(links::paths::is_a_way_to_another_computer) {
            return None;
        }
        links::file_at(term, point, terminal.cwd.as_deref()?)
    }

    /// The line of the grid that is drawn on this row of the pane: the row less how far the pane is scrolled back, or, when blocks are
    /// folded, what the last frame drew there (for the row that stands for a fold, the first line it leaves out).
    fn line_on_row(&self, row: usize, offset: i32) -> i32 {
        self.fold.as_ref().and_then(|screen| screen.line_at(row)).unwrap_or(row as i32 - offset)
    }

    /// Looks under the pointer for a link, which is only offered while ⌘ is
    /// held, so that plain clicks and selecting never go to one by accident.
    fn update_link(&mut self, command: bool, cx: &mut Context<Self>) {
        let link = match self.pointer {
            Some(position) if command => self.link_under(position, cx),
            _ => None,
        };
        if link != self.hover_link {
            self.hover_link = link;
            cx.notify();
        }
    }

    fn modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_link(crate::keymap::windows::secondary(&event.modifiers), cx);
    }

    pub fn set_font_size(&mut self, size: Pixels, cx: &mut Context<Self>) {
        self.font_size = size;
        cx.notify();
    }

    fn mode(&self, cx: &App) -> TermMode {
        self.terminal.read(cx).mode()
    }

    /// The zero-based column and row under a window position, clamped to the
    /// grid.
    fn cell_at(&self, position: Point<Pixels>, cx: &App) -> (usize, usize) {
        let terminal = self.terminal.read(cx);
        // The grid is what the pointer can be over: while another window holds the pane at another size (`cede`) it is not the size that this
        // window asked for. When the screen is busy, the size asked for is the answer, as it always was.
        let (cols, rows) = match terminal.term.try_lock_unfair() {
            Some(term) => (term.columns(), term.screen_lines()),
            None => {
                let (cols, rows) = terminal.size();
                (cols as usize, rows as usize)
            }
        };
        let relative_x = f32::from(position.x - self.geometry.bounds.origin.x);
        // The rows of a pane that was drawn shifted (`smooth`) are that much lower.
        let relative_y = f32::from(position.y - self.geometry.bounds.origin.y) - self.geometry.shift;
        let cell_w = f32::from(self.geometry.cell.width).max(1.0);
        let cell_h = f32::from(self.geometry.cell.height).max(1.0);
        let col = (relative_x / cell_w).floor().max(0.0) as usize;
        let row = (relative_y / cell_h).floor().max(0.0) as usize;
        (col.min(cols.saturating_sub(1)), row.min(rows.saturating_sub(1)))
    }

    /// The grid point under a window position and which half of the cell the
    /// pointer is in, which decides whether a selection includes that cell.
    fn grid_point(&self, position: Point<Pixels>, cx: &App) -> (GridPoint, Side) {
        let (col, row) = self.cell_at(position, cx);
        let (offset, history) = {
            let terminal = self.terminal.read(cx);
            let term = terminal.term.lock();
            (term.grid().display_offset() as i32, term.grid().history_size() as i32)
        };
        let cell_w = f32::from(self.geometry.cell.width).max(1.0);
        let into_cell =
            f32::from(position.x - self.geometry.bounds.origin.x) - col as f32 * cell_w;
        let side = if into_cell > cell_w / 2.0 {
            Side::Right
        } else {
            Side::Left
        };
        // The strip that a pane drawn shifted opens at its top is the row above the first, when the history has one.
        let in_the_strip = self.geometry.shift > 0.0
            && self.fold.is_none()
            && history > offset
            && f32::from(position.y - self.geometry.bounds.origin.y) < self.geometry.shift;
        let line = if in_the_strip { -offset - 1 } else { self.line_on_row(row, offset) };
        (GridPoint::new(Line(line), Column(col)), side)
    }

    /// Where on the grid the input method's `range` of what it composes is: the row, the column and how many cells
    /// it covers. With nothing composed it is the cell where the program's next character goes. The drawing of the
    /// composed text is worked out from the same place (`compose`), so that the candidate window is where it is.
    fn composition_cells(&self, range: Range<usize>, cx: &App) -> (usize, usize, usize) {
        let terminal = self.terminal.read(cx);
        let (cols, rows) = terminal.size();
        let (line, column, wrap) = {
            let term = terminal.term.lock();
            let grid = term.grid();
            let row = match &self.fold {
                Some(screen) => screen.row_of(grid.cursor.point.line.0).map_or(0, |row| row as i32),
                None => grid.cursor.point.line.0 + grid.display_offset() as i32,
            };
            (row, grid.cursor.point.column.0, grid.cursor.input_needs_wrap)
        };
        let at = compose::begins_at((line.max(0) as usize, column), wrap);
        match &self.marked_text {
            Some(text) => compose::cells_of(&compose::lay_out(text, at, rows as usize, cols as usize), range),
            None => (at.0.min((rows as usize).saturating_sub(1)), at.1.min((cols as usize).saturating_sub(1)), 1),
        }
    }

    /// The selection goes on to where the pointer is, and the history scrolls when the pointer is past the top or the
    /// bottom of the pane: faster the farther it is (`autoscroll_lines`), never more often than every `DRAG_SCROLL`.
    fn drag_selection(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let bounds = self.geometry.bounds;
        let beyond = if position.y < bounds.origin.y {
            f32::from(bounds.origin.y - position.y)
        } else if position.y > bounds.origin.y + bounds.size.height {
            -f32::from(position.y - (bounds.origin.y + bounds.size.height))
        } else {
            0.0
        };
        let lines = autoscroll_lines(beyond, f32::from(self.geometry.cell.height));
        if lines != 0 && self.scrolled_for_drag.is_none_or(|at| at.elapsed() >= DRAG_SCROLL) {
            self.terminal.read(cx).scroll_rows(lines);
            self.scrolled_for_drag = Some(Instant::now());
        }
        // After the scroll: the line under the pointer is another one.
        let (point, side) = self.grid_point(position, cx);
        self.terminal.read(cx).update_selection(point, side);
        cx.notify();
    }

    /// Runs one step of stationary drag-scrolling while the button is held and the pointer rests outside the pane.
    pub(crate) fn step_drag_scroll(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((position, lines)) = drag_scroll_step(
            self.geometry.bounds,
            f32::from(self.geometry.cell.height),
            self.selecting,
            self.drag_to,
        ) else {
            self.autoscroll = None;
            return false;
        };
        if lines != 0 {
            self.terminal.read(cx).scroll_rows(lines);
            self.scrolled_for_drag = Some(Instant::now());
        }
        let (point, side) = self.grid_point(position, cx);
        self.terminal.read(cx).update_selection(point, side);
        cx.notify();
        true
    }

    /// Keeps the history scrolling while the pointer rests past the edge with the button down: the mouse does not
    /// move then, and says nothing. Disabled when `widgets::moves()` is false so scripted runs have no background timer.
    fn keep_scrolling(&mut self, cx: &mut Context<Self>) {
        if !widgets::moves() || self.autoscroll.is_some() {
            return;
        }
        self.autoscroll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(DRAG_SCROLL).await;
                let more = this
                    .update(cx, |this, cx| this.step_drag_scroll(cx))
                    .unwrap_or(false);
                if !more {
                    break;
                }
            }
            let _ = this.update(cx, |this, _| this.autoscroll = None);
        }));
    }

    fn report(&self, action: MouseAction, position: Point<Pixels>, modifiers: &gpui_kit::Modifiers, cx: &App) {
        let (col, row) = self.cell_at(position, cx);
        let terminal = self.terminal.read(cx);
        if let Some(bytes) = mouse::encode(action, col, row, modifiers, terminal.mode()) {
            terminal.write(bytes);
        }
    }

    pub(crate) fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // `[terminal] swap_ctrl_cmd`: the key that arrives as Command is Control to the program, and the one that arrives as Control is Command.
        if swap_keys::on() {
            let event = KeyDownEvent { keystroke: swap_keys::keystroke(&event.keystroke), ..event.clone() };
            return self.key_down_read(&event, window, cx);
        }
        self.key_down_read(event, window, cx)
    }

    /// A key as the program is to read it (`key_down`, with the swap of Control and Command already taken back when the file says so).
    fn key_down_read(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        // The press came to the pane: no binding or wait of the window took it first (`taken_presses`). A repeat of a key that another pane heard is that pane's still: see `press` below. The press is kept as the system
        // gave it, which is the swap taken back once more, for the release that a change of layout gives the pane (`taken_presses::layout_changed`, which is read by `let_go` as any release is).
        let given = if swap_keys::on() { swap_keys::keystroke(&event.keystroke) } else { event.keystroke.clone() };
        let press = taken_presses::reached(&given, &cx.weak_entity(), event.is_held);
        // A press is a key that the program was not told of, until the end of this says that it was: the pane takes keys for itself, the system keeps some and the text has the rest, and the release
        // of a key that none of these told of is no key's to tell (`text_keys`). A repeat says nothing new of the press that it repeats.
        let mode = self.mode(cx);
        if !event.is_held {
            self.remember_press(&event.keystroke, true, mode);
        }
        // Alt-F4, Alt-Space, Alt-Escape and Control-Escape are Windows': left alone, the system closes the window, opens its menu, goes to the next window or opens the Start menu.
        if crate::keymap::windows::left_to_the_system(&event.keystroke.key, &event.keystroke.modifiers) {
            return;
        }
        // A key brings the pane to its rows: typing takes it to the live screen, and what is typed is not to land between two rows.
        self.settle_smooth(cx);
        // A link to another program that asks first has the keys: Return opens it this once, Escape lets it go, and the program hears neither.
        if self.pending_link.is_some() {
            let keystroke = &event.keystroke;
            let modifiers = &keystroke.modifiers;
            if !modifiers.control && !modifiers.alt && !modifiers.platform {
                match keystroke.key.as_str() {
                    "enter" => {
                        self.confirm_link(false, cx);
                        cx.stop_propagation();
                        return;
                    }
                    "escape" => {
                        self.cancel_link(cx);
                        cx.stop_propagation();
                        return;
                    }
                    _ => {}
                }
            }
            cx.stop_propagation();
            return;
        }
        if self.pending_paste.is_some() {
            let keystroke = &event.keystroke;
            let modifiers = &keystroke.modifiers;
            if !modifiers.control && !modifiers.alt && !modifiers.platform {
                match keystroke.key.as_str() {
                    "enter" => {
                        self.confirm_paste(cx);
                        cx.stop_propagation();
                        return;
                    }
                    "escape" => {
                        self.cancel_paste(cx);
                        cx.stop_propagation();
                        return;
                    }
                    _ => {}
                }
            }
            cx.stop_propagation();
            return;
        }
        // A pane that stands back in time has the keys: Escape brings it to Now, and the program hears none of them (`replay`).
        if self.replay.as_ref().is_some_and(|replay| replay.back()) {
            let keystroke = &event.keystroke;
            let modifiers = &keystroke.modifiers;
            if keystroke.key == "escape" && !modifiers.control && !modifiers.alt && !modifiers.platform {
                cx.emit(TerminalViewEvent::ReplayNow);
            } else {
                cx.emit(TerminalViewEvent::Said(tr!("Typing is off while the pane shows an earlier time. Escape goes back to Now.").to_string()));
            }
            cx.stop_propagation();
            return;
        }
        // Copy mode has the keys: they move its cursor over what the pane keeps, and the program hears none of them (`copy_mode`).
        if self.copy_mode.is_some() {
            self.copy_mode_key(&event.keystroke, cx);
            cx.stop_propagation();
            return;
        }
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;

        // While text is being composed the keys are the input method's, and the system hands them to it first: one that
        // gets here was declined by it, and is not the program's either. Escape ends the composition. A chord with
        // Control or Command is not part of one.
        if self.marked_text.is_some() && !modifiers.control && !modifiers.platform {
            if keystroke.key == "escape" {
                self.marked_text = None;
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }

        // Shift with a paging key scrolls the history instead of going to the
        // program, unless the program has its own screen.
        if modifiers.shift
            && !modifiers.control
            && !modifiers.alt
            && !modifiers.platform
            && !mode.contains(TermMode::ALT_SCREEN)
        {
            let scroll = match keystroke.key.as_str() {
                "pageup" => Some(Scroll::PageUp),
                "pagedown" => Some(Scroll::PageDown),
                "home" => Some(Scroll::Top),
                "end" => Some(Scroll::Bottom),
                _ => None,
            };
            if let Some(scroll) = scroll {
                self.terminal.read(cx).scroll(scroll);
                cx.notify();
                cx.stop_propagation();
                return;
            }
        }

        // Command with End or Home goes to the newest line or to the oldest of the history, as it does in Cursor's terminal and in the Mac's own; a program that has its own
        // screen keeps the keys.
        if let Some(scroll) = command_scroll::of(keystroke, mode) {
            self.terminal.read(cx).scroll(scroll);
            cx.notify();
            cx.stop_propagation();
            return;
        }

        // The rest of a command that is shown in grey is taken with → (or End,
        // or Ctrl-F, or Ctrl-E, as in fish), or a word of it with ⌥→ (⌥F). On Windows the window's own Alt-arrows move between the panes (`windows.rs`), so
        // the word is taken with Ctrl-→ there, the step by a word of that system (`keymap::typeahead_keys::word_key`), and Alt-F still takes it.
        let key = keystroke.key.as_str();
        let plain = !modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.shift;
        let only_control = modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.shift;
        let only_alt = modifiers.alt && !modifiers.control && !modifiers.platform && !modifiers.shift;
        let all = (plain && matches!(key, "right" | "end")) || (only_control && matches!(key, "f" | "e"));
        let by_word = (only_alt && matches!(key, "right" | "f")) || (cfg!(windows) && only_control && key == "right");
        if all || by_word {
            let found = {
                let terminal = self.terminal.read(cx);
                let term = terminal.term.lock();
                self.suggestion_for(&term, cx)
            };
            if let Some(found) = found {
                let text = if by_word { suggest::first_word(&found.text) } else { found.text.as_str() };
                suggest::learn();
                self.terminal.read(cx).input(text.as_bytes().to_vec());
                cx.emit(TerminalViewEvent::Typed);
                cx.stop_propagation();
                return;
            }
        }

        // The list that Tab opened takes the keys that move in it.
        if self.offer.is_some() && self.offer_key(keystroke, cx) {
            cx.stop_propagation();
            return;
        }
        // Tab at a zsh or fish prompt asks what the line can be completed with.
        if key == "tab" && plain && let Some((line, dir, shell)) = self.line_for_tab(cx) {
            // A second Tab while the shell is asked is not another question.
            if self.asking.is_none() {
                self.ask_for_the_list(line, dir, shell, cx);
            }
            cx.stop_propagation();
            return;
        }

        // Control-C and Control-V as they are pressed on Windows: C copies what is selected (and is the interrupt when nothing is), and V pastes unless a
        // program has the screen to itself (`keymap::windows::press`). On a Mac and on Linux both go to the program, as they always did.
        if cfg!(windows) && only_control && matches!(key, "c" | "v") && self.copy_or_paste_by_key(key == "c", mode, cx) {
            cx.stop_propagation();
            return;
        }

        if only_control && key == "c" {
            let tsp_busy = {
                let terminal = self.terminal.read(cx);
                terminal.tsp().is_running() || terminal.ask.as_ref().is_some_and(|ask| ask.id.is_some())
            };
            if tsp_busy {
                self.terminal.update(cx, |terminal, cx| {
                    terminal.stop(cx);
                });
                cx.emit(TerminalViewEvent::Typed);
                cx.stop_propagation();
                return;
            }
        }

        // What the system means for the text goes to the pane as text: the character that AltGr makes (`types_with_altgr`) and an accent that waits for its letter (`is_a_dead_key`).
        if types_with_altgr(keystroke) || is_a_dead_key(event) {
            self.remember_press(keystroke, true, mode);
            return;
        }
        let kind = if event.is_held { keys::Event::Repeat } else { keys::Event::Press };
        let told = keys::encode_event(keystroke, mode, self.option_is_alt(keystroke), kind);
        // The keyboard came here while a key that another pane heard was held, and the key repeats: a program that hears of releases never saw it go down, so it is told of no repeat, and no release is told to it
        // for the key either. The pane takes the repeat, so that it is not typed as text, and the key stays that pane's, which is told when it is let go of (`taken_presses`).
        if press == taken_presses::Press::Theirs && told.is_some() && mode.contains(TermMode::REPORT_EVENT_TYPES) {
            cx.stop_propagation();
            return;
        }
        self.remember_press(keystroke, told.is_none(), mode);
        if let Some(bytes) = told {
            self.note_key(keystroke, cx);
            let typed = echo::Typed::of(&keystroke.key, &bytes);
            let sent = self.terminal.read(cx).input_typed(bytes);
            self.echo_ahead_after_key(typed, sent, cx);
            cx.emit(TerminalViewEvent::Typed);
            cx.stop_propagation();
        }
    }

    /// Whether the Option key held with this press is Alt, by the pane's choice of side (`option_key`). The old yes or no still rules first: a pane
    /// whose `option_as_meta` is false types the layout's characters, whatever side is said.
    fn option_is_alt(&self, keystroke: &gpui_kit::Keystroke) -> bool {
        if !self.option_as_meta {
            return false;
        }
        let key = if self.option_key == crate::config::OptionKey::Special { crate::config::OptionKey::Alt } else { self.option_key };
        keys::option_is_alt(key, keystroke)
    }

    /// What became of a press, for its release (`text_keys`): on a PC, a program that hears of releases is told of none for a key whose press it was not told of (it went to the text, the pane took it for
    /// itself or the system kept it), and a key that it was told of is no longer one that it was not.
    fn remember_press(&mut self, keystroke: &gpui_kit::Keystroke, left_to_text: bool, mode: TermMode) {
        if crate::os_words::windows_keys() && mode.contains(TermMode::REPORT_EVENT_TYPES) {
            self.text_keys.pressed(&keystroke.key, left_to_text);
        }
    }

    /// A key is let go. Only a program that asked, with the kitty keyboard protocol, is told.
    fn key_up(&mut self, event: &KeyUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        // A press that a binding ran, that a wait took, that was made in another element or that the system kept (the key of the Quick Terminal, the Tab of Alt-Tab) came to no pane: its release comes to
        // whatever has the keyboard now, and tells of no key. The release of a press that came to another pane (the keyboard moved between the two) is that pane's: it is told, if it is still there, once,
        // and this pane tells its program of no key (`taken_presses`).
        let taken = match taken_presses::released(&event.keystroke.key, cx.entity_id()) {
            taken_presses::Release::Own => false,
            taken_presses::Release::Nobody => true,
            taken_presses::Release::Theirs(owner) => {
                if let Some(owner) = owner.upgrade() {
                    owner.update(cx, |owner, cx| owner.let_go(&event.keystroke, false, cx));
                }
                true
            }
        };
        if self.let_go(&event.keystroke, taken, cx) {
            cx.stop_propagation();
        }
    }

    /// What the program of this pane is told when `keystroke` is let go, and whether it was told. `taken` says that the release is no key's to tell: the press was taken before it came to a pane, or came to
    /// another one (`taken_presses`). The pane that heard the press asks itself the rest, wherever the keyboard is by then (`taken_presses::hand_over`), so every way that a program is kept from a release is here.
    fn let_go(&mut self, keystroke: &gpui_kit::Keystroke, taken: bool, cx: &mut Context<Self>) -> bool {
        // The keys of copy mode are not the program's, a release of one included.
        if self.copy_mode.is_some() {
            return false;
        }
        let mode = self.mode(cx);
        // What went to the text (what AltGr types, an accent, the letter that it made, the space that ended it, a letter of another alphabet) told the program of no key: its release is no key's either,
        // whatever the key says once the layout is done with the press (`text_keys`).
        let left_to_text = self.text_keys.released(&keystroke.key);
        if !mode.contains(TermMode::REPORT_EVENT_TYPES) || left_to_text || taken || types_with_altgr(keystroke) {
            return false;
        }
        let keystroke = if swap_keys::on() { swap_keys::keystroke(keystroke) } else { keystroke.clone() };
        let Some(bytes) = keys::encode_event(&keystroke, mode, self.option_is_alt(&keystroke), keys::Event::Release) else {
            return false;
        };
        self.terminal.read(cx).write(bytes);
        true
    }

    // ---- the rest of a command ---------------------------------------------

    /// Whether what is in front is a shell with a prompt: not a program with a
    /// screen of its own. (Not for use while the screen is locked: it locks it.)
    fn at_prompt(&self, cx: &App) -> bool {
        self.at_prompt_with(self.mode(cx), cx)
    }

    /// The same, with the mode of a screen that is already in hand.
    fn at_prompt_with(&self, mode: TermMode, cx: &App) -> bool {
        self.terminal.read(cx).process.as_deref().is_none_or(is_shell) && !mode.contains(TermMode::ALT_SCREEN)
    }

    /// Where the cursor is on the screen.
    fn cursor(&self, cx: &App) -> GridPoint {
        self.terminal.read(cx).term.lock().grid().cursor.point
    }

    /// A key goes to the shell: what it does to the line that is being typed, and what is noted of the line that Enter runs.
    fn note_key(&mut self, keystroke: &gpui_kit::Keystroke, cx: &App) {
        if !self.suggest && !self.tab_menu {
            return;
        }
        let modifiers = &keystroke.modifiers;
        let effect = Effect::of(&keystroke.key, modifiers.control, modifiers.alt, modifiers.platform);
        let at_prompt = self.at_prompt(cx);
        if self.suggest && at_prompt {
            let plain = !modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.shift;
            self.note_the_command(&keystroke.key, plain, effect, cx);
        }
        self.typing = if at_prompt { self.typing.key(effect, self.cursor(cx)) } else { Typing::Fresh };
    }

    /// Text goes to the shell, typed or pasted.
    fn note_text(&mut self, text: &str, cx: &App) {
        if !self.suggest && !self.tab_menu {
            return;
        }
        let at_prompt = self.at_prompt(cx);
        if self.suggest && at_prompt && self.typing == Typing::Fresh {
            self.note_the_end_of_the_last_command(cx);
        }
        self.typing = if !at_prompt {
            Typing::Fresh
        } else if text.contains(['\n', '\r']) {
            // A paste of lines runs them.
            Typing::Fresh
        } else {
            self.typing.typed(self.cursor(cx))
        };
    }

    // ---- what the hint learns -------------------------------------------------

    /// What a key at a prompt means for Cursio's record of what ran: the first key of a line is when the end of the last
    /// command is read (the shell has said how it ended by the time its next prompt is there to type at), and Enter on a
    /// line that is followed from its first key is the line that was sent.
    fn note_the_command(&mut self, key: &str, plain: bool, effect: Effect, cx: &App) {
        if self.typing == Typing::Fresh && effect != Effect::Ends {
            self.note_the_end_of_the_last_command(cx);
        }
        if key == "enter" && plain && effect == Effect::Ends && matches!(self.typing, Typing::From(_)) {
            self.sent = self.command_being_sent(cx);
        }
    }

    /// The line that Enter sends now, as it is on the screen between where it began and the cursor, with the folder it is
    /// sent from and how many commands had ended; nothing for a line that is not whole (the cursor is not at its end), is
    /// blank, or has no folder that is known.
    fn command_being_sent(&self, cx: &App) -> Option<typeahead::Sent> {
        let folder = self.folder(cx)?;
        let terminal = self.terminal.read(cx);
        let term = terminal.term.lock();
        let (cursor, line) = suggest::typed_at(&term, self.typing)?;
        suggest::room_after(&term, cursor)?;
        if line.trim().is_empty() {
            return None;
        }
        let ended_before = crate::marks::marks(&term).iter().filter(|mark| mark.ended.is_some()).count();
        Some(typeahead::Sent { at: crate::marks::now(), folder, line, ended_before })
    }

    /// The command that was sent is put in the record with the way it ended, as far as the shell said one.
    fn note_the_end_of_the_last_command(&mut self, cx: &App) {
        let Some(sent) = self.sent.take() else {
            return;
        };
        let Some(cache) = self.history.as_ref() else {
            return;
        };
        let ended: Vec<Option<i32>> = {
            let terminal = self.terminal.read(cx);
            let term = terminal.term.lock();
            crate::marks::marks(&term).into_iter().filter(|mark| mark.ended.is_some()).map(|mark| mark.exit).collect()
        };
        cache.own().note(sent.at, &sent.folder, &sent.line, sent.outcome(&ended));
    }

    // ---- what the pointer rests on --------------------------------------------

    /// The grey rest of a command, and what is drawn beside it, as an element of no colour for the pointer to rest on: the
    /// window's own tooltip then says where the text came from and which keys take it, `TIP_BESIDE` off it as every other
    /// does (`widgets::tip_rows_of`). A text that is another one is another element, so that the card of the old one is not
    /// left up for a text it is not about.
    fn hint_rest(&self) -> Option<gpui_kit::AnyElement> {
        use crate::widgets::TipBeside as _;
        use std::hash::{DefaultHasher, Hash as _, Hasher as _};
        let area = self.hint_area.as_ref()?;
        let bounds = area.bounds;
        let origin = self.geometry.bounds.origin;
        let rows = crate::keymap::typeahead_keys::card(&area.why)
            .into_iter()
            .map(|(words, key)| (SharedString::from(words), key.map(SharedString::from)))
            .collect();
        let mut id = DefaultHasher::new();
        area.text.hash(&mut id);
        let rest = div()
            .id(("terminal-hint", id.finish() as usize))
            .absolute()
            .left(bounds.origin.x - origin.x)
            .top(bounds.origin.y - origin.y)
            .w(bounds.size.width)
            .h(bounds.size.height)
            .tip_beside(crate::widgets::tip_rows_of(rows, None, self.theme));
        Some(probe::named(rest, || "terminal-hint".to_string()).into_any_element())
    }

    /// `Loading from NAME` at the top left of a pane of another Computer that is still blank, waiting for the server's picture of it (`Terminal::loading_from`,
    /// `t5` of `build97_p3_threads_browser_computers`): over a slow line that is a long wait, and a blank pane looks dead. It is the faint ink of what is
    /// not the program's, it is no element for the pointer (a click and the keys go to the pane under it), and it goes with the first screen.
    fn loading_line(&self, cx: &App) -> Option<gpui_kit::AnyElement> {
        let name = self.terminal.read(cx).loading_from()?;
        let line = div()
            .absolute()
            .left(px(12.0))
            .top(px(8.0))
            .text_size(px(12.0))
            .text_color(self.theme.text_faint)
            .child(SharedString::from(loading_words(&name)));
        Some(probe::named(line, || "terminal-loading".to_string()).into_any_element())
    }

    /// The rest of a command that could follow what is typed at the prompt of
    /// the screen `term`, which is what the shell in the pane is showing.
    pub fn suggestion_for<T: alacritty_terminal::event::EventListener>(
        &self,
        term: &alacritty_terminal::term::Term<T>,
        cx: &App,
    ) -> Option<Suggestion> {
        // The screen is locked by whoever asks: it is not locked again here.
        // The list that Tab opened is what is offered while it is open.
        if !self.suggest || self.offer.is_some() || self.copy_mode.is_some() || !self.at_prompt_with(*term.mode(), cx) || self.letters_stand_ahead(cx) {
            return None;
        }
        let cache = self.history.as_ref()?;
        // The shell that is there: its own commands are the ones that count.
        let name = self.terminal.read(cx).process.clone().unwrap_or_else(crate::pty::shell_name);
        let kind = history::Kind::of(&name).or_else(|| cache.is_there().then_some(history::Kind::Zsh))?;
        let past = cache.past(kind);
        let own = cache.own().runs();
        let folder = self.folder(cx);
        let now = crate::marks::now();
        suggest::suggest(term, self.typing, |typed| {
            let evidence = typeahead::Evidence {
                shell: &past.commands,
                counts: &past.counts,
                runs: &own,
                folder: folder.as_deref(),
                now,
            };
            typeahead::pick(typed, &evidence)
        })
    }

    /// The folder the shell in this pane is in, when it said: where a command that is run now is run, and so where the
    /// commands that were run before are looked for first.
    fn folder(&self, cx: &App) -> Option<String> {
        self.terminal.read(cx).cwd.as_ref().map(|folder| folder.to_string_lossy().into_owned())
    }

    // ---- what Tab offers -----------------------------------------------------

    /// The line before the cursor and the folder the shell is in, and which
    /// shell it is, when Tab is to ask what it can be completed with: a zsh or
    /// a fish at a prompt, on this Mac or on a computer that tells of its own,
    /// with something typed and nothing after the cursor. (fish draws what it
    /// suggests after the cursor, and that is not in the way.)
    fn line_for_tab(&self, cx: &App) -> Option<(String, PathBuf, history::Kind)> {
        if !self.tab_menu {
            return None;
        }
        let terminal = self.terminal.read(cx);
        let shell = terminal
            .process
            .as_deref()
            .and_then(history::Kind::of)
            .filter(|kind| matches!(kind, history::Kind::Zsh | history::Kind::Fish))?;
        if self.far.is_none() && !complete::available_for(shell) {
            return None;
        }
        let (typed, ok) = {
            let term = terminal.term.lock();
            if !self.at_prompt_with(*term.mode(), cx) {
                return None;
            }
            let (cursor, typed) = suggest::typed_at(&term, self.typing)?;
            (typed, shell == history::Kind::Fish || suggest::room_after(&term, cursor).is_some())
        };
        if !ok || typed.trim().is_empty() {
            return None;
        }
        // On another computer the folder is the one it said; this Mac's home is not its home.
        let dir = match self.far {
            Some(_) => terminal.cwd.clone()?,
            None => terminal.cwd.clone().or_else(crate::procinfo::home)?,
        };
        Some((typed, dir, shell))
    }

    /// The shell is asked, out of the way of the window, what `line` can be
    /// completed with.
    fn ask_for_the_list(&mut self, line: String, dir: PathBuf, shell: history::Kind, cx: &mut Context<Self>) {
        self.asked += 1;
        let turn = self.asked;
        let question = line.clone();
        let far = self.far.clone();
        self.asking = Some(cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    match far {
                        Some(far) => far
                            .ask(crate::far::Question::Complete {
                                dir: crate::far::text_of(&dir),
                                line: question,
                                // zsh is what a computer that is not told otherwise asks.
                                shell: (shell != history::Kind::Zsh).then(|| shell.name().to_string()),
                            })
                            .map(|told| told.words),
                        None => complete::candidates_in(shell, &dir, &question),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| this.listed(turn, line, answer, cx));
        }));
    }

    /// The shell has answered. Two words or more are a list to choose from; one or
    /// none, or no answer, and Tab goes to the shell, which does what it
    /// always did.
    fn listed(&mut self, turn: u64, line: String, answer: Result<Vec<Candidate>, String>, cx: &mut Context<Self>) {
        if turn != self.asked {
            return;
        }
        self.asking = None;
        // More was typed since: the answer is for another line, and Tab is not
        // pressed again for them.
        let same = {
            let terminal = self.terminal.read(cx);
            let term = terminal.term.lock();
            suggest::typed_at(&term, self.typing).is_some_and(|(_, typed)| typed == line)
        };
        if !same {
            return;
        }
        let word = line[complete::word_start(&line)..].to_string();
        let choices = Choices::new(answer.unwrap_or_default(), &word);
        if choices.len() >= 2 {
            self.offer = Some(choices);
            cx.notify();
        } else {
            self.terminal.read(cx).input(b"\t".to_vec());
        }
    }

    /// A key while the list is open. Whether the list took it: the keys that
    /// move in it, take from it, or close it. Letters, and what erases them,
    /// are the shell's as always, and the list follows them.
    fn offer_key(&mut self, keystroke: &gpui_kit::Keystroke, cx: &mut Context<Self>) -> bool {
        let modifiers = &keystroke.modifiers;
        let key = keystroke.key.as_str();
        let plain = !modifiers.control && !modifiers.alt && !modifiers.platform;
        let only_control = modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.shift;
        let Some(choices) = self.offer.as_mut() else {
            return false;
        };
        match key {
            "down" if plain => choices.step(1),
            "up" if plain => choices.step(-1),
            "tab" if plain => choices.step(if modifiers.shift { -1 } else { 1 }),
            "n" if only_control => choices.step(1),
            "p" if only_control => choices.step(-1),
            "pagedown" if plain => choices.step(complete::ROWS as isize),
            "pageup" if plain => choices.step(-(complete::ROWS as isize)),
            "escape" => self.offer = None,
            "enter" if plain && !modifiers.shift => {
                self.take_from_list(None, cx);
            }
            "backspace" if plain => {
                // The shell erases it as always; the list stays while it is
                // still for the line.
                if !choices.erase() {
                    self.offer = None;
                }
                cx.notify();
                return false;
            }
            // Something that is typed: the text comes by the input method.
            _ if plain && keystroke.key_char.is_some() => return false,
            // Any other key is for the shell, and the list is done.
            _ => {
                self.offer = None;
                cx.notify();
                return false;
            }
        }
        cx.notify();
        true
    }

    /// Takes a word of the list, the chosen one or the `at`th: it is typed in
    /// place of what was, and the list is done.
    fn take_from_list(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let Some(choices) = self.offer.take() else {
            return;
        };
        let text = match at {
            Some(index) => choices.take_at(index),
            None => choices.take(),
        };
        if let Some(text) = text {
            self.note_text(&text, cx);
            self.terminal.read(cx).input(text.into_bytes());
            cx.emit(TerminalViewEvent::Typed);
        }
        cx.notify();
    }

    /// Text goes to the shell: what is typed narrows the list that is open,
    /// or ends it.
    fn narrow_list(&mut self, text: &str) {
        if let Some(choices) = self.offer.as_mut()
            && !choices.type_text(text)
        {
            self.offer = None;
        }
    }

    /// The list that is open, as a test reads it: how many words, which is
    /// chosen, and the first of them.
    pub fn offer_text(&self) -> Option<String> {
        let choices = self.offer.as_ref()?;
        let shown = choices.shown();
        let list: Vec<String> = shown
            .iter()
            .take(complete::ROWS)
            .enumerate()
            .map(|(row, candidate)| {
                let mark = if choices.first() + row == choices.picked() { "*" } else { "" };
                let note = if candidate.note.is_empty() { String::new() } else { format!(" ({})", candidate.note) };
                format!("{mark}{}{note}", candidate.word)
            })
            .collect();
        Some(format!("{} words after {:?}, chosen {}: {}", shown.len(), choices.word(), choices.picked() + 1, list.join(" | ")))
    }

    /// The list that Tab opened, below the word that is typed, or above it
    /// where there is no room below. What is shown of each word is its last
    /// step, with the letters that are typed of it marked.
    fn offer_view(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        use crate::design::keys_line;
        use gpui_kit::{FontWeight, relative};
        let choices = self.offer.as_ref()?;
        let theme = self.theme;
        let (cell, bounds) = (self.geometry.cell, self.geometry.bounds);
        let (cell_w, cell_h) = (f32::from(cell.width), f32::from(cell.height));
        if cell_w < 1.0 || cell_h < 1.0 {
            return None;
        }
        let shown = choices.shown();
        if shown.is_empty() {
            return None;
        }
        // The cursor's row, and the cell the last step of the word begins in.
        let (row, column) = {
            let terminal = self.terminal.read(cx);
            let term = terminal.term.lock();
            let cursor = term.grid().cursor.point;
            (cursor.line.0.max(0) as usize, cursor.column.0)
        };
        let tail = choices.word().rsplit('/').next().unwrap_or("").to_string();
        let tail_cells: usize = tail.chars().map(suggest::width).sum();
        let (view_w, view_h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));

        const ROW: f32 = 24.0;
        const PAD: f32 = 4.0;
        let rows = shown.len().min(complete::ROWS);
        let height = rows as f32 * ROW + keys_line::HEIGHT + PAD * 2.0;
        // As wide as what is in view needs: the words in a column of their
        // own, and what each is for after it.
        let seen = || shown.iter().skip(choices.first()).take(rows);
        let label_w = seen().map(|candidate| candidate.label().chars().count()).max().unwrap_or(0).min(32) as f32 * 7.55;
        let note_w = seen().map(|candidate| candidate.note.chars().count()).max().unwrap_or(0).min(60) as f32 * 6.0;
        let wanted = PAD * 2.0 + 16.0 + 14.0 + 8.0 + label_w + if note_w > 0.0 { 12.0 + note_w } else { 0.0 } + 12.0;
        let width = wanted.clamp(260.0, 580.0).min((view_w - 16.0).max(180.0));
        let left = (column.saturating_sub(tail_cells) as f32 * cell_w - 8.0).clamp(4.0, (view_w - width - 4.0).max(4.0));
        let below = (row + 1) as f32 * cell_h;
        let top = if below + height + 4.0 <= view_h {
            below + 2.0
        } else if row as f32 * cell_h >= height + 4.0 {
            row as f32 * cell_h - height - 2.0
        } else {
            (view_h - height - 4.0).max(0.0)
        };

        let first = choices.first();
        let picked = choices.picked();
        // A list that is only the first part of what there is (a folder of very many names) says so with a plus.
        let total = format!("{}{}", shown.len(), if choices.is_cut() { "+" } else { "" });
        let mono = self.font_family.clone();
        let list = shown.iter().enumerate().skip(first).take(rows).map(|(index, candidate)| {
            let label = candidate.label();
            let (hit, rest) = if !tail.is_empty() && label.starts_with(&tail) { label.split_at(tail.len()) } else { ("", label) };
            let (hit, rest) = (SharedString::from(hit.to_string()), SharedString::from(rest.to_string()));
            let chosen = index == picked;
            div()
                .id(("offer", index))
                .h(px(ROW))
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .shaped(Form::Chip)
                .cursor_pointer()
                .when(chosen, |row| row.bg(design::selected(&theme, Tone::Floating)))
                .when(!chosen, |row| crate::controls::fade_fill(row, theme.pill_hover))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.take_from_list(Some(index), cx);
                    }),
                )
                .child(
                    div().size(px(crate::controls::ICON)).flex_none().flex().items_center().justify_center().when(candidate.dir, |icon| {
                        icon.child(crate::workspace::glyph(crate::assets::FOLDER, crate::controls::ICON, theme.text_dim))
                    }),
                )
                .child(
                    div()
                        .flex_none()
                        .min_w(px(label_w))
                        .mr(px(4.0))
                        .flex()
                        .font_family(mono.clone())
                        .text_size(px(12.5))
                        .whitespace_nowrap()
                        .text_color(theme.text)
                        .child(div().font_weight(FontWeight::BOLD).child(hit))
                        .child(rest),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(11.5))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(candidate.note.clone())),
                )
        });
        Some(
            div()
                .id("tab-menu")
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .max_w(relative(1.0))
                .p(px(PAD))
                .flex()
                .flex_col()
                .shaped(Form::Popup)
                .bg(theme.overlay)
                .shadow(vec![BoxShadow {
                    color: gpui_kit::black().opacity(0.16),
                    offset: point(px(0.0), px(6.0)),
                    blur_radius: px(18.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
                .edge(&theme, design::Tone::Floating)
                // The pane behind is not for the mouse while it is over the list.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                    cx.stop_propagation();
                    let up = f32::from(event.delta.pixel_delta(px(16.0)).y) > 0.0;
                    if let Some(choices) = this.offer.as_mut() {
                        choices.step(if up { -1 } else { 1 });
                        cx.notify();
                    }
                }))
                .children(list)
                .child(keys_line::foot(&theme, Tone::Floating, |line| {
                    line.justify_between().child(SharedString::from(keys_line::words(keys_line::COMPLETIONS))).child(SharedString::from(format!("{}/{}", picked + 1, total)))
                }))
                .into_any_element(),
        )
    }

    /// Presses keys in the program one after another, as a person would: a dialog that reads one key at a time would
    /// take them all at once for one.
    pub(crate) fn press(&mut self, keys: Vec<Press>, cx: &mut Context<Self>) {
        let mut iter = keys.into_iter();
        let Some(first) = iter.next() else {
            return;
        };
        self.terminal.update(cx, |terminal, cx| {
            let application = terminal.mode().contains(TermMode::APP_CURSOR);
            let bytes = first.bytes(application);
            let is_tsp_cmd = bytes.starts_with(b"\x1b]7770;");
            terminal.input(bytes);
            if is_tsp_cmd {
                terminal.clear_tsp_ask(cx);
            }
            terminal.acknowledge(cx);
        });
        let rest: Vec<Press> = iter.collect();
        if rest.is_empty() {
            return;
        }
        let terminal = self.terminal.downgrade();
        cx.spawn(async move |_, cx| {
            for key in rest {
                cx.background_executor().timer(std::time::Duration::from_millis(80)).await;
                let sent = terminal.update(cx, |terminal, cx| {
                    let application = terminal.mode().contains(TermMode::APP_CURSOR);
                    terminal.input(key.bytes(application));
                    terminal.acknowledge(cx);
                });
                if sent.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// The Ask dialog of a program that speaks the Tern Surface Protocol (see `tsp`), drawn over its pane. What a click
    /// does is press the keys that do the same in the program's own dialog: it is the program that moves its cursor.
    fn ask_view(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        use gpui_kit::{FontWeight, relative};
        let Some(ask) = self.terminal.read(cx).ask.clone() else {
            probe::forget_named("tsp-ask");
            return None;
        };
        // A window that draws the document draws the dialog too, over this (`tsp_view`).
        if self.terminal.read(cx).tsp_doc.is_open() {
            return None;
        }
        let theme = self.theme;
        let view = cx.entity();
        let click = move |keys: Vec<Press>| {
            let view = view.clone();
            move |_: &MouseDownEvent, _: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                view.update(cx, |this, cx| this.press(keys.clone(), cx));
            }
        };
        let tabs = (ask.tabs.len() > 1).then(|| {
            let chips = ask.tabs.iter().enumerate().map(|(at, tab)| {
                let chip = div()
                    .id(("tsp-ask-tab", at))
                    .px(px(9.0))
                    .py(px(3.0))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .when(tab.active, |chip| chip.bg(theme.pill_active).text_color(theme.text))
                    .when(!tab.active, |chip| crate::controls::fade_fill(chip.text_color(theme.text_dim), theme.pill_hover))
                    .on_mouse_down(MouseButton::Left, click(ask.tab(at)))
                    .child(SharedString::from(tab.label.clone()));
                probe::named(chip, move || format!("tsp-ask-tab-{at}"))
            });
            div().flex().flex_wrap().gap(px(4.0)).children(chips)
        });
        let rows = ask.options.iter().enumerate().map(|(at, option)| {
            let here = ask.cursor == Some(at);
            let marker = match (ask.multi && !option.other, option.checked) {
                (true, true) => "\u{2611}",
                (true, false) => "\u{2610}",
                (false, true) => "\u{25cf}",
                (false, false) => "\u{25cb}",
            };
            let row = div()
                .id(("tsp-ask-option", at))
                .px(px(8.0))
                .py(px(5.0))
                .shaped(Form::Chip)
                .flex()
                .gap(px(8.0))
                .cursor_pointer()
                .when(here, |row| row.bg(design::selected(&theme, Tone::Floating)))
                .when(!here, |row| crate::controls::fade_fill(row, theme.pill_hover))
                .on_mouse_down(MouseButton::Left, click(ask.pick(at)))
                .child(div().flex_none().w(px(16.0)).text_color(if here { theme.text } else { theme.text_faint }).child(marker))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(SharedString::from(option.label.clone()))
                                .when_some(option.mark.clone(), |line, mark| {
                                    line.child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(mark)))
                                }),
                        )
                        .when_some(option.detail.clone(), |col, detail| {
                            col.child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(detail)))
                        }),
                );
            probe::named(row, move || format!("tsp-ask-option-{at}"))
        });
        let review = ask.review.iter().map(|(question, answer)| {
            div()
                .flex()
                .gap(px(10.0))
                .px(px(8.0))
                .child(div().flex_none().text_color(theme.text_dim).child(SharedString::from(question.clone())))
                .child(div().min_w_0().child(SharedString::from(answer.clone())))
        });
        let buttons = ask.actions.iter().enumerate().filter(|(_, action)| !ask.act(&action.act).is_empty()).map(|(at, action)| {
            let primary = action.act == "submit";
            let button = div()
                .id(("tsp-ask-action", at))
                .px(px(12.0))
                .py(px(5.0))
                .shaped(Form::Chip)
                .flex()
                .items_center()
                .gap(px(6.0))
                .cursor_pointer()
                .text_size(px(12.5))
                .when(primary, |button| button.bg(theme.pick).text_color(theme.on_pick))
                // The Thread's ask card has no rim on its quiet button: a step lit over the card, and the next step while it is pointed at (`ask_card::weighed`).
                .when(!primary, |button| {
                    crate::controls::fade_fill(button.bg(design::selected(&theme, Tone::Floating)).text_color(theme.text), design::pressed(&theme, Tone::Floating))
                })
                .on_mouse_down(MouseButton::Left, click(ask.act(&action.act)))
                .child(SharedString::from(action.label.clone()))
                .when_some(action.keys.clone(), |button, keys| {
                    button.child(div().text_size(px(10.5)).opacity(0.7).child(SharedString::from(keys)))
                });
            let name = format!("tsp-ask-{}", action.act);
            probe::named(button, move || name)
        });
        let card = div()
            .id("tsp-ask")
            .w(px(540.0))
            .max_w(relative(0.94))
            .p(px(10.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .shaped(Form::Control)
            .tone(&theme, Tone::Floating)
            .text_size(px(13.0))
            .text_color(theme.text)
            // The pane behind is not for the mouse while it is over the dialog.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when_some(tabs, |card, tabs| card.child(tabs))
            .when(!ask.question.is_empty(), |card| {
                card.child(div().px(px(8.0)).font_weight(FontWeight::BOLD).child(SharedString::from(ask.question.clone())))
            })
            .when_some(ask.warning.clone(), |card, warning| {
                card.child(div().px(px(8.0)).text_color(theme.warn).child(SharedString::from(warning)))
            })
            .children(rows)
            .children(review)
            .when_some(ask.preview.clone(), |card, preview| {
                card.child(div().px(px(8.0)).text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(preview)))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(4.0))
                    .child(div().text_size(px(10.5)).text_color(theme.text_faint).child(SharedString::from(ask.countdown.clone().unwrap_or_default())))
                    .child(div().flex().gap(px(8.0)).children(buttons)),
            );
        Some(
            div()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(12.0))
                .flex()
                .justify_center()
                .child(probe::named(card, || "tsp-ask".to_string()))
                .into_any_element(),
        )
    }

    /// The rest of a command that is shown now in grey and where it came from, for tests.
    pub fn hint_now(&self, cx: &App) -> Option<(String, typeahead::Why)> {
        let terminal = self.terminal.read(cx);
        let term = terminal.term.lock();
        self.suggestion_for(&term, cx).map(|found| (found.text, found.why))
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        if self.offer.take().is_some() {
            cx.notify();
        }
        // The left click that only brings the window to the front (`first_mouse`: the system says so) gives the pane the keyboard and is nothing else: what is selected stays selected, no selection begins
        // where the pointer came down, and a program that asked for the mouse is not told of the press. The right button's menu and the middle button's paste are what they were (b1850, B7).
        if event.first_mouse && event.button == MouseButton::Left {
            return;
        }
        // A press of the pointer ends copy mode where the view is: what it selects next is the pointer's own selection.
        self.leave_copy_mode(true, cx);
        let button = match event.button {
            MouseButton::Left => Button::Left,
            MouseButton::Middle => Button::Middle,
            MouseButton::Right => Button::Right,
            _ => return,
        };
        // An earlier press that was never let go of (the pointer left the pane) is no click any more.
        self.alt_press = None;

        // ⌘-click opens a link (Ctrl-click on a PC, as in Windows Terminal), even in a program that takes the mouse. A path of a file is the window's to open (in the viewer, at its
        // line): it is never given to `open`, which would hand a plain word to the system, and nothing of the click goes to the program.
        if button == Button::Left && crate::keymap::windows::secondary(&event.modifiers)
            && let Some(link) = self.link_under(event.position, cx) {
                self.open_target(&link.uri, link.file.as_ref(), cx);
                return;
            }

        let mode = self.mode(cx);
        // Shift hands the mouse back to the terminal for selecting.
        if mode.intersects(TermMode::MOUSE_MODE) && !event.modifiers.shift {
            self.report(MouseAction::Press(button), event.position, &event.modifiers, cx);
            self.reported_button = Some(button);
            self.last_reported_cell = Some(self.cell_at(event.position, cx));
            return;
        }

        if button == Button::Right {
            // The menu of the pane on a Mac, and on Windows what Windows Terminal's right click does: copy what is selected, paste when nothing is (`windows::right_click`; Shift
            // with the click, the menu key and Shift-F10 are the ways to the menu there).
            use crate::keymap::windows::{RightClick, right_click};
            let selection = self.terminal.read(cx).selection_rows().is_some();
            match right_click(selection, event.modifiers.shift) {
                RightClick::Menu => cx.emit(TerminalViewEvent::Menu(event.position)),
                RightClick::Copy => {
                    self.copy_selection(cx);
                }
                RightClick::Paste => self.paste_text(cx),
            }
            return;
        }
        if button == Button::Left {
            let (point, side) = self.grid_point(event.position, cx);
            // An Option-click at a prompt begins a block selection as it always did and takes the cursor of the line to the cell when the button is let go (`alt_click.rs`).
            self.alt_press = self.alt_click_begins(event, point, cx);
            // Shift with a click takes what is selected on to the click, as in every editor; a double or a triple
            // click has its own idea of what to select.
            let extended = event.modifiers.shift
                && event.click_count <= 1
                && self.terminal.read(cx).extend_selection(point, side);
            if !extended {
                if event.click_count == 2 {
                    let word_range = {
                        let terminal = self.terminal.read(cx);
                        let term = terminal.term.lock();
                        crate::osc::word_in_term(&term, point)
                    };
                    let terminal = self.terminal.read(cx);
                    if let Some((start, end)) = word_range {
                        terminal.begin_selection(SelectionType::Simple, start, Side::Left);
                        terminal.update_selection(end, Side::Right);
                    } else {
                        terminal.begin_selection(SelectionType::Semantic, point, side);
                    }
                } else {
                    let kind = match event.click_count {
                        0 | 1 if event.modifiers.alt => SelectionType::Block,
                        0 | 1 => SelectionType::Simple,
                        _ => SelectionType::Lines,
                    };
                    self.terminal.read(cx).begin_selection(kind, point, side);
                }
            }
            self.selecting = true;
            self.drag_to = None;
            cx.notify();
        } else if button == Button::Middle {
            self.paste_text(cx);
        }
    }

    pub fn mouse_moved(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let inside = self.geometry.bounds.contains(&event.position);
        self.pointer = inside.then_some(event.position);
        self.update_link(crate::keymap::windows::secondary(&event.modifiers) && event.pressed_button.is_none(), cx);
        let covered = self.pointer_covered(event.position, window);
        self.hover_blocks(event.position, covered, cx);

        if self.selecting && event.pressed_button == Some(MouseButton::Left) {
            // Dragging past the top or bottom edge scrolls the history, and goes on doing so while the pointer rests there.
            self.drag_to = Some(event.position);
            self.drag_selection(event.position, cx);
            if !self.geometry.bounds.contains(&event.position) {
                self.keep_scrolling(cx);
            } else {
                self.autoscroll = None;
            }
            return;
        }

        let mode = self.mode(cx);
        if !mode.intersects(TermMode::MOUSE_MODE) || event.modifiers.shift {
            return;
        }
        let inside = self.geometry.bounds.contains(&event.position);
        if !inside && self.reported_button.is_none() {
            return;
        }
        let cell = self.cell_at(event.position, cx);
        if self.last_reported_cell == Some(cell) {
            return;
        }
        self.last_reported_cell = Some(cell);
        self.report(
            MouseAction::Motion(self.reported_button),
            event.position,
            &event.modifiers,
            cx,
        );
    }

    pub fn mouse_released(&mut self, event: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.selecting && event.button == MouseButton::Left {
            self.selecting = false;
            self.drag_to = None;
            self.scrolled_for_drag = None;
            self.autoscroll = None;
            // A click that selected nothing copies nothing: the clipboard
            // keeps what it had.
            if self.copy_on_select {
                self.copy_selection(cx);
            }
            cx.notify();
        }
        if let Some(button) = self.reported_button.take() {
            self.report(MouseAction::Release(button), event.position, &event.modifiers, cx);
            self.last_reported_cell = None;
        }
        if event.button == MouseButton::Left
            && let Some(press) = self.alt_press.take()
        {
            self.alt_click_release(press, event, cx);
        }
    }

    /// The button that brings the pane back to its live screen while it looks into its history (`jump_button`): none at the bottom, on the
    /// alternate screen (a program there has no history of its own to come back from) and in a pane that is too narrow for it.
    fn jump_button(&mut self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let (offset, alternate) = {
            let term = self.terminal.read(cx).term.lock();
            (term.grid().display_offset(), term.mode().contains(TermMode::ALT_SCREEN))
        };
        // The width is the one of the frame before: the view lays itself out as it paints.
        if !crate::jump_button::shows(offset, alternate, f32::from(self.geometry.bounds.size.width)) {
            crate::probe::forget_exact(crate::jump_button::NAME);
            return None;
        }
        Some(crate::jump_button::button(&self.theme, cx.listener(|this, _: &MouseDownEvent, window, cx| {
            // The press is the button's: the pane under it is not pressed and begins no selection.
            cx.stop_propagation();
            this.back_to_live(window, cx);
        })))
    }

    /// The note of a pane that another window holds at another size (`size_note`): none while this window has the pane's size, and none in a pane
    /// that is too narrow for it. A press on it takes the pane at this window's size.
    fn size_note(&mut self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        // The width is the one of the frame before: the view lays itself out as it paints.
        let width = f32::from(self.geometry.bounds.size.width);
        let held = self.ceded.filter(|_| crate::size_note::shows(width));
        let Some(held) = held else {
            crate::probe::forget_exact(crate::size_note::NAME);
            return None;
        };
        Some(crate::size_note::note(&self.theme, held, width, cx.listener(|this, _: &MouseDownEvent, window, cx| {
            // The press is the note's: the pane under it begins no selection.
            cx.stop_propagation();
            this.terminal.update(cx, |terminal, _| terminal.take_size());
            window.focus(&this.focus, cx);
            cx.notify();
        })))
    }

    /// The live screen, as typing brings it, and the pane has the keys again; a selection that was being dragged out of the pane no longer
    /// scrolls the history.
    fn back_to_live(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.autoscroll = None;
        self.terminal.read(cx).show_live_screen();
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// How far below its row the pane draws its rows, in points: what the wheel moves it by (`smooth`) and what a drag of its size leaves
    /// (`resize_glide`), as the last frame had them. Nothing for a pane that moves by whole rows and is not being resized.
    pub fn shift(&self) -> f32 {
        self.smooth.drawn() + self.glide.drawn()
    }

    /// The part of `shift` that is the wheel's: the element adds what the frame's own resize leaves to it.
    pub(crate) fn scroll_shift(&self) -> f32 {
        self.smooth.drawn()
    }

    /// What `[terminal]` says about the pane's size being dragged: the next frame is drawn so.
    pub fn set_resize_look(&mut self, look: crate::resize_look::ResizeLook, cx: &mut Context<Self>) {
        if self.resize_look != look {
            self.resize_look = look;
            cx.notify();
        }
    }

    /// The room round the text at the sides, in points, as the config says it (`config::padding_of` has held it to its range). The pane's body is laid
    /// out with it by the window, so the grid is made again at the next frame and the program is told the new size once.
    pub fn set_padding(&mut self, padding: f32, cx: &mut Context<Self>) {
        if (self.padding - padding).abs() > f32::EPSILON {
            self.padding = padding;
            cx.notify();
        }
    }

    /// The room under the last row of the text, in points, as the config says it (`config::padding_y_of` has held it to its range). Laid out by the
    /// window as `set_padding` is: the grid is made again at the next frame.
    pub fn set_padding_y(&mut self, padding_y: f32, cx: &mut Context<Self>) {
        if (self.padding_y - padding_y).abs() > f32::EPSILON {
            self.padding_y = padding_y;
            cx.notify();
        }
    }

    /// Where the text stands in the pane, as `[terminal] grid_anchor` says: the next frame draws the rows from there. The program is told no size for it.
    pub fn set_anchor(&mut self, anchor: crate::config::GridAnchor, cx: &mut Context<Self>) {
        if self.anchor != anchor {
            self.anchor = anchor;
            cx.notify();
        }
    }

    /// When the bar over the history is drawn, as `[terminal]` says: the next frame draws it so.
    pub fn set_scrollbar(&mut self, scrollbar: crate::config::ScrollbarSetting, cx: &mut Context<Self>) {
        if self.scrollbar != scrollbar {
            self.scrollbar = scrollbar;
            cx.notify();
        }
    }

    /// The library's scrollbar over the pane, shown always (`terminal.scrollbar = "always"`): its thumb stays wherever there is history to scroll, and
    /// is taken hold of there. `automatic` is the library's own layer (`vertical_scrollbar`, which follows the application's way of showing a bar), and
    /// `never` has none.
    fn scrollbar_layer(&self) -> gpui_kit::AnyElement {
        let bar = Scrollbar::new(&self.bar).id("terminal-scrollbar").axis(ScrollbarAxis::Vertical).viewport_from_layout().mode(ScrollbarMode::Always);
        probe::named(div().absolute().inset_0().child(bar), || "terminal-scrollbar".to_string()).into_any_element()
    }

    /// Which lenses have their doors shown, as `[terminal]` says: what a block offers (`mask_lenses`) changes at the next frame, and a lens
    /// that is at work stays offered (`lens_shown`).
    pub fn set_lenses(&mut self, lenses: crate::config::LensDoors, cx: &mut Context<Self>) {
        if self.lenses != lenses {
            self.lenses = lenses;
            cx.notify();
        }
    }

    /// Whether the door of a lens is shown on a block: the lens's switch is on, or the lens is at work on that block already, and then the way
    /// back from it is always there. A lens that is off and not at work is not on the block at all.
    fn lens_shown(&self, lens: crate::blocks::OutputLens, key: i64, cx: &App) -> bool {
        use crate::blocks::OutputLens;
        let on = match lens {
            OutputLens::Json => self.lenses.json,
            OutputLens::Stacktrace => self.lenses.stacktrace,
            OutputLens::Long => self.lenses.long,
            // The lenses of a program have no switch: they are in the menu of the blocks of those programs only.
            OutputLens::Tree => true,
            OutputLens::Listing => true,
        };
        on || match lens {
            OutputLens::Long => self.terminal.read(cx).is_folded(key as u64),
            _ => self.lens_at_work(key),
        }
    }

    /// The blocks in view as the pane offers them: a block whose lens has no door shown has none.
    fn mask_lenses(&self, ticks: &mut [Tick], cx: &App) {
        for tick in ticks {
            if let Some(lens) = tick.lens
                && !self.lens_shown(lens, Self::block_key(tick), cx)
            {
                tick.lens = None;
            }
        }
    }

    /// How much room the strip of a block has left of the text: all of its 12 points where the padding is 12 or more, what the padding
    /// is where that is less.
    pub(crate) fn strip_room(&self) -> f32 {
        self.padding.clamp(0.0, STRIP_ROOM)
    }

    /// What `[terminal]` says about scrolling: how far a turn of the wheel goes, whether a pane moves by the pixel, and whether a
    /// trackpad may pull it past the ends of its history. What was in motion goes to whole rows at once when the way is changed.
    pub fn set_scrolling(&mut self, speed: f32, smooth: bool, overscroll: bool) {
        if self.smooth_scroll != smooth || self.smooth.elastic != overscroll {
            self.smooth.reset();
        }
        self.wheel_speed = speed;
        self.smooth_scroll = smooth;
        self.smooth.elastic = overscroll;
    }

    /// Whether the wheel moves this pane by the pixel: `smooth_scroll` is on and the window wants motion, no program has the mouse
    /// or a screen of its own, and no block is folded (a pane with a fold is not the lines of the grid one for one, and moves by rows).
    fn moves_by_the_pixel(&self, mode: TermMode, reported: bool, cx: &App) -> bool {
        self.smooth_scroll
            && widgets::moves()
            && !reported
            && !mode.contains(TermMode::ALT_SCREEN)
            && self.geometry.cell.height >= px(1.0)
            && self.terminal.read(cx).shown_folds().is_empty()
    }

    /// How many rows of the history lie each way beyond what the pane shows.
    fn smooth_room(&self, cx: &App) -> smooth::Room {
        let terminal = self.terminal.read(cx);
        let term = terminal.term.lock();
        let (offset, history) = (term.grid().display_offset(), term.grid().history_size());
        smooth::Room { back: history.saturating_sub(offset), forward: offset }
    }

    /// An event of the wheel for a pane that moves by the pixel: a trackpad's points move it as they are, and the steps of a wheel that
    /// has notches are whole rows, owed and paid over the frames that follow (`advance_smooth`).
    fn scroll_by_the_pixel(&mut self, event: &ScrollEvent, cell_h: f32, cx: &mut Context<Self>) {
        let now = widgets::now();
        match event.delta {
            ScrollDelta::Lines(_) => {
                // A speed under 1 takes several notches for a row, as it does where rows are whole.
                self.scroll_remainder += wheel::lines(event.delta, cell_h, self.wheel_speed, event.modifiers.alt);
                let whole = self.scroll_remainder.trunc();
                self.scroll_remainder -= whole;
                if whole != 0.0 {
                    self.smooth.glide(whole * cell_h, now);
                }
            }
            ScrollDelta::Pixels(_) => {
                let by = wheel::pixels(event.delta, cell_h, self.wheel_speed, event.modifiers.alt);
                let rows = self.smooth.push(by, now, cell_h, self.smooth_room(cx));
                if rows != 0 {
                    self.terminal.read(cx).scroll_rows(rows);
                }
            }
        }
        cx.notify();
    }

    /// Back to whole rows at once, as a key or a paste brings the pane to the live screen.
    fn settle_smooth(&mut self, cx: &mut Context<Self>) {
        if self.smooth.active() {
            self.smooth.reset();
            cx.notify();
        }
    }

    /// Works the pixel's way out for the frame that is being made: pays what a wheel's steps owe, settles on a row when a hand is
    /// still, and asks for the next frame while any of it is going on (and for no other reason).
    fn advance_smooth(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.smooth.active() {
            return;
        }
        let cell_h = f32::from(self.geometry.cell.height);
        if !self.smooth_scroll
            || !widgets::moves()
            || cell_h < 1.0
            || self.mode(cx).contains(TermMode::ALT_SCREEN)
            || !self.terminal.read(cx).shown_folds().is_empty()
        {
            self.smooth.reset();
            return;
        }
        let rows = self.smooth.advance(widgets::now(), cell_h, self.smooth_room(cx));
        if rows != 0 {
            self.terminal.read(cx).scroll_rows(rows);
        }
        if self.smooth.active() {
            #[cfg(test)]
            {
                self.smooth_asks += 1;
            }
            window.request_animation_frame();
        }
    }

    fn scroll_wheel(&mut self, event: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let cell_h = f32::from(self.geometry.cell.height).max(1.0);
        let mode = self.mode(cx);
        // A program that asked for the mouse is told of the wheel and decides for itself what it does: Option goes to it as the
        // modifier it is. Where the pane scrolls (its history, or the arrows of a program like less) Option makes it faster.
        let reported = mode.intersects(TermMode::MOUSE_MODE) && !event.modifiers.shift;
        if self.moves_by_the_pixel(mode, reported, cx) {
            self.scroll_by_the_pixel(event, cell_h, cx);
            cx.stop_propagation();
            return;
        }
        // What the pixel's way had in hand is over: a program took the mouse or its own screen, or a block was folded.
        if self.smooth.active() {
            self.smooth.reset();
            cx.notify();
        }
        let lines = wheel::lines(event.delta, cell_h, self.wheel_speed, event.modifiers.alt && !reported);
        self.scroll_remainder += lines;
        let whole = self.scroll_remainder.trunc();
        self.scroll_remainder -= whole;
        let count = whole as i32;
        if count == 0 {
            return;
        }

        let up = count > 0;
        if reported {
            let action = if up {
                MouseAction::WheelUp
            } else {
                MouseAction::WheelDown
            };
            for _ in 0..count.unsigned_abs() {
                self.report(action, event.position, &event.modifiers, cx);
            }
        } else if mode.contains(TermMode::ALT_SCREEN) && mode.contains(TermMode::ALTERNATE_SCROLL) {
            // Programs with their own screen but no mouse support (less)
            // still scroll with the wheel: it becomes arrow keys.
            let arrow: &[u8] = match (up, mode.contains(TermMode::APP_CURSOR)) {
                (true, true) => b"\x1bOA",
                (true, false) => b"\x1b[A",
                (false, true) => b"\x1bOB",
                (false, false) => b"\x1b[B",
            };
            let terminal = self.terminal.read(cx);
            for _ in 0..count.unsigned_abs() {
                terminal.write(arrow);
            }
        } else if wheel::eases(event.delta, self.smooth_scroll) && widgets::moves() {
            // The first frame of the step moves at once, the rest follow on a timer (`keep_easing`); a window that is asked
            // for less motion, and a scripted run, take the step whole below.
            self.eased = self.eased.saturating_add(count);
            if self.easing.is_none() && self.step_ease(cx) {
                self.keep_easing(cx);
            }
        } else {
            self.terminal.read(cx).scroll_rows(count);
            cx.notify();
        }
        cx.stop_propagation();
    }

    /// Moves the next part of the eased steps of the wheel (`wheel::ease_step` of what is still to move) and says whether
    /// there is more.
    fn step_ease(&mut self, cx: &mut Context<Self>) -> bool {
        let step = wheel::ease_step(self.eased);
        if step == 0 {
            return false;
        }
        self.eased -= step;
        self.terminal.read(cx).scroll(Scroll::Delta(step));
        cx.notify();
        self.eased != 0
    }

    /// Moves what is left of the eased steps frame by frame until nothing is. Only called where `widgets::moves()`, so a
    /// scripted run has no background timer.
    fn keep_easing(&mut self, cx: &mut Context<Self>) {
        if self.easing.is_some() {
            return;
        }
        self.easing = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(wheel::EASE_FRAME).await;
                // Whether there is more and letting go of the timer are decided in one turn, so that a step that comes in
                // between is never left standing with no timer to move it.
                let more = this
                    .update(cx, |this, cx| {
                        let more = this.step_ease(cx);
                        if !more {
                            this.easing = None;
                        }
                        more
                    })
                    .unwrap_or(false);
                if !more {
                    break;
                }
            }
        }));
    }

    /// Files dropped on the terminal arrive as their paths, quoted for the
    /// shell, as if pasted. On another computer the files themselves are what
    /// is wanted there, and the window is told of them.
    fn drop_paths(&mut self, paths: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        // The drop comes out of the system's own loop for a drag: the window looks, as it does after a wake, whether it kept drawing.
        crate::frame_watch::after_a_drop(window, paths.paths().len(), cx);
        if self.far.is_some() && !paths.paths().is_empty() {
            cx.emit(TerminalViewEvent::Dropped(paths.paths().to_vec()));
            return;
        }
        let program = self.terminal.read(cx).program.clone();
        let Some(mut text) = quoted_paths(paths.paths(), program.as_deref()) else {
            cx.emit(TerminalViewEvent::NotTyped);
            return;
        };
        if text.is_empty() {
            return;
        }
        text.push(' ');
        window.focus(&self.focus, cx);
        self.note_text(&text, cx);
        self.terminal.read(cx).paste(&text);
    }

    fn copy(&mut self, _: &CopySelection, _window: &mut Window, cx: &mut Context<Self>) {
        self.copy_selection(cx);
    }

    /// Control-C (`copy`) or Control-V where Control is the pane's own key (Windows), as `keymap::windows::press` says for what is selected and for the screen
    /// the pane has. Whether the press was taken: one that is not goes on to the program, as every key does. A selection that has nothing to copy (blanks
    /// alone) is not one: the key is the program's.
    fn copy_or_paste_by_key(&mut self, copy: bool, mode: TermMode, cx: &mut Context<Self>) -> bool {
        use crate::keymap::windows::{Control, PaneDo, press};
        let selection = self.terminal.read(cx).selection_rows().is_some();
        let control = if copy { Control::C } else { Control::V };
        match press(control, selection, mode.contains(TermMode::ALT_SCREEN)) {
            PaneDo::Copy => self.copy_selection(cx),
            PaneDo::Paste => {
                self.paste_text(cx);
                true
            }
            PaneDo::Send => false,
        }
    }

    /// Puts what is selected on the clipboard, and says so to whoever holds
    /// the view. Nothing selected, nothing copied.
    pub fn copy_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(text) = self.terminal.read(cx).selection_text() else {
            return false;
        };
        let chars = text.chars().count();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied(chars, cx);
        true
    }

    /// What was selected went to the clipboard: the cells that were copied flash, where motion is wanted and the setting lets them (`copy_flash`),
    /// and whoever holds the view says `Copied` either way. A second copy begins the flash again.
    fn copied(&mut self, chars: usize, cx: &mut Context<Self>) {
        if self.flash_copies && crate::widgets::moves() {
            self.copy_flash.start(crate::widgets::now());
        }
        cx.emit(TerminalViewEvent::Copied(chars));
        cx.notify();
    }

    fn paste(&mut self, _: &PasteClipboard, _window: &mut Window, cx: &mut Context<Self>) {
        self.paste_text(cx);
    }

    pub fn paste_text(&mut self, cx: &mut Context<Self>) {
        self.settle_smooth(cx);
        let Some(item) = cx.read_from_clipboard() else { return };
        match item.text() {
            Some(text) => self.paste_string(&text, cx),
            // A picture and no words: whether a program here reads it is for the window to say, which knows what runs in each pane.
            None if crate::chat_ui::is_picture_alone(&item) => cx.emit(TerminalViewEvent::PictureOnly),
            None => {}
        }
    }

    /// Types Ctrl+V for the program, as this screen is typed that key (`keys::word_bytes`: the one byte a terminal takes, or the words of the kitty
    /// protocol where the program turned it on). The window asks for it where an agent runs and the clipboard holds a picture and no words: the
    /// agent's own screen reads the picture itself when it is pressed Ctrl+V (b858).
    pub fn press_ctrl_v(&mut self, cx: &mut Context<Self>) {
        let mode = self.mode(cx);
        if let Some(bytes) = keys::word_bytes("ctrl-v", mode) {
            self.terminal.read(cx).input_typed(bytes);
            cx.emit(TerminalViewEvent::Typed);
        }
    }

    pub fn paste_string(&mut self, text: &str, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        // Text for the program is for the program: copy mode ends first, and the paste takes the pane to the live screen as it always does.
        self.leave_copy_mode(true, cx);
        self.cursor.touch(crate::cursor_kit::clock(cx));
        let bracketed = self.mode(cx).contains(TermMode::BRACKETED_PASTE);
        if let Some(lines) = needs_paste_confirm(text, bracketed, self.paste_confirm) {
            self.pending_paste = Some(text.to_string());
            self.paste_card = Some((lines, paste_card_words(text, lines), holds_hidden(text)));
            cx.notify();
            return;
        }
        self.pending_paste = None;
        self.paste_card = None;
        self.note_text(text, cx);
        self.terminal.read(cx).paste(text);
    }

    pub fn confirm_paste(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.pending_paste.take() {
            self.paste_card = None;
            self.note_text(&text, cx);
            self.terminal.read(cx).paste(&text);
            cx.notify();
        }
    }

    pub fn cancel_paste(&mut self, cx: &mut Context<Self>) {
        if self.pending_paste.take().is_some() {
            self.paste_card = None;
            cx.notify();
        }
    }

    fn paste_confirm_view(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let (Some(_), Some((lines, preview, hidden))) = (self.pending_paste.as_ref(), self.paste_card.as_ref()) else {
            probe::forget_named("paste-confirm");
            return None;
        };
        let theme = self.theme;
        let cancel_btn = probe::named(
            crate::controls::fade_fill(
                div()
                    .id("paste-confirm-cancel")
                    .px(px(12.0))
                    .py(px(5.0))
                    .shaped(Form::Chip)
                    // The button has no fill at rest: it stands on the card, which is what floats, so its edge is that fill's.
                    .edged(design::edge_on(&theme, design::fill(&theme, Tone::Floating)))
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .cursor_pointer(),
                theme.pill_hover,
            )
            .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.cancel_paste(cx);
                    }),
                )
                .child(tr!("Cancel")),
            || "paste-confirm-cancel".to_string(),
        );
        let ok_btn = probe::named(
            div()
                .id("paste-confirm-ok")
                .px(px(12.0))
                .py(px(5.0))
                .shaped(Form::Chip)
                .bg(theme.pick)
                .text_size(px(12.5))
                .text_color(theme.on_pick)
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.confirm_paste(cx);
                    }),
                )
                .child(tr!(PASTE_ANYWAY)),
            || "paste-confirm-ok".to_string(),
        );
        let card = div()
            .id("paste-confirm")
            .w(px(460.0))
            .max_w(gpui_kit::relative(0.92))
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .shaped(Form::Panel)
            .tone(&theme, Tone::Floating)
            .text_size(px(13.0))
            .text_color(theme.text)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(SharedString::from(tr_n!(*lines, "Paste {n} line into the terminal?", "Paste {n} lines into the terminal?"))),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .child(tr!(PASTE_DANGER)),
            )
            .children(hidden.then(|| div().text_size(px(12.0)).text_color(theme.text_dim).child(tr!(PASTE_HIDDEN))))
            .child(
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .shaped(Form::Chip)
                    .tone(&theme, Tone::Sunken)
                    .font_family(self.font_family.clone())
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .child(preview.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(2.0))
                    .child(div().text_size(px(11.0)).text_color(theme.text_faint).child(tr!("Enter to paste · Esc to cancel")))
                    .child(div().flex().gap(px(8.0)).child(cancel_btn).child(ok_btn)),
            );
        Some(
            div()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(14.0))
                .flex()
                .justify_center()
                .child(probe::named(card, || "paste-confirm".to_string()))
                .into_any_element(),
        )
    }

    fn select_all(&mut self, _: &SelectAllText, _window: &mut Window, cx: &mut Context<Self>) {
        self.select_everything(cx);
    }

    /// Selects all there is on the screen and in what has scrolled off it.
    pub fn select_everything(&mut self, cx: &mut Context<Self>) {
        self.terminal.read(cx).select_all();
        cx.notify();
    }

    fn clear(&mut self, _: &ClearScreen, _window: &mut Window, cx: &mut Context<Self>) {
        self.terminal.read(cx).clear_screen();
        cx.notify();
    }

    /// A `[keys]` entry that types a key (`send-ctrl-u`, `keymap::send`, b648): the bytes of that key for the screen this pane has now, as
    /// `keys::word_bytes` says them. An entry whose key is no key was left out when the keys were bound, so there is nothing to type for it.
    fn send_key(&mut self, action: &SendKey, _window: &mut Window, cx: &mut Context<Self>) {
        let mode = self.mode(cx);
        if let Some(bytes) = keys::word_bytes(&action.0, mode) {
            self.terminal.read(cx).input_typed(bytes);
            cx.emit(TerminalViewEvent::Typed);
            cx.stop_propagation();
        }
    }

    fn previous_prompt(&mut self, _: &PreviousPrompt, _window: &mut Window, cx: &mut Context<Self>) {
        self.step_to_prompt(true, cx);
    }

    fn next_prompt(&mut self, _: &NextPrompt, _window: &mut Window, cx: &mut Context<Self>) {
        self.step_to_prompt(false, cx);
    }

    /// Scrolls to the prompt before or after the view. Where the shell has said of none that way, the key was not for the
    /// view, and goes on to the program (a full-screen one has no prompts to find).
    fn step_to_prompt(&mut self, previous: bool, cx: &mut Context<Self>) -> bool {
        if self.terminal.read(cx).jump_to_prompt(previous) {
            cx.notify();
            true
        } else {
            cx.propagate();
            false
        }
    }

    fn select_last_output(&mut self, _: &SelectLastOutput, _window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal.read(cx).select_last_output() {
            cx.notify();
        } else {
            cx.propagate();
        }
    }

    fn copy_last_output(&mut self, _: &CopyLastOutput, _window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal.read(cx).select_last_output() && self.copy_selection(cx) {
            cx.notify();
        } else {
            cx.propagate();
        }
    }
}

/// How long a running block's tick breathes after the command began, and for how long since a command was run it still
/// does: a command that goes on for hours (an agent started at the prompt) is not a reason for the window to draw
/// frames all that time.
const BREATHES: std::time::Duration = std::time::Duration::from_secs(20);

/// How many breaths there are in that time (one a second), and how far a breath goes towards the ground at the deepest.
const BREATHS_IN_ALL: f32 = 20.0;
const BREATH: f32 = 0.6;

/// How wide the mark of a block is, and the most room it is clicked in (the padding of the pane, left of the text: 12 points at most,
/// and what there is of it where `terminal.padding_x` is less, `TerminalView::strip_room`). Under `STRIP_LEAST` points of room there is no strip.
const STRIP: f32 = 4.0;
const STRIP_ROOM: f32 = 12.0;
const STRIP_LEAST: f32 = 6.0;

/// The pane's rows and the strip beside them as one box: where the pointer is on a block (`hover_blocks`), and the box that the frame
/// inserts to ask whether something in front of them takes the pointer (`TerminalView::shield`). `room` is the strip's, as `strip_room` says.
pub(crate) fn strip_bounds(bounds: Bounds<Pixels>, room: f32) -> Bounds<Pixels> {
    Bounds {
        origin: point(bounds.origin.x - px(room), bounds.origin.y),
        size: size(bounds.size.width + px(room), bounds.size.height),
    }
}

/// What stands on a block: the chip of one that failed is 22 points tall, centred in a slot of 24 on the block's first row, so it stands a
/// point above the middle of the row, where it stood before the buttons that shared the row went.
const CHIP: f32 = 22.0;
const CHIP_SLOT: f32 = 24.0;

/// How far a tone of the ground goes towards the text for the strip of a block that ended well, at rest and while the pointer
/// is on the block, at the least; and how well a strip must read against the ground (the web's ratio of two colours), which
/// carries it further on a scheme whose text is itself not far from its ground.
const STRIP_REST: (f32, f32) = (0.30, 2.0);
const STRIP_LIT: (f32, f32) = (0.55, 3.0);
const STRIP_SEEN: f32 = 3.0;

/// Whether there is an agent in the window that a failed command's error can be taken to: said by the window each time it
/// draws its panes (`Workspace::agent_around`), since a pane's view knows its own terminal and not the others. Until it is
/// said (a terminal on its own, a test) there is none, and a failed block has no chip at rest.
#[cfg(not(test))]
static AGENT_AROUND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
std::thread_local! {
    static AGENT_AROUND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn set_agent_around(here: bool) {
    #[cfg(not(test))]
    AGENT_AROUND.store(here, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    AGENT_AROUND.with(|slot| slot.set(here));
}

fn agent_around() -> bool {
    #[cfg(not(test))]
    {
        AGENT_AROUND.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(test)]
    {
        AGENT_AROUND.with(std::cell::Cell::get)
    }
}

/// What a block's strip is filled with. A tone, and not a colour of its own: the ground a step of the way towards the text
/// for a block that ended well (further while the pointer is on it), the theme's red for one that did not, its accent for one
/// that still runs, each carried towards the text as far as it takes to read against the ground. Solid, never see-through.
pub(crate) fn strip_tone(theme: &Theme, status: Status, lit: bool) -> Hsla {
    let ground = theme.raised;
    let toward = |from: Hsla, least: f32, floor: f32| {
        let mut step = least;
        let mut tone = mix(from, theme.text, step);
        while contrast(tone, ground) < floor && step < 1.0 {
            step = (step + 0.05).min(1.0);
            tone = mix(from, theme.text, step);
        }
        tone
    };
    match status {
        Status::Done => {
            let (least, floor) = if lit { STRIP_LIT } else { STRIP_REST };
            toward(ground, least, floor)
        }
        Status::Failed => toward(over(theme.danger, ground), 0.0, STRIP_SEEN),
        Status::Running => toward(over(theme.working(), ground), 0.0, STRIP_SEEN),
    }
}

/// What the pointer lights the row of a fold with: the window's one hover, the text's ink at 6 per cent laid over the pane as it is drawn
/// (`design::wash`). It is no tone: `hover` of `Raised` is solid, the pane's own tone a step lit, and the pane's card is drawn a little
/// see-through, so on Cursio Light it came out 241 on a pane that the picture has as 240 (the tone is 255) and the pointer showed nothing.
fn fold_row_hover(theme: &Theme) -> Hsla {
    design::wash(theme)
}

/// A tree lens at work on a block: the tree read from its output, and the lines of it that are closed.
struct TreeOpen {
    tree: tree_lens::Tree,
    closed: std::collections::HashSet<usize>,
}

/// How many blocks keep a tree that was read from them: the oldest is let go of when one more is asked for.
const MOST_TREES: usize = 8;

/// How many rows up the history the palette looks for a block of a lens of a program.
const LENS_REACH: i32 = 5_000;

/// A block of the last frame, as far as what its chip needs of it.
#[derive(Clone, Copy)]
struct BlockAt {
    /// Its number among the blocks in view, which the names of its chip end with.
    at: usize,
    /// The row it began on in the grid, which the terminal knows it by.
    line: Line,
    /// What it is known by from one frame to the next (`block_key`).
    key: i64,
}

impl TerminalView {
    /// Which of the blocks that begin in view are there, as ticks, and how far the view is scrolled back: a scan of the
    /// rows in view, and not of what is above them.
    fn visible_ticks(&self, cx: &App) -> (Vec<Tick>, i32, Option<Screen>) {
        let terminal = self.terminal.read(cx);
        let keys = terminal.shown_folds().to_vec();
        let term = terminal.term.lock();
        let offset = term.grid().display_offset() as i32;
        let rows = term.screen_lines() as i32;
        // With blocks folded the pane covers more of the grid than it has rows, and the blocks that begin there are in view.
        let screen = terminal.screen_in(&term, &keys);
        let (top, bottom) = screen.as_ref().and_then(Screen::lines).unwrap_or((-offset, rows - 1 - offset));
        (cmdblocks::ticks(&term, Line(top), Line(bottom)), offset, screen)
    }

    /// The pointer came to another block, or left them: the strip of the block it is on is lit, and that of the one it left is let
    /// go. A block is its rows, from the prompt to the last row of what it printed, and the strip beside them.
    fn hover_blocks(&mut self, position: Point<Pixels>, covered: bool, cx: &mut Context<Self>) {
        if !self.terminal.read(cx).command_blocks {
            return;
        }
        let cell_h = f32::from(self.geometry.cell.height);
        let bounds = self.geometry.bounds;
        // A pointer that something lies over (a float's frame) is not on the block under it, though the move reaches the pane's listener.
        let row = (!covered && strip_bounds(bounds, self.strip_room()).contains(&position) && cell_h >= 1.0)
            .then(|| (f32::from(position.y - bounds.origin.y) / cell_h).floor() as i32);
        let block = row.and_then(|row| self.block_spans.iter().find(|(first, last)| (*first..=*last).contains(&row)).map(|(first, _)| *first));
        if block != self.hover_block {
            self.hover_block = block;
            cx.notify();
        }
    }

    /// Whether the pointer at `position` is over the pane or its strip and something in front of them takes it: a float's frame, a menu, the
    /// palette (they block the pointer, `occlude`). The box that the last frame inserted for the pane and the strip is then in the frame but
    /// not among what the pointer hits (`should_handle_scroll` does not look at the last input being the keyboard's, as `is_hovered` does).
    pub(crate) fn pointer_covered(&self, position: Point<Pixels>, window: &Window) -> bool {
        let Some(shield) = self.shield.as_ref() else {
            return false;
        };
        shield.bounds.intersect(&shield.content_mask.bounds).contains(&position) && !shield.should_handle_scroll(window)
    }

    /// The block that the pointer was lit on is let go when the pointer is over something that took it: a float that lands over a pointer at
    /// rest makes no move for the pane to hear, so every frame that the pane draws asks.
    pub(crate) fn let_go_covered_block(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.hover_block.is_some() && self.pointer_covered(window.mouse_position(), window) {
            self.hover_block = None;
            cx.notify();
        }
    }

    /// The strip along the left edge, in the padding of the pane, with a tick at the row each block began on (a tone of the
    /// ground when it ended well, the theme's red when it did not, its accent, breathing for a while, when it still runs),
    /// and the chip of a block that failed. It is laid over the pane, and moves nothing in it: the text grid is where it was.
    fn blocks_view(&mut self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        for name in ["block-gutter-", "block-fix", "block-lens-", "block-transient-", "block-tree-"] {
            probe::forget_named(name);
        }
        let cell_h = f32::from(self.geometry.cell.height);
        self.block_spans.clear();
        let transient_enabled = self.terminal.read(cx).transient_prompts;
        if !self.terminal.read(cx).command_blocks || cell_h < 1.0 {
            return Vec::new();
        }
        let (mut ticks, offset, screen) = self.visible_ticks(cx);
        self.mask_lenses(&mut ticks, cx);
        // The row of the pane that a line of the grid is on: the scroll alone, or what the folds leave of the pane.
        let row_of = |line: i32| -> i32 { screen.as_ref().map_or(line + offset, |screen| screen.row_near(line)) };
        self.block_spans = ticks
            .iter()
            .map(|tick| {
                let (first, last) = tick.rows();
                (row_of(first.0), row_of(last.0))
            })
            .collect();
        let theme = self.theme;
        let taken = self.mode(cx).intersects(TermMode::MOUSE_MODE) || self.selecting;
        let agent = agent_around();
        let mut laid = Vec::new();
        for (at, tick) in ticks.iter().enumerate() {
            let first_row = row_of(tick.line.0);
            let top = first_row as f32 * cell_h;
            let block = BlockAt { at, line: tick.line, key: Self::block_key(tick) };
            let hovered = self.hover_block == Some(first_row);
            if self.strip_room() >= STRIP_LEAST {
                laid.push(self.strip(block, tick, top, cell_h, hovered, cx));
            }
            if transient_enabled
                && tick.line < tick.command_line
                && let Some(transient) = self.terminal.read(cx).transient_prompt_for_tick(tick)
            {
                let span_h = (transient.spanned_rows() as f32 * cell_h).max(cell_h);
                let right_color = if tick.status == Status::Failed { theme.danger } else { theme.text_dim };
                let bar = div()
                    .id(("block-transient", at))
                    .absolute()
                    .left(px(0.0))
                    .right(px(8.0))
                    .top(px(top))
                    .h(px(span_h))
                    .px(px(6.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .shaped(Form::Chip)
                    .bg(design::hover(&theme, Tone::Raised))
                    .font_family(self.font_family.clone())
                    .text_size(self.font_size)
                    .child(
                        div()
                            .text_color(theme.text)
                            .child(SharedString::from(transient.left)),
                    )
                    .when(!transient.right.is_empty(), |bar| {
                        bar.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(right_color)
                                .child(SharedString::from(transient.right)),
                        )
                    });
                laid.push(probe::named(bar, move || format!("block-transient-{at}")).into_any_element());
            }
            if !taken && cmdblocks::asks_agent(tick.status, agent) {
                laid.push(self.fix_chip(block, first_row, top, cell_h, cx));
            }
            if let Some((lens, formatted)) = self.active_lenses.get(&block.key)
                && let Some((first_out, last_out)) = tick.output_range
            {
                let out_top = row_of(first_out.0).max(0) as f32 * cell_h;
                let block_rows = (last_out.0 - first_out.0 + 1).max(1) as usize;
                let out_rows = block_rows.max(2) as f32;
                let out_h = (out_rows * cell_h).max(cell_h * 2.0);
                let mono = self.font_family.clone();
                // A table stands on the rows of the grid as the lines of a tree do, so that a listing of as many lines as the block has covers the block and
                // nothing under it (a table that is a line too long for its block gives up its heading, `fitted`); formatted JSON keeps the looser lines of a text.
                // A table of more lines than the block has rows (the 40 names of `ls -m` over its five rows), or of lines wider than the pane, is cut at the card's
                // edge, the pane's side and the block's foot, and not left to grow over the commands under it (his A994 on b1707: the smallest of the three ways).
                let on_grid = *lens == crate::blocks::OutputLens::Listing;
                let shown = if on_grid { listing_lens::fitted(formatted, block_rows) } else { formatted.as_str() };
                let card_h = if on_grid { block_rows as f32 * cell_h } else { out_h };
                // Named, so that a script can tell that a lens that lays a text (JSON, a table) is at work on a block.
                laid.push(
                    probe::named(
                        div()
                            .id(("block-lens-view", at))
                            .absolute()
                            .left(px(0.0))
                            .right(px(8.0))
                            .top(px(out_top))
                            .when(!on_grid, |card| card.min_h(px(card_h)))
                            .when(on_grid, |card| card.h(px(card_h)).overflow_hidden().whitespace_nowrap())
                            .p(px(8.0))
                            .when(on_grid, |card| card.py(px(0.0)).line_height(px(cell_h)))
                            .shaped(Form::Chip)
                            .tone(&theme, Tone::Sunken)
                            .font_family(mono)
                            .text_size(self.font_size)
                            .text_color(theme.text)
                            .child(SharedString::from(shown.to_string())),
                        move || format!("block-lens-view-{at}"),
                    )
                    .into_any_element(),
                );
            }
            if self.trees.contains_key(&block.key)
                && let Some((first_out, last_out)) = tick.output_range
            {
                let out_rows = (last_out.0 - first_out.0 + 1).max(2) as f32;
                laid.extend(self.tree_view(block.key, at, row_of(first_out.0) as f32 * cell_h, out_rows * cell_h, cell_h, cx));
            }
        }
        laid
    }

    /// Whether a lens of a block that is drawn over its output (formatted JSON, the table of a listing, the tree of a program) is at work on it.
    fn lens_at_work(&self, key: i64) -> bool {
        self.active_lenses.contains_key(&key)
            || self.trees.contains_key(&key)
    }

    /// How many blocks have a lens at work: the window's tests ask it, since the lenses themselves are private to the view.
    #[cfg(test)]
    pub(crate) fn lenses_at_work(&self) -> usize {
        self.active_lenses.len()
            + self.trees.len()
    }

    /// The tree lens of a block laid over the rows of its output, which it covers: a row of the grid's own height for each line of the tree that is
    /// on view, where the grid's row would be, so that the tree scrolls with the pane. A line that has lines under it opens and closes with a press.
    /// The lines that are out of the pane are not made: a tree may have thousands.
    fn tree_view(&self, key: i64, at: usize, out_top: f32, out_h: f32, cell_h: f32, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let Some(open) = self.trees.get(&key) else {
            return Vec::new();
        };
        let pane_h = f32::from(self.geometry.bounds.size.height);
        let (card_top, card_end) = (out_top.max(0.0), (out_top + out_h).min(pane_h));
        if card_end <= card_top {
            return Vec::new();
        }
        let theme = self.theme;
        let mut laid = vec![
            div()
                .id(("block-tree-card", at))
                .absolute()
                .left(px(0.0))
                .right(px(8.0))
                .top(px(card_top))
                .h(px(card_end - card_top))
                .shaped(Form::Chip)
                .tone(&theme, Tone::Sunken)
                .into_any_element(),
        ];
        for (n, &node) in open.tree.visible(&open.closed).iter().enumerate() {
            let top = out_top + n as f32 * cell_h;
            if top + cell_h <= 0.0 || top >= pane_h || top + cell_h > out_top + out_h {
                continue;
            }
            let mut row = div()
                .id(("block-tree-row", (at << 20) | n))
                .absolute()
                .left(px(0.0))
                .right(px(8.0))
                .top(px(top))
                .h(px(cell_h))
                .px(px(8.0))
                .flex()
                .items_center()
                .font_family(self.font_family.clone())
                .text_size(self.font_size)
                .text_color(theme.text)
                .child(SharedString::from(open.tree.row_text(node, &open.closed)));
            if open.tree.nodes[node].has_children {
                row = row
                    .cursor_pointer()
                    .map(|row| crate::controls::fade_fill(row, fold_row_hover(&theme)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.toggle_tree_node(key, node, cx);
                        }),
                    );
            }
            laid.push(probe::named(row, move || format!("block-tree-row-{at}-{n}")).into_any_element());
        }
        laid
    }

    /// A press on a line of a tree that has lines under it: they go while it is open, and come back when it is closed.
    fn toggle_tree_node(&mut self, key: i64, node: usize, cx: &mut Context<Self>) {
        let Some(open) = self.trees.get_mut(&key) else {
            return;
        };
        if open.tree.nodes.get(node).is_some_and(|line| line.has_children) && !open.closed.remove(&node) {
            open.closed.insert(node);
        }
        cx.notify();
    }

    fn block_key(tick: &Tick) -> i64 {
        tick.started.map(|s| s as i64).unwrap_or(tick.line.0 as i64 - 1_000_000)
    }

    /// The row that stands for what a fold leaves out, for each fold in view: how many rows that is, in quiet ink, over the full width of
    /// the pane, and a press on it shows them. It is laid over a row that has no cells of its own, so it moves nothing in the grid.
    fn fold_rows_view(&mut self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        probe::forget_named("block-long-");
        let cell_h = f32::from(self.geometry.cell.height);
        let Some(screen) = self.terminal.read(cx).fold_screen() else {
            return Vec::new();
        };
        if cell_h < 1.0 {
            return Vec::new();
        }
        let theme = self.theme;
        screen
            .more_rows()
            .enumerate()
            .map(|(at, (row, hidden))| {
                let key = hidden.key;
                let words = SharedString::from(long_fold::more_text(hidden.count()));
                let line = div()
                    .id(("block-long-more", row))
                    .absolute()
                    .left(px(0.0))
                    .right(px(0.0))
                    .top(px(row as f32 * cell_h))
                    .h(px(cell_h))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .map(|line| crate::controls::fade_fill(line, fold_row_hover(&theme)))
                    .font_family(self.font_family.clone())
                    .text_size(self.font_size)
                    .text_color(theme.text_dim)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.set_fold(key, Some(false), cx);
                        }),
                    )
                    .child(words);
                let named = probe::named(line, move || format!("block-long-more-{at}"));
                probe::named(named, || "block-long-more".to_string()).into_any_element()
            })
            .collect()
    }

    /// The block's strip in the gutter: the mark, and the place it is clicked (its output is selected) and rested on (what it
    /// says of how the block ended, in a few words: it is where the exit code and the time went when they stopped being chips).
    fn strip(&self, block: BlockAt, tick: &Tick, top: f32, cell_h: f32, hovered: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let color = strip_tone(&theme, tick.status, hovered);
        let mark = div().w(px(STRIP)).h(px((cell_h - 4.0).max(2.0))).shaped(Form::Round).bg(color);
        let age = tick.started.map(|started| Duration::from_millis(crate::marks::now().saturating_sub(started)));
        let mark = match (tick.status, age) {
            // The breath is the tone going a part of the way to the ground and back; a run that is asked for less motion is still.
            (Status::Running, Some(age)) if age < BREATHES => widgets::eased(
                widgets::moves(),
                mark,
                ("block-running", tick.started.unwrap_or_default() as usize),
                BREATHES,
                move |mark, done| mark.bg(mix(color, theme.raised, BREATH * (1.0 - (done * BREATHS_IN_ALL * std::f32::consts::TAU).cos()) / 2.0)),
            ),
            _ => mark.into_any_element(),
        };
        let line = block.line;
        let words = cmdblocks::strip_words(tick.status, tick.exit, tick.duration);
        let room = self.strip_room();
        let hit = div()
            .id(("block-gutter", block.at))
            .absolute()
            .left(px(-room))
            .top(px(top))
            .w(px(room))
            .h(px(cell_h))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.gutter_click(line, event.click_count, cx);
                }),
            )
            .tooltip(widgets::tip_of(words, None, theme))
            .child(mark);
        probe::named(hit, move || format!("block-gutter-{}", block.at)).into_any_element()
    }

    /// "Ask Agent", the one chip a block that failed has, at the right edge of the block's first row: a quiet button, and the only
    /// thing that stands on a block and has words.
    fn fix_chip(&self, block: BlockAt, first_row: i32, top: f32, cell_h: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let fills = design::quiet(&theme);
        let (at, line) = (block.at, block.line);
        let chip = div()
            .id(("block-fix", at))
            .absolute()
            .right(px(8.0))
            .top(px(top + (cell_h - CHIP_SLOT) / 2.0))
            .h(px(CHIP))
            .px(px(design::SM))
            .flex()
            .items_center()
            .shaped(Form::Card)
            .bg(fills.fill)
            .lit_shaped(&theme, Lit::Button)
            .cursor_pointer()
            .text_size(px(12.0))
            .font_weight(crate::theme::medium())
            .text_color(fills.ink)
            // The pointer on the chip is on the block, whichever row it is over: the chip is taller than the row.
            .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                cx.stop_propagation();
                if this.hover_block != Some(first_row) {
                    this.hover_block = Some(first_row);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    // The keyboard is the program's: the chip never keeps it.
                    if !this.focus.is_focused(window) {
                        window.focus(&this.focus, cx);
                    }
                    this.ask_about_block(line, cx);
                }),
            )
            .child(cmdblocks::ASK_AGENT);
        let named = probe::named(chip, move || format!("block-fix-{at}"));
        probe::named(named, || "block-fix-agent".to_string()).into_any_element()
    }

    /// The "Ask Agent" chip of a failed block: its command, how it ended and what it printed go on an agent's line. The clipboard is
    /// not touched.
    fn ask_about_block(&mut self, line: Line, cx: &mut Context<Self>) {
        let terminal = self.terminal.read(cx);
        let text = {
            let term = terminal.term.lock();
            let fallback_cwd = terminal.cwd.as_deref().and_then(|p| p.to_str());
            cmdblocks::Blocks::of(&term)
                .block_at(line)
                .and_then(|block| block.diagnostic_for_agent(&term, fallback_cwd))
        }
        .or_else(|| terminal.package_block_error(line));
        if let Some(text) = text {
            cx.emit(TerminalViewEvent::AskAgent(text));
        }
    }

    fn toggle_block_lens(
        &mut self,
        block_key: i64,
        line: Line,
        lens: crate::blocks::OutputLens,
        cx: &mut Context<Self>,
    ) {
        // The long output's lens is no text laid over the block: the terminal folds the block's rows, named by when it began.
        if lens == crate::blocks::OutputLens::Long {
            self.set_fold(block_key as u64, None, cx);
            return;
        }
        // The lenses of a program read what the block printed when they are asked for, and say so, and show nothing, when it is not the shape they
        // know (`tree_lens::parse`, `listing_lens::parse`): the command line only said that it might be.
        if lens == crate::blocks::OutputLens::Tree {
            if self.trees.remove(&block_key).is_none() {
                match self.terminal.read(cx).block_output_text(line).and_then(|text| tree_lens::parse(&text)) {
                    Some(tree) => {
                        while self.trees.len() >= MOST_TREES {
                            let Some(oldest) = self.trees.keys().min().copied() else { break };
                            self.trees.remove(&oldest);
                        }
                        let closed = tree.closed_at_first();
                        self.trees.insert(block_key, TreeOpen { tree, closed });
                    }
                    None => cx.emit(TerminalViewEvent::Said(tree_lens::NOT_A_TREE.to_string())),
                }
            }
            cx.notify();
            return;
        }
        if lens == crate::blocks::OutputLens::Listing {
            if self.active_lenses.remove(&block_key).is_none() {
                match self.terminal.read(cx).block_output_text(line).and_then(|text| listing_lens::parse(&text)) {
                    Some(table) => {
                        self.active_lenses.insert(block_key, (lens, table.text()));
                    }
                    None => cx.emit(TerminalViewEvent::Said(listing_lens::NOT_A_LISTING.to_string())),
                }
            }
            cx.notify();
            return;
        }
        if self.active_lenses.remove(&block_key).is_none()
            && let Some(formatted) = self.terminal.read(cx).block_lens_text(line, lens)
        {
            self.active_lenses.insert(block_key, (lens, formatted));
        }
        cx.notify();
    }

    /// Folds the block that began at `key` to its first and last rows, or shows it whole again: as `folded` says, or the other of what
    /// it is now when it says nothing. The grid keeps every row of it either way.
    fn set_fold(&mut self, key: u64, folded: Option<bool>, cx: &mut Context<Self>) {
        self.terminal.update(cx, |terminal, _| {
            let folded = folded.unwrap_or(!terminal.is_folded(key));
            terminal.set_folded(key, folded);
        });
        cx.notify();
    }

    /// A click in the gutter, on the tick of the block that began on this row: its output is selected, and a second
    /// click selects the command. It is the terminal's own selection, which goes to the clipboard as any other does.
    fn gutter_click(&mut self, line: Line, clicks: usize, cx: &mut Context<Self>) {
        let part = if clicks >= 2 { Part::Command } else { Part::Output };
        if self.terminal.read(cx).select_block(line, part) {
            if self.copy_on_select {
                self.copy_selection(cx);
            }
            cx.notify();
        }
    }

    /// Selects the output of the block the pointer is on, or of the last command that printed any when it is on none
    /// (or is not on the pane): the key, and the palette entry.
    fn select_output_at_pointer(&mut self, cx: &mut Context<Self>) -> bool {
        let at = self.pointer.map(|position| self.grid_point(position, cx).0.line);
        let terminal = self.terminal.read(cx);
        if at.is_some_and(|line| terminal.select_block(line, Part::Output)) || terminal.select_last_output() {
            cx.notify();
            true
        } else {
            cx.propagate();
            false
        }
    }

    fn select_block_output(&mut self, _: &SelectBlockOutput, _window: &mut Window, cx: &mut Context<Self>) {
        self.select_output_at_pointer(cx);
    }

    /// The palette's `Fold or unfold long output`: the block the pointer is on, when that block has the fold, else the last finished block of
    /// the pane that has it (`long_fold::pick`), folded, or shown whole when it is folded now. Whether there was one, so that the window can
    /// say so when there was none. It reads every block of the pane and not the ones in view: the last long output is likely far above.
    pub fn fold_long_output(&mut self, cx: &mut Context<Self>) -> bool {
        let at = self.pointer.map(|position| self.grid_point(position, cx).0.line);
        let key = {
            let terminal = self.terminal.read(cx);
            let term = terminal.term.lock();
            long_fold::pick(&cmdblocks::ticks(&term, term.topmost_line(), term.bottommost_line()), at)
        };
        match key {
            Some(key) => {
                self.set_fold(key, None, cx);
                true
            }
            None => false,
        }
    }

    /// The block that a palette command of a lens (`Show output as tree`, `Show output as table`, `Format JSON output`, `Show stack trace`) takes: the one the
    /// pointer is on, when that one has the lens, else the last block of the pane that has it (`command_lens::pick`), among the last `LENS_REACH` rows of the pane and
    /// its history: the last tree is likely near, and the scan of a history of a hundred thousand rows is what a door in a list cannot afford.
    fn lens_block(&self, lens: crate::blocks::OutputLens, cx: &App) -> Option<(i64, Line)> {
        let at = self.pointer.map(|position| self.grid_point(position, cx).0.line);
        let terminal = self.terminal.read(cx);
        let term = terminal.term.lock();
        let top = Line(term.topmost_line().0.max(term.bottommost_line().0 - LENS_REACH));
        let ticks = cmdblocks::ticks(&term, top, term.bottommost_line());
        command_lens::pick(&ticks, lens, at).map(|tick| (Self::block_key(tick), tick.line))
    }

    /// Whether the pane has a block that the palette command of `lens` takes: where it has none, the command is not in the palette.
    pub fn has_lens(&self, lens: crate::blocks::OutputLens, cx: &App) -> bool {
        self.lens_block(lens, cx).is_some()
    }

    /// Whether the palette lists the command of `lens`: the pane has a block that has it, and the lens's door is shown on that block (`lens_shown`): its switch is on,
    /// or it is at work there and the way back from it stays. A lens of a program has no switch, so for it this is `has_lens`.
    pub fn offers_lens(&self, lens: crate::blocks::OutputLens, cx: &App) -> bool {
        self.lens_block(lens, cx).is_some_and(|(key, _)| self.lens_shown(lens, key, cx))
    }

    /// The palette's lens commands (tree, table, JSON, stack trace): the lens on the block that `lens_block` names, or off again when it is on.
    /// Whether there was a block, so that the window can say so when there was none.
    pub fn use_lens(&mut self, lens: crate::blocks::OutputLens, cx: &mut Context<Self>) -> bool {
        let Some((key, line)) = self.lens_block(lens, cx) else {
            return false;
        };
        self.toggle_block_lens(key, line, lens, cx);
        true
    }

    /// Renders inline terminal images (Kitty graphics `ESC _ G` and iTerm2 `OSC 1337`) anchored to their grid cells.
    fn images_view(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        probe::forget_named("term-image-");
        let cell_w = f32::from(self.geometry.cell.width);
        let cell_h = f32::from(self.geometry.cell.height);
        if cell_w < 1.0 || cell_h < 1.0 {
            return Vec::new();
        }
        let (offset, rows, cols, history_size, images_arc) = {
            let terminal = self.terminal.read(cx);
            let term = terminal.term.lock();
            (
                term.grid().display_offset() as i32,
                term.screen_lines() as i32,
                term.columns(),
                term.grid().history_size(),
                terminal.images.clone(),
            )
        };
        let mut store = images_arc.lock().unwrap_or_else(|e| e.into_inner());
        // The textures of the pictures that left the store since the last frame go back to the window: GPUI holds one for every picture
        // it has drawn until told to drop it.
        for drawn in store.take_retired() {
            cx.drop_image(drawn, Some(&mut *window));
        }
        let placements = store.placements().to_vec();
        if placements.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (idx, p) in placements.iter().enumerate() {
            let Some(stored) = store.get(p.image_id) else {
                continue;
            };
            let (w, h) = p.layout_size(stored, cell_w, cell_h, cols);
            let span_rows = (h / cell_h).ceil().max(1.0) as i32;
            let current_line = p.current_line(history_size);
            let screen_row = current_line + offset;
            if screen_row + span_rows < 0 || screen_row >= rows {
                continue;
            }
            let left = p.col as f32 * cell_w;
            let top = screen_row as f32 * cell_h;
            let render_img = stored.render_image(cx);
            let image_id = p.image_id;
            let elem = div()
                .id(("term-image", idx))
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(w))
                .h(px(h))
                .overflow_hidden()
                .shaped(Form::Mark)
                .when_some(render_img, |d, ri| {
                    d.child(gpui_kit::img(gpui_kit::ImageSource::Render(ri)).w(px(w)).h(px(h)))
                });
            out.push(probe::named(elem, move || format!("term-image-{image_id}")).into_any_element());
        }
        out
    }

    /// What the palette asks of the pane in front for a shell that says where its commands are, and whether it took anything: the window says
    /// why when it did not (`block_nothing`), where the keys of the same names go on to the program, which may want them.
    pub fn block_command(&mut self, command: Command, cx: &mut Context<Self>) -> bool {
        match command {
            Command::PreviousPrompt => self.step_to_prompt(true, cx),
            Command::NextPrompt => self.step_to_prompt(false, cx),
            Command::SelectLastOutput | Command::CopyLastOutput => {
                let copy = matches!(command, Command::CopyLastOutput);
                let taken = self.terminal.read(cx).select_last_output() && (!copy || self.copy_selection(cx));
                if taken {
                    cx.notify();
                }
                taken
            }
            Command::SelectBlockOutput => self.select_output_at_pointer(cx),
            _ => true,
        }
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::frame_log::count("terminal");
        let theme = self.theme;
        // A screen that left the library's vi mode by itself (a reset that the program sent) takes copy mode with it, so that the pane does not go on taking the keys.
        self.copy_mode_still_on(cx);
        // A pane that moves by the pixel works out where its rows are before anything that stands on them is laid.
        self.advance_smooth(window, cx);
        let shift = self.shift();
        let images = self.images_view(window, cx);
        let blocks = self.blocks_view(cx);
        let folds = self.fold_rows_view(cx);
        let tsp_cards = self.tsp_cards_view(cx);
        // A pane whose program is not a shell at its prompt says so (`Raw`): it is typed to as an agent is, and a key mode's keys are not heard in it
        // unless the mode asks for them (`keymap::modes`).
        let context = terminal_context(self.at_prompt(cx), self.find.is_some());
        let root = div()
            .size_full()
            .relative()
            .key_context(context)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(Self::key_up))
            .on_modifiers_changed(cx.listener(Self::modifiers_changed))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(|this, _: &gpui_kit::component::input::Copy, _, cx| {
                this.copy_selection(cx);
            }))
            .on_action(cx.listener(|this, _: &gpui_kit::component::input::Paste, _, cx| {
                this.paste_text(cx);
            }))
            .on_action(cx.listener(|this, _: &gpui_kit::component::input::SelectAll, _, cx| {
                this.select_everything(cx);
            }))
            .on_action(|_: &gpui_kit::component::input::ShowCharacterPalette, window, _| {
                window.show_character_palette();
            })
            .on_action(cx.listener(Self::clear))
            .on_action(cx.listener(Self::send_key))
            .on_action(cx.listener(Self::previous_prompt))
            .on_action(cx.listener(Self::next_prompt))
            .on_action(cx.listener(Self::select_last_output))
            .on_action(cx.listener(Self::copy_last_output))
            .on_action(cx.listener(Self::select_block_output))
            .on_action(cx.listener(Self::enter_copy_mode))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::mouse_down))
            .on_scroll(cx.listener(Self::scroll_wheel))
            .on_drop(cx.listener(Self::drop_paths))
            .on_drag_move::<ExternalPaths>(file_drag::wake_the_pointer)
            .child(TerminalElement::new(cx.entity(), self.focus.clone()))
            // While a sheet that edits a look is open the pane says which colour of the look each of its cells is drawn with (`colour_at.rs`).
            .children(crate::window_spots::mark_with(crate::theme::custom::spots::Owner::BACKGROUND, self.colour_finder(cx)));
        // What stands on rows of the pane: inline terminal images (Kitty graphics `ESC _ G` and iTerm2 `OSC 1337`), the strip of ticks
        // at the left edge and the chips of a block for a shell that says where its commands are, the row that stands for the rows of
        // a folded block that are left out, and the header strips of active TSP nodes. A pane drawn shifted (`smooth`) has them in a
        // layer that is that much lower, so each stands where its row is; a pane at rest has them where they always were. The layer is laid at the offset of the frame before, which is all that is known
        // here, and the element of the pane (which comes after) moves it by what the offset of its own frame differs: a pane whose size is dragged has its rows glide (`resize_look`), and what stands on
        // them follows them in the same frame (`overlay_shift`).
        let root = if shift == 0.0 && self.resize_look == crate::resize_look::ResizeLook::OFF {
            root.children(images).children(blocks).children(folds).children(tsp_cards)
        } else {
            let layer = div().absolute().top(px(shift)).left(px(0.0)).size_full().children(images).children(blocks).children(folds).children(tsp_cards);
            root.child(overlay_shift::Lowered::new(cx.entity(), shift, layer))
        };
        root
            // The history, when there is one to scroll: it shows while it is
            // scrolled, and it is taken hold of where it is shown (`terminal.scrollbar`: as the library does it, always, or not at all; where the
            // system asks for bars that stay, the library's own way is always: `access::scrollbar_followed`).
            .map(|this| match crate::access::scrollbar_followed(self.scrollbar, crate::access::bars_kept()) {
                crate::config::ScrollbarSetting::Automatic => {
                    probe::forget_named("terminal-scrollbar");
                    this.vertical_scrollbar(&self.bar)
                }
                crate::config::ScrollbarSetting::Always => this.child(self.scrollbar_layer()),
                crate::config::ScrollbarSetting::Never => {
                    probe::forget_named("terminal-scrollbar");
                    this
                }
            })
            // The way back to the live screen, over the text at its lower right corner, clear of the lane of the scroll thumb.
            .when_some(self.jump_button(cx), |this, button| this.child(button))
            // What says that another window holds the pane at another size, over the foot of the text at the left.
            .when_some(self.size_note(cx), |this, note| this.child(note))
            // What says that the pane is in copy mode, over the top right corner of the text.
            .when_some(self.copy_mode_badge(cx), |this, badge| this.child(badge))
            // What Tab offers, below the word that is typed.
            .when_some(self.offer_view(cx), |this, list| this.child(list))
            // The grey rest of a command, for the pointer to rest on and be told where it came from.
            .when_some(self.hint_rest(), |this, rest| this.child(rest))
            // A pane of another Computer that is still waiting for its first screen says where from.
            .when_some(self.loading_line(cx), |this, line| this.child(line))
            // What the program asks, when it described its dialog and not printed it.
            .when_some(self.ask_view(cx), |this, card| this.child(card))
            // Multi-line paste confirmation when bracketed paste is off.
            .when_some(self.paste_confirm_view(cx), |this, card| this.child(card))
            // A link to another program that waits for an answer (`App links`, `app_link.rs`).
            .when_some(self.app_link_sheet(cx), |this, card| this.child(card))
            // Where a link leads is shown before it is followed, as a browser
            // does: what the text says and where it goes can differ.
            .when_some(self.hover_link.as_ref(), |this, link| {
                let (link_row, screen_rows) = {
                    let terminal = self.terminal.read(cx);
                    let term = terminal.term.lock();
                    let offset = term.grid().display_offset() as i32;
                    let row = match &self.fold {
                        Some(screen) => screen.row_of(link.span.end.line.0).unwrap_or(0),
                        None => (link.span.end.line.0 + offset).max(0) as usize,
                    };
                    (row, term.screen_lines().max(1))
                };
                let place = link_hint_place(link_row, screen_rows);
                this.child(
                    div()
                        .absolute()
                        .right(px(place.right))
                        .when_some(place.top, |d, top| d.top(px(top)))
                        .when_some(place.bottom, |d, bottom| d.bottom(px(bottom)))
                        .max_w(gpui_kit::relative(0.8))
                        .px(px(9.0))
                        .py(px(4.0))
                        .shaped(Form::Control)
                        .tone(&theme, Tone::Floating)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_size(px(11.5))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(link.uri.clone())),
                )
            })
    }
}

/// Text typed on the keyboard arrives here, as do dead-key and
/// input-method compositions, which is what lets Cyrillic and CJK work.
impl gpui_kit::EntityInputHandler for TerminalView {
    fn text_for_range(
        &mut self,
        _range: Range<usize>,
        _adjusted: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        // Nothing of the program's text is the input method's to select; while it composes, the caret is where it put it.
        let caret = if self.marked_text.is_some() { self.marked_caret } else { 0 };
        Some(UTF16Selection {
            range: caret..caret,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_text
            .as_ref()
            .map(|text| 0..text.encode_utf16().count())
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_text.take().is_some() {
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // What was composed is over, whether this is it or something else.
        self.marked_text = None;
        // Letters that an input method commits while the pane is in copy mode are not the program's: its keys are the mode's, and one that arrives here was no key of the table.
        if self.copy_mode.is_some() {
            cx.notify();
            return;
        }
        if !text.is_empty() {
            self.settle_smooth(cx);
            self.narrow_list(text);
            self.note_text(text, cx);
            // Typed as it is, once, as UTF-8: it is not a paste, and the program is told of no brackets.
            self.send_typed_text(text, cx);
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if new_text.is_empty() || self.copy_mode.is_some() {
            self.marked_text = None;
        } else {
            // What is composed is shown at the cursor, which is where typing goes: a pane that was scrolled back
            // comes down to it, as it does for a key.
            self.terminal.read(cx).show_live_screen();
            let units = new_text.encode_utf16().count();
            self.marked_caret = new_selected_range.map_or(units, |range| range.start.min(units));
            self.marked_text = Some(new_text.to_owned());
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        // Where the input method's candidate window should appear: at the part of what is composed that it asks
        // about, and at the cursor when nothing is.
        let (row, col, cells) = self.composition_cells(range, cx);
        let cell = self.geometry.cell;
        Some(Bounds::new(
            gpui_kit::point(
                element_bounds.origin.x + cell.width * col as f32,
                element_bounds.origin.y + cell.height * row as f32,
            ),
            gpui_kit::size(cell.width * cells as f32, cell.height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

/// The key context of a Terminal pane's root: `Terminal`, with `Raw` where a program is in front that is no shell at its prompt (it is typed to as an agent is, and a key mode's keys are
/// not heard in it unless the mode asks for them: `keymap::modes`), and `Prompt` (`keymap::table::PROMPT`) where a shell waits for a command and no find bar is open. Command-G goes to a
/// recent folder in `Prompt` and is Find next's everywhere else, so a bar that is open still steps through its matches with it.
pub(crate) fn terminal_context(at_prompt: bool, find_open: bool) -> gpui_kit::KeyContext {
    let mut context = gpui_kit::KeyContext::parse(if at_prompt { "Terminal" } else { "Terminal Raw" }).unwrap_or_default();
    if at_prompt && !find_open {
        context.add(crate::keymap::table::PROMPT);
    }
    context
}

/// What a pane says when a name was not typed into it because it holds a control character (see `shell_quote`).
pub(crate) const NOT_TYPED: &str = tr_const!("That name holds a control character: it is not typed");

/// Quotes text for the shell that a new pane starts (`os_shell::typed_form`: POSIX on a Unix, and on Windows the quotes of PowerShell or of
/// `cmd`); plain paths stay as they are. A name with a control character in it (a byte below 0x20, or 0x7f) gets none: no quotes make it
/// safe for every shell, for the line editor of a shell sees such a byte as a key (a line break sends the line, Ctrl-C or Esc cuts it)
/// whatever is round it. Whoever was to type the name types nothing, and says why (`NOT_TYPED`).
pub(crate) fn shell_quote(text: &str) -> Option<String> {
    shell_quote_in(None, text)
}

/// `shell_quote` for a pane that runs `program` (`Terminal::program`): in the quotes of that shell where the pane was asked to run a shell, and in those of a new pane's shell where it runs the
/// login shell or a program that is no shell (`os_shell::typed_form_in`).
pub(crate) fn shell_quote_in(program: Option<&[String]>, text: &str) -> Option<String> {
    crate::os_shell::typed_form_in(program).quote(text)
}

/// What a drop of files types into a pane that runs `program`: their paths quoted for its shell (`shell_quote_in`), one after the other. None when the name of one holds a control
/// character (see `shell_quote`): nothing of the drop is typed then.
fn quoted_paths(paths: &[PathBuf], program: Option<&[String]>) -> Option<String> {
    let quoted: Option<Vec<String>> = paths.iter().map(|path| shell_quote_in(program, &path.to_string_lossy())).collect();
    Some(quoted?.join(" "))
}

/// Lines in a clipboard string, splitting on `\r\n`, `\n`, or bare `\r` (with a single trailing line ending stripped so
/// a one-line string ending in `\n` or `\r` is still one line).
pub(crate) fn paste_lines(text: &str) -> Vec<&str> {
    let trimmed = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .or_else(|| text.strip_suffix('\r'))
        .unwrap_or(text);
    if trimmed.is_empty() {
        return Vec::new();
    }
    trimmed.split("\r\n").flat_map(|part| part.split(['\n', '\r'])).collect()
}

/// The words under the question of the card of a paste that waits: its first four lines as `preview_line` cuts them, with the control characters and the marks that turn the
/// direction of the text written by their code, and `…` where it has more (`lines` is how many it has).
fn paste_card_words(text: &str, lines: usize) -> SharedString {
    let first: Vec<String> = paste_lines(text)
        .into_iter()
        .take(4)
        .map(|line| by_code(&preview_line(line)).into_owned())
        .collect();
    SharedString::from(if lines > 4 { format!("{}\n\u{2026}", first.join("\n")) } else { first.join("\n") })
}

/// Whether a paste has a character that the card writes by its code (`by_code`). It is asked once, when the paste is held, and never for each frame of the card.
fn holds_hidden(text: &str) -> bool {
    text.chars().any(|ch| crate::paste_safe::hidden(ch).is_some())
}

/// A line of a paste as the card shows it: each control character and each mark that turns the direction of the text written by its code (`<U+202E>`), so that the card says what
/// is there and not what the text would look like once it was shaped, with its end turned round (`paste_safe::hidden` says which characters). A line with none is returned as it is.
fn by_code(line: &str) -> std::borrow::Cow<'_, str> {
    if !holds_hidden(line) {
        return std::borrow::Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len() + 16);
    for ch in line.chars() {
        if crate::paste_safe::hidden(ch).is_some() {
            out.push_str(&format!("<U+{:04X}>", ch as u32));
        } else {
            out.push(ch);
        }
    }
    std::borrow::Cow::Owned(out)
}

/// A line of a paste as the confirmation shows it: at most 72 characters, cut between whole clusters, and `…` where it was cut.
fn preview_line(line: &str) -> String {
    if line.chars().count() > 72 {
        format!("{}\u{2026}", crate::graphemes::head(line, 72))
    } else {
        line.to_string()
    }
}

/// What the card of a paste says of the danger, in one sentence: with bracketed paste off the program cannot tell a paste from typing, so a
/// newline in it is an Enter and each line runs at once.
pub(crate) const PASTE_DANGER: &str = tr_const!("Bracketed paste is off in this pane, so each line will run as it arrives.");

/// What the card of a paste that holds control characters, or marks that turn the direction of the text, says of them in one line: it shows them by their code, and the
/// control ones are not typed (`paste_safe`).
pub(crate) const PASTE_HIDDEN: &str = tr_const!("Hidden characters are shown by their code; control ones are not typed");

/// The button of that card that goes on despite what the sentence above says (`build134_rex_small_words`, row 9 of Rex's 40 small things: its
/// card asks `Paste it anyway?`): it says so, where a bare `Paste` read as if nothing was in the way.
pub(crate) const PASTE_ANYWAY: &str = tr_const!("Paste anyway");

/// Whether a paste needs confirmation: when `paste_confirm` is on and `bracketed_paste` is off, a paste of two or more
/// lines returns the number of lines so the pane can ask first.
pub(crate) fn needs_paste_confirm(text: &str, bracketed_paste: bool, paste_confirm: bool) -> Option<usize> {
    if !paste_confirm || bracketed_paste {
        return None;
    }
    let lines = paste_lines(text).len();
    (lines >= 2).then_some(lines)
}

#[cfg(test)]
mod tests {
    use super::{
        Bounds, LinkHintPlace, PathBuf, agent_around, autoscroll_lines, bar_offset, drag_scroll_step,
        link_hint_place, looked_back_for, point, px, quoted_paths, rows_from_top, set_agent_around, shell_quote,
        size,
    };

    #[test]
    fn link_hint_is_placed_away_from_first_middle_and_last_rows() {
        // First row (row 0 of 24): hint anchors at bottom-right, away from row 0 and away from the bottom-left prompt.
        assert_eq!(
            link_hint_place(0, 24),
            LinkHintPlace { right: 6.0, top: None, bottom: Some(4.0) }
        );
        // Middle row in upper half (row 10 of 24) vs lower half (row 12 of 24).
        assert_eq!(
            link_hint_place(10, 24),
            LinkHintPlace { right: 6.0, top: None, bottom: Some(4.0) }
        );
        assert_eq!(
            link_hint_place(12, 24),
            LinkHintPlace { right: 6.0, top: Some(4.0), bottom: None }
        );
        // Last row (row 23 of 24): hint anchors at top-right, away from the bottom row.
        assert_eq!(
            link_hint_place(23, 24),
            LinkHintPlace { right: 6.0, top: Some(4.0), bottom: None }
        );
    }

    #[test]
    fn a_drag_past_the_edge_scrolls_faster_the_further_it_is_from_it() {
        // Up is into the history (positive), down is toward the live screen.
        assert_eq!(autoscroll_lines(0.0, 17.0), 0);
        assert_eq!(autoscroll_lines(2.0, 17.0), 1);
        assert_eq!(autoscroll_lines(-2.0, 17.0), -1);
        // One more line for each row the pointer is away.
        assert_eq!(autoscroll_lines(17.0, 17.0), 2);
        assert_eq!(autoscroll_lines(85.0, 17.0), 6);
        assert_eq!(autoscroll_lines(-85.0, 17.0), -6);
        // It never falls as the pointer goes further, and a pointer far off the screen has a ceiling.
        let speeds: Vec<i32> = (0..40).map(|n| autoscroll_lines(n as f32 * 11.0, 17.0)).collect();
        assert!(speeds.windows(2).all(|pair| pair[0] <= pair[1]), "{speeds:?}");
        assert_eq!(autoscroll_lines(1.0e6, 17.0), 40);
        assert_eq!(autoscroll_lines(-1.0e6, 17.0), -40);
    }

    #[test]
    fn drag_scroll_step_keeps_scrolling_while_held_outside_and_stops_when_inside_or_released() {
        let bounds = Bounds::new(point(px(20.0), px(40.0)), size(px(800.0), px(340.0)));
        let above = point(px(100.0), px(20.0));
        let below = point(px(100.0), px(400.0));
        let inside = point(px(100.0), px(120.0));

        // While button is down and pointer is held stationary above or below the pane, each step scrolls.
        assert_eq!(drag_scroll_step(bounds, 17.0, true, Some(above)), Some((above, 2)));
        assert_eq!(drag_scroll_step(bounds, 17.0, true, Some(above)), Some((above, 2)));
        assert_eq!(drag_scroll_step(bounds, 17.0, true, Some(below)), Some((below, -2)));

        // Returning inside the pane or releasing the button stops the step loop immediately.
        assert_eq!(drag_scroll_step(bounds, 17.0, true, Some(inside)), None);
        assert_eq!(drag_scroll_step(bounds, 17.0, false, Some(above)), None);
        assert_eq!(drag_scroll_step(bounds, 17.0, true, None), None);
    }

    #[test]
    fn a_drop_types_the_paths_quoted_one_after_the_other_and_nothing_when_a_name_holds_a_control_character() {
        let drop = |names: &[&str]| quoted_paths(&names.iter().map(PathBuf::from).collect::<Vec<_>>(), None);
        // A Unix types to a POSIX shell, whose words are written out here; Windows types to the shell of the pane (PowerShell, `cmd`, or the one `SHELL` names), each with its own quotes
        // (`os_shell` holds them), so there the drop is what each name is as that shell says it, one after the other.
        let (plain, spaced) = (shell_quote("/tmp/a.txt").unwrap_or_default(), shell_quote("/tmp/My Files/b.txt").unwrap_or_default());
        if cfg!(unix) {
            assert_eq!((plain.as_str(), spaced.as_str()), ("/tmp/a.txt", "'/tmp/My Files/b.txt'"));
        }
        let both = format!("{plain} {spaced}");
        assert_eq!(drop(&["/tmp/a.txt", "/tmp/My Files/b.txt"]).as_deref(), Some(both.as_str()));
        assert_eq!(drop(&[]).as_deref(), Some(""));
        assert_eq!(drop(&["/tmp/a.txt", "/tmp/b\u{3}c"]), None, "one name that is not typed keeps the whole drop from being typed");
        assert_eq!(drop(&["/tmp/a\nb"]), None);
    }

    #[test]
    fn paths_are_quoted_only_when_needed() {
        // Windows types to the shell of the pane (PowerShell, `cmd`, or the one `SHELL` names): each says a quote its own way and has its own idea of a plain
        // path (`os_shell` holds the spelling of each; `cmd` puts a path with a `/` in quotes), so what is the same for every one of them is that the name is
        // there whole, bare or in one pair of quotes, and that a name with a blank in it is in a pair.
        let in_quotes = |said: &str, name: &str| said.strip_prefix(['\'', '"']).and_then(|rest| rest.strip_suffix(['\'', '"'])) == Some(name);
        let plain = shell_quote("/usr/local/bin").expect("a plain path");
        let spaced = shell_quote("/Users/me/My Files/a.txt").expect("a path with a blank");
        if cfg!(unix) {
            assert_eq!(plain, "/usr/local/bin");
            assert_eq!(spaced, "'/Users/me/My Files/a.txt'");
        } else {
            assert!(plain == "/usr/local/bin" || in_quotes(&plain, "/usr/local/bin"), "{plain}");
            assert!(in_quotes(&spaced, "/Users/me/My Files/a.txt"), "{spaced}");
        }
        let quoted = shell_quote("it's").expect("a name with a quote in it is quoted");
        if cfg!(unix) {
            assert_eq!(quoted, "'it'\\''s'");
        } else {
            assert!(quoted.starts_with(['\'', '"']) && quoted.ends_with(['\'', '"']) && quoted.contains("it") && quoted.contains('s'), "{quoted}");
        }
        let empty = shell_quote("").expect("an empty name");
        let accented = shell_quote("caf\u{e9} \u{1f600}").expect("letters that are not ASCII");
        if cfg!(unix) {
            assert_eq!(empty, "''");
            // Letters that are not ASCII are only a name.
            assert_eq!(accented, "'caf\u{e9} \u{1f600}'");
        } else {
            assert!(in_quotes(&empty, ""), "{empty}");
            assert!(in_quotes(&accented, "caf\u{e9} \u{1f600}"), "{accented}");
        }
    }

    #[test]
    fn a_name_with_a_control_character_is_not_quoted_for_no_quoting_makes_it_safe() {
        // Every byte below 0x20 and 0x7f, in the middle of a name, at its ends, and alone: a line editor sees each as a key
        // whatever quotes are round it.
        let controls: Vec<char> = (0u8..0x20).map(char::from).chain(['\u{7f}']).collect();
        for control in controls {
            for name in [format!("a{control}b"), format!("{control}"), format!("/tmp/{control}"), format!("{control}x y"), format!("it's{control}")] {
                assert_eq!(shell_quote(&name), None, "{name:?} was quoted");
            }
        }
        // And whatever a name is, what comes back holds none of those bytes.
        for name in ["plain", "a b", "it's", "", "caf\u{e9}", "\u{85}", "line\nbreak", "tab\tname", "\u{1b}[31m", "\u{7f}"] {
            if let Some(quoted) = shell_quote(name) {
                assert!(!quoted.bytes().any(|byte| byte < 0x20 || byte == 0x7f), "{name:?} gave {quoted:?}");
            }
        }
    }

    #[test]
    fn the_pane_is_at_the_bottom_of_the_page_until_it_is_scrolled_back() {
        // Looking at the newest rows is the end of the page, whatever its length.
        assert_eq!(rows_from_top(300, 0), 300);
        assert_eq!(rows_from_top(300, 40), 260);
        // All of the history in view is the top of the page.
        assert_eq!(rows_from_top(300, 300), 0);
        // Nothing to scroll, and an offset that is longer than the history, are both the top.
        assert_eq!(rows_from_top(0, 0), 0);
        assert_eq!(rows_from_top(10, 25), 0);
    }

    #[test]
    fn the_bar_does_not_move_while_output_arrives_and_does_when_a_person_moves_in_the_history() {
        // At the newest rows the page stands at its end, however long the history grows: nothing for the bar to show.
        assert_eq!(bar_offset(100, 0, 17.0), bar_offset(5000, 0, 17.0));
        assert_eq!(bar_offset(0, 0, 17.0), bar_offset(100, 0, 17.0));
        // A pane that looks back keeps what it looks at: a line that arrives lengthens the history and moves the view by the same, so the top of the view stays as far from the top.
        assert_eq!(bar_offset(300, 40, 17.0), bar_offset(301, 41, 17.0));
        assert_eq!(bar_offset(300, 40, 17.0), bar_offset(340, 80, 17.0));
        // A person who goes one row further back, or comes one row forward, moves it; and coming back to the end is a move too.
        assert_ne!(bar_offset(300, 40, 17.0), bar_offset(300, 41, 17.0));
        assert_ne!(bar_offset(300, 40, 17.0), bar_offset(300, 39, 17.0));
        assert_ne!(bar_offset(300, 1, 17.0), bar_offset(300, 0, 17.0));
    }

    #[test]
    fn moving_the_bar_to_a_distance_looks_back_by_the_rows_that_remain() {
        // 17 px a row: the top of the page is nothing back from the top, the end of it is all of the history.
        assert_eq!(looked_back_for(300, 0.0, 17.0), 300);
        assert_eq!(looked_back_for(300, 300.0 * 17.0, 17.0), 0);
        // Half way is half of the rows, to the nearest row.
        assert_eq!(looked_back_for(300, 150.0 * 17.0 + 5.0, 17.0), 150);
        assert_eq!(looked_back_for(300, 150.0 * 17.0 + 12.0, 17.0), 149);
        // A drag that goes past either end stays at it.
        assert_eq!(looked_back_for(300, -50.0, 17.0), 300);
        assert_eq!(looked_back_for(300, 1.0e6, 17.0), 0);
        // Before the first paint there is no row height to count in.
        assert_eq!(looked_back_for(300, 40.0, 0.0), 0);
        // And the two are one another's inverse.
        for from_top in [0usize, 1, 7, 150, 299, 300] {
            let looked = looked_back_for(300, from_top as f32 * 17.0, 17.0);
            assert_eq!(rows_from_top(300, looked), from_top);
        }
    }

    /// The strip of a block on every scheme there is: solid, a tone and not a colour of its own, and seen against the terminal's
    /// ground (the web's ratio of two colours: 3 to 1 is what a mark that is not text must have; the strip of a block that
    /// ended well is the quiet one, 2 to 1 at rest and 3 to 1 while it is pointed at).
    #[test]
    fn the_strip_of_a_block_is_seen_on_every_scheme() {
        use super::{Status, strip_tone};
        use crate::theme::{Theme, contrast, schemes, to_hsla};
        let mut worst = (f32::MAX, "");
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            // The ground of the strip is the terminal's own.
            let ground = to_hsla(scheme.term.bg);
            assert_eq!(theme.raised, ground, "{}: a pane is the terminal's background", scheme.name);
            for (status, lit, floor) in [
                (Status::Done, false, 2.0),
                (Status::Done, true, 3.0),
                (Status::Failed, false, 3.0),
                (Status::Running, false, 3.0),
            ] {
                let tone = strip_tone(&theme, status, lit);
                assert_eq!(tone.a, 1.0, "{} {status:?}: the strip is not see-through", scheme.name);
                let seen = contrast(tone, ground);
                // A scheme whose text does not read 2 to 1 against its ground (or 3 to 1) cannot be made to by a tone of it.
                let reachable = contrast(theme.text, ground).min(floor);
                assert!(seen + 0.05 >= reachable, "{} {status:?} lit {lit}: {seen:.2} to 1 against its ground, wanted {reachable:.2}", scheme.name);
                if seen < worst.0 {
                    worst = (seen, scheme.name);
                }
            }
            // A block that ended well and one that is pointed at do not look alike, or the pointer would show nothing.
            assert_ne!(strip_tone(&theme, Status::Done, false), strip_tone(&theme, Status::Done, true), "{}", scheme.name);
            // What each strip reads against the ground, to one in ten (`cargo test the_strip -- --nocapture` says it).
            let reads = |status, lit| contrast(strip_tone(&theme, status, lit), ground);
            eprintln!(
                "{:<26} done {:.1}  done lit {:.1}  failed {:.1}  running {:.1}  (text {:.1})",
                scheme.name,
                reads(Status::Done, false),
                reads(Status::Done, true),
                reads(Status::Failed, false),
                reads(Status::Running, false),
                contrast(theme.text, ground),
            );
        }
        assert!(worst.0 >= 2.0, "the quietest strip, on {}, is {:.2} to 1", worst.1, worst.0);
    }

    #[test]
    fn paste_confirmation_is_asked_only_for_multiple_lines_when_bracketed_paste_is_off_and_setting_is_on() {
        use super::needs_paste_confirm;
        let ten_lines = (1..=10).map(|i| format!("echo {i}")).collect::<Vec<_>>().join("\n");
        let cases: &[(&str, &str, Option<usize>)] = &[
            ("empty text", "", None),
            ("1 line no newline", "echo hello", None),
            ("1 line trailing LF", "echo hello\n", None),
            ("1 line trailing CRLF", "echo hello\r\n", None),
            ("2 lines LF", "echo one\necho two", Some(2)),
            ("2 lines trailing LF", "echo one\necho two\n", Some(2)),
            ("2 lines CR", "echo one\recho two\r", Some(2)),
            ("10 lines", &ten_lines, Some(10)),
            ("3 CRLF lines", "line 1\r\nline 2\r\nline 3\r\n", Some(3)),
        ];
        for &(label, text, expected_when_active) in cases {
            // Bracketed paste off, setting on: asks only when 2+ lines.
            assert_eq!(needs_paste_confirm(text, false, true), expected_when_active, "{label} (bracketed=false, confirm=true)");
            // Bracketed paste on, setting on: never asks.
            assert_eq!(needs_paste_confirm(text, true, true), None, "{label} (bracketed=true, confirm=true)");
            // Bracketed paste off, setting off: never asks.
            assert_eq!(needs_paste_confirm(text, false, false), None, "{label} (bracketed=false, confirm=false)");
            // Bracketed paste on, setting off: never asks.
            assert_eq!(needs_paste_confirm(text, true, false), None, "{label} (bracketed=true, confirm=false)");
        }
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn selection_leaves_clipboard_alone_by_default_and_cancelling_pending_paste_preserves_clipboard(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use super::{Terminal, TerminalView, Theme};
        use crate::session::Session;
        use crate::theme::Appearance;
        use crate::testkit::wire::pane_info_for_test;
        use gpui_kit::{AppContext as _, ClipboardItem, MouseButton, MouseUpEvent, point, px};

        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = pane_info_for_test(77);
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(77);

        cx.update(|cx| {
            terminal.update(cx, |t, _| {
                let mut parser = alacritty_terminal::vte::ansi::Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new();
                let mut term = t.term.lock();
                parser.advance(&mut *term, b"selected-words\r\n");
            });
        });

        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        cx.update(|cx| {
            let v = view.read(cx);
            assert!(!v.copy_on_select, "copy_on_select is false by default");
            assert!(v.min_contrast, "min_contrast is true by default");
            assert!(v.paste_confirm, "paste_confirm is true by default");
        });

        // Put a sentinel string on the clipboard and finish a mouse selection with copy_on_select = false.
        cx.update_window(handle, |_, window, cx| {
            terminal.update(cx, |t, _| t.select_all());
            cx.write_to_clipboard(ClipboardItem::new_string("keep-me".to_string()));
            view.update(cx, |v, cx| {
                v.selecting = true;
                let up = MouseUpEvent {
                    button: MouseButton::Left,
                    position: point(px(10.0), px(10.0)),
                    modifiers: Default::default(),
                    click_count: 1,
                };
                v.mouse_released(&up, window, cx);
            });
            assert_eq!(
                cx.read_from_clipboard().and_then(|item| item.text()).as_deref(),
                Some("keep-me"),
                "selecting text with copy_on_select = false does not overwrite the clipboard"
            );

            // Explicit copy_selection (Cmd-C) copies the selected text.
            view.update(cx, |v, cx| {
                assert!(v.copy_selection(cx));
            });
            assert_eq!(
                cx.read_from_clipboard().and_then(|item| item.text()).as_deref().map(str::trim),
                Some("selected-words"),
                "explicit copy_selection copies the selection"
            );

            // With copy_on_select = true, letting go of a drag copies the selection automatically.
            cx.write_to_clipboard(ClipboardItem::new_string("keep-me".to_string()));
            view.update(cx, |v, cx| {
                v.copy_on_select = true;
                v.selecting = true;
                let up = MouseUpEvent {
                    button: MouseButton::Left,
                    position: point(px(10.0), px(10.0)),
                    modifiers: Default::default(),
                    click_count: 1,
                };
                v.mouse_released(&up, window, cx);
            });
            assert_eq!(
                cx.read_from_clipboard().and_then(|item| item.text()).as_deref().map(str::trim),
                Some("selected-words"),
                "selecting text with copy_on_select = true copies to the clipboard on mouse release"
            );

            // Multi-line paste with bracketed paste off stages pending_paste; cancelling leaves clipboard untouched.
            cx.write_to_clipboard(ClipboardItem::new_string("echo line1\necho line2\n".to_string()));
            view.update(cx, |v, cx| {
                v.paste_text(cx);
                assert_eq!(v.pending_paste.as_deref(), Some("echo line1\necho line2\n"));
                v.cancel_paste(cx);
                assert!(v.pending_paste.is_none());
            });
            assert_eq!(
                cx.read_from_clipboard().and_then(|item| item.text()).as_deref(),
                Some("echo line1\necho line2\n"),
                "cancelling a pending multi-line paste leaves the clipboard intact"
            );
        })
        .expect("window open");
    }

    #[test]
    fn agent_around_is_isolated_per_test_thread() {
        std::thread::scope(|s| {
            let a = s.spawn(|| {
                for _ in 0..200 {
                    set_agent_around(true);
                    assert!(agent_around());
                }
                set_agent_around(false);
            });
            let b = s.spawn(|| {
                for _ in 0..200 {
                    set_agent_around(false);
                    assert!(!agent_around());
                }
            });
            a.join().unwrap();
            b.join().unwrap();
        });
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod hint_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod colour_at_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod copy_flash_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod jump_button_window_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod long_fold_look_tests;
#[cfg(all(test, feature = "offscreen"))]
mod wheel_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod smooth_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pull_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod echo_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod momentum_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod long_fold_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod long_fold_scan_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod long_fold_first_row_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod block_cover_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod path_link_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_room_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod lens_doors_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod scrollbar_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod shaped_lens_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod loading_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod ground_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod selection_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod size_note_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod held_pane_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod copy_flash_off_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod file_drop_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod altgr_window_tests;
// What a program that asked for the release of each key is told of the presses that went to the text (an accent, the letter it made, a space that ended one, what AltGr types).
#[cfg(all(test, feature = "offscreen"))]
mod windows_release_tests;
// The same keys when the keyboard moves between the panes before AltGr is let go of: the release is told to no program that never saw the press, and nothing is typed twice, swallowed or left behind.
#[cfg(all(test, feature = "offscreen"))]
mod altgr_switch_window_tests;
// A key that a program saw go down, let go of after the keyboard moved to another pane, to a field or to another window: the release is told to the pane that heard the press, once, and to no other.
#[cfg(all(test, feature = "offscreen"))]
mod release_recipient_window_tests;
// The card that asks before a link opens another program (build186, l1).
#[cfg(all(test, feature = "offscreen"))]
mod app_link_window_tests;
// The words of the card that asks before a paste that would run (`build134_rex_small_words`).
#[cfg(test)]
mod paste_words_tests;
// The find bar's two switches, `Aa` and `.*` (b1715).
#[cfg(all(test, feature = "offscreen"))]
mod find_toggles_window_tests;
// What the screen of a Terminal names for Quick Look (b3544).
#[cfg(all(test, feature = "offscreen"))]
mod quick_look_window_tests;
// Copy mode of a pane (`copy_mode`, b3462): the key that begins and ends it, the keys inside, what the mouse and a paste do to it, and the badge.
#[cfg(all(test, feature = "offscreen"))]
mod copy_mode_window_tests;
// A left click that only brings the window to the front leaves the selection and the caret of the pane alone (b1850, B7).
#[cfg(all(test, feature = "offscreen"))]
mod first_click_window_tests;
// What a pane does while its size is dragged: the arithmetic.
#[cfg(test)]
mod resize_glide_tests;
// The same, in a window: the rows, the columns and the frames asked for while a divider is dragged.
#[cfg(all(test, feature = "offscreen"))]
mod resize_window_tests;
// What stands on the rows of a pane while its size is dragged is where the rows of the same frame are (b4010).
#[cfg(all(test, feature = "offscreen"))]
mod resize_overlay_window_tests;
// Command with End or Home over a pane: the history to its newest line and to its oldest.
#[cfg(all(test, feature = "offscreen"))]
mod command_scroll_window_tests;
// What `Explain a shortcut` asks of a pane (`key_reads.rs`) against what the same press then does, in copy mode, on the screen of a program, with a list open, with Option held, standing back in time and while text is composed.
#[cfg(all(test, feature = "offscreen"))]
mod key_reads_window_tests;
// The links of a pane's screen for `Open a link on the screen...` (b3628), and what a pick of one does.
#[cfg(all(test, feature = "offscreen"))]
mod screen_links_window_tests;
// An Option-click at a prompt moves the cursor of the line (`alt_click_moves_cursor`, b3631): what is sent, and where nothing is.
#[cfg(all(test, feature = "offscreen"))]
mod alt_click_window_tests;
// What stands on a command block with the pointer on it: no buttons, and the one chip of a block that failed.
#[cfg(all(test, feature = "offscreen"))]
mod block_controls_window_tests;
// What the pane does with the letters an input method is composing: shown at the cursor, typed once when committed, nothing when cancelled.
#[cfg(all(test, feature = "offscreen"))]
mod composition_window_tests;
// The words in the prompt bar that its pause in the typing has not written are written when the bar is closed, and a bar that is opened again has them.
#[cfg(all(test, feature = "offscreen"))]
mod prompt_bar_close_tests;

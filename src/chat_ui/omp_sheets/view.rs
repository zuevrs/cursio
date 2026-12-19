//! The window of the picker sheet: a layer over the Thread that `ChatView` holds while it is open, the one drawing of omp's `picker` for the
//! sessions to resume and the models to switch to. It is drawn from `Props` (`picker.rs`: the rows, their groups, the facts in columns, the
//! actions of the foot) and from what the person has typed; it reads no file and asks omp nothing: what is to be read is asked of the
//! Thread through `SheetEvent`, and what comes back is handed in (`set_props`, `set_glance`, `fail`).

use super::foot;
use super::picker::{self, Action, Badge, Chip, Do, Glance, Item, Layout, Line, Means, Mood, Props, Shown};
use super::resume::Scope;
use crate::chat_ui::model_marks::Lead;
use crate::assets;
use crate::controls::{self, FieldState};
use crate::design::card as anatomy;
use crate::design::{self, Lit, Surface as _, Tone};
use crate::field::{Field, FieldEvent};
use crate::probe::{forget_named, named};
use crate::scale::{self, px};
use crate::sessions::Opening;
use crate::theme::Theme;
use crate::widgets;
use crate::workspace::glyph;
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, ClipboardItem, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Subscription, Task, Window, canvas, div,
};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;
use crate::design::{Form, Shaped};

/// How far the sheet keeps from the edges of a small pane, in design points.
const MARGIN: f32 = controls::LG;
/// How tall a card of the list is, with one line and with two; a line of a list of facts.
const CARD_ONE: f32 = 40.0;
const CARD_TWO: f32 = 54.0;
const LINE: f32 = 32.0;
/// A line of a table that only tells, and the room that the name of a line has.
const INFO_LINE: f32 = 30.0;
const INFO_NAME: f32 = 150.0;
/// How far in a row of a tree stands for each step of depth, and how many steps are drawn: a deeper row is drawn as deep as the last.
const STEP: f32 = 14.0;
const MOST_STEPS: usize = 8;
/// The room a group's heading takes.
const HEAD_ROOM: f32 = 28.0;
/// How many bars of a card the place for the older rows of a list has while they are being read.
const MORE_BARS: usize = 2;
/// The preview at the side is this wide at most, and a sheet narrower than `SIDE_FROM` has none (the list takes the width).
const SIDE_WIDTH: f32 = 420.0;
const SIDE_FROM: f32 = 760.0;
/// How long the lit row rests before its preview is asked for: an arrow held down passes many rows and reads none of them.
const REST: Duration = Duration::from_millis(60);
/// How many rows an arrow of a page moves.
const PAGE: isize = 8;

pub(super) enum SheetEvent {
    /// The sheet is over: Esc with no words in the search, the button, a click beside the card.
    Close,
    /// A row was picked, the way the foot's main button picks it (`Do::Pick`) or the other one (`Do::PickOther`).
    Pick(String, Do),
    /// The other view of the list was asked for.
    Scope(Scope),
    /// The previews of these rows are to be read, one after the other in this order: the row that is lit first, then the ones round it (`PickerSheet::previews_wanted`). A round with no row in it
    /// is the end of the round that was going on: the words changed, and the rows it was reading for are not the ones that are looked at.
    Glance(Vec<String>),
    /// The window that only tells asks for the agent's own words on the same thing (`Do::Ask`).
    Ask,
    /// The Usage window asks omp what its context is made of (`Do::AskContext`).
    AskContext,
}

/// What the list is doing: reading, or has what it lists, or could not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Load {
    Reading,
    Ready,
    Failed(String),
    /// The newest rows are listed and can be picked, and the older ones are still being read: they join the end of the list (`PickerSheet::set_first`).
    More,
}

impl Load {
    /// Whether a row can be picked: the list that is whole can, and so can the newest rows of one that is still being read.
    fn can_pick(&self) -> bool {
        matches!(self, Load::Ready | Load::More)
    }
}

pub(in crate::chat_ui) struct PickerSheet {
    theme: Theme,
    mono: SharedString,
    /// The beginning of the names this sheet gives its controls: `omp-resume`, `omp-models`.
    name: &'static str,
    props: Props,
    load: Load,
    scope: Scope,
    search: Entity<Field>,
    shown: Shown,
    /// The row that is lit, as an index in `props.items`.
    lit: Option<usize>,
    /// What the pane of the preview says of rows, by their ids.
    glances: HashMap<String, Glance>,
    resting: Option<Task<()>>,
    pub(in crate::chat_ui) focus: FocusHandle,
    scroll: ScrollHandle,
    /// Room kept after the last row (`grew`), in the points of the window: where the older rows that joined take less room than the place that was kept for them, and the list is scrolled into that
    /// place, the list would be pulled up to its new end and every row would slide under the pointer. The room that they do not need stays as empty room at the end instead.
    tail_room: f32,
    /// The list was last drawn with the place for the older rows at its end, so that what the scroll handle says of it is of this list.
    more_drawn: bool,
    room: Rc<Cell<(f32, f32)>>,
    /// The copy button that was pressed last (`Props::copies`): its label says `Copied` for as long as the window is open.
    copied: Option<usize>,
    _search_changes: Subscription,
}

impl EventEmitter<SheetEvent> for PickerSheet {}

pub(in crate::chat_ui) struct Open {
    pub(in crate::chat_ui) sheet: Entity<PickerSheet>,
    pub(in crate::chat_ui) _events: Subscription,
    /// What the Thread is reading for the sheet (the list, a preview): let go of with it.
    pub(in crate::chat_ui) reading: Option<Task<()>>,
    pub(in crate::chat_ui) glancing: Option<Task<()>>,
    /// What the list holds, as the sessions it was made of: a pick gives one back by its id.
    pub(in crate::chat_ui) pasts: Vec<crate::sessions::Past>,
    /// What the disk said of each of `pasts` when it was read (`resume::facts_of`), in the same order: the rows are made of them again when the older sessions join the list.
    pub(in crate::chat_ui) facts: Vec<super::resume::Facts>,
    /// Which reading of the list is the live one: it is counted up each time the list is read (the other scope was asked for), and what an earlier reading brings in later is let go.
    pub(in crate::chat_ui) epoch: u64,
    /// When the live reading began: both of its parts make their rows against it, so that a row says the same thing before the rest of the list comes in and after.
    pub(in crate::chat_ui) now: std::time::SystemTime,
    /// Where omp keeps its sessions, as it was when the sheet opened: the list is read from it again for the other scope.
    pub(in crate::chat_ui) home: Option<std::path::PathBuf>,
    /// The roles of omp's config that the window of models shows as chips, once they are read: the rows are made again with them when the
    /// models change under an open window.
    pub(in crate::chat_ui) roles: Vec<super::models::Role>,
    /// What the window of the tree of the session keeps (see `TreeOpen`); nothing for the others.
    pub(in crate::chat_ui) tree: TreeOpen,
    /// What the windows that only tell keep (see `InfoOpen`).
    pub(in crate::chat_ui) info: InfoOpen,
    /// What the window of the providers that omp can sign in to keeps (see `LoginOpen`); nothing for the others.
    pub(in crate::chat_ui) login: LoginOpen,
}

/// What the Thread keeps of an open window that only tells.
#[derive(Default)]
pub(in crate::chat_ui) struct InfoOpen {
    /// What the window of the session knows of the file of the session.
    pub(in crate::chat_ui) file: super::info::FileFact,
}

/// What the Thread keeps of an open window of the providers that omp can sign in to, or of the accounts that it can sign out of (`logout_host`): the two are never open together.
#[derive(Default)]
pub(in crate::chat_ui) struct LoginOpen {
    /// How many times the log had been told the providers when the window opened: what came before is of an earlier reading.
    pub(in crate::chat_ui) start: u64,
    /// How many tellings the rows were last made from: they are made again when the log has more.
    pub(in crate::chat_ui) seen: u64,
    /// Why the last pick was not done, in the line under the head.
    pub(in crate::chat_ui) said: Option<String>,
}

/// What the Thread keeps of an open window of the tree of the session.
#[derive(Default)]
pub(in crate::chat_ui) struct TreeOpen {
    /// It was opened by `/branch` or by Escape twice: the title says Rewind.
    pub(in crate::chat_ui) rewind: bool,
    /// How many groups of the tree the log had told when the window opened (`ChatLog::tree`): what came before is of an earlier reading.
    pub(in crate::chat_ui) start: u64,
    /// How many groups the rows were last made from: they are made again when the log has more.
    pub(in crate::chat_ui) seen: u64,
    /// The wait for the whole tree ended and it had not come: the rows are those of the way, and the line under the head says so.
    pub(in crate::chat_ui) late: bool,
    /// Why the last pick was not done, in the line under the head.
    pub(in crate::chat_ui) said: Option<String>,
}

impl Open {
    /// A sheet that has just been opened: nothing is read for it yet.
    pub(in crate::chat_ui) fn new(sheet: Entity<PickerSheet>, events: Subscription, home: Option<std::path::PathBuf>) -> Self {
        Open { sheet, _events: events, reading: None, glancing: None, pasts: Vec::new(), facts: Vec::new(), epoch: 0, now: std::time::UNIX_EPOCH, home, roles: Vec::new(), tree: TreeOpen::default(), info: InfoOpen::default(), login: LoginOpen::default() }
    }
}

impl PickerSheet {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(theme: Theme, mono: SharedString, name: &'static str, props: Props, load: Load, scope: Scope, query: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Field::new(props.placeholder.clone(), theme, 13.0, window, cx));
        if !query.is_empty() {
            search.update(cx, |field, cx| field.preset(query, window, cx));
        }
        let changes = cx.subscribe_in(&search, window, |this, _, _: &FieldEvent, _, cx| this.searched(cx));
        let mut sheet = PickerSheet {
            theme,
            mono,
            name,
            props,
            load,
            scope,
            search,
            shown: Shown::default(),
            lit: None,
            glances: HashMap::new(),
            resting: None,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            tail_room: 0.0,
            more_drawn: false,
            room: Rc::new(Cell::new((0.0, 0.0))),
            copied: None,
            _search_changes: changes,
        };
        sheet.reshow(true, cx);
        sheet
    }

    /// Types, as the input method would: into the search.
    pub(in crate::chat_ui) fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// What this sheet is of (`omp-resume`, `omp-models`).
    pub(super) fn name(&self) -> &'static str {
        self.name
    }

    /// What the sheet lists now.
    pub(super) fn props(&self) -> &Props {
        &self.props
    }

    /// The rows as they stand, for a test: how far in, whether quiet, the words of the badges, the label.
    #[cfg(test)]
    pub(super) fn rows_standing(&self) -> Vec<(usize, bool, Vec<String>, String)> {
        let at = |item: &Item| (item.depth, item.faint, item.badges.iter().map(|badge| badge.text.clone()).collect(), item.label.clone());
        self.shown.items().filter_map(|place| self.props.items.get(place)).map(at).collect()
    }

    pub(in crate::chat_ui) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.search.update(cx, |field, cx| field.set_theme(theme, cx));
        cx.notify();
    }

    /// Where the keyboard goes when the sheet opens: the search, so that the first letter typed is a word of it.
    /// A window that only tells has no search: the keyboard is the sheet's own, so that Escape reaches it.
    pub(in crate::chat_ui) fn search_focus(&self, cx: &gpui_kit::App) -> FocusHandle {
        if self.props.no_search { self.focus.clone() } else { self.search.read(cx).focus.clone() }
    }

    /// The list that was read for `scope` is handed in: it is what is listed, and the row that was lit stays lit where it is still there.
    pub(super) fn set_props(&mut self, props: Props, scope: Scope, cx: &mut Context<Self>) {
        self.props = props;
        self.scope = scope;
        self.load = Load::Ready;
        self.glances.clear();
        self.reshow(false, cx);
    }

    /// The newest rows of the list that was asked for `scope` are handed in while the older ones are still being read: they are listed and can be picked, and the light is on the first
    /// of them. `grew` adds the older rows when the whole list is read.
    pub(super) fn set_first(&mut self, props: Props, scope: Scope, cx: &mut Context<Self>) {
        self.props = props;
        self.scope = scope;
        self.load = Load::More;
        self.glances.clear();
        self.reshow(false, cx);
    }

    /// The older rows joined the end of the list that is listed (`Props::items` grew at its end): they are listed, and what the person is looking at stays where it is. The light stays on its row (found by
    /// its id), the list stays scrolled where it was (the light is not brought into view again), the rows that were listed keep their places (`picker::grown`) and the previews that were read stay read.
    pub(super) fn grew(&mut self, props: Props, scope: Scope, cx: &mut Context<Self>) {
        let lit = self.lit_id().map(str::to_string);
        let wanted = self.previews_wanted();
        // How far the list is scrolled and how far it goes, as it was drawn with the place for the older rows at its end.
        let (scrolled, reach) = (-f32::from(self.scroll.offset().y), f32::from(self.scroll.max_offset().y));
        let drawn = std::mem::take(&mut self.more_drawn);
        let was = std::mem::take(&mut self.shown);
        self.props = props;
        self.scope = scope;
        self.load = Load::Ready;
        let query = self.query(cx);
        self.shown = picker::grown(&was, picker::shown(&self.props, &query));
        // The place that was kept for the older rows leaves, and the rows that joined stand where it was. Where they take less room than it did and the list is scrolled into it (to its end, as a person
        // goes to see what else there is), the list would be pulled up to its new end and every row would slide under the pointer: the room that is not taken stays as empty room at the end.
        self.tail_room = if drawn {
            let joined: f32 = self.shown.lines.iter().skip(was.lines.len()).map(|line| self.room_of(line)).sum();
            (scrolled - (reach - MORE_BARS as f32 * scale::lens(CARD_TWO) + joined)).max(0.0)
        } else {
            0.0
        };
        let at = lit.and_then(|id| self.props.items.iter().position(|item| item.id == id));
        self.lit = picker::keep_lit(&self.shown, at);
        // The previews are asked for again only where the older rows changed which are wanted: the rest of the light that is going on is not begun again (the preview that it waits for would come
        // later by as long as the older rows took to read), and a round that is being read is not read again.
        if self.previews_wanted() != wanted {
            self.lit_moved(false, cx);
        }
        cx.notify();
    }

    /// The list could not be read: the sheet says why, in the place of the list.
    pub(super) fn fail(&mut self, why: String, cx: &mut Context<Self>) {
        self.load = Load::Failed(why);
        self.shown = Shown::default();
        self.lit = None;
        self.tail_room = 0.0;
        cx.notify();
    }

    /// The list is being read again (the other scope was asked for): what was read for the rows of the list that is let go is let go with it, and the light is on none.
    pub(super) fn reading(&mut self, scope: Scope, cx: &mut Context<Self>) {
        self.scope = scope;
        self.load = Load::Reading;
        self.shown = Shown::default();
        self.lit = None;
        self.tail_room = 0.0;
        self.glances.clear();
        self.resting = None;
        cx.notify();
    }

    /// What the preview says of the row `id` was read. A row that the list does not have (the list was read again for the other scope, and the preview is of one that only the first had) takes no place.
    pub(super) fn set_glance(&mut self, id: String, glance: Glance, cx: &mut Context<Self>) {
        if !self.props.items.iter().any(|item| item.id == id) {
            return;
        }
        self.glances.insert(id, glance);
        cx.notify();
    }

    /// What `lit` is, as the id of its row.
    pub(super) fn lit_id(&self) -> Option<&str> {
        self.lit.and_then(|at| self.props.items.get(at)).map(|item| item.id.as_str())
    }

    /// How far the list is scrolled from its top, in points, for a test.
    #[cfg(test)]
    pub(super) fn scrolled(&self) -> f32 {
        -f32::from(self.scroll.offset().y)
    }

    /// The list scrolled by a hand to `y` points from its top, for a test.
    #[cfg(test)]
    pub(super) fn scroll_by_hand(&self, y: f32) {
        self.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-y)));
    }

    /// What the pane says of the lit row besides its facts, `(who, what)` of each turn, for a test.
    #[cfg(test)]
    pub(super) fn glance_turns(&self) -> Option<Vec<(String, String)>> {
        self.glance().map(|glance| glance.turns.clone())
    }

    fn query(&self, cx: &gpui_kit::App) -> String {
        self.search.read(cx).text().to_string()
    }

    /// The list is drawn again from `props` and the words in the search; the light stays on its row where the row is still there, else it
    /// goes to the first (`first`: whatever it was, as on opening).
    fn reshow(&mut self, first: bool, cx: &mut Context<Self>) {
        let query = self.query(cx);
        self.shown = picker::shown(&self.props, &query);
        // A list that is made anew has no room kept at its end for the rows that were on it before.
        self.tail_room = 0.0;
        let before = if first { None } else { self.lit };
        self.lit = picker::keep_lit(&self.shown, before);
        if first {
            // A list that opens on the one in use has it lit: the person is more often on its neighbours than anywhere else.
            if let Some(current) = self.props.items.iter().position(|item| item.current).filter(|at| self.shown.items().any(|shown| shown == *at)) {
                self.lit = Some(current);
            }
        }
        self.lit_moved(true, cx);
        cx.notify();
    }

    fn searched(&mut self, cx: &mut Context<Self>) {
        // The rows that a round of previews is being read for are not the ones that stand under the new words: the round ends, and the light asks for its own when it has rested.
        cx.emit(SheetEvent::Glance(Vec::new()));
        self.reshow(false, cx);
        self.scroll.scroll_to_item(0);
    }

    /// The light is on another row: it is shown (the list scrolls to it), and its preview is asked for after a short rest.
    fn lit_moved(&mut self, scroll: bool, cx: &mut Context<Self>) {
        if scroll
            && let Some(lit) = self.lit
            && let Some(line) = self.shown.lines.iter().position(|line| *line == Line::Item(lit))
        {
            self.scroll.scroll_to_item(line);
        }
        self.resting = None;
        // A list of lines has no preview to read for the row that is lit.
        if matches!(self.props.layout, Layout::Plain | Layout::Info) {
            return;
        }
        if self.previews_wanted().is_empty() {
            return;
        }
        // What is wanted is asked again after the rest: the light may have moved on, and the list may have been scrolled.
        self.resting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            this.update(cx, |this, cx| {
                let ids = this.previews_wanted();
                if !ids.is_empty() {
                    cx.emit(SheetEvent::Glance(ids));
                }
            })
            .ok();
        }));
    }

    /// The light was put on a row by a press: no key is held down that moves it on, so what it wants is asked for at once and not after the rest that an arrow takes.
    fn lit_placed(&mut self, cx: &mut Context<Self>) {
        self.resting = None;
        if matches!(self.props.layout, Layout::Plain | Layout::Info) {
            return;
        }
        let ids = self.previews_wanted();
        if !ids.is_empty() {
            cx.emit(SheetEvent::Glance(ids));
        }
    }

    /// The ids of the rows whose previews are to be read now, in the order they are read (`picker::read_order`): the one that is lit first, and then the rows that the window of the list draws and
    /// the ones round it, so that an arrow finds the preview of the row it lights where it is already. A row that has its preview (it came with the row, or it was read) is not asked for again.
    fn previews_wanted(&self) -> Vec<String> {
        let rows: Vec<usize> = self.shown.items().collect();
        let Some(lit) = self.lit.and_then(|lit| rows.iter().position(|at| *at == lit)) else { return Vec::new() };
        let on_screen = if self.scroll.children_count() == 0 {
            // The list has not been drawn yet, and there is no saying which rows it shows: the page that the arrows of a page move.
            lit.saturating_sub(PAGE as usize / 2)..lit + PAGE as usize
        } else {
            picker::on_screen(&self.shown, self.scroll.top_item(), self.scroll.bottom_item())
        };
        // A preview that could not be read is asked for again where the light is on its row (the file may be back), and only there: the rows round the light are not read again and again.
        let missing = |at: usize| {
            self.props.items.get(at).is_some_and(|item| {
                item.glance.is_none() && self.glances.get(&item.id).is_none_or(|glance| glance.unreadable && self.lit == Some(at))
            })
        };
        picker::read_order(&rows, lit, on_screen, picker::MOST_AHEAD, missing)
            .into_iter()
            .filter_map(|at| self.props.items.get(at).map(|item| item.id.clone()))
            .collect()
    }

    /// How tall the line of the list is drawn, in the points of the window (what the scroll handle counts in): a group's heading, or a row (`list`, `row`).
    fn room_of(&self, line: &Line) -> f32 {
        scale::lens(match line {
            Line::Head(_) => HEAD_ROOM,
            Line::Item(at) => match self.props.layout {
                Layout::Cards if self.props.items.get(*at).is_some_and(|item| !item.detail.is_empty()) => CARD_TWO,
                Layout::Cards => CARD_ONE,
                _ => LINE,
            },
        })
    }

    /// The glance of the lit row: the one its row carries, or the one that was read for it.
    fn glance(&self) -> Option<&Glance> {
        let item = self.lit.and_then(|at| self.props.items.get(at))?;
        item.glance.as_ref().or_else(|| self.glances.get(&item.id))
    }

    // ---- the keyboard and the mouse ----------------------------------------------------------------------------------------

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let searching = !self.query(cx).is_empty();
        let held = &keys.modifiers;
        let means = picker::means(
            keys.key.as_str(),
            held.shift,
            crate::keymap::windows::other_than_secondary(held),
            crate::keymap::windows::secondary(held),
            held.alt,
            searching,
        );
        if means == Means::Pass {
            return;
        }
        self.mean(means, window, cx);
        cx.stop_propagation();
    }

    /// What a key that means something to the sheet does. Public to the Thread for a script that presses a button by name.
    pub(super) fn mean(&mut self, means: Means, window: &mut Window, cx: &mut Context<Self>) {
        match means {
            Means::Up | Means::Down | Means::PageUp | Means::PageDown | Means::First | Means::Last => {
                let by = match means {
                    Means::Up => -1,
                    Means::Down => 1,
                    Means::PageUp => -PAGE,
                    Means::PageDown => PAGE,
                    Means::First => isize::MIN / 2,
                    _ => isize::MAX / 2,
                };
                self.lit = picker::step(&self.shown, self.lit, by);
                self.lit_moved(true, cx);
                cx.notify();
            }
            Means::Pick => self.pick(Do::Pick, cx),
            Means::PickOther => self.pick(Do::PickOther, cx),
            Means::ClearSearch => self.search.update(cx, |field, cx| field.clear(window, cx)),
            Means::Close => cx.emit(SheetEvent::Close),
            Means::Scope => self.other_scope(cx),
            Means::Pass => {}
        }
    }

    fn pick(&mut self, how: Do, cx: &mut Context<Self>) {
        if self.props.action(how).is_none() || !self.load.can_pick() {
            return;
        }
        let Some(item) = self.lit.and_then(|at| self.props.items.get(at)) else { return };
        cx.emit(SheetEvent::Pick(item.id.clone(), how));
    }

    fn other_scope(&mut self, cx: &mut Context<Self>) {
        if self.props.action(Do::Scope).is_some() {
            cx.emit(SheetEvent::Scope(self.scope.other()));
        }
    }

    /// A copy button was pressed: what it holds goes on the clipboard, and its label says so.
    fn copy(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(text) = self.props.copies.get(at) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.copied = Some(at);
        cx.notify();
    }

    fn click_row(&mut self, at: usize, clicks: usize, cx: &mut Context<Self>) {
        self.lit = Some(at);
        // The second press of a double press picks the row, and a preview is of no use to it.
        if clicks < 2 {
            self.lit_placed(cx);
        }
        cx.notify();
        if clicks >= 2 {
            self.pick(Do::Pick, cx);
        }
    }

    /// The main button of the foot as the lit row has it, for a test: its probe name and its words; none where no button is the main one (a table that only tells).
    #[cfg(test)]
    pub(super) fn main_button(&self) -> Option<(String, String)> {
        let action = self.foot_actions().into_iter().find(|action| action.primary)?;
        Some((self.name_of(&part_of(action.what)), action.label))
    }

    /// What the sheet says, for a test: its title, how many rows it lists, which is lit, and what stands in the place of a list.
    #[cfg(test)]
    pub(super) fn report(&self, cx: &gpui_kit::App) -> String {
        let rows: Vec<String> = self
            .shown
            .items()
            .filter_map(|at| self.props.items.get(at))
            .map(|item| match (self.props.layout, item.facts.first()) {
                (Layout::Info, Some(value)) => format!("{}: {value}", item.label),
                _ => format!("{}{}", if item.current { "*" } else { "" }, item.label),
            })
            .collect();
        let lit = self.lit.and_then(|at| self.props.items.get(at)).map_or("none".to_string(), |item| item.label.clone());
        let state = match &self.load {
            Load::Reading => "reading".to_string(),
            Load::Failed(why) => format!("failed: {why}"),
            // None of the newest rows is what the words ask for, and the older ones are still coming: it is not empty yet.
            Load::More if rows.is_empty() => "reading".to_string(),
            Load::More => "ready, older ones coming".to_string(),
            Load::Ready if rows.is_empty() => format!("empty: {}", self.empty_words(&self.query(cx))),
            Load::Ready => "ready".to_string(),
        };
        let glance = self.glance().map_or("none".to_string(), |glance| glance.title.clone());
        let buttons: Vec<String> = self.foot_actions().iter().map(|action| action.label.clone()).collect();
        let note = if self.props.note.is_empty() { String::new() } else { format!(" | note \"{}\"", self.props.note) };
        format!(
            "picker {}: {} | {} | scope {} | search \"{}\" | {} {} | lit {} | glance {} | buttons [{}]{note} | rows [{}]",
            self.name,
            self.props.title,
            state,
            self.scope.word(),
            self.query(cx),
            self.shown.count,
            self.props.noun,
            lit,
            glance,
            buttons.join(", "),
            rows.join(" | ")
        )
    }

    /// What stands where a list with no row would be: what the list says of itself, or that the words found none.
    fn empty_words(&self, query: &str) -> String {
        if query.trim().is_empty() {
            self.props.empty.clone()
        } else if !self.props.no_match.is_empty() {
            self.props.no_match.to_string()
        } else {
            tr_f!("No {noun} match \"{words}\"", noun = tr!(self.props.noun), words = query.trim())
        }
    }
}

// ---- drawing ------------------------------------------------------------------------------------------------------------------------

impl Render for PickerSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefix: &'static str = self.name;
        forget_named(prefix);
        let theme = self.theme;
        let (room_width, room_height) = match self.room.get() {
            (width, height) if width > 0.0 && height > 0.0 => (width, height),
            _ => {
                let seen = scale::viewport(window);
                (f32::from(seen.width), f32::from(seen.height))
            }
        };
        let width = (room_width - 2.0 * MARGIN).clamp(280.0, self.props.size.width());
        let height = (room_height - 2.0 * MARGIN).clamp(240.0, self.props.size.height());
        let measure = {
            let room = self.room.clone();
            canvas(
                move |bounds, _, _| room.set((scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)))),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };
        let side = self.props.layout == Layout::Cards && width >= SIDE_FROM;
        let head = self.head(width, window, cx);
        let body = self.body(side, width, cx);
        let foot = self.foot(width, window, cx);
        let card = anatomy::sheet_frame(&theme)
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .flex()
            .flex_col()
            // A click inside is not a click on the scrim; it takes the keyboard back to the search.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    let focus = this.search_focus(cx);
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                }),
            )
            .child(head)
            .child(body)
            .child(foot);
        // The card's own box, for the foot's tests (`window_tests/omp_sheet_foot.rs`): a button of the foot lies inside it.
        let card_name = format!("{prefix}-card");
        let card = named(card, move || card_name.clone());
        let sheet_name = format!("{prefix}-sheet");
        named(
            div()
                .id(SharedString::from(sheet_name.clone()))
                .key_context("PickerSheet")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.scrim)
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::key_down))
                .on_mouse_down(MouseButton::Left, cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(SheetEvent::Close)))
                .child(measure)
                .child(controls::arrive(card, "omp-picker-arrive")),
            move || sheet_name.clone(),
        )
    }
}

impl PickerSheet {
    fn name_of(&self, part: &str) -> String {
        format!("{}-{part}", self.name)
    }

    /// The head: what the sheet is, the search, how many rows are left, and the way to close.
    fn head(&self, width: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let wide = width >= 560.0;
        let focused = self.search.read(cx).focus.is_focused(window);
        let searching = !self.search.read(cx).text().is_empty();
        let focus = self.search.read(cx).focus.clone();
        let state = if focused { FieldState::Focused } else { FieldState::Rest };
        let clear_name = self.name_of("search-clear");
        let well_name = self.name_of("search");
        let well = named(
            controls::field_well(&theme, state)
                .id(SharedString::from(self.name_of("search-well")))
                .flex_1()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_dim))
                .child(div().flex_1().min_w_0().child(self.search.clone()))
                .when(searching, |well| {
                    let clear = clear_name.clone();
                    well.child(named(
                        controls::small_button(SharedString::from(clear_name.clone()), assets::CLOSE, theme).on(Tone::Sunken).on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.search.update(cx, |field, cx| field.clear(window, cx));
                            },
                        )),
                        move || clear.clone(),
                    ))
                }),
            move || well_name.clone(),
        );
        let close_name = self.name_of("close");
        let close = named(
            controls::icon_button(SharedString::from(close_name.clone()), assets::CLOSE, theme)
                .on(Tone::Floating)
                .tip(tr!("Close"), Some(tr!("Esc")))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SheetEvent::Close))),
            move || close_name.clone(),
        );
        let count = SharedString::from(match &self.load {
            // The number is the whole list's: it is not said while older rows that are still being read may add to it.
            Load::Ready => format!("{}", self.shown.count),
            _ => String::new(),
        });
        let title_name = self.name_of("title");
        let title = named(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .child(glyph(self.props.icon, controls::ICON, theme.text_dim))
                .child(div().text_size(px(14.0)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(self.props.title.clone())))
                .when(wide && !self.props.subtitle.is_empty(), |title| {
                    title.child(div().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(self.props.subtitle.clone())))
                }),
            move || title_name.clone(),
        );
        let tells = self.props.no_search;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .px(px(controls::LG))
            .h(px(52.0))
            .child(title)
            .when(!tells, |head| head.child(well))
            .when(tells, |head| head.child(div().flex_1().min_w_0()))
            .when(!tells, |head| head.child(div().flex_none().min_w(px(16.0)).text_size(px(12.0)).text_color(theme.text_faint).child(count)))
            .child(close)
    }

    /// What is between the head and the foot: the list, and beside it (or under it) what is said of the row that is lit.
    fn body(&mut self, side: bool, width: f32, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let list = self.list(cx);
        let rule = design::edge(&theme, Tone::Floating);
        let mut body = div().flex_1().min_h_0().flex().border_t_1().border_color(rule);
        match self.props.layout {
            Layout::Cards => {
                let glance = self.glance_view(width);
                body = body.child(div().flex_1().min_w_0().min_h_0().flex().flex_col().child(list));
                if side {
                    body = body.child(
                        div()
                            .w(px((width * 0.4).min(SIDE_WIDTH)))
                            .flex_none()
                            .min_h_0()
                            .border_l_1()
                            .border_color(rule)
                            .overflow_hidden()
                            .child(glance),
                    );
                }
            }
            Layout::Rows => {
                let glance = self.glance_view(width);
                body = body.flex_col().child(self.column_head()).child(div().flex_1().min_h_0().flex().flex_col().child(list)).child(
                    div().flex_none().border_t_1().border_color(rule).child(glance),
                );
            }
            Layout::Plain | Layout::Info => {
                let columns = self.props.layout == Layout::Plain && !self.props.columns.is_empty();
                body = body
                    .flex_col()
                    .when(!self.props.note.is_empty(), |body| body.child(self.note_line()))
                    .when(columns, |body| body.child(self.column_head()))
                    .child(div().flex_1().min_h_0().flex().flex_col().child(list));
            }
        }
        body
    }

    /// What the window says in plain words under its head: what it cannot show, and where to look for it.
    fn note_line(&self) -> AnyElement {
        let theme = self.theme;
        let name = self.name_of("note");
        named(
            div()
                .flex_none()
                .px(px(controls::LG))
                .py(px(controls::SM))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(theme.text_dim)
                .child(SharedString::from(self.props.note.clone())),
            move || name.clone(),
        )
        .into_any_element()
    }

    /// The names of the columns, over the list of a layout of rows, at the places the facts of a row stand.
    fn column_head(&self) -> Div {
        let theme = self.theme;
        let mut head = div().flex_none().flex().items_center().gap(px(controls::MD)).h(px(26.0)).px(px(controls::LG)).text_size(px(11.5)).text_color(theme.text_faint);
        head = head.child(div().flex_1().min_w_0());
        for column in &self.props.columns {
            head = head.child(div().w(px(column.width)).flex_none().flex().justify_end().child(column.head));
        }
        // The place of the mark of the row in use.
        head.child(div().w(px(controls::ICON)).flex_none())
    }

    fn list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        self.more_drawn = false;
        match &self.load {
            Load::Reading => return self.skeleton(),
            Load::Failed(why) => {
                let name = self.name_of("failed");
                return named(self.centered(why.clone(), theme.danger), move || name.clone()).into_any_element();
            }
            Load::Ready | Load::More => {}
        }
        if self.shown.lines.is_empty() {
            // The newest rows are here and none of them is what the words ask for: the older ones are still coming, and the list is not said to be empty before they have.
            if self.load == Load::More {
                return self.skeleton();
            }
            let query = self.query(cx);
            let words = self.empty_words(&query);
            let name = self.name_of("empty");
            return named(self.centered(words, theme.text_dim), move || name.clone()).into_any_element();
        }
        let lines = self.shown.lines.clone();
        let mut rows: Vec<AnyElement> = Vec::with_capacity(lines.len());
        let mut n = 0;
        for line in lines {
            match line {
                Line::Head(group) => {
                    let label = self.props.groups.get(group).map(|group| group.label.clone()).unwrap_or_default();
                    rows.push(
                        div()
                            .flex_none()
                            .h(px(HEAD_ROOM))
                            .px(px(controls::LG))
                            .flex()
                            .items_end()
                            .pb(px(controls::XS))
                            .text_size(px(11.5))
                            .font_weight(crate::theme::medium())
                            .text_color(theme.text_faint)
                            .child(SharedString::from(label))
                            .into_any_element(),
                    );
                }
                Line::Item(at) => {
                    rows.push(self.row(at, n, cx));
                    n += 1;
                }
            }
        }
        // Where the older rows will stand, still: the rows above it do not move when they come.
        if self.load == Load::More {
            let more = self.name_of("more");
            rows.push(named(div().flex_none().flex().flex_col().children(skeleton_rows(theme, MORE_BARS)), move || more.clone()).into_any_element());
            self.more_drawn = true;
        }
        if self.tail_room > 0.0 {
            rows.push(div().flex_none().h(scale::raw(self.tail_room)).into_any_element());
        }
        let name = self.name_of("list");
        named(
            div()
                .id(SharedString::from(self.name_of("scroll")))
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .px(px(controls::SM))
                .pb(px(controls::SM))
                .flex()
                .flex_col()
                .children(rows),
            move || name.clone(),
        )
        .into_any_element()
    }

    /// Words in the middle of the place of the list, in the ink given.
    fn centered(&self, words: String, ink: Hsla) -> Div {
        div().flex_1().min_h_0().flex().items_center().justify_center().px(px(controls::XL)).text_size(px(13.0)).text_color(ink).child(SharedString::from(words))
    }

    /// The list while it is read: bars where the rows will be, still (a bar that pulses asks for frames, and only a window that moves has it).
    fn skeleton(&self) -> AnyElement {
        let name = self.name_of("loading");
        named(div().flex_1().min_h_0().w_full().p(px(controls::SM)).flex().flex_col().overflow_hidden().children(skeleton_rows(self.theme, 6)), move || name.clone()).into_any_element()
    }

    /// One row of the list, as a card (a session) or as a line of facts (a model). `at` is its place among `props.items`, `n` its number among
    /// the rows that are shown.
    fn row(&self, at: usize, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some(item) = self.props.items.get(at) else { return div().into_any_element() };
        let lit = self.lit == Some(at);
        let places = self.shown.places(at).to_vec();
        let label = label_of(item, &places, &theme);
        let tall = !item.detail.is_empty();
        let name = self.name_of(&format!("row-{n}"));
        // A table that only tells has no row to light, to point at or to pick.
        let tells = self.props.layout == Layout::Info;
        let frame = div()
            .id(("omp-picker-row", n))
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .px(px(controls::MD))
            .shaped(Form::Control)
            .when(self.props.layout == Layout::Cards, |row| row.h(px(if tall { CARD_TWO } else { CARD_ONE })))
            .when(matches!(self.props.layout, Layout::Rows | Layout::Plain), |row| row.h(px(LINE)))
            .when(tells, |row| row.min_h(px(INFO_LINE)).py(px(controls::XS)))
            .when(!tells, |row| row.cursor_pointer())
            .when(lit && !tells, |row| row.bg(design::selected(&theme, Tone::Floating)))
            .when(!lit && !tells, |row| row.lit_shaped(&theme, Lit::Row))
            .when(!tells, |row| {
                row.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.click_row(at, event.click_count, cx);
                        cx.stop_propagation();
                    }),
                )
            });
        let body = match self.props.layout {
            Layout::Cards => self.card_row(frame, item, label, &theme),
            Layout::Rows => self.line_row(frame, item, label, &theme, true, &name),
            Layout::Plain => self.line_row(frame, item, label, &theme, item.mono, &name),
            Layout::Info => self.info_row(frame, item, &theme),
        };
        named(body, move || name.clone()).into_any_element()
    }

    fn card_row(&self, frame: gpui_kit::Stateful<Div>, item: &Item, label: Div, theme: &Theme) -> gpui_kit::Stateful<Div> {
        let theme = *theme;
        let first = div()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .min_w_0()
            .child(label.min_w_0().overflow_hidden().text_size(px(13.5)).font_weight(crate::theme::medium()).text_color(theme.text))
            .children(item.badges.iter().map(|badge| tag(badge, &theme)));
        let text = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(first)
            .when(!item.detail.is_empty(), |text| {
                text.child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(item.detail.clone())))
            });
        frame.child(text).child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(2.0))
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .children(item.facts.iter().filter(|fact| !fact.is_empty()).map(|fact| div().child(SharedString::from(fact.clone())))),
        )
    }

    /// A row of one line: the mark of the company of a model, the label, the facts in their columns and the mark of the one in use. `mono` is
    /// the label in the figures' letters (a model's name), and not in the window's own (the words of a prompt). `row` is the row's own probe name,
    /// which the mark of its company is named after.
    fn line_row(&self, frame: gpui_kit::Stateful<Div>, item: &Item, label: Div, theme: &Theme, mono: bool, row: &str) -> gpui_kit::Stateful<Div> {
        let theme = *theme;
        let mark = lead_view(item.lead, row, &theme);
        let ink = if item.faint { theme.text_faint } else { theme.text };
        let indent = item.depth.min(MOST_STEPS) as f32 * STEP;
        let first = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .when(indent > 0.0, |first| first.child(div().w(px(indent)).flex_none()))
            .children(mark)
            .child(
                label
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .when(mono, |label| label.font_family(self.mono.clone()).text_size(px(12.5)))
                    .when(!mono, |label| label.text_size(px(13.0)))
                    .text_color(ink),
            )
            .children(item.chips.iter().map(|chip| chip_view(chip, &theme)))
            .children(item.badges.iter().map(|badge| tag(badge, &theme)));
        let mut row = frame.child(first);
        for (ix, column) in self.props.columns.iter().enumerate() {
            let fact = item.facts.get(ix).cloned().unwrap_or_default();
            row = row.child(
                div()
                    .w(px(column.width))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .font_family(self.mono.clone())
                    .text_size(px(12.0))
                    .text_color(fact_ink(item, ix, &theme))
                    .child(SharedString::from(fact)),
            );
        }
        // The mark of the one in use, at the end of its row, where the eye reads down.
        row.child(div().w(px(controls::ICON)).flex_none().when(item.current, |slot| slot.child(glyph(assets::CHECK, controls::ICON, theme.ok))))
    }

    /// A line of a table that only tells: its name in dim words, and what it is after it (`mono` where it is a path or an id).
    fn info_row(&self, frame: gpui_kit::Stateful<Div>, item: &Item, theme: &Theme) -> gpui_kit::Stateful<Div> {
        let theme = *theme;
        let value = item.facts.first().cloned().unwrap_or_default();
        frame
            .items_start()
            .child(div().w(px(INFO_NAME)).flex_none().text_size(px(12.5)).text_color(theme.text_dim).child(SharedString::from(item.label.clone())))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_middle()
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .when(item.mono, |value| value.font_family(self.mono.clone()))
                    .child(SharedString::from(value)),
            )
    }

    /// What is said of the row that is lit: at the side of the list (a session), or under it (a model). It says that it is reading while the
    /// glance is not there yet, and is empty when no row is lit.
    fn glance_view(&self, width: f32) -> AnyElement {
        let theme = self.theme;
        let name = self.name_of("glance");
        let Some(item) = self.lit.and_then(|at| self.props.items.get(at)) else {
            return named(div().p(px(controls::LG)), move || name.clone()).into_any_element();
        };
        let Some(glance) = self.glance() else {
            let bar = |width: f32| div().h(px(8.0)).w(px(width)).shaped(Form::Round).bg(design::fill(&theme, Tone::Sunken));
            return named(
                div().p(px(controls::LG)).flex().flex_col().gap(px(controls::SM)).child(bar(160.0)).child(bar(240.0)).child(bar(120.0)),
                move || name.clone(),
            )
            .into_any_element();
        };
        let _ = (item, width);
        let rows = self.props.layout == Layout::Rows;
        let facts = div().flex().flex_col().gap(px(controls::XS)).children(glance.facts.iter().map(|(what, value)| {
            div()
                .flex()
                .gap(px(controls::SM))
                .text_size(px(12.0))
                .child(div().w(px(72.0)).flex_none().text_color(theme.text_faint).child(SharedString::from(what.clone())))
                .child(div().flex_1().min_w_0().text_color(theme.text_dim).child(SharedString::from(value.clone())))
        }));
        let turns = div().flex().flex_col().gap(px(controls::SM)).children(glance.turns.iter().map(|(who, said)| {
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().text_size(px(11.0)).font_weight(crate::theme::medium()).text_color(theme.text_faint).child(SharedString::from(who.clone())))
                .child(div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(said.clone())))
        }));
        let chips = div().flex().flex_wrap().gap(px(controls::XS)).children(glance.chips.iter().map(|chip| chip_view(chip, &theme)));
        let warn = (!glance.warn.is_empty()).then(|| div().text_size(px(12.0)).text_color(theme.warn).child(SharedString::from(glance.warn.clone())));
        named(
            div()
                .p(px(controls::LG))
                .flex()
                .flex_col()
                .gap(px(controls::MD))
                .when(!rows, |glance_view| {
                    glance_view.child(div().text_size(px(14.0)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(glance.title.clone())))
                })
                .child(facts)
                .when(!glance.turns.is_empty(), |glance_view| glance_view.child(turns))
                .when(!glance.chips.is_empty(), |glance_view| glance_view.child(chips))
                .children(warn),
            move || name.clone(),
        )
        .into_any_element()
    }

    /// The foot: the scope at the left, the keys that work in the middle, and the buttons at the right with the main one last. Where the sheet is too narrow for all of
    /// that in one row it gives up, in this order, the keys, `Close`, the whole words of the scope, and then puts the buttons in rows under the scope (`foot.rs`, `fix200`
    /// t1): the main button and its words are always whole, and nothing is drawn out of the sheet. What is given up besides the keys is decided by the widest foot of the
    /// sheet (`props.actions`), not by the row that is lit, so that it does not come and go as the light moves; the main button's words and the keys follow the lit row
    /// as they did (`foot_actions`, `hints`).
    fn foot(&self, width: f32, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let room = foot::room_of(width);
        let scope_of = self.props.action(Do::Scope).map(|_| self.scope);
        let plan = foot::plan(room, &foot::parts(window, scope_of, &self.props.actions));
        let actions = self.foot_actions();
        let words = self.hints();
        let keys = foot::keys_wanted(width, plan).then_some(words);
        #[cfg(test)]
        foot::note_keys(keys.is_some());
        let scope = scope_of.map(|_| {
            let name = self.name_of("scope");
            let (folder, all) = (self.scope == Scope::Folder, self.scope == Scope::All);
            let (folder_words, all_words) = if plan.short {
                (self.scope.folder_short(), self.scope.all_short())
            } else {
                (self.scope.folder_label(), self.scope.all_label())
            };
            named(
                controls::segmented(theme)
                    .child(controls::segment(SharedString::from(self.name_of("scope-folder")), folder_words, folder, theme).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            if this.scope != Scope::Folder {
                                cx.emit(SheetEvent::Scope(Scope::Folder));
                            }
                        },
                    )))
                    .child(controls::segment(SharedString::from(self.name_of("scope-all")), all_words, all, theme).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            if this.scope != Scope::All {
                                cx.emit(SheetEvent::Scope(Scope::All));
                            }
                        },
                    ))),
                move || name.clone(),
            )
        });
        let buttons = actions
            .iter()
            .filter(|action| action.what != Do::Scope && !(plan.gives_way && foot::gives_way(action)))
            .map(|action| self.button(action, cx))
            .collect::<Vec<_>>();
        let edge = design::edge(&theme, Tone::Floating);
        let name = self.name_of("foot");
        // What both shapes of the foot share: its hairline above, its padding at the sides, and the card's own line.
        let frame = || div().flex_none().flex().px(px(controls::LG)).border_t_1().border_color(edge);
        if plan.wrapped {
            // No room for one row: the scope switch at the left, and under it the buttons, as many to a row as there is room for, the main one last at the right.
            let rows = div().flex().flex_wrap().justify_end().gap(px(controls::SM)).children(buttons);
            return named(
                frame().flex_col().gap(px(controls::SM)).py(px(controls::MD)).children(scope.map(|scope| div().flex().child(scope))).child(rows),
                move || name.clone(),
            );
        }
        let hints = div().flex_1().min_w_0().flex().justify_end().text_size(px(11.5)).text_color(theme.text_faint).children(keys.map(SharedString::from));
        named(
            frame()
                .items_center()
                .gap(px(controls::MD))
                .h(px(56.0))
                .children(scope)
                .child(hints)
                .child(div().flex_none().flex().items_center().gap(px(controls::SM)).children(buttons)),
            move || name.clone(),
        )
    }

    /// The buttons of the foot for the row that is lit (`fix198`): a row that opens only in a new tab (`Item::opens`, a session of another folder) has the main button
    /// say so, in the words of the other button, and has no other button, since two buttons would do the one thing; Command-Return still does it. Every other row has the
    /// foot as the list made it.
    fn foot_actions(&self) -> Vec<Action> {
        let tab_only = self.lit.and_then(|at| self.props.items.get(at)).is_some_and(|item| item.opens == Opening::NewTab);
        let Some(other) = self.props.action(Do::PickOther).filter(|_| tab_only) else {
            return self.props.actions.clone();
        };
        let words = other.label.clone();
        self.props
            .actions
            .iter()
            .filter(|action| action.what != Do::PickOther)
            .map(|action| if action.what == Do::Pick { Action { label: words.clone(), ..action.clone() } } else { action.clone() })
            .collect()
    }

    /// The keys that work, for the middle of the foot.
    fn hints(&self) -> String {
        // A table that only tells has no row to move to.
        let mut parts = if self.props.layout == Layout::Info { Vec::new() } else { vec![tr!("Up Down move").to_string()] };
        for action in &self.foot_actions() {
            if !action.key.is_empty() {
                parts.push(format!("{} {}", action.key, action.label.to_lowercase()));
            }
        }
        parts.join("   ")
    }

    fn button(&self, action: &Action, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let kind = if action.primary { widgets::Kind::Primary } else if action.what == Do::Close { widgets::Kind::Quiet } else { widgets::Kind::Secondary };
        let what = action.what;
        let name = self.name_of(&part_of(what));
        let off = action.off.is_some() || matches!(what, Do::Pick | Do::PickOther) && (self.lit.is_none() || !self.load.can_pick());
        let reason = action.off;
        // A button that copies says `Copied` once it has: it keeps the box of the longer of its two words, so that what stands beside it does not slide (`widgets::button_of`).
        let button = match what {
            Do::Copy(at) => widgets::button_of(SharedString::from(name.clone()), &[action.label.as_str(), tr!("Copied")], usize::from(self.copied == Some(at)), kind, theme),
            _ => widgets::button(SharedString::from(name.clone()), SharedString::from(action.label.clone()), kind, theme),
        };
        named(
            button
                .disabled(off)
                .when_some(reason, |button, why| button.tooltip(why))
                .on_click(cx.listener(
                move |this, _: &ClickEvent, window, cx| {
                    let focus = this.search_focus(cx);
                    window.focus(&focus, cx);
                    match what {
                        Do::Pick | Do::PickOther => this.pick(what, cx),
                        Do::Scope => this.other_scope(cx),
                        Do::Close => cx.emit(SheetEvent::Close),
                        Do::Copy(at) => this.copy(at, cx),
                        Do::Ask => cx.emit(SheetEvent::Ask),
                        Do::AskContext => cx.emit(SheetEvent::AskContext),
                    }
                },
            )),
            move || name.clone(),
        )
        .into_any_element()
    }
}

/// `count` bars where the rows of a list of cards will stand (`skeleton`, and the end of a list whose older rows are still being read).
fn skeleton_rows(theme: Theme, count: usize) -> Vec<Div> {
    let bar = |width: f32, height: f32| div().h(px(height)).w(px(width)).shaped(Form::Chip).bg(design::fill(&theme, Tone::Sunken));
    (0..count)
        .map(|ix| {
            div()
                .flex_none()
                .h(px(CARD_TWO))
                .px(px(controls::MD))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(controls::SM))
                .child(bar(180.0 + 40.0 * ((ix * 3) % 4) as f32, 10.0))
                .child(bar(110.0 + 30.0 * ((ix * 5) % 3) as f32, 8.0))
        })
        .collect()
}

/// What a button of the foot is called in its probe name (`omp-resume-pick`, `omp-session-copy-0`): the name of the sheet and this.
fn part_of(what: Do) -> String {
    match what {
        Do::Pick => "pick".to_string(),
        Do::PickOther => "other".to_string(),
        Do::Scope => "scope-button".to_string(),
        Do::Close => "close-button".to_string(),
        Do::Copy(at) => format!("copy-{at}"),
        Do::Ask => "ask".to_string(),
        Do::AskContext => "ask-context".to_string(),
    }
}

/// The label of a row with the letters that the search matched in bold, and the part of it that is the provider's dim.
fn label_of(item: &Item, places: &[usize], theme: &Theme) -> Div {
    let mut label = div().flex().items_center().whitespace_nowrap();
    let mut run = String::new();
    let mut bold = false;
    let mut dim = false;
    let flush = |label: Div, run: &mut String, bold: bool, dim: bool| -> Div {
        if run.is_empty() {
            return label;
        }
        let text = SharedString::from(std::mem::take(run));
        label.child(div().when(bold, |part| part.font_weight(FontWeight::BOLD)).text_color(if dim { theme.text_dim } else { theme.text }).child(text))
    };
    for (ix, ch) in item.label.chars().enumerate() {
        let (now_bold, now_dim) = (places.contains(&ix), ix < item.dim_to);
        if (now_bold != bold || now_dim != dim) && !run.is_empty() {
            label = flush(label, &mut run, bold, dim);
        }
        (bold, dim) = (now_bold, now_dim);
        run.push(ch);
    }
    flush(label, &mut run, bold, dim)
}

/// How a badge is drawn: the ink of its word, the line round it and the fill inside it (only the new one has a fill).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BadgeLook {
    pub ink: Hsla,
    pub edge: Hsla,
    pub fill: Option<Hsla>,
}

/// The look of a badge by its tone. The new one was the text's own colour in an outline, which is the recommended one but for being brighter, so
/// it has a quiet fill of its own (the text's colour at a tenth): the accent is not for a state, and the status colours are taken.
pub(super) fn badge_look(mood: Mood, theme: &Theme) -> BadgeLook {
    let ink = match mood {
        Mood::Plain => theme.text_dim,
        Mood::New => theme.text,
        Mood::Warn => theme.warn,
        Mood::Good => theme.ok,
    };
    let fill = (mood == Mood::New).then_some(Hsla { a: 0.10, ..theme.text });
    BadgeLook { ink, edge: Hsla { a: 0.45, ..ink }, fill }
}

/// A small word in a box: a badge of a row (`new`, `free`, `ctx>200k`).
fn tag(badge: &Badge, theme: &Theme) -> AnyElement {
    let look = badge_look(badge.mood, theme);
    div()
        .flex_none()
        .px(px(5.0))
        .py(px(1.0))
        .shaped(Form::Chip)
        .border_1()
        .border_color(look.edge)
        .when_some(look.fill, |tag, fill| tag.bg(fill))
        .text_size(px(10.5))
        .text_color(look.ink)
        .child(SharedString::from(badge.text.clone()))
        .into_any_element()
}

/// The colour of the fact `ix` of a row: the good colour where the row says that the place tells good news (`Item::good_facts`: the price of a model that costs nothing), the dim one otherwise. The row's own flag
/// says it and never the words, which another language says another way and which a fact of another kind may also be (b4888).
fn fact_ink(item: &Item, ix: usize, theme: &Theme) -> Hsla {
    if item.good_facts.contains(&ix) { theme.ok } else { theme.text_dim }
}

/// The colour of a chip: the good one for the chip that says the model is in use (`Chip::current`), the dim one for a role, whatever the role is called.
fn chip_ink(chip: &Chip, theme: &Theme) -> Hsla {
    if chip.current { theme.ok } else { theme.text_dim }
}

/// A role that a model is set for: a box with a solid outline when the person set it, a dashed one when omp chose it.
fn chip_view(chip: &Chip, theme: &Theme) -> AnyElement {
    let ink = chip_ink(chip, theme);
    div()
        .flex_none()
        .px(px(5.0))
        .py(px(1.0))
        .shaped(Form::Chip)
        .border_1()
        .when(!chip.by_hand, |chip| chip.border_dashed())
        .border_color(Hsla { a: 0.6, ..ink })
        .text_size(px(10.5))
        .text_color(ink)
        .child(SharedString::from(chip.text.clone()))
        .into_any_element()
}

/// What the row of a model starts with, as the menu's list draws it (`cards::choice_row_marked`): the logo of the company that made the model, in
/// the dim ink of the window so that it follows the theme as a glyph does, named `{row}-mark-{company}` for a script and a test; the empty place
/// of one where the window has marks and this model has none, so that the names stand in one column; or nothing.
fn lead_view(lead: Lead, row: &str, theme: &Theme) -> Option<AnyElement> {
    match lead {
        Lead::Mark(provider, logo) => {
            let name = format!("{row}-mark-{}", provider.key());
            let drawn = div()
                .flex_none()
                .size(px(controls::ICON_SMALL))
                .flex()
                .items_center()
                .justify_center()
                .child(glyph(logo, controls::ICON_SMALL, theme.text_dim));
            Some(named(drawn, move || name).into_any_element())
        }
        Lead::Place => Some(div().flex_none().size(px(controls::ICON_SMALL)).into_any_element()),
        Lead::Nothing => None,
    }
}

#[cfg(test)]
#[path = "ink_tests.rs"]
mod ink_tests;

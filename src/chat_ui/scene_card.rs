//! The card that chooses what stands behind the Threads: `Scene...` of the palette and the row `Thread background` of Settings open this one card (A1145: the scenes were chosen in
//! Settings with the Thread covered, and "Settings must be closed to see which is which").
//!
//! Every background of the list is a live thumbnail: the looks that are no scene first (`No theme`), then the scenes under the kind of window each says it is made for (`dark` of its manifest; one that
//! says nothing is measured from its picture, `made_for`), and a scene that has a twin for the other kind of window names it under the list while it is pointed at. The pointer or an arrow key PREVIEWS the one it is on behind the card, as a colour scheme is tried on a look (`Shell::try_looks`): nothing is written, and the
//! Threads of every window wear it at once (`backdrops::set_preview`). Return or a click chooses it and writes it; Escape or the close button puts the old one back. The card is a card
//! at the right of the window with no scrim, as the editor of a colour scheme is (`theme_editor_ui`): a card that stood over the middle would hide what it is for.
//!
//! The card does no writing itself: it hands the changes of the file to the window in an event (`SceneCardEvent::Save`), which is how Settings hands its picks on, and a choice for one Thread
//! (`This Thread`, kept by the Thread's id: `backdrops::thread_scene`) in `SaveThread`.
//!
//! What is decided here is plain functions with tests (the kind of a picture, the lines of the card, the arrow keys); the drawing is thin.

use super::backdrops::{self, Backdrop, Draw};
use super::glyph_field::paint::luma;
use super::scene_paint::tones_of;
use crate::assets;
use crate::config::ThreadBackground;
use crate::config_edit::{Change, Pick};
use crate::controls;
use crate::design::{self, Surface as _, Tone};
use crate::picture_cache::Picture;
use crate::plugin_scenes::SceneData;
use crate::probe::named;
use crate::scale::px;
use crate::theme::Theme;
use crate::widgets;
use crate::workspace::BAR_HEIGHT;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, EventEmitter, FocusHandle, Focusable, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit,
    ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, StyledImage as _, Window, div, img,
};
use crate::design::{Form, Shaped};

mod small;
mod thumb;
pub(crate) use thumb::file_preview;

/// What the tests that say which pictures a card keeps ask: the files that it holds and the size each is kept at, whether it has anything of a file, and how many bytes of pixels it holds (`small`).
#[cfg(test)]
pub(crate) use small::{held as pictures_held, holds as holds_picture, weight as pictures_weight};

/// The room of a tile in pixels on a screen of `scale` pixels to a point: what the tests that say what a card keeps compare the size of a picture to.
#[cfg(test)]
pub(crate) fn tile_room(scale: f32) -> (u32, u32) {
    small::room_in_pixels(TILE, scale)
}

// ---- what a picture is made for --------------------------------------------------------------------------------

/// What kind of window a background is made for: the looks that are no scene take the inks of whichever look is worn, and a scene is made for a dark window or a light one and is best on a look that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Anywhere,
    ForDark,
    ForLight,
}

impl Made {
    /// The words over its group of the card: the original's own heads for the two kinds of window.
    pub fn heading(self) -> &'static str {
        match self {
            Made::Anywhere => tr!("No theme"),
            Made::ForDark => tr!("For dark windows"),
            Made::ForLight => tr!("For light windows"),
        }
    }

    /// The kind that a scene says it is made for (`SceneData::dark`).
    fn of_window(dark: bool) -> Made {
        if dark { Made::ForDark } else { Made::ForLight }
    }
}

/// The mean brightness (`luma`, 0 to 255) from which a picture counts as made for a light look, for a scene that does not say which window it is made for. The scenes that Cursio carries all say it; a
/// scene that does not has the side its picture is nearer to.
pub const LIGHT_FROM: f32 = 128.0;

/// Which look a picture is made for, from the colours of its blocks (`scene_paint::tones_of`: the alpha of a block is how much of it the picture covers, and counts for as much). None where
/// the blocks cover nothing, which is a picture with nothing in it to tell.
pub fn made_for(tones: &[Hsla]) -> Option<Made> {
    let (sum, weight) = tones.iter().fold((0.0f32, 0.0f32), |(sum, weight), tone| (sum + luma(*tone) * tone.a, weight + tone.a));
    (weight > 0.0).then(|| if sum / weight >= LIGHT_FROM { Made::ForLight } else { Made::ForDark })
}

// ---- the lines of the card -------------------------------------------------------------------------------------

/// How many tiles stand in a row.
pub const COLUMNS: usize = 5;

/// A line of the card's list: the words over a group, or a row of tiles (places in the card's list of backgrounds).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Heading(Made),
    Tiles(Vec<usize>),
}

/// The lines of the card for the kinds of its entries: the built-in ones first, then the ones for a dark look, then the ones for a light look, each in the order of the list, `COLUMNS` to a row and
/// no row across two groups. A group that has no entry has no heading, and where only one group is there (no plugin gives a scene) there is no heading at all: five tiles in a row say it.
pub fn lines(made: &[Made]) -> Vec<Line> {
    let groups: Vec<(Made, Vec<usize>)> = [Made::Anywhere, Made::ForDark, Made::ForLight]
        .into_iter()
        .map(|kind| (kind, (0..made.len()).filter(|at| made[*at] == kind).collect::<Vec<usize>>()))
        .filter(|(_, tiles)| !tiles.is_empty())
        .collect();
    let headed = groups.len() > 1;
    let mut lines = Vec::new();
    for (kind, tiles) in groups {
        if headed {
            lines.push(Line::Heading(kind));
        }
        lines.extend(tiles.chunks(COLUMNS).map(|row| Line::Tiles(row.to_vec())));
    }
    lines
}

/// The words under each tile, from what each entry is called (`plain`), what the list says where two entries of the whole list read alike (`long`, `backdrops::labels`: the plugin in brackets) and the
/// kinds of the entries (`kinds`): the plain name, and the long one only for a tile that has a twin in its own group. The heading over a group already tells a scene named like one of ours from ours, and
/// a long name that is cut short at the edge of a tile tells nothing (`Dusk (project-g...`).
pub fn captions(plain: &[SharedString], long: &[SharedString], kinds: &[Made]) -> Vec<SharedString> {
    (0..plain.len())
        .map(|at| {
            let twin = (0..plain.len()).any(|other| other != at && kinds.get(other).is_some() && kinds.get(other) == kinds.get(at) && plain[other] == plain[at]);
            match long.get(at) {
                Some(long) if twin => long.clone(),
                _ => plain[at].clone(),
            }
        })
        .collect()
}

/// The place, among the lines, of the row that holds the tile `at`: what the card scrolls to when a key takes the pointer off the part that is shown.
pub fn line_of(lines: &[Line], at: usize) -> Option<usize> {
    lines.iter().position(|line| matches!(line, Line::Tiles(row) if row.contains(&at)))
}

/// An arrow key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    Left,
    Right,
    Up,
    Down,
}

/// Where an arrow key takes the pointer from the tile `at`. Left and right walk the tiles in the order they are read and go on past an end to the other; up and down keep the column where the row
/// they go to has it and the last tile of that row where it is shorter, and stop at the first row and the last. A place that is on no row stays.
pub fn walk(lines: &[Line], at: usize, key: Go) -> usize {
    let rows: Vec<&Vec<usize>> = lines.iter().filter_map(|line| if let Line::Tiles(row) = line { Some(row) } else { None }).collect();
    let Some(row_at) = rows.iter().position(|row| row.contains(&at)) else { return at };
    let column = rows[row_at].iter().position(|tile| *tile == at).unwrap_or(0);
    match key {
        Go::Left | Go::Right => {
            let order: Vec<usize> = rows.iter().flat_map(|row| row.iter().copied()).collect();
            let place = order.iter().position(|tile| *tile == at).unwrap_or(0);
            let next = if key == Go::Left { (place + order.len() - 1) % order.len() } else { (place + 1) % order.len() };
            order[next]
        }
        Go::Up if row_at == 0 => at,
        Go::Up => rows[row_at - 1][column.min(rows[row_at - 1].len() - 1)],
        Go::Down if row_at + 1 >= rows.len() => at,
        Go::Down => rows[row_at + 1][column.min(rows[row_at + 1].len() - 1)],
    }
}

/// Whom a choice is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    /// Every project: the general setting `thread_background`.
    #[default]
    All,
    /// The front project: its own table (`config::project::Key::ThreadBackground`).
    This,
    /// The front Thread alone: its choice is kept with its id (`backdrops::thread_scene`), and a Thread that has none follows its project.
    Thread,
}

/// The project of the front tab, as the window gives it when it opens the card (the same project that Settings puts its choice of `This project` on).
#[derive(Clone, Debug, PartialEq)]
pub struct Front {
    /// Its folder's name, for the choice `This project: NAME`.
    pub name: String,
    /// The folder its table is written under: the table that speaks for it already, as the file spells that, else its root.
    pub folder: String,
    /// The background its table says, where it says one.
    pub own: Option<ThreadBackground>,
}

/// The Thread of the front tab, where its agent has told the session that its own choice is kept by.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadFront {
    /// The id the choice is kept by (`backdrops::thread_scene::valid`).
    pub id: String,
    /// The background the Thread chose for itself, where it did.
    pub own: Option<ThreadBackground>,
}

/// What takes the project's own background out of its table, so that it follows the general one again (`Reset to general`).
pub fn forget(front: &Front) -> Vec<Change> {
    let row = crate::config::project::Key::ThreadBackground.row();
    vec![Change::ResetForProject { folder: front.folder.clone(), table: row.table, key: row.name }]
}

/// What a choice of `setting` for `scope` comes to in the file. For the project it is the project's own key. For every project it is the general key and, where the front project has a key of its own,
/// that key taken out: the Threads of the project in front would otherwise go on wearing it, and a choice that shows nothing is no choice. The other projects that have their own keep it: each was chosen
/// on purpose.
pub fn changes(setting: ThreadBackground, scope: Scope, front: Option<&Front>) -> Vec<Change> {
    let pick = Pick::ThreadBackground(setting);
    match front {
        // A Thread's own choice is not in the file: the window keeps it by the Thread's id (`SceneCardEvent::SaveThread`).
        _ if scope == Scope::Thread => Vec::new(),
        Some(front) if scope == Scope::This => pick.changes_for(&front.folder),
        Some(front) if front.own.is_some() => {
            let mut changes = pick.changes();
            changes.extend(forget(front));
            changes
        }
        _ => pick.changes(),
    }
}

/// The words of the choice `This project: NAME`: the name is cut at `cut` letters (to the last whole one) with an ellipsis, as the choice on the pages of Settings cuts it at 22. The card cuts it
/// at 14 where the Thread has a choice of its own too, so that three choices fit its width in a narrow window.
fn this_label(name: &str, cut: usize) -> String {
    let shown = crate::graphemes::head(name, cut);
    let ellipsis = if shown.len() < name.len() { "\u{2026}" } else { "" };
    tr_f!("This project: {shown}{ellipsis}", shown = shown, ellipsis = ellipsis)
}

// ---- the card --------------------------------------------------------------------------------------------------

/// What a choice in the card writes: the scene for the Thread alone, or the changes of the file (for a project, or for every Thread).
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Thread { thread: String, setting: ThreadBackground },
    File(Vec<Change>),
}

/// What the card asks of the window.
pub enum SceneCardEvent {
    /// What the pointer or a key is on, to be worn behind the card: nothing is written. None: no preview, the old one stands.
    Try(Option<ThreadBackground>),
    /// Chosen: the changes of the file.
    Save(Vec<Change>),
    /// The card is put away and the old background stands.
    Close,
    /// Chosen for the Thread alone: its id and what it chose, to be kept by the window (`backdrops::thread_scene`).
    SaveThread { thread: String, setting: ThreadBackground },
    /// The Thread follows its project again: its own choice is taken away.
    FollowProject { thread: String },
    /// A scene of a copy that is not on yet was chosen: nothing is written, and the window asks whether to turn the copy on (`plugin`, the copy's id; `key`, the scene's). `then` is what the choice would
    /// have written had the copy been on, which the window keeps for the answer: the person's yes writes it once the scene is there to be drawn, and anything else leaves the background as it stands.
    Trial { plugin: String, key: String, then: Choice },
    /// `Make one with an agent`: a new look is made from the template, with the draft for it on the line of a new Thread.
    Make,
    /// `Change with an agent` for the plugin that gives the background that stands (its id).
    Change(String),
}

impl EventEmitter<SceneCardEvent> for SceneCard {}

/// How wide the card is, at the most: a narrower window has it the whole width less its margins.
const WIDTH: f32 = 560.0;
/// How far the card stands from the edges of the window.
const MARGIN: f32 = 12.0;
/// How tall the picture of a tile is, and how far apart the tiles stand.
const THUMB_HEIGHT: f32 = 62.0;
const GAP: f32 = 8.0;
/// How big the picture of a tile is, in points before the interface's own scale: what is left of the card's width after its padding and the gaps, shared by the `COLUMNS` tiles of a row, and `THUMB_HEIGHT`
/// tall. The row of Settings draws a scene smaller than this. A picture is kept at no more than this size, whatever size its file has (`small`).
const TILE: (f32, f32) = ((WIDTH - 2.0 * design::LG - (COLUMNS as f32 - 1.0) * GAP) / COLUMNS as f32, THUMB_HEIGHT);
/// What the card holds besides its list, in points: the head, the line under it and the room round them.
const CHROME: f32 = 112.0;
/// What the row of the two choices adds where a project is there: the track and the gap above it.
const SCOPE_ROW: f32 = 38.0;
/// How tall the line is that names the twin of the scene pointed at, with the gap above it; the list is that much shorter where the card has the line.
const TWIN_LINE: f32 = 16.0;

pub struct SceneCard {
    focus: FocusHandle,
    scroll: ScrollHandle,
    theme: Theme,
    /// Every background there was when the card opened, or when the plugins last changed under it (`scenes_changed`), and what each is called (`backdrops::labels`).
    list: Vec<Backdrop>,
    names: Vec<SharedString>,
    /// The kind of look each is made for: none while a picture of a scene is still being read.
    made: Vec<Option<Made>>,
    /// What the Threads wear: the setting, as the window holds it.
    general: ThreadBackground,
    /// The project of the front tab, where it is in a project folder of this Mac: the card then has two choices at its head, and `scope` says which one is on.
    front: Option<Front>,
    /// The Thread of the front tab, where it has an id to keep a choice by: the card then has `This Thread` among its choices too.
    thread: Option<ThreadFront>,
    scope: Scope,
    /// The entry the pointer or a key is on.
    at: usize,
}

impl SceneCard {
    /// The card over the backgrounds there are now. `general` is the setting and `front` the project of the front tab, if it is in one. The card opens on the choice that is the project's where its table
    /// says a background already and on `All projects` where it does not, and on the background that stands for it.
    pub fn new(theme: Theme, general: ThreadBackground, front: Option<Front>, cx: &mut Context<Self>) -> Self {
        let list = backdrops::all_for_card();
        let names = backdrops::labels(&list);
        let made = list
            .iter()
            .map(|entry| match &entry.draw {
                // A scene that says which window it is made for stands there at once; one that does not is measured from its picture (`measure`).
                Draw::Scene(scene) => scene.dark.map(Made::of_window),
                _ => Some(Made::Anywhere),
            })
            .collect();
        let mut card = SceneCard { focus: cx.focus_handle(), scroll: ScrollHandle::new(), theme, list, names, made, general, front, thread: None, scope: Scope::All, at: 0 };
        card.scope = card.opening_scope();
        card.at = card.worn_at().unwrap_or(0);
        card
    }

    /// The card for the front Thread too, where it has an id: the card then opens on `This Thread` where that Thread chose a background for itself.
    pub fn with_thread(mut self, thread: Option<ThreadFront>) -> Self {
        self.thread = thread;
        self.scope = self.opening_scope();
        self.at = self.worn_at().unwrap_or(0);
        self
    }

    /// The choice the card opens on: the narrowest that already has a background of its own, else all projects.
    fn opening_scope(&self) -> Scope {
        if self.thread.as_ref().is_some_and(|thread| thread.own.is_some()) {
            Scope::Thread
        } else if self.front.as_ref().is_some_and(|front| front.own.is_some()) {
            Scope::This
        } else {
            Scope::All
        }
    }

    /// Whether the card has this choice now: all projects always, the project where the front tab is in one, the Thread where it has an id.
    fn offers(&self, scope: Scope) -> bool {
        match scope {
            Scope::All => true,
            Scope::This => self.front.is_some(),
            Scope::Thread => self.thread.is_some(),
        }
    }

    /// The keyboard goes to the card, where the arrows, Return and Escape are heard.
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    /// The plugins that give scenes changed while the card was open (one was turned on or off or taken away, or its pictures were drawn again): the list is made again from the backgrounds there are now, where it
    /// was the ones there were when the card opened (b4917). What was told of a scene that is still there as it was (the kind of look it is made for) is kept, so that its picture is not read again; the entry
    /// that the pointer is on stays under it, and where that entry is gone the pointer goes to the one that stands, and nothing that was tried stays worn.
    pub fn scenes_changed(&mut self, cx: &mut Context<Self>) {
        let list = backdrops::all_for_card();
        let same = |before: &Backdrop, now: &Backdrop| {
            before.key == now.key
                && match (&before.draw, &now.draw) {
                    (Draw::Scene(before), Draw::Scene(now)) => before == now,
                    (Draw::Scene(_), _) | (_, Draw::Scene(_)) => false,
                    _ => true,
                }
        };
        if list.len() == self.list.len() && list.iter().zip(&self.list).all(|(now, before)| same(before, now)) {
            return;
        }
        let held = self.list.get(self.at).map(|entry| entry.key.clone());
        let made = list
            .iter()
            .map(|entry| match self.list.iter().position(|before| same(before, entry)) {
                Some(place) => self.made[place],
                None if matches!(entry.draw, Draw::Scene(_)) => None,
                None => Some(Made::Anywhere),
            })
            .collect();
        self.names = backdrops::labels(&list);
        self.list = list;
        self.made = made;
        match held.and_then(|key| self.list.iter().position(|entry| entry.key == key)) {
            Some(at) => self.at = at,
            None => {
                self.at = self.worn_at().unwrap_or(0);
                cx.emit(SceneCardEvent::Try(None));
            }
        }
        cx.notify();
    }

    /// The window's colours changed: the card is drawn in them.
    pub fn set_look(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            cx.notify();
        }
    }

    /// The setting changed under the card (the file was edited): the one that stands is the one it says.
    pub fn set_general(&mut self, general: ThreadBackground, cx: &mut Context<Self>) {
        if self.general != general {
            self.general = general;
            cx.notify();
        }
    }

    /// The project's table changed under the card, or the front tab is in another project: the choices at the head and the one that stands are of the project now. A tab that is in no project has no
    /// `This project`, so a card that was on it goes to all projects; a card that is on `This Thread` stays on it, as the Thread is still there (`set_thread` says where it is not).
    pub fn set_front(&mut self, front: Option<Front>, cx: &mut Context<Self>) {
        if self.front != front {
            if front.is_none() && self.scope == Scope::This {
                self.scope = Scope::All;
            }
            self.front = front;
            cx.notify();
        }
    }

    /// The front tab is another Thread, or this one chose a background or let it go: the choice at the head and the one that stands are the Thread's now.
    pub fn set_thread(&mut self, thread: Option<ThreadFront>, cx: &mut Context<Self>) {
        if self.thread != thread {
            if thread.is_none() && self.scope == Scope::Thread {
                self.scope = Scope::All;
                self.at = self.worn_at().unwrap_or(0);
            }
            self.thread = thread;
            cx.notify();
        }
    }

    /// The choice at the head: all projects, this one or this Thread. The one that stands is the other's then, so the tick and the pointer move to it and nothing that was tried stays worn (the Threads wear what
    /// they have in the file); nothing is written.
    pub fn choose_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if !self.offers(scope) || self.scope == scope {
            return;
        }
        self.scope = scope;
        self.at = self.worn_at().unwrap_or(0);
        cx.emit(SceneCardEvent::Try(None));
        cx.notify();
    }

    /// The project goes back to the general background: its own key is taken out of its table. Where the choice is the Thread's, the Thread follows its project again.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        if self.scope == Scope::Thread {
            if let Some(thread) = self.thread.as_ref().filter(|thread| thread.own.is_some()) {
                cx.emit(SceneCardEvent::FollowProject { thread: thread.id.clone() });
            }
            return;
        }
        if let Some(front) = self.front.as_ref().filter(|front| front.own.is_some()) {
            cx.emit(SceneCardEvent::Save(forget(front)));
        }
    }

    /// The setting that stands for whom the card chooses for: the Thread's own where it is the Thread and it chose one, else (a Thread follows its project) the project's own where its table says one,
    /// else the general setting.
    fn standing(&self) -> ThreadBackground {
        let project = || self.front.as_ref().and_then(|front| front.own.clone());
        match self.scope {
            Scope::Thread => self.thread.as_ref().and_then(|thread| thread.own.clone()).or_else(project).unwrap_or_else(|| self.general.clone()),
            Scope::This => project().unwrap_or_else(|| self.general.clone()),
            Scope::All => self.general.clone(),
        }
    }

    /// The place in the list of the background that stands: the drawn one (`backdrops::shown`), which is the first where a scene's plugin is off.
    fn worn_at(&self) -> Option<usize> {
        let shown = backdrops::shown(self.standing());
        self.list.iter().position(|entry| entry.setting() == shown)
    }

    /// The pointer or a key is on the entry `at`: it is worn behind the card from now on.
    pub fn point_at(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.list.get(at) else { return };
        if at != self.at {
            self.at = at;
            cx.emit(SceneCardEvent::Try(Some(entry.setting())));
            cx.notify();
        }
    }

    /// The entry `at` is chosen: the changes go to the window, and where it is what already stands the card is only put away. The one exception is a choice for a project whose table says nothing yet,
    /// or for a Thread that chose nothing: what stands for it is what the project or the setting says, and choosing that very one is still a choice, written in the project's table or kept with the
    /// Thread, so that it keeps it when the general one changes.
    pub fn choose(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.list.get(at) else { return };
        // A scene of a copy that is not on is looked at here and never chosen: nothing is written, and the way on is the review that turns the copy on. What the choice would write is handed over with it.
        if backdrops::is_trial(&entry.key) {
            if let Draw::Scene(scene) = &entry.draw {
                let then = match (self.scope, &self.thread) {
                    (Scope::Thread, Some(thread)) => Choice::Thread { thread: thread.id.clone(), setting: entry.setting() },
                    _ => Choice::File(changes(entry.setting(), self.scope, self.front.as_ref())),
                };
                cx.emit(SceneCardEvent::Trial { plugin: scene.plugin.clone(), key: scene.key(), then });
            }
            return;
        }
        let pins = match self.scope {
            Scope::This => self.front.as_ref().is_some_and(|front| front.own.is_none()),
            Scope::Thread => self.thread.as_ref().is_some_and(|thread| thread.own.is_none()),
            Scope::All => false,
        };
        if self.worn_at() == Some(at) && !pins {
            cx.emit(SceneCardEvent::Close);
        } else if let (Scope::Thread, Some(thread)) = (self.scope, &self.thread) {
            cx.emit(SceneCardEvent::SaveThread { thread: thread.id.clone(), setting: entry.setting() });
        } else {
            cx.emit(SceneCardEvent::Save(changes(entry.setting(), self.scope, self.front.as_ref())));
        }
    }

    /// Reads the kind of every scene whose first picture has been read (the same picture the tile draws, from the same cache at the size of a tile), so a scene stands in its group as soon as it can be told.
    fn measure(&mut self, window: &mut Window, cx: &mut App) {
        for at in 0..self.list.len() {
            if self.made[at].is_some() {
                continue;
            }
            if let Draw::Scene(scene) = &self.list[at].draw {
                self.made[at] = made_of(scene, window, cx);
            }
        }
    }

    /// The kinds as the card draws them now: a scene that is still being read stands with the ones for a dark look, which is where most are, until it can be told.
    fn kinds(&self) -> Vec<Made> {
        self.made.iter().map(|made| made.unwrap_or(Made::ForDark)).collect()
    }

    /// The words under the tiles as the card draws them now, in the order of the list.
    fn captions(&self) -> Vec<SharedString> {
        let plain: Vec<SharedString> = self.list.iter().map(Backdrop::label).collect();
        captions(&plain, &self.names, &self.kinds())
    }

    /// Whether any scene of the list has a twin, so that the card keeps a line for it.
    fn has_twins(&self) -> bool {
        self.list.iter().any(|entry| matches!(&entry.draw, Draw::Scene(scene) if scene.twin.is_some()))
    }

    /// The words that name the twin of the entry `at` for the other kind of window, as the original's card names it under a scene's row (`For light windows: Halftone Dawn`): none where the scene has no
    /// twin, or its twin is not in the list now (its plugin has changed).
    fn twin_line(&self, at: usize) -> Option<SharedString> {
        let Draw::Scene(scene) = &self.list.get(at)?.draw else { return None };
        let twin = scene.twin.as_deref()?;
        let kinds = self.kinds();
        let (found, name) = self
            .list
            .iter()
            .enumerate()
            .find_map(|(found, entry)| matches!(&entry.draw, Draw::Scene(other) if other.plugin == scene.plugin && other.id == twin).then(|| (found, entry.label())))?;
        Some(SharedString::from(match kinds[found] {
            Made::ForDark => tr_f!("For dark windows: {name}", name = name),
            _ => tr_f!("For light windows: {name}", name = name),
        }))
    }

    /// What the card says of itself, for a script and for tests: the one that stands, the one that is pointed at, the tiles in the order they are drawn, and the names that stand under them in the order of
    /// the list (a scene that reads like another of its group says its plugin), and the twin of the one that is pointed at where it has one.
    pub fn describe(&self) -> String {
        let key = |at: usize| self.list.get(at).map_or_else(String::new, |entry| entry.key.to_string());
        // One item for each group: its heading and then its tiles, the rows of a group one after another.
        let mut rows: Vec<String> = Vec::new();
        for line in lines(&self.kinds()) {
            match line {
                Line::Heading(made) => rows.push(format!("[{made:?}]")),
                Line::Tiles(row) => {
                    let tiles = row.iter().map(|at| key(*at)).collect::<Vec<_>>().join(" ");
                    match rows.last_mut() {
                        Some(group) => {
                            group.push(' ');
                            group.push_str(&tiles);
                        }
                        None => rows.push(tiles),
                    }
                }
            }
        }
        let captions = self.captions();
        let names: Vec<&str> = captions.iter().map(SharedString::as_ref).collect();
        // Where the front tab is in a project: which choice is on, whose name it is, and what the project's table says (`nothing` where it says no background).
        let on = match self.scope {
            Scope::All => "all",
            Scope::This => "this",
            Scope::Thread => "thread",
        };
        let scope = self.front.as_ref().map_or_else(String::new, |front| {
            let says = front.own.as_ref().map_or("nothing", ThreadBackground::word);
            format!("  scene card scope: {on} project {}, the project says {says}\n", front.name)
        });
        // Where the front Thread has an id: which choice is on, and what the Thread says (`nothing` where it follows its project).
        let thread = self.thread.as_ref().map_or_else(String::new, |thread| {
            let says = thread.own.as_ref().map_or("nothing", ThreadBackground::word);
            format!("  scene card thread: scope {on}, the thread says {says}\n")
        });
        let mut said = format!(
            "  scene card: stands {}, pointed {}, tiles {}\n  scene card names: {}\n",
            self.worn_at().map_or_else(String::new, key),
            key(self.at),
            rows.join(" | "),
            names.join(" | ")
        );
        if let Some(twin) = self.twin_line(self.at) {
            said.push_str(&format!("  scene card twin: {twin}\n"));
        }
        said.push_str(&scope);
        said.push_str(&thread);
        said.push_str(&match self.standing_plugin() {
            Some(plugin) => format!("  scene card agent: change {plugin}\n"),
            None => "  scene card agent: make\n".to_string(),
        });
        said
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if modifiers.platform || modifiers.control || modifiers.alt {
            return;
        }
        let arrow = match event.keystroke.key.as_str() {
            "left" => Some(Go::Left),
            "right" => Some(Go::Right),
            "up" => Some(Go::Up),
            "down" => Some(Go::Down),
            _ => None,
        };
        if let Some(arrow) = arrow {
            let lines = lines(&self.kinds());
            let to = walk(&lines, self.at, arrow);
            self.point_at(to, cx);
            if let Some(line) = line_of(&lines, to) {
                self.scroll.scroll_to_item(line);
            }
            cx.stop_propagation();
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.emit(SceneCardEvent::Close);
                cx.stop_propagation();
            }
            "enter" => {
                self.choose(self.at, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    /// One tile: the picture, and under it the name. The one that stands now has a dot on its corner, the one the pointer is on has the ring.
    fn tile(&self, at: usize, worn: Option<usize>, caption: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let entry = &self.list[at];
        let name = format!("scene-card-tile-{}", entry.key.replace('/', "-"));
        let pointed = at == self.at;
        let frame = div()
            .relative()
            .w_full()
            .h(px(THUMB_HEIGHT))
            .shaped(Form::Mark)
            .when(pointed, |frame| frame.shadow(controls::focus_ring(&theme)))
            .child(thumbnail(entry, &theme))
            .when(worn == Some(at), |frame| {
                // The one that stands: a dot in the text's ink on a round of the ground, which reads over any picture (the accent is for what can be pressed: `accent_rules`).
                // Two dots of `widgets::dot`, the one in the other, so that this file draws no capsule of its own.
                frame.child(widgets::dot(backdrops::ground(&theme), 14.0).absolute().top(px(5.0)).right(px(5.0)).flex().items_center().justify_center().child(widgets::dot(theme.text, 8.0)))
            });
        let tile = div()
            .id(SharedString::from(name.clone()))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| this.point_at(at, cx)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose(at, cx)))
            .child(frame)
            .child(div().w_full().line_clamp(2).text_ellipsis().text_center().text_size(px(11.5)).text_color(if pointed { theme.text } else { theme.text_dim }).child(caption));
        named(tile, move || name).into_any_element()
    }

    /// The choices at the head: `All projects`, `This project: NAME` where a project is there and `This Thread` where the Thread has an id, one track, as the pages of Settings have them. The
    /// widest first, as Settings has two of them.
    fn scope_track(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let on = self.scope;
        let choice = |slug: &'static str, label: String, scope: Scope, cx: &mut Context<Self>| {
            let name = format!("scene-card-scope-{slug}");
            named(
                controls::segment(SharedString::from(name.clone()), SharedString::from(label), on == scope, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose_scope(scope, cx))),
                move || name,
            )
        };
        let mut track = controls::segmented(theme).child(choice("all", tr!("All projects").to_string(), Scope::All, cx));
        if let Some(front) = &self.front {
            let cut = if self.thread.is_some() { 14 } else { 22 };
            track = track.child(choice("this", this_label(&front.name, cut), Scope::This, cx));
        }
        if self.thread.is_some() {
            track = track.child(choice("thread", tr!("This Thread").to_string(), Scope::Thread, cx));
        }
        track.into_any_element()
    }

    /// The way back for a project that has a background of its own: `Reset to general`, a quiet link beside the choices. For a Thread that chose one it is `Follow the project` (`Reset to general`
    /// where the Thread is in no project).
    fn reset_link(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let ink = theme.text;
        let words = if self.scope == Scope::Thread && self.front.is_some() { tr!("Follow the project") } else { tr!("Reset to general") };
        named(
            div()
                .id("scene-card-reset")
                .flex_none()
                .cursor_pointer()
                .text_size(px(11.5))
                .text_color(theme.text_dim)
                .hover(move |style| style.text_color(ink))
                .child(SharedString::from(words))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.reset(cx))),
            || "scene-card-reset".to_string(),
        )
        .into_any_element()
    }

    /// The plugin that gives the background that stands, where it is a scene of one.
    fn standing_plugin(&self) -> Option<String> {
        match &self.list.get(self.worn_at()?)?.draw {
            Draw::Scene(scene) => Some(scene.plugin.clone()),
            _ => None,
        }
    }

    /// The way to an agent: `Change with an agent` where the background that stands is a scene of a plugin (the plugin is changed in a copy of its own), `Make one with an agent` where it is not (a new
    /// plugin, made from the template). It stands in the head and is quiet, as `Reset to general` is.
    pub fn ask_agent(&mut self, cx: &mut Context<Self>) {
        match self.standing_plugin() {
            Some(plugin) => cx.emit(SceneCardEvent::Change(plugin)),
            None => cx.emit(SceneCardEvent::Make),
        }
    }

    fn agent_link(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let ink = theme.text;
        let words = if self.standing_plugin().is_some() { tr!("Change with an agent") } else { tr!("Make one with an agent") };
        named(
            div()
                .id("scene-card-agent")
                .flex_none()
                .cursor_pointer()
                .text_size(px(11.5))
                .text_color(theme.text_dim)
                .hover(move |style| style.text_color(ink))
                .child(SharedString::from(words))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ask_agent(cx))),
            || "scene-card-agent".to_string(),
        )
        .into_any_element()
    }
}

/// The kind of look a scene is made for, from its first picture, which is the back of it (the picture as the card keeps it, at the size of a tile: the blocks that it is told by are the same): none while
/// the picture is being read, and the dark side where it cannot be read or has no colour to tell.
fn made_of(scene: &SceneData, window: &mut Window, cx: &mut App) -> Option<Made> {
    let Some(layer) = scene.layers.first() else { return Some(Made::ForDark) };
    match small::covering(&layer.file, window, cx) {
        Picture::Reading => None,
        Picture::Unreadable => Some(Made::ForDark),
        Picture::Ready(image) => {
            let size = image.size(0);
            let tones = image.as_bytes(0).map(|bytes| tones_of(bytes, usize::from(size.width), usize::from(size.height))).unwrap_or_default();
            Some(made_for(&tones).unwrap_or(Made::ForDark))
        }
    }
}

/// A live thumbnail of a background, filling the box it is put in: a plugin's scene is its layers from the back to the front, each covering the box, over the ground of the Thread in the look that is
/// worn (so a layer with see-through parts shows what it will show there); a picture that `backdrops` draws is drawn by its own painter at rest, the whole room in miniature; the field of letters
/// is a few of them; the plain ground is the ground. The line round it is laid over all, so that a scene as pale as the ground is found. A layer that cannot be read is left out, as the Thread
/// leaves it out. The card, the row of Settings and the row of a plugin's card draw their pictures with this one function.
pub fn thumbnail(entry: &Backdrop, theme: &Theme) -> AnyElement {
    let edge = || div().absolute().inset_0().shaped(Form::Mark).edged(design::edge(theme, Tone::Floating));
    let inside: Vec<AnyElement> = match &entry.draw {
        // A scene that is cut into parts has its layers in frames of a canvas, which the tile lays as the Thread does (`thumb`); the layers of the rest are whole pictures that cover the tile.
        Draw::Scene(scene) if scene.canvas.is_some() => thumb::layers(scene),
        // A layer that shows nothing at rest (the other phase of a pattern that breathes) is no part of the picture, and one that shows part of itself shows as much.
        Draw::Scene(scene) => scene
            .layers
            .iter()
            .filter(|layer| layer.rest > 0.0)
            .map(|layer| {
                img(small::cover(layer.file.clone()))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .shaped(Form::Mark)
                    .object_fit(ObjectFit::Cover)
                    .opacity(layer.rest)
                    .with_fallback(|| div().into_any_element())
                    .into_any_element()
            })
            .collect(),
        Draw::Field => vec![letters(theme)],
        Draw::Nothing => Vec::new(),
    };
    div().relative().size_full().overflow_hidden().shaped(Form::Mark).bg(backdrops::ground(theme)).children(inside).child(edge()).into_any_element()
}

/// What the thumbnail of the field of letters shows: a few letters and digits in the faint ink, as the field has them over the ground.
fn letters(theme: &Theme) -> AnyElement {
    let ink = Hsla { a: 0.7, ..theme.text_faint };
    // Three rows of four cells, a letter and a digit each, none of them a word: the cells are made, not written, so that no text of the window stands here. Four and not five, so that the dot of the
    // tile that stands has its corner to itself.
    let letters: Vec<char> = ('a'..='z').chain('A'..='Z').collect();
    let rows: Vec<String> = (0..3usize)
        .map(|row| (0..4usize).map(|column| format!("{}{}", letters[(row * 11 + column * 7) % letters.len()], (row * 3 + column * 2 + 1) % 10)).collect::<Vec<_>>().join("  "))
        .collect();
    div().absolute().inset_0().px(px(8.0)).flex().flex_col().justify_around().text_size(px(9.0)).text_color(ink).children(rows.into_iter().map(|row| div().child(row))).into_any_element()
}

impl Focusable for SceneCard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SceneCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.measure(window, cx);
        let theme = self.theme;
        let lines = lines(&self.kinds());
        let worn = self.worn_at();
        let captions = self.captions();
        let viewport = window.viewport_size();
        let top = BAR_HEIGHT + MARGIN;
        let twins = self.has_twins();
        let scope = if self.front.is_some() || self.thread.is_some() { SCOPE_ROW } else { 0.0 };
        let chrome = CHROME + scope + if twins { TWIN_LINE + 10.0 } else { 0.0 };
        let list_most = (f32::from(viewport.height) - top - MARGIN - chrome).max(120.0);
        let body: Vec<AnyElement> = lines
            .iter()
            .map(|line| match line {
                Line::Heading(made) => div()
                    .w_full()
                    .pt(px(6.0))
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(theme.text_dim)
                    .child(SharedString::from(made.heading()))
                    .into_any_element(),
                Line::Tiles(row) => div()
                    .w_full()
                    .flex()
                    .gap(px(GAP))
                    .children(row.iter().map(|at| self.tile(*at, worn, captions[*at].clone(), cx)))
                    .children((row.len()..COLUMNS).map(|_| div().flex_1().min_w_0()))
                    .into_any_element(),
            })
            .collect();
        let title = div().flex_1().min_w_0().truncate().text_size(px(15.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(tr!("Scene")));
        let head = div().flex().items_center().gap(px(10.0)).child(title).child(self.agent_link(cx)).child(named(
            widgets::round_button("scene-card-x", assets::CLOSE, theme, 28.0).on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SceneCardEvent::Close))),
            || "scene-card-x".to_string(),
        ));
        let scope_row = (self.front.is_some() || self.thread.is_some()).then(|| {
            let has_own = match self.scope {
                Scope::This => self.front.as_ref().is_some_and(|front| front.own.is_some()),
                Scope::Thread => self.thread.as_ref().is_some_and(|thread| thread.own.is_some()),
                Scope::All => false,
            };
            let reset = has_own.then(|| self.reset_link(cx));
            div().flex().items_center().justify_between().gap(px(10.0)).child(self.scope_track(cx)).children(reset)
        });
        let hint = div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(tr!("Point at one to see it behind the Thread. Return chooses it, Escape puts the old one back")));
        let list = div().id("scene-card-list").flex().flex_col().gap(px(GAP)).max_h(gpui_kit::px(list_most)).overflow_y_scroll().track_scroll(&self.scroll).children(body);
        // The twin of the scene that is pointed at, on a line of its own that stands where it is whether it has words or not, so that the list does not move under the pointer; a card of scenes that have no twins has none.
        let twin = twins.then(|| div().h(px(TWIN_LINE)).flex_none().truncate().text_size(px(11.5)).text_color(theme.text_dim).children(self.twin_line(self.at)));
        let card = widgets::card_of(theme, design::CARD)
            .w(px(WIDTH))
            .max_w_full()
            .p(px(design::LG))
            .gap(px(10.0))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.take_keyboard(window, cx);
                cx.stop_propagation();
            }))
            .child(head)
            .children(scope_row)
            .child(hint)
            .child(list)
            .children(twin);
        // Over the window with NO scrim and at the right, as the editor of a colour scheme stands: the Thread behind is what the card is for, so it is seen whole beside the card, and a press
        // on the window beside it does nothing (Escape and the close button put the card away).
        div()
            .id("scene-card")
            .focus_trap("scene-card-trap", &self.focus)
            .key_context("SceneCard")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_end()
            .items_start()
            .pt(px(top))
            .px(px(MARGIN))
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(card)
    }
}

//! The card that chooses what stands behind the Threads: `Scene...` of the palette and the row `Thread background` of Settings open this one card (A1145: the scenes were chosen in
//! Settings with the Thread covered, and "Settings must be closed to see which is which").
//!
//! Every background of the list is a live thumbnail: the five of ours first, then the pictures of the plugins under the kind of look each is made for (`made_for`, measured from the
//! picture itself). The pointer or an arrow key PREVIEWS the one it is on behind the card, as a colour scheme is tried on a look (`Shell::try_looks`): nothing is written, and the
//! Threads of every window wear it at once (`backdrops::set_preview`). Return or a click chooses it and writes it; Escape or the close button puts the old one back. The card is a card
//! at the right of the window with no scrim, as the editor of a colour scheme is (`theme_editor_ui`): a card that stood over the middle would hide what it is for.
//!
//! The card does no writing itself: it hands the changes of the file to the window in an event (`SceneCardEvent::Save`), which is how Settings hands its picks on.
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
use crate::picture_cache::{self, Picture};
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

// ---- what a picture is made for --------------------------------------------------------------------------------

/// What kind of look a background is made for: the five of ours take the inks of whichever look is worn, and a picture of a plugin is dark or light and is best on a look that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Anywhere,
    ForDark,
    ForLight,
}

impl Made {
    /// The words over its group of the card.
    pub fn heading(self) -> &'static str {
        match self {
            Made::Anywhere => tr!("Built in"),
            Made::ForDark => tr!("For a dark theme"),
            Made::ForLight => tr!("For a light theme"),
        }
    }
}

/// The mean brightness (`luma`, 0 to 255) from which a picture counts as made for a light look. The eight scenes of the plugin that Cursio carries measure under 20 or over 215, so the
/// line is near none of them; a plugin whose picture lies between has the side it is nearer to.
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

/// What a choice of `setting` writes: the general setting `thread_background`.
pub fn changes(setting: ThreadBackground) -> Vec<Change> {
    Pick::ThreadBackground(setting).changes()
}

// ---- the card --------------------------------------------------------------------------------------------------

/// What the card asks of the window.
pub enum SceneCardEvent {
    /// What the pointer or a key is on, to be worn behind the card: nothing is written. None: no preview, the old one stands.
    Try(Option<ThreadBackground>),
    /// Chosen: the changes of the file.
    Save(Vec<Change>),
    /// The card is put away and the old background stands.
    Close,
}

impl EventEmitter<SceneCardEvent> for SceneCard {}

/// How wide the card is, at the most: a narrower window has it the whole width less its margins.
const WIDTH: f32 = 560.0;
/// How far the card stands from the edges of the window.
const MARGIN: f32 = 12.0;
/// How tall the picture of a tile is, and how far apart the tiles stand.
const THUMB_HEIGHT: f32 = 62.0;
const GAP: f32 = 8.0;
/// What the card holds besides its list, in points: the head, the line under it and the room round them.
const CHROME: f32 = 112.0;

pub struct SceneCard {
    focus: FocusHandle,
    scroll: ScrollHandle,
    theme: Theme,
    /// Every background there was when the card opened, and what each is called (`backdrops::labels`).
    list: Vec<Backdrop>,
    names: Vec<SharedString>,
    /// The kind of look each is made for: none while a picture of a scene is still being read.
    made: Vec<Option<Made>>,
    /// What the Threads wear: the setting, as the window holds it.
    general: ThreadBackground,
    /// The entry the pointer or a key is on.
    at: usize,
}

impl SceneCard {
    /// The card over the backgrounds there are now. `general` is the setting; the card opens on the background that stands.
    pub fn new(theme: Theme, general: ThreadBackground, cx: &mut Context<Self>) -> Self {
        let list = backdrops::all();
        let names = backdrops::labels(&list);
        let made = list.iter().map(|entry| if matches!(entry.draw, Draw::Scene(_)) { None } else { Some(Made::Anywhere) }).collect();
        let mut card = SceneCard { focus: cx.focus_handle(), scroll: ScrollHandle::new(), theme, list, names, made, general, at: 0 };
        card.at = card.worn_at().unwrap_or(0);
        card
    }

    /// The keyboard goes to the card, where the arrows, Return and Escape are heard.
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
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

    /// The place in the list of the background that stands: the drawn one (`backdrops::shown`), which is the first where a scene's plugin is off.
    fn worn_at(&self) -> Option<usize> {
        let shown = backdrops::shown(&self.general);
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

    /// The entry `at` is chosen: the changes go to the window, and where it is what already stands the card is only put away.
    pub fn choose(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.list.get(at) else { return };
        if self.worn_at() == Some(at) {
            cx.emit(SceneCardEvent::Close);
        } else {
            cx.emit(SceneCardEvent::Save(changes(entry.setting())));
        }
    }

    /// Reads the kind of every scene whose first picture has been read (the same picture the tile draws, from the same bounded cache), so a scene stands in its group as soon as it can be told.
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

    /// What the card says of itself, for a script and for tests: the one that stands, the one that is pointed at, the tiles in the order they are drawn, and the names that stand under them in the order of
    /// the list (a scene that reads like another says its plugin).
    pub fn describe(&self) -> String {
        let key = |at: usize| self.list.get(at).map_or_else(String::new, |entry| entry.key.to_string());
        let rows: Vec<String> = lines(&self.kinds())
            .iter()
            .map(|line| match line {
                Line::Heading(made) => format!("[{made:?}]"),
                Line::Tiles(row) => row.iter().map(|at| key(*at)).collect::<Vec<_>>().join(" "),
            })
            .collect();
        let names: Vec<&str> = self.names.iter().map(SharedString::as_ref).collect();
        format!(
            "  scene card: stands {}, pointed {}, tiles {}\n  scene card names: {}\n",
            self.worn_at().map_or_else(String::new, key),
            key(self.at),
            rows.join(" | "),
            names.join(" | ")
        )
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
    fn tile(&self, at: usize, worn: Option<usize>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let entry = &self.list[at];
        let name = format!("scene-card-tile-{}", entry.key.replace('/', "-"));
        let pointed = at == self.at;
        let frame = div()
            .relative()
            .w_full()
            .h(px(THUMB_HEIGHT))
            .rounded(px(controls::RADIUS))
            .when(pointed, |frame| frame.shadow(controls::focus_ring(&theme)))
            .child(thumbnail(entry, &theme))
            .when(worn == Some(at), |frame| frame.child(div().absolute().top(px(5.0)).right(px(5.0)).child(widgets::dot(theme.accent, 8.0))));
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
            .child(div().w_full().truncate().text_center().text_size(px(11.5)).text_color(if pointed { theme.text } else { theme.text_dim }).child(self.names[at].clone()));
        named(tile, move || name).into_any_element()
    }
}

/// The kind of look a scene is made for, from its first picture, which is the back of it: none while the picture is being read, and the dark side where it cannot be read or has no colour to tell.
fn made_of(scene: &SceneData, window: &mut Window, cx: &mut App) -> Option<Made> {
    let Some(layer) = scene.layers.first() else { return Some(Made::ForDark) };
    match picture_cache::loaded_layer(&layer.file, window, cx) {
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
    let edge = || div().absolute().inset_0().rounded(px(controls::RADIUS)).edged(design::edge(theme, Tone::Floating));
    let inside: Vec<AnyElement> = match &entry.draw {
        Draw::Scene(scene) => scene
            .layers
            .iter()
            .map(|layer| {
                img(picture_cache::layer_source(layer.file.clone()))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded(px(controls::RADIUS))
                    .object_fit(ObjectFit::Cover)
                    .with_fallback(|| div().into_any_element())
                    .into_any_element()
            })
            .collect(),
        Draw::Pieces { plan, .. } => vec![backdrops::thumbnail_of(*plan, *theme)],
        Draw::Field => vec![letters(theme)],
        Draw::Nothing => Vec::new(),
    };
    div().relative().size_full().overflow_hidden().rounded(px(controls::RADIUS)).bg(backdrops::ground(theme)).children(inside).child(edge()).into_any_element()
}

/// What the thumbnail of the field of letters shows: a few letters and digits in the faint ink, as the field has them over the ground.
fn letters(theme: &Theme) -> AnyElement {
    let ink = Hsla { a: 0.7, ..theme.text_faint };
    // words-allow: a sample of letters and digits, no words
    let rows = ["k7  Zq  3m  Rf  9a", "x2  Hv  8t  Lc  5n", "Pd  4y  Bs  6w  Je"];
    div().absolute().inset_0().px(px(8.0)).flex().flex_col().justify_around().text_size(px(9.0)).text_color(ink).children(rows.map(|row| div().child(row))).into_any_element()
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
        let viewport = window.viewport_size();
        let top = BAR_HEIGHT + MARGIN;
        let list_most = (f32::from(viewport.height) - top - MARGIN - CHROME).max(120.0);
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
                    .children(row.iter().map(|at| self.tile(*at, worn, cx)))
                    .children((row.len()..COLUMNS).map(|_| div().flex_1().min_w_0()))
                    .into_any_element(),
            })
            .collect();
        let title = div().flex_1().min_w_0().truncate().text_size(px(15.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(tr!("Scene")));
        let head = div().flex().items_center().gap(px(10.0)).child(title).child(named(
            widgets::round_button("scene-card-x", assets::CLOSE, theme, 28.0).on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SceneCardEvent::Close))),
            || "scene-card-x".to_string(),
        ));
        let hint = div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(tr!("Point at one to see it behind the Thread. Return chooses it, Escape puts the old one back")));
        let list = div().id("scene-card-list").flex().flex_col().gap(px(GAP)).max_h(gpui_kit::px(list_most)).overflow_y_scroll().track_scroll(&self.scroll).children(body);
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
            .child(hint)
            .child(list);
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

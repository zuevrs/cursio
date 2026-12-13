//! The pictures on the cards of the Appearance page that choose how Cursio looks: a miniature window for each mode of the theme
//! (dark, light, and auto, which is half of each) and one for each place the tabs can be (along the top or the bottom, down the
//! left side or the right), and the dots of the colour scheme that is in use.
//!
//! What a miniature window is made of is plain numbers (`Block`: a part, and where it is as a fraction of the window), so that a
//! test can read it; the divs are drawn from those numbers, in the colours of the theme that the window is shown in. The same
//! tones as the real window has (the Ground it stands on, the pane that is a card on it, the tab that is raised), solid, so that a
//! picture cannot say what the window does not look like.

use super::*;
use crate::theme::{Appearance, mix, to_hsla};
use gpui_kit::{Image, ImageFormat, ImageSource, ObjectFit, StyledImage as _, img, relative};
use std::sync::{Arc, Mutex, PoisonError};

/// How big a card's picture is, in design points: a window is a little wider than it is tall. It is low, so that the page has
/// its other settings in view under the two rows of pictures.
pub(crate) const PICTURE: (f32, f32) = (96.0, 52.0);

/// How big the picture of one of the four places of the tabs is: the window of `PICTURE` made smaller so that the four cards stand in one line of their track where the page is narrowest.
const PLACE_PICTURE: (f32, f32) = (64.0, 36.0);

/// What a part of a miniature window is, which says what it is filled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// The window itself.
    Window,
    /// What holds the tabs: the strip along the top, or the sidebar.
    Bar,
    /// The tab that is in front, and one that is behind.
    TabFront,
    TabBack,
    /// A terminal pane, a line of its text, and its prompt.
    Pane,
    Line,
    Prompt,
}

/// A part of a miniature window, and where it is: the left and top edge, the width and the height, each as a fraction of the
/// window's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Block {
    pub(super) part: Part,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

const fn at(part: Part, x: f32, y: f32, w: f32, h: f32) -> Block {
    Block { part, x, y, w, h }
}

/// The window with its tabs where the layout puts them, as small blocks: the first of them is the window itself and the
/// rest are drawn over it in order.
pub(super) fn window(layout: config::TabsLayout) -> Vec<Block> {
    use Part::*;
    match layout {
        config::TabsLayout::Horizontal => vec![
            at(Window, 0.0, 0.0, 1.0, 1.0),
            at(Bar, 0.0, 0.0, 1.0, 0.22),
            at(TabFront, 0.05, 0.05, 0.27, 0.12),
            at(TabBack, 0.35, 0.05, 0.22, 0.12),
            at(TabBack, 0.60, 0.05, 0.22, 0.12),
            at(Pane, 0.04, 0.28, 0.92, 0.68),
            at(Prompt, 0.09, 0.38, 0.12, 0.07),
            at(Line, 0.24, 0.38, 0.40, 0.07),
            at(Line, 0.09, 0.52, 0.62, 0.06),
            at(Line, 0.09, 0.64, 0.46, 0.06),
            at(Line, 0.09, 0.76, 0.54, 0.06),
        ],
        config::TabsLayout::Vertical => vec![
            at(Window, 0.0, 0.0, 1.0, 1.0),
            at(Bar, 0.0, 0.0, 0.30, 1.0),
            at(TabFront, 0.04, 0.10, 0.22, 0.14),
            at(TabBack, 0.04, 0.29, 0.22, 0.14),
            at(TabBack, 0.04, 0.48, 0.22, 0.14),
            at(Pane, 0.34, 0.08, 0.62, 0.84),
            at(Prompt, 0.40, 0.20, 0.09, 0.07),
            at(Line, 0.52, 0.20, 0.30, 0.07),
            at(Line, 0.40, 0.34, 0.46, 0.06),
            at(Line, 0.40, 0.46, 0.34, 0.06),
            at(Line, 0.40, 0.58, 0.40, 0.06),
        ],
    }
}

/// The window with its tabs at one of the four places a choice can put them (`TabsPlace`): the strip along the top or the bottom, the list down the left or the right edge. The top and the left
/// are the two windows `window` draws; the other two are those turned over, the bar and its tabs at the opposite edge and the pane on the side that is left.
pub(super) fn window_at(place: config::TabsPlace) -> Vec<Block> {
    use Part::*;
    match place {
        config::TabsPlace::Top => window(config::TabsLayout::Horizontal),
        config::TabsPlace::Left => window(config::TabsLayout::Vertical),
        config::TabsPlace::Bottom => vec![
            at(Window, 0.0, 0.0, 1.0, 1.0),
            at(Bar, 0.0, 0.78, 1.0, 0.22),
            at(TabFront, 0.05, 0.83, 0.27, 0.12),
            at(TabBack, 0.35, 0.83, 0.22, 0.12),
            at(TabBack, 0.60, 0.83, 0.22, 0.12),
            at(Pane, 0.04, 0.04, 0.92, 0.68),
            at(Prompt, 0.09, 0.14, 0.12, 0.07),
            at(Line, 0.24, 0.14, 0.40, 0.07),
            at(Line, 0.09, 0.28, 0.62, 0.06),
            at(Line, 0.09, 0.40, 0.46, 0.06),
            at(Line, 0.09, 0.52, 0.54, 0.06),
        ],
        config::TabsPlace::Right => vec![
            at(Window, 0.0, 0.0, 1.0, 1.0),
            at(Bar, 0.70, 0.0, 0.30, 1.0),
            at(TabFront, 0.74, 0.10, 0.22, 0.14),
            at(TabBack, 0.74, 0.29, 0.22, 0.14),
            at(TabBack, 0.74, 0.48, 0.22, 0.14),
            at(Pane, 0.04, 0.08, 0.62, 0.84),
            at(Prompt, 0.10, 0.20, 0.09, 0.07),
            at(Line, 0.22, 0.20, 0.30, 0.07),
            at(Line, 0.10, 0.34, 0.46, 0.06),
            at(Line, 0.10, 0.46, 0.34, 0.06),
            at(Line, 0.10, 0.58, 0.40, 0.06),
        ],
    }
}

/// What a part is filled with, in the colours of a theme: the tones the real parts have. The window and what holds the tabs are
/// the Ground, the tab in front is raised on it and a tab behind it is lit a little, the pane is the terminal's own colour, and
/// what is written on it is that colour taken towards the text's. Nothing in it is see-through.
fn fill(part: Part, theme: &Theme) -> Hsla {
    let solid = |color: Hsla| Hsla { a: 1.0, ..color };
    let pane = to_hsla(theme.term.bg);
    match part {
        Part::Window | Part::Bar => solid(design::fill(theme, Tone::Ground)),
        Part::TabFront => solid(design::fill(theme, Tone::Raised)),
        Part::TabBack => design::selected(theme, Tone::Ground),
        Part::Pane => pane,
        Part::Line => mix(pane, to_hsla(theme.term.fg), 0.45),
        // accent: own-colour — the prompt in the picture of a preset
        Part::Prompt => theme.accent,
    }
}

/// How round a part is, in design points: what is small is rounder than what is big.
fn radius(part: Part) -> f32 {
    match part {
        Part::Window | Part::Bar => 0.0,
        Part::Pane => 3.0,
        Part::TabFront | Part::TabBack => 2.5,
        Part::Line | Part::Prompt => 1.5,
    }
}

/// A miniature window, drawn from its blocks in the colours of a theme.
pub(super) fn mock(blocks: &[Block], theme: &Theme) -> Div {
    mock_in(blocks, theme, PICTURE)
}

/// The same window at a size of its own (`PLACE_PICTURE`): the blocks are fractions, so they follow it.
fn mock_in(blocks: &[Block], theme: &Theme, (width, height): (f32, f32)) -> Div {
    div().relative().flex_none().w(px(width)).h(px(height)).overflow_hidden().children(blocks.iter().map(|block| {
        div()
            .absolute()
            .left(relative(block.x))
            .top(relative(block.y))
            .w(relative(block.w))
            .h(relative(block.h))
            .rounded(px(radius(block.part)))
            .bg(fill(block.part, theme))
    }))
}

/// The same window, the left half of it in one theme and the right half in another: what "follow the system" is.
fn mock_halves(blocks: &[Block], left: &Theme, right: &Theme) -> Div {
    let (width, height) = PICTURE;
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .overflow_hidden()
        .child(div().absolute().top_0().left_0().w(px(width / 2.0)).h(px(height)).overflow_hidden().child(mock(blocks, left)))
        .child(
            div()
                .absolute()
                .top_0()
                .right_0()
                .w(px(width / 2.0))
                .h(px(height))
                .overflow_hidden()
                .child(mock(blocks, right).absolute().top_0().left(px(-width / 2.0))),
        )
}

/// The sides of the icon's tile in a card: one tile alone, and each of the two that stand side by side for Automatic, in design points.
const ICON_TILE: f32 = 44.0;
const ICON_PAIR: f32 = 28.0;
const ICON_PAIR_GAP: f32 = 4.0;
/// How wide the room of an icon card's picture is: narrower than a miniature window's, so that the six choices stand in one line where the page is narrowest.
const ICON_ROOM: f32 = 64.0;

/// The room of a card's picture that the tile or tiles of the icon stand in, in the middle of it.
fn icon_plate() -> Div {
    div().flex_none().w(px(ICON_ROOM)).h(px(PICTURE.1)).flex().items_center().justify_center()
}

/// How much of a picture of the app's icon its plate takes across: the icon grid keeps 100 of 1024 clear on every side, where the plate's soft shadow falls (`icon/make_icon.py`).
const PLATE_SHARE: f32 = 824.0 / 1024.0;

/// A picture of an artwork in the form that GPUI draws, made once for each: GPUI finds a picture that it has decoded by an id that it makes from the bytes, so a picture made again in every frame
/// would be copied and hashed again in every frame.
fn picture_of(bytes: &'static [u8]) -> Arc<Image> {
    static KEPT: Mutex<Vec<(usize, Arc<Image>)>> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let key = bytes.as_ptr() as usize;
    if let Some((_, image)) = kept.iter().find(|(at, _)| *at == key) {
        return image.clone();
    }
    let image = Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()));
    kept.push((key, image.clone()));
    image
}

/// An artwork as a small tile: its own picture, the one the Dock gets, with its plate and the soft edge of it, and never a drawing of it by blocks. The picture is drawn so large that its PLATE is `side` across, so the
/// tile is as big as the plate it shows; the clear margin of the picture stands over the tile's edge and takes no room, so the tile keeps its size and its place in the card.
fn art_tile(bytes: &'static [u8], side: f32) -> Div {
    let whole = side / PLATE_SHARE;
    let margin = (whole - side) / 2.0;
    div().relative().flex_none().w(px(side)).h(px(side)).child(
        img(ImageSource::Image(picture_of(bytes))).absolute().top(px(-margin)).left(px(-margin)).w(px(whole)).h(px(whole)).object_fit(ObjectFit::Contain),
    )
}

/// The icon of the app as one small tile, for a place that shows the icon by itself (the icon that is dragged into System Settings from the page of permissions, b5210): the first picture of the artwork
/// that the Dock wears (`tile_pictures`), `side` across. None where the Dock has no artwork to show.
pub(super) fn icon_tile(art: config::AppIconArt, side: f32) -> Option<Div> {
    tile_pictures(art).first().map(|bytes| art_tile(bytes, side))
}

/// The tile or the tiles of an artwork in the middle of the room of a card's picture (`dock_icon::tile_pictures`): one tile, and for Automatic the light one and the dark one side by side, each smaller.
fn art_tiles(art: config::AppIconArt) -> Div {
    let pictures = tile_pictures(art);
    let side = if pictures.len() > 1 { ICON_PAIR } else { ICON_TILE };
    icon_plate().gap(px(ICON_PAIR_GAP)).children(pictures.into_iter().map(|bytes| art_tile(bytes, side)))
}

// What the tiles of an artwork show. The Dock is the Mac's, and a page of Windows has no row for its artwork (`mac_only`), so there is nothing there for a tile to show.
#[cfg(target_os = "macos")]
use crate::dock_icon::tile_pictures;
#[cfg(not(target_os = "macos"))]
fn tile_pictures(_art: config::AppIconArt) -> Vec<&'static [u8]> {
    Vec::new()
}

/// Cursio's own look of a mode: the picture of "Dark" is the dark window Cursio opens with, whatever scheme is in use.
fn mode_theme(appearance: Appearance) -> Theme {
    Theme::from_scheme(schemes::default_for(appearance))
}

impl SettingsView {
    /// One choice: a picture over the word for it, raised in its track when it is the one that is chosen. A click makes the choice.
    /// `id` and the word make its name to the scripts, as the choices of a bar of segments have theirs (`theme-dark`,
    /// `tabs-side-left`).
    ///
    /// `group` is the whole row of cards, as the word of each and what choosing it does, and `at` is this card's place in it: the arrows
    /// go from card to card and choose, as they do in a row of segments (P2-9 of the second audit: they did nothing here, and the
    /// three cards were three stops of the Tab key that took only Enter and Space).
    pub(super) fn preset(
        &self,
        id: &'static str,
        group: &[(&'static str, Pick)],
        at: usize,
        chosen: bool,
        picture: Div,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // A card of the theme shows its look on the window while the pointer is on it.
        let try_as = match &group[at].1 {
            Pick::Theme(choice) => Some(*choice),
            _ => None,
        };
        self.preset_stop(id, group, at, chosen, true, try_as, None, picture, cx)
    }

    /// `preset`, and whether the card is a stop of the Tab key, and which look the window is asked to wear while the pointer is on the card (`try_as`: a card of the theme says its own
    /// choice, a card of a strip of looks says the look it shows, whatever it writes when it is pressed; none for a card that is no look). A row of a few cards makes each a stop; a
    /// strip of a few dozen (the strips of looks, b3478) makes only one a stop, as a row of segments does, and the arrows go from that one to the others, which a press or an arrow key still reaches.
    /// `max_w` is the most the card may be wide: a card in a strip of looks is never wider than its place in the strip, so a name of wide letters is cut by the card and not grown over its neighbours.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn preset_stop(
        &self,
        id: &'static str,
        group: &[(&'static str, Pick)],
        at: usize,
        chosen: bool,
        tab_stop: bool,
        try_as: Option<ThemeChoice>,
        max_w: Option<f32>,
        picture: Div,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (label, pick) = group[at].clone();
        let name_of = |label: &str| format!("{id}-{}", probe::slug(crate::i18n::source(label), String::new));
        let name = name_of(label);
        // A stop of the Tab key: Enter and Space choose it, as a click does.
        let stop = self.stop(&name, cx);
        let ring = self.ringed(&stop);
        let (theme, keyed) = (self.theme, pick.clone());
        let row: Vec<(String, Pick)> = group.iter().map(|(label, pick)| (name_of(label), pick.clone())).collect();
        // A card of a look shows it on the window while the pointer is on it: the look is only tried, and the click keeps it.
        let hover = try_as.map(|choice| cx.listener(move |this, on: &bool, _, cx| if *on { this.try_look(Some(choice), cx) } else { this.leave_look(choice, cx) }));
        named(
            controls::picture_choice(SharedString::from(name.clone()), label, chosen, picture, &self.theme)
                .relative()
                .when_some(max_w, |card, width| card.max_w(px(width)))
                .track_focus(&stop.tab_stop(tab_stop))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    if matches!(key, "enter" | "space") {
                        this.pick(keyed.clone(), cx);
                        cx.stop_propagation();
                    } else if let Some(to) = keys::choice_key(key, at, row.len(), event.is_held) {
                        // The card that the key goes to is chosen and has the keyboard; a key that goes nowhere is still the row's, so
                        // that it does not go on to turn the page.
                        if to != at {
                            let (next, pick) = &row[to];
                            this.pick(pick.clone(), cx);
                            let handle = this.stop(next, cx);
                            window.focus(&handle, cx);
                        }
                        cx.stop_propagation();
                    }
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)))
                .when_some(hover, |card, hover| card.on_hover(hover))
                .when(ring, move |card| card.child(super::keys::ring_over(&theme, Form::Control.corner()))),
            move || name.clone(),
        )
        .into_any_element()
    }

    /// The modes of the theme as three small windows: dark, light, and one that is half of each, which follows the system.
    pub(super) fn theme_presets(&self, cx: &mut Context<Self>) -> Div {
        let (dark, light) = (mode_theme(Appearance::Dark), mode_theme(Appearance::Light));
        let blocks = window(config::TabsLayout::Horizontal);
        let chosen = self.chosen;
        let group = [(tr!("Dark"), Pick::Theme(ThemeChoice::Dark)), (tr!("Light"), Pick::Theme(ThemeChoice::Light)), (tr!("Auto"), Pick::Theme(ThemeChoice::Auto))];
        controls::picture_track(&self.theme).children([
            self.preset("theme", &group, 0, chosen == ThemeChoice::Dark, mock(&blocks, &dark), cx),
            self.preset("theme", &group, 1, chosen == ThemeChoice::Light, mock(&blocks, &light), cx),
            self.preset("theme", &group, 2, chosen == ThemeChoice::Auto, mock_halves(&blocks, &dark, &light), cx),
        ])
    }

    /// The artwork of the app's icon as six tiles (`app_icon_art`): Automatic, which is the light one and the dark one side by side, the light one, the dark one, and the three colourways of the
    /// creature (Ember, Moss, Slate), each with its name under it. A tile is the picture of its artwork, the one the Dock gets (`art_tile`), the same in every look of the window.
    pub(super) fn app_icon_presets(&self, cx: &mut Context<Self>) -> Div {
        use config::AppIconArt::{Auto, Dark, Ember, Light, Moss, Slate};
        let chosen = self.config.app_icon_art;
        let group = [
            (tr!("Automatic"), Pick::AppIconArt(Auto)),
            (tr!("Light"), Pick::AppIconArt(Light)),
            (tr!("Dark"), Pick::AppIconArt(Dark)),
            (tr!("Ember"), Pick::AppIconArt(Ember)),
            (tr!("Moss"), Pick::AppIconArt(Moss)),
            (tr!("Slate"), Pick::AppIconArt(Slate)),
        ];
        // The cards wrap evenly where the room is short for all six: three and three, and not five and a sixth that stands alone (`balanced_line`).
        let widths: Vec<f32> = group
            .iter()
            .map(|(label, _)| controls::choice_shape::words_width(cx, label, controls::choice_shape::WORDS_SIZE, gpui_kit::FontWeight::NORMAL).max(ICON_ROOM) + 2.0 * controls::SM)
            .collect();
        let room = self.page_line.get() - 2.0 * controls::MD - 2.0 * controls::SEGMENT_INSET;
        let line = controls::choice_shape::balanced_line(&widths, controls::XS, room) + 2.0 * controls::SEGMENT_INSET;
        controls::picture_track(&self.theme).max_w(px(line)).children([
            self.preset("app-icon-art", &group, 0, chosen == Auto, art_tiles(Auto), cx),
            self.preset("app-icon-art", &group, 1, chosen == Light, art_tiles(Light), cx),
            self.preset("app-icon-art", &group, 2, chosen == Dark, art_tiles(Dark), cx),
            self.preset("app-icon-art", &group, 3, chosen == Ember, art_tiles(Ember), cx),
            self.preset("app-icon-art", &group, 4, chosen == Moss, art_tiles(Moss), cx),
            self.preset("app-icon-art", &group, 5, chosen == Slate, art_tiles(Slate), cx),
        ])
    }

    /// Where the tabs stand, as four small windows of the look that is in use, a word under each: along the top, along the bottom, down the left side or down the right (`TabsPlace`). The
    /// cards keep the names the words of the old list had (`tabs-side-top` ...), so a script that pressed a word presses the card.
    pub(super) fn tab_position_presets(&self, cx: &mut Context<Self>) -> Div {
        use config::TabsPlace::{Bottom, Left, Right, Top};
        let chosen = config::TabsPlace::of(&self.config);
        let group = [
            (tr!("Top"), Pick::TabsPlace(Top)),
            (tr!("Bottom"), Pick::TabsPlace(Bottom)),
            (tr!("Left"), Pick::TabsPlace(Left)),
            (tr!("Right"), Pick::TabsPlace(Right)),
        ];
        let track = controls::picture_track(&self.theme).flex_shrink_1().children([Top, Bottom, Left, Right].into_iter().enumerate().map(|(at, place)| {
            self.preset("tabs-side", &group, at, chosen == place, mock_in(&window_at(place), &self.theme, PLACE_PICTURE), cx)
        }));
        // The small Reset that a row of choices has when it is not at its default (`row_reset`), at the left of the cards: it takes out every key that any place writes, so a strip at the bottom goes with its edge.
        // The cards give up the room that the button takes, and wrap inside what is left.
        let reset = super::row_reset::of_choice(&[Top, Bottom, Left, Right], &chosen, Pick::TabsPlace);
        self.with_reset("tabs-side", track, reset, cx).max_w_full().min_w_0()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(blocks: &[Block], part: Part) -> usize {
        blocks.iter().filter(|block| block.part == part).count()
    }

    fn inside(inner: &Block, outer: &Block) -> bool {
        let slack = 1e-4;
        inner.x >= outer.x - slack
            && inner.y >= outer.y - slack
            && inner.x + inner.w <= outer.x + outer.w + slack
            && inner.y + inner.h <= outer.y + outer.h + slack
    }

    #[test]
    fn every_part_of_a_miniature_window_is_inside_the_window() {
        for layout in [config::TabsLayout::Horizontal, config::TabsLayout::Vertical] {
            let blocks = window(layout);
            let whole = blocks[0];
            assert_eq!((whole.part, whole.x, whole.y, whole.w, whole.h), (Part::Window, 0.0, 0.0, 1.0, 1.0));
            for block in &blocks {
                assert!(block.w > 0.0 && block.h > 0.0, "{block:?}");
                assert!(inside(block, &whole), "{layout:?}: {block:?} is outside of the window");
            }
        }
    }

    #[test]
    fn the_tabs_are_along_the_top_or_down_the_side_as_the_layout_says() {
        let top = window(config::TabsLayout::Horizontal);
        let side = window(config::TabsLayout::Vertical);
        for blocks in [&top, &side] {
            // One tab is in front and two are behind it, and the one in front is first.
            assert_eq!((count(blocks, Part::TabFront), count(blocks, Part::TabBack), count(blocks, Part::Bar)), (1, 2, 1));
            let tabs: Vec<&Block> = blocks.iter().filter(|block| matches!(block.part, Part::TabFront | Part::TabBack)).collect();
            assert_eq!(tabs[0].part, Part::TabFront);
        }
        let bar = |blocks: &[Block]| *blocks.iter().find(|block| block.part == Part::Bar).unwrap();
        // The strip spans the window and is low; the sidebar is the whole height and narrow.
        assert_eq!((bar(&top).w, bar(&top).h < 0.3), (1.0, true));
        assert_eq!((bar(&side).h, bar(&side).w < 0.4), (1.0, true));
        // Tabs along the top are side by side, and tabs down the side are one under another, none over another.
        let tabs = |blocks: &[Block]| -> Vec<Block> {
            blocks.iter().filter(|block| matches!(block.part, Part::TabFront | Part::TabBack)).copied().collect()
        };
        for pair in tabs(&top).windows(2) {
            assert!(pair[0].x + pair[0].w <= pair[1].x && pair[0].y == pair[1].y, "{pair:?}");
        }
        for pair in tabs(&side).windows(2) {
            assert!(pair[0].y + pair[0].h <= pair[1].y && pair[0].x == pair[1].x, "{pair:?}");
        }
        // The tabs are inside what holds them.
        for (blocks, bar) in [(&top, bar(&top)), (&side, bar(&side))] {
            assert!(tabs(blocks).iter().all(|tab| inside(tab, &bar)));
        }
    }

    #[test]
    fn the_text_of_a_pane_is_inside_the_pane_and_the_pane_is_clear_of_the_tabs() {
        for layout in [config::TabsLayout::Horizontal, config::TabsLayout::Vertical] {
            let blocks = window(layout);
            let pane = *blocks.iter().find(|block| block.part == Part::Pane).unwrap();
            let bar = *blocks.iter().find(|block| block.part == Part::Bar).unwrap();
            assert!(blocks.iter().filter(|block| matches!(block.part, Part::Line | Part::Prompt)).all(|line| inside(line, &pane)));
            // The pane does not run under the bar.
            assert!(pane.y >= bar.y + bar.h - 1e-4 || pane.x >= bar.x + bar.w - 1e-4, "{layout:?}");
            // A prompt comes before the first line of text on its row.
            let prompt = blocks.iter().find(|block| block.part == Part::Prompt).unwrap();
            let first = blocks.iter().find(|block| block.part == Part::Line).unwrap();
            assert!(prompt.x + prompt.w <= first.x && prompt.y == first.y);
        }
    }

    #[test]
    fn the_bar_of_a_place_stands_at_the_edge_the_place_names_and_holds_its_tabs() {
        let bar = |blocks: &[Block]| *blocks.iter().find(|block| block.part == Part::Bar).unwrap();
        let edge = 1e-4;
        for place in config::TabsPlace::ALL {
            let blocks = window_at(place);
            let (whole, bar) = (blocks[0], bar(&blocks));
            assert_eq!((whole.part, whole.w, whole.h), (Part::Window, 1.0, 1.0), "{place:?}");
            for block in &blocks {
                assert!(block.w > 0.0 && block.h > 0.0 && inside(block, &whole), "{place:?}: {block:?}");
            }
            match place {
                config::TabsPlace::Top => assert!(bar.y.abs() < edge && bar.w == 1.0, "{bar:?}"),
                config::TabsPlace::Bottom => assert!((bar.y + bar.h - 1.0).abs() < edge && bar.w == 1.0, "{bar:?}"),
                config::TabsPlace::Left => assert!(bar.x.abs() < edge && bar.h == 1.0, "{bar:?}"),
                config::TabsPlace::Right => assert!((bar.x + bar.w - 1.0).abs() < edge && bar.h == 1.0, "{bar:?}"),
            }
            // One tab in front and two behind it, all inside the bar; the pane is clear of the bar and holds its text.
            assert_eq!((count(&blocks, Part::TabFront), count(&blocks, Part::TabBack)), (1, 2), "{place:?}");
            assert!(blocks.iter().filter(|block| matches!(block.part, Part::TabFront | Part::TabBack)).all(|tab| inside(tab, &bar)), "{place:?}");
            let pane = *blocks.iter().find(|block| block.part == Part::Pane).unwrap();
            let clear = pane.y + pane.h <= bar.y + edge || pane.y >= bar.y + bar.h - edge || pane.x + pane.w <= bar.x + edge || pane.x >= bar.x + bar.w - edge;
            assert!(clear, "{place:?}: the pane runs under the bar");
            assert!(blocks.iter().filter(|block| matches!(block.part, Part::Line | Part::Prompt)).all(|line| inside(line, &pane)), "{place:?}");
        }
        // The two places that are a strip draw the strip's window, and the two that are a list draw the list's.
        assert_eq!(window_at(config::TabsPlace::Top), window(config::TabsLayout::Horizontal));
        assert_eq!(window_at(config::TabsPlace::Left), window(config::TabsLayout::Vertical));
    }

    #[test]
    fn a_dark_card_is_darker_than_a_light_one_and_both_are_cursios_own_looks() {
        let (dark, light) = (mode_theme(Appearance::Dark), mode_theme(Appearance::Light));
        assert_eq!((dark.scheme, light.scheme), (schemes::CURSIO_DARK, schemes::CURSIO_LIGHT));
        for part in [Part::Window, Part::Bar, Part::Pane] {
            assert!(fill(part, &dark).l < fill(part, &light).l, "{part:?}");
        }
        // What is written on a pane is read on it, in both.
        for theme in [&dark, &light] {
            assert!((fill(Part::Line, theme).l - fill(Part::Pane, theme).l).abs() > 0.2);
        }
    }

    #[test]
    fn the_size_of_a_picture_is_a_window_a_little_wider_than_it_is_tall() {
        let (width, height) = PICTURE;
        assert!(width > height && width / height < 2.0);
        // Two halves of it are as wide as it is.
        assert_eq!(width / 2.0 * 2.0, width);
    }
}

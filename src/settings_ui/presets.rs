//! The pictures on the cards of the Appearance page that are still pictures: a miniature window for each look of a strip of colour schemes (`theme_carousel.rs`), and the tiles of the artwork of
//! the app's icon. (The theme, the place of the tabs and the interface style are the words of a track under the one miniature of `miniature.rs`.)
//!
//! What a miniature window is made of is plain numbers (`Block`: a part, and where it is as a fraction of the window), so that a
//! test can read it; the divs are drawn from those numbers, in the colours of the theme that the window is shown in. The same
//! tones as the real window has (the Ground it stands on, the pane that is a card on it, the tab that is raised), solid, so that a
//! picture cannot say what the window does not look like.

use super::theme_carousel::Tries;
use super::*;
use crate::theme::{mix, to_hsla};
use gpui_kit::{Image, ImageFormat, ImageSource, ObjectFit, StyledImage as _, img, relative};
use std::sync::{Arc, Mutex, PoisonError};

/// How big a card's picture is, in design points: a window is a little wider than it is tall. It is low, so that the page has
/// its other settings in view under the two rows of pictures.
pub(crate) const PICTURE: (f32, f32) = (96.0, 52.0);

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
    let (width, height) = PICTURE;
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
        self.preset_stop(id, group, at, chosen, true, try_as, None, None, picture, cx)
    }

    /// `preset`, and whether the card is a stop of the Tab key, and which look the window is asked to wear while the pointer is on the card (`try_as`: a card of the theme says its own
    /// choice, a card of a strip of looks says the look it shows, whatever it writes when it is pressed; none for a card that is no look). A row of a few cards makes each a stop; a
    /// strip of a few dozen (the strips of looks, b3478) makes only one a stop, as a row of segments does, and the arrows go from that one to the others, which a press or an arrow key still reaches.
    /// `keys_try` is given by the cards of a strip of looks: an arrow key goes to the next card and shows its look on the window as the pointer does, and keeps nothing (a press, Enter or Space keeps it, Escape
    /// puts the window back); a row of cards that are no looks (`None`) chooses the card an arrow goes to, as a row of segments does.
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
        keys_try: Option<Tries>,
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
                        // The card that the key goes to has the keyboard, and is chosen, or, in a strip of looks, is only shown on the window and
                        // brought into view; a key that goes nowhere is still the row's, so that it does not go on to turn the page.
                        if to != at {
                            let (next, pick) = &row[to];
                            match &keys_try {
                                Some(tries) => {
                                    this.try_look(Some(tries.looks[to]), cx);
                                    this.carousel_of(tries.mode).reveal(to, tries.looks.len());
                                }
                                None => this.pick(pick.clone(), cx),
                            }
                            let handle = this.stop(next, cx);
                            window.focus(&handle, cx);
                        }
                        cx.stop_propagation();
                    }
                }))
                // Enter and Space are the key handler's above: the click that the toolkit makes of them when the key is let go would pick the card a second time.
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    if !event.is_keyboard() {
                        this.pick(pick.clone(), cx);
                    }
                }))
                .when_some(hover, |card, hover| card.on_hover(hover))
                .when(ring, move |card| card.child(super::keys::ring_over(&theme, Form::Control.corner()))),
            move || name.clone(),
        )
        .into_any_element()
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Appearance;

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
    fn a_dark_card_is_darker_than_a_light_one_and_both_are_cursios_own_looks() {
        let look = |appearance| Theme::from_scheme(schemes::default_for(appearance));
        let (dark, light) = (look(Appearance::Dark), look(Appearance::Light));
        assert_eq!((dark.scheme, light.scheme), (schemes::CURSIO_DARK, schemes::CURSIO_LIGHT));
        for part in [Part::Window, Part::Bar, Part::Pane] {
            assert!(fill(part, &dark).l < fill(part, &light).l, "{part:?}");
        }
        // What is written on a pane is read on it, in both.
        for theme in [&dark, &light] {
            assert!((fill(Part::Line, theme).l - fill(Part::Pane, theme).l).abs() > 0.2);
        }
    }
}

//! The strips of the looks on the Appearance page (b3478: Rex Beta's `ThemeCarouselSection`, a strip of cards over `SettingsCarousel`, with a row of `SettingsCarouselPocket` under it), one for each
//! mode, under `Light Mode` and `Dark Mode` (`theme_pair.rs` draws the block and says what each card writes). A strip has the looks of ITS mode only, in groups: the person's own (`Custom`), then
//! Cursio's own look of the mode (`Default`) and then the others that Cursio brings (`Built-in`). Each is a miniature of the window in the colours of that look with its name under it: the pointer on
//! a card shows the look on the window, and a press picks it (the same card, the same hover and the same keys as the cards of the theme above, `presets::preset`). A strip is a scroll of its own
//! (a wheel or a trackpad moves it as it moves any strip), and under it is a row of pockets, one for each page of it: a slot 24 points wide that holds a dot of 12, lit for the page
//! that is in view with a glow of 5.5 points, which fades in and out in 0.1 s; a press on a pocket takes the strip to that page in 0.2 s, ease in and out. A look that is picked
//! from anywhere (a card, the list of looks, a key) is brought into view, once, by the same glide.
//!
//! What a card is and where a page begins are plain numbers (`cards`, `Pager`, `Glide`), so that a test can read them; the divs and the frames that drive the glide are drawn from those.
//! Where motion is not wanted (`widgets::moves()`: reduced motion, a scripted run) the strip is where it goes at once.

use super::presets::{PICTURE, mock, window};
use super::theme_pair::{MODES, Wears, lit_in, looks, mode_word, pick_for, word_of, worn_in};
use super::*;
use crate::design::motion::{self, Curve, Move};
use crate::theme::{Appearance, Scheme, Theme, mix};
use std::cell::Cell;
use std::time::Instant;

/// The slot of a pocket, the dot in it and the glow of the lit one, in design points: Rex Beta's own numbers.
pub(super) const POCKET: f32 = 24.0;
pub(super) const DOT: f32 = 12.0;
pub(super) const GLOW: f32 = 5.5;

/// How a pocket lights and goes out: 0.1 s, linear. And how the strip goes from one page to another: 0.2 s, ease in and out.
pub(super) const LIGHT: Move = Move { time: motion::FAST, curve: Curve::LINEAR };
pub(super) const GLIDE: Move = Move { time: motion::SLOW, curve: Curve::EASE_IN_OUT };

/// How wide a card is (the picture of a miniature window and the card's own room round it) and how much room there is between two, in design points. A card is this wide whatever its name
/// is, so that a page of the strip is a whole number of them.
pub(super) const CARD: f32 = 124.0;
pub(super) const GAP: f32 = 4.0;

/// How many cards the strip shows at its widest, and so how wide it is: three whole cards with their gaps. A narrower row gives it less (`max_w_full`), and what a page holds follows what it is.
pub(super) const PER_PAGE: usize = 3;
pub(super) const VIEW: f32 = PER_PAGE as f32 * CARD + (PER_PAGE - 1) as f32 * GAP;

/// The most letters of a look's name that its card carries: what a card has room for under its picture. A longer name ends in an ellipsis, cut whole at a letter (`graphemes::head`).
const NAME_MOST: usize = 16;

/// The words that find the block besides its title: the words of the three places that said the same choice before (the row `Color scheme` with its dots and its popup, the strip, and the
/// popups `Light` and `Dark` that stood under Auto) and the words of the two modes.
pub(super) const WORDS: &str = "color colour colors colours scheme schemes theme themes look looks carousel cards gallery browse all every preview try swatch swatches strip pages dots palette \
    light mode dark mode active default built-in custom new light dark while the system is light dark day night auto follows mac windows your worn appearance pair \
    solarized gruvbox nord dracula tokyo catppuccin latte mocha one rose pine everforest kanagawa ayu monokai github slate dawn lotus";

/// Where a card stands in its strip: the person's own looks first, then Cursio's own look of the mode, then the others that Cursio brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Group {
    Custom,
    Default,
    BuiltIn,
}

impl Group {
    /// The small name over the first card of a group.
    pub(super) fn words(self) -> &'static str {
        match self {
            Group::Custom => tr!("Custom"),
            Group::Default => tr!("Default"),
            Group::BuiltIn => tr!("Built-in"),
        }
    }
}

/// One card of the strip: the words under it, what pressing it writes, the look that the window is asked to wear while it is pointed at, the look it shows, whether it is the look
/// that its mode wears, and the group it belongs to.
#[derive(Clone)]
pub(super) struct Card {
    pub label: &'static str,
    pub pick: Pick,
    pub try_as: ThemeChoice,
    pub scheme: &'static Scheme,
    pub chosen: bool,
    pub group: Group,
}

/// The words under a card: the look's name, cut where it is long and kept for good, so that a cut name is made once and not at every frame (the same name of the same look is the same text). A
/// name that fits is the look's own; a name that is nothing but spaces is said by the look's id.
pub(super) fn label(look: &'static Scheme) -> &'static str {
    let name = look.name.trim();
    let shown = crate::graphemes::head(name, NAME_MOST);
    if !name.is_empty() && shown.len() == name.len() {
        return look.name;
    }
    static CUT: std::sync::Mutex<Vec<(&'static str, &'static str, &'static str)>> = std::sync::Mutex::new(Vec::new());
    let mut kept = CUT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, _, cut)) = kept.iter().find(|(id, was, _)| *id == look.id && *was == look.name) {
        return cut;
    }
    let words = if name.is_empty() { crate::graphemes::head(look.id, NAME_MOST).to_string() } else { format!("{}\u{2026}", shown.trim_end()) };
    let cut: &'static str = Box::leak(words.into_boxed_str());
    kept.push((look.id, look.name, cut));
    cut
}

/// What the keys of a card know of its strip: which strip it is, and the look that each card shows, card by card, so that an arrow key can show the look it comes to.
#[derive(Clone)]
pub(super) struct Tries {
    pub(super) mode: Appearance,
    pub(super) looks: Rc<[ThemeChoice]>,
}

/// The cards of the strip of `mode`: the looks of that kind only, the person's own first (`Custom`), Cursio's own look of the mode (`Default`, always there, whatever the catalogue
/// holds) and the rest of the catalogue in the order of the picker (`Built-in`). The one that the mode wears is chosen (`lit_in`); a press writes what `pick_for` says.
pub(super) fn cards(mode: Appearance, wears: Wears) -> Vec<Card> {
    let own = schemes::default_for(mode);
    let lit = lit_in(mode, wears);
    let card = |scheme: &'static Scheme, group: Group| Card {
        label: label(scheme),
        pick: pick_for(mode, scheme, wears),
        try_as: word_of(scheme),
        scheme,
        chosen: lit == Some(scheme.id),
        group,
    };
    let of_mode = |scheme: &&'static Scheme| scheme.family == mode && scheme.id != own.id;
    let mut cards: Vec<Card> = looks().iter().filter(of_mode).filter(|scheme| schemes::is_custom(scheme.id)).map(|scheme| card(scheme, Group::Custom)).collect();
    cards.push(card(own, Group::Default));
    cards.extend(looks().iter().filter(of_mode).filter(|scheme| !schemes::is_custom(scheme.id)).map(|scheme| card(scheme, Group::BuiltIn)));
    cards
}

/// How the cards are cut into pages: a page is as many whole cards as the strip's window holds, the last page is held to the end of the strip so that its window is full, and a page
/// begins at a card. Every number is in design points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pager {
    pub cards: usize,
    /// How wide the window of the strip is.
    pub view: f32,
}

impl Pager {
    /// How far one card is from the next.
    pub(super) const PITCH: f32 = CARD + GAP;

    /// How many whole cards the window holds, at least one.
    pub(super) fn per_page(self) -> usize {
        ((((self.view + GAP) / Self::PITCH) + 0.001).floor() as usize).max(1)
    }

    /// How many pages there are, at least one.
    pub(super) fn pages(self) -> usize {
        self.cards.div_ceil(self.per_page()).max(1)
    }

    /// How far the strip can be moved: the whole length of the cards less the window.
    pub(super) fn most(self) -> f32 {
        (self.cards as f32 * Self::PITCH - GAP - self.view).max(0.0)
    }

    /// How far the strip is moved when `page` is in view: its first card at the window's edge, or the end of the strip where there are not enough cards after it to fill the window.
    pub(super) fn offset_of(self, page: usize) -> f32 {
        (page.min(self.pages() - 1) as f32 * self.per_page() as f32 * Self::PITCH).min(self.most())
    }

    /// The page that holds card number `card`.
    pub(super) fn page_of(self, card: usize) -> usize {
        (card / self.per_page()).min(self.pages() - 1)
    }

    /// The page that a strip moved by `offset` shows most of: the one whose own offset is the nearest.
    pub(super) fn page_at(self, offset: f32) -> usize {
        (0..self.pages()).min_by(|a, b| (self.offset_of(*a) - offset).abs().total_cmp(&(self.offset_of(*b) - offset).abs())).unwrap_or(0)
    }
}

/// How the strip last went from one place to another: where it was, where it goes and when it began, on `GLIDE`. A glide that is turned round half way is made anew from where the strip is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Glide {
    from: f32,
    to: f32,
    since: Instant,
}

impl Glide {
    pub(super) fn new(from: f32, to: f32, since: Instant) -> Glide {
        Glide { from, to, since }
    }

    /// How far the strip is moved at `now`: exactly `to` once the time is over.
    pub(super) fn at(self, now: Instant) -> f32 {
        let done = now.saturating_duration_since(self.since).as_secs_f32() / GLIDE.time.as_secs_f32();
        if done >= 1.0 { self.to } else { self.from + (self.to - self.from) * GLIDE.curve.at(done.max(0.0)) }
    }

    /// Whether its time is over.
    pub(super) fn over(self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= GLIDE.time
    }
}

/// What the page keeps of its carousel between frames: the strip's scroll, how wide the window of the strip was drawn, the glide that is under way, and the look that the strip was last taken to.
pub(super) struct Carousel {
    pub(super) scroll: ScrollHandle,
    view: Rc<Cell<f32>>,
    glide: Rc<Cell<Option<Glide>>>,
    shown: Cell<Option<Option<&'static str>>>,
}

impl Carousel {
    pub(super) fn new() -> Carousel {
        Carousel { scroll: ScrollHandle::new(), view: Rc::new(Cell::new(0.0)), glide: Rc::new(Cell::new(None)), shown: Cell::new(None) }
    }

    /// How the `cards` are cut into pages for the window as it was drawn last (before the first frame, as wide as it will be at the most).
    pub(super) fn pager(&self, cards: usize) -> Pager {
        let drawn = self.view.get();
        Pager { cards, view: if drawn > 0.0 { drawn } else { VIEW } }
    }

    /// How far the strip is moved now, in design points.
    pub(super) fn offset(&self) -> f32 {
        crate::scale::design(-f32::from(self.scroll.offset().x))
    }

    /// Takes the strip to `page`: by a glide where one is asked for and motion is wanted, and at once where it is not or where it is there already. The glide reads the clock that every
    /// motion of the window reads (`widgets::now`), so that a test steps it and a stepped run sees it.
    pub(super) fn go_to(&self, page: usize, pager: Pager, glide: bool) {
        let (from, to) = (self.offset(), pager.offset_of(page));
        if glide && widgets::moves() && (from - to).abs() > 0.5 {
            self.glide.set(Some(Glide::new(from, to, widgets::now())));
        } else {
            self.glide.set(None);
            self.scroll.set_offset(point(px(-to), px(0.0)));
        }
    }

    /// Brings card `at` of the `cards` into view when it is not in the window of the strip, by the page that holds it: a key that goes to a card that is out of sight does not leave the person behind it.
    pub(super) fn reveal(&self, at: usize, cards: usize) {
        let pager = self.pager(cards);
        let first = (self.offset() / Pager::PITCH).round().max(0.0) as usize;
        if at < first || at >= first + pager.per_page() {
            self.go_to(pager.page_of(at), pager, true);
        }
    }

    /// The one card of the strip that the Tab key stops on: the look in use where it stands in the window of the strip, otherwise the first card in the window. The others are reached by the
    /// arrows from that one, or by a press, as the cards of a row of segments are.
    pub(super) fn stop_card(&self, cards: &[Card], pager: Pager) -> usize {
        let first = ((self.offset() / Pager::PITCH).round().max(0.0) as usize).min(cards.len().saturating_sub(1));
        let window = first..(first + pager.per_page()).min(cards.len());
        cards.iter().position(|card| card.chosen).filter(|at| window.contains(at)).unwrap_or(first)
    }

    /// Brings the look that is in use into view, once: a look that is picked while the page is open (by a glide), or the one the page opens with (at once, as a page that is opened is
    /// already where it goes). Every frame after it leaves the strip to the hand. `chosen` is the id of the look that the strip's mode wears, if a card of the strip is it.
    fn follow(&self, chosen: Option<&'static str>, cards: &[Card], pager: Pager) {
        if self.shown.get() == Some(chosen) {
            return;
        }
        let opening = self.shown.replace(Some(chosen)).is_none();
        if let Some(at) = cards.iter().position(|card| card.chosen) {
            self.go_to(pager.page_of(at), pager, !opening);
        }
    }

    /// A painted element over the strip that takes no room: it learns how wide the window of the strip is (and asks for one more frame when that is not what the pockets were counted by),
    /// and carries the glide that is under way, a frame at a time, until it is over.
    fn driver(&self) -> AnyElement {
        let (scroll, view, glide) = (self.scroll.clone(), self.view.clone(), self.glide.clone());
        gpui_kit::canvas(
            move |bounds, window, _| {
                let width = crate::scale::design(f32::from(bounds.size.width));
                if (view.get() - width).abs() > 0.5 {
                    view.set(width);
                    window.request_animation_frame();
                }
                if let Some(under_way) = glide.get() {
                    let now = widgets::now();
                    scroll.set_offset(point(px(-under_way.at(now)), px(0.0)));
                    if under_way.over(now) {
                        glide.set(None);
                    }
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }
}

impl SettingsView {
    /// The state of the strip of `mode`: each has its own scroll, glide and look it was last taken to.
    pub(super) fn carousel_of(&self, mode: Appearance) -> &Carousel {
        if mode == Appearance::Light { &self.carousel_light } else { &self.carousel_dark }
    }

    /// The strip of `mode` and its pockets: the `shown` cards in a scroll, each group with its small name over its first card and a thin line before it, and under them a pocket for each
    /// page. The names and the lines take no room of their own, so that a page is still a whole number of cards (`Pager`).
    pub(super) fn theme_strip(&self, mode: Appearance, shown: &[Card], cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let carousel = self.carousel_of(mode);
        let side = mode_word(mode);
        let pager = carousel.pager(shown.len());
        carousel.follow(shown.iter().find(|card| card.chosen).map(|card| card.scheme.id), shown, pager);
        let blocks = window(config::TabsLayout::Horizontal);
        let group: Vec<(&'static str, Pick)> = shown.iter().map(|card| (card.label, card.pick.clone())).collect();
        let stop = carousel.stop_card(shown, pager);
        let keys_try = Tries { mode, looks: shown.iter().map(|card| card.try_as).collect() };
        let begins = |at: usize| at == 0 || shown[at - 1].group != shown[at].group;
        // A card stands in a place `CARD` wide with its picture and its room in the middle of it; the name of a group stands where the card begins.
        let inset = ((CARD - (PICTURE.0 + 2.0 * controls::SM)) / 2.0).max(0.0);
        let names = div().flex().flex_none().gap(px(GAP)).children(shown.iter().enumerate().map(|(at, card)| {
            div()
                .w(px(CARD))
                .flex_none()
                .pl(px(inset))
                .overflow_hidden()
                .text_size(px(rhythm::LABEL_SIZE))
                .line_height(px(rhythm::LABEL_LINE))
                .text_color(theme.text_dim)
                .when(begins(at), |slot| slot.child(card.group.words()))
        }));
        let lines = (1..shown.len()).filter(|at| begins(*at)).map(|at| {
            div().absolute().top_0().h_full().w(px(1.0)).left(px(at as f32 * Pager::PITCH - GAP / 2.0 - 0.5)).bg(theme.card_border)
        });
        let cards_row = div().relative().flex().flex_none().items_start().gap(px(GAP)).children(shown.iter().enumerate().map(|(at, card)| {
            let picture = mock(&blocks, &Theme::from_scheme(card.scheme));
            div()
                .w(px(CARD))
                .flex_none()
                .flex()
                .justify_center()
                .overflow_hidden()
                .child(self.preset_stop("look", &group, at, card.chosen, at == stop, Some(card.try_as), Some(keys_try.clone()), Some(CARD), picture, cx))
        }));
        // The strip is a row of its own, and the cards are one child of it that does not shrink to it: a scroll is as long as its children are, so a child as wide as the strip would leave nothing to scroll.
        let strip = div()
            .id(if mode == Appearance::Light { "theme-carousel-light" } else { "theme-carousel-dark" })
            .relative()
            .w_full()
            .flex()
            .overflow_x_scroll()
            .track_scroll(&carousel.scroll)
            .child(div().flex().flex_col().flex_none().gap(px(controls::XS)).child(names).child(cards_row.children(lines)))
            .child(carousel.driver());
        let at = pager.page_at(carousel.offset());
        // The pockets wrap where there are more of them than the strip is wide (a narrow row with many looks), and the whole is never wider than three cards or than the line it is on.
        let pockets = div().flex().flex_wrap().items_center().justify_center().max_w_full().children((0..pager.pages()).map(|page| self.pocket(mode, page, page == at, cx)));
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(controls::XS))
            .w(px(VIEW))
            .max_w_full()
            .min_w_0()
            // The name stands on a box around the strip and not in it: a mark that is a child of a scroll moves with what is scrolled, and what a script asks for is the window of the strip.
            .child(named(div().relative().w_full().child(strip), move || format!("theme-carousel-{side}")))
            .child(pockets)
    }

    /// One pocket: a slot that is a press away from its page, and in it a dot that is lit for the page in view, with a glow, and fades in or out as the page changes.
    fn pocket(&self, mode: Appearance, page: usize, lit: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let side = mode_word(mode);
        let light = mode == Appearance::Light;
        let (on, off) = (theme.text, design::fade(theme.text_faint, 0.8));
        let (from, to) = if lit { (off, on) } else { (on, off) };
        let dot = widgets::dot(to, DOT).when(lit, |dot| {
            dot.shadow(vec![gpui_kit::BoxShadow { color: Hsla { a: 0.5, ..on }, offset: point(px(0.0), px(0.0)), blur_radius: px(GLOW), spread_radius: px(0.0), inset: false }])
        });
        let dot = widgets::eased(
            widgets::moves(),
            dot,
            (if light { "theme-pocket-dot-light" } else { "theme-pocket-dot-dark" }, page * 2 + usize::from(lit)),
            LIGHT.time,
            move |dot: Div, done| dot.bg(mix(from, to, LIGHT.curve.at(done))),
        );
        named(
            div()
                .id((if light { "theme-pocket-light" } else { "theme-pocket-dark" }, page))
                .w(px(POCKET))
                .h(px(POCKET))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(dot)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.carousel_page(mode, page, cx))),
            move || format!("theme-pocket-{side}-{page}"),
        )
        .into_any_element()
    }

    /// The lines of the dump that tell a script where each strip stands: the page in view and how many there are, how many looks and how they are grouped, the look in use, and
    /// `active` for the mode that the window is in; and the words of each heading. Empty where the page is not open.
    pub(super) fn carousel_lines(&self, cx: &gpui_kit::App) -> String {
        if self.page != Page::Appearance {
            return String::new();
        }
        let (active, wears) = (self.active_mode(cx), self.wears_now());
        let mut out = String::new();
        for mode in MODES {
            let shown = cards(mode, wears);
            let pager = self.carousel_of(mode).pager(shown.len());
            let lit = shown.iter().find(|card| card.chosen).map_or("none", |card| card.scheme.id);
            let groups: Vec<String> = [Group::Custom, Group::Default, Group::BuiltIn]
                .iter()
                .map(|group| format!("{group:?} {}", shown.iter().filter(|card| card.group == *group).count()).to_lowercase())
                .collect();
            out.push_str(&format!(
                "  theme carousel {}: page {} of {}, {} looks ({}), in use {lit}{}\n",
                mode_word(mode),
                pager.page_at(self.carousel_of(mode).offset()) + 1,
                pager.pages(),
                shown.len(),
                groups.join(", "),
                if mode == active { ", active" } else { "" },
            ));
            out.push_str(&format!("  theme heading {}: {}\n", mode_word(mode), mode_words(mode, mode == active, wears)));
        }
        out
    }

    /// A press on a pocket: the strip of that mode goes to that page.
    pub(super) fn carousel_page(&mut self, mode: Appearance, page: usize, cx: &mut Context<Self>) {
        let pager = self.carousel_of(mode).pager(cards(mode, self.wears_now()).len());
        self.carousel_of(mode).go_to(page, pager, true);
        cx.notify();
    }
}

/// The words of a mode's heading: `Light Mode`, or `Dark Mode — Active` and, for the mode the window is in, the name of the look that it wears after a dot.
pub(super) fn mode_words(mode: Appearance, active: bool, wears: Wears) -> String {
    let mut words = if mode == Appearance::Light { tr!("Light Mode") } else { tr!("Dark Mode") }.to_string();
    if active {
        words = format!("{words} \u{2014} {} \u{b7} {}", tr!("Active"), label(worn_in(mode, wears)));
    }
    words
}

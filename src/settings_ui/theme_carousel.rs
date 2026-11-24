//! The carousel of the looks on the Appearance page (b3478: Rex Beta's `ThemeCarouselSection`, a strip of cards over `SettingsCarousel`, with a row of `SettingsCarouselPocket` under it).
//! One card for each look of the catalogue, in the order of the picker, each a miniature of the window in the colours of that look with its name under it: the pointer on a card shows the
//! look on the window, and a press picks it (the same card, the same hover and the same keys as the cards of the theme above, `presets::preset`). The strip is a scroll of its own
//! (a wheel or a trackpad moves it as it moves any strip), and under it is a row of pockets, one for each page of it: a slot 24 points wide that holds a dot of 12, lit for the page
//! that is in view with a glow of 5.5 points, which fades in and out in 0.1 s; a press on a pocket takes the strip to that page in 0.2 s, ease in and out. A look that is picked
//! from anywhere (a card, the list of looks, a key) is brought into view, once, by the same glide.
//!
//! What a card is and where a page begins are plain numbers (`cards`, `Pager`, `Glide`), so that a test can read them; the divs and the frames that drive the glide are drawn from those.
//! Where motion is not wanted (`widgets::moves()`: reduced motion, a scripted run) the strip is where it goes at once.

use super::presets::{mock, window};
use super::*;
use crate::design::motion::{self, Curve, Move};
use crate::theme::{Scheme, Theme, mix};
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

/// What the row says under its title, and what the search finds it by besides the title.
pub(super) const ABOUT: &str = tr_const!("Every color scheme at a glance: point at one to try it");
pub(super) const WORDS: &str = "color colour colors colours scheme schemes theme themes look looks carousel cards gallery browse all every preview try swatch strip pages dots";

/// One card of the strip: the words under it, what picking it says, the look it shows, and whether it is the look in use.
#[derive(Clone)]
pub(super) struct Card {
    pub label: &'static str,
    pub pick: ThemeChoice,
    pub scheme: &'static Scheme,
    pub chosen: bool,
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

/// The cards, one for each look of the catalogue in the order of the picker (`theme_pair::looks`); the one that is the theme in use is chosen. While Auto is the theme no card is: the window
/// follows the Mac, and the look of each of its two sides is a row of its own (`theme_pair.rs`).
pub(super) fn cards(chosen: ThemeChoice) -> Vec<Card> {
    super::theme_pair::looks()
        .iter()
        .map(|scheme| {
            // The word of a look is how the file says it; a look that the word list does not know (a test's own) is said by its id.
            let pick = match ThemeChoice::from_word(scheme.id) {
                ThemeChoice::Auto => ThemeChoice::Scheme(scheme.id),
                word => word,
            };
            Card { label: label(scheme), pick, scheme, chosen: pick == chosen }
        })
        .collect()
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
    shown: Cell<Option<ThemeChoice>>,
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

    /// The one card of the strip that the Tab key stops on: the look in use where it stands in the window of the strip, otherwise the first card in the window. The others are reached by the
    /// arrows from that one, or by a press, as the cards of a row of segments are.
    pub(super) fn stop_card(&self, cards: &[Card], pager: Pager) -> usize {
        let first = ((self.offset() / Pager::PITCH).round().max(0.0) as usize).min(cards.len().saturating_sub(1));
        let window = first..(first + pager.per_page()).min(cards.len());
        cards.iter().position(|card| card.chosen).filter(|at| window.contains(at)).unwrap_or(first)
    }

    /// Brings the look that is in use into view, once: a look that is picked while the page is open (by a glide), or the one the page opens with (at once, as a page that is opened is
    /// already where it goes). Every frame after it leaves the strip to the hand.
    fn follow(&self, chosen: ThemeChoice, cards: &[Card], pager: Pager) {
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
    /// The row: the strip of cards and the pockets under it. It stands in the card `Window style` beside the scheme editor, after every row that a script clicks without scrolling.
    pub(super) fn theme_carousel_item(&self, cx: &mut Context<Self>) -> Item {
        self.row_tall(tr!("Color schemes"), tr!(ABOUT), WORDS, self.theme_carousel(cx))
    }

    /// The strip and its pockets.
    fn theme_carousel(&self, cx: &mut Context<Self>) -> Div {
        let shown = cards(self.chosen);
        let pager = self.carousel.pager(shown.len());
        self.carousel.follow(self.chosen, &shown, pager);
        let blocks = window(config::TabsLayout::Horizontal);
        let group: Vec<(&'static str, Pick)> = shown.iter().map(|card| (card.label, Pick::Theme(card.pick))).collect();
        let stop = self.carousel.stop_card(&shown, pager);
        // The strip is a row of its own, and the cards are one child of it that does not shrink to it: a scroll is as long as its children are, so a child as wide as the strip would leave nothing to scroll.
        let strip = div()
            .id("theme-carousel")
            .relative()
            .w_full()
            .flex()
            .overflow_x_scroll()
            .track_scroll(&self.carousel.scroll)
            .child(div().flex().flex_none().items_start().gap(px(GAP)).children(shown.iter().enumerate().map(|(at, card)| {
                let picture = mock(&blocks, &Theme::from_scheme(card.scheme));
                div().w(px(CARD)).flex_none().flex().justify_center().overflow_hidden().child(self.preset_stop("look", &group, at, card.chosen, at == stop, picture, cx))
            })))
            .child(self.carousel.driver());
        let at = pager.page_at(self.carousel.offset());
        // The pockets wrap where there are more of them than the strip is wide (a narrow row with many looks), and the whole is never wider than three cards or than the line it is on.
        let pockets = div().flex().flex_wrap().items_center().justify_center().max_w_full().children((0..pager.pages()).map(|page| self.pocket(page, page == at, cx)));
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(controls::XS))
            .w(px(VIEW))
            .max_w_full()
            .min_w_0()
            // The name stands on a box around the strip and not in it: a mark that is a child of a scroll moves with what is scrolled, and what a script asks for is the window of the strip.
            .child(named(div().relative().w_full().child(strip), || "theme-carousel".to_string()))
            .child(pockets)
    }

    /// One pocket: a slot that is a press away from its page, and in it a dot that is lit for the page in view, with a glow, and fades in or out as the page changes.
    fn pocket(&self, page: usize, lit: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (on, off) = (theme.text, design::fade(theme.text_faint, 0.8));
        let (from, to) = if lit { (off, on) } else { (on, off) };
        let dot = widgets::dot(to, DOT).when(lit, |dot| {
            dot.shadow(vec![gpui_kit::BoxShadow { color: Hsla { a: 0.5, ..on }, offset: point(px(0.0), px(0.0)), blur_radius: px(GLOW), spread_radius: px(0.0), inset: false }])
        });
        let dot = widgets::eased(widgets::moves(), dot, ("theme-pocket-dot", page * 2 + usize::from(lit)), LIGHT.time, move |dot: Div, done| dot.bg(mix(from, to, LIGHT.curve.at(done))));
        named(
            div()
                .id(("theme-pocket", page))
                .w(px(POCKET))
                .h(px(POCKET))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(dot)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.carousel_page(page, cx))),
            move || format!("theme-pocket-{page}"),
        )
        .into_any_element()
    }

    /// The line of the dump that tells a script where the strip stands: the page in view and how many there are, how many looks, and the one in use. Empty where the page is not open.
    pub(super) fn carousel_line(&self) -> String {
        if self.page != Page::Appearance {
            return String::new();
        }
        let shown = cards(self.chosen);
        let pager = self.carousel.pager(shown.len());
        let lit = shown.iter().find(|card| card.chosen).map_or("none", |card| card.scheme.id);
        format!("  theme carousel: page {} of {}, {} looks, in use {lit}\n", pager.page_at(self.carousel.offset()) + 1, pager.pages(), shown.len())
    }

    /// A press on a pocket: the strip goes to that page.
    pub(super) fn carousel_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let pager = self.carousel.pager(cards(self.chosen).len());
        self.carousel.go_to(page, pager, true);
        cx.notify();
    }
}

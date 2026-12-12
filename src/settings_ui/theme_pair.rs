//! Settings, Appearance: what each mode of the window wears, as the block `Color schemes` says it (Rex Beta's two strips, `Light Mode` and `Dark Mode`). The file keeps
//! three things about the looks: `theme` (Auto, or one look that is worn for good) and `theme_light` and `theme_dark`, the look worn on each side while the theme is Auto
//! (no word at all for Cursio's own look of the side). The two strips read those three keys at once, so there is ONE place to choose a look and not a popup, a row of dots
//! and a strip that each said it again: a card in a strip is a look of that strip's mode, the one lit is what that mode wears, and a press on a card writes what a press on
//! it has always written (`pick_for`). The heading of the mode that the window is in carries `Active` and the name of the look it wears.
//!
//! The strips are drawn by `theme_carousel.rs`; this file is what they stand on: which look is lit, what a press writes, which mode is the window's, and the block. The card of each mode holds one
//! setting under its strip (b5001): whether the terminals' colours 16 to 255 are made from the looks of that mode (`extended_palette_dark`, `extended_palette_light`), the switch that sits under the
//! strip it is about as Rex Beta draws it. The page lists those two as `Item::Within`: they lay out nothing of their own, and a search that finds one takes the page to the block.

use super::*;
use crate::theme::{Appearance, Scheme};

#[cfg(test)]
thread_local! {
    static TEST_LOOKS: std::cell::Cell<Option<&'static [Scheme]>> = const { std::cell::Cell::new(None) };
}

/// What `looks` says for the test that is running, instead of the catalogue (none: the catalogue).
#[cfg(test)]
pub(super) fn set_test_looks(looks: Option<&'static [Scheme]>) {
    TEST_LOOKS.with(|slot| slot.set(looks));
}

/// The looks the strips offer, in the order of the picker: the catalogue's, which is the built-in ones and then the person's own imported ones.
/// A test says its own (`set_test_looks`): how many a person brought along and what they are called is whose Mac it is, and the strips must hold
/// for a name of three hundred letters and for thirty looks in a strip.
pub(super) fn looks() -> &'static [Scheme] {
    #[cfg(test)]
    {
        if let Some(looks) = TEST_LOOKS.with(|slot| slot.get()) {
            return looks;
        }
    }
    schemes::all()
}

/// The three keys that say what the window wears, read together: the theme, and the look of each side while the theme is Auto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Wears {
    pub theme: ThemeChoice,
    pub light: ThemeChoice,
    pub dark: ThemeChoice,
}

/// The word that the file says for a look; a look that the list of words does not know (a test's own) is said by its id.
pub(super) fn word_of(look: &Scheme) -> ThemeChoice {
    match ThemeChoice::from_word(look.id) {
        ThemeChoice::Auto => ThemeChoice::Scheme(look.id),
        word => word,
    }
}

/// The mode that a look worn for good puts the window in: the kind of the look. Auto puts it in none (it follows the Mac), and so does a look whose file is gone.
pub(super) fn mode_of(choice: ThemeChoice) -> Option<Appearance> {
    match choice {
        ThemeChoice::Auto => None,
        ThemeChoice::Dark => Some(Appearance::Dark),
        ThemeChoice::Light => Some(Appearance::Light),
        ThemeChoice::Scheme(id) => looks().iter().find(|look| look.id == id).map(|look| look.family),
    }
}

/// The id of the look that a word of the file stands for on the strip of `mode`: Cursio's own look of the mode for Auto, and for a look that is gone.
fn id_of(choice: ThemeChoice, mode: Appearance) -> &'static str {
    let own = schemes::default_for(mode);
    match choice {
        ThemeChoice::Auto => own.id,
        ThemeChoice::Dark => schemes::default_for(Appearance::Dark).id,
        ThemeChoice::Light => schemes::default_for(Appearance::Light).id,
        ThemeChoice::Scheme(id) if looks().iter().any(|look| look.id == id) => id,
        ThemeChoice::Scheme(_) => own.id,
    }
}

/// The look that is lit on the strip of `mode`: the one the window wears for good when that look is of this mode, and otherwise the one the file keeps for this side. A look
/// of the other mode kept for this side (a file that was written by hand) lights nothing here, and the heading names it.
pub(super) fn lit_in(mode: Appearance, wears: Wears) -> Option<&'static str> {
    let choice = if mode_of(wears.theme) == Some(mode) {
        wears.theme
    } else if mode == Appearance::Light {
        wears.light
    } else {
        wears.dark
    };
    let id = id_of(choice, mode);
    let own = schemes::default_for(mode);
    let found = if id == own.id { Some(own) } else { looks().iter().find(|look| look.id == id) };
    found.filter(|look| look.family == mode).map(|look| look.id)
}

/// The look that `mode` wears: the one lit on its strip, or, where the file keeps a look of the other mode for this side (written by hand), that look, which no card of the strip
/// is. A look that is gone is Cursio's own of the mode.
pub(super) fn worn_in(mode: Appearance, wears: Wears) -> &'static Scheme {
    let choice = if mode_of(wears.theme) == Some(mode) {
        wears.theme
    } else if mode == Appearance::Light {
        wears.light
    } else {
        wears.dark
    };
    let id = id_of(choice, mode);
    looks().iter().find(|look| look.id == id).unwrap_or_else(|| schemes::default_for(mode))
}

/// What a press on `look` writes when it is on the strip of `mode`. Where the window wears a look of that mode for good, the press changes that look, as a press on a card of
/// the strip always did. Everywhere else it sets what that side wears (`theme_light`, `theme_dark`; Cursio's own look of a side is no word at all) and does not touch the theme:
/// a press on the other mode's strip does not turn the window into that mode, and with Auto the Mac stays the one that says which side is worn.
pub(super) fn pick_for(mode: Appearance, look: &Scheme, wears: Wears) -> Pick {
    if mode_of(wears.theme) == Some(mode) {
        return Pick::Theme(word_of(look));
    }
    let side = if look.id == schemes::default_for(mode).id { ThemeChoice::Auto } else { word_of(look) };
    if mode == Appearance::Light { Pick::ThemeLight(side) } else { Pick::ThemeDark(side) }
}

/// The name of a mode in probe names and in the dump: `light` or `dark`.
pub(super) fn mode_word(mode: Appearance) -> &'static str {
    if mode == Appearance::Light { "light" } else { "dark" }
}

/// The two modes in the order of the block: Light over Dark, as Rex Beta has them.
pub(super) const MODES: [Appearance; 2] = [Appearance::Light, Appearance::Dark];

/// What `palette_of` says of one switch, in the order its words give.
type PaletteSwitch = (&'static str, fn(bool) -> Pick, &'static str, &'static str, &'static str);

/// The switch of the extended palette for the looks of `mode`: its name in the harness, what a press writes, the title of its row, what the row says under the title and the words a search goes by.
fn palette_of(mode: Appearance) -> PaletteSwitch {
    if mode == Appearance::Dark {
        let (about, words) = super::terminal_page::EXTENDED_PALETTE_DARK;
        ("extended-palette-dark", Pick::ExtendedPaletteDark as fn(bool) -> Pick, tr!("Extended palette in dark themes"), tr!(about), words)
    } else {
        let (about, words) = super::terminal_page::EXTENDED_PALETTE_LIGHT;
        ("extended-palette-light", Pick::ExtendedPaletteLight as fn(bool) -> Pick, tr!("Extended palette in light themes"), tr!(about), words)
    }
}

impl SettingsView {
    /// What the file says about the looks, with the theme that the window was last told it wears.
    pub(super) fn wears_now(&self) -> Wears {
        Wears { theme: self.chosen, light: self.config.theme_light, dark: self.config.theme_dark }
    }

    /// The mode the window is in: the kind of the look it wears for good, and with Auto the one the Mac is in (which does not move while a look is only pointed at).
    pub(super) fn active_mode(&self, cx: &gpui_kit::App) -> Appearance {
        mode_of(self.chosen).unwrap_or_else(|| crate::workspace::theme_pair::system_appearance(cx))
    }

    /// The pointer or the keys came to a look of the strips (`Some`), or left them all (`None`): the window is asked to wear it, or to go back to
    /// what it wore (`SettingsEvent::TryLook`). Nothing is written: a press on the look is a pick, which keeps it.
    pub(super) fn try_look(&mut self, choice: Option<ThemeChoice>, cx: &mut Context<Self>) {
        self.tried_look = choice;
        cx.emit(SettingsEvent::TryLook(choice));
    }

    /// The pointer left a card of the strips. A pointer that goes from one card to the next is told of the card it came to before it is told of the one it left
    /// (the cards are listened to last to first), so the card that is left puts the window back only when it is the one that is on: after it, the next card's
    /// look would be taken off again at once.
    pub(super) fn leave_look(&mut self, choice: ThemeChoice, cx: &mut Context<Self>) {
        if self.tried_look == Some(choice) {
            self.try_look(None, cx);
        }
    }

    /// The block: a heading and a strip of cards for each mode, Light first. A search finds it by the words of the old rows that said the same thing three times.
    pub(super) fn themes_block(&self, cx: &mut Context<Self>) -> Item {
        let (active, wears) = (self.active_mode(cx), self.wears_now());
        let sections = MODES.map(|mode| self.mode_section(mode, mode == active, wears, cx));
        let body = div().flex_none().flex().flex_col().children(sections);
        Item::Block { label: tr!("Color schemes"), #[cfg(test)] words: super::theme_carousel::WORDS, body: body.into_any_element() }
    }

    /// One mode: its heading with `+ New` at the right, and under it the card of its strip. The second mode has the room of a label over it.
    fn mode_section(&self, mode: Appearance, active: bool, wears: Wears, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let shown = super::theme_carousel::cards(mode, wears);
        let strip = self.theme_strip(mode, &shown, cx);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(rhythm::LABEL_TO_CARD))
            .when(mode == Appearance::Dark, |section| section.mt(px(rhythm::ROOM_OVER_LABEL)))
            .child(self.mode_heading(mode, active, wears, cx))
            .child(named(
                // The strip keeps the room it had (the card's own top is `XS`, the strip's is `SM`), and the one row of the mode stands under it, as the rows of a card do.
                controls::settings_card(&theme)
                    .child(div().w_full().flex().flex_col().items_center().px(px(controls::MD)).pt(px(controls::SM - controls::XS)).child(strip))
                    .child(self.palette_line(mode, cx)),
                move || format!("theme-modes-card-{}", mode_word(mode)),
            ))
    }

    /// The row of the extended palette for the looks of `mode`, drawn in the card of its strip: a title, the words under it and the switch, lit when a search went to it.
    fn palette_line(&self, mode: Appearance, cx: &mut Context<Self>) -> AnyElement {
        let (id, pick, title, about, words) = palette_of(mode);
        let control = self.switch(id, self.config.terminal.extended_palette_for(mode == Appearance::Dark), pick, cx);
        let Item::Row(row) = self.row(title, about, words, control) else { return div().into_any_element() };
        let lit = self.flash.as_ref().is_some_and(|flash| flash.page == self.page && flash.title == title);
        self.row_line(row, lit)
    }

    /// The two rows as the page lists them after the block, Light first as the strips are: nothing is laid out for them, a search finds them by their title and words (`Item::Within`).
    pub(super) fn palette_items(&self) -> Vec<Item> {
        MODES
            .into_iter()
            .map(|mode| {
                let (_, _, title, _about, _words) = palette_of(mode);
                Item::Within { title, #[cfg(test)] detail: _about.to_string(), #[cfg(test)] words: _words }
            })
            .collect()
    }

    /// The heading of a mode: `Light Mode`, or `Dark Mode — Active` and the name of the look worn, and at its right the link that starts a new look of this mode.
    fn mode_heading(&self, mode: Appearance, active: bool, wears: Wears, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let (probe, door) = if mode == Appearance::Light { ("settings-header-light-mode", "new-look-light") } else { ("settings-header-dark-mode", "new-look-dark") };
        let words = super::theme_carousel::mode_words(mode, active, wears);
        let new = named(
            widgets::button(door, tr!("+ New"), Kind::Quiet, theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::NewLook(mode)))),
            move || door.to_string(),
        );
        div().w_full().flex_none().flex().items_center().justify_between().gap(px(controls::MD)).px(px(controls::MD)).child(named(
            div().min_w_0().text_size(px(rhythm::LABEL_SIZE)).line_height(px(rhythm::LABEL_LINE)).text_color(theme.text_dim).child(SharedString::from(words)),
            move || probe.to_string(),
        )).child(new)
    }
}

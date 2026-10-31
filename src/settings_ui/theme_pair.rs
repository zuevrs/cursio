//! Settings, Appearance: while Auto is the theme, two rows under it say which look the window wears while the Mac is light and which
//! while it is dark (`theme_light`, `theme_dark`). Each row offers the looks of its own kind first (the light ones for Light, the dark
//! ones for Dark), Cursio's own at the head of them, and the looks of the other kind behind a quiet `All`. A row that has a look of the
//! other kind chosen shows them open, so that what is chosen is always in sight.

use super::*;
use crate::theme::{Appearance, Scheme};

/// What each row says under its title, and the words a search for it goes by: the page and its search read the same ones.
const LIGHT_ABOUT: &str = "Worn while your Mac is light";
const DARK_ABOUT: &str = "Worn while your Mac is dark";
const LIGHT_WORDS: &str = "theme light look scheme while the system is light day auto follows mac appearance pair solarized gruvbox catppuccin latte";
const DARK_WORDS: &str =
    "theme dark look scheme while the system is dark night auto follows mac appearance pair nord dracula tokyo catppuccin mocha one rose pine everforest kanagawa ayu";

/// What `All` of each row is known by: its group id in `SettingsView::expanded_advanced` and its probe name.
const LIGHT_ALL: &str = "theme-light-all";
const DARK_ALL: &str = "theme-dark-all";

/// One chip of a row: the words on it, what it picks, and whether it is the one that is chosen.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Choice {
    pub label: &'static str,
    /// What the probe name ends with: `own` for Cursio's own look of the row, the scheme's id for the others.
    pub id: &'static str,
    pub side: ThemeChoice,
    pub chosen: bool,
}

/// The chips of a row, in the order they are drawn.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Choices {
    pub chips: Vec<Choice>,
    /// The looks of the other kind are among the chips.
    pub open: bool,
    /// They are, because one of them is chosen: `All` cannot shut them.
    pub held: bool,
}

/// The chips of the row for `family` when the file says `side` for it: Cursio's own look of that kind first, then the others of that
/// kind (the built-in ones in the order of the picker, then the person's own imported ones), and, with `all` or when one of them is
/// chosen, the looks of the other kind. A look that is chosen and is gone (an imported one whose file was taken away) is worn as
/// Cursio's own, so the row shows that one chosen.
pub(super) fn choices(family: Appearance, side: ThemeChoice, all: bool) -> Choices {
    let own = schemes::default_for(family);
    let side = match side {
        ThemeChoice::Scheme(id) if schemes::find(id).is_none() => ThemeChoice::Auto,
        other => other,
    };
    let chip = |scheme: &Scheme| {
        let word = ThemeChoice::from_word(scheme.id);
        Choice { label: scheme.name, id: scheme.id, side: word, chosen: side == word }
    };
    let own_chosen = side == ThemeChoice::Auto || side == ThemeChoice::from_word(own.id);
    let mut chips = vec![Choice { label: own.name, id: "own", side: ThemeChoice::Auto, chosen: own_chosen }];
    chips.extend(schemes::all().iter().filter(|scheme| scheme.family == family && scheme.id != own.id).map(chip));
    let others: Vec<Choice> = schemes::all().iter().filter(|scheme| scheme.family != family).map(chip).collect();
    let held = others.iter().any(|choice| choice.chosen);
    let open = all || held;
    if open {
        chips.extend(others);
    }
    Choices { chips, open, held }
}

impl SettingsView {
    /// The rows `Light` and `Dark`, which stand under the row of the theme while Auto is what it is (a look that was picked is fixed
    /// whatever the Mac does, and they are not there for it).
    pub(super) fn theme_pair_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        if self.chosen != ThemeChoice::Auto {
            return Vec::new();
        }
        vec![self.theme_side_row(Appearance::Light, self.config.theme_light, cx), self.theme_side_row(Appearance::Dark, self.config.theme_dark, cx)]
    }

    /// The two rows as the search has them (`searchable_of`): there under the same condition as the rows, which is Auto.
    pub(super) fn theme_pair_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        if self.chosen != ThemeChoice::Auto {
            return Vec::new();
        }
        vec![("Light", LIGHT_ABOUT.to_string(), LIGHT_WORDS, None), ("Dark", DARK_ABOUT.to_string(), DARK_WORDS, None)]
    }

    /// One of the two rows: its title, what it says under it, the words the search finds it by and the name of its `All` come with the side.
    fn theme_side_row(&self, family: Appearance, side: ThemeChoice, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let light = family == Appearance::Light;
        let (title, detail, words, all_id) = if light { ("Light", LIGHT_ABOUT, LIGHT_WORDS, LIGHT_ALL) } else { ("Dark", DARK_ABOUT, DARK_WORDS, DARK_ALL) };
        let shown = choices(family, side, self.expanded_advanced.contains(all_id));
        let kind = if light { "light" } else { "dark" };
        let chips = shown.chips.into_iter().map(|choice| {
            let pick = if light { Pick::ThemeLight(choice.side) } else { Pick::ThemeDark(choice.side) };
            let name = format!("theme-{kind}-{}", probe::slug(choice.id, || "scheme".to_string()));
            named(
                widgets::chip(SharedString::from(name.clone()), choice.label, choice.chosen, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx))),
                move || name.clone(),
            )
        });
        // The word that opens the looks of the other kind: quiet, a word and no chip, so that at rest the row is the looks of its own kind.
        let all = (!shown.held).then(|| {
            named(
                div()
                    .id(SharedString::from(all_id))
                    .h(px(26.0))
                    .px(px(controls::SM))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .child(if shown.open { "Fewer" } else { "All" })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        flip_advanced(&mut this.expanded_advanced, all_id);
                        cx.notify();
                    })),
                move || all_id.to_string(),
            )
        });
        let picker = div().relative().flex().flex_wrap().justify_end().items_center().gap(px(6.0)).max_w(px(420.0)).children(chips).children(all);
        self.row(title, detail, words, picker)
    }
}

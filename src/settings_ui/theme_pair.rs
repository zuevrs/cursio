//! Settings, Appearance: while Auto is the theme, two rows under it say which look the window wears while the Mac is light and which
//! while it is dark (`theme_light`, `theme_dark`). Each row offers the looks of its own kind first (the light ones for Light, the dark
//! ones for Dark), Cursio's own at the head of them, and the looks of the other kind behind a quiet `All`. A row that has a look of the
//! other kind chosen shows them open, so that what is chosen is always in sight. A row is as tall as its chips are (`RowFit::Chips`): they
//! go onto a second and a third line where the room is less, and the words of the row keep their own column.

use super::*;
use crate::theme::{Appearance, Scheme};

/// What each row says under its title, and the words a search for it goes by: the page and its search read the same ones.
const LIGHT_ABOUT: &str = "Worn while your Mac is light";
const DARK_ABOUT: &str = "Worn while your Mac is dark";
const LIGHT_WORDS: &str = "theme light look scheme while the system is light day auto follows mac appearance pair solarized gruvbox catppuccin latte";
const DARK_WORDS: &str =
    "theme dark look scheme while the system is dark night auto follows mac appearance pair nord dracula tokyo catppuccin mocha one rose pine everforest kanagawa ayu monokai github material dawn day lotus";

/// What `All` of each row is known by: its group id in `SettingsView::expanded_advanced` and its probe name.
const LIGHT_ALL: &str = "theme-light-all";
const DARK_ALL: &str = "theme-dark-all";

/// The most letters of a look's name that its chip carries. The longest of the built-in names, Catppuccin Latte, has sixteen; a look of a
/// person's own has the name its other terminal gave it, which may be anything, so it is cut whole at a letter (`graphemes::head`) and ends
/// in an ellipsis, and no name makes a chip wider than a row can be.
const NAME_MOST: usize = 24;

/// What a chip says for a look: its name, cut where it is long; its id when the name is nothing but spaces.
fn label_of(name: &str, id: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return crate::graphemes::head(id, NAME_MOST).to_string();
    }
    let shown = crate::graphemes::head(name, NAME_MOST);
    if shown.len() < name.len() { format!("{}\u{2026}", shown.trim_end()) } else { name.to_string() }
}

#[cfg(test)]
thread_local! {
    static TEST_LOOKS: std::cell::Cell<Option<&'static [Scheme]>> = const { std::cell::Cell::new(None) };
}

/// What `looks` says for the test that is running, instead of the catalogue (none: the catalogue).
#[cfg(test)]
pub(super) fn set_test_looks(looks: Option<&'static [Scheme]>) {
    TEST_LOOKS.with(|slot| slot.set(looks));
}

/// The looks the rows offer, in the order of the picker: the catalogue's, which is the built-in ones and then the person's own imported ones.
/// A test says its own (`set_test_looks`): how many a person brought along and what they are called is whose Mac it is, and the rows must hold
/// for a name of three hundred letters and for thirty looks in a row.
fn looks() -> &'static [Scheme] {
    #[cfg(test)]
    {
        if let Some(looks) = TEST_LOOKS.with(|slot| slot.get()) {
            return looks;
        }
    }
    schemes::all()
}

/// One chip of a row: the words on it, what it picks, and whether it is the one that is chosen.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Choice {
    pub label: String,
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
    /// There are looks of the other kind to open: a row with none has no `All`, which would open nothing.
    pub more: bool,
}

/// The chips of the row for `family` when the file says `side` for it: Cursio's own look of that kind first, then the others of that
/// kind (the built-in ones in the order of the picker, then the person's own imported ones), and, with `all` or when one of them is
/// chosen, the looks of the other kind. A look that is chosen and is gone (an imported one whose file was taken away) is worn as
/// Cursio's own, so the row shows that one chosen.
pub(super) fn choices(family: Appearance, side: ThemeChoice, all: bool) -> Choices {
    let looks = looks();
    let own = schemes::default_for(family);
    let side = match side {
        ThemeChoice::Scheme(id) if looks.iter().all(|look| look.id != id) => ThemeChoice::Auto,
        other => other,
    };
    let chip = |scheme: &Scheme| {
        let word = ThemeChoice::from_word(scheme.id);
        Choice { label: label_of(scheme.name, scheme.id), id: scheme.id, side: word, chosen: side == word }
    };
    let own_chosen = side == ThemeChoice::Auto || side == ThemeChoice::from_word(own.id);
    let mut chips = vec![Choice { label: label_of(own.name, own.id), id: "own", side: ThemeChoice::Auto, chosen: own_chosen }];
    chips.extend(looks.iter().filter(|scheme| scheme.family == family && scheme.id != own.id).map(chip));
    let others: Vec<Choice> = looks.iter().filter(|scheme| scheme.family != family).map(chip).collect();
    let held = others.iter().any(|choice| choice.chosen);
    let more = !others.is_empty();
    let open = all || held;
    if open {
        chips.extend(others);
    }
    Choices { chips, open, held, more }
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
                    // A chip that alone is wider than a line (a window no wider than the least the app opens, at the largest interface) is
                    // cut to it by the button's own ellipsis, and does not stand out of its row.
                    .flex_shrink_1()
                    .min_w_0()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx))),
                move || name.clone(),
            )
        });
        // The word that opens the looks of the other kind: quiet, a word and no chip, so that at rest the row is the looks of its own kind.
        let all = (shown.more && !shown.held).then(|| {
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
        // The chips start at the left of their block and go on to the next line where the room ends; the block takes what the words leave
        // (`RowFit::Chips`, `row_line`) and is never wider than 420.
        let picker = div().relative().flex().flex_wrap().items_center().gap(px(6.0)).max_w(px(420.0)).min_w_0().children(chips).children(all);
        self.row_chips(title, detail, words, picker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_cut_whole_at_a_letter_and_ends_in_an_ellipsis_and_a_short_one_is_as_it_is() {
        assert_eq!(label_of("Catppuccin Latte", "catppuccin-latte"), "Catppuccin Latte");
        assert_eq!(label_of("  Nord  ", "nord"), "Nord", "the spaces round a name are not part of it");
        let long = "W".repeat(300);
        let cut = label_of(&long, "imported-long");
        assert_eq!(cut, format!("{}\u{2026}", "W".repeat(NAME_MOST)));
        // A name of exactly the most is not cut.
        let exact = "x".repeat(NAME_MOST);
        assert_eq!(label_of(&exact, "imported-x"), exact);
        assert_eq!(label_of(&format!("{exact}y"), "imported-x"), format!("{exact}\u{2026}"));
    }

    #[test]
    fn a_cut_never_goes_through_a_family_of_emoji_a_flag_a_letter_with_its_accents_or_a_name_that_runs_from_the_right() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let flag = "\u{1F1F8}\u{1F1EA}";
        let accents = "e\u{301}\u{302}\u{303}";
        // Latin letters, and letters of Hebrew that run from the right.
        for filler in ["a", "\u{5D0}\u{5D1}\u{5D2}"] {
            for unit in [family, flag, accents] {
                // The one cluster stands on every place round the cut, from well before it to just after it.
                for chars_before in NAME_MOST - 8..=NAME_MOST + 1 {
                    let prefix: String = filler.chars().cycle().take(chars_before).collect();
                    let suffix: String = filler.chars().cycle().take(10).collect();
                    let name = format!("{prefix}{unit}{suffix}");
                    let cut = label_of(&name, "imported-x");
                    let shown = cut.strip_suffix('\u{2026}').unwrap_or(&cut);
                    assert!(name.starts_with(shown), "{cut:?} is the head of {name:?}");
                    assert!(shown.chars().count() <= NAME_MOST, "{cut:?} is at most {NAME_MOST} letters");
                    assert!(crate::graphemes::is_edge(&name, shown.len()), "{cut:?} is cut inside a letter of {name:?}");
                }
            }
        }
    }

    #[test]
    fn a_name_that_is_nothing_but_spaces_is_the_id_and_an_empty_one_too() {
        assert_eq!(label_of("   ", "imported-ghostty-night"), "imported-ghostty-night");
        assert_eq!(label_of("", "imported-x"), "imported-x");
    }

    #[test]
    fn a_row_with_no_look_of_the_other_kind_has_no_all_to_open() {
        assert!(choices(Appearance::Light, ThemeChoice::Auto, false).more, "the built-in looks have both kinds");
        let light_only: &'static [Scheme] = Box::leak(schemes::all().iter().filter(|look| look.family == Appearance::Light).copied().collect::<Vec<_>>().into_boxed_slice());
        set_test_looks(Some(light_only));
        let only = choices(Appearance::Light, ThemeChoice::Auto, true);
        set_test_looks(None);
        assert!(!only.more, "no look of the other kind: nothing is behind All, so the row draws none");
    }
}

//! Settings, Appearance: while Auto is the theme, two rows under it say which look the window wears while the Mac is light and which while it
//! is dark (`theme_light`, `theme_dark`). Each row is ONE select (`controls::select`, named `scheme-light` and `scheme-dark`): its chip says
//! the look that is worn with the swatch of that look before it, and the list under it has Cursio's own look of the side first, then the
//! looks of its own kind (the built-in ones in the order of the picker, then the person's own imported ones), then the looks of the other
//! kind. Those were behind a quiet `All` while every look was a chip that wrapped onto a second and a third line; a list that scrolls has
//! no need to hide them, and what is chosen is always on the chip, so it is always in sight.

use super::*;
use crate::theme::{Appearance, Scheme};

/// The words a search for each row goes by: the page and its search read the same ones. What each says under its title is `page_words::worn_while`, which names the system
/// the window runs on.
const LIGHT_WORDS: &str = "theme light look scheme while the system is light day auto follows mac appearance pair solarized gruvbox catppuccin latte";
const DARK_WORDS: &str =
    "theme dark look scheme while the system is dark night auto follows mac appearance pair nord dracula tokyo catppuccin mocha one rose pine everforest kanagawa ayu monokai github slate dawn day lotus";

/// The most letters of a look's name that its row of the list carries. The longest of the built-in names, Catppuccin Latte, has sixteen; a look
/// of a person's own has the name its other terminal gave it, which may be anything, so it is cut whole at a letter (`graphemes::head`) and ends
/// in an ellipsis, and no name makes a chip wider than a row can be.
const NAME_MOST: usize = 24;

/// What a row of the list says for a look: its name, cut where it is long; its id when the name is nothing but spaces.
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
/// for a name of three hundred letters and for thirty looks in a list.
pub(super) fn looks() -> &'static [Scheme] {
    #[cfg(test)]
    {
        if let Some(looks) = TEST_LOOKS.with(|slot| slot.get()) {
            return looks;
        }
    }
    schemes::all()
}

/// One row of the list of a side: the words on it, what it picks, the look it shows as a swatch, and whether it is the one that is chosen.
#[derive(Clone)]
pub(super) struct Choice {
    pub label: String,
    pub side: ThemeChoice,
    pub scheme: &'static Scheme,
    pub chosen: bool,
}

impl Choice {
    /// What the tests call the row: `own` for Cursio's own look of the side (the one the word Auto stands for), the look's id for the others.
    #[cfg(test)]
    pub(super) fn id(&self) -> &'static str {
        if self.side == ThemeChoice::Auto {
            "own"
        } else {
            self.scheme.id
        }
    }
}

/// The list of the side `family` when the file says `side` for it: Cursio's own look of that kind first, then the others of that kind, then the
/// looks of the other kind. A look that is chosen and is gone (an imported one whose file was taken away) is worn as Cursio's own, so the row
/// shows that one chosen. Exactly one row is chosen.
pub(super) fn choices(family: Appearance, side: ThemeChoice) -> Vec<Choice> {
    let looks = looks();
    let own = schemes::default_for(family);
    let side = match side {
        ThemeChoice::Scheme(id) if looks.iter().all(|look| look.id != id) => ThemeChoice::Auto,
        other => other,
    };
    let one = |scheme: &'static Scheme| {
        // The word of a look is how the file says it; a look that the word list does not know (a test's own) is said by its id.
        let word = match ThemeChoice::from_word(scheme.id) {
            ThemeChoice::Auto => ThemeChoice::Scheme(scheme.id),
            word => word,
        };
        Choice { label: label_of(scheme.name, scheme.id), side: word, scheme, chosen: side == word }
    };
    let own_chosen = side == ThemeChoice::Auto || side == ThemeChoice::from_word(own.id);
    let mut list = vec![Choice { label: label_of(own.name, own.id), side: ThemeChoice::Auto, scheme: own, chosen: own_chosen }];
    list.extend(looks.iter().filter(|scheme| scheme.family == family && scheme.id != own.id).map(one));
    list.extend(looks.iter().filter(|scheme| scheme.family != family).map(one));
    list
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
        vec![("Light", page_words::worn_while(true).to_string(), LIGHT_WORDS, None), ("Dark", page_words::worn_while(false).to_string(), DARK_WORDS, None)]
    }

    /// One of the two rows: its title, what it says under it and the words the search finds it by come with the side, and its select is named
    /// for it, `scheme-light` or `scheme-dark` (a row of its list `scheme-light-nord`). The swatch of each look leads its row and the chip.
    fn theme_side_row(&self, family: Appearance, side: ThemeChoice, cx: &mut Context<Self>) -> Item {
        let light = family == Appearance::Light;
        let (title, detail, words, name) =
            if light { ("Light", page_words::worn_while(true), LIGHT_WORDS, "scheme-light") } else { ("Dark", page_words::worn_while(false), DARK_WORDS, "scheme-dark") };
        let shown = choices(family, side);
        let chosen = shown.iter().position(|choice| choice.chosen);
        let labels: Vec<SharedString> = shown.iter().map(|choice| SharedString::from(choice.label.clone())).collect();
        let picks: Vec<Pick> = shown.iter().map(|choice| if light { Pick::ThemeLight(choice.side) } else { Pick::ThemeDark(choice.side) }).collect();
        let looks: Vec<&'static Scheme> = shown.iter().map(|choice| choice.scheme).collect();
        // What the window wears while a row is only pointed at: the look of the row itself (the row of Cursio's own look of the side says Auto, which here is no
        // look to follow, so it is asked for by the look's own word).
        let tries: Vec<ThemeChoice> = shown
            .iter()
            .map(|choice| match ThemeChoice::from_word(choice.scheme.id) {
                ThemeChoice::Auto => ThemeChoice::Scheme(choice.scheme.id),
                word => word,
            })
            .collect();
        let (this, tried) = (cx.entity(), cx.entity());
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(pick) = picks.get(at) {
                let pick = pick.clone();
                this.update(cx, |this, cx| this.pick(pick, cx));
            }
        };
        let select = controls::select(name, labels, chosen, self.theme, on_pick)
            .within(self.scroll.bounds())
            .on_try(move |at, _, cx| {
                let look = at.and_then(|at| tries.get(at).copied());
                tried.update(cx, |this, cx| this.try_look(look, cx));
            })
            .stop(self.stop(name, cx))
            .leading(move |at| match looks.get(at) {
                Some(look) => crate::palette::Swatch::of(look).sized(controls::SELECT_LEAD).into_any_element(),
                None => div().size(px(controls::SELECT_LEAD)).into_any_element(),
            });
        self.row(title, detail, words, div().flex_none().child(select))
    }

    /// The pointer or the keys came to a look of the rows of the theme (`Some`), or left them all (`None`): the window is asked to wear it, or to go back to
    /// what it wore (`SettingsEvent::TryLook`). Nothing is written: a press on the look is a pick, which keeps it.
    pub(super) fn try_look(&mut self, choice: Option<ThemeChoice>, cx: &mut Context<Self>) {
        self.tried_look = choice;
        cx.emit(SettingsEvent::TryLook(choice));
    }

    /// The pointer left a card of the theme. A pointer that goes from one card to the next is told of the card it came to before it is told of the one it left
    /// (the cards are listened to last to first), so the card that is left puts the window back only when it is the one that is on: after it, the next card's
    /// look would be taken off again at once.
    pub(super) fn leave_look(&mut self, choice: ThemeChoice, cx: &mut Context<Self>) {
        if self.tried_look == Some(choice) {
            self.try_look(None, cx);
        }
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
    fn the_list_of_a_side_has_cursios_own_first_then_its_own_kind_then_the_other_kind_and_every_look_once() {
        let ids = |family: Appearance| choices(family, ThemeChoice::Auto).iter().map(|choice| choice.id()).collect::<Vec<_>>();
        let (light, dark) = (ids(Appearance::Light), ids(Appearance::Dark));
        assert_eq!((light[0], dark[0]), ("own", "own"), "Cursio's own look of the side is the head of its list");
        // The built-in looks of each kind come before any of the other kind, and every look of the catalogue is in each list once.
        let kinds: Vec<Appearance> = light[1..].iter().map(|id| schemes::find(id).expect("a look of the catalogue").family).collect();
        let first_other = kinds.iter().position(|kind| *kind != Appearance::Light).expect("the other kind is in the list");
        assert!(kinds[..first_other].iter().all(|kind| *kind == Appearance::Light) && kinds[first_other..].iter().all(|kind| *kind == Appearance::Dark), "{kinds:?}");
        assert_eq!(light.len(), schemes::all().len(), "every look of the catalogue, Cursio's own light one as `own`");
        assert_eq!(dark.len(), light.len());
        let mut once = dark.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), dark.len(), "no look twice: {dark:?}");
    }
}

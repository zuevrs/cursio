//! Settings, Appearance: the list `Your schemes` (b3509). The schemes that a person made or brought from another terminal (`theme::custom`, the folder `schemes/` beside the config) were only in
//! the pickers of the window; this list stands at the end of the Appearance page, a row for each with its swatch, its name and a `Use`, and over the rows a field that narrows them by what is
//! typed (the name, the id, or `dark` and `light`), as the list of themes in Rex Beta's settings has one. Cursio's own looks are not in it: they are not a person's. With none of one's own the card
//! says where they come from.

use super::*;
use crate::theme::{Appearance, Scheme};

/// What the block says under its title.
pub(super) const ABOUT: &str = tr_const!("Schemes you made or brought from another terminal");

/// What the search of the settings finds the block by, besides its title.
pub(super) const WORDS: &str = "your schemes own custom themes looks colours colors made imported brought folder filter find narrow list use wear dark light swatch";

/// What the field says while it is empty.
pub(super) const FILTER_HINT: &str = tr_const!("Filter your schemes");

const NONE_TITLE: &str = tr_const!("No scheme of your own yet");
const NONE_HINT: &str = tr_const!("Choose + New over a strip above, or import another terminal\u{2019}s colors below");
const NO_MATCH_TITLE: &str = tr_const!("No scheme matches");
const NO_MATCH_HINT: &str = tr_const!("Clear the filter to see all of yours");

/// The looks of the folder of looks, in the order of the list: the ones that a person made or brought, and none of Cursio's own.
pub(super) fn own_looks() -> Vec<&'static Scheme> {
    schemes::all().iter().filter(|scheme| schemes::is_custom(scheme.id)).collect()
}

/// The word of a family that the filter knows it by.
fn family_word(family: Appearance) -> &'static str {
    if family == Appearance::Dark { "dark" } else { "light" }
}

/// The looks of `list` that every word of `typed` is in, in any case: its name, its id or its family. Nothing typed is every look, in the order of the list.
pub(super) fn matching(list: &[&'static Scheme], typed: &str) -> Vec<&'static Scheme> {
    let words: Vec<String> = typed.split_whitespace().map(crate::fold::lower).collect();
    list.iter()
        .copied()
        .filter(|scheme| {
            let haystack = crate::fold::lower(&format!("{} {} {}", scheme.name, scheme.id, family_word(scheme.family)));
            words.iter().all(|word| haystack.contains(word.as_str()))
        })
        .collect()
}

/// What a row says for a look: its name, or its id when the name is nothing but spaces.
fn label_of(scheme: &Scheme) -> String {
    let name = scheme.name.trim();
    if name.is_empty() { scheme.id.to_string() } else { name.to_string() }
}

impl SettingsView {
    /// The block at the end of the Appearance page: after the rows of the look and before the import.
    pub(super) fn own_themes_item(&self, window: &Window, cx: &mut Context<Self>) -> Item {
        Item::Block { label: tr!("Your schemes"), #[cfg(test)] words: WORDS, body: self.own_themes_block(window, cx).into_any_element() }
    }

    /// Its title and sentence, the field that narrows (there while there is a look to narrow), and under it the card of rows, or the card that says there is none or that none is left.
    fn own_themes_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let own = own_looks();
        let typed = self.own_filter.read(cx).text().to_string();
        let shown = matching(&own, &typed);
        let card = if own.is_empty() {
            self.list_card(vec![div().child(controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!(NONE_TITLE), &theme).hint(tr!(NONE_HINT)).named("state-own-themes-empty"))])
        } else if shown.is_empty() {
            self.list_card(vec![div().child(controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!(NO_MATCH_TITLE), &theme).hint(tr!(NO_MATCH_HINT)).named("state-own-themes-no-match"))])
        } else {
            self.list_card(self.own_theme_rows(&shown, cx))
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(tr!("Your schemes"), tr!(ABOUT)))
            .when(!own.is_empty(), |block| block.child(self.own_themes_filter(window, cx)))
            .child(named(card, || "own-themes".to_string()))
    }

    /// The field: a well with the magnifier before it, and a button that empties it while it has words in it.
    fn own_themes_filter(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let focus = self.own_filter.read(cx).focus.clone();
        let state = if focus.is_focused(window) { controls::FieldState::Focused } else { controls::FieldState::Rest };
        let clear = (!self.own_filter.read(cx).text().is_empty()).then(|| {
            named(
                controls::small_button("own-themes-filter-clear", assets::CLOSE, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.own_themes_filter_clear(window, cx))),
                || "own-themes-filter-clear".to_string(),
            )
        });
        named(
            controls::field_well(&theme, state)
                .id("own-themes-filter")
                .w_full()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
                .child(div().flex_1().min_w_0().child(self.own_filter.clone()))
                .children(clear),
            || "own-themes-filter".to_string(),
        )
    }

    /// The field is emptied and has the keyboard again.
    fn own_themes_filter_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.own_filter.clone();
        field.update(cx, |field, cx| field.clear(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// A row for each look: its swatch, its name, its family, and at the end a `Use` that wears it (the look that is worn says so instead).
    fn own_theme_rows(&self, shown: &[&'static Scheme], cx: &mut Context<Self>) -> Vec<Div> {
        let theme = self.theme;
        shown
            .iter()
            .enumerate()
            .map(|(ix, scheme)| {
                let id = scheme.id;
                let slug = crate::probe::slug(id, || ix.to_string());
                let use_name = format!("own-theme-use-{slug}");
                let end = if self.chosen == ThemeChoice::Scheme(id) {
                    div().flex_none().text_size(px(12.5)).text_color(theme.text_dim).child(SharedString::from(tr!("In use"))).into_any_element()
                } else {
                    named(
                        widgets::button(("own-theme-use", ix), tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(Pick::Theme(ThemeChoice::Scheme(id)), cx))),
                        move || use_name,
                    )
                    .into_any_element()
                };
                let family = if scheme.family == Appearance::Dark { tr!("Dark") } else { tr!("Light") };
                self.list_row()
                    .child(crate::palette::Swatch::of(scheme).sized(controls::SELECT_LEAD))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(label_of(scheme))))
                    .child(div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(family)))
                    .child(end)
            })
            .collect()
    }

    /// What the list says, for tests and scripts: how many looks of a person's own there are, and how many of them the field leaves.
    pub(super) fn describe_own_themes(&self, cx: &gpui_kit::App) -> String {
        let own = own_looks();
        let typed = self.own_filter.read(cx).text().to_string();
        let (listed, shown) = (own.len(), matching(&own, &typed).len());
        // A whole line of the dump for each case, ending with its newline: no half of it stands alone as a text that a person would read.
        if typed.is_empty() {
            format!("  own schemes: {listed} listed, {shown} shown\n")
        } else {
            format!("  own schemes: {listed} listed, {shown} shown, filter {typed:?}\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn everything() -> Vec<&'static Scheme> {
        schemes::all().iter().collect()
    }

    fn ids(list: &[&'static Scheme]) -> Vec<&'static str> {
        list.iter().map(|scheme| scheme.id).collect()
    }

    #[test]
    fn nothing_typed_is_every_look_in_the_order_it_has() {
        let all = everything();
        assert_eq!(ids(&matching(&all, "")), ids(&all));
        assert_eq!(ids(&matching(&all, "   \t ")), ids(&all), "spaces are nothing typed");
    }

    #[test]
    fn a_look_is_found_by_its_name_in_any_case_and_by_a_part_of_it() {
        let all = everything();
        let one = all.iter().find(|scheme| scheme.name.contains(' ')).expect("a look with two words in its name");
        let upper = one.name.to_uppercase();
        let lower = one.name.to_lowercase();
        for typed in [one.name.to_string(), upper, lower, one.name.chars().take(3).collect::<String>()] {
            let found = matching(&all, &typed);
            assert!(found.iter().any(|scheme| scheme.id == one.id), "{typed:?} finds {}", one.name);
        }
    }

    #[test]
    fn every_word_has_to_be_in_the_look_and_a_word_that_is_nowhere_finds_none() {
        let all = everything();
        let one = all.iter().find(|scheme| scheme.name.contains(' ')).expect("a look with two words in its name");
        let (first, last) = (one.name.split(' ').next().unwrap(), one.name.rsplit(' ').next().unwrap());
        let both = matching(&all, &format!("{last} {first}"));
        assert!(both.iter().any(|scheme| scheme.id == one.id), "the words in any order");
        assert!(both.len() <= matching(&all, first).len(), "a second word narrows");
        assert!(matching(&all, "qqqqzzzz").is_empty());
        assert!(matching(&all, &format!("{first} qqqqzzzz")).is_empty(), "one word that is nowhere is enough to leave none");
    }

    #[test]
    fn a_result_holds_every_word_and_nothing_that_holds_them_is_left_out() {
        let all = everything();
        for typed in ["dark", "light", "night", "solar dark", "e"] {
            let found = matching(&all, typed);
            let holds = |scheme: &Scheme| {
                let hay = crate::fold::lower(&format!("{} {} {}", scheme.name, scheme.id, family_word(scheme.family)));
                typed.split_whitespace().all(|word| hay.contains(&crate::fold::lower(word)))
            };
            assert!(found.iter().all(|scheme| holds(scheme)), "{typed:?}: only looks that hold the words");
            assert_eq!(found.len(), all.iter().filter(|scheme| holds(scheme)).count(), "{typed:?}: every look that holds them");
            // The order of the list is kept.
            let at: Vec<usize> = found.iter().map(|scheme| all.iter().position(|one| one.id == scheme.id).unwrap()).collect();
            assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{typed:?}: {at:?}");
        }
    }

    #[test]
    fn the_family_is_a_word_the_filter_knows() {
        let all = everything();
        let dark = matching(&all, "dark");
        assert!(dark.iter().any(|scheme| scheme.family == Appearance::Dark));
        assert!(all.iter().filter(|scheme| scheme.family == Appearance::Dark).all(|scheme| dark.iter().any(|one| one.id == scheme.id)), "every dark look is found by `dark`");
    }

    #[test]
    fn a_name_that_is_nothing_but_spaces_is_said_by_the_id() {
        let named = everything().into_iter().find(|scheme| !scheme.name.trim().is_empty()).unwrap();
        assert_eq!(label_of(named), named.name.trim());
        let blank = Scheme { name: "   ", ..*named };
        assert_eq!(label_of(&blank), blank.id);
    }
}

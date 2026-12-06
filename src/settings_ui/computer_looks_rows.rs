//! What a computer's line in Settings, Computers lets a person choose about it (his Rex Beta survey, A1065): the picture that it has in the lists (b3510), whether the list of the tabs shows it (b3512), and the field over the list that narrows it (b3511).
//! The choices are kept in the config as lists of text (`computer_looks.rs`); the line, the open part under it and the field are drawn here, and the list of the tabs reads the same lists (`workspace/sidebar_computers.rs`).

use super::*;
use crate::computer_looks;

/// The list has a field to narrow it from this many computers (this Mac and the ones that were added): over fewer, a field is more to look at than the list is.
pub(super) const FILTER_FROM: usize = 5;

/// Whether what was typed in the filter names a computer: a part of its name or of where ssh goes to it, whatever the case and whichever way a letter is written (a letter and its mark apart
/// are the letter in one character, as the find bars read them). Nothing typed names every computer.
pub(super) fn matches_filter(typed: &str, name: &str, host: &str) -> bool {
    let typed = crate::fold::lower(typed.trim());
    typed.is_empty() || crate::find_kit::contains_folded(name, &typed) || crate::find_kit::contains_folded(host, &typed)
}

impl SettingsView {
    /// Whether the list has so many computers that it has the field (this Mac counts as one).
    pub(super) fn computers_have_a_filter(&self) -> bool {
        self.config.machines.len() + 1 >= FILTER_FROM
    }

    /// What the field says now: what was typed while the list has the field, and nothing when it has none (what was typed before stays in the field and means nothing).
    pub(super) fn computers_filter_text(&self, cx: &gpui_kit::App) -> String {
        if self.computers_have_a_filter() {
            self.computers.filter.read(cx).text().trim().to_string()
        } else {
            String::new()
        }
    }

    /// The field over the list that narrows it to the computers whose name or address has what was typed.
    pub(super) fn computers_filter(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        div().flex().items_center().child(self.text_box("machine-filter", &self.computers.filter, false, window, cx).flex_1())
    }

    /// The line under the list that says nothing is left of it: what was typed names no computer.
    pub(super) fn no_computer_matches(&self) -> Div {
        self.list_row().child(named(
            div().flex_1().min_w_0().text_size(px(12.5)).text_color(self.theme.text_dim).child(SharedString::from(tr!("No computer matches"))),
            || "machine-filter-none".to_string(),
        ))
    }

    /// Escape in the field first empties it and then leaves it (a second Escape is the page's own); what else is typed is the field's.
    pub(super) fn computers_filter_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if event.keystroke.key.as_str() != "escape" || !self.computers_have_a_filter() || !self.computers.filter.read(cx).focus.is_focused(window) {
            return false;
        }
        if self.computers.filter.read(cx).text().is_empty() {
            window.focus(&self.focus, cx);
        } else {
            self.computers.filter.update(cx, |field, cx| field.clear(window, cx));
        }
        cx.notify();
        true
    }

    /// What a window test types into the field, as a person does: one text, replacing what was there.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn type_computers_filter(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.computers.filter.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }

    /// Under the line of an added computer that is open: the picture it has in the lists (seven to choose from, the first is what it has when none was chosen), and whether the list of the tabs shows it.
    pub(super) fn computer_looks_rows(&self, ix: usize, name: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let chosen = computer_looks::icon_of(&self.config.computer_icons, name);
        let pictures: Vec<AnyElement> = computer_looks::ICONS
            .iter()
            .copied()
            .enumerate()
            .map(|(at, word)| {
                let (list, who) = (self.config.computer_icons.clone(), name.to_string());
                let on = chosen.map_or(at == 0, |one| one == word);
                // An icon has no words on it; a screen reader is told its name, which the tip has, and whether it is the one that is chosen.
                let icon = controls::icon_button(("machine-icon", ix * computer_looks::ICONS.len() + at), computer_looks::asset_for(Some(word), true), theme)
                    .selected(on)
                    .tooltip(widgets::tip(computer_looks::label(word), None, None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.pick(Pick::ComputerIcons(computer_looks::with_icon(&list, &who, (at != 0).then_some(word))), cx)
                    }));
                named(controls::announce_choice(icon, computer_looks::label(word), on), move || format!("machine-icon-{ix}-{word}")).into_any_element()
            })
            .collect();
        let line_of = |text: SharedString, color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(text);
        let column = div().flex_none().flex().flex_col().gap(px(controls::SM)).child(
            div()
                .flex()
                .items_center()
                .gap(px(controls::XS))
                .child(div().flex_none().mr(px(controls::XS)).child(line_of(SharedString::from(tr!("Picture")), theme.text_dim)))
                .children(pictures),
        );
        let hidden = computer_looks::is_hidden(&self.config.computers_hidden, name);
        let (list, who) = (self.config.computers_hidden.clone(), name.to_string());
        let shown = self.switch_for(
            ("machine-shown", ix),
            format!("machine-shown-{ix}"),
            !hidden,
            move |on| Pick::ComputersHidden(computer_looks::with_hidden(&list, &who, !on)),
            cx,
        );
        column
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .child(shown)
                    .child(named(line_of(SharedString::from(tr!("Show in the tab list")), theme.text), move || format!("machine-shown-label-{ix}"))),
            )
            .when(hidden, |column| {
                column.child(named(
                    line_of(SharedString::from(tr!("It stays listed while one of its tabs is open")), theme.text_dim),
                    move || format!("machine-shown-note-{ix}"),
                ))
            })
    }
}

#[cfg(test)]
mod text_folding_tests;

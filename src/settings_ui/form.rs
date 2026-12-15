//! The kit of forms of the settings: one way to ask a person for a line of text, and the rows that go with it. A typed line is a ROW (`field_row`: its name, ONE hint, and
//! the well the width of the row under them), and its `Use` and `Reset` are words INSIDE the well at its end (`form_act`), never a second row of buttons and never chips
//! beside it. How a thing stands is one line with a dot at the foot of the rows it is about (`status_foot`); the one thing a person can do with a row is one button at its
//! end (`action_row`). A card never holds a card: what a fold or a form opens is more rows of the same card. The numbers are those of `calm.rs` and `controls.rs`; this adds
//! the two below.

use super::*;
use crate::whole_letters::WholeLetters as _;
use gpui_kit::FontWeight;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Textarea, TextareaState};
use std::sync::Arc;

/// How far the last action of a field stands from the field's end: the pocket has one point of edge and the face of an action is 20 high in a field of 28, so it has three round
/// it, as the add-on of the field group of Cursor has.
pub(super) const ACT_EDGE: f32 = 3.0;
/// How high what is drawn of an action in a field is. It is found in a box of `controls::HIT` (`hit_tall`), which takes no more room than the face.
pub(super) const ACT_FACE: f32 = 20.0;

/// What an action of a field is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// Keeps what is typed. It is in the accent while that is not what is kept.
    Use,
    /// Puts the setting back to what it is when nothing is set.
    Reset,
}

/// A row that is a field of a form whose name a search lists (`calm::part_head`): the names of the fields (`Name`, `Text`, `Command line`) are no answers of their own, so the row
/// is drawn and found with the form, and not listed again.
#[cfg(test)]
pub(super) fn of_form(item: Item) -> Item {
    match item {
        Item::Row(row) => Item::Row(Row { searched: false, ..row }),
        other => other,
    }
}

/// Only a test lists the rows of a page (the search reads a table), so a field is the row that was made.
#[cfg(not(test))]
pub(super) fn of_form(item: Item) -> Item {
    item
}

impl SettingsView {
    /// One action of a field, standing inside it at its end: a word with nothing round it until the pointer is on it. `Use` is in the accent while `live` (what is typed is not
    /// what is kept) and faint while it is not; `Reset` is in the quiet ink. An action that is faint is still pressed: Return in the field does the same.
    pub(super) fn form_act(
        &self,
        id: impl Into<SharedString>,
        label: &'static str,
        act: Act,
        live: bool,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let id: SharedString = id.into();
        let ink = match (act, live) {
            // accent: press — the word `Use` of a field is in the accent while what is typed is not yet kept: it is what a person presses next
            (Act::Use, true) => theme.accent,
            (Act::Use, false) => theme.text_faint,
            // A Reset that asked `Sure? Reset it` is in the red of a question.
            (Act::Reset, true) => theme.danger,
            (Act::Reset, false) => theme.text_dim,
        };
        let face = Button::new(id.clone())
            .label(label)
            .with_size(Size::XSmall)
            .h(px(ACT_FACE))
            .px(px(controls::SM))
            .secondary()
            .bg(gpui_kit::transparent_black())
            .text_color(ink)
            .font_weight(FontWeight::MEDIUM)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| press(this, window, cx)));
        let found_in = ElementId::NamedChild(Arc::new(ElementId::from(id.clone())), "box".into());
        named(controls::hit_tall(found_in, ACT_FACE).child(face), move || id.to_string()).into_any_element()
    }

    /// Whether what is typed in a field is other than what is kept, ignoring the room round it: what `Use` has to do.
    pub(super) fn typed_differs(&self, field: &Entity<Field>, kept: &str, cx: &gpui_kit::App) -> bool {
        field.read(cx).text().trim() != kept.trim()
    }

    /// The field of a form: the well that every line to type is (`controls::field_well`), the text in it, and the actions of the line INSIDE it at its end. The edge is the lit one
    /// while the field has the keyboard and the red one (with the flash) while what it holds is refused. A click anywhere in it puts the keyboard in the field, but a press on an
    /// action is the action's own.
    pub(super) fn form_well(
        &self,
        id: &'static str,
        field: &Entity<Field>,
        refused: bool,
        acts: Vec<AnyElement>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme;
        let focus = field.read(cx).focus.clone();
        let state = if refused {
            controls::FieldState::Refused
        } else if focus.is_focused(window) {
            controls::FieldState::Focused
        } else {
            controls::FieldState::Rest
        };
        let has_acts = !acts.is_empty();
        named(
            controls::field_well(&theme, state)
                .id(id)
                .relative()
                .min_w_0()
                .cursor_text()
                .when(has_acts, |well| well.pr(px(ACT_EDGE)))
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(div().flex_1().min_w_0().child(field.clone()))
                .when(has_acts, |well| well.child(div().flex_none().flex().items_center().gap(px(2.0)).children(acts)))
                .children(self.bring_mark(id))
                // The red that a refusal makes for a moment, over the well (`controls::refusal_flash`).
                .children(refused.then(|| controls::refusal_flash(id, &theme)).flatten()),
            || id.to_string(),
        )
    }

    /// The well of a text of several lines: the same well as `form_well`, as high as the text is (`auto_grow` of the area), with the actions of the text inside it at the top right. A click
    /// anywhere in it puts the keyboard in the text.
    pub(super) fn form_area(&self, id: &'static str, text: &Entity<TextareaState>, acts: Vec<AnyElement>, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let focus = Focusable::focus_handle(text, cx);
        let state = if focus.is_focused(window) { controls::FieldState::Focused } else { controls::FieldState::Rest };
        named(
            controls::field_well(&theme, state)
                .id(id)
                .h_auto()
                .items_start()
                .py(px(controls::SM))
                .pr(px(ACT_EDGE))
                .relative()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .relative()
                        .whole_letters_of(text)
                        .child(Textarea::new(text).xsmall().appearance(false).bordered(false).text_size(px(12.5)).line_height(px(18.0)))
                        .child(area_wheel::ear(text.clone(), self.scroll.clone())),
                )
                .child(div().flex_none().flex().items_center().gap(px(2.0)).children(acts)),
            move || id.to_string(),
        )
    }

    /// A row that holds a line to type: its name and ONE hint under it, and under them the well at the width of the row, at every width of the window (a hint is read whole, as
    /// the rows of a narrow window read it). What is wrong with what is typed is the hint, in the ink of a fault and in the hint's place, so that nothing moves when a line is
    /// refused or let in; a fault is read whole (two lines at most) and not cut at the limit of the hints that only help. The name is given as `calm_drawn` takes it, said in the
    /// person's language already.
    pub(super) fn field_row(&self, name: &'static str, hint: Option<(String, Hsla)>, words: &'static str, well: Stateful<Div>) -> Item {
        let danger = self.theme.danger;
        let told = hint
            .filter(|(text, _)| !text.is_empty())
            .map(|(text, ink)| (SharedString::from(if ink == danger { text } else { calm::cut_hint(&text) }), ink));
        let control = div().w_full().flex().child(well.flex_1());
        match self.row_told(name, told, words, control) {
            Item::Row(made) => Item::Row(Row { calm: true, tipped: false, fit: RowFit::Field, words_least: Some(calm::FIELD_WORDS_ROOM), ..made }),
            other => other,
        }
    }

    /// A row whose one control is wide (the chips of a form, a line of choices): the same row as `field_row`, with the control under the words at the width of the row.
    pub(super) fn under_row(&self, name: &'static str, hint: Option<(String, Hsla)>, words: &'static str, control: impl IntoElement + 'static) -> Item {
        match self.calm_drawn(name, hint, words, div().w_full().flex().child(control)) {
            Item::Row(made) => Item::Row(Row { fit: RowFit::Field, words_least: Some(calm::FIELD_WORDS_ROOM), ..made }),
            other => other,
        }
    }

    /// A row of the kit as a line of a fold that is put together by hand, one `AnyElement` under the other (the fold of an agent's page): the same row, in a box that a script knows by `name`.
    pub(super) fn field_line(&self, name: impl Into<String>, item: Item) -> AnyElement {
        match item {
            Item::Row(row) => {
                let name = name.into();
                named(div().w_full().flex_none().child(self.row_line(row, false)), move || name).into_any_element()
            }
            _ => div().into_any_element(),
        }
    }

    /// A row whose one control is a button: what it is, the hint under it where the name cannot say it, and the thing that can be done with it at its end.
    pub(super) fn action_row(&self, name: &'static str, hint: Option<(String, Hsla)>, words: &'static str, button: impl IntoElement + 'static) -> Item {
        self.calm_drawn(name, hint, words, button)
    }

    /// One line of how a thing stands: a dot in the ink of the state where there is one, ONE sentence in the size of a hint (it takes a second line where the room ends), and at
    /// its end the one thing that can be done about it. `probe` is the name of the box of the sentence.
    pub(super) fn status_line(&self, dot: Option<Hsla>, sentence: SharedString, probe: &'static str, action: Option<AnyElement>) -> Div {
        let theme = self.theme;
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .children(dot.map(|ink| widgets::dot(ink, 8.0)))
            .child(named(
                div().flex_1().min_w_0().text_size(px(calm::HINT_SIZE)).line_height(px(calm::HINT_LINE)).text_color(theme.text_dim).child(sentence),
                move || probe.to_string(),
            ))
            .children(action)
    }

    /// The lines that tell how a thing stands, at the foot of the rows they are about and inside their card, with the room of a form over and under them. It has no label, so a
    /// search does not list it.
    pub(super) fn status_foot(&self, lines: Vec<Div>) -> Item {
        let body = div().w_full().px(px(controls::MD)).flex().flex_col().gap(px(controls::XS)).children(lines);
        Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() }
    }

    /// The line under a form of several fields that are not rows: what is wrong with what was typed at its start, in the ink of a fault, and the actions of the form at its end. It is as
    /// high as an action is found, so nothing moves when a fault comes.
    pub(super) fn foot_line(&self, note: Option<SharedString>, acts: Vec<AnyElement>) -> Div {
        let theme = self.theme;
        div()
            .w_full()
            .flex_none()
            .min_h(px(controls::HIT))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(calm::HINT_SIZE))
                    .line_height(px(calm::HINT_LINE))
                    .text_color(theme.danger)
                    .when_some(note, |line, note| line.child(note)),
            )
            .child(div().flex_none().flex().items_center().gap(px(2.0)).children(acts))
    }

    /// The actions of a form of several fields, at the foot of its rows and at their end (`Reset`, then `Use`): the same words that stand inside the field of a form of one, beside the edge
    /// that the fields end at.
    pub(super) fn form_foot(&self, acts: Vec<AnyElement>) -> Item {
        let body = div().w_full().pr(px(controls::MD - controls::SM)).flex().justify_end().items_center().gap(px(2.0)).children(acts);
        Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() }
    }

    /// A row and the lines that belong to it (the profiles, the list of agents to find), as ONE block of the card the row is in: the row first and its lines under it, in a box that a script
    /// knows by `name` (the row has `name-head`). The block takes back the room that the card gives a block over and under it, so the row stands where the rows of the card stand.
    pub(super) fn row_over_lines(&self, name: &'static str, label: &'static str, _words: &'static str, head: Item, lines: Vec<Div>) -> Item {
        let head = self.field_line(format!("{name}-head"), head);
        let body = named(div().w_full().my(px(-controls::MD)).flex().flex_col().child(head).children(lines), move || name.to_string());
        Item::Block { label, #[cfg(test)] words: _words, body: body.into_any_element() }
    }

    /// What a form has put in a list, as the lines of the card the form is in (a list of agents that were added): they are drawn at the card's own width, one under the other, and take back the room that
    /// a block of the card has over and under it, so that the lines keep their own. The card of a list does not stand inside the card of a fold.
    pub(super) fn lines_foot(&self, lines: Vec<Div>) -> Item {
        let body = div().w_full().flex().flex_col().my(px(-controls::MD)).children(lines);
        Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() }
    }
}

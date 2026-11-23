//! What the panels beside the panes are made of, in Calm's terms. A row is a tone and its words: the pointer lights it, and
//! nothing is drawn round it. What a row can be asked is in the slot at its end, where the row's meta was; the slot keeps its
//! width, so a row does not move when it is pointed at (the buttons of a session row lie over the end of its title instead:
//! `covering_slot`). A line that says something went wrong is one line with one thing to do.
//! The panels at the left and the right, and the lists of both, take these and write no stroke and no alpha of their own.

use super::*;
use crate::design::{self, Tone};
use gpui_kit::{AnyView, App, FontWeight};

/// What the slot at the end of a row keeps: the room of two icon buttons and the gap between them, whichever of them the row has.
pub(super) const SLOT: f32 = 2.0 * controls::ICON_BUTTON + design::XS;
/// The most a row's meta may take of its slot before it is cut with an ellipsis (a folder's name, "Working 11s").
const META_MOST: f32 = 76.0;
/// The picture of an agent at the head of a row: a small rounded square.
pub(super) const TILE: f32 = 20.0;
/// The room the list keeps at each side of its rows.
pub(super) const LIST_EDGE: f32 = 6.0;

/// How tall a session is in the list at the left: one line, the tile and the meta, as tall as every row of a list (`scale::ROWS`).
pub(super) fn session_row_height() -> f32 {
    crate::scale::row_height(crate::scale::Row::Session)
}

/// How tall a changed file is in the list at the right.
pub(super) fn change_row_height() -> f32 {
    crate::scale::row_height(crate::scale::Row::Change)
}

/// A row of a list that is clicked: as tall as `height`, the corners of a control, a tone when it is pointed at (which comes up and goes down with the pointer,
/// `controls::fade_hover`) and a deeper one while it is pressed. Nothing is drawn round it, and it has no fill at rest.
pub(super) fn list_row(id: impl Into<ElementId>, height: f32, theme: Theme) -> Stateful<gpui_kit::Div> {
    row_frame(id, height).eased_hover_press_tone(&theme, Tone::Raised)
}

/// The row of `list_row` whose tone for the pointer comes at once and not eased: for a row that lays a piece of its own tone over its end while it is pointed at
/// (`covering_slot`), which takes that tone at once and would show as a block against a row that is still coming up to it.
pub(super) fn list_row_with_cover(id: impl Into<ElementId>, height: f32, theme: Theme) -> Stateful<gpui_kit::Div> {
    row_frame(id, height).hover_tone(&theme, Tone::Raised).pressed_tone(&theme, Tone::Raised)
}

/// What a row of a list is before it is lit by the pointer: its height, its room, its corners and the hand over it.
fn row_frame(id: impl Into<ElementId>, height: f32) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .w_full()
        .flex_none()
        .h(px(height))
        .px(px(design::SM))
        .flex()
        .items_center()
        .gap(px(design::SM))
        // A row as tall as a changed file is, which is a row of 26 points, has the corner of a small thing (design60: 6 up to 26 points tall, 10 from 28); a session's row is taller.
        .rounded(px(if height <= change_row_height() { design::R_SMALL } else { design::R_CONTROL }))
        .cursor_pointer()
}

/// Clear until the row of `group` is pointed at, whole then. It is laid out all the while and takes a click wherever it is (a
/// script clicks it by its name and does not have to point at the row first), so it is the one place that sets an element's
/// opacity for a panel: what a person sees is a row that shows what it can be asked only when they are on it.
pub(super) fn when_pointed<E: Styled + InteractiveElement>(element: E, group: SharedString) -> E {
    element.opacity(0.0).group_hover(group, |style| style.opacity(1.0))
}

/// The other way about: whole until the row of `group` is pointed at, gone then, and its room kept (the meta that the actions
/// of the slot take the place of).
pub(super) fn when_not_pointed<E: Styled + InteractiveElement>(element: E, group: SharedString) -> E {
    element.group_hover(group, |style| style.opacity(0.0))
}

/// The words at the end of a row, quiet: a time, a folder, a state.
pub(super) fn meta_words(words: impl Into<SharedString>, ink: Hsla) -> gpui_kit::AnyElement {
    div().max_w(px(META_MOST)).truncate().text_size(px(11.5)).text_color(ink).child(words.into()).into_any_element()
}

/// The one text button of a panel's foot: filled with the primary tone, a control tall. It takes the room it is given (`flex_1`).
/// When it cannot be pressed it is dim and does nothing; its tooltip says why.
pub(in crate::workspace) fn primary_button(id: impl Into<ElementId>, label: impl Into<SharedString>, enabled: bool, theme: Theme) -> Stateful<gpui_kit::Div> {
    let primary = design::primary(&theme);
    div()
        .id(id)
        .h(px(controls::CONTROL))
        .px(px(design::MD))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(controls::RADIUS_CARD))
        .bg(primary.fill)
        .text_color(primary.ink)
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .when(enabled, |button| {
            button.cursor_pointer().hover(move |style| style.bg(primary.hover)).active(move |style| style.bg(primary.pressed))
        })
        .when(!enabled, |button| button.opacity(controls::DISABLED).cursor_default())
        .child(label.into())
}

/// The slot at the end of a row: its meta at rest, and, in the same place and as wide, up to two icon buttons while the row of
/// `group` is pointed at. Nothing round them and nothing moves.
pub(super) fn slot(meta: gpui_kit::AnyElement, actions: Vec<gpui_kit::AnyElement>, group: SharedString) -> gpui_kit::Div {
    slot_of(when_not_pointed(div().child(meta), group.clone()), when_pointed(actions_in(actions), group))
}

/// The slot of a row whose buttons are held back (`session_buttons::held`): the row is pointed at and its meta stays where it is, and the
/// buttons are laid out and clear. They take a press all the same (it is told that it is too soon, and does nothing), so that the second
/// press of a double click does not fall through them to the row, where it would name a session.
pub(super) fn slot_held(meta: gpui_kit::AnyElement, actions: Vec<gpui_kit::AnyElement>) -> gpui_kit::Div {
    slot_of(div().child(meta), actions_in(actions).opacity(0.0))
}

fn actions_in(actions: Vec<gpui_kit::AnyElement>) -> gpui_kit::Div {
    div().absolute().top_0().right_0().h_full().flex().items_center().gap(px(design::XS)).children(actions)
}

/// How wide the fade is at the start of the cover (`covering_slot`): the end of a title goes into the tone of the row over this much, so
/// that the buttons do not cut it off. It is the gap that a title keeps from the slot, so the fade lies where the title's room has
/// ended and a title that fits that room (`title_room` of the pointed slot) is never touched by it.
pub(super) const COVER_FADE: f32 = design::SM;

/// The slot at the end of a session row when its buttons cover the end of the title (build4_left_sidebar): the meta at rest, and, while the
/// row of `group` is pointed at, or has the keyboard's ring (`ringed`), the buttons as ONE piece in the tone that the row has then, laid
/// over the end of the title with a short fade at its start. The slot keeps the width it has at rest, so the title keeps its room and
/// nothing moves; the meta gives way to the buttons. The buttons are laid out all the while and clear until they are shown, as those of
/// `slot` are (a script presses one by its name), and the piece is named `session-cover-N` for the tests and the scripts.
pub(super) fn covering_slot(meta: gpui_kit::AnyElement, actions: Vec<gpui_kit::AnyElement>, group: SharedString, ix: usize, ringed: bool, theme: Theme) -> gpui_kit::Div {
    // The tone of the row under the pointer, under the pointer and the hand's press, and with the ring and no pointer: the piece takes the
    // one that the row has, or its edge would show against the row.
    let (pointed, pressed) = (design::hover(&theme, Tone::Raised), design::pressed(&theme, Tone::Raised));
    let at_rest = if ringed { design::selected(&theme, Tone::Raised) } else { pointed };
    let veil = |tone: Hsla| {
        gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(design::fade(tone, 0.0), 0.0), gpui_kit::linear_color_stop(tone, 1.0))
    };
    let fade = div()
        .id(("session-cover-fade", ix))
        .flex_none()
        .w(px(COVER_FADE))
        .h_full()
        .bg(veil(at_rest))
        .group_hover(group.clone(), move |style| style.bg(veil(pointed)))
        .group_active(group.clone(), move |style| style.bg(veil(pressed)));
    let buttons = div()
        .id(("session-cover", ix))
        .flex_none()
        .h_full()
        .flex()
        .items_center()
        .gap(px(design::XS))
        .bg(at_rest)
        .group_hover(group.clone(), move |style| style.bg(pointed))
        .group_active(group.clone(), move |style| style.bg(pressed))
        .children(actions);
    let piece = div().absolute().top_0().right_0().h_full().flex().items_center().child(fade).child(probe::named(buttons, move || format!("session-cover-{ix}")));
    let meta = div().child(meta);
    if ringed { slot_of(meta.opacity(0.0), piece) } else { slot_of(when_not_pointed(meta, group.clone()), when_pointed(piece, group)) }
}

fn slot_of(meta: gpui_kit::Div, actions: gpui_kit::Div) -> gpui_kit::Div {
    div().flex_none().relative().h_full().min_w(px(SLOT)).flex().items_center().justify_end().child(meta).child(actions)
}

/// One line that says something about a place and has at most one thing to do about it: a picture, the words, and at the end the
/// action. It is a row's height and has no fill of its own.
pub(super) fn note_line(lead: gpui_kit::AnyElement, words: impl Into<SharedString>, end: Option<gpui_kit::AnyElement>, theme: Theme) -> gpui_kit::Div {
    div()
        .flex_none()
        .w_full()
        .h(px(session_row_height()))
        .px(px(design::SM))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .child(div().flex_none().w(px(TILE)).flex().items_center().justify_center().child(lead))
        .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(words.into()))
        .children(end)
}

/// How wide the slot of a row is: its meta, or the room of its buttons when that is more.
pub(super) fn slot_width(window: &Window, meta: &str) -> f32 {
    SLOT.max(text_width(window, meta, 11.5, FontWeight::NORMAL).min(META_MOST))
}

/// How much of a row a title has before it is cut short, in a panel `panel` points wide: what is left when the room of the list at
/// each side, of the row, of the tile and its gaps, of the slot, and of what stands before the title (`lead`) is taken.
pub(super) fn title_room(panel: f32, slot: f32, lead: f32) -> f32 {
    panel - 2.0 * LIST_EDGE - 2.0 * design::SM - TILE - 2.0 * design::SM - slot - lead
}

/// How wide `text` is when it is set on one line in the window's font at this size and weight, in points of the design.
pub(super) fn text_width(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    let real = f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width);
    real / crate::scale::factor()
}

/// What stands beside the tip that it was given when it shows: out at the edge of the panel the row is in, at the height of the
/// pointer, so that the title that was cut short is read whole without lying over the rows under it.
struct Beside {
    tip: AnyView,
    shift: f32,
}

impl Render for Beside {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().pl(gpui_kit::px(self.shift)).child(self.tip.clone())
    }
}

/// `build`, a tooltip of the policy (`widgets::tip_of`, `tip_with`), moved to stand beside the panel whose right edge is at `edge`
/// (in points of the design) instead of down and to the right of the pointer, which is over the next row.
pub(super) fn beside(
    edge: f32,
    build: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        let tip = build(window, cx);
        // The tip keeps `TIP_GAP` from where it is put; a few points less than that lets it clear the panel by a hair more.
        let shift = (crate::scale::lens(edge) - f32::from(window.mouse_position().x) - 4.0).max(0.0);
        cx.new(|_| Beside { tip, shift }).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_has_what_is_left_of_the_panel_when_the_rest_of_the_row_is_taken() {
        // 244 wide: 12 of list, 16 of row, 20 of tile, 16 of gaps and a slot of 52 leave 128.
        assert_eq!(title_room(244.0, SLOT, 0.0), 128.0);
        assert_eq!(title_room(244.0, SLOT, 14.0), 114.0, "a pin before the title takes its room");
        assert!(title_room(244.0, 76.0, 0.0) < title_room(244.0, SLOT, 0.0), "a longer meta leaves less");
    }

    #[test]
    fn the_slot_is_the_room_of_two_icon_buttons_and_the_gap_between_them() {
        assert_eq!(SLOT, 52.0);
        const { assert!(SLOT >= 2.0 * controls::ICON_BUTTON) };
    }
}

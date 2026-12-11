//! What the panels beside the panes are made of, in Calm's terms. A row is a tone and its words: the pointer lights it, and
//! nothing is drawn round it. What a row can be asked is in the slot at its end, where the row's meta was; the slot keeps the width
//! of the meta, so a row does not move when it is pointed at (the buttons of a session row lie over the end of its title instead:
//! `covering_slot`). A line that says something went wrong is one line with one thing to do.
//! The panels at the left and the right, and the lists of both, take these and write no stroke and no alpha of their own.

use super::*;
use crate::design::{self, Tone};
use gpui_kit::{AnyView, App, FontWeight};
use crate::design::{Form, Shaped};

/// What the slot at the end of a row that keeps its buttons in it (`slot`: a changed file's) holds: the room of two icon buttons and the gap between them, whichever of them the row has. A
/// session's row has no such floor: its buttons lie over the end of its title (`covering_slot`).
pub(super) const SLOT: f32 = 2.0 * controls::ICON_BUTTON + design::XS;
/// The most a row's meta may take of its slot before it is cut with an ellipsis (a folder's name, "Working 11s").
pub(super) const META_MOST: f32 = 76.0;
/// The picture of an agent at the head of a row: a small rounded square.
pub(in crate::workspace) const TILE: f32 = 20.0;
/// The room that the width told to a row's list takes off at each side: the column's rows stand 10 in and are told a width 4 short (`side_past`), so a row is that width less 16.
pub(super) const LIST_EDGE: f32 = 8.0;

// ONE row of the list, for a tab and for a session alike (Rex Beta's list: a row of 30, its mark 10 in, its title 7 after the mark, so 37 from the row's edge to the words): where
// each box of it begins and ends is `row_boxes`, and no row of the list says a number of its own for these.
/// The room between the row's edge and its mark, and between its last box (the time, the buttons) and the other edge.
pub(in crate::workspace) const ROW_INSET: f32 = 10.0;
/// The room between the mark and the title.
pub(in crate::workspace) const ROW_GAP: f32 = 7.0;
/// The room between the end of the title and the time (or the folder, or the state) that stands at the end of the row.
pub(in crate::workspace) const TIME_GAP: f32 = 8.0;
/// A point of room kept under a session's row. It is taken from the row's own height, so that a row still stands on the list's pitch (`scale::Row::Session`) and the counting of the rows that
/// are out of sight is what it was; the pitch of a tab and of a session is ONE (the tab's 30), and the room is none.
pub(in crate::workspace) const ROW_SPACE: f32 = 0.0;

/// Where the boxes of one row stand, as a distance from the row's left edge, for a row `row` wide that has `lead` before its title (a pin) and `end` of room at its end (the time, or the
/// reach of the buttons that lie over it): the mark, the title and the end. A row with nothing at its end has no gap before it, and the title then runs to the inset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) struct RowBoxes {
    /// Where the mark begins (it is `TILE` wide).
    pub mark: f32,
    /// Where the title begins, after the mark and its gap and what stands before the words.
    pub title: f32,
    /// How wide the title's box is: what is left between the title's beginning and the gap kept before the end, never less than nothing.
    pub title_width: f32,
    /// Where the end of the row begins (its time), and so where the title's box ends, `TIME_GAP` before.
    pub end: f32,
}

/// The boxes of ONE row: the single place that says them, for the tab's row in the list at the side and for a session's row in the same list.
pub(in crate::workspace) fn row_boxes(row: f32, lead: f32, end: f32) -> RowBoxes {
    let title = ROW_INSET + TILE + ROW_GAP + lead;
    let gap = if end > 0.0 { TIME_GAP } else { 0.0 };
    let end_at = row - ROW_INSET - end;
    RowBoxes { mark: ROW_INSET, title, title_width: (end_at - gap - title).max(0.0), end: end_at }
}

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

/// The row of `list_row` for a row that lays a piece of its own tone over its end while it is pointed at (`covering_slot`): its tone comes up and goes down with the pointer as
/// that of every row does, and `shown` is told how far it has come at each frame and holds the colour that it comes up over, which the piece reads, so that the piece is the colour
/// of the row at every step and is never a block against a row that is still coming up to it. Where motion is not wanted the tone comes at once, and the piece's with it.
pub(super) fn list_row_with_cover(id: impl Into<ElementId>, height: f32, theme: Theme, shown: &controls::LitNow) -> Stateful<gpui_kit::Div> {
    controls::fade_hover_telling(row_frame(id, height), &theme, Tone::Raised, true, shown)
}

/// What a row of a list is before it is lit by the pointer: its height, its room, its corners and the hand over it.
fn row_frame(id: impl Into<ElementId>, height: f32) -> Stateful<gpui_kit::Div> {
    // A session's row (taller than a changed file's, which is as tall as a file of the tree) is the list's one row: its inset and the gap after its mark are the tab's (`row_boxes`).
    let session = height > change_row_height();
    let (space, gap, inset) = if session { (ROW_SPACE, ROW_GAP, ROW_INSET) } else { (0.0, design::SM, design::SM) };
    div()
        .id(id)
        .w_full()
        .flex_none()
        .h(px(height - space))
        .mb(px(space))
        .px(px(inset))
        .flex()
        .items_center()
        .gap(px(gap))
        .shaped(if session { Form::Control } else { Form::of_height(height) })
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
        .shaped(Form::Control)
        .bg(primary.fill)
        .text_color(primary.ink)
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .when(enabled, |button| {
            crate::controls::fade_fill_with_press(button.cursor_pointer(), primary.hover).active(move |style| style.bg(primary.pressed))
        })
        .when(!enabled, |button| button.opacity(controls::DISABLED).cursor_default())
        .child(label.into())
}

/// The slot at the end of a row: its meta at rest, and, in the same place and as wide, up to two icon buttons while the row of
/// `group` is pointed at. Nothing round them and nothing moves.
pub(super) fn slot(meta: gpui_kit::AnyElement, actions: Vec<gpui_kit::AnyElement>, group: SharedString) -> gpui_kit::Div {
    slot_of(when_not_pointed(div().child(meta), group.clone()), when_pointed(actions_in(actions), group)).min_w(px(SLOT))
}

/// The slot of a row whose buttons are held back (`session_buttons::held`): the row is pointed at and its meta stays where it is, and the
/// buttons are laid out and clear. They take a press all the same (it is told that it is too soon, and does nothing), so that the second
/// press of a double click does not fall through them to the row, where it would name a session.
pub(super) fn slot_held(meta: gpui_kit::AnyElement, actions: Vec<gpui_kit::AnyElement>) -> gpui_kit::Div {
    session_end(slot_of(div().child(meta), actions_in(actions).opacity(0.0)))
}

fn actions_in(actions: Vec<gpui_kit::AnyElement>) -> gpui_kit::Div {
    div().absolute().top_0().right_0().h_full().flex().items_center().gap(px(design::XS)).children(actions)
}

/// How wide the fade is at the start of the cover (`covering_slot`): the end of a title goes into the tone of the row over this much, so
/// that the buttons do not cut it off. It is the gap that a title keeps from the slot, so the fade lies where the title's room has
/// ended and a title that fits that room (`title_room` of the pointed slot) is never touched by it.
pub(super) const COVER_FADE: f32 = ROW_GAP;

/// The slot at the end of a session row when its buttons cover the end of the title (build4_left_sidebar): the meta at rest, and, while the
/// row of `group` is pointed at, or has the keyboard's ring (`ringed`), the buttons as ONE piece in the tone that the row has then, laid
/// over the end of the title with a short fade at its start. The slot keeps the width it has at rest, so the title keeps its room and
/// nothing moves; the meta gives way to the buttons. The buttons are laid out all the while and clear until they are shown, as those of
/// `slot` are (a script presses one by its name), and the piece is named `session-cover-N` for the tests and the scripts.
///
/// The piece is the colour of the row at every step. Where the row eases (`widgets::moves`) that is what its wash is showing, which `shown` tells (`list_row_with_cover` made the
/// row with it): the row and the piece lay the same fill through the same function, with the same level, whole, over the colour that `shown` holds (the row's own fill when it is picked
/// or has the ring, the panel's otherwise), so the piece hides the end of the title and is never brighter than the row. Where the row does not ease, its tone comes with the pointer at
/// once, and so does the piece's.
pub(super) fn covering_slot(
    meta: gpui_kit::AnyElement,
    actions: Vec<gpui_kit::AnyElement>,
    group: SharedString,
    ix: usize,
    ringed: bool,
    theme: Theme,
    shown: &controls::LitNow,
) -> gpui_kit::Div {
    // The tone of the row under the pointer, under the pointer and the hand's press, and with the ring and no pointer: the piece takes the
    // one that the row has, or its edge would show against the row.
    let (pointed, pressed) = (design::hover(&theme, Tone::Raised), design::pressed(&theme, Tone::Raised));
    let picked = design::selected(&theme, Tone::Raised);
    let at_rest = if ringed { picked } else { pointed };
    let eased = crate::widgets::moves();
    let veil = |tone: Hsla| {
        gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(design::fade(tone, 0.0), 0.0), gpui_kit::linear_color_stop(tone, 1.0))
    };
    let fade = div().id(("session-cover-fade", ix)).flex_none().w(px(COVER_FADE)).h_full();
    let fade = if eased {
        fade.child(controls::cover_veil(shown, &theme, Tone::Raised))
    } else {
        fade.bg(veil(at_rest)).group_hover(group.clone(), move |style| style.bg(veil(pointed))).group_active(group.clone(), move |style| style.bg(veil(pressed)))
    };
    let buttons = div().id(("session-cover", ix)).flex_none().h_full().flex().items_center().gap(px(design::XS));
    let buttons = if eased {
        buttons.child(controls::cover_plate(shown, &theme, Tone::Raised))
    } else {
        buttons.bg(at_rest).group_hover(group.clone(), move |style| style.bg(pointed)).group_active(group.clone(), move |style| style.bg(pressed))
    };
    let buttons = buttons.children(actions);
    let piece = div().absolute().top_0().right_0().h_full().flex().items_center().child(fade).child(probe::named(buttons, move || format!("session-cover-{ix}")));
    let meta = div().child(meta);
    session_end(if ringed { slot_of(meta.opacity(0.0), piece) } else { slot_of(when_not_pointed(meta, group.clone()), when_pointed(piece, group)) })
}

/// The end of a row, as wide as what it holds at rest.
fn slot_of(meta: gpui_kit::Div, actions: gpui_kit::Div) -> gpui_kit::Div {
    div().flex_none().relative().h_full().flex().items_center().justify_end().child(meta).child(actions)
}

/// The end of a session's row: `TIME_GAP` from the title (the row's own gap after the mark is `ROW_GAP`, so the end takes the difference as a margin). The buttons that come over it are laid over
/// the end of the title and keep their own width (`covering_slot`), so it has no floor of its own.
fn session_end(end: gpui_kit::Div) -> gpui_kit::Div {
    end.ml(px(TIME_GAP - ROW_GAP))
}

/// One line that says something about a place and has at most one thing to do about it: a picture, the words, and at the end the
/// action. It is a row's height and has no fill of its own.
pub(super) fn note_line(lead: gpui_kit::AnyElement, words: impl Into<SharedString>, end: Option<gpui_kit::AnyElement>, theme: Theme) -> gpui_kit::Div {
    div()
        .flex_none()
        .w_full()
        .h(px(session_row_height()))
        .px(px(ROW_INSET))
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .child(div().flex_none().w(px(TILE)).flex().items_center().justify_center().child(lead))
        .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(words.into()))
        .children(end)
}

/// How wide the end of a row is at rest: its meta as it is set, and nothing where it has none.
pub(super) fn slot_width(window: &Window, meta: &str) -> f32 {
    if meta.is_empty() { 0.0 } else { text_width(window, meta, 11.5, FontWeight::NORMAL).min(META_MOST) }
}

/// How much of a row a title has before it is cut short, in a panel `panel` points wide: the title's box of `row_boxes` for the row that the list keeps its edge round, with `slot` at its
/// end (the time, or how far the buttons reach) and what stands before the title (`lead`).
pub(super) fn title_room(panel: f32, slot: f32, lead: f32) -> f32 {
    row_boxes(panel - 2.0 * LIST_EDGE, lead, slot).title_width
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
    fn a_title_has_what_is_left_of_the_row_when_its_end_and_what_stands_before_it_are_taken() {
        let wide = title_room(244.0, 14.0, 0.0);
        assert_eq!(title_room(244.0, 14.0, 14.0), wide - 14.0, "a pin before the title takes its room");
        assert!(title_room(244.0, 76.0, 0.0) < wide, "a longer meta leaves less");
        assert_eq!(wide, row_boxes(244.0 - 2.0 * LIST_EDGE, 0.0, 14.0).title_width, "the room of a title is the box of the one row");
    }

    #[test]
    fn the_title_of_a_row_with_a_time_ends_a_gap_before_it_and_one_without_runs_to_the_inset() {
        for row in [180.0, 220.0, 340.0] {
            let with = row_boxes(row, 0.0, 22.0);
            assert_eq!(with.title + with.title_width + TIME_GAP, with.end, "{row} wide: the title's box ends TIME_GAP before the time");
            assert_eq!(with.end + 22.0 + ROW_INSET, row, "{row} wide: the time ends the inset from the edge");
            let without = row_boxes(row, 0.0, 0.0);
            assert_eq!(without.title + without.title_width + ROW_INSET, row, "{row} wide: with no time the title runs to the inset");
        }
    }

    #[test]
    fn the_room_is_never_less_than_nothing() {
        assert_eq!(row_boxes(40.0, 0.0, 76.0).title_width, 0.0);
        assert_eq!(title_room(10.0, 76.0, 14.0), 0.0);
    }

    #[test]
    fn a_pin_moves_the_title_and_not_the_mark() {
        let (plain, pinned) = (row_boxes(220.0, 0.0, 22.0), row_boxes(220.0, 16.0, 22.0));
        assert_eq!(plain.mark, pinned.mark);
        assert_eq!(pinned.title, plain.title + 16.0);
        assert_eq!(pinned.title_width, plain.title_width - 16.0);
        assert_eq!(plain.end, pinned.end, "the end of the row stands where it stood");
    }
}

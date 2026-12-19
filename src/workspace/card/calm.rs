//! What the panels beside the panes are made of, in Calm's terms. A row is a tone and its words: the pointer lights it, and
//! nothing is drawn round it. What a row can be asked is in the slot at its end, where the row's meta was; the slot keeps the width
//! of the meta, so a row does not move when it is pointed at (the buttons of a session row lie over the end of its title instead:
//! `slot_over_title`). A line that says something went wrong is one line with one thing to do.
//! The panels at the left and the right, and the lists of both, take these and write no stroke and no alpha of their own.

use super::*;
use crate::design::{self, Lit};
use gpui_kit::{AnyView, App, FontWeight};
use crate::design::{Form, Shaped};

/// What the slot at the end of a row that keeps its buttons in it (`slot`: a changed file's) holds: the room of two icon buttons and the gap between them, whichever of them the row has. A
/// session's row has no such floor: its buttons lie over the end of its title (`slot_over_title`).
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
pub(in crate::workspace) fn change_row_height() -> f32 {
    crate::scale::row_height(crate::scale::Row::Change)
}

/// A row of a list that is clicked: as tall as `height`, the corners of a control, the see-through wash of a row when it is pointed at (which comes up and goes down with the pointer,
/// `Lit::Row`) and a deeper one while it is pressed. Nothing is drawn round it, and it has no fill at rest.
pub(in crate::workspace) fn list_row(id: impl Into<ElementId>, height: f32, theme: Theme) -> Stateful<gpui_kit::Div> {
    row_frame(id, height).lit_shaped(&theme, Lit::Row)
}

/// What a row of a list is before it is lit by the pointer: its height, its room, its corners and the hand over it. A row that may be the picked one says its fill first
/// (`Lit::has_pick`) and is lit after (`Surface::lit_shaped`), for the pointer to lay nothing over a pick.
pub(super) fn row_frame(id: impl Into<ElementId>, height: f32) -> Stateful<gpui_kit::Div> {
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
        .font_weight(crate::theme::medium())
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

/// The slot at the end of a session row when its buttons lie over the end of the title (build4_left_sidebar): the meta at rest, and, while the row of `group` is pointed at, or has the
/// keyboard's ring (`ringed`), the buttons as ONE piece, named `session-cover-N` for the tests and the scripts, laid over the end of the row with nothing of its own under them: the
/// row's wash is the only fill there is, over any ground, and the title gives way to the buttons by fading its last letters (`title_gives_way`) and is never covered. The slot keeps the width
/// it has at rest, so nothing moves; the meta gives way to the buttons. The buttons are laid out all the while and clear until they are shown, as those of `slot` are (a script presses one
/// by its name).
pub(super) fn slot_over_title(meta: gpui_kit::AnyElement, actions: Vec<gpui_kit::AnyElement>, group: SharedString, ix: usize, ringed: bool) -> gpui_kit::Div {
    let buttons = div().id(("session-cover", ix)).flex_none().h_full().flex().items_center().gap(px(design::XS)).children(actions);
    let piece = div().absolute().top_0().right_0().h_full().flex().items_center().child(probe::named(buttons, move || format!("session-cover-{ix}")));
    let meta = div().child(meta);
    session_end(if ringed { slot_of(meta.opacity(0.0), piece) } else { slot_of(when_not_pointed(meta, group.clone()), when_pointed(piece, group)) })
}

/// The words of a session row while its buttons are shown: the box of the words ends `TIME_GAP` before the buttons, `extra` points (what the buttons reach beyond the slot at rest) sooner than
/// it ended at rest, and the words that no longer fit fade out over their last letters (`tab_title::faded`). It is so while the row of `group` is pointed at, and all the while where the row
/// is `ringed` (the buttons are shown with no pointer). The box has an id of its own: the margin is a matter of layout, and a style that a group's hover says reaches the layout only through the state
/// that an element with an id keeps (an element with none reads it in painting, when the boxes are laid already, and the words would run on under the buttons).
pub(super) fn title_gives_way(words: gpui_kit::Div, ix: usize, group: SharedString, extra: f32, ringed: bool) -> Stateful<gpui_kit::Div> {
    let words = words.id(("session-words", ix));
    if extra <= 0.0 {
        words
    } else if ringed {
        words.mr(px(extra))
    } else {
        words.group_hover(group, move |style| style.mr(px(extra)))
    }
}

/// The end of a row, as wide as what it holds at rest.
fn slot_of(meta: gpui_kit::Div, actions: gpui_kit::Div) -> gpui_kit::Div {
    div().flex_none().relative().h_full().flex().items_center().justify_end().child(meta).child(actions)
}

/// The end of a session's row: `TIME_GAP` from the title (the row's own gap after the mark is `ROW_GAP`, so the end takes the difference as a margin). The buttons that come over it are laid over
/// the end of the title's room and keep their own width (`slot_over_title`), so it has no floor of its own.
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

//! The pictures that go along with a message, drawn as Cursor draws them (`design14_media_row`): ONE row of small square thumbnails, with
//! nothing beside a picture, in the field that is being written, in the message that was sent and in the box that edits it. A file and what
//! an `@` mention read stay cards (`cards::file_card`, `cards::context_card`); this file says which attachment is which, how a row of
//! thumbnails wraps, and draws one thumbnail with its way to take it off.
//!
//! What is decided is plain functions with tests (`look_of`, `places`, `caption`, and `per_row` for the wrap, which the window's own
//! `flex_wrap` does and a window test holds to the same number); the drawing is `thumbnail`.

use super::*;
use gpui_kit::{ObjectFit, StyledImage as _, img};
use std::rc::Rc;

/// The side of a thumbnail, in points: as high as the card of a file (the kit's `Size::XSmall`), so that a row of thumbnails and a row of
/// cards stand together, and the least that a picture can be told by (Cursor's own pictures in its field are 32, in its messages 40 to 60).
pub(super) const THUMB: f32 = 40.0;

/// The room between two thumbnails, across and down: what the cards of the field have between them.
pub(super) const GAP: f32 = S2;

/// What a thumbnail's x is drawn: a disc small enough to sit in the corner of a picture of 40, and found in the box of `controls::HIT`.
const REMOVE: f32 = 18.0;

/// How far the box of the x reaches past the top and the right edge of its thumbnail (the disc, in the middle of the box, is half of that
/// over the edge). Less than the gap of a row (`GAP`) and than the padding of the boxes that a row stands in, so that it is over nothing
/// that has a press of its own; and enough that the middle of the picture is not in the box (a box flush with the corner of a picture of
/// 40 holds its middle).
pub(super) const HANG: f32 = 6.0;

/// How an attachment is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    /// A square of the picture itself, with nothing beside it: the pictures.
    Thumb,
    /// A card with its name and what it weighs: every other file, and what an `@` mention read.
    Card,
}

/// How the attachment at `path` is drawn. A picture is a thumbnail whether or not its file is still there (the thumbnail says it is not),
/// and what an `@` mention read (`mention`, or a file that `context::kind_of_file` knows by its name in the folder of those) is a card
/// whatever its ending is.
pub(super) fn look_of(path: &str, mention: bool) -> Shape {
    if mention || !is_picture(Path::new(path)) || context::kind_of_file(path, &context_dir()).is_some() { Shape::Card } else { Shape::Thumb }
}

/// Where the thumbnails and the cards stand among the attachments of a message, each in the order that the attachments are in. A place is
/// the attachment's own index in the one list (`ChatView::files`, the files of a sent message, the files of a box that edits), so that what
/// a thumbnail takes off is what its place names, whatever stands before it in the row.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Places {
    pub thumbs: Vec<usize>,
    pub cards: Vec<usize>,
}

/// The places of the attachments that are drawn in these shapes, in their order.
pub(super) fn places(shapes: impl IntoIterator<Item = Shape>) -> Places {
    let mut stand = Places::default();
    for (at, shape) in shapes.into_iter().enumerate() {
        match shape {
            Shape::Thumb => stand.thumbs.push(at),
            Shape::Card => stand.cards.push(at),
        }
    }
    stand
}

/// How many thumbnails stand in a row that is `width` points wide: as many as take their side and the gap after each but the last. At
/// least one: a row that is narrower than a thumbnail still has one in it, and is cut at the pane's edge rather than hold none. This is
/// what the window's `flex_wrap` does, and a window test draws the thumbnails at a width and holds the rows it made to this.
#[cfg(test)]
pub(super) fn per_row(width: f32) -> usize {
    (((width + GAP) / (THUMB + GAP)).floor() as usize).max(1)
}

/// How many rows `count` thumbnails take in a row that is `width` points wide.
#[cfg(test)]
pub(super) fn rows_for(count: usize, width: f32) -> usize {
    count.div_ceil(per_row(width))
}

/// What a chip calls a file: the name that the window gave it where it is a pasted picture (`pasted_names`), else the name its file has.
pub(super) fn name_on_chip(path: &str, called: Option<&str>) -> String {
    called
        .map(str::to_string)
        .unwrap_or_else(|| Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned()))
}

/// What stands under the larger picture while the pointer rests on a thumbnail: its name, which is nowhere else now that the chip has no
/// words, and what the file weighs where that is known (`12 KB`; a message that was sent a while ago does not look at its files again).
pub(super) fn caption(name: &str, size: Option<u64>) -> String {
    match size {
        Some(bytes) => format!("{name} \u{b7} {}", bytes_shown(bytes)),
        None => name.to_string(),
    }
}

/// What a press on the stop of a thumbnail does: the pointer's click, or Enter or Space on it.
type TakeOff = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What takes a thumbnail off: its place in the walk of the Tab key (`ChatView::stop_handle`, kept from one frame to the next so that the
/// keyboard stays on it) and what it does, for a press of the pointer and for Enter or Space on the stop alike.
pub(super) struct Removal {
    stop: FocusHandle,
    take_off: TakeOff,
}

impl Removal {
    pub(super) fn new(stop: FocusHandle, take_off: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Removal {
        Removal { stop, take_off: Rc::new(take_off) }
    }
}

/// One thumbnail: the picture cut to a square by what it shows most of (a wide screenshot loses its sides, not its middle), on a well that
/// shows where the picture is clear or is not there, with the edge of the design round it so that a picture as light as the pane is found.
/// `id` is the chip's own (`chat-file-chip`, `user-file-chip`, `msg-edit-file-chip`) and `name` is what a script calls the thumbnail (the
/// caller names it): the x of a thumbnail that can be taken off (`removal`: the field, the box that edits) is `{name}-remove`. It stands on
/// the corner while the pointer is on the thumbnail or the keyboard is on the x. The larger picture shows where the pointer rests, as it
/// did on the card (`picture_tip`), under it the name and the weight (`caption`).
pub(super) fn thumbnail(path: &str, called: Option<&str>, size: Option<u64>, id: (&'static str, usize), name: &str, removal: Option<Removal>, theme: Theme) -> gpui_kit::Stateful<Div> {
    let well = design::fill(&theme, Tone::Sunken);
    let faint = theme.text_faint;
    // A picture that is gone, or is not one that can be read, is the sign of a picture on the well: the thumbnail is still there to be taken off.
    let gone = move || div().size_full().flex().items_center().justify_center().child(glyph(assets::FILE_IMAGE, crate::controls::ICON, faint)).into_any_element();
    // The picture rounds its own corners: a box clips to a rectangle.
    let picture = img(crate::picture_cache::source(path)).absolute().inset_0().size_full().rounded(px(design::R_SMALL)).object_fit(ObjectFit::Cover).with_fallback(gone);
    // The edge is laid over the picture (what comes later is in front), and takes no room.
    let rim = div().absolute().inset_0().rounded(px(design::R_SMALL)).edged(design::edge_on(&theme, well));
    let group = SharedString::from(format!("{}-{}", id.0, id.1));
    let remove = removal.map(|removal| remove_button(removal, format!("{name}-remove"), group.clone(), theme));
    div()
        .id(id)
        .group(group)
        .relative()
        .flex_none()
        .size(px(THUMB))
        .rounded(px(design::R_SMALL))
        .bg(well)
        .tooltip(picture_tip(PathBuf::from(path), Some(caption(&name_on_chip(path, called), size)), theme))
        // A press on a picture does nothing, and does not go on to the box of words that the thumbnail may stand in (a press there edits them);
        // the larger picture where the pointer rests is how a picture is looked at.
        .cursor_default()
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(picture)
        .child(rim)
        .children(remove)
}

/// The x on the corner of a thumbnail: a disc of `REMOVE` in a box of `controls::HIT` that reaches `HANG` past the thumbnail's top and right
/// edges (into the room round it, which a row has: the gap, the padding of a box). The box is on the corner and not over the middle, so
/// that a press in the middle of a picture takes nothing off (it may be meant to look at it), and the pointer that overshoots the corner is
/// still on the x. It is in the layout and in the walk of the Tab key all the time and is faded in where the pointer is on the thumbnail
/// (`group`) or on the box, or the keyboard is on it (`cards::when_pointed`). The disc is a solid fill of a floating tone with the edge of
/// the design, so that it reads over a picture of any colour.
fn remove_button(removal: Removal, name: String, group: SharedString, theme: Theme) -> AnyElement {
    let Removal { stop, take_off } = removal;
    let (fill, over, down) = (design::fill(&theme, Tone::Floating), design::hover(&theme, Tone::Floating), design::pressed(&theme, Tone::Floating));
    let face_group = SharedString::from(format!("{name}-face"));
    let face = div()
        .id(face_group.clone())
        .size(px(REMOVE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(fill)
        .edged(design::edge(&theme, Tone::Floating))
        .group_hover(face_group.clone(), move |style| style.bg(over))
        .group_active(face_group.clone(), move |style| style.bg(down))
        .child(glyph(assets::CLOSE, crate::controls::ICON_SMALL, theme.text));
    let button = div()
        .id(SharedString::from(name.clone()))
        .group(face_group)
        .absolute()
        .top(px(-HANG))
        .right(px(-HANG))
        .size(px(crate::controls::HIT))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |event: &ClickEvent, window, cx| {
            cx.stop_propagation();
            take_off(event, window, cx);
        })
        .child(face);
    let button = crate::controls::key_stop(button, &stop, name.clone(), &theme);
    // The part of the box that is past the picture is not in the thumbnail's group: it shows the x by itself.
    named(when_pointed(button, group).hover(|style| style.opacity(1.0)), move || name).into_any_element()
}

//! The pictures that go along with a message, drawn as Cursor draws them (`design14_media_row`): small square thumbnails, with nothing beside
//! a picture, in the field that is being written, in the message that was sent and in the box that edits it. A file and what an `@` mention
//! read stay cards (`cards::file_card`, `cards::context_card`); this file says which attachment is which and draws one thumbnail with its way
//! to take it off. Where the thumbnails and the cards stand in a row, and what a row that is too narrow leaves out, is `attach_row`.
//!
//! What is decided is plain functions with tests (`look_of`, `places`, `caption`); the drawing is `thumbnail`.

use super::*;
use gpui_kit::{ObjectFit, RenderOnce, StyledImage as _, img};
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// The side of a thumbnail, in points: as high as the card of a file (the kit's `Size::XSmall`), so that a row of thumbnails and a row of
/// cards stand together, and the least that a picture can be told by (Cursor's own pictures in its field are 32, in its messages 40 to 60).
pub(super) const THUMB: f32 = 40.0;

/// The side of a picture that stands in the words of the field: the size of Cursor's own pictures in its field, a little over the line of the words (`field::LINE`), so that the line that holds
/// one is a little taller and the line that does not is as it was.
pub(super) const PLACED: f32 = 32.0;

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

/// The pieces of the words of a message that pictures stand in: the words between the labels (`inline_media`) and the picture that each label names. None unless the words have labels that
/// make sense for the message's files and every one of them names a picture, which is drawn as a thumbnail: a label that names a card is only words.
pub(super) fn inline_pieces<'a>(text: &'a str, files: &[String]) -> Option<Vec<crate::inline_media::Piece<'a>>> {
    use crate::inline_media::Piece;
    let pieces = crate::inline_media::pieces(text, files.len())?;
    let all_pictures = pieces.iter().all(|piece| match piece {
        Piece::File(at) => look_of(&files[*at], false) == Shape::Thumb,
        Piece::Words(_) => true,
    });
    all_pictures.then_some(pieces)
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

/// What a chip calls a file: the name that the window gave it where it is a pasted picture (`pasted_names`), else the name its file has, without the characters that turn a line
/// round (`wire::is_turning`, CVE-2021-42574): a file called `invoice\u{202e}fdp.exe` is drawn from the left, as it is written, and does not read as a PDF.
pub(super) fn name_on_chip(path: &str, called: Option<&str>) -> String {
    let name = called
        .map(str::to_string)
        .unwrap_or_else(|| Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned()));
    crate::wire::without_turning(&name).into_owned()
}

/// What stands under the larger picture while the pointer rests on a thumbnail: its name, which is nowhere else now that the chip has no
/// words, and what the file weighs where that is known (`12 KB`; a message that was sent a while ago does not look at its files again).
pub(super) fn caption(name: &str, size: Option<u64>) -> String {
    match size {
        Some(bytes) => format!("{name} \u{b7} {}", crate::figures::size_words(bytes)),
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
    /// Whether the thumbnail stands in the words of the field (`in_words`).
    in_words: bool,
}

impl Removal {
    pub(super) fn new(stop: FocusHandle, take_off: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Removal {
        Removal { stop, take_off: Rc::new(take_off), in_words: false }
    }

    /// For a thumbnail that stands in the words of the field: the keyboard is on the field whenever a person writes, and the field holds the stop, so only the keyboard on the stop itself
    /// shows the x and the pencil at once (`cards::pointed_fade_with`).
    pub(super) fn in_words(mut self) -> Removal {
        self.in_words = true;
        self
    }
}

/// One thumbnail: the picture cut to a square by what it shows most of (a wide screenshot loses its sides, not its middle), on a well that
/// shows where the picture is clear or is not there, with the edge of the design round it so that a picture as light as the pane is found.
/// `id` is the chip's own (`chat-file-chip`, `user-file-chip`, `msg-edit-file-chip`) and `name` is what a script calls the thumbnail (the
/// caller names it): the x of a thumbnail that can be taken off (`removal`: the field, the box that edits) is `{name}-remove`. It fades in on
/// the corner while the pointer is on the thumbnail or the keyboard is on the x (`remove_button`). The larger picture shows where the pointer rests, as it
/// did on the card (`picture_tip`), under it the name and the weight (`caption`). A thumbnail that has a way to be taken off may have a pencil too (`pencil`, `{name}-mark`):
/// the picture is drawn on before it goes (`ChatEvent::MarkUp`), and the pencil shows and hides with the x.
#[allow(clippy::too_many_arguments)]
pub(super) fn thumbnail(path: &str, called: Option<&str>, size: Option<u64>, id: (&'static str, usize), name: &str, removal: Option<Removal>, pencil: Option<Removal>, theme: Theme) -> gpui_kit::Stateful<Div> {
    thumbnail_of(THUMB, path, called, size, id, name, removal, pencil, theme)
}

/// `thumbnail` at a side of `side` points: the picture that stands in the words of the field is smaller than the ones in a row (`PLACED`), and is the same thing in every other way.
#[allow(clippy::too_many_arguments)]
pub(super) fn thumbnail_of(side: f32, path: &str, called: Option<&str>, size: Option<u64>, id: (&'static str, usize), name: &str, removal: Option<Removal>, pencil: Option<Removal>, theme: Theme) -> gpui_kit::Stateful<Div> {
    let well = design::fill(&theme, Tone::Sunken);
    let faint = theme.text_faint;
    // A picture that is gone, or is not one that can be read, is the sign of a picture on the well: the thumbnail is still there to be taken off.
    let gone = move || div().size_full().flex().items_center().justify_center().child(glyph(assets::FILE_IMAGE, crate::controls::ICON, faint)).into_any_element();
    // The picture rounds its own corners: a box clips to a rectangle. It is held at the size of the box and not of its file (`source_fitted`): a screenshot of a Retina screen is 20 MB of pixels and
    // as much of texture, and the thumbnail of it shows a few kilobytes of that.
    let picture = img(crate::picture_cache::source_fitted(path, (side, side))).absolute().inset_0().size_full().shaped(Form::Mark).object_fit(ObjectFit::Cover).with_fallback(gone);
    // The edge is laid over the picture (what comes later is in front), and takes no room.
    let rim = div().absolute().inset_0().shaped(Form::Mark).edged(design::edge_on(&theme, well));
    let remove = removal.map(|removal| remove_button(removal, format!("{name}-remove"), pencil.map(|pencil| (pencil, format!("{name}-mark"))), theme));
    div()
        .id(id)
        .relative()
        .flex_none()
        .size(px(side))
        .shaped(Form::Chip)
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
/// still on the x. It is in the layout and in the walk of the Tab key all the time and is faded in, over `COME` (100 ms), where the pointer is on the
/// thumbnail or on the box, or the keyboard is on it, and out over the same when it goes (`cards::pointed_fade`, as the buttons under an answer are; `PointedX`
/// says where the pointer is). The disc is a solid fill of a floating tone with the edge of the design, so that it reads over a picture of any colour.
/// The pencil (`pencil`: its way to be pressed and its own name) is the same disc in the bottom right corner, and fades with the x.
fn remove_button(removal: Removal, name: String, pencil: Option<(Removal, String)>, theme: Theme) -> AnyElement {
    let in_words = removal.in_words;
    let button = corner_button(removal, name.clone(), assets::CLOSE, Corner::Hanging, theme);
    let pencil = pencil.map(|(pencil, pencil_name)| (pencil_name.clone(), corner_button(pencil, pencil_name, assets::PENCIL, Corner::Inside, theme)));
    PointedX { name, button, pencil, among: !in_words }.into_any_element()
}

/// Where the box of a button on a thumbnail's corner lies.
#[derive(Clone, Copy)]
enum Corner {
    /// The x: its box reaches `HANG` past the top and right edges.
    Hanging,
    /// The pencil: the disc itself is the box, in the bottom right corner and inside the picture (a box of `controls::HIT` there would hold the middle of a picture of 40).
    Inside,
}

/// One disc on a corner of a thumbnail, with its icon, in the Tab walk (`stop`) and with a press that is its own and not the thumbnail's.
fn corner_button(removal: Removal, name: String, icon: &'static str, corner: Corner, theme: Theme) -> gpui_kit::Stateful<Div> {
    let Removal { stop, take_off, .. } = removal;
    let (fill, over, down) = (design::fill(&theme, Tone::Floating), design::hover(&theme, Tone::Floating), design::pressed(&theme, Tone::Floating));
    let face_group = SharedString::from(format!("{name}-face"));
    let face = div()
        .id(face_group.clone())
        .size(px(REMOVE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Press)
        .bg(fill)
        .edged(design::edge(&theme, Tone::Floating))
        .group_hover(face_group.clone(), move |style| style.bg(over))
        .group_active(face_group.clone(), move |style| style.bg(down))
        .child(glyph(icon, crate::controls::ICON_SMALL, theme.text));
    let button = div()
        .id(SharedString::from(name.clone()))
        .group(face_group)
        .absolute()
        .when(matches!(corner, Corner::Hanging), |button| button.top(px(-HANG)).right(px(-HANG)).size(px(crate::controls::HIT)))
        .when(matches!(corner, Corner::Inside), |button| button.bottom(px(S1 / 2.0)).right(px(S1 / 2.0)).size(px(REMOVE)))
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Round)
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |event: &ClickEvent, window, cx| {
            cx.stop_propagation();
            take_off(event, window, cx);
        })
        .child(face);
    crate::controls::key_stop(button, &stop, name, &theme)
}

/// The x of a thumbnail, faded in with the pointer (`remove_button`). The pointer is on it where it is on the thumbnail or on the box of the x, which reaches past the thumbnail's corner (the
/// part of the box that is past the picture shows the x by itself). A clear layer over the thumbnail reads that at every frame and at every move of the pointer (as `cards::pointer_here` does
/// for a message), so that a thumbnail that was rebuilt, or that took the place of one that was taken off, is never left lit. It takes no press: its hitboxes are normal ones, which everything over
/// or under them keeps hearing through. `name` is the x's own, which also keeps what the pointer is on from one frame to the next.
#[derive(IntoElement)]
struct PointedX {
    name: String,
    button: gpui_kit::Stateful<Div>,
    /// The pencil of the thumbnail, with its own name: it is lit and put out with the x.
    pencil: Option<(String, gpui_kit::Stateful<Div>)>,
    /// Whether the keyboard anywhere in what the thumbnail stands within shows the buttons (a row), or only the keyboard on a button does (the words of the field).
    among: bool,
}

impl RenderOnce for PointedX {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let PointedX { name, button, pencil, among } = self;
        let here = window.use_keyed_state(SharedString::from(format!("{name}-pointed")), cx, |_, _| false);
        let on = *here.read(cx);
        let watch = gpui_kit::canvas(
            |bounds, window, _| {
                // The thumbnail, and the box of the x that reaches `HANG` past its top and right edges.
                let hit = px(crate::controls::HIT);
                let corner = gpui_kit::Bounds::new(gpui_kit::point(bounds.right() + px(HANG) - hit, bounds.top() - px(HANG)), gpui_kit::size(hit, hit));
                (window.insert_hitbox(bounds, gpui_kit::HitboxBehavior::Normal), window.insert_hitbox(corner, gpui_kit::HitboxBehavior::Normal))
            },
            {
                let here = here.clone();
                move |_, (thumb, corner): (gpui_kit::Hitbox, gpui_kit::Hitbox), window, cx| {
                    // At this frame, told once it is drawn, and at every move of the pointer after it.
                    let now = thumb.is_hovered(window) || corner.is_hovered(window);
                    if *here.read(cx) != now {
                        let here = here.clone();
                        window.defer(cx, move |_, cx| put_pointed(&here, now, cx));
                    }
                    window.on_mouse_event(move |_: &gpui_kit::MouseMoveEvent, phase, window, cx| {
                        if phase.bubble() {
                            put_pointed(&here, thumb.is_hovered(window) || corner.is_hovered(window), cx);
                        }
                    });
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let button = named(button, {
            let name = name.clone();
            move || name
        });
        let fade = pointed_fade_with(SharedString::from(format!("{name}-fade")).into(), on, button, among, window, cx);
        let pencil = pencil.map(|(pencil_name, pencil)| {
            let named_as = pencil_name.clone();
            pointed_fade_with(SharedString::from(format!("{pencil_name}-fade")).into(), on, named(pencil, move || named_as), among, window, cx)
        });
        div().absolute().top_0().left_0().size_full().child(watch).child(fade).children(pencil)
    }
}

/// Puts where the pointer is (on the thumbnail or on the box of its x) into what `PointedX` is drawn by, and wakes the view that draws it where that changed.
fn put_pointed(state: &Entity<bool>, now: bool, cx: &mut App) {
    if *state.read(cx) != now {
        state.update(cx, |state, cx| {
            *state = now;
            cx.notify();
        });
    }
}

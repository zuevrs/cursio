//! Pictures in the chat window: the ones a question or a permission is asked with (the strip in the ask card), and the ones an agent
//! writes into its own words (what the Thread's markdown may draw).
//!
//! What is decided is plain functions with tests, and the drawing is thin: how many pictures make one wide box or a row of tiles
//! (`strip_of`), where a picture of a card is drawn from (`source_of`), what a click on it may do (`opens`), and which addresses the
//! Thread's words may draw (`prose_of`). Nothing here fetches from the network: a picture is a file of this computer, or the bytes that
//! came with it.

use super::ask_card::{self, Act, Look, On, Spec};
use super::rich::TOOL_LINE;
use super::*;
use crate::design::{self, Lit, Tone};
use gpui_kit::component::text::{MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast};
use gpui_kit::{Image, ImageFormat, ImageSource, ObjectFit, StyledImage as _, img};
use std::cell::Cell;
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// The most pictures a card draws: what the engine keeps of an ask (`acp::transcript`), and not one more.
pub(super) const MOST: usize = 4;
/// How tall the box of a lone picture is at most, and the tile of a row of them.
pub(super) const ONE_HEIGHT: f32 = 180.0;
pub(super) const TILE_HEIGHT: f32 = 140.0;
/// The most of a file that the Thread's words draw, in bytes.
const PROSE_FILE_MOST: u64 = 10 * 1024 * 1024;
/// The most of a `data:` address that the Thread's words draw, in characters: it is read again in every frame that shows it.
const PROSE_DATA_MOST: usize = 4 * 1024 * 1024;
/// What the Thread draws of a file: the kinds of picture that every platform decodes.
const PICTURE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];
/// How many pictures that came as base64 are kept decoded: a few, since the Thread asks for one in every frame that shows it.
const KEPT_DECODED: usize = 16;

// ---- the strip of a card --------------------------------------------------------------------------------------------------

/// How the well of a card sets its pictures out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Strip {
    /// One picture, as wide as the well and at most `max` points high.
    One { max: f32 },
    /// Two to four pictures side by side, in tiles of one width and at most `max` points high.
    Tiles { count: usize, max: f32 },
}

/// The strip for this many pictures; none for none. More than a card draws are not drawn.
pub(super) fn strip_of(count: usize) -> Option<Strip> {
    match count {
        0 => None,
        1 => Some(Strip::One { max: ONE_HEIGHT }),
        _ => Some(Strip::Tiles { count: count.min(MOST), max: TILE_HEIGHT }),
    }
}

/// Where a picture of a card is drawn from.
#[derive(Debug, PartialEq)]
pub(super) enum Source<'a> {
    /// Its file is on this computer: it is drawn from there, and a click opens it.
    File(PathBuf),
    /// Only its bytes came (the file is on the computer that the session runs on, or is gone): it is drawn from them, and there is
    /// nothing here to open.
    Data(&'a str),
    /// Neither: the words stand in its place.
    Nothing,
}

/// The source of a picture: the file when it is here, else the bytes that came with it.
pub(super) fn source_of(picture: &chat::AskPicture) -> Source<'_> {
    if let Some(path) = crate::links::local_file(&picture.uri) {
        return Source::File(path);
    }
    match &picture.data_uri {
        Some(data) => Source::Data(data),
        None => Source::Nothing,
    }
}

/// The picture that a press on this picture of a card looks at (`PictureViewer`) and that its menu is about (`picture_menu`): its file when
/// that is on this computer, else the bytes that came with it. None for one that has nothing to draw it from, or whose bytes are no image's.
pub(super) fn viewable(picture: &chat::AskPicture) -> Option<ThreadPicture> {
    let words = caption_of(picture).unwrap_or("image");
    match source_of(picture) {
        Source::File(path) => Some(ThreadPicture::file(path, words)),
        Source::Data(uri) => data_parts(uri).and_then(|(format, base64)| data_image(format, base64)).map(|image| ThreadPicture::bytes(image, words)),
        Source::Nothing => None,
    }
}

/// What a picture says of itself under it: its alt text, when it has one worth reading. The engine says `image` for the picture of a
/// permission, which says nothing.
pub(super) fn caption_of(picture: &chat::AskPicture) -> Option<&str> {
    let alt = picture.alt.trim();
    (!alt.is_empty() && !alt.eq_ignore_ascii_case("image")).then_some(alt)
}

/// Whether there is anything to draw a picture from: its file says how big the picture is, or the bytes that came with it are an image's.
/// A file that says nothing of itself (no picture, cut short, a kind the readers do not know) is still tried, in case the window can
/// draw it, but it is not given the room of a picture.
fn is_drawable(picture: &chat::AskPicture) -> bool {
    match source_of(picture) {
        Source::File(path) => file_pixels(&path).is_some(),
        Source::Data(uri) => data_parts(uri).is_some(),
        Source::Nothing => false,
    }
}

/// The words that stand in the place of a picture that cannot be drawn: in the box of its tile (a low one when none of the pictures of
/// the strip can be drawn, and the height of the others in a row where some can), and named for a script.
fn unavailable(name: String, dim: gpui_kit::Hsla) -> AnyElement {
    named(
        div().size_full().flex().items_center().justify_center().text_size(px(THREAD_META)).text_color(dim).child(tr!("Picture unavailable")),
        move || name.clone(),
    )
    .into_any_element()
}

/// What a card keeps besides its pictures and its rows, in points: the room of the card, a head of one or two lines, the foot and the
/// gaps between them. Measured, not worked out from a picture: `window_tests/ask_card_keeps.rs` draws the card of the golden
/// `golden_ask_pictures_one` (a quiet title over a question of one line and a note, one picture with its words, three choices and the row
/// for words of the user's own, a foot of one button) and takes the box of its pictures and the box of its rows from the card's height:
/// 140 points (it was 134 before the card had a title line of its own over the question: 24 for the line and 2 under it, the question 22 where it was 20, the note as it was; the padding is
/// 2 x 12, the gaps between the head, the pictures, the rows and the foot are 3 x 8 and the foot is the pill, 24).
/// This is that, up to the point: a card that is given exactly its room must not scroll for a fraction of
/// one. A question of a second line is 22 points more than this, and the card's own scroll keeps its buttons where they are
/// for them.
pub(super) const CARD_KEEPS: f32 = 140.0;
/// What the well of the pictures keeps of its own: the room round them, and a line for a caption when one of them has words.
const WELL_ROOM: f32 = 16.0;
const CAPTION_ROOM: f32 = 20.0;
/// How many rows of the card a short window keeps in view beside the pictures; the rows are as tall as `ask_card` makes them, with two
/// points between them. A line of a command, and the room of its block, as far as the card shows it.
const ROWS_KEPT: usize = 4;
const ROW_GAP: f32 = 2.0;
/// A line of the card's block of a command: `CODE` (14) on a line of 1.45, which is 20.3, kept up to the point as the number before it was
/// (it was 19 for 18.85 when `CODE` was 13, and 18 when it was 12 and the line 17.4).
const CODE_LINE: f32 = 21.0;
const CODE_ROOM: f32 = 16.0;
/// The least a picture is given of its height: a thumbnail that one page can still be told from another by.
const LEAST_HEIGHT: f32 = 72.0;
/// How tall the boxes are when none of the pictures can be drawn: the words need a line, and a card should not be pushed down by an empty
/// panel of the size a picture would have had.
const UNAVAILABLE_HEIGHT: f32 = 48.0;

/// How tall the pictures of a card are, in points: as tall as `most` allows, and less where the card has so little room (`room`, what
/// `room_of` says of the window) that its rows would be pushed out of view by them. What the card keeps in view is `kept` (`kept_of`); the
/// pictures are given the rest, and never less than a thumbnail: a window that is shorter than that scrolls the card, and its buttons stay.
pub(super) fn height_in(most: f32, room: f32, kept: f32, caption: bool) -> f32 {
    let well = WELL_ROOM + if caption { CAPTION_ROOM } else { 0.0 };
    (room - CARD_KEEPS - well - kept).clamp(LEAST_HEIGHT, most)
}

/// What the rest of a card needs in view next to its pictures, for this many rows and lines of a command: up to four of the rows, and the
/// block of the command as far as the card shows it.
pub(super) fn kept(rows: usize, code_lines: usize) -> f32 {
    let rows = rows.min(ROWS_KEPT);
    let rows = if rows == 0 { 0.0 } else { rows as f32 * ask_card::ROW_HEIGHT + (rows - 1) as f32 * ROW_GAP };
    let code = if code_lines == 0 { 0.0 } else { code_lines.min(ask_card::CODE_LINES + 1) as f32 * CODE_LINE * crate::code_look::share() + CODE_ROOM };
    rows + code
}

/// `kept` for a card: its rows, with the one for words of the user's own, and the lines of its command.
fn kept_of(spec: &Spec) -> f32 {
    kept(spec.rows.len() + usize::from(spec.other.is_some()), spec.code.len())
}

/// One picture of the strip: a box of `height` points, as wide as its share, with the picture in it as large as it goes (the box has a
/// size of its own, and not the picture's: the picture is fitted into it), and under it, quiet, what the agent called it. The whole box is
/// one button that looks at the picture (`PictureViewer`) when there is a picture to look at, and its right button is the picture's menu.
fn tile(id: u64, at: usize, picture: &chat::AskPicture, height: f32, theme: Theme, on: &On) -> AnyElement {
    let dim = dim(theme);
    let (name, words) = (format!("chat-ask-{id}-pic-{at}"), format!("chat-ask-{id}-pic-{at}-unavailable"));
    let drawn = match source_of(picture) {
        Source::File(path) => Some(crate::picture_cache::source(path)),
        Source::Data(uri) => data_parts(uri).and_then(|(format, base64)| data_image(format, base64)).map(|image| crate::picture_cache::source_of_bytes(&image)),
        Source::Nothing => None,
    };
    // Whether the picture turned out not to be one (the words stand in its place): such a tile has no menu.
    let failed = Rc::new(Cell::new(false));
    let content = match drawn {
        Some(source) => {
            let (words, failed) = (words.clone(), failed.clone());
            laid_over(source, move || {
                failed.set(true);
                unavailable(words.clone(), dim)
            })
        }
        None => unavailable(words, dim),
    };
    let on = on.clone();
    let frame = div()
        .id(("ask-pic", id as usize * 8 + at))
        .w_full()
        .h(px(height))
        .flex_none()
        .overflow_hidden()
        .shaped(Form::Chip)
        .when(viewable(picture).is_some(), |this| {
            let (on_menu, failed) = (on.clone(), failed.clone());
            this.cursor_pointer()
                .lit_shaped(&theme, Lit::Row)
                .tooltip(widgets::tip(tr!("Open the picture"), None, None, theme))
                .on_click(move |_: &ClickEvent, window, cx| on(Act::OpenPicture(at), window, cx))
                // The menu of the picture opens where the right button is let go (`picture_menu`), but not for a picture that was not drawn.
                .on_mouse_up(gpui_kit::MouseButton::Right, move |event: &gpui_kit::MouseUpEvent, window, cx| {
                    if !failed.get() {
                        cx.stop_propagation();
                        on_menu(Act::PictureMenu(at, f32::from(event.position.x).round() as i32, f32::from(event.position.y).round() as i32), window, cx);
                    }
                })
        })
        .child(content);
    let caption = caption_of(picture).map(|alt| {
        div().w_full().truncate().text_center().text_size(px(THREAD_META)).line_height(relative(1.4)).text_color(dim).child(SharedString::from(alt.to_string()))
    });
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(design::XS))
        .child(named(frame, move || name.clone()))
        .children(caption)
        .into_any_element()
}

/// The well of pictures of a card, or nothing for a card with none. It is the card's own and not part of its rows, which the pager fades
/// from one question to the next: a picture stays where it is while the rows come.
pub(super) fn strip(spec: &Spec, look: &Look<'_>) -> Option<AnyElement> {
    let layout = strip_of(spec.pictures.len())?;
    let (count, most) = match layout {
        Strip::One { max } => (1, max),
        Strip::Tiles { count, max } => (count, max),
    };
    let (theme, id) = (look.theme, spec.id);
    let caption = spec.pictures.iter().take(count).any(|picture| caption_of(picture).is_some());
    let drawable = spec.pictures.iter().take(count).any(is_drawable);
    let height = if drawable { height_in(most, look.room, kept_of(spec), caption) } else { UNAVAILABLE_HEIGHT };
    let tiles = spec.pictures.iter().take(count).enumerate().map(|(at, picture)| tile(id, at, picture, height, theme, &look.on));
    let well = div().w_full().flex().items_start().gap(px(design::SM)).p(px(design::SM)).shaped(Form::Card).tone(&theme, Tone::Sunken).children(tiles);
    Some(named(well, move || format!("chat-ask-{id}-pictures")).into_any_element())
}

// ---- the Thread's own pictures --------------------------------------------------------------------------------------------

/// What the Thread's words do with the address of a picture.
#[derive(Debug, PartialEq)]
pub(super) enum Prose<'a> {
    /// A file of this computer that is a picture: drawn from where it is.
    File(PathBuf),
    /// A picture that is in the address: its kind, and its bytes in base64.
    Data(ImageFormat, &'a str),
    /// Anything else: not fetched, not read, not drawn.
    Refused,
}

/// The kind and the base64 of what a `data:image/...;base64,...` address holds. A drawing (`svg`) is not taken: it can name files of its own.
fn data_parts(url: &str) -> Option<(ImageFormat, &str)> {
    let url = url.trim_start();
    let rest = url.get(..5).filter(|scheme| scheme.eq_ignore_ascii_case("data:")).map(|_| &url[5..])?;
    let (head, body) = rest.split_once(',')?;
    let mut parts = head.split(';');
    let mime = parts.next()?.trim().to_ascii_lowercase();
    if !mime.starts_with("image/") || !parts.any(|part| part.trim().eq_ignore_ascii_case("base64")) {
        return None;
    }
    let format = ImageFormat::from_mime_type(&mime).filter(|format| !matches!(format, ImageFormat::Svg))?;
    (!body.is_empty()).then_some((format, body))
}

/// The picture that a base64 body holds, decoded once and kept for a while: the Thread asks for a picture in every frame that shows it,
/// and GPUI draws what it has already decoded for the same bytes. None for one whose header says more than is decoded (`picture_cache::MOST_HEADER_SIDE`), which is kept as none, so that it is not read again in every frame.
pub(super) fn data_image(format: ImageFormat, base64: &str) -> Option<Arc<Image>> {
    static KEPT: std::sync::Mutex<Vec<(u64, Option<Arc<Image>>)>> = std::sync::Mutex::new(Vec::new());
    let key = {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        std::mem::discriminant(&format).hash(&mut hasher);
        base64.hash(&mut hasher);
        hasher.finish()
    };
    if let Some((_, image)) = KEPT.lock().ok()?.iter().find(|(kept, _)| *kept == key) {
        return image.clone();
    }
    let bytes = crate::term_images::decode_base64(base64.as_bytes())?;
    let image = (!crate::picture_cache::bytes_are_too_big(&bytes)).then(|| Arc::new(Image::from_bytes(format, bytes)));
    let mut kept = KEPT.lock().ok()?;
    kept.insert(0, (key, image.clone()));
    kept.truncate(KEPT_DECODED);
    image
}

/// Which addresses the Thread draws: a `file:` address of a file that is here, a regular file of at most 10 MiB with the name of a
/// picture, and a `data:image/...;base64,` address. Anything else (`http`, `https`, a path that names no `file:`, a file that is not
/// there or is not a picture) is refused, so that an agent's words never make this computer fetch something.
pub(super) fn prose_of(url: &str) -> Prose<'_> {
    if let Some((format, base64)) = data_parts(url) {
        return if base64.len() <= PROSE_DATA_MOST { Prose::Data(format, base64) } else { Prose::Refused };
    }
    let Some(path) = crate::links::local_file(url) else { return Prose::Refused };
    let named_like_a_picture = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| PICTURE_EXTENSIONS.iter().any(|known| extension.eq_ignore_ascii_case(known)));
    // The disk is asked only about a file that has the name of a picture.
    if named_like_a_picture && is_small_file(&path) { Prose::File(path) } else { Prose::Refused }
}

/// Whether `path` is a regular file of at most `PROSE_FILE_MOST` bytes, as the disk says it within a blink (`stuck_disk`): the Thread asks it at every frame that draws the picture, and a file on a mount that does not
/// answer must not hold a frame. Where the disk has not answered the file is what it was when its picture was last read (`file_pixels` keeps its length), and a file that was never read is not known to be one.
fn is_small_file(path: &Path) -> bool {
    let asked = path.to_path_buf();
    match crate::stuck_disk::looked_in("picture", path, move || std::fs::metadata(&asked).is_ok_and(|meta| meta.is_file() && meta.len() <= PROSE_FILE_MOST)) {
        Some(small) => small,
        None => last_read_of(path).is_some_and(|(len, _)| len <= PROSE_FILE_MOST),
    }
}

/// The name of the block that the Thread's markdown is given for a picture of its own (`TextView::markdown_block_renderer`).
pub(super) const BLOCK: &str = "cursio-picture";
/// How tall a picture in the Thread's words is, at most, in points.
const PROSE_HEIGHT: f32 = 360.0;

/// How much of the head of a file is read to learn the size of its picture: a JPEG keeps its size after its metadata, which is
/// seldom more than a few tens of kilobytes.
const HEAD_READ: u64 = 256 * 1024;
/// How many files have their size kept: the Thread asks for it in every frame that shows a picture.
const KEPT_SIZES: usize = 32;

/// How big a picture is, in pixels, read from the head of its bytes without decoding it: PNG, GIF, BMP, JPEG and WebP (`term_images::image_dimensions`, the one reader of
/// the head of a WebP; the browser's reader of a JPEG is asked as well). Nothing for anything else, or for a head that is cut short.
pub(super) fn pixels_of(bytes: &[u8]) -> Option<(u32, u32)> {
    crate::term_images::image_dimensions(bytes).or_else(|| crate::browser::stream::jpeg_size(bytes))
}

/// What was kept of the file of a picture when its head was last read: where it is, how long it was and when it was written (its stamp), and how big its picture is.
type Kept = (PathBuf, u64, Option<std::time::SystemTime>, Option<(u32, u32)>);
static KEPT: std::sync::Mutex<Vec<Kept>> = std::sync::Mutex::new(Vec::new());

/// How long the file at `path` was when its head was last read, and how big its picture was then (none for a file that is no picture): all that is shown of a file whose disk does not answer.
fn last_read_of(path: &Path) -> Option<(u64, Option<(u32, u32)>)> {
    KEPT.lock().ok()?.iter().find(|(kept, ..)| kept == path).map(|(_, len, _, size)| (*len, *size))
}

/// How big the picture in a file is, in pixels, read from the head of the file and kept with what the file was then (its length and
/// when it was written), so that a file written over is read again and one that was not is not read in every frame. A file that is no
/// picture is kept as none. The file is looked at on a thread of the disk's own and waited for a blink (`stuck_disk`), at every frame that
/// draws its picture: where the disk does not answer in that time the size is what was kept, whatever the file is now, and none for a file that was never read.
pub(super) fn file_pixels(path: &Path) -> Option<(u32, u32)> {
    let asked = path.to_path_buf();
    match crate::stuck_disk::looked_in("picture", path, move || read_pixels(&asked)) {
        Some(size) => size,
        None => last_read_of(path).and_then(|(_, size)| size),
    }
}

/// `file_pixels` as the disk answers it: the file is looked at, and its head is read only when it is not the one that was kept. It runs on the disk's own thread, and so is what a question that is
/// already on that thread asks (`file_pixels` would ask the same place a second time, which `stuck_disk` answers with none).
pub(super) fn read_pixels(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read as _;
    let meta = std::fs::metadata(path).ok()?;
    // A pipe or a device is not read: opening one may never return.
    if !meta.is_file() {
        return None;
    }
    let (len, written) = (meta.len(), meta.modified().ok());
    if let Some((.., size)) = KEPT.lock().ok()?.iter().find(|(kept, kept_len, kept_written, _)| kept == path && *kept_len == len && *kept_written == written) {
        return *size;
    }
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(HEAD_READ).read_to_end(&mut head).ok()?;
    let size = pixels_of(&head);
    let mut kept = KEPT.lock().ok()?;
    kept.retain(|(kept, ..)| kept != path);
    kept.insert(0, (path.to_path_buf(), len, written, size));
    kept.truncate(KEPT_SIZES);
    size
}

/// The box of a picture of the Thread, from its pixels: the width it is drawn at, in points, and its proportions. A point is a pixel
/// and a picture is not drawn larger than it is; one taller than 360 points is scaled down to that, its width with it. The column cuts
/// the width again where it is narrower, and the proportions bring the height with it: the box is the picture's, with no band round it.
pub(super) fn prose_box((width, height): (u32, u32)) -> (f32, f32) {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    ((width * (PROSE_HEIGHT / height).min(1.0)).max(1.0), width / height)
}

/// A picture laid over the box it is in (placed absolutely, at the box's own size) and fitted into it with `Contain`; `words` stand in
/// for one that turns out not to be a picture. In the flow of its box, a picture is given at least its width over its aspect ratio of
/// height, whatever size the box says (Taffy's rule for a leaf that has a ratio): a picture that is wider than its box was laid out as
/// high as that, a 241-wide box of 136 points was 180 high, and what did not fit was cut off at the bottom and not fitted. Laid over the
/// box, it has the box's size to the point.
pub(super) fn laid_over(source: ImageSource, words: impl Fn() -> AnyElement + 'static) -> AnyElement {
    img(source).absolute().top_0().left_0().size_full().shaped(Form::Chip).object_fit(ObjectFit::Contain).with_fallback(words).into_any_element()
}

/// What the parser keeps of a paragraph that is only a picture, for the renderer.
struct Block {
    held: Held,
}

/// What the picture of a block is drawn from.
enum Held {
    /// The address of a file: it is looked at again in every frame that draws it, for the file may be written after the words that name it.
    File(String),
    /// The picture of a `data:` address, decoded once when the words were parsed and not in every frame.
    Data(Arc<Image>),
    /// A picture that is on the web: not fetched, so its words and its place stand where it would (`remote_words`).
    Remote(String),
    /// A `data:` address whose header says a picture that is not decoded (`picture_cache::MOST_HEADER_SIDE`): its words stand where it would.
    Refused,
}

/// Whether an address begins with this scheme, in whatever case.
fn is_scheme(url: &str, scheme: &str) -> bool {
    url.get(..scheme.len()).is_some_and(|head| head.eq_ignore_ascii_case(scheme))
}

/// Whether an address is one on the web, which the Thread never fetches from.
fn is_remote(url: &str) -> bool {
    is_scheme(url, "http:") || is_scheme(url, "https:")
}

/// The words and the address of the picture that a paragraph is made of, when that is all it is, and the address is one that the Thread
/// may draw from (`file:` or `data:`) or one that it can only name (`http` and `https`: nothing is fetched, so its words stand where it would, `Held::Remote`).
/// A picture in the middle of a line is not a block: one at a `file:` or `data:` address there is left to the library, which draws it as it did, and one on
/// the web is the plugin's (`RemoteInline`), which sets its words in the line.
fn picture_in(node: &markdown_ast::Node) -> Option<(&str, &str)> {
    let markdown_ast::Node::Paragraph(paragraph) = node else { return None };
    let [markdown_ast::Node::Image(image)] = paragraph.children.as_slice() else { return None };
    let url = image.url.trim_start();
    (is_scheme(url, "file:") || is_scheme(url, "data:") || is_remote(url)).then_some((image.alt.as_str(), url))
}

/// What a block is drawn from, decided when the words are parsed: a `data:` address is decoded now, and a `file:` one is kept to be looked
/// at when it is drawn. A `data:` address that is no picture, or too long, is none.
fn held_of(url: &str) -> Option<Held> {
    if data_parts(url).is_some() {
        let Prose::Data(format, base64) = prose_of(url) else { return None };
        let bytes = crate::term_images::decode_base64(base64.as_bytes())?;
        if crate::picture_cache::bytes_are_too_big(&bytes) {
            return Some(Held::Refused);
        }
        return Some(Held::Data(Arc::new(Image::from_bytes(format, bytes))));
    }
    if is_remote(url) {
        return Some(Held::Remote(url.trim().to_string()));
    }
    is_scheme(url, "file:").then(|| Held::File(url.to_string()))
}

/// The parser of the Thread's markdown for a paragraph that is only a picture (`TextView::markdown_block_parser`). Every other paragraph,
/// and every other kind of block, is not its business.
pub(super) fn parse_block(node: &markdown_ast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
    let (alt, url) = picture_in(node)?;
    let held = held_of(url)?;
    Some(MarkdownNode::new(BLOCK, Block { held }).text(alt.to_string()).markdown(cx.node_source(node).unwrap_or_default().to_string()))
}

/// The block of a picture in the Thread's words (`TextView::markdown_block_renderer`): its own size, at most 360 points high and no wider
/// than the column, in its own proportions. A file that is not there any more, or is no picture that the Thread draws, is quiet words.
pub(super) fn block(node: &MarkdownNode, theme: Theme, door: &WeakEntity<ChatView>) -> AnyElement {
    // The words are drawn by a Markdown view that is a view inside the Thread's own, so the cache cannot tell from the view that draws a picture which Thread it is for: it is told here, and the picture is
    // given back when the Thread has left it behind and kept while the Thread's last frame draws it.
    let thread = door.entity_id();
    let drawn = node.data::<Block>().and_then(|block| match &block.held {
        Held::File(url) => match prose_of(url) {
            Prose::File(path) => {
                let pixels = file_pixels(&path);
                // Held at the size of its box: a Thread of many pictures holds what they show, not what their files are.
                let source = match pixels {
                    Some(pixels) => {
                        let (width, ratio) = prose_box(pixels);
                        crate::picture_cache::source_fitted_in(thread, path.clone(), (width, width / ratio))
                    }
                    None => crate::picture_cache::source_in(thread, path.clone()),
                };
                Some((source, pixels, ThreadPicture::file(path, node.as_text())))
            }
            _ => None,
        },
        Held::Data(image) => Some((crate::picture_cache::source_of_bytes(image), pixels_of(&image.bytes), ThreadPicture::bytes(image.clone(), node.as_text()))),
        Held::Remote(_) | Held::Refused => None,
    });
    // The name that a script knows it by comes from the words of the picture: where it stands in the Thread's text is where it stands in a
    // row of its own once a long message is cut into rows (`row_blocks`), the same for every picture of the message.
    let at = node.source_range().map_or(0, |range| range.start);
    let name = crate::probe::slug(node.as_text(), || at.to_string());
    if let Some(Held::Remote(url)) = node.data::<Block>().map(|block| &block.held) {
        return remote_words(node.as_text(), url, theme, format!("chat-said-picture-{name}-remote"), door);
    }
    let (picture_name, words_name) = (format!("chat-said-picture-{name}"), format!("chat-said-picture-{name}-unavailable"));
    // Whether the picture turned out not to be one (the words stand in its place): a picture like that has no menu and no viewer.
    let failed = Rc::new(Cell::new(false));
    let words = {
        let failed = failed.clone();
        move || {
            failed.set(true);
            let words_name = words_name.clone();
            named(div().text_size(px(THREAD_META)).text_color(dim(theme)).child(tr!("Picture unavailable")), move || words_name).into_any_element()
        }
    };
    match drawn {
        // Its size is known: a box of its proportions, as wide as it is and no wider than the column, with the picture laid over it. Only
        // the width is asked of the layout, and the height follows from the proportions, also where the column is narrower than the picture.
        Some((source, Some(pixels), picture)) => {
            let (width, ratio) = prose_box(pixels);
            let frame = div().w(px(width)).max_w(relative(1.0)).aspect_ratio(ratio).child(laid_over(source, words));
            named(hands(frame, picture, door, &failed), move || picture_name).into_any_element()
        }
        // Its size is not known (a head that none of the readers knows): the picture sets its own size, cut to the column and to 360 points
        // from either side. That is right where one of the two cuts, and leaves a band over and under one that is wider than the column.
        Some((source, None, picture)) => {
            let frame = div().w_full().flex().child(
                img(source).max_h(px(PROSE_HEIGHT)).max_w(relative(1.0)).shaped(Form::Chip).object_fit(ObjectFit::Contain).with_fallback(words),
            );
            named(hands(frame, picture, door, &failed), move || picture_name).into_any_element()
        }
        None => words(),
    }
}

/// How many letters of the words of a picture on the web its line holds: it gives way at its end anyway, and this keeps what is laid out small.
const REMOTE_WORDS_MOST: usize = 160;

/// What the Thread shows of a picture that is on the web. Nothing is fetched, since an agent's words never make this
/// computer ask for anything, so the words of the picture stand where it would, with the place it is at in the quiet ink, in one line that gives way at its
/// end; a press opens the address as every link does. It was an empty gap that said nothing of what had been there.
fn remote_words(alt: &str, url: &str, theme: Theme, name: String, door: &WeakEntity<ChatView>) -> AnyElement {
    let place = crate::chat_tools::page(url, &[]).map_or_else(|| url.to_string(), |page| format!("{}{}", page.host, page.path));
    let called = alt_words(alt).unwrap_or_else(|| tr!("Picture").to_string());
    let (address, door) = (url.to_string(), door.clone());
    let line = div()
        .id(SharedString::from(name.clone()))
        .w_full()
        .min_w_0()
        .min_h(px(TOOL_LINE))
        .line_height(px(TOOL_LINE))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .overflow_hidden()
        .cursor_pointer()
        .text_size(px(THREAD_ROW))
        .child(div().min_w_0().max_w(px(REMOTE_WORDS_WIDTH)).truncate().text_color(theme.text).child(SharedString::from(called)))
        .child(div().min_w_0().flex_1().truncate().text_color(dim(theme)).child(SharedString::from(place)))
        .on_click(move |_: &ClickEvent, _, cx| view_links::follow(&door, &address, cx));
    named(line, move || name).into_any_element()
}

/// The widest that the words of a picture on the web stand, in points, in a line of their own (`remote_words`) or in a sentence (`RemoteInline`).
const REMOTE_WORDS_WIDTH: f32 = 420.0;

/// What a person called a picture, set in one line: runs of blanks made one, the end cut at `REMOTE_WORDS_MOST` letters (`graphemes::head`). None when it was called nothing.
fn alt_words(alt: &str) -> Option<String> {
    let called = alt.split_whitespace().collect::<Vec<_>>().join(" ");
    (!called.is_empty()).then(|| crate::graphemes::head(&called, REMOTE_WORDS_MOST).to_string())
}

/// The last part of an address on the web, for a picture that was called nothing: the last name in its path (`arch.png` of `https://example.com/docs/arch.png?v=2`), or
/// its host where the path names nothing, and never the login that may stand before the host.
fn address_tail(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    path.rsplit('/').find(|part| !part.is_empty()).unwrap_or_else(|| host.rsplit('@').next().unwrap_or(host))
}

/// The words that stand in a sentence where a picture on the web would: what it was called, or else the last part of its address (`address_tail`), cut as
/// `remote_words` cuts. Never nothing: one with no name and no address to read a name from is `Picture`, so a sentence is never left with an empty stretch.
fn sentence_words(alt: &str, url: &str) -> String {
    alt_words(alt).or_else(|| alt_words(address_tail(url))).unwrap_or_else(|| tr!("Picture").to_string())
}

/// The words for a node of the Markdown that is a picture at an `http` or `https` address, none for any other node (a picture at a `file:` or `data:` address, a link, a word).
fn inline_words_of(node: &markdown_ast::Node) -> Option<String> {
    let markdown_ast::Node::Image(image) = node else { return None };
    let url = image.url.trim();
    is_remote(url).then(|| sentence_words(&image.alt, url))
}

/// The name of the node that stands for a picture on the web in the middle of a sentence.
const INLINE: &str = "cursio-picture-inline";

/// What the plugin below holds of a node: the words that stand for its picture.
struct InlineWords(String);

/// A picture on the web in the middle of a sentence, as the library's inline plugin (`MarkdownExtensions::plugin`). The library asks every plugin about each inline node
/// before it makes its own of an image, and its own is a box that waits for a fetch that never comes: the sentence had an empty stretch in it (`picture_in` mends only a
/// picture that is alone in its paragraph). The plugin claims such a picture and the library sets it as ONE object of the line, drawn as its words in the quiet ink, at
/// most `REMOTE_WORDS_WIDTH` wide. A press on it does nothing of its own: a link round the picture still opens its address, as it always did. The node's text is left to
/// the library, which fills it with what was written (`![alt](address)`), so a selection that takes it copies the writer's own text and never the words that stand in its
/// place; a screen reader is told the words. A picture at a `file:` or `data:` address is not its business.
pub(super) struct RemoteInline {
    pub theme: Theme,
}

impl MarkdownPlugin for RemoteInline {
    fn name(&self) -> &str {
        INLINE
    }

    fn parse(&self, node: &markdown_ast::Node, _cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let words = inline_words_of(node)?;
        Some(MarkdownNode::new(INLINE, InlineWords(words.clone())).accessibility_label(words))
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let words = node.data::<InlineWords>().map(|held| held.0.clone()).unwrap_or_default();
        // The name that a script knows it by comes from its words, as a picture of its own has it (`block`); words that make no slug are named by where they stand.
        let at = node.source_range().map_or(0, |range| range.start);
        let name = crate::probe::slug(&words, || at.to_string());
        named(div().max_w(px(REMOTE_WORDS_WIDTH)).truncate().text_color(dim(self.theme)).child(SharedString::from(words)), move || format!("chat-said-picture-{name}-inline"))
    }
}

/// What a picture of the Thread's words does with a person's hands: the menu of the picture where the right button is let go
/// (`picture_menu::handed`) and the viewer at a double click (`picture_menu::looked_at`).
fn hands(frame: Div, picture: ThreadPicture, door: &WeakEntity<ChatView>, failed: &Rc<Cell<bool>>) -> Div {
    picture_menu::looked_at(picture_menu::handed(frame, picture.clone(), door, failed), picture, door, failed)
}

// ---- the pictures of a tool's row ---------------------------------------------------------------------------------------------

/// How tall a picture in the card of a tool's row is at most, in points: a thumbnail of what the agent saw, and a press on it shows the
/// file. The Thread's own pictures (`PROSE_HEIGHT`) are the ones that are made to be read.
const TOOL_HEIGHT: f32 = 200.0;
/// The proportions that the box of a thumbnail keeps at most, its width over its height: a strip of 2 by 1000 pixels is a thin box with
/// the picture fitted into it, and not a box of twelve thousand points.
const TOOL_SHAPE: (f32, f32) = (0.25, 8.0);

/// The address of the picture that a line of a tool's card is, when that is all the line is: how a picture that a tool sent comes into
/// its card (`![image](file:///...)`, written by `acp::transcript::picture_text`). Words round it, any other kind of address and a line
/// that only looks like one are words, and stay lines of the card. The rule is `chat::picture_address`, which the tail of a running
/// command asks too, so that a line that the card draws as a picture is not also told as text under it (fix197, b825).
pub(super) fn picture_line(line: &str) -> Option<&str> {
    crate::chat::picture_address(line)
}

/// The lines of a tool's card, as its pictures (their addresses) and its words, each in the order they came. Only a line of what the tool
/// printed can be a picture.
pub(super) fn split_pictures(lines: &[Detail]) -> (Vec<&str>, Vec<Detail>) {
    let (mut pictures, mut words) = (Vec::new(), Vec::new());
    for line in lines {
        match line {
            Detail::Output(text) => match picture_line(text) {
                Some(url) => pictures.push(url),
                None => words.push(line.clone()),
            },
            other => words.push(other.clone()),
        }
    }
    (pictures, words)
}

/// Whether a line of a tool's card is a picture: the row that has one is open at rest, since what the agent saw is what its row is for.
pub(super) fn carries(lines: &[Detail]) -> bool {
    lines.iter().any(|line| matches!(line, Detail::Output(text) if picture_line(text).is_some()))
}

/// The box of a thumbnail, from its pixels: the width it is drawn at, in points, and its proportions. A point is a pixel and a picture
/// is not drawn larger than it is; one taller than `TOOL_HEIGHT` is scaled down to that, its width with it, and one smaller than a hand
/// (`controls::HIT`) is given a hand, to be pressed on. The column cuts the width again where it is narrower, and the proportions bring
/// the height with it.
pub(super) fn tool_box((width, height): (u32, u32)) -> (f32, f32) {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let high = (height * (TOOL_HEIGHT / height).min(1.0)).max(crate::controls::HIT);
    let shape = (width / height).clamp(TOOL_SHAPE.0, TOOL_SHAPE.1);
    (high * shape, shape)
}

/// What stands where a picture of a tool's card cannot be drawn: one quiet line, named for a script.
fn tool_unavailable(name: String, theme: Theme) -> AnyElement {
    tool_said(name, tr!("Picture unavailable"), theme)
}

/// One quiet line where a picture of a tool's card is not drawn, with the words that say why (and none of where the file is).
fn tool_said(name: String, words: &'static str, theme: Theme) -> AnyElement {
    named(div().text_size(px(THREAD_META)).text_color(dim(theme)).child(words), move || name.clone()).into_any_element()
}

/// One picture of a tool's card as a thumbnail: a box of its proportions with the picture laid over it, and a press on it looks at the
/// picture (`PictureViewer`; the line `Open in default app` of its menu is what the press used to do), as a picture of a card does. The
/// picture is a file that the engine kept on the computer the agent runs on: where that is not this one, or the file has been cleaned
/// away, or it is no picture that the Thread draws, one quiet line stands in its place and the address is not said.
pub(super) fn tool_thumb(uri: &str, ix: usize, at: usize, theme: Theme, door: &WeakEntity<ChatView>) -> AnyElement {
    let Prose::File(path) = prose_of(uri) else { return tool_unavailable(format!("chat-toolpic-{ix}-{at}-unavailable"), theme) };
    tool_thumb_file(path, ix, at, theme, door)
}

/// `tool_thumb` of a file that the caller has already judged: the address of a card (`prose_of`) or the name in the title of a read (`read`).
fn tool_thumb_file(path: PathBuf, ix: usize, at: usize, theme: Theme, door: &WeakEntity<ChatView>) -> AnyElement {
    let (name, gone) = (format!("chat-toolpic-{ix}-{at}"), format!("chat-toolpic-{ix}-{at}-unavailable"));
    let Some(pixels) = file_pixels(&path) else { return tool_unavailable(gone, theme) };
    let (width, ratio) = tool_box(pixels);
    let (failed, held) = (Rc::new(Cell::new(false)), ThreadPicture::file(path.clone(), ""));
    let (pressed, press_failed, press_door) = (held.clone(), failed.clone(), door.clone());
    let fell = failed.clone();
    let frame = div()
        .id(("tool-picture", ix * MOST + at))
        .w(px(width))
        .max_w(relative(1.0))
        .aspect_ratio(ratio)
        .flex_none()
        .shaped(Form::Mark)
        .overflow_hidden()
        .cursor_pointer()
        .tooltip(widgets::tip(tr!("Open the picture"), None, None, theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            if !press_failed.get() {
                press_door.update(cx, |this, cx| this.view_picture(pressed.clone(), cx)).ok();
            }
        })
        .child(laid_over(crate::picture_cache::source_fitted(path, (width, width / ratio)), move || {
            fell.set(true);
            tool_unavailable(gone.clone(), theme)
        }));
    named(picture_menu::handed(frame, held, door, &failed), move || name.clone()).into_any_element()
}

/// The pictures of a tool's card, as thumbnails side by side where the column has room for them, in the inset of the lines above them.
/// A card draws four at most, as a question does (`MOST`).
pub(super) fn tool_pictures(addresses: &[&str], ix: usize, theme: Theme, after_words: bool, door: &WeakEntity<ChatView>) -> Div {
    let thumbs = addresses.iter().take(MOST).enumerate().map(|(at, uri)| tool_thumb(uri, ix, at, theme, door));
    // Under the last line of words a picture keeps a gap of its own (it touched the line, seen in the first picture of the row); with no words
    // the room that the card keeps above its lines is the gap.
    let above = if after_words { S2 } else { 0.0 };
    div().w_full().flex().flex_wrap().items_start().gap(px(S2)).px(px(S3)).pt(px(above)).pb(px(S1)).children(thumbs)
}

// The pictures that the title of a read names (`build227`, L3).
mod read;
pub(super) use read::{names_in, read_pictures};
#[cfg(test)]
mod hostile_fourth_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::picture_menu::Of;

    /// A folder of the test's own, empty; it goes when the test's thread ends, a pass or a failed assert alike.
    fn scratch(name: &str) -> PathBuf {
        crate::testkit::scratch::fresh(&format!("pictures-{name}"))
    }

    /// A real picture of one pixel, written to `dir/name`; the address of it is returned.
    fn picture_file(dir: &Path, name: &str) -> (PathBuf, String) {
        let path = dir.join(name);
        std::fs::write(&path, crate::region::placeholder()).unwrap();
        let uri = crate::testkit::file_address(&path);
        (path, uri)
    }

    fn picture(uri: &str, data: Option<&str>) -> chat::AskPicture {
        chat::AskPicture { alt: "A picture".into(), uri: uri.into(), data_uri: data.map(str::to_string) }
    }

    #[test]
    fn one_picture_is_one_box_and_two_to_four_are_a_row_of_equal_tiles() {
        assert_eq!(strip_of(0), None, "no pictures, no strip");
        assert_eq!(strip_of(1), Some(Strip::One { max: 180.0 }));
        for count in 2..=4 {
            assert_eq!(strip_of(count), Some(Strip::Tiles { count, max: 140.0 }), "{count} pictures are a row of tiles");
        }
        // The engine keeps four; a fifth that would come is not drawn.
        assert_eq!(strip_of(5), Some(Strip::Tiles { count: 4, max: 140.0 }));
        assert_eq!(strip_of(40), Some(Strip::Tiles { count: 4, max: 140.0 }));
    }

    #[test]
    fn the_pictures_are_as_tall_as_their_strip_allows_and_less_where_a_short_window_would_push_the_rows_out_of_the_card() {
        // What is kept in view: none for a card of nothing, three rows with the points between them, never more than four rows, and a
        // block of a command as far as the card shows it.
        assert_eq!(kept(0, 0), 0.0);
        assert_eq!(kept(3, 0), 3.0 * ask_card::ROW_HEIGHT + 4.0);
        assert_eq!(kept(4, 0), kept(40, 0), "a card with more rows keeps four in view, and the rest scroll");
        assert_eq!(kept(0, 2), 2.0 * CODE_LINE + CODE_ROOM);
        assert_eq!(kept(0, 500), kept(0, ask_card::CODE_LINES + 1), "the block is cut where the card cuts it");
        // A tall window gives a lone picture its 180 points and a tile its 140, whatever the rows are.
        assert_eq!(height_in(180.0, 560.0, kept(3, 0), true), 180.0);
        assert_eq!(height_in(140.0, 560.0, kept(6, 0), true), 140.0);
        // A window of 700 points (a card of 450) keeps three rows whole and gives the picture what is left of the card. MENDED to the new fact (build315: the rows of the Thread's
        // cards are 26 high and not 32; and again for the card with tiles and bands: its rows are 30 high and it keeps 140): three rows leave 180 points, so a lone picture has all of
        // its 180, and it is the fourth row that takes some of it (148 are left).
        let at_700 = height_in(180.0, 450.0, kept(3, 0), true);
        assert_eq!(at_700, 180.0, "three rows leave a lone picture all of its height: {at_700}");
        let with_four = height_in(180.0, 450.0, kept(4, 0), true);
        assert!(with_four > 140.0 && with_four < 180.0, "four rows leave it most of it, and not all: {with_four}");
        assert_eq!(
            height_in(400.0, 450.0, kept(3, 0), false) - height_in(400.0, 450.0, kept(3, 0), true),
            CAPTION_ROOM,
            "a caption takes its line from the picture"
        );
        // The more rows there are, the less is left for the picture, down to four rows.
        assert!(with_four < at_700);
        assert_eq!(height_in(180.0, 450.0, kept(5, 0), true), height_in(180.0, 450.0, kept(9, 0), true));
        // A window of 600 (a card of 350) with a full list: a thumbnail, and the card scrolls, with its buttons where they are.
        assert_eq!(height_in(180.0, 350.0, kept(6, 0), true), LEAST_HEIGHT);
        assert_eq!(height_in(140.0, 0.0, kept(6, 0), true), LEAST_HEIGHT, "a window with no room at all still gives a thumbnail");
        // And a command takes its place before the picture does: a block of six lines is room that the picture has not.
        let with_a_command = height_in(180.0, 450.0, kept(0, 6), true);
        assert!(with_a_command < height_in(180.0, 450.0, kept(0, 0), true));
        assert_eq!(with_a_command, 450.0 - CARD_KEEPS - WELL_ROOM - CAPTION_ROOM - kept(0, 6));
    }

    #[test]
    fn a_picture_is_drawn_from_its_file_when_the_file_is_here_and_from_its_bytes_when_it_is_not() {
        let dir = scratch("source");
        let (path, uri) = picture_file(&dir, "shot.png");
        let bytes = "data:image/png;base64,AAAA";
        // The file is here: it is the source, whether or not the bytes came too.
        assert_eq!(source_of(&picture(&uri, Some(bytes))), Source::File(path.clone()));
        assert_eq!(source_of(&picture(&uri, None)), Source::File(path.clone()));
        // The file is not here (another computer's, or deleted): the bytes are the source.
        std::fs::remove_file(&path).unwrap();
        assert_eq!(source_of(&picture(&uri, Some(bytes))), Source::Data(bytes));
        // An address of a file on another computer is not a file here, even where a file of that path is.
        let (_, here) = picture_file(&dir, "other.png");
        let elsewhere = here.replacen("file://", "file://some-other-computer.example", 1);
        assert_eq!(source_of(&picture(&elsewhere, Some(bytes))), Source::Data(bytes));
        // Neither the file nor the bytes: nothing to draw from, and the words stand in the place.
        assert_eq!(source_of(&picture(&uri, None)), Source::Nothing);
        assert_eq!(source_of(&picture("", None)), Source::Nothing);
    }

    #[test]
    fn a_press_looks_at_the_file_that_is_here_and_at_the_bytes_that_came_when_it_is_not_and_at_nothing_when_neither_is() {
        // A deliberate change of `t4`: a press on a picture of a card used to open the file's address and did nothing for bytes that came
        // alone; it looks at the picture now, whichever of the two it has, and the file is opened from the menu (`Open in default app`).
        let dir = scratch("viewable");
        let (path, uri) = picture_file(&dir, "shot.png");
        let bytes = format!("data:image/png;base64,{}", crate::mcp::base64(&crate::region::placeholder()));
        let looked = viewable(&picture(&uri, Some(&bytes))).expect("the file is here");
        assert!(matches!(&looked.of, Of::File(here) if *here == path), "the file is the picture: {:?}", looked.of);
        std::fs::remove_file(&path).unwrap();
        let looked = viewable(&picture(&uri, Some(&bytes))).expect("its bytes came with it");
        assert!(matches!(looked.of, Of::Bytes(_)), "its bytes are the picture now");
        assert!(viewable(&picture(&uri, None)).is_none(), "a picture that is gone, with no bytes, has nothing to look at");
        assert!(viewable(&picture(&uri, Some("data:text/plain;base64,AAAA"))).is_none(), "and bytes that are no image's have nothing either");
    }

    #[test]
    fn a_picture_is_drawable_when_its_file_says_how_big_it_is_or_its_bytes_came_and_are_an_images() {
        let dir = scratch("drawable");
        let (_, uri) = picture_file(&dir, "real.png");
        let text = dir.join("text.png");
        std::fs::write(&text, b"these words are no picture").unwrap();
        let text_uri = crate::testkit::file_address(&text);
        let gone = "file:///no/such/place/gone.png";
        let bytes = format!("data:image/png;base64,{}", crate::mcp::base64(&crate::region::placeholder()));
        assert!(is_drawable(&picture(&uri, None)), "a file that says how big its picture is");
        assert!(is_drawable(&picture(&uri, Some("data:text/plain;base64,AAAA"))), "the file is the source, whatever came with it");
        assert!(!is_drawable(&picture(&text_uri, None)), "a file that is no picture says nothing of its size");
        assert!(!is_drawable(&picture(&crate::testkit::file_address(&dir), None)), "a folder is no picture");
        assert!(!is_drawable(&picture(gone, None)), "a file that is gone, and no bytes");
        assert!(is_drawable(&picture(gone, Some(&bytes))), "a file that is gone, whose bytes came");
        assert!(!is_drawable(&picture(gone, Some("data:text/plain;base64,AAAA"))), "bytes that are not an image's");
    }

    #[test]
    fn the_caption_is_the_alt_text_when_there_is_one_worth_reading() {
        let with = |alt: &str| chat::AskPicture { alt: alt.into(), uri: "file:///x.png".into(), data_uri: None };
        assert_eq!(caption_of(&with("The login page")), Some("The login page"));
        assert_eq!(caption_of(&with("  The login page \n")), Some("The login page"), "trimmed");
        assert_eq!(caption_of(&with("")), None);
        assert_eq!(caption_of(&with("   ")), None);
        // What the engine writes for the picture of a permission, which was given no words.
        assert_eq!(caption_of(&with("image")), None);
        assert_eq!(caption_of(&with("Image")), None);
        assert_eq!(caption_of(&with("image of the cart")), Some("image of the cart"));
    }

    #[test]
    fn the_thread_draws_a_picture_file_of_this_computer_and_nothing_else_of_what_an_agent_writes() {
        let dir = scratch("prose");
        // What is drawn: each kind of file that is a picture, whatever the case of its extension.
        for name in ["a.png", "b.jpg", "c.jpeg", "d.gif", "e.webp", "F.PNG", "g.JpEg"] {
            let (path, uri) = picture_file(&dir, name);
            assert_eq!(prose_of(&uri), Prose::File(path), "{name} is drawn");
        }
        // A path with a space in it, as `file:` addresses write it.
        let (path, _) = picture_file(&dir, "with space.png");
        assert_eq!(prose_of(&crate::testkit::file_address(&path).replace(' ', "%20")), Prose::File(path));
        // What is refused: a file that is not there, one that is not a picture, a folder with the name of one, one that is too big.
        assert_eq!(prose_of(&crate::testkit::file_address(&dir.join("missing.png"))), Prose::Refused, "a missing file");
        for name in ["notes.txt", "vector.svg", "page.pdf", "script.sh", "noextension", "tricky.png.exe"] {
            let (_, uri) = picture_file(&dir, name);
            assert_eq!(prose_of(&uri), Prose::Refused, "{name} is no picture");
        }
        std::fs::create_dir_all(dir.join("folder.png")).unwrap();
        assert_eq!(prose_of(&crate::testkit::file_address(&dir.join("folder.png"))), Prose::Refused, "a folder is not a file");
        let big = dir.join("big.png");
        let file = std::fs::File::create(&big).unwrap();
        file.set_len(10 * 1024 * 1024).unwrap();
        assert!(matches!(prose_of(&crate::testkit::file_address(&big)), Prose::File(_)), "10 MiB is the most there is");
        file.set_len(10 * 1024 * 1024 + 1).unwrap();
        assert_eq!(prose_of(&crate::testkit::file_address(&big)), Prose::Refused, "one byte more is too much");
        // A file of another computer, by the host in its address.
        let (_, uri) = picture_file(&dir, "far.png");
        assert_eq!(prose_of(&uri.replacen("file://", "file://some-other-computer.example", 1)), Prose::Refused);
        // The network, and what is not an address: never.
        for url in [
            "http://example.com/a.png",
            "https://example.com/a.png",
            "HTTPS://example.com/a.png",
            "ftp://example.com/a.png",
            "//example.com/a.png",
            "javascript:alert(1)",
            "a.png",
            "./a.png",
            "../a.png",
            "",
        ] {
            assert_eq!(prose_of(url), Prose::Refused, "{url:?} is never drawn");
        }
        // A bare path is no `file:` address: it is not read either.
        let (path, _) = picture_file(&dir, "bare.png");
        assert_eq!(prose_of(&path.display().to_string()), Prose::Refused, "a bare path");
    }

    #[test]
    fn the_thread_draws_a_picture_that_is_in_its_address_when_it_is_a_picture_in_base64() {
        let png = crate::mcp::base64(&crate::region::placeholder());
        for (mime, format) in [
            ("image/png", ImageFormat::Png),
            ("image/jpeg", ImageFormat::Jpeg),
            ("image/jpg", ImageFormat::Jpeg),
            ("image/gif", ImageFormat::Gif),
            ("image/webp", ImageFormat::Webp),
            ("IMAGE/PNG", ImageFormat::Png),
        ] {
            let url = format!("data:{mime};base64,{png}");
            assert_eq!(prose_of(&url), Prose::Data(format, png.as_str()), "{mime}");
        }
        // A parameter before `base64` is allowed.
        let url = format!("data:image/png;charset=utf-8;base64,{png}");
        assert_eq!(prose_of(&url), Prose::Data(ImageFormat::Png, png.as_str()));
        // What is not a picture, or is not base64, or is a drawing that can name files of its own.
        for url in [
            format!("data:image/svg+xml;base64,{png}"),
            format!("data:text/html;base64,{png}"),
            format!("data:application/octet-stream;base64,{png}"),
            "data:image/png,%89PNG".to_string(),
            "data:image/png;base64".to_string(),
            "data:".to_string(),
            "data:image/png;base64,".to_string(),
        ] {
            assert_eq!(prose_of(&url), Prose::Refused, "{:?}", &url[..url.len().min(40)]);
        }
        // One that is too long to be read again in every frame.
        let long = format!("data:image/png;base64,{}", "A".repeat(PROSE_DATA_MOST + 1));
        assert_eq!(prose_of(&long), Prose::Refused);
    }

    /// The paragraph of Markdown that `![alt](url)` on a line of its own is.
    fn paragraph_of(children: Vec<markdown_ast::Node>) -> markdown_ast::Node {
        markdown_ast::Node::Paragraph(markdown_ast::Paragraph { children, position: None })
    }

    fn image_of(alt: &str, url: &str) -> markdown_ast::Node {
        markdown_ast::Node::Image(markdown_ast::Image { position: None, alt: alt.into(), url: url.into(), title: None })
    }

    fn text_of(text: &str) -> markdown_ast::Node {
        markdown_ast::Node::Text(markdown_ast::Text { value: text.into(), position: None })
    }

    #[test]
    fn a_paragraph_that_is_only_a_picture_at_a_file_or_data_address_is_a_picture_of_the_thread_and_nothing_else_is() {
        let png = crate::mcp::base64(&crate::region::placeholder());
        for url in ["file:///tmp/shot.png", "FILE:///tmp/shot.png", &format!("data:image/png;base64,{png}")] {
            assert_eq!(picture_in(&paragraph_of(vec![image_of("The shot", url)])), Some(("The shot", url)), "{url}");
        }
        // The network is not the Thread's to draw from, but a picture that stands alone there is not an empty gap either: it is a block of its own, whose words and
        // place are drawn (`Held::Remote`, `remote_words`; it was none, left to the library, which draws nothing for it).
        for url in ["https://example.com/a.png", "http://example.com/a.png", "HTTPS://example.com/a.png"] {
            assert_eq!(picture_in(&paragraph_of(vec![image_of("x", url)])), Some(("x", url)), "{url:?}");
        }
        // Any other kind of address is left to the library, which draws nothing for it.
        for url in ["a.png", "/tmp/shot.png", "ftp://example.com/a.png", "javascript:alert(1)", "//example.com/a.png", ""] {
            assert_eq!(picture_in(&paragraph_of(vec![image_of("x", url)])), None, "{url:?}");
        }
        // A picture in the middle of a line, with words round it, or two of them, or one that is a link, is not a block.
        let shot = || image_of("x", "file:///tmp/shot.png");
        assert_eq!(picture_in(&paragraph_of(vec![text_of("See "), shot()])), None);
        assert_eq!(picture_in(&paragraph_of(vec![shot(), text_of(" here")])), None);
        assert_eq!(picture_in(&paragraph_of(vec![shot(), shot()])), None);
        assert_eq!(picture_in(&paragraph_of(vec![])), None);
        assert_eq!(picture_in(&text_of("![x](file:///tmp/shot.png)")), None, "only a paragraph is looked at");
    }

    #[test]
    fn what_a_picture_of_the_thread_is_drawn_from_is_decided_when_the_words_are_parsed_without_looking_at_the_disk() {
        // A file is only named: it may be written after the words that name it, and the renderer looks at it in every frame.
        assert!(matches!(held_of("file:///no/such/file.png"), Some(Held::File(url)) if url == "file:///no/such/file.png"));
        assert!(matches!(held_of("file:///no/such/file.txt"), Some(Held::File(_))), "what the file is is for the renderer to say");
        // A picture in the address is decoded now, once.
        let png = crate::mcp::base64(&crate::region::placeholder());
        match held_of(&format!("data:image/png;base64,{png}")) {
            Some(Held::Data(image)) => {
                assert_eq!(image.format, ImageFormat::Png);
                assert_eq!(image.bytes, crate::region::placeholder());
            }
            _ => panic!("a picture in the address is decoded"),
        }
        // What is no picture, is not base64, is a drawing, or is too long is none.
        for url in [
            format!("data:image/svg+xml;base64,{png}"),
            format!("data:text/html;base64,{png}"),
            "data:image/png;base64,!!!not base64".to_string(),
            "data:image/png,%89PNG".to_string(),
            format!("data:image/png;base64,{}", "A".repeat(PROSE_DATA_MOST + 4)),
            "a.png".to_string(),
        ] {
            assert!(held_of(&url).is_none(), "{:?}", &url[..url.len().min(40)]);
        }
        // A picture on the web is held as the words that stand for it (5.2): its address is kept as it was written, and nothing is read or decoded.
        assert!(matches!(held_of("https://example.com/a.png"), Some(Held::Remote(url)) if url == "https://example.com/a.png"));
        assert!(matches!(held_of("HTTP://example.com/a.png"), Some(Held::Remote(_))));
    }

    #[test]
    fn a_picture_in_the_address_whose_header_says_more_than_is_decoded_is_refused_and_is_not_read_again_at_every_frame() {
        // A few dozen bytes that say a picture of a billion rows (`picture_cache::MOST_HEADER_SIDE`): GPUI makes room for what a header says before it reads a pixel, and room for that ends the program.
        let huge = crate::mcp::base64(&crate::testkit::picture_heads::png(32_864, 1_073_768_488));
        assert!(matches!(held_of(&format!("data:image/png;base64,{huge}")), Some(Held::Refused)), "it stands as the words that say it is not drawn");
        for _ in 0..2 {
            assert!(data_image(ImageFormat::Png, &huge).is_none(), "the second time from what was kept");
        }
        let fine = crate::mcp::base64(&crate::region::placeholder());
        assert!(data_image(ImageFormat::Png, &fine).is_some() && matches!(held_of(&format!("data:image/png;base64,{fine}")), Some(Held::Data(_))), "a picture that is drawn is as it was");
    }

    #[test]
    fn only_a_picture_at_an_address_on_the_web_is_words_in_a_sentence() {
        for url in ["https://example.com/a.png", "http://example.com/a.png", "HTTPS://example.com/a.png", "  https://example.com/a.png"] {
            assert_eq!(inline_words_of(&image_of("shot", url)).as_deref(), Some("shot"), "{url:?}");
        }
        // What the Thread draws itself from, and every other kind of address, is the library's, as it was.
        let png = crate::mcp::base64(&crate::region::placeholder());
        for url in ["file:///tmp/shot.png", "FILE:///tmp/shot.png", &format!("data:image/png;base64,{png}"), "a.png", "/tmp/shot.png", "ftp://example.com/a.png", "javascript:alert(1)", "//example.com/a.png", ""] {
            assert_eq!(inline_words_of(&image_of("shot", url)), None, "{:?}", &url[..url.len().min(40)]);
        }
        // Only a picture is asked: not a word, and not the paragraph that holds one.
        assert_eq!(inline_words_of(&text_of("![shot](https://example.com/a.png)")), None);
        assert_eq!(inline_words_of(&paragraph_of(vec![image_of("shot", "https://example.com/a.png")])), None);
    }

    #[test]
    fn what_a_picture_on_the_web_in_a_sentence_is_called_is_its_alt_text_or_the_last_part_of_its_address_and_never_nothing() {
        // What its writer called it, as one line.
        assert_eq!(sentence_words("shot", "https://example.com/a.png"), "shot");
        assert_eq!(sentence_words("  The  shot\n of it ", "https://example.com/a.png"), "The shot of it");
        // Called nothing: the last name in the path, with no query and no fragment; where the path names nothing, the host, and never a login before it.
        assert_eq!(sentence_words("", "https://example.com/docs/arch.png?v=2#top"), "arch.png");
        assert_eq!(sentence_words(" \n", "https://example.com/docs/arch.png"), "arch.png");
        assert_eq!(sentence_words("", "https://example.com/dir/"), "dir");
        assert_eq!(sentence_words("", "https://example.com/"), "example.com");
        assert_eq!(sentence_words("", "https://example.com"), "example.com");
        assert_eq!(sentence_words("", "https://example.com?x=1"), "example.com");
        assert_eq!(sentence_words("", "https://user:secret@example.com/"), "example.com", "a login is never said");
        assert_eq!(sentence_words("", "https://user:secret@example.com/a.png"), "a.png");
        assert_eq!(sentence_words("", "HTTPS://EXAMPLE.COM/Logo@2x.png"), "Logo@2x.png", "an @ in the path is part of a name");
        // Never nothing, so that a sentence has no empty stretch: no name, and no address to read one from, is `Picture`.
        for url in ["https://", "https:///", ""] {
            assert_eq!(sentence_words("", url), "Picture", "{url:?}");
        }
    }

    #[test]
    fn the_words_of_a_picture_on_the_web_in_a_sentence_are_cut_at_a_hundred_and_sixty_chars_and_never_in_the_middle_of_a_family() {
        assert_eq!(sentence_words(&"w".repeat(5000), "https://example.com/a.png"), "w".repeat(REMOTE_WORDS_MOST));
        assert_eq!(sentence_words("", &format!("https://example.com/{}.png", "x".repeat(300))), "x".repeat(REMOTE_WORDS_MOST), "the end of an address is cut as a name is");
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let fits = format!("{}{family}", "a".repeat(REMOTE_WORDS_MOST - 5));
        assert_eq!(sentence_words(&format!("{fits}z"), "https://example.com/a.png"), fits, "a family that fits is whole, and what comes after it is cut");
        let torn = format!("{}{family}z", "a".repeat(REMOTE_WORDS_MOST - 4));
        assert_eq!(sentence_words(&torn, "https://example.com/a.png"), "a".repeat(REMOTE_WORDS_MOST - 4), "a family that would be cut in two goes whole");
    }

    /// A PNG of this size, all of it one colour.
    fn png_of(width: u32, height: u32) -> Vec<u8> {
        crate::term_images::encode_uncompressed_png(width, height, 6, &vec![0u8; (width * height * 4) as usize]).unwrap()
    }

    /// A JPEG of this size as far as its head goes: a JFIF segment, and the start of its frame.
    fn jpeg_head(width: u16, height: u16) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        bytes.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        bytes.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&[0x03, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        bytes
    }

    /// A GIF of this size as far as its head goes.
    fn gif_head(width: u16, height: u16) -> Vec<u8> {
        let mut bytes = b"GIF89a".to_vec();
        bytes.extend_from_slice(&width.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
        bytes.extend_from_slice(&[0x80, 0, 0]);
        bytes
    }

    /// A WebP of this size as far as its head goes, of the kind its first chunk says: `VP8 ` (lossy), `VP8L` (lossless) or `VP8X`
    /// (extended). The two bits above the width and the height of a lossy one are its scale, which is no part of the size.
    fn webp_head(chunk: &str, width: u16, height: u16) -> Vec<u8> {
        let mut bytes = b"RIFF\0\0\0\0WEBP".to_vec();
        bytes.extend_from_slice(chunk.as_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        match chunk {
            "VP8 " => {
                bytes.extend_from_slice(&[0x30, 0x01, 0x00, 0x9D, 0x01, 0x2A]);
                bytes.extend_from_slice(&(width | 0x4000).to_le_bytes());
                bytes.extend_from_slice(&(height | 0x8000).to_le_bytes());
            }
            "VP8L" => {
                let bits = u32::from(width - 1) | (u32::from(height - 1) << 14);
                bytes.push(0x2F);
                bytes.extend_from_slice(&bits.to_le_bytes());
            }
            _ => {
                bytes.extend_from_slice(&[0x10, 0, 0, 0]);
                bytes.extend_from_slice(&(u32::from(width) - 1).to_le_bytes()[..3]);
                bytes.extend_from_slice(&(u32::from(height) - 1).to_le_bytes()[..3]);
            }
        }
        bytes
    }

    #[test]
    fn the_size_of_a_picture_is_read_from_the_head_of_its_bytes_for_each_kind_the_thread_draws() {
        let png = png_of(300, 200);
        assert_eq!(pixels_of(&png), Some((300, 200)));
        assert_eq!(pixels_of(&png[..40]), Some((300, 200)), "the head is all that is read");
        assert_eq!(pixels_of(&jpeg_head(640, 480)), Some((640, 480)));
        assert_eq!(pixels_of(&gif_head(120, 80)), Some((120, 80)));
        assert_eq!(pixels_of(&webp_head("VP8 ", 640, 480)), Some((640, 480)), "a lossy WebP, without its scale bits");
        assert_eq!(pixels_of(&webp_head("VP8L", 800, 600)), Some((800, 600)), "a lossless WebP");
        assert_eq!(pixels_of(&webp_head("VP8X", 1500, 360)), Some((1500, 360)), "an extended WebP");
        // What has no size to read: nothing, words, a head that is cut short, a chunk that is none of the three.
        let lossy = webp_head("VP8 ", 64, 64);
        for bytes in [&b""[..], b"not a picture", &png[..10], &jpeg_head(64, 64)[..12], &lossy[..24], b"RIFF\0\0\0\0WEBPJUNK\0\0\0\0............"] {
            assert_eq!(pixels_of(bytes), None, "{:?}", &bytes[..bytes.len().min(16)]);
        }
    }

    #[test]
    fn a_picture_of_the_thread_is_as_wide_in_points_as_it_is_in_pixels_and_cut_to_360_high_in_its_own_proportions() {
        // Small enough, it is drawn as it is.
        assert_eq!(prose_box((160, 100)), (160.0, 1.6));
        // 360 high stays as it is, however wide it is: the column cuts its width, and the box follows with its height.
        let (width, ratio) = prose_box((1500, 360));
        assert_eq!(width, 1500.0);
        assert!((ratio - 1500.0 / 360.0).abs() < 1e-4, "{ratio}");
        // Taller than that, it is scaled down to 360 and its width goes with it.
        let (width, ratio) = prose_box((240, 1200));
        assert!((width - 72.0).abs() < 1e-3 && (ratio - 0.2).abs() < 1e-5, "{width} {ratio}");
        let (width, _) = prose_box((4000, 3000));
        assert!((width - 480.0).abs() < 1e-3, "{width}");
        // A header that said nothing is still a box that can be laid out.
        let (width, ratio) = prose_box((0, 0));
        assert!(width >= 1.0 && ratio > 0.0, "{width} {ratio}");
    }

    #[test]
    fn a_folder_that_does_not_answer_shows_the_pictures_that_were_kept_and_holds_no_frame() {
        let dir = scratch("pixels-stuck");
        let (seen, new) = (dir.join("seen.png"), dir.join("new.png"));
        std::fs::write(&seen, png_of(64, 48)).unwrap();
        std::fs::write(&new, png_of(32, 16)).unwrap();
        let (seen_at, new_at) = (crate::testkit::file_address(&seen), crate::testkit::file_address(&new));
        assert_eq!(file_pixels(&seen), Some((64, 48)));
        assert_eq!(prose_of(&seen_at), Prose::File(seen.clone()));
        let place = crate::stuck_disk::place_of("picture", &dir);
        let release = crate::testkit::stuck_disk::hold_out(&place);
        let began = std::time::Instant::now();
        std::fs::write(&seen, png_of(8, 8)).unwrap();
        assert_eq!(file_pixels(&seen), Some((64, 48)), "what was kept of a file is shown while its folder does not answer, whatever the file is now");
        assert_eq!(prose_of(&seen_at), Prose::File(seen.clone()), "and it is the file that it was");
        assert_eq!(file_pixels(&new), None, "a file that was never looked at is not known to be a picture");
        assert_eq!(prose_of(&new_at), Prose::Refused);
        assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(500)), "the folder held the frame");
        release.send(()).unwrap();
        crate::testkit::stuck_disk::until_back(&place);
        assert_eq!(file_pixels(&seen), Some((8, 8)), "the file is looked at again once the folder has answered");
        assert_eq!(file_pixels(&new), Some((32, 16)));
    }

    #[test]
    fn the_size_of_a_picture_file_is_read_from_the_file_and_read_again_when_the_file_changes() {
        let dir = scratch("pixels");
        let path = dir.join("shot.png");
        std::fs::write(&path, png_of(64, 48)).unwrap();
        assert_eq!(file_pixels(&path), Some((64, 48)));
        assert_eq!(file_pixels(&path), Some((64, 48)), "again, from what is kept");
        std::fs::write(&path, png_of(32, 16)).unwrap();
        assert_eq!(file_pixels(&path), Some((32, 16)), "the file is another now");
        std::fs::write(dir.join("words.png"), "some words that are no picture").unwrap();
        assert_eq!(file_pixels(&dir.join("words.png")), None);
        assert_eq!(file_pixels(&dir.join("missing.png")), None);
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod in_a_window {
    use super::super::window_tests::chat_window;
    use super::*;
    use crate::chat::Event;
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt as _;
    use std::collections::BTreeMap;

    /// The boxes that the window drew, by the name a script knows them by: x, y, width, height.
    fn drawn(window: &mut Window, cx: &mut App) -> BTreeMap<String, [f32; 4]> {
        window.render_frame(cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        crate::probe::all()
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let numbers: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                Some((name.to_string(), <[f32; 4]>::try_from(numbers).ok()?))
            })
            .collect()
    }

    /// A real PNG of this size on a disk of the test's own.
    fn picture_file(name: &str, width: u32, height: u32) -> PathBuf {
        let dir = crate::testkit::scratch::dir("thread-pictures");
        let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
        let path = dir.join(name);
        std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
        path
    }

    #[gpui_kit::test]
    fn a_picture_on_a_line_of_its_own_in_the_threads_words_is_drawn_at_most_360_points_high_and_what_is_not_there_is_quiet_words(cx: &mut TestAppContext) {
        let tall = picture_file("tall.png", 400, 1200);
        let said = format!(
            "The page:\n\n![the page]({})\n\nOne that is gone:\n\n![gone](file:///no/such/picture.png)\n\nOne on the network:\n\n![net](https://example.com/a.png)\n\nThat is all.",
            crate::testkit::file_address(&tall)
        );
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![Event::Said { text: said, fresh: true }]);
        let look = |cx: &mut TestAppContext| {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(900.0), px(900.0)));
                window.bounds_changed(cx);
                drawn(window, cx)
            })
            .unwrap()
        };
        look(cx);
        // The file is read and decoded off the thread that draws: the picture is there a moment later.
        cx.run_until_parked();
        let boxes = look(cx);
        let names: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-said-picture-")).collect();
        let page = boxes.get("chat-said-picture-the-page").unwrap_or_else(|| panic!("the picture is drawn, by the words it has: {names:?}"));
        assert!(page[3] > 300.0 && page[3] <= 360.5, "a picture of 1200 points is cut to 360: {page:?}");
        assert!(page[2] > 0.0, "and it has a width: {page:?}");
        assert_eq!(names.iter().filter(|name| name.ends_with("-unavailable")).count(), 1, "the file that is gone says so, once: {names:?}");
        // The one on the network is not fetched, and its words stand where it would (5.2): it was nothing, and the line here said two.
        assert_eq!(names.iter().filter(|name| name.ends_with("-remote")).count(), 1, "the words of the one on the network: {names:?}");
        assert_eq!(names.len(), 3, "the picture, the words of the one that is gone and the words of the one on the network: {names:?}");
    }

    #[gpui_kit::test]
    fn a_picture_of_the_thread_keeps_its_own_proportions_where_the_column_is_narrower_than_it_and_is_not_made_larger_than_it_is(cx: &mut TestAppContext) {
        let banner = picture_file("banner.png", 1500, 360);
        let tall = picture_file("tall-again.png", 400, 1200);
        let small = picture_file("small.png", 160, 100);
        let said = format!(
            "Wide:\n\n![banner]({})\n\nTall:\n\n![tall]({})\n\nSmall:\n\n![small]({})\n\nThat is all.",
            crate::testkit::file_address(&banner),
            crate::testkit::file_address(&tall),
            crate::testkit::file_address(&small)
        );
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![Event::Said { text: said, fresh: true }]);
        let look = |cx: &mut TestAppContext| {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(900.0), px(1500.0)));
                window.bounds_changed(cx);
                drawn(window, cx)
            })
            .unwrap()
        };
        look(cx);
        cx.run_until_parked();
        let boxes = look(cx);
        let mut pictures: Vec<[f32; 4]> = boxes.iter().filter(|(name, _)| name.starts_with("chat-said-picture-")).map(|(_, at)| *at).collect();
        pictures.sort_by(|a, b| a[1].total_cmp(&b[1]));
        assert_eq!(pictures.len(), 3, "the three pictures are drawn: {boxes:?}");
        let [wide, tall, small] = [pictures[0], pictures[1], pictures[2]];
        // The wide one is cut to the width of the column and its box is as low as its proportions say, not as high as the picture is.
        assert!(wide[2] > 300.0 && wide[2] < 900.0, "cut to the column: {wide:?}");
        assert!((wide[2] / wide[3] - 1500.0 / 360.0).abs() < 0.05, "the proportions of 1500 x 360: {wide:?}");
        // The tall one is cut to 360 high and its width goes with it.
        assert!(tall[3] > 359.0 && tall[3] < 360.5, "{tall:?}");
        assert!((tall[2] / tall[3] - 1.0 / 3.0).abs() < 0.01, "the proportions of 400 x 1200: {tall:?}");
        // The small one is as small as it is.
        assert!((small[2] - 160.0).abs() < 1.0 && (small[3] - 100.0).abs() < 1.0, "{small:?}");
    }
}

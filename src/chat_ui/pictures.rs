//! Pictures in the chat window: the ones a question or a permission is asked with (the strip in the ask card), and the ones an agent
//! writes into its own words (what the Thread's markdown may draw).
//!
//! What is decided is plain functions with tests, and the drawing is thin: how many pictures make one wide box or a row of tiles
//! (`strip_of`), where a picture of a card is drawn from (`source_of`), what a click on it may do (`opens`), and which addresses the
//! Thread's words may draw (`prose_of`). Nothing here fetches from the network: a picture is a file of this computer, or the bytes that
//! came with it.

use super::ask_card::{self, Act, Look, On, Spec};
use super::*;
use crate::design::{self, R_CONTROL, R_SMALL, Tone};
use gpui_kit::component::text::{MarkdownNode, MarkdownParseContext, markdown_ast};
use gpui_kit::{Image, ImageFormat, ImageSource, ObjectFit, StyledImage as _, img};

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

/// The address a click on this picture opens: its own, when its file is on this computer. A picture that is only bytes here has no file
/// to show, and Cursio does not write one (the owner's choice), so a click on it does nothing.
pub(super) fn opens(picture: &chat::AskPicture) -> Option<&str> {
    matches!(source_of(picture), Source::File(_)).then_some(picture.uri.as_str())
}

/// What a picture says of itself under it: its alt text, when it has one worth reading. The engine says `image` for the picture of a
/// permission, which says nothing.
pub(super) fn caption_of(picture: &chat::AskPicture) -> Option<&str> {
    let alt = picture.alt.trim();
    (!alt.is_empty() && !alt.eq_ignore_ascii_case("image")).then_some(alt)
}

/// The words that stand in the place of a picture that cannot be drawn: in the box that the picture would have had, so that the card
/// does not change its height for it, and named for a script.
fn unavailable(name: String, dim: gpui_kit::Hsla) -> AnyElement {
    named(
        div().size_full().flex().items_center().justify_center().text_size(px(META)).text_color(dim).child("Picture unavailable"),
        move || name.clone(),
    )
    .into_any_element()
}

/// What a card keeps besides its pictures and its rows, in points: the room of the card, a head of one or two lines, the foot and the
/// gaps between them. Worked out from a picture of the card (`golden_ask_pictures`), and a point or two on the side of too much.
const CARD_KEEPS: f32 = 152.0;
/// What the well of the pictures keeps of its own: the room round them, and a line for a caption when one of them has words.
const WELL_ROOM: f32 = 16.0;
const CAPTION_ROOM: f32 = 20.0;
/// How many rows of the card a short window keeps in view beside the pictures; the rows are as tall as `ask_card` makes them, with two
/// points between them. A line of a command, and the room of its block, as far as the card shows it.
const ROWS_KEPT: usize = 4;
const ROW_GAP: f32 = 2.0;
const CODE_LINE: f32 = 18.0;
const CODE_ROOM: f32 = 16.0;
/// The least a picture is given of its height: a thumbnail that one page can still be told from another by.
const LEAST_HEIGHT: f32 = 72.0;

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
    let code = if code_lines == 0 { 0.0 } else { code_lines.min(ask_card::CODE_LINES + 1) as f32 * CODE_LINE + CODE_ROOM };
    rows + code
}

/// `kept` for a card: its rows, with the one for words of the user's own, and the lines of its command.
fn kept_of(spec: &Spec) -> f32 {
    kept(spec.rows.len() + usize::from(spec.other.is_some()), spec.code.len())
}

/// One picture of the strip: a box of `height` points, as wide as its share, with the picture in it as large as it goes (the box has a
/// size of its own, and not the picture's: the picture is fitted into it), and under it, quiet, what the agent called it. The whole box is
/// one button when its file is here, and does nothing when it is not.
fn tile(id: u64, at: usize, picture: &chat::AskPicture, height: f32, theme: Theme, on: &On) -> AnyElement {
    let dim = dim(theme);
    let (name, words) = (format!("chat-ask-{id}-pic-{at}"), format!("chat-ask-{id}-pic-{at}-unavailable"));
    let drawn = match source_of(picture) {
        Source::File(path) => Some(ImageSource::from(path)),
        Source::Data(uri) => data_parts(uri).and_then(|(format, base64)| data_image(format, base64)).map(ImageSource::Image),
        Source::Nothing => None,
    };
    let content = match drawn {
        Some(source) => {
            let words = words.clone();
            // Both sides are given in points. With `size_full` the first pictures of the scene showed the picture at the width of the
            // box and in its own proportions, cut off at the bottom of the box, and not fitted into it.
            img(source)
                .w_full()
                .h(px(height))
                .rounded(px(R_SMALL))
                .object_fit(ObjectFit::Contain)
                .with_fallback(move || unavailable(words.clone(), dim))
                .into_any_element()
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
        .rounded(px(R_SMALL))
        .when(opens(picture).is_some(), |this| {
            this.cursor_pointer()
                .hover_tone(&theme, Tone::Sunken)
                .pressed_tone(&theme, Tone::Sunken)
                .tooltip(widgets::tip("Open the picture", None, None, theme))
                .on_click(move |_: &ClickEvent, window, cx| on(Act::OpenPicture(at), window, cx))
        })
        .child(content);
    let caption = caption_of(picture).map(|alt| {
        div().w_full().truncate().text_center().text_size(px(META)).line_height(relative(1.4)).text_color(dim).child(SharedString::from(alt.to_string()))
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
    let height = height_in(most, look.room, kept_of(spec), caption);
    let tiles = spec.pictures.iter().take(count).enumerate().map(|(at, picture)| tile(id, at, picture, height, theme, &look.on));
    let well = div().w_full().flex().items_start().gap(px(design::SM)).p(px(design::SM)).rounded(px(R_CONTROL)).tone(&theme, Tone::Sunken).children(tiles);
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
/// and GPUI draws what it has already decoded for the same bytes.
fn data_image(format: ImageFormat, base64: &str) -> Option<Arc<Image>> {
    static KEPT: std::sync::Mutex<Vec<(u64, Arc<Image>)>> = std::sync::Mutex::new(Vec::new());
    let key = {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        std::mem::discriminant(&format).hash(&mut hasher);
        base64.hash(&mut hasher);
        hasher.finish()
    };
    if let Some((_, image)) = KEPT.lock().ok()?.iter().find(|(kept, _)| *kept == key) {
        return Some(image.clone());
    }
    let image = Arc::new(Image::from_bytes(format, crate::term_images::decode_base64(base64.as_bytes())?));
    let mut kept = KEPT.lock().ok()?;
    kept.insert(0, (key, image.clone()));
    kept.truncate(KEPT_DECODED);
    Some(image)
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
    let small_file = std::fs::metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() <= PROSE_FILE_MOST);
    if named_like_a_picture && small_file { Prose::File(path) } else { Prose::Refused }
}

/// The name of the block that the Thread's markdown is given for a picture of its own (`TextView::markdown_block_renderer`).
pub(super) const BLOCK: &str = "cursio-picture";
/// How tall a picture in the Thread's words is, at most, in points.
const PROSE_HEIGHT: f32 = 360.0;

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
}

/// Whether an address begins with this scheme, in whatever case.
fn is_scheme(url: &str, scheme: &str) -> bool {
    url.get(..scheme.len()).is_some_and(|head| head.eq_ignore_ascii_case(scheme))
}

/// The words and the address of the picture that a paragraph is made of, when that is all it is, and the address is one that the Thread
/// may draw from (`file:` or `data:`). A picture at an `http` address, and one in the middle of a line, are left to the library, which
/// draws them as it did: not at all, since the window has nothing to fetch with.
fn picture_in(node: &markdown_ast::Node) -> Option<(&str, &str)> {
    let markdown_ast::Node::Paragraph(paragraph) = node else { return None };
    let [markdown_ast::Node::Image(image)] = paragraph.children.as_slice() else { return None };
    let url = image.url.trim_start();
    (is_scheme(url, "file:") || is_scheme(url, "data:")).then_some((image.alt.as_str(), url))
}

/// What a block is drawn from, decided when the words are parsed: a `data:` address is decoded now, and a `file:` one is kept to be looked
/// at when it is drawn. A `data:` address that is no picture, or too long, is none.
fn held_of(url: &str) -> Option<Held> {
    if data_parts(url).is_some() {
        let Prose::Data(format, base64) = prose_of(url) else { return None };
        return Some(Held::Data(Arc::new(Image::from_bytes(format, crate::term_images::decode_base64(base64.as_bytes())?))));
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

/// The block of a picture in the Thread's words (`TextView::markdown_block_renderer`): at most 360 points high and as wide as the column,
/// the picture as large as it goes inside that. A file that is not there any more, or is no picture that the Thread draws, is quiet words.
pub(super) fn block(node: &MarkdownNode, theme: Theme) -> AnyElement {
    let source = node.data::<Block>().and_then(|block| match &block.held {
        Held::File(url) => match prose_of(url) {
            Prose::File(path) => Some(ImageSource::from(path)),
            _ => None,
        },
        Held::Data(image) => Some(ImageSource::Image(image.clone())),
    });
    let at = node.source_range().map_or(0, |range| range.start);
    let words = move || {
        named(
            div().text_size(px(META)).text_color(dim(theme)).child("Picture unavailable"),
            move || format!("chat-said-picture-{at}-unavailable"),
        )
        .into_any_element()
    };
    match source {
        Some(source) => named(
            div().w_full().flex().child(
                img(source).max_h(px(PROSE_HEIGHT)).max_w(relative(1.0)).rounded(px(R_SMALL)).object_fit(ObjectFit::Contain).with_fallback(words),
            ),
            move || format!("chat-said-picture-{at}"),
        )
        .into_any_element(),
        None => words(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own, empty.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-pictures-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A real picture of one pixel, written to `dir/name`; the address of it is returned.
    fn picture_file(dir: &Path, name: &str) -> (PathBuf, String) {
        let path = dir.join(name);
        std::fs::write(&path, crate::region::placeholder()).unwrap();
        let uri = format!("file://{}", path.display());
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
        // A window of 700 points (a card of 450) keeps three rows whole and gives the picture what is left of the card.
        let at_700 = height_in(180.0, 450.0, kept(3, 0), true);
        assert!(at_700 > 150.0 && at_700 < 180.0, "most of it, and not all: {at_700}");
        assert_eq!(
            height_in(400.0, 450.0, kept(3, 0), false) - height_in(400.0, 450.0, kept(3, 0), true),
            CAPTION_ROOM,
            "a caption takes its line from the picture"
        );
        // The more rows there are, the less is left for the picture, down to four rows.
        assert!(height_in(180.0, 450.0, kept(4, 0), true) < at_700);
        assert_eq!(height_in(180.0, 450.0, kept(5, 0), true), height_in(180.0, 450.0, kept(9, 0), true));
        // A window of 600 (a card of 350) with a full list: a thumbnail, and the card scrolls, with its buttons where they are.
        assert_eq!(height_in(180.0, 350.0, kept(6, 0), true), LEAST_HEIGHT);
        assert_eq!(height_in(140.0, 0.0, kept(6, 0), true), LEAST_HEIGHT, "a window with no room at all still gives a thumbnail");
        // And a command takes its place before the picture does.
        assert!(height_in(180.0, 450.0, kept(0, 6), true) < 140.0);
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
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_click_opens_the_address_of_a_file_that_is_here_and_does_nothing_for_bytes_that_came_alone() {
        let dir = scratch("opens");
        let (path, uri) = picture_file(&dir, "shot.png");
        let bytes = "data:image/png;base64,AAAA";
        assert_eq!(opens(&picture(&uri, Some(bytes))), Some(uri.as_str()));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(opens(&picture(&uri, Some(bytes))), None, "the file is on another computer: nothing here to open");
        assert_eq!(opens(&picture(&uri, None)), None, "and a picture that is gone has nothing to open");
        let _ = std::fs::remove_dir_all(&dir);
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
        assert_eq!(prose_of(&format!("file://{}", path.display().to_string().replace(' ', "%20"))), Prose::File(path));
        // What is refused: a file that is not there, one that is not a picture, a folder with the name of one, one that is too big.
        assert_eq!(prose_of(&format!("file://{}/missing.png", dir.display())), Prose::Refused, "a missing file");
        for name in ["notes.txt", "vector.svg", "page.pdf", "script.sh", "noextension", "tricky.png.exe"] {
            let (_, uri) = picture_file(&dir, name);
            assert_eq!(prose_of(&uri), Prose::Refused, "{name} is no picture");
        }
        std::fs::create_dir_all(dir.join("folder.png")).unwrap();
        assert_eq!(prose_of(&format!("file://{}/folder.png", dir.display())), Prose::Refused, "a folder is not a file");
        let big = dir.join("big.png");
        let file = std::fs::File::create(&big).unwrap();
        file.set_len(10 * 1024 * 1024).unwrap();
        assert!(matches!(prose_of(&format!("file://{}", big.display())), Prose::File(_)), "10 MiB is the most there is");
        file.set_len(10 * 1024 * 1024 + 1).unwrap();
        assert_eq!(prose_of(&format!("file://{}", big.display())), Prose::Refused, "one byte more is too much");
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
        let _ = std::fs::remove_dir_all(&dir);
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
        // The network is not the Thread's to draw from, so these are left to the library, which draws nothing for them.
        for url in ["https://example.com/a.png", "http://example.com/a.png", "a.png", "/tmp/shot.png", "ftp://example.com/a.png", ""] {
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
            "https://example.com/a.png".to_string(),
            "a.png".to_string(),
        ] {
            assert!(held_of(&url).is_none(), "{:?}", &url[..url.len().min(40)]);
        }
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
        let dir = std::env::temp_dir().join(format!("cursio-thread-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
        let path = dir.join(name);
        std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
        path
    }

    #[gpui_kit::test]
    fn a_picture_on_a_line_of_its_own_in_the_threads_words_is_drawn_at_most_360_points_high_and_what_is_not_there_is_quiet_words(cx: &mut TestAppContext) {
        let tall = picture_file("tall.png", 400, 1200);
        let said = format!(
            "The page:\n\n![the page](file://{})\n\nOne that is gone:\n\n![gone](file:///no/such/picture.png)\n\nOne on the network:\n\n![net](https://example.com/a.png)\n\nThat is all.",
            tall.display()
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
        let page = boxes.get(&format!("chat-said-picture-{}", "The page:\n\n".len())).unwrap_or_else(|| panic!("the picture is drawn: {names:?}"));
        assert!(page[3] > 300.0 && page[3] <= 360.5, "a picture of 1200 points is cut to 360: {page:?}");
        assert!(page[2] > 0.0, "and it has a width: {page:?}");
        assert_eq!(names.iter().filter(|name| name.ends_with("-unavailable")).count(), 1, "the file that is gone says so, once: {names:?}");
        assert_eq!(names.len(), 2, "the picture and the words, and nothing for the network: {names:?}");
    }
}

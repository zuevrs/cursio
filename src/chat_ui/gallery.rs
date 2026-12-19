//! The gallery of the pictures of a Thread (`⇧⌘'`): one sheet over the window that lists every picture the Thread holds side by side, as small tiles, the newest first, so that a
//! picture that scrolled away long ago is one press from view. A press on a tile, or Return on the one the keys are on, shows that picture as large as the window lets it
//! (`PictureViewer`) while the gallery stays under it, so Escape in the viewer comes back here and a second Escape puts the gallery away.
//!
//! Which pictures: what the Thread itself draws as pictures and no more (`thread_pictures`): the ones the person sent, the ones that stand alone on a line of the agent's
//! words, the ones that a tool's card shows and the ones that a question comes with. A picture that is on the web is never fetched, so it is not here, and neither is one whose
//! file is gone or is no picture. The same file is listed once. The tiles stand in rows of the same height, and only the rows that are in view are built (a Thread that holds two hundred
//! pictures does not read two hundred files for each frame).

use super::media_row::{self, Shape};
use super::picture_menu::{Of, ThreadPicture};
use super::picture_viewer::{BAR_H, bar_room};
use super::pictures::{self, Prose};
use super::*;
use gpui_kit::{ObjectFit, ScrollStrategy, StyledImage as _, UniformListScrollHandle, img, uniform_list};
use std::cell::Cell;
use std::rc::Rc;
use crate::design::{Form, Lit, Shaped};

/// The most pictures that the gallery lists: the newest of a Thread that holds more.
pub(crate) const MOST: usize = 200;
/// The most pictures that came as bytes (a `data:` address) that one gallery holds: each is decoded and kept while the sheet is open.
const MOST_AS_BYTES: usize = 24;
/// A tile's picture, in points, and the room between two tiles and round them all.
const TILE_W: f32 = 168.0;
const TILE_H: f32 = 124.0;
const GAP: f32 = design::MD;
const SIDE: f32 = design::LG;

// ---- which pictures --------------------------------------------------------------------------------------------------------

/// The pictures found so far, each once.
#[derive(Default)]
struct Found {
    list: Vec<ThreadPicture>,
    as_bytes: usize,
}

impl Found {
    fn add(&mut self, picture: ThreadPicture) {
        if self.list.iter().any(|known| same(known, &picture)) {
            return;
        }
        if matches!(picture.of, Of::Bytes(_)) {
            if self.as_bytes >= MOST_AS_BYTES {
                return;
            }
            self.as_bytes += 1;
        }
        self.list.push(picture);
    }
}

/// Whether two pictures are one: the same file, or the very bytes.
fn same(a: &ThreadPicture, b: &ThreadPicture) -> bool {
    match (&a.of, &b.of) {
        (Of::File(x), Of::File(y)) => x == y,
        (Of::Bytes(x), Of::Bytes(y)) => Arc::ptr_eq(x, y),
        _ => false,
    }
}

/// The picture that an address in the Thread's words stands for, where the Thread draws it (`pictures::prose_of`: a file of this computer that is a picture, or a `data:` address).
fn picture_at(url: &str, alt: &str) -> Option<ThreadPicture> {
    match pictures::prose_of(url) {
        Prose::File(path) => pictures::file_pixels(&path).map(|_| ThreadPicture::file(path, alt)),
        Prose::Data(format, base64) => pictures::data_image(format, base64).map(|image| ThreadPicture::bytes(image, alt)),
        Prose::Refused => None,
    }
}

/// The pictures that stand alone on a line of some words, as `(alt, address)`: `![alt](address)` and nothing else on the line, and not inside a block of code.
fn picture_lines(text: &str) -> impl Iterator<Item = (&str, &str)> + '_ {
    let mut fenced = false;
    text.lines().filter_map(move |line| {
        let line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fenced = !fenced;
            return None;
        }
        if fenced {
            return None;
        }
        let (alt, rest) = line.strip_prefix("![")?.split_once("](")?;
        let url = rest.strip_suffix(')')?;
        (!url.contains(char::is_whitespace)).then_some((alt, url))
    })
}

/// A file that went along with a message of the person, when the Thread shows it as a picture and it is one.
fn sent_picture(file: &str) -> Option<ThreadPicture> {
    if media_row::look_of(file, false) != Shape::Thumb {
        return None;
    }
    let path = PathBuf::from(file);
    pictures::file_pixels(&path)?;
    Some(ThreadPicture::file(path, ""))
}

/// Every picture of a Thread, the newest first and at most `MOST`. They are looked for in what the Thread shows as pictures: the files of the person's messages, the lines of the
/// agent's words that are a picture and nothing else, the pictures that the card of a tool draws (what it printed that is a picture, `chat::picture_address`) and the pictures of a
/// question. Nothing here asks the network, and a file is looked at only as far as its head.
pub(crate) fn thread_pictures(items: &[chat::Item]) -> Vec<ThreadPicture> {
    let mut found = Found::default();
    for item in items {
        match item {
            chat::Item::User { files, .. } => files.iter().filter_map(|file| sent_picture(file)).for_each(|picture| found.add(picture)),
            chat::Item::Said(text) => picture_lines(text).filter_map(|(alt, url)| picture_at(url, alt)).for_each(|picture| found.add(picture)),
            chat::Item::Tool(tool) => {
                let printed = if tool.whole.is_empty() { &tool.details } else { &tool.whole };
                printed
                    .iter()
                    .filter_map(|line| match line {
                        Detail::Output(text) => chat::picture_address(text),
                        _ => None,
                    })
                    .filter_map(|url| picture_at(url, ""))
                    .for_each(|picture| found.add(picture));
            }
            chat::Item::Ask(ask) => ask.shape.pictures.iter().filter_map(pictures::viewable).for_each(|picture| found.add(picture)),
            _ => {}
        }
    }
    let mut list = found.list;
    list.reverse();
    list.truncate(MOST);
    list
}

impl ChatView {
    /// The pictures of this Thread, for its gallery (`thread_pictures`).
    pub(crate) fn gallery_pictures(&self, cx: &App) -> Vec<ThreadPicture> {
        self.terminal.read(cx).chat().map(|log| thread_pictures(&log.items)).unwrap_or_default()
    }
}

// ---- the sheet -------------------------------------------------------------------------------------------------------------

/// What the gallery asks of the window that holds it.
#[derive(Clone, Debug)]
pub enum GalleryEvent {
    /// This picture is to be shown as large as the window goes.
    View(ThreadPicture),
}

pub struct PictureGallery {
    pictures: Rc<Vec<ThreadPicture>>,
    theme: Theme,
    focus: FocusHandle,
    /// Where the keyboard was when the sheet opened, to give it back.
    back_to: Option<FocusHandle>,
    /// The tile that the keys are on.
    lit: usize,
    /// How many tiles a row of the last frame held: what Up and Down move by, and what the row of a tile is worked out with.
    columns: Rc<Cell<usize>>,
    scroll: UniformListScrollHandle,
}

impl EventEmitter<gpui_kit::DismissEvent> for PictureGallery {}
impl EventEmitter<GalleryEvent> for PictureGallery {}

impl gpui_kit::Focusable for PictureGallery {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PictureGallery {
    /// A gallery of these pictures, the first of them lit. The sheet takes the keyboard when the window asks it to (`take_keyboard`).
    pub fn new(pictures: Vec<ThreadPicture>, theme: Theme, back_to: Option<FocusHandle>, cx: &mut Context<Self>) -> Self {
        PictureGallery { pictures: Rc::new(pictures), theme, focus: cx.focus_handle(), back_to, lit: 0, columns: Rc::new(Cell::new(1)), scroll: UniformListScrollHandle::new() }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// Takes the keyboard, so that the keys of the sheet are the ones it gets.
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    /// Puts the sheet away: the keyboard goes back to where it was, and whoever holds the sheet is told by its `DismissEvent`.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(back) = self.back_to.take() {
            window.focus(&back, cx);
        }
        cx.emit(gpui_kit::DismissEvent);
    }

    /// The keys are on this tile, whose row is brought into view.
    fn light(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.pictures.is_empty() {
            return;
        }
        self.lit = at.min(self.pictures.len() - 1);
        self.scroll.scroll_to_item(self.lit / self.columns.get().max(1), ScrollStrategy::Nearest);
        cx.notify();
    }

    /// The picture that the keys are on is shown as large as the window goes.
    fn show_lit(&mut self, cx: &mut Context<Self>) {
        if let Some(picture) = self.pictures.get(self.lit) {
            cx.emit(GalleryEvent::View(picture.clone()));
        }
    }

    fn on_key(&mut self, event: &gpui_kit::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        // What a key with Command or Control on it asks is the window's, not the sheet's.
        if modifiers.platform || modifiers.control || modifiers.alt {
            return;
        }
        // The arrows come round at the ends as those of every list do, and a key that is held stops there (`controls::walk`).
        let (lit, row, count, held) = (self.lit, self.columns.get().max(1), self.pictures.len(), event.is_held);
        match event.keystroke.key.as_str() {
            "escape" => self.close(window, cx),
            key @ ("left" | "right") => self.light(crate::controls::walk(key, lit, count, held).unwrap_or(lit), cx),
            key @ ("up" | "down") => self.light(tile_in_column(key, lit, row, count, held), cx),
            "home" => self.light(0, cx),
            "end" => self.light(count.saturating_sub(1), cx),
            "enter" | "space" => self.show_lit(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// What a script reads of the sheet: how many pictures it lists and the tile that the keys are on.
    pub fn describe(&self) -> String {
        format!("picture gallery: {} pictures, lit {}\n", self.pictures.len(), self.lit)
    }

    /// What a tile says under its picture: the name of its file, or the words that it was given.
    fn caption(picture: &ThreadPicture) -> String {
        let name = match &picture.of {
            Of::File(path) => path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
            Of::Bytes(_) => picture.alt.trim().to_string(),
        };
        let name = if name.is_empty() { tr!("Picture").to_string() } else { name };
        crate::graphemes::head(&name, 60).to_string()
    }
}

/// The tile that Up or Down takes the keys to from the tile `at`, in a grid of `count` tiles with `row` of them to a line: the next one of its column, which is the tile a whole line
/// away. From the last tile of the column Down comes round to the first and from the first Up to the last, as the arrows of every list do, unless the key is `held`: it stops there. A last
/// line that is short has no tile in some columns, so those columns end a line sooner.
fn tile_in_column(key: &str, at: usize, row: usize, count: usize, held: bool) -> usize {
    let Some(last) = count.checked_sub(1) else { return 0 };
    let row = row.max(1);
    let at = at.min(last);
    let top = at % row;
    let bottom = at + (last - at) / row * row;
    match key {
        "down" if at < bottom => at + row,
        "down" => if held { at } else { top },
        "up" if at > top => at - row,
        "up" => if held { at } else { bottom },
        _ => at,
    }
}

/// The tile of the picture `at`: its picture in a well, and under it what it is called. A press on it shows the picture (`this` is told, as the keys tell it).
fn tile(picture: &ThreadPicture, at: usize, lit: bool, theme: Theme, this: &Entity<PictureGallery>) -> AnyElement {
    let this = this.clone();
    let well = design::fill(&theme, Tone::Sunken);
    let faint = theme.text_faint;
    // A file is held at the size of its tile and not of its file (`source_fitted`): a screenful of tiles of Retina screenshots was a screenful of pictures of 20 MB each.
    let source = match &picture.of {
        Of::File(path) => crate::picture_cache::source_fitted(path.clone(), (TILE_W, TILE_H)),
        Of::Bytes(image) => crate::picture_cache::source_of_bytes(image),
    };
    let gone = move || div().size_full().flex().items_center().justify_center().child(glyph(assets::FILE_IMAGE, crate::controls::ICON, faint)).into_any_element();
    let face = div()
        .relative()
        .w_full()
        .h(px(TILE_H))
        .shaped(Form::Mark)
        .bg(well)
        .child(img(source).absolute().inset_0().size_full().shaped(Form::Mark).object_fit(ObjectFit::Cover).with_fallback(gone))
        .child(div().absolute().inset_0().shaped(Form::Mark).edged(design::edge_on(&theme, well)));
    let words = PictureGallery::caption(picture);
    let tile = div()
        .id(("gallery-tile", at))
        .flex_none()
        .w(px(TILE_W + 2.0 * design::XS))
        .p(px(design::XS))
        .flex()
        .flex_col()
        .gap(px(design::XS))
        .shaped(Form::Tile)
        .cursor_pointer()
        .lit_shaped(&theme, Lit::Card)
        .when(lit, |tile| tile.selected_tone(&theme, Tone::Floating))
        .on_click(move |_: &ClickEvent, _, cx| {
            this.update(cx, |this, cx| {
                this.lit = at;
                this.show_lit(cx);
            })
        })
        .child(face)
        .child(div().w_full().truncate().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(words)));
    crate::probe::named(tile, move || format!("gallery-tile-{at}")).into_any_element()
}

impl Render for PictureGallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let close = {
            let this = cx.entity();
            move |window: &mut Window, cx: &mut App| this.update(cx, |this, cx| this.close(window, cx))
        };
        let close_button = crate::probe::named(
            crate::controls::icon_button("gallery-close", assets::CLOSE, theme).tip(tr!("Close"), Some(tr!("Esc"))).on_click(move |_: &ClickEvent, window, cx| close(window, cx)),
            || "gallery-close".to_string(),
        );
        let count = self.pictures.len();
        let details = if count == 0 { String::new() } else { tr_n!(count, "{n} picture", "{n} pictures") };
        let (room_left, room_right) = bar_room(crate::caption::windows_window(), crate::caption::room(window));
        let bar = div()
            .w_full()
            .h(px(BAR_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::SM))
            .pl(px(room_left))
            .pr(px(room_right))
            .border_b_1()
            .border_color(theme.overlay_border)
            .child(crate::probe::named(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(THREAD_META))
                    .text_color(dim(theme))
                    .child(SharedString::from(if details.is_empty() { tr!("Pictures of this Thread").to_string() } else { format!("{}  \u{b7}  {details}", tr!("Pictures of this Thread")) })),
                || "gallery-title".to_string(),
            ))
            .child(close_button);

        // As many tiles to a row as the width holds, which is what Up and Down move by.
        let width = f32::from(window.viewport_size().width) - 2.0 * SIDE;
        let across = TILE_W + 2.0 * design::XS;
        let columns = (((width + GAP) / (across + GAP)).floor() as usize).max(1);
        self.columns.set(columns);

        let body: AnyElement = if count == 0 {
            crate::probe::named(
                div().size_full().flex().items_center().justify_center().text_size(px(THREAD_ROW)).text_color(dim(theme)).child(tr!("No pictures in this Thread yet")),
                || "gallery-empty".to_string(),
            )
            .into_any_element()
        } else {
            // The rows are of one height, so that the list builds the ones in view and no others; the handle brings the row of the tile that the keys are on into view by its number.
            let (pictures, lit, this) = (self.pictures.clone(), self.lit, cx.entity());
            uniform_list("gallery-scroll", count.div_ceil(columns), move |rows, _, _| {
                rows.map(|row| {
                    let first = row * columns;
                    let last = (first + columns).min(pictures.len());
                    div().flex().items_start().gap(px(GAP)).pb(px(GAP)).children((first..last).map(|at| tile(&pictures[at], at, at == lit, theme, &this)))
                })
                .collect::<Vec<_>>()
            })
            .track_scroll(&self.scroll)
            .size_full()
            .pt(px(SIDE))
            .px(px(SIDE))
            .pb(px(SIDE - GAP))
            .into_any_element()
        };

        crate::probe::named(
            div()
                .id("gallery")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .bg(theme.overlay)
                .flex()
                .flex_col()
                .track_focus(&self.focus)
                .key_context("PictureGallery")
                .on_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| this.on_key(event, window, cx)))
                .child(bar)
                .child(div().relative().flex_1().min_h_0().w_full().child(body)),
            || "gallery".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::tile_in_column;

    #[test]
    fn up_and_down_walk_the_column_of_a_tile_and_come_round_at_its_ends_unless_the_key_is_held() {
        // Ten tiles, four to a line: [0 1 2 3] [4 5 6 7] [8 9]. The columns of 2 and 3 end a line sooner than those of 0 and 1.
        for (key, at, held, to) in [
            ("down", 0, false, 4),
            ("down", 4, false, 8),
            ("down", 8, false, 0),
            ("down", 6, false, 2),
            ("up", 2, false, 6),
            ("up", 0, false, 8),
            ("up", 5, false, 1),
            ("down", 8, true, 8),
            ("down", 6, true, 6),
            ("up", 0, true, 0),
            ("left", 5, false, 5),
        ] {
            assert_eq!(tile_in_column(key, at, 4, 10, held), to, "{key} from {at}, held {held}");
        }
        // A grid of one tile to a line is a plain list, and a gallery of none has no place to go.
        assert_eq!(tile_in_column("down", 2, 1, 3, false), 0);
        assert_eq!(tile_in_column("up", 0, 1, 3, false), 2);
        assert_eq!(tile_in_column("down", 0, 4, 0, false), 0);
    }
}

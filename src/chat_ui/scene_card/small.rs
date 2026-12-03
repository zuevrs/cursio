//! The pictures of the scene card, kept at the size of a tile.
//!
//! The layers of a scene are drawn from the bounded cache of pictures (`picture_cache`) at the size of their files, and the card draws every layer of every scene at once: a list of twenty scenes is some
//! four hundred and fifty pictures behind tiles that are a hundred points across. They were all in use, so none of them could be let go, and the decoded pixels of the card came to 581 MiB. Here a picture is
//! read, shrunk to what its tile can show (never made larger than it is) and only that is kept, mended at its edge as a layer is (`picture_cache::bled_bytes`): a few dozen kilobytes for each, held by a cache of
//! this card's own that never holds more than `ROOM` says. The row of Settings draws a scene in a box that is smaller than a tile, and takes the same pictures.
//!
//! A picture is read and shrunk on a thread of the background, and the view that asked for it is drawn again when it is in. The size it is kept at is made from the size of a tile (`TILE`) and the scale of
//! the screen and of the window's interface, in steps (`STEP`), and never from the box that a frame happens to draw it in, so that a window that is made narrower does not read every picture again.

use super::TILE;
use crate::picture_cache::{self, Picture};
use crate::widgets;
use gpui_kit::{App, BorrowAppContext as _, EntityId, Global, ImageCacheError, ImageSource, RenderImage, Window};
use image::imageops::{self, FilterType};
use image::{Frame, RgbaImage};
use std::collections::HashMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How much the cache may hold, in bytes of decoded pixels. Up to `soft` it keeps what was drawn lately and lets go of what has been idle for `recent` (a card that is shut and a row of Settings
/// that draws a few pictures); over `hard` it lets the one drawn longest ago go whatever it is, so that a plugin with more scenes than any card has room for cannot make the window large (the card
/// then draws some of its pictures again at every frame, which is a slow card and no large one).
#[derive(Clone, Copy)]
pub(super) struct Room {
    pub soft: usize,
    pub hard: usize,
    pub recent: Duration,
}

/// The card's twenty scenes are about 45 MiB at a retina screen's size, so the soft bound has room for them and for the next plugin's, and the hard one for three times as much.
pub(super) const ROOM: Room = Room { soft: 64 << 20, hard: 192 << 20, recent: Duration::from_secs(2) };

/// The steps, in pixels, that the size a picture is kept at is rounded up to: a tile's size at 1.5 times the screen's scale and at 2 are not two sizes to read a picture at.
const STEP: u32 = 16;

/// How a picture lies in the place that it is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lay {
    /// A whole picture that covers its box as `ObjectFit::Cover` does: scaled until both sides are filled, what is outside the box cut.
    Cover,
    /// A part of a canvas: stretched to the frame it lies in.
    Fill,
}

/// What a picture is asked for by: where it is read from, how it lies and the room, in pixels, that it is drawn in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    path: PathBuf,
    lay: Lay,
    width: u32,
    height: u32,
}

/// The size, in device pixels, of a box that is `points` across and down (at the scale of the interface, which `points` do not have yet) on a screen that has `scale` pixels to a point, rounded up to
/// `STEP`. A box that is not a size (not a number, nought or less) is one step.
pub fn room_in_pixels(points: (f32, f32), scale: f32) -> (u32, u32) {
    let up = |length: f32| -> u32 {
        let pixels = length * scale;
        if !pixels.is_finite() || pixels <= 0.0 {
            return STEP;
        }
        // A box beyond what a picture can be is not one that a tile has.
        let pixels = pixels.min(16_384.0).ceil() as u32;
        pixels.div_ceil(STEP) * STEP
    };
    (up(points.0), up(points.1))
}

/// The size that a picture that is `have` pixels across and down is kept at when it lies as `lay` in a room of `room` pixels: the size at which its tile shows every pixel it has, and never a larger one,
/// since a picture that is smaller than its room is drawn larger by the screen and not by this cache. A cover keeps the shape of the picture and has both sides at least as long as the room's;
/// a fill is as long as the room's sides, each side by itself.
pub fn kept_size(have: (u32, u32), lay: Lay, room: (u32, u32)) -> (u32, u32) {
    let (have_w, have_h) = (have.0.max(1), have.1.max(1));
    let (room_w, room_h) = (room.0.max(1), room.1.max(1));
    match lay {
        Lay::Fill => (have_w.min(room_w), have_h.min(room_h)),
        Lay::Cover => {
            // The share of the picture that covers the room: the greater of the two shares, so that neither side is short of it.
            let share = (f64::from(room_w) / f64::from(have_w)).max(f64::from(room_h) / f64::from(have_h));
            if share >= 1.0 {
                (have_w, have_h)
            } else {
                (((f64::from(have_w) * share).ceil() as u32).clamp(1, have_w), ((f64::from(have_h) * share).ceil() as u32).clamp(1, have_h))
            }
        }
    }
}

/// The pixels of `picture` (colour first, alpha last) at `to`, shrunk by the mean of the texels that fall in each new one, each as much as it can be seen: a see-through texel is black in most files,
/// and a mean that took its colour in would run a dark line along every edge of a layer that is cut out of its background. The picture itself where it is that size already.
pub fn shrunk(picture: RgbaImage, to: (u32, u32)) -> RgbaImage {
    if to.0 == 0 || to.1 == 0 || (picture.width(), picture.height()) == to {
        return picture;
    }
    let mut weighted = picture;
    for pixel in weighted.pixels_mut() {
        let alpha = u32::from(pixel.0[3]);
        for part in 0..3 {
            pixel.0[part] = ((u32::from(pixel.0[part]) * alpha + 127) / 255) as u8;
        }
    }
    let mut smaller = imageops::resize(&weighted, to.0, to.1, FilterType::Triangle);
    for pixel in smaller.pixels_mut() {
        let alpha = u32::from(pixel.0[3]);
        if alpha == 0 {
            pixel.0 = [0; 4];
            continue;
        }
        for part in 0..3 {
            pixel.0[part] = ((u32::from(pixel.0[part]) * 255 + alpha / 2) / alpha).min(255) as u8;
        }
    }
    smaller
}

/// The picture in the file as the card keeps it: read, checked for the size its head says (`plugin_proto::picture::MOST_PIXELS`, as the window checked it when it read the scene), shrunk to what
/// `key` is for, put into the order of colours that the graphics card takes (blue, green, red, alpha, as GPUI's own loader does) and mended at its edge. None where the file cannot be read or is not a picture.
fn decode(key: &Key) -> Option<RenderImage> {
    let mut bytes = Vec::new();
    std::fs::File::open(&key.path).ok()?.take(crate::plugin_proto::MAX_PICTURE_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > crate::plugin_proto::MAX_PICTURE_BYTES {
        return None;
    }
    let (width, height) = image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    if u64::from(width) * u64::from(height) > crate::plugin_proto::picture::MOST_PIXELS {
        return None;
    }
    let decoded = image::load_from_memory(&bytes).ok()?.into_rgba8();
    drop(bytes);
    let to = kept_size((decoded.width(), decoded.height()), key.lay, (key.width, key.height));
    let mut pixels = shrunk(decoded, to).into_raw();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let pixels = picture_cache::bled_bytes(&pixels, to.0 as usize, to.1 as usize).unwrap_or(pixels);
    Some(RenderImage::new(vec![Frame::new(RgbaImage::from_raw(to.0, to.1, pixels)?)]))
}

/// What the cache has of one picture.
enum State {
    /// Being read: the views that asked, to be drawn again when it is in.
    Reading(Vec<EntityId>),
    Ready(Arc<RenderImage>),
    /// The file cannot be read or is not a picture: a layer that is left out, as the Thread leaves it out.
    Unreadable,
}

struct Entry {
    state: State,
    /// When a frame last asked for it.
    drawn: Instant,
}

/// The pictures of the card, for the whole app.
#[derive(Default)]
pub struct Small {
    held: HashMap<Key, Entry>,
}

impl Global for Small {}

/// How many of the pictures at the front of the list go, the one drawn longest ago first; each is its weight in bytes and how long ago it was drawn. They go while the whole is over `hard`, and while it is
/// over `soft` and the next has been idle for `recent`.
pub(super) fn how_many_go(held: &[(usize, Duration)], room: Room) -> usize {
    let mut weight: usize = held.iter().map(|&(bytes, _)| bytes).sum();
    let mut gone = 0;
    while gone < held.len() && (weight > room.hard || (weight > room.soft && held[gone].1 >= room.recent)) {
        weight -= held[gone].0;
        gone += 1;
    }
    gone
}

/// The bytes of the pixels of a picture.
fn weight_of(image: &RenderImage) -> usize {
    (0..image.frame_count()).map(|frame| image.as_bytes(frame).map_or(0, <[u8]>::len)).sum()
}

impl Small {
    /// The picture for the frame being drawn: held, or begun to be read (the view that is being drawn is told when it is in).
    fn load(&mut self, key: &Key, view: EntityId, cx: &mut App) -> Picture {
        let now = widgets::now();
        if let Some(entry) = self.held.get_mut(key) {
            entry.drawn = now;
            return match &mut entry.state {
                State::Ready(image) => Picture::Ready(image.clone()),
                State::Unreadable => Picture::Unreadable,
                State::Reading(views) => {
                    if !views.contains(&view) {
                        views.push(view);
                    }
                    Picture::Reading
                }
            };
        }
        self.held.insert(key.clone(), Entry { state: State::Reading(vec![view]), drawn: now });
        let wanted = key.clone();
        let read = cx.background_executor().spawn({
            let wanted = wanted.clone();
            async move { decode(&wanted) }
        });
        cx.spawn(async move |cx| {
            let decoded = read.await;
            cx.update(|cx| arrived(cx, wanted, decoded));
        })
        .detach();
        Picture::Reading
    }

    /// Lets the pictures that are over the bound go, and gives their textures back to every window: GPUI keeps a texture until it is told to drop it.
    fn let_go(&mut self, room: Room, cx: &mut App) {
        let now = widgets::now();
        // The pictures that are in, the one drawn longest ago first; one that is being read weighs nothing and is never let go.
        let mut ready: Vec<(Instant, usize, Key)> = self
            .held
            .iter()
            .filter_map(|(key, entry)| match &entry.state {
                State::Ready(image) => Some((entry.drawn, weight_of(image), key.clone())),
                _ => None,
            })
            .collect();
        ready.sort_by_key(|(drawn, _, _)| *drawn);
        let facts: Vec<(usize, Duration)> = ready.iter().map(|(drawn, bytes, _)| (*bytes, now.saturating_duration_since(*drawn))).collect();
        for (_, _, key) in ready.into_iter().take(how_many_go(&facts, room)) {
            if let Some(Entry { state: State::Ready(image), .. }) = self.held.remove(&key) {
                cx.drop_image(image, None);
            }
        }
    }
}

/// A picture that was being read is in, or could not be: it is held, what is over the bound goes, and the views that asked for it are drawn again.
fn arrived(cx: &mut App, key: Key, decoded: Option<RenderImage>) {
    if !cx.has_global::<Small>() {
        return;
    }
    cx.update_global::<Small, _>(|small, cx| {
        let Some(entry) = small.held.get_mut(&key) else { return };
        let views = match &mut entry.state {
            State::Reading(views) => std::mem::take(views),
            _ => return,
        };
        entry.state = match decoded {
            Some(image) => State::Ready(Arc::new(image)),
            None => State::Unreadable,
        };
        // It is wanted as it arrives: it is counted as drawn now, or a card that is over the soft bound would let it go before it was drawn once.
        entry.drawn = widgets::now();
        small.let_go(ROOM, cx);
        for view in views {
            cx.notify(view);
        }
    });
}

fn ask(key: &Key, window: &Window, cx: &mut App) -> Picture {
    if !cx.has_global::<Small>() {
        cx.set_global(Small::default());
    }
    let view = window.current_view();
    cx.update_global::<Small, _>(|small, cx| small.load(key, view, cx))
}

/// The room of a tile in pixels, on this window's screen and at this interface's scale.
fn tile_room(window: &Window) -> (u32, u32) {
    room_in_pixels(TILE, window.scale_factor() * crate::scale::factor())
}

/// For `img(...)`: the picture in the file at `path` as a layer that covers a tile, kept at the size of a tile. A layer that cannot be read is an error, and the `img` that asked draws what it has for one.
pub fn cover(path: impl Into<PathBuf>) -> ImageSource {
    let path = path.into();
    ImageSource::Custom(Arc::new(move |window: &mut Window, cx: &mut App| {
        let (width, height) = tile_room(window);
        match ask(&Key { path: path.clone(), lay: Lay::Cover, width, height }, window, cx) {
            Picture::Reading => None,
            Picture::Unreadable => Some(Err(ImageCacheError::Asset("a picture of a scene that cannot be read".into()))),
            Picture::Ready(image) => Some(Ok(image)),
        }
    }))
}

/// The picture in the file at `path`, as a whole picture that covers a tile, for the frame being painted: what `made_of` measures a scene's first picture by.
pub fn covering(path: &Path, window: &mut Window, cx: &mut App) -> Picture {
    let (width, height) = tile_room(window);
    ask(&Key { path: path.to_path_buf(), lay: Lay::Cover, width, height }, window, cx)
}

/// The picture in the file at `path`, as a part of a canvas that lies in a frame of `frame` points across and down in a tile, for the frame being painted: kept at the size of that frame.
pub fn filling(path: &Path, frame: (f32, f32), window: &mut Window, cx: &mut App) -> Picture {
    let (width, height) = room_in_pixels(frame, window.scale_factor() * crate::scale::factor());
    ask(&Key { path: path.to_path_buf(), lay: Lay::Fill, width, height }, window, cx)
}

/// What the cache holds now: each picture's file and the size it is kept at. For the tests that say what a card keeps.
#[cfg(test)]
pub(crate) fn held(cx: &App) -> Vec<(PathBuf, (u32, u32))> {
    let Some(small) = cx.try_global::<Small>() else { return Vec::new() };
    small
        .held
        .iter()
        .filter_map(|(key, entry)| match &entry.state {
            State::Ready(image) => {
                let size = image.size(0);
                Some((key.path.clone(), (u32::try_from(size.width.0).unwrap_or(0), u32::try_from(size.height.0).unwrap_or(0))))
            }
            _ => None,
        })
        .collect()
}

/// Whether the cache has anything of the file at `path`, read or being read or found unreadable: what the tests that say which pictures a screen asked for ask.
#[cfg(test)]
pub(crate) fn holds(cx: &App, path: &Path) -> bool {
    cx.try_global::<Small>().is_some_and(|small| small.held.keys().any(|key| key.path == path))
}

/// The bytes of pixels that the cache holds now.
#[cfg(test)]
pub(crate) fn weight(cx: &App) -> usize {
    let Some(small) = cx.try_global::<Small>() else { return 0 };
    small.held.values().map(|entry| if let State::Ready(image) = &entry.state { weight_of(image) } else { 0 }).sum()
}

#[cfg(test)]
#[path = "small_tests.rs"]
mod tests;

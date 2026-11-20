//! A bounded cache for the pictures that Cursio shows from a file path.
//!
//! GPUI keeps every picture that `img(path)` has drawn for as long as the app lives: its decoded pixels (a Retina screenshot is about
//! 20 MB, a 12-megapixel photo about 48 MB) in a table that is never emptied, and a texture on the graphics card that is never given
//! back. A week of work that looks at a hundred and forty screenshots in Threads would add almost 3 GB to the window until it is quit.
//! Every picture of a path that Cursio shows (the attachments and media rows of a Thread, its hover picture, the Files preview, the
//! chips of the quick entry bar, the pictures inside an answer) takes `source` instead: the pictures drawn last are kept, the ones
//! drawn longest ago go (their pixels and their texture), and a picture that is looked at again later is simply read again.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{App, BorrowAppContext as _, Global, ImageCacheError, ImageCacheItem, ImageSource, RenderImage, Resource, Window};

/// Most pictures held at once. A Thread puts a few dozen on the screen at the very most (a row of attachments, the pictures of a long
/// answer), so this is a screenful and more, to scroll back over without reading a file again.
pub const MOST: usize = 48;

/// The pictures drawn last that are never let go for the sake of their weight, whatever they weigh. What is on the screen has to stay
/// loaded: a picture that was let go while it is drawn is read again at the next frame, and would never come to be shown.
pub const SAFE: usize = 12;

/// Most decoded pixels held at once (256 MiB: twelve Retina screenshots). A card with a few gigabytes of pictures behind it is slow
/// for everything else, and a picture of the week before is a short read from the disk.
pub const MOST_BYTES: usize = 256 << 20;

/// A picture drawn within this long is never let go either. A window that has more pictures in view than `SAFE` would otherwise lose
/// the first of them to the last in the very frame that draws them, and read them all again at every frame without end.
pub const RECENT: Duration = Duration::from_secs(2);

const _: () = assert!(SAFE < MOST);

/// One picture that is held: where it is read from, what GPUI made of it, and when a frame last asked for it.
struct Held {
    path: PathBuf,
    item: ImageCacheItem,
    drawn: Instant,
}

/// The pictures held for the whole app, the one drawn longest ago first. A frame that draws a picture moves it to the end.
#[derive(Default)]
pub struct Pictures {
    held: Vec<Held>,
}

impl Global for Pictures {}

/// What `how_many_go` is told of the room that there is.
#[derive(Clone, Copy)]
pub(crate) struct Room {
    pub most: usize,
    pub safe: usize,
    pub most_bytes: usize,
    pub recent: Duration,
}

pub(crate) const ROOM: Room = Room { most: MOST, safe: SAFE, most_bytes: MOST_BYTES, recent: RECENT };

/// How many pictures at the front of the list go, given the weight in bytes of each and how long ago it was drawn (the list is the
/// one drawn longest ago first, so the ones not drawn lately are the first ones). They go while there are too many or too many
/// bytes, never one of the last `safe` and never one that was drawn within `recent`: a window with more in view than that is kept
/// whole, and the weight above the bound goes when they are no longer in view.
pub(crate) fn how_many_go(held: &[(usize, Duration)], room: Room) -> usize {
    let mut weight: usize = held.iter().map(|&(bytes, _)| bytes).sum();
    let idle = held.iter().take_while(|&&(_, ago)| ago >= room.recent).count();
    let may_go = idle.min(held.len().saturating_sub(room.safe));
    let mut gone = 0;
    while gone < may_go && (held.len() - gone > room.most || weight > room.most_bytes) {
        weight -= held[gone].0;
        gone += 1;
    }
    gone
}

/// The bytes of the pixels of a picture that was decoded, over all its frames (a GIF has one for each).
fn weight_of(image: &RenderImage) -> usize {
    (0..image.frame_count()).map(|frame| image.as_bytes(frame).map_or(0, <[u8]>::len)).sum()
}

impl Pictures {
    /// The picture of `path` for the frame being drawn, or none while it is read: it is held, or begins to be.
    fn load(&mut self, path: &Path, resource: &Resource, window: &mut Window, cx: &mut App) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let now = crate::widgets::now();
        let mut held = match self.held.iter().position(|held| held.path == path) {
            Some(at) => self.held.remove(at),
            None => Held { path: path.to_path_buf(), item: ImageCacheItem::new(resource, cx), drawn: now },
        };
        held.drawn = now;
        let picture = held.item.use_image(window);
        self.held.push(held);
        self.let_go(ROOM, window, cx);
        picture
    }

    /// Lets the pictures that are over the bound go, and gives their textures back to every window: GPUI keeps a texture until it is
    /// told to drop it, and a picture that came back later is uploaded again.
    fn let_go(&mut self, room: Room, window: &mut Window, cx: &mut App) {
        if self.held.len() <= room.safe {
            return;
        }
        let now = crate::widgets::now();
        let facts: Vec<(usize, Duration)> = self
            .held
            .iter()
            .map(|held| (held.item.get().and_then(Result::ok).map_or(0, |image| weight_of(&image)), now.saturating_duration_since(held.drawn)))
            .collect();
        let gone = how_many_go(&facts, room);
        for held in self.held.drain(..gone) {
            if let Some(Ok(image)) = held.item.get() {
                cx.drop_image(image, Some(&mut *window));
            }
        }
    }
}

/// The picture in the file at `path`, for `img(picture_cache::source(path))`, held by the bounded cache above and not by GPUI's own.
pub fn source(path: impl Into<PathBuf>) -> ImageSource {
    let path: PathBuf = path.into();
    let resource = Resource::from(path.clone());
    ImageSource::Custom(Arc::new(move |window: &mut Window, cx: &mut App| {
        if !cx.has_global::<Pictures>() {
            cx.set_global(Pictures::default());
        }
        cx.update_global::<Pictures, _>(|pictures, cx| pictures.load(&path, &resource, window, cx))
    }))
}

/// Whether the cache holds the picture of the file at `path` now: for the test that says which pictures a screen asked for.
#[cfg(test)]
pub(crate) fn holds(cx: &App, path: &Path) -> bool {
    cx.try_global::<Pictures>().is_some_and(|pictures| pictures.held.iter().any(|held| held.path == path))
}

/// What a picture of a file is in the frame being painted, for a painter that puts the pixels on the screen itself and not through `img`.
#[derive(Clone)]
pub enum Picture {
    /// The file is still being read and decoded: the window is asked for a frame when that is done.
    Reading,
    /// The file cannot be read, or is not a picture that the decoder takes.
    Unreadable,
    /// The decoded picture, held by the same bounded cache as the pictures of `source`.
    Ready(Arc<RenderImage>),
}

/// The picture in the file at `path` for the frame being painted, held by the bounded cache above exactly as `source` holds it: the same entry, the same bound, the same ending. The window
/// that is being painted is told when a picture that was being read is ready.
pub fn loaded(path: &Path, window: &mut Window, cx: &mut App) -> Picture {
    if !cx.has_global::<Pictures>() {
        cx.set_global(Pictures::default());
    }
    let resource = Resource::from(path.to_path_buf());
    match cx.update_global::<Pictures, _>(|pictures, cx| pictures.load(path, &resource, window, cx)) {
        None => Picture::Reading,
        Some(Err(_)) => Picture::Unreadable,
        Some(Ok(image)) => Picture::Ready(image),
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "offscreen"))]
mod window_tests;

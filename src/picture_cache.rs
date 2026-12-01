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
use image::{Frame, RgbaImage};

/// Most pictures held at once. A Thread puts a few dozen on the screen at the very most (a row of attachments, the pictures of a long
/// answer), and a scene made of parts has up to sixty-four pictures of its own, of which the ones in a pose that is not shown for a while are not drawn: with fewer held than the scene has, the
/// ones that were idle for two seconds were let go and read, decoded and mended again, on the thread that draws, each time the loop of the scene brought them back. So this is a scene and a
/// screenful besides, to scroll back over without reading a file again.
pub const MOST: usize = 96;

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
    /// The picture as the layers of a scene are drawn from it (`bled`), made when the first of them asks and kept beside the original, which stays what every other picture is drawn from. None
    /// until a layer asks; then the mended picture, or none when the picture had nothing to mend and the original is the one drawn.
    mended: Option<Option<Arc<RenderImage>>>,
}

impl Held {
    /// The bytes of the decoded pixels that this picture holds: the original's and the mended copy's.
    fn weight(&self) -> usize {
        let original = self.item.get().and_then(Result::ok).map_or(0, |image| weight_of(&image));
        original + self.mended.iter().flatten().map(|image| weight_of(image)).sum::<usize>()
    }
}

/// How many mended copies are remembered by the pixels they were made from (`Pictures::made`).
const MOST_MADE: usize = 16;

/// The pictures held for the whole app, the one drawn longest ago first. A frame that draws a picture moves it to the end.
#[derive(Default)]
pub struct Pictures {
    held: Vec<Held>,
    /// The mended copies that were made lately, each by a number made of the pixels of the picture it was made from (`fingerprint`), the oldest first: none where the picture had nothing to mend.
    /// A copy is remembered weakly, so it is only found while some entry of `held` still has it, and this keeps no pixels alive.
    made: Vec<(u64, Option<std::sync::Weak<RenderImage>>)>,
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
    /// The picture of `path` for the frame being drawn, or none while it is read: it is held, or begins to be. For `layer` (a layer of a plugin's scene) it is the picture with its edge mended (`bled`).
    fn load(&mut self, path: &Path, resource: &Resource, layer: bool, window: &mut Window, cx: &mut App) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let now = crate::widgets::now();
        let mut held = match self.held.iter().position(|held| held.path == path) {
            Some(at) => self.held.remove(at),
            None => Held { path: path.to_path_buf(), item: ImageCacheItem::new(resource, cx), drawn: now, mended: None },
        };
        held.drawn = now;
        let picture = match held.item.use_image(window) {
            Some(Ok(image)) if layer => {
                let mended = held.mended.get_or_insert_with(|| self.mended_of(&image));
                Some(Ok(mended.clone().unwrap_or(image)))
            }
            other => other,
        };
        self.held.push(held);
        self.let_go(ROOM, window, cx);
        picture
    }

    /// The mended copy of `image` (`bled`), made once for the pictures that have the same pixels and are held together (b2966): a second scene whose layer is the very same picture under another
    /// file name is drawn from the copy that the first made and pays nothing for it, where it had to run the whole mending again on the thread that draws. The two entries then hold one
    /// copy, so the bound of the cache counts it twice, which only lets pictures go a little sooner.
    fn mended_of(&mut self, image: &RenderImage) -> Option<Arc<RenderImage>> {
        let key = fingerprint(image);
        if let Some((_, copy)) = self.made.iter().find(|(known, _)| *known == key) {
            // A picture that had nothing to mend has nothing to give; a copy that nothing holds any more is made again.
            match copy.as_ref().map(std::sync::Weak::upgrade) {
                None => return None,
                Some(Some(copy)) => return Some(copy),
                Some(None) => {}
            }
        }
        let copy = bled(image).map(Arc::new);
        self.made.retain(|(known, kept)| *known != key && kept.as_ref().is_none_or(|kept| kept.strong_count() > 0));
        if self.made.len() >= MOST_MADE {
            self.made.remove(0);
        }
        self.made.push((key, copy.as_ref().map(Arc::downgrade)));
        copy
    }

    /// Lets the pictures that are over the bound go, and gives their textures back to every window: GPUI keeps a texture until it is
    /// told to drop it, and a picture that came back later is uploaded again.
    fn let_go(&mut self, room: Room, window: &mut Window, cx: &mut App) {
        if self.held.len() <= room.safe {
            return;
        }
        let now = crate::widgets::now();
        let facts: Vec<(usize, Duration)> = self.held.iter().map(|held| (held.weight(), now.saturating_duration_since(held.drawn))).collect();
        let gone = how_many_go(&facts, room);
        for held in self.held.drain(..gone) {
            if let Some(Ok(image)) = held.item.get() {
                cx.drop_image(image, Some(&mut *window));
            }
            if let Some(Some(mended)) = held.mended {
                cx.drop_image(mended, Some(&mut *window));
            }
        }
    }
}

/// The picture in the file at `path`, for `img(picture_cache::source(path))`, held by the bounded cache above and not by GPUI's own.
pub fn source(path: impl Into<PathBuf>) -> ImageSource {
    source_of(path.into(), false)
}

/// The same for a layer of a plugin's scene: the picture with its edge mended (`bled`), so that a layer cut out of its background has no dark line along the cut when it is drawn.
pub fn layer_source(path: impl Into<PathBuf>) -> ImageSource {
    source_of(path.into(), true)
}

fn source_of(path: PathBuf, layer: bool) -> ImageSource {
    let resource = Resource::from(path.clone());
    ImageSource::Custom(Arc::new(move |window: &mut Window, cx: &mut App| {
        if !cx.has_global::<Pictures>() {
            cx.set_global(Pictures::default());
        }
        cx.update_global::<Pictures, _>(|pictures, cx| pictures.load(&path, &resource, layer, window, cx))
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

/// The picture in the file at `path` for the frame being painted, for a layer of a plugin's scene: the picture with its edge mended (`bled`), which is what the painter of the scene puts on the
/// screen. It is held by the bounded cache above exactly as `source` holds it (the same entry, the same bound, the same ending), and the window that is being painted is told when a picture that
/// was being read is ready.
pub fn loaded_layer(path: &Path, window: &mut Window, cx: &mut App) -> Picture {
    picture_of(path, true, window, cx)
}

fn picture_of(path: &Path, layer: bool, window: &mut Window, cx: &mut App) -> Picture {
    if !cx.has_global::<Pictures>() {
        cx.set_global(Pictures::default());
    }
    let resource = Resource::from(path.to_path_buf());
    match cx.update_global::<Pictures, _>(|pictures, cx| pictures.load(path, &resource, layer, window, cx)) {
        None => Picture::Reading,
        Some(Err(_)) => Picture::Unreadable,
        Some(Ok(image)) => Picture::Ready(image),
    }
}

// ---- the edge of a layer ---------------------------------------------------------------------------------------

/// A number made of everything that `bled` reads of a picture: how many frames it has, the size of each and every byte of its pixels. Two pictures that have the same pixels have the same number, and
/// two that have not have another one but for a chance of one in a very great number, which would draw a layer with the edge of another (nothing is lost by it but the look of one edge). It is
/// not made to be safe against a person who works at it: a plugin can only do that to its own pictures.
///
/// THE PRICE, measured on a copy of this loop and of `bled_bytes` built with optimisation on an Apple M4 (60 runs of each, the median): a layer at the bound (`plugin_proto::picture`, 4 Mi pixels,
/// 16 MiB) takes about 5 ms, one of 256 by 256 pixels about 0.08 ms and one of 1024 by 512 about 0.6 ms, so twenty small ones come to under 2 ms all together. It is paid once for each picture that
/// is newly held (`Pictures::mended_of`, on the thread that draws, the first frame that has the picture) and never again while the entry stays. A picture that is not found by its number goes on
/// to the mending pass, which cost about 51 ms at the bound (0.8 ms for each of the small ones) for a layer that is half see-through, so the number is a tenth of the work that a second scene
/// with the same picture skips, and where nothing is skipped it adds about a third of a frame at 60 frames a second to the first frame of a layer at the bound. A cheaper number was not taken: it
/// would save 5 ms once for a big layer, and one made of a part of the pixels would draw a layer with the edge of another picture that differs only where it was not read.
fn fingerprint(image: &RenderImage) -> u64 {
    const SPREAD: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut state = image.frame_count() as u64;
    let mut take = |word: u64| state = (state.rotate_left(5) ^ word).wrapping_mul(SPREAD);
    for frame in 0..image.frame_count() {
        let size = image.size(frame);
        take((u64::from(size.width.0.unsigned_abs()) << 32) | u64::from(size.height.0.unsigned_abs()));
        let (words, rest) = image.as_bytes(frame).unwrap_or_default().as_chunks::<8>();
        for word in words {
            take(u64::from_le_bytes(*word));
        }
        for &byte in rest {
            take(u64::from(byte));
        }
    }
    state
}

/// A copy of `image` with its edge mended for drawing, or none when it has no edge to mend (a photograph, a sky: every texel can be seen, or none).
///
/// GPUI hands the pixels to the graphics card as they were decoded (the colour not multiplied by the alpha) and the card filters between texels, so where a picture is drawn larger or smaller than
/// it is the edge of a shape that is cut out of its background takes in the colour of the see-through texels beside it, which a program that writes the picture most often leaves black: a dark
/// line runs along every cut. A layer of a scene is nothing but such cuts (the hills in front of a sky), so its see-through texels beside a texel that can be seen are given that texel's colour
/// first (`bled_bytes`) and stay see-through, which the filter then blends as the edge it should be.
pub(crate) fn bled(image: &RenderImage) -> Option<RenderImage> {
    let mended: Vec<Option<Vec<u8>>> = (0..image.frame_count())
        .map(|frame| {
            let size = image.size(frame);
            bled_bytes(image.as_bytes(frame)?, usize::try_from(size.width.0).ok()?, usize::try_from(size.height.0).ok()?)
        })
        .collect();
    if mended.iter().all(Option::is_none) {
        return None;
    }
    let mut frames = Vec::with_capacity(mended.len());
    for (at, bytes) in mended.into_iter().enumerate() {
        let size = image.size(at);
        let bytes = bytes.or_else(|| image.as_bytes(at).map(<[u8]>::to_vec))?;
        let buffer = RgbaImage::from_raw(u32::try_from(size.width.0).ok()?, u32::try_from(size.height.0).ok()?, bytes)?;
        frames.push(Frame::from_parts(buffer, 0, 0, image.delay(at)));
    }
    Some(RenderImage::new(frames))
}

/// The pixels of a picture (`width` by `height`, four bytes each, the colour first and the alpha last) with each see-through texel that has a texel it can see beside it (the eight round it) given the
/// colour of what it sees: the mean of those colours, each as much as it can be seen. Its alpha stays nothing, so what is drawn is the same and only what a filter reads between texels is
/// changed; one texel of this is all that a filter between two reaches. None when no texel is given a colour (a picture that is all seen, all see-through, or of another size than it says).
pub(crate) fn bled_bytes(pixels: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || pixels.len() != width * height * 4 {
        return None;
    }
    let mut mended: Option<Vec<u8>> = None;
    for y in 0..height {
        for x in 0..width {
            let at = (y * width + x) * 4;
            if pixels[at + 3] != 0 {
                continue;
            }
            let (mut sums, mut seen) = ([0u32; 3], 0u32);
            for near_y in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for near_x in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    let near = (near_y * width + near_x) * 4;
                    let alpha = u32::from(pixels[near + 3]);
                    for (part, sum) in sums.iter_mut().enumerate() {
                        *sum += u32::from(pixels[near + part]) * alpha;
                    }
                    seen += alpha;
                }
            }
            if seen == 0 {
                continue;
            }
            let out = mended.get_or_insert_with(|| pixels.to_vec());
            for (part, sum) in sums.iter().enumerate() {
                out[at + part] = ((sum + seen / 2) / seen) as u8;
            }
        }
    }
    mended
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod bleed_tests;

#[cfg(all(test, feature = "offscreen"))]
mod window_tests;

#[cfg(all(test, feature = "offscreen"))]
mod bleed_window_tests;

#[cfg(all(test, feature = "offscreen"))]
mod same_layer_tests;

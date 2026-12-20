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

use crate::term_images::{Drawn, ImageStore, StoredImage};
use gpui_kit::{App, BorrowAppContext as _, EntityId, Global, ImageCacheError, ImageCacheItem, ImageSource, RenderImage, Resource, Window, WindowId};
use image::imageops::{self, FilterType};
use image::{Frame, RgbaImage};

/// What the window does with a picture that a terminal's store holds: it draws the PNG into a texture of GPUI the first time the picture is painted, and the store keeps the texture
/// (as a box of any kind, `StoredImage::drawn_with`) for the frames after it.
pub trait RenderSlot {
    /// The texture of the picture, made on the first paint so that every frame after it reuses the atlas texture.
    fn render_image(&self, cx: &App) -> Option<Arc<RenderImage>>;
}

impl RenderSlot for StoredImage {
    fn render_image(&self, cx: &App) -> Option<Arc<RenderImage>> {
        self.drawn_with(|png| {
            let format = guess_gpui_format(png);
            let image = gpui_kit::Image::from_bytes(format, png.to_vec()).to_image_data(cx.svg_renderer()).ok()?;
            Some(image as Drawn)
        })
        .and_then(|drawn| drawn.downcast::<RenderImage>().ok())
    }
}

/// What the window gives back of the pictures that left a terminal's store.
pub trait RetiredTextures {
    /// The textures of the images that have left the store since the last call: the window drops them (`App::drop_image`) at the next frame.
    fn take_retired(&mut self) -> Vec<Arc<RenderImage>>;
}

impl RetiredTextures for ImageStore {
    fn take_retired(&mut self) -> Vec<Arc<RenderImage>> {
        self.take_retired_drawn().into_iter().filter_map(|drawn| drawn.downcast::<RenderImage>().ok()).collect()
    }
}

fn guess_gpui_format(bytes: &[u8]) -> gpui_kit::ImageFormat {
    if bytes.starts_with(b"\xff\xd8\xff") {
        gpui_kit::ImageFormat::Jpeg
    } else if bytes.starts_with(b"GIF8") {
        gpui_kit::ImageFormat::Gif
    } else if bytes.starts_with(b"BM") {
        gpui_kit::ImageFormat::Bmp
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        gpui_kit::ImageFormat::Webp
    } else {
        gpui_kit::ImageFormat::Png
    }
}

/// Most pictures held at once. A Thread puts a few dozen on the screen at the very most (a row of attachments, the pictures of a long
/// answer), and a scene made of parts has up to sixty-four pictures of its own, of which the ones in a pose that is not shown for a while are not drawn: with fewer held than the scene has, the
/// ones that were idle for two seconds were let go and read, decoded and mended again, on the thread that draws, each time the loop of the scene brought them back. So this is a scene and a
/// screenful besides, to scroll back over without reading a file again.
pub const MOST: usize = 96;

/// The pictures drawn last that are never let go for the sake of their weight, whatever they weigh. What is on the screen has to stay
/// loaded: a picture that was let go while it is drawn is read again at the next frame, and would never come to be shown.
pub const SAFE: usize = 12;

/// Most bytes held at once, of the decoded pixels AND of the textures that the graphics card keeps of them (256 MiB: six Retina screenshots, each 20 MB of pixels and 20 MB of
/// texture). A card with a few gigabytes of pictures behind it is slow for everything else, and a picture of the week before is a short read from the disk. The bound used to
/// count the pixels alone, so what it held was twice what it said: a picture is weighed by `weight_of`, texture included.
pub const MOST_BYTES: usize = 256 << 20;

/// The most that a file may hold to be drawn as a picture, or to be copied or saved as one. GPUI reads the file of a picture whole and decodes all of it (every frame of a GIF), so a bigger file is a
/// file to open in its own program.
pub const MOST_FILE_BYTES: u64 = 64 << 20;

/// Whether what the disk says of a file is a file that a picture is drawn from: a plain file of at most `MOST_FILE_BYTES`. A pipe, a socket, a folder and a link to a device are not: GPUI reads the file
/// to its end, and a read of a pipe or of `/dev/zero` has none. `meta` is what `std::fs::metadata` says, which follows a link.
pub fn is_drawn_from(meta: &std::fs::Metadata) -> bool {
    meta.is_file() && meta.len() <= MOST_FILE_BYTES
}

/// How many bytes of the head of a file are read to tell what it is: the longest that the signature of a kind of picture is (`image::guess_format` asks for a dozen).
const HEAD_BYTES: u64 = 32;

/// Whether the first bytes of the file at `path` are a picture's, by the look that GPUI takes of a file before it decodes it (`image::guess_format`). A file that is named as a picture and begins with
/// anything else (the pointer that Git LFS leaves where the picture was not fetched, the `._shot.png` that a Mac writes beside a file on a disk that has no place for its notes, a file of no bytes) is
/// handed to GPUI to make an empty box of, so the window asks this first and shows the card of a file that is not a picture. A file that cannot be read is let be (`true`): GPUI says so itself.
pub fn head_is_a_picture(path: &Path) -> bool {
    use std::io::Read as _;
    let Ok(file) = std::fs::File::open(path) else { return true };
    let mut head = Vec::new();
    if file.take(HEAD_BYTES).read_to_end(&mut head).is_err() {
        return true;
    }
    image::guess_format(&head).is_ok()
}

/// The longest side that the header of a picture may say for it to be decoded: what a pane takes (`term_images::MAX_IMAGE_DIM`), as the pictures of the Thread are held to (`pictures::pixels_of`). GPUI decodes with
/// `DynamicImage::from_decoder`, which makes room for the whole picture as its header says it is before it reads one pixel, and has no bound of its own: a header of a few dozen bytes that says a side of a
/// billion asks the machine for terabytes, and an allocation that fails ends the whole program where it stands (nothing takes that); one that says 65,535 by 65,535 holds a thread for half a minute and the memory with it.
/// Nothing is lost by it: the atlas of the graphics card (Metal's and DirectX's alike) takes no tile of more than 16,384 on a side, so a picture of more was never drawn.
pub const MOST_HEADER_SIDE: u32 = crate::term_images::MAX_IMAGE_DIM;

/// The most pixels that all the frames of a picture that moves (a GIF, an animated WebP) may take together, a screen for each frame: 512 MiB as GPUI decodes them. GPUI makes a picture of the whole screen of every frame
/// and holds them all, so a header is not enough: a GIF of a hundred bytes a frame whose screen is 8,192 by 8,192 holds 1.3 GB at four frames, and a hundred frames of the longest side are a hundred gigabytes.
pub const MOST_MOVING_PIXELS: u64 = 128 << 20;

/// What the header of a picture says of the room that decoding it takes.
struct Claim {
    /// The longest side of the picture, or of its screen where it moves.
    side: u32,
    /// The pixels of all the frames of a picture that moves, together (`frames::moving_pixels`); none for one that does not.
    moving: u64,
}

/// What the header of a picture says, read by the reader of its own kind in the `image` library (which has every kind that GPUI decodes) with not one pixel decoded, and for a picture that moves what its blocks say of its frames.
/// None where it cannot be read: the decoder says so itself, and says it without asking for room first.
fn claim_of<R: std::io::BufRead + std::io::Seek>(mut source: R) -> Option<Claim> {
    let (width, height) = image::ImageReader::new(&mut source).with_guessed_format().ok()?.into_dimensions().ok()?;
    let side = width.max(height);
    let moving = if side > MOST_HEADER_SIDE { 0 } else { frames::moving_pixels(&mut source, u64::from(width) * u64::from(height), MOST_MOVING_PIXELS) };
    Some(Claim { side, moving })
}

/// Whether what `read` reads of a picture says more than is decoded (`MOST_HEADER_SIDE`, `MOST_MOVING_PIXELS`). A reader that panics on a header is one that the decoder panics on: that picture is not decoded either.
fn says_too_big(read: impl FnOnce() -> Option<Claim>) -> bool {
    match crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(read)) {
        Ok(claim) => claim.is_some_and(|claim| claim.side > MOST_HEADER_SIDE || claim.moving > MOST_MOVING_PIXELS),
        Err(_) => true,
    }
}

/// Whether the header of the picture in `bytes` says more than is decoded: a picture that an answer carries is asked this before GPUI is given it.
pub fn bytes_are_too_big(bytes: &[u8]) -> bool {
    says_too_big(|| claim_of(std::io::Cursor::new(bytes)))
}

/// Whether the header of the picture in the file at `path` says more than is decoded. A file that is no plain file (a pipe is not opened: it may never answer), or cannot be read, is not: GPUI says so itself.
pub fn file_is_too_big(path: &Path) -> bool {
    if !std::fs::metadata(path).is_ok_and(|meta| meta.is_file()) {
        return false;
    }
    let Ok(file) = std::fs::File::open(path) else { return false };
    says_too_big(|| claim_of(std::io::BufReader::new(file)))
}

/// `file_is_too_big` as the window asks it (`reads::looked_at`): on a thread of the disk's own and waited for a blink (`stuck_disk`), as it asks a folder. A file on a disk that does not answer is let be, for GPUI reads it on a thread of its own.
#[cfg(test)]
fn is_refused(path: &Path) -> bool {
    reads::looked_at(path, false).refused
}

/// How many times over the decoded pixels of a picture are held once it is drawn: the pixels themselves, and the texture that GPUI puts them in on the graphics card and gives back only
/// with `drop_image` (four bytes a pixel in both, so the texture is as large as the pixels). On a Mac the card's memory is the same memory as the window's.
const COPIES: usize = 2;

/// A picture drawn within this long is never let go either. A window that has more pictures in view than `SAFE` would otherwise lose
/// the first of them to the last in the very frame that draws them, and read them all again at every frame without end.
pub const RECENT: Duration = Duration::from_secs(2);

const _: () = assert!(SAFE < MOST);

/// One picture that is held: where it is read from, what GPUI made of it, and when a frame last asked for it.
struct Held {
    path: PathBuf,
    /// The room, in device pixels, that the picture is drawn in when it is drawn smaller than its file (`source_fitted`); none for one that is drawn at the size of its file.
    fit: Option<(u32, u32)>,
    /// The load of the file. None once the copy at the size it is drawn at has taken its place (`Fitting::Small`): the decoded picture of the whole file is let go then.
    item: Option<ImageCacheItem>,
    /// How far the picture is on its way to being held at the size it is drawn at.
    fitting: Fitting,
    /// When a view last drew it, whichever view.
    drawn: Instant,
    /// The Threads whose frames draw it, each with the moment a frame of its own drew it last (`Pictures::noted_as_drawn`): what a Thread has left behind is known by that (`let_go_of_far`), and a picture that
    /// more than one Thread draws is the business of each of them. Empty where no Thread has drawn it: a hover picture, the preview of a file, a chip of the quick entry bar, held under the bound alone.
    owners: Vec<(EntityId, Instant)>,
    /// When a view that is no Thread last drew it: a picture that is drawn there after a Thread's frame began is drawn now, and stays.
    elsewhere: Option<Instant>,
    /// The picture as the layers of a scene are drawn from it (`bled`), made when the first of them asks and kept beside the original, which stays what every other picture is drawn from. None
    /// until a layer asks; then the mended picture, or none when the picture had nothing to mend and the original is the one drawn.
    mended: Option<Option<Arc<RenderImage>>>,
}

/// Where a picture that is drawn in a box smaller than its file stands in being held at the size of the box.
enum Fitting {
    /// The picture is drawn at the size of its file (`fit` is none), or it has not been decoded yet.
    Untouched,
    /// The decoded picture is being shrunk in the background; the views that drew it are drawn again when that is done.
    Shrinking(Vec<EntityId>),
    /// The copy at the size it is drawn at, which is what is drawn and what is held from now on.
    Small(Arc<RenderImage>),
    /// Nothing to shrink (the picture is no larger than its box needs, has more than one frame, or could not be shrunk): it is drawn as it was decoded.
    Whole,
    /// The header of the file says a picture that is not decoded (`MOST_HEADER_SIDE`): GPUI is never given it, and the picture is an error that the box says in its own words.
    Refused,
    /// The picture is read, decoded and shrunk to the size of its box in one step in the background (`reads`), a few at a time: GPUI was never given the file, and nothing of the picture of the whole file is held
    /// or drawn, so there is nothing to draw until the copy at the size of its box has come.
    Reading(Reading),
}

/// How a frame wants a picture (`Pictures::load`).
#[derive(Clone, Copy, Default)]
struct Ask {
    /// The picture with its edge mended (`bled`), for a layer of a plugin's scene.
    layer: bool,
    /// The room, in device pixels, that the picture is drawn in when it is drawn smaller than its file (`source_fitted`).
    fit: Option<(u32, u32)>,
    /// The Thread whose frame this is, where the view that draws the picture is one inside the Thread's own, as the Markdown view of an answer is, and says so (`source_fitted_in`). None: the view that draws
    /// the picture is taken for the Thread when it is one, and for another view when it is not.
    thread: Option<EntityId>,
}

/// A read in one step that is running (`Pictures::running`).
struct Running {
    /// Which read this is (`Reading::token`).
    token: u64,
    /// What it holds while it runs (`reads::cost_of`).
    cost: usize,
    /// When it began: one that has run for `reads::LOST_AFTER` is taken for one that will not end, and keeps no other from beginning.
    began: Instant,
}

/// A picture that is read in one step (`Fitting::Reading`).
struct Reading {
    /// Which read this is: one that ends with another number belongs to an entry that was let go of and made again since (`Pictures::read_came`).
    token: u64,
    /// What the read holds while it runs (`reads::cost_of`).
    cost: usize,
    /// Whether the read has begun: one that waits for room (`reads::may_begin`) holds nothing yet.
    running: bool,
    /// The views that drew the picture while it was read: they are drawn again when it is there.
    views: Vec<EntityId>,
}

impl Held {
    /// The picture as it is held now: the copy at the size of its box when there is one, else what the load has made of the file.
    fn decoded(&self) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        match &self.fitting {
            Fitting::Small(small) => Some(Ok(small.clone())),
            _ => self.item.as_ref().and_then(ImageCacheItem::get),
        }
    }

    /// The picture has been decoded (`image`) and is drawn in a room of `room` pixels: begins, once, to shrink it in the background where that takes a good part of its pixels away. The views that
    /// draw it are told when it is done. `view` is none for a picture that no frame draws (`shrink_the_unseen`): there is nobody to tell.
    fn begin_shrinking(&mut self, image: &Arc<RenderImage>, room: (u32, u32), view: Option<EntityId>, cx: &mut App) {
        match &mut self.fitting {
            Fitting::Untouched => {
                let Some(to) = shrunk_size(image, room) else {
                    self.fitting = Fitting::Whole;
                    return;
                };
                self.fitting = Fitting::Shrinking(view.into_iter().collect());
                let (path, whole) = (self.path.clone(), image.clone());
                let shrinking = cx.background_executor().spawn(async move { shrink(&whole, to) });
                cx.spawn(async move |cx| {
                    let small = shrinking.await;
                    cx.update(|cx| arrived(cx, &path, room, small));
                })
                .detach();
            }
            Fitting::Shrinking(views) => {
                if let Some(view) = view
                    && !views.contains(&view)
                {
                    views.push(view);
                }
            }
            Fitting::Small(_) | Fitting::Whole | Fitting::Refused | Fitting::Reading(_) => {}
        }
    }

    /// The bytes that this picture holds, pixels and texture: the original's and the mended copy's.
    fn weight(&self) -> usize {
        let original = self.decoded().and_then(Result::ok).map_or(0, |image| weight_of(&image));
        original + self.mended.iter().flatten().map(|image| weight_of(image)).sum::<usize>()
    }

    /// Whether every Thread that draws this picture has gone past it. `stamps` has, for each Thread, the moment a frame of it began (the last one, or the one before it): a Thread has gone past the
    /// picture when none of its frames from that one on drew it, and the picture is left behind when all of them have, and no view that is no Thread has drawn it since the earliest of those frames.
    /// What a Thread has no stamp for is not gone past, and a picture that no Thread draws is nobody's to leave behind.
    fn left_behind(&self, stamps: &[(EntityId, Instant)]) -> bool {
        if self.owners.is_empty() {
            return false;
        }
        let mut earliest: Option<Instant> = None;
        for &(thread, drew) in &self.owners {
            let Some(&(_, began)) = stamps.iter().find(|(id, _)| *id == thread) else { return false };
            if drew >= began {
                return false;
            }
            earliest = Some(earliest.map_or(began, |first| first.min(began)));
        }
        self.elsewhere.zip(earliest).is_none_or(|(drew, began)| drew < began)
    }
}

/// How many mended copies are remembered by the pixels they were made from (`Pictures::made`).
const MOST_MADE: usize = 16;

/// The pictures held for the whole app, the one drawn longest ago first. A frame that draws a picture moves it to the end.
#[derive(Default)]
pub struct Pictures {
    held: Vec<Held>,
    /// The Threads that draw pictures, each with the moment its last frame began (`thread_framed`).
    threads: Vec<(EntityId, Instant)>,
    /// The Threads that have made two frames, each with the moment the frame before its last one began: a picture of the Thread that was drawn before then was left out by the last frame that was made whole, and
    /// is out of view (`ago`).
    before: Vec<(EntityId, Instant)>,
    /// The window that each Thread was last drawn in, for the Threads that said (`thread_drawn_in`): the Threads of one window are in front of it together (`let_go_of_idle`).
    windows: Vec<(EntityId, WindowId)>,
    /// The mended copies that were made lately, each by a number made of the pixels of the picture it was made from (`fingerprint`), the oldest first: none where the picture had nothing to mend.
    /// A copy is remembered weakly, so it is only found while some entry of `held` still has it, and this keeps no pixels alive.
    made: Vec<(u64, Option<std::sync::Weak<RenderImage>>)>,
    /// The reads in one step that are running now (`reads`). They are counted here and not in `held`: a picture that was let go of while its read ran is still being decoded, and holds the room that it took
    /// until it is done.
    running: Vec<Running>,
    /// The number of the last read that was begun, to give the next one its own.
    reads_made: u64,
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

/// Which of the pictures held go, by their place in the list: the ones that `how_many_go` lets go of, for a list in which the pictures that may not go (drawn within `recent`) are not all at its end. A Thread that has
/// stopped drawing left its last pictures there, drawn lately by the clock and before every picture that another Thread has drawn since, and the pictures behind them that their own Thread has gone past would be
/// held for as long as it takes those to be old. They go, the one drawn longest ago first; the pictures that may not go stay where they are.
pub(crate) fn which_go(held: &[(usize, Duration)], room: Room) -> Vec<usize> {
    let mut weight: usize = held.iter().map(|&(bytes, _)| bytes).sum();
    let mut left = held.len();
    let mut go = Vec::new();
    for (at, &(bytes, ago)) in held.iter().enumerate().take(held.len().saturating_sub(room.safe)) {
        if left <= room.most && weight <= room.most_bytes {
            break;
        }
        if ago >= room.recent {
            weight -= bytes;
            left -= 1;
            go.push(at);
        }
    }
    go
}

/// What a picture whose decoded pixels are `pixels` bytes weighs in the bound: the pixels and the texture made of them (`COPIES`).
pub(crate) const fn held_weight(pixels: usize) -> usize {
    pixels.saturating_mul(COPIES)
}

/// The bytes that a picture that was decoded holds, over all its frames (a GIF has one for each): its pixels and the texture of them (`held_weight`).
fn weight_of(image: &RenderImage) -> usize {
    held_weight((0..image.frame_count()).map(|frame| image.as_bytes(frame).map_or(0, <[u8]>::len)).sum())
}

impl Pictures {
    /// The picture of `path` for the frame being drawn, or none while it is read: it is held, or begins to be (`ask` says how it is wanted).
    fn load(&mut self, path: &Path, resource: &Resource, ask: Ask, window: &mut Window, cx: &mut App) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let Ask { layer, fit, thread } = ask;
        let now = crate::widgets::now();
        let mut held = match self.held.iter().position(|held| held.path == path && held.fit == fit) {
            Some(at) => self.held.remove(at),
            None => {
                // The header is read before GPUI is given the file: a picture that says it is more than any screen has is never decoded. The same look says whether the picture is one that is read in one step.
                let look = reads::looked_at(path, fit.is_some());
                let refused = look.refused;
                let cost = if refused { None } else { reads::read_cost(look.size, fit) };
                self.reads_made += u64::from(cost.is_some());
                Held {
                    path: path.to_path_buf(),
                    fit,
                    item: (!refused && cost.is_none()).then(|| ImageCacheItem::new(resource, cx)),
                    fitting: match cost {
                        _ if refused => Fitting::Refused,
                        Some(cost) => Fitting::Reading(Reading { token: self.reads_made, cost, running: false, views: Vec::new() }),
                        None => Fitting::Untouched,
                    },
                    drawn: now,
                    owners: Vec::new(),
                    elsewhere: None,
                    mended: None,
                }
            }
        };
        held.drawn = now;
        self.noted_as_drawn(&mut held, thread.unwrap_or_else(|| window.current_view()), now);
        let picture = if let Fitting::Small(small) = &held.fitting {
            Some(Ok(small.clone()))
        } else if matches!(held.fitting, Fitting::Refused) {
            Some(Err(ImageCacheError::Asset("picture-too-large".into())))
        } else if let Fitting::Reading(reading) = &mut held.fitting {
            // Nothing is drawn until the copy at the size of the box has come, and the view that drew it is drawn again then.
            let view = window.current_view();
            if !reading.views.contains(&view) {
                reading.views.push(view);
            }
            None
        } else {
            match held.item.as_ref().and_then(|item| item.use_image(window)) {
                Some(Ok(image)) if layer => {
                    let mended = held.mended.get_or_insert_with(|| self.mended_of(&image));
                    Some(Ok(mended.clone().unwrap_or(image)))
                }
                Some(Ok(image)) => {
                    // It is drawn as it was decoded this time; the copy at the size of its box takes its place when the background has made it.
                    if let Some(room) = fit {
                        held.begin_shrinking(&image, room, Some(window.current_view()), cx);
                    }
                    Some(Ok(image))
                }
                other => other,
            }
        };
        self.held.push(held);
        self.shrink_the_unseen(cx);
        self.let_go(ROOM, window, cx);
        self.begin_reads(cx);
        picture
    }

    /// Whether a picture that waits for its read is still wanted: a frame has drawn it lately (`RECENT`), or it is among what the last frame of a Thread that draws it asked for (`thread_framed` and `held.owners`: a
    /// window that has not drawn for long keeps what its last frame asked for). A list asks for the picture of a row that it lays out round its box (its overdraw) once, when it measures the row, and not again until the
    /// row comes into the box, so the frame that follows does not draw it; it is wanted all the same while it was drawn lately. What the reader has gone past for longer than that while it waited is not decoded at all.
    fn is_wanted(&self, held: &Held, now: Instant) -> bool {
        now.saturating_duration_since(held.drawn) < RECENT || (!held.owners.is_empty() && !held.left_behind(&self.threads))
    }

    /// Begins the reads that wait while there is room for them (`reads::may_begin`), the picture that was drawn last first, and none for a picture that is no longer wanted (`is_wanted`): what the reader has
    /// gone past for long while it waited is not decoded at all, and is read if he comes back to it. It is asked whenever a picture is drawn and whenever a read ends.
    fn begin_reads(&mut self, cx: &mut App) {
        let now = crate::widgets::now();
        loop {
            let waiting: Vec<(bool, bool)> =
                self.held.iter().map(|held| (matches!(&held.fitting, Fitting::Reading(reading) if !reading.running), self.is_wanted(held, now))).collect();
            let Some(at) = reads::next_to_begin(&waiting) else { return };
            let costs: Vec<usize> = self.running.iter().filter(|run| now.saturating_duration_since(run.began) < reads::LOST_AFTER).map(|run| run.cost).collect();
            let held = &mut self.held[at];
            let (Fitting::Reading(reading), Some(room)) = (&mut held.fitting, held.fit) else { return };
            if !reads::may_begin(&costs, reading.cost) {
                return;
            }
            reading.running = true;
            let (token, cost, path) = (reading.token, reading.cost, held.path.clone());
            self.running.push(Running { token, cost, began: now });
            let to_read = path.clone();
            let reading = cx.background_executor().spawn(async move { reads::read_small(&to_read, room) });
            cx.spawn(async move |cx| {
                let small = reading.await;
                cx.update(|cx| read_arrived(cx, &path, room, token, small));
            })
            .detach();
        }
    }

    /// A read in one step has ended (`small`, or none where the picture is left to GPUI): the copy is held in the place of the read, and the views that drew the picture are drawn again. A read that was begun for an
    /// entry that was let go of, or for one that was made again since (it has another number), is none of that entry's business.
    fn read_came(&mut self, path: &Path, room: (u32, u32), token: u64, small: Option<RenderImage>, cx: &mut App) {
        let Some(held) = self.held.iter_mut().find(|held| held.path == path && held.fit == Some(room)) else { return };
        let Fitting::Reading(reading) = &mut held.fitting else { return };
        if reading.token != token {
            return;
        }
        let views = std::mem::take(&mut reading.views);
        match small {
            Some(small) => held.fitting = Fitting::Small(Arc::new(small)),
            None => {
                // GPUI loads it as it always did, and says what is the matter with a file that cannot be decoded.
                held.item = Some(ImageCacheItem::new(&Resource::from(path.to_path_buf()), cx));
                held.fitting = Fitting::Untouched;
            }
        }
        for view in views {
            cx.notify(view);
        }
    }

    /// Begins to shrink every picture that was read after the frame that asked for it was over. A row that leaves the list's reach while its picture is being read is not drawn again to say that the
    /// picture has come, so the decoded picture of the whole file would be held as it is, at the weight of its pixels and of a texture that was never made, until the bound pushed it out. A Thread
    /// that was opened while its rows were still arriving held two of them for good, and a photograph of twelve megapixels weighs a hundred megabytes to the bound. It is asked whenever a picture is
    /// drawn, at the top of each frame of a Thread (`thread_framed`) and once a Thread's list has been still (`let_go_of_far`).
    fn shrink_the_unseen(&mut self, cx: &mut App) {
        for held in &mut self.held {
            if let (Some(room), Fitting::Untouched) = (held.fit, &held.fitting)
                && let Some(Ok(image)) = held.decoded()
            {
                held.begin_shrinking(&image, room, None, cx);
            }
        }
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
        let facts: Vec<(usize, Duration)> = self.held.iter().map(|held| (held.weight(), self.ago(held, now))).collect();
        for at in which_go(&facts, room).into_iter().rev() {
            drop_textures(self.held.remove(at), Some(&mut *window), cx);
        }
    }

    /// How long ago a picture was drawn, as the bound counts it. A picture that the last whole frame of its own Thread left out (it was drawn before that frame began) is out of view whatever the clock says: a list
    /// that is moved fast draws a hundred pictures in the `RECENT` that none of them may be let go of in, and the bound would hold none of them back. It counts as idle for `RECENT` then, and goes where there are
    /// too many pictures or too many bytes, the one that was drawn longest ago first. What the frame that is being made has drawn, and what the frame before it drew, stay: a row that the frame has not laid out yet
    /// is not one that the list has left.
    fn ago(&self, held: &Held, now: Instant) -> Duration {
        let ago = now.saturating_duration_since(held.drawn);
        if held.left_behind(&self.before) { ago.max(RECENT) } else { ago }
    }

    /// Notes that the view `view` has drawn `held` at `now`: where `view` is a Thread (`thread_framed`) the picture is the Thread's, with the moment of its draw; where it is not, only that a view that is no Thread
    /// drew it then. A hover picture or a preview does not take a picture away from the Thread that shows it, and does not make it the Thread's.
    fn noted_as_drawn(&self, held: &mut Held, view: EntityId, now: Instant) {
        if !self.threads.iter().any(|(thread, _)| *thread == view) {
            held.elsewhere = Some(now);
            return;
        }
        match held.owners.iter_mut().find(|(thread, _)| *thread == view) {
            Some((_, drew)) => *drew = now,
            None => held.owners.push((view, now)),
        }
    }

    /// Gives back the pictures that the Thread `view` (every Thread, for none) has left behind, and returns how many: the ones that it draws, that its last frame did not draw, and that no other Thread's last
    /// frame drew either. A frame lays out every row in the list's reach, so what a frame did not draw is not in view and not near it. A picture that another view drew after the frame began is drawn
    /// now, and stays, and so does one that a Thread that is behind (not shown now) drew in its last frame: it is what that Thread shows when it is shown again.
    fn let_go_of_far(&mut self, view: Option<EntityId>, mut window: Option<&mut Window>, cx: &mut App) -> usize {
        let threads = self.threads.clone();
        let far = |held: &Held| view.is_none_or(|only| held.owners.iter().any(|(thread, _)| *thread == only)) && held.left_behind(&threads);
        let (gone, kept): (Vec<Held>, Vec<Held>) = std::mem::take(&mut self.held).into_iter().partition(far);
        self.held = kept;
        // What stays and was read after its row was gone is shrunk now: nothing will draw it to ask.
        self.shrink_the_unseen(cx);
        let count = gone.len();
        for held in gone {
            drop_textures(held, window.as_deref_mut(), cx);
        }
        count
    }

    /// Gives back the pictures that no frame has drawn for `RECENT`, except those of the last frame of each Thread that is in front of its window: the one that framed most lately in it, and the Threads that began
    /// their last frame within `RECENT` of it. A window draws all its views in one pass, so Threads that are shown side by side begin their frames together, and one that began its last frame longer before than
    /// that is behind them, as a tab that is not shown is. Another window that rests has its own Threads in front, and what they show is on its screen (`let_go_of_idle`).
    fn let_go_of_idle(&mut self, window: &mut Window, cx: &mut App) -> usize {
        let now = crate::widgets::now();
        let window_of = |thread: EntityId| self.windows.iter().find(|(id, _)| *id == thread).map(|&(_, window)| window);
        let in_front: Vec<(EntityId, Instant)> = self
            .threads
            .iter()
            .copied()
            .filter(|&(thread, began)| {
                let latest = self.threads.iter().filter(|&&(other, _)| window_of(other) == window_of(thread)).map(|&(_, began)| began).max();
                latest.is_some_and(|latest| latest.saturating_duration_since(began) < RECENT)
            })
            .collect();
        let go = |held: &Held| {
            // A picture that a view that is no Thread drew in the Thread's last frame is on the screen as much as one that the Thread drew.
            let drew_last = |drew: Instant, began: Instant| drew.max(held.elsewhere.unwrap_or(drew)) >= began;
            let in_view = held.owners.iter().any(|&(thread, drew)| in_front.iter().any(|&(id, began)| id == thread && drew_last(drew, began)));
            !in_view && now.saturating_duration_since(held.drawn) >= RECENT
        };
        let (gone, kept): (Vec<Held>, Vec<Held>) = std::mem::take(&mut self.held).into_iter().partition(go);
        self.held = kept;
        let count = gone.len();
        for held in gone {
            drop_textures(held, Some(&mut *window), cx);
        }
        count
    }
}

/// Gives back what a picture that leaves the cache holds on the graphics card, in every window: GPUI keeps a texture until it is told to drop it. `window` is the one that is being updated, which
/// the app cannot reach (none where no window is).
fn drop_textures(held: Held, mut window: Option<&mut Window>, cx: &mut App) {
    if let Some(Ok(image)) = held.decoded() {
        cx.drop_image(image, window.as_deref_mut());
    }
    if let Some(Some(mended)) = held.mended {
        cx.drop_image(mended, window);
    }
}

/// The Thread `view` begins a frame: the pictures that it draws from now on are its own, and the ones of its own that this frame does not draw are known by that (`let_go_of_far`). It is
/// asked at the top of the Thread's draw, before its rows are laid out, and a frame of any other view does not ask it. The frame that a picture's reading ends with is a frame of the Thread,
/// and the rows of it may draw no picture to look at the cache, so the pictures that were read after their rows were gone are looked at here too (`shrink_the_unseen`).
pub fn thread_framed(view: EntityId, cx: &mut App) {
    if !cx.has_global::<Pictures>() {
        cx.set_global(Pictures::default());
    }
    let now = crate::widgets::now();
    let pictures = cx.global_mut::<Pictures>();
    match pictures.threads.iter_mut().find(|(id, _)| *id == view) {
        Some((_, began)) => {
            let last = std::mem::replace(began, now);
            match pictures.before.iter_mut().find(|(id, _)| *id == view) {
                Some((_, before)) => *before = last,
                None => pictures.before.push((view, last)),
            }
        }
        None => pictures.threads.push((view, now)),
    }
    cx.update_global::<Pictures, _>(|pictures, cx| pictures.shrink_the_unseen(cx));
}

/// The Thread `view` is drawn in the window `window`, as its frame begins (`thread_framed`): the Threads of a window that rests are in front of it, whichever window drew last (`let_go_of_idle`).
pub fn thread_drawn_in(window: WindowId, view: EntityId, cx: &mut App) {
    if !cx.has_global::<Pictures>() {
        cx.set_global(Pictures::default());
    }
    let windows = &mut cx.global_mut::<Pictures>().windows;
    match windows.iter_mut().find(|(id, _)| *id == view) {
        Some((_, drawn_in)) => *drawn_in = window,
        None => windows.push((view, window)),
    }
}

/// The Thread `view` is gone: its frames are no more, and the pictures it drew are held under the bound alone, or by the other Threads that draw them.
pub fn thread_closed(view: EntityId, cx: &mut App) {
    if !cx.has_global::<Pictures>() {
        return;
    }
    let pictures = cx.global_mut::<Pictures>();
    pictures.threads.retain(|(id, _)| *id != view);
    pictures.before.retain(|(id, _)| *id != view);
    pictures.windows.retain(|(id, _)| *id != view);
    for held in &mut pictures.held {
        held.owners.retain(|(thread, _)| *thread != view);
    }
}

/// Gives back every decoded picture that no frame has drawn for `RECENT`, whoever holds it, except what the Threads that are in front have in view, and returns how many went: what the system's last
/// word of trouble asks for. The Threads that drew last are the ones in front of a window that rests (one, or several side by side: they began their frames together), and what their last frames drew
/// is on the screen. What a Thread has left behind goes at the first word (`let_go_of_far`); this takes the rest of what is not in front: the pictures of the Threads that are behind them and the ones
/// that no Thread draws.
pub fn let_go_of_idle(window: &mut Window, cx: &mut App) -> usize {
    if !cx.has_global::<Pictures>() {
        return 0;
    }
    cx.update_global::<Pictures, _>(|pictures, cx| pictures.let_go_of_idle(window, cx))
}

/// Gives back the decoded pictures, and their textures, that the Thread `view` has left behind, or that every Thread has (none), and returns how many went. What its last frame drew stays: the
/// rows in view and the ones the list lays out round them. `window` is the window that is being updated, where one is.
pub fn let_go_of_far(view: Option<EntityId>, window: Option<&mut Window>, cx: &mut App) -> usize {
    if !cx.has_global::<Pictures>() {
        return 0;
    }
    cx.update_global::<Pictures, _>(|pictures, cx| pictures.let_go_of_far(view, window, cx))
}

/// The picture in the file at `path`, for `img(picture_cache::source(path))`, held by the bounded cache above and not by GPUI's own.
pub fn source(path: impl Into<PathBuf>) -> ImageSource {
    source_of(path.into(), Ask::default())
}

/// `source` for a picture that is drawn by a view inside the view of the Thread `thread`, as the Markdown view of an answer is, and not by the Thread's own. The cache sees only the view that draws a picture,
/// and that one is no Thread, so without this the picture is taken for one that no Thread draws: it is never given back however long the Thread has left it behind, and the system's last word takes it
/// though it is on the screen. Said here it is the Thread's, like the pictures of the rows that the Thread draws itself (`let_go_of_far`, `let_go_of_idle`).
pub fn source_in(thread: EntityId, path: impl Into<PathBuf>) -> ImageSource {
    source_of(path.into(), Ask { thread: Some(thread), ..Ask::default() })
}

fn source_of(path: PathBuf, ask: Ask) -> ImageSource {
    let resource = Resource::from(path.clone());
    ImageSource::Custom(Arc::new(move |window: &mut Window, cx: &mut App| {
        if !cx.has_global::<Pictures>() {
            cx.set_global(Pictures::default());
        }
        cx.update_global::<Pictures, _>(|pictures, cx| pictures.load(&path, &resource, ask, window, cx))
    }))
}

/// The picture in the file at `path` for an `img` that draws it in a box of `points` across and down, held at the size that box shows and not at the size of its file. GPUI decodes a file whole
/// (a screenshot of 1,100 by 700 pixels is 3 MB of pixels and as much of texture, and a thumbnail of it shows a third of that), and the bound above counts what is held, so a Thread of four hundred
/// pictures held six times what its thumbnails can show. The picture is drawn as it was decoded the first time; the background shrinks it to what the box needs on this screen (`fitted_size`),
/// the views that drew it are drawn again, and the decoded picture of the file and its texture are let go. One that is no larger than its box needs, or has more than one frame, is held as it was decoded.
/// A picture that is looked at whole (the viewer, a preview) takes `source`: the same file held at two sizes is two entries.
pub fn source_fitted(path: impl Into<PathBuf>, points: (f32, f32)) -> ImageSource {
    source_fitted_of(path.into(), points, None)
}

/// `source_fitted` for a picture that is drawn by a view inside the view of the Thread `thread` (`source_in`).
pub fn source_fitted_in(thread: EntityId, path: impl Into<PathBuf>, points: (f32, f32)) -> ImageSource {
    source_fitted_of(path.into(), points, Some(thread))
}

fn source_fitted_of(path: PathBuf, points: (f32, f32), thread: Option<EntityId>) -> ImageSource {
    let resource = Resource::from(path.clone());
    ImageSource::Custom(Arc::new(move |window: &mut Window, cx: &mut App| {
        if !cx.has_global::<Pictures>() {
            cx.set_global(Pictures::default());
        }
        let room = room_pixels(points, window.scale_factor() * crate::scale::factor());
        cx.update_global::<Pictures, _>(|pictures, cx| pictures.load(&path, &resource, Ask { layer: false, fit: Some(room), thread }, window, cx))
    }))
}

/// Lets go of every copy that is held of the picture in the file at `path`, at whatever size it is held, and gives their textures back, so that the next frame that draws it reads the file again. It is
/// for a file that was written since it was last read: the cache keeps a picture by the name of its file and does not look at the file again for as long as it holds it.
pub fn forget(cx: &mut App, path: &Path) {
    if !cx.has_global::<Pictures>() {
        return;
    }
    cx.update_global::<Pictures, _>(|pictures, cx| {
        let mut at = 0;
        while at < pictures.held.len() {
            if pictures.held[at].path != path {
                at += 1;
                continue;
            }
            let held = pictures.held.remove(at);
            if let Some(Ok(image)) = held.decoded() {
                cx.drop_image(image, None);
            }
            if let Some(Some(mended)) = held.mended {
                cx.drop_image(mended, None);
            }
        }
    });
}

/// The steps, in pixels, that the room of a box is rounded up to: the scale of a screen at 1.5 and at 2 are not two sizes to hold a picture at.
const FIT_STEP: u32 = 16;

/// The size in device pixels of a box that is `points` across and down on a screen that has `scale` pixels to a point, rounded up to `FIT_STEP`. A box that is not a size (not a number, nought or less)
/// is one step, and one beyond what a picture can be is held to that.
fn room_pixels(points: (f32, f32), scale: f32) -> (u32, u32) {
    let up = |length: f32| -> u32 {
        let pixels = length * scale;
        if !pixels.is_finite() || pixels <= 0.0 {
            return FIT_STEP;
        }
        (pixels.min(16_384.0).ceil() as u32).div_ceil(FIT_STEP) * FIT_STEP
    };
    (up(points.0), up(points.1))
}

/// The size that a picture of `have` pixels is held at when it is drawn in a room of `room` pixels: the size at which it covers the room (both sides at least as long as the room's, so that a picture
/// that is fitted to the room or cut to it shows every pixel that the room has), and never a larger one, since a picture that is smaller than its room is drawn larger by the screen.
pub(crate) fn fitted_size(have: (u32, u32), room: (u32, u32)) -> (u32, u32) {
    let (have_w, have_h) = (have.0.max(1), have.1.max(1));
    let (room_w, room_h) = (room.0.max(1), room.1.max(1));
    let share = (f64::from(room_w) / f64::from(have_w)).max(f64::from(room_h) / f64::from(have_h));
    if share >= 1.0 {
        return (have_w, have_h);
    }
    (((f64::from(have_w) * share).ceil() as u32).clamp(1, have_w), ((f64::from(have_h) * share).ceil() as u32).clamp(1, have_h))
}

/// What a decoded picture is shrunk to for a room of `room` pixels: none where it is not worth the work (it has more than one frame, or the size it would be held at has more than three fifths of
/// its pixels), so that a picture that is a little larger than its box is drawn from the whole of it.
fn shrunk_size(image: &RenderImage, room: (u32, u32)) -> Option<(u32, u32)> {
    if image.frame_count() != 1 {
        return None;
    }
    let size = image.size(0);
    shrunk_size_of((u32::try_from(size.width.0).ok()?, u32::try_from(size.height.0).ok()?), room)
}

/// What a picture of one frame that is `have` pixels is shrunk to for a room of `room` pixels (`shrunk_size`): none where the size that it would be held at has more than three fifths of its pixels.
fn shrunk_size_of(have: (u32, u32), room: (u32, u32)) -> Option<(u32, u32)> {
    let to = fitted_size(have, room);
    let (kept, whole) = (u64::from(to.0) * u64::from(to.1), u64::from(have.0) * u64::from(have.1));
    (whole > 0 && kept * 5 <= whole * 3).then_some(to)
}

/// The decoded picture at `to`: its pixels shrunk by the mean of the texels that fall in each new one, from the pixels where they lie (`lean::shrunk_from`) and not from a copy of them. Run in the background.
fn shrink(image: &RenderImage, to: (u32, u32)) -> Option<RenderImage> {
    #[cfg(test)]
    if reads::is_as_it_was() {
        return shrink_by_copy(image, to);
    }
    let size = image.size(0);
    let size = (u32::try_from(size.width.0).ok()?, u32::try_from(size.height.0).ok()?);
    // The pixels are blue, green, red and alpha: the order does not matter to a mean taken of each of them, only that the alpha is the last.
    let small = lean::shrunk_from(image.as_bytes(0)?, lean::Layout::Bgra, size, to)?;
    Some(RenderImage::new(vec![Frame::new(RgbaImage::from_raw(to.0, to.1, small)?)]))
}

/// `shrink` as it was made before the pixels were shrunk where they lie: on a copy of the whole picture, which `shrunk` then multiplied by its alpha in place and made a table of numbers of for. The tests that measure
/// what a Thread holds make it with the load of GPUI (`reads::as_it_was`), to say what the way that it was held then came to.
#[cfg(test)]
fn shrink_by_copy(image: &RenderImage, to: (u32, u32)) -> Option<RenderImage> {
    let size = image.size(0);
    let picture = RgbaImage::from_raw(u32::try_from(size.width.0).ok()?, u32::try_from(size.height.0).ok()?, image.as_bytes(0)?.to_vec())?;
    Some(RenderImage::new(vec![Frame::new(shrunk(picture, to))]))
}

/// The pixels of `picture` (colour first, alpha last) at `to`, shrunk by the mean of the texels that fall in each new one, each as much as it can be seen: a see-through texel is black in most files,
/// and a mean that took its colour in would run a dark line along every edge of a picture that is cut out of its background. The picture itself where it is that size already.
pub(crate) fn shrunk(picture: RgbaImage, to: (u32, u32)) -> RgbaImage {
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

/// A picture that was being shrunk is done (`small`) or could not be: the copy is held in the place of the decoded picture of the file, which goes with its texture, and the views that drew it are
/// drawn again. A picture that was let go meanwhile, or is held again as another entry, is none of its business.
fn arrived(cx: &mut App, path: &Path, room: (u32, u32), small: Option<RenderImage>) {
    if !cx.has_global::<Pictures>() {
        return;
    }
    cx.update_global::<Pictures, _>(|pictures, cx| {
        let Some(held) = pictures.held.iter_mut().find(|held| held.path == path && held.fit == Some(room)) else { return };
        let Fitting::Shrinking(views) = &mut held.fitting else { return };
        let views = std::mem::take(views);
        match small {
            Some(small) => {
                held.fitting = Fitting::Small(Arc::new(small));
                if let Some(Ok(whole)) = held.item.take().and_then(|item| item.get()) {
                    cx.drop_image(whole, None);
                }
            }
            None => held.fitting = Fitting::Whole,
        }
        // It is wanted as it arrives: it is counted as drawn now, so that the next picture that is drawn does not let it go before it has been drawn once. A picture that no frame was drawing is not
        // wanted by any, and keeps the time that it was last drawn at: it is the first to go when the bound is over.
        if !views.is_empty() {
            held.drawn = crate::widgets::now();
        }
        for view in views {
            cx.notify(view);
        }
    });
}

/// A read in one step (`reads`) has ended, as the background says it: `small` is the picture at the size of its box, or none where the file is left to GPUI. The room that it took is free, and the next that waits begins.
fn read_arrived(cx: &mut App, path: &Path, room: (u32, u32), token: u64, small: Option<RenderImage>) {
    if !cx.has_global::<Pictures>() {
        return;
    }
    cx.update_global::<Pictures, _>(|pictures, cx| {
        pictures.running.retain(|run| run.token != token);
        pictures.read_came(path, room, token, small, cx);
        pictures.begin_reads(cx);
    });
}

/// Whether the cache holds the picture of the file at `path` now: for the test that says which pictures a screen asked for.
#[cfg(test)]
pub(crate) fn holds(cx: &App, path: &Path) -> bool {
    cx.try_global::<Pictures>().is_some_and(|pictures| pictures.held.iter().any(|held| held.path == path))
}

/// What the cache holds now, for the tests that measure it.
#[cfg(test)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct HeldFigures {
    /// The files that are held, the one drawn longest ago first.
    pub files: Vec<PathBuf>,
    /// The bytes that the bound counts for them: pixels and texture (`weight_of`).
    pub counted: usize,
    /// The decoded pixels alone, which is what the process holds in its own memory.
    pub pixels: usize,
}

/// What the cache holds now, as the `pictures` step of a scripted run says it (an offscreen build): the first line is the totals (how many pictures are held, the bytes that the bound counts for
/// them, the decoded pixels alone, how many are in each state of being held), and with `all` one line follows for each picture, the one drawn longest ago first: its state, its size in pixels, what
/// it weighs, how many other holders its decoded picture has beside the cache, whose frames draw it and how long ago.
#[cfg(feature = "offscreen")]
pub(crate) fn readout(cx: &App, all: bool) -> String {
    let Some(pictures) = cx.try_global::<Pictures>() else { return "pictures none\n".to_string() };
    let now = crate::widgets::now();
    let (mut counted, mut states, mut lines) = (0usize, [0usize; 5], String::new());
    for held in &pictures.held {
        let weight = held.weight();
        counted += weight;
        let decoded = held.decoded().and_then(Result::ok);
        let state = match &held.fitting {
            Fitting::Small(_) => 2,
            Fitting::Shrinking(_) => 1,
            Fitting::Refused => 4,
            Fitting::Reading(_) => 0,
            Fitting::Whole => 3,
            Fitting::Untouched if decoded.is_some() => 3,
            Fitting::Untouched => 0,
        };
        states[state] += 1;
        if !all {
            continue;
        }
        let name = ["reading", "shrinking", "small", "whole", "refused"][state];
        let size = decoded.as_ref().map_or((0, 0), |image| (image.size(0).width.0, image.size(0).height.0));
        // The picture was cloned out of the cache for this look, so the cache's own hold and this one are not other holders.
        let others = decoded.as_ref().map_or(0, |image| Arc::strong_count(image).saturating_sub(2));
        let owner = match held.owners.as_slice() {
            [] => "nobody".to_string(),
            [(thread, _)] => format!("thread-{}", thread.as_u64()),
            _ => "shared".to_string(),
        };
        let name_of_file = held.path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let fit = held.fit.map_or_else(|| "-".to_string(), |(width, height)| format!("{width}x{height}"));
        lines.push_str(&format!(
            "picture {name_of_file} {name} {}x{} fit={fit} weight={weight} others={others} owner={owner} drawn_ms_ago={}\n",
            size.0,
            size.1,
            now.saturating_duration_since(held.drawn).as_millis()
        ));
    }
    let [reading, shrinking, small, whole, refused] = states;
    let totals = format!(
        "pictures held={} counted_bytes={counted} pixel_bytes={} reading={reading} shrinking={shrinking} small={small} whole={whole} refused={refused} threads={}\n",
        pictures.held.len(),
        counted / COPIES,
        pictures.threads.len()
    );
    totals + &lines
}

/// What the cache holds of the pictures of files now: which, and how many bytes (`HeldFigures`).
#[cfg(test)]
pub(crate) fn held_figures(cx: &App) -> HeldFigures {
    let Some(pictures) = cx.try_global::<Pictures>() else { return HeldFigures::default() };
    let counted: usize = pictures.held.iter().map(Held::weight).sum();
    HeldFigures { files: pictures.held.iter().map(|held| held.path.clone()).collect(), counted, pixels: counted / COPIES }
}

/// The decoded picture of the file at `path` as the cache holds it now: none when it is not held, or not read yet (for the tests that say what is let go of).
#[cfg(test)]
pub(crate) fn decoded_of(cx: &App, path: &Path) -> Option<Arc<RenderImage>> {
    let pictures = cx.try_global::<Pictures>()?;
    pictures.held.iter().find(|held| held.path == path)?.decoded()?.ok()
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
    match cx.update_global::<Pictures, _>(|pictures, cx| pictures.load(path, &resource, Ask { layer, ..Ask::default() }, window, cx)) {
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

mod frames;

mod lean;

mod reads;

mod bytes;
pub use bytes::{let_go_of_bytes_after_the_frame, let_go_of_this, source_of_bytes};
#[cfg(test)]
pub(crate) use bytes::{ROOM_OF_BYTES, let_go_of_bytes, noted, start_over};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod file_tests;

#[cfg(test)]
mod header_tests;

#[cfg(test)]
mod fit_tests;

#[cfg(test)]
mod bleed_tests;

#[cfg(all(test, feature = "offscreen"))]
mod window_tests;

#[cfg(all(test, feature = "offscreen"))]
mod fit_window_tests;

#[cfg(all(test, feature = "offscreen"))]
mod bleed_window_tests;

#[cfg(all(test, feature = "offscreen"))]
mod same_layer_tests;

#[cfg(test)]
mod bytes_tests;

#[cfg(all(test, feature = "offscreen"))]
mod bytes_window_tests;

// The pictures that a Thread has left behind are given back once its list has been still, and at the system's word (`let_go_of_far`, `let_go_of_idle`).
#[cfg(all(test, feature = "offscreen"))]
mod far_window_tests;

// The pictures of an answer, which its Markdown view draws inside the Thread's own view: they are the Thread's, in one Thread and in two that draw the same files, and what a pane that is in front shows is not given back.
#[cfg(all(test, feature = "offscreen"))]
mod nested_window_tests;

// A picture whose shrink ends after its Thread was closed, after the picture was let go of, or after the file was held again at another size (`arrived`).
#[cfg(all(test, feature = "offscreen"))]
mod late_tests;

// The textures that a pane's pictures give back as the store lets go of them (they were asked in the tests of `term_images`).
#[cfg(all(test, feature = "offscreen"))]
mod retire_tests;

#[cfg(test)]
mod head_tests;

// Which pictures go when the list holds one that may not (`which_go`).
#[cfg(test)]
mod go_tests;

// A picture shrunk from the pixels where they lie is the picture that its copy shrunk, and a picture that a box shows smaller than its file is read, decoded and shrunk in one step (`lean`, `reads`).
#[cfg(test)]
mod lean_tests;

#[cfg(test)]
mod reads_tests;

#[cfg(all(test, feature = "offscreen"))]
mod reads_window_tests;

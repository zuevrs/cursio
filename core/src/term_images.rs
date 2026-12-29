//! Inline terminal images from the Kitty Graphics protocol (`ESC _ G <key=val,...> ; <base64> ST`)
//! and iTerm2's inline image protocol (`OSC 1337 ; File=... : <base64> ST`).
//!
//! Each terminal pane keeps its own bounded store (`MAX_IMAGES` images, `MAX_BYTES` total bytes: every copy of a picture that
//! the store holds, as it came, as the PNG that is drawn from and as the pixels that the window decodes it to, is charged)
//! and evicts the least recently used image (along with its placements) whenever a new image
//! would exceed either limit.

use std::any::Any;
use std::sync::{Arc, OnceLock};

mod files;

/// Most images kept in one terminal's store before the oldest-used is evicted.
pub const MAX_IMAGES: usize = 32;

/// Most bytes kept across all stored images in one terminal before LRU eviction runs (32 MiB).
pub const MAX_BYTES: usize = 32 * 1024 * 1024;

/// Longest single APC or OSC 1337 payload accumulated before the stream is dropped (4 MiB).
pub const MAX_APC_PAYLOAD: usize = 4 * 1024 * 1024;

/// Most grid placements kept in one terminal before the oldest placement is evicted.
pub const MAX_PLACEMENTS: usize = 256;

/// Largest pixel width or height accepted for an inline terminal image.
pub const MAX_IMAGE_DIM: u32 = 16_384;

/// Format of the pixel payload handed to the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    /// Encoded PNG image (`f=100` in Kitty Graphics, or PNG in `OSC 1337`).
    Png,
    /// Raw 24-bit RGB pixels (`f=24` in Kitty Graphics, 3 bytes per pixel).
    Rgb,
    /// Raw 32-bit RGBA pixels (`f=32` in Kitty Graphics, 4 bytes per pixel).
    Rgba,
}

/// Which stored images or placements a Kitty `a=d` command removes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteTarget {
    /// Remove all placements and images (`d=a` / `d=A` or default).
    All,
    /// Remove a specific image and all its placements (`d=i` / `d=I`).
    ById(u32),
    /// Remove a specific placement of an image (`d=p` / `d=P`).
    ByPlacement { image_id: u32, placement_id: Option<u32> },
}

/// One decoded or validated image in a terminal's bounded LRU store.
#[derive(Clone, Debug)]
pub struct StoredImage {
    pub id: u32,
    pub format: PixelFormat,
    pub width: u32,
    pub height: u32,
    /// Raw payload bytes (PNG bytes for `Png`, raw RGB/RGBA bytes for `Rgb`/`Rgba`).
    pub bytes: Vec<u8>,
    /// Valid PNG representation so the window can hand it to GPUI's image decoder synchronously.
    pub png_bytes: Vec<u8>,
    /// Bytes charged against `MAX_BYTES`: the picture as it came (`bytes`), the PNG that the window draws from (`png_bytes`), and the pixels that the window decodes it to when it paints it
    /// (4 bytes a pixel, at the size that the picture's own head says; `insert_image`).
    pub byte_len: usize,
    last_used: u64,
    render_cache: Arc<OnceLock<Option<Drawn>>>,
}

impl PartialEq for StoredImage {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.format == other.format
            && self.width == other.width
            && self.height == other.height
            && self.bytes == other.bytes
            && self.byte_len == other.byte_len
    }
}

impl Eq for StoredImage {}

/// What the window drew a picture as (a texture of its own kind, which only the window knows): the store keeps it with the picture and gives it back when the picture leaves, and
/// holds it as a box of any kind, so that the engine that keeps the store names nothing of the window (`picture_cache::RenderSlot` fills it and reads it).
pub type Drawn = Arc<dyn Any + Send + Sync>;

impl StoredImage {
    /// What the window drew this picture as: `draw` makes it from the PNG the first time (none if the PNG cannot be drawn, which is kept as the answer) and the frames after it are given the
    /// same one, so that they reuse the atlas texture.
    pub fn drawn_with(&self, draw: impl FnOnce(&[u8]) -> Option<Drawn>) -> Option<Drawn> {
        self.render_cache.get_or_init(|| draw(&self.png_bytes)).clone()
    }
}

/// Where an image is anchored on the terminal grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub image_id: u32,
    pub placement_id: u32,
    /// Grid line (`term.grid().cursor.point.line.0`) when the image was placed.
    pub line: i32,
    /// Grid column (`term.grid().cursor.point.column.0`) when the image was placed.
    pub col: u16,
    /// Scrollback history length when the image was placed, so scrolling shifts the anchor row up.
    pub history_size: usize,
    /// Requested width in terminal columns (`c=` in Kitty, `width=N` in iTerm2).
    pub cols: Option<u16>,
    /// Requested height in terminal rows (`r=` in Kitty, `height=N` in iTerm2).
    pub rows: Option<u16>,
    /// Explicit pixel width (`width=Npx` in iTerm2).
    pub width_px: Option<u32>,
    /// Explicit pixel height (`height=Npx` in iTerm2).
    pub height_px: Option<u32>,
}

impl Placement {
    /// Grid line of this placement given the terminal's current `history_size`.
    pub fn current_line(&self, current_history_size: usize) -> i32 {
        let scrolled = current_history_size.saturating_sub(self.history_size) as i32;
        self.line - scrolled
    }

    /// Width and height in points to draw this placement at for the given cell metrics and column count.
    pub fn layout_size(&self, image: &StoredImage, cell_w: f32, cell_h: f32, term_cols: usize) -> (f32, f32) {
        let max_w = (term_cols.saturating_sub(self.col as usize)).max(1) as f32 * cell_w;
        let native_w = (image.width.max(1) as f32).min(max_w.max(cell_w));
        let aspect = image.height.max(1) as f32 / image.width.max(1) as f32;

        let w = if let Some(cols) = self.cols {
            (cols.max(1) as f32 * cell_w).min(max_w.max(cell_w))
        } else if let Some(px_w) = self.width_px {
            (px_w.max(1) as f32).min(max_w.max(cell_w))
        } else {
            native_w
        };

        let h = if let Some(rows) = self.rows {
            rows.max(1) as f32 * cell_h
        } else if let Some(px_h) = self.height_px {
            px_h.max(1) as f32
        } else {
            (w * aspect).max(cell_h)
        };

        (w.max(1.0), h.max(1.0))
    }
}

/// Where the bytes of a transmitted Kitty picture are (`t`): in the payload (`d`, and the default), or in a file that the payload names
/// (`f`; `t` too, which the terminal is to remove after it has read it), or in the shared memory that it names (`s`). `O` and `S` say the part
/// of the file or the object that holds the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Source {
    medium: Option<u8>,
    offset: u64,
    size: Option<u64>,
}

/// In-progress multi-chunk Kitty transmission (`m=1` followed by `m=0`).
#[derive(Clone, Debug, Default)]
struct PendingKitty {
    action: char,
    format: u32,
    compression: Option<u8>,
    id: Option<u32>,
    placement_id: Option<u32>,
    width: u32,
    height: u32,
    cols: Option<u16>,
    rows: Option<u16>,
    source: Source,
    encoded: Vec<u8>,
    /// `C=1` came with one of the chunks: the cursor is to stay where it was when the picture is put on the screen.
    keep_cursor: bool,
}

/// A picture that has just been put on the screen, as the parser of the pane's output takes it to move the cursor past it (`ApcParser::advance`).
#[derive(Clone, Debug)]
pub struct Landing {
    pub placement: Placement,
    /// The program said the cursor stays where it is (Kitty's `C=1`); a program that puts pictures by absolute positions says it.
    pub keep_cursor: bool,
}

/// Bounded per-terminal store of inline images and their grid placements.
#[derive(Clone, Debug, Default)]
pub struct ImageStore {
    images: Vec<StoredImage>,
    placements: Vec<Placement>,
    total_bytes: usize,
    clock: u64,
    next_id: u32,
    next_placement_id: u32,
    pending_kitty: Option<PendingKitty>,
    /// The picture that the sequence now being read put on the screen, until the parser takes it (`take_landing`), and whether the same
    /// sequence asked the cursor to stay (`C=1`).
    landed: Option<Landing>,
    keep_cursor: bool,
    /// The pane's program runs on another computer, so a file that it names is there and not here (`set_files_elsewhere`).
    elsewhere: bool,
    /// The pane is not in front of the person (it is in a tab that is behind, or parked): no file and no shared memory is read for it
    /// (`set_seen`). A new store is one of a pane that is seen, as it is for every pane until the window says otherwise.
    unseen: bool,
    /// Why the last picture that a program named by a file was not taken, until one is (`refusal`), and whether the person was told.
    refused: Option<(String, bool)>,
    /// What the window drew of the images that have left the store, until it takes them (`take_retired`): there are never more than
    /// the images that were drawn between two frames, which are at most `MAX_IMAGES` and the ones they replaced.
    retired: Vec<Drawn>,
}

impl ImageStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Says that the program of this pane runs on another computer (a pane of a Computer opened over ssh): a file that it names is on
    /// that one, and the window, which reads for the store, is not there, so it reads none and says so (`refusal`). A pane whose
    /// program runs on this computer, which is every pane until this is said, reads what the program could read itself.
    pub fn set_files_elsewhere(&mut self, elsewhere: bool) {
        self.elsewhere = elsewhere;
    }

    /// Says whether the person can see the pane that this store is of. What a program in a pane that cannot be seen names (a file, shared
    /// memory) is not read: nobody would see the picture, and a program that is out of sight is not to have the window read for it. What it
    /// sends in its own bytes is taken as it always was. The window says it when a tab comes to the front or goes behind.
    pub fn set_seen(&mut self, seen: bool) {
        self.unseen = !seen;
    }

    /// Whether files are read for this pane (`set_seen`).
    #[cfg(any(test, test_support))]
    pub fn in_view(&self) -> bool {
        !self.unseen
    }

    /// Why the last picture that a program named by a file was not taken (it is not a regular file, it is too large, it is under the
    /// system's folders, it is on another computer ...), in words that go after a colon; none if the last one was taken, or none came.
    #[cfg(any(test, test_support))]
    pub fn refusal(&self) -> Option<&str> {
        self.refused.as_ref().map(|(words, _)| words.as_str())
    }

    /// The words of the last refusal, once: a program that names a file that is refused again and again is told of it the first time,
    /// and again when the words are others or a picture has been taken in between.
    pub fn untold_refusal(&mut self) -> Option<String> {
        let (words, told) = self.refused.as_mut()?;
        (!std::mem::replace(told, true)).then(|| words.clone())
    }

    fn refused_for(&mut self, words: String) {
        let told = self.refused.as_ref().is_some_and(|(before, told)| *before == words && *told);
        self.refused = Some((words, told));
    }

    /// The bytes of a transmitted picture: the payload itself, or what the file that the payload names holds (`Source`).
    fn bytes_of(&mut self, source: Source, payload: Vec<u8>) -> Option<Vec<u8>> {
        let medium = match source.medium {
            None | Some(b'd') => return Some(payload),
            Some(medium @ (b'f' | b't' | b's')) => medium,
            Some(other) => {
                self.refused_for(format!("the way {:?} of sending a picture is not known", char::from(other)));
                return None;
            }
        };
        if self.unseen {
            self.refused_for("the pane is not in view, so no file or shared memory is read for it, send the picture directly".into());
            return None;
        }
        if self.elsewhere {
            self.refused_for("the file is on another computer than this one, send the picture directly".into());
            return None;
        }
        if medium == b's' {
            return match files::read_shared(&payload, source.offset, source.size) {
                Ok(bytes) => {
                    self.refused = None;
                    Some(bytes)
                }
                Err(words) => {
                    self.refused_for(words);
                    None
                }
            };
        }
        match files::read(&payload, source.offset, source.size) {
            Ok(taken) => {
                self.refused = None;
                // What the program made for the terminal is the terminal's to remove once it has read it, when the file is one it may.
                if medium == b't' {
                    files::remove_if_made_for_the_terminal(&taken.path);
                }
                Some(taken.bytes)
            }
            Err(words) => {
                self.refused_for(words);
                None
            }
        }
    }

    /// Notes what a removed image was drawn as. GPUI keeps the texture of every picture it has drawn until it is told to drop it, so an
    /// image that leaves the store (pushed out by the next, replaced, deleted or cleared) would otherwise keep its pixels on the
    /// graphics card for as long as the window lives: a program that sends a picture after picture fills it without an end. An image
    /// that was never drawn has no texture, and is just let go.
    fn retire(&mut self, image: StoredImage) {
        if let Some(Some(drawn)) = image.render_cache.get() {
            self.retired.push(drawn.clone());
        }
    }

    /// What was drawn of the images that have left the store since the last call: the window drops their textures
    /// (`App::drop_image`) at the next frame (`picture_cache::RetiredTextures::take_retired`).
    pub fn take_retired_drawn(&mut self) -> Vec<Drawn> {
        std::mem::take(&mut self.retired)
    }

    pub fn len(&self) -> usize {
        self.images.len()
    }

    #[cfg(any(test, test_support))]
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    pub fn placement_count(&self) -> usize {
        self.placements.len()
    }

    pub fn placements(&self) -> &[Placement] {
        &self.placements
    }

    pub fn get(&self, id: u32) -> Option<&StoredImage> {
        self.images.iter().find(|img| img.id == id)
    }

    /// Touches an image in the LRU order and returns whether it exists.
    pub fn touch(&mut self, id: u32) -> bool {
        self.clock = self.clock.wrapping_add(1);
        let tick = self.clock;
        if let Some(img) = self.images.iter_mut().find(|img| img.id == id) {
            img.last_used = tick;
            true
        } else {
            false
        }
    }

    /// Inserts or replaces an image in the store, evicting LRU entries so `len() <= MAX_IMAGES`
    /// and `total_bytes() <= MAX_BYTES`. A picture is charged for every copy that the store holds of it: as it came, as the PNG that is drawn from, and as the pixels
    /// that the window decodes it to when it paints it (4 bytes a pixel). So a raw picture of more than 2.8 million pixels is refused (1920 by 1080 is 2.1 million), and a PNG is
    /// when its pixels and its own bytes twice are more than the bound. A PNG, GIF, BMP, JPEG or WebP whose head says a side over `MAX_IMAGE_DIM` is refused too, whatever size its sender
    /// says for it, and the reason is kept (`refused_for`); one whose head cannot be read keeps the size that the sender said.
    pub fn insert_image(
        &mut self,
        id: Option<u32>,
        format: PixelFormat,
        width: u32,
        height: u32,
        bytes: Vec<u8>,
    ) -> Option<u32> {
        if width == 0 || height == 0 || width > MAX_IMAGE_DIM || height > MAX_IMAGE_DIM || bytes.is_empty() {
            return None;
        }
        if bytes.len() > MAX_BYTES {
            return None;
        }
        // A picture whose head says a side that no pane takes is refused with the reason (b4537). It was kept as the sliver that the sender said (or 1 by 1) and charged for that, and the window decoded it at the
        // size it has when it drew it: a few bytes of PNG that say 20000 by 6000 pixels are 480 MB. A head that cannot be read (a cut one) keeps the size that the sender said, as it always did.
        if format == PixelFormat::Png && size_in_head(&bytes).is_some_and(|(w, h)| w > MAX_IMAGE_DIM || h > MAX_IMAGE_DIM) {
            self.refused_for(tr_f!("it is more than {limit} pixels wide or high", limit = MAX_IMAGE_DIM));
            return None;
        }
        // What the window makes of the picture when it paints it: 4 bytes a pixel, at the size that the bytes themselves say. A PNG's `width` and `height` are what the sender claimed (1 by 1 for
        // a file of a few kilobytes that is 4000 by 4000), and it is drawn from the file's.
        let (drawn_width, drawn_height) = match format {
            PixelFormat::Png => image_dimensions(&bytes).unwrap_or((width, height)),
            PixelFormat::Rgb | PixelFormat::Rgba => (width, height),
        };
        let decoded = (drawn_width as usize).checked_mul(drawn_height as usize)?.checked_mul(4)?;
        // A picture is held as it came, as the PNG that is drawn from and, once it is painted, as the pixels that the PNG decodes to (charged below): one for which the bytes as they came and
        // the pixels alone are more than the bound is refused before anything is copied.
        if bytes.len().checked_add(decoded)? > MAX_BYTES {
            return None;
        }
        let png_bytes = match format {
            PixelFormat::Png => {
                // A PNG is held twice (as it came and as the one that is drawn from), so one of more than the bound with its pixels is refused before it is copied.
                if bytes.len().checked_mul(2)?.checked_add(decoded)? > MAX_BYTES {
                    return None;
                }
                bytes.clone()
            }
            PixelFormat::Rgb => {
                let expected = (width as usize).checked_mul(height as usize)?.checked_mul(3)?;
                if expected > MAX_BYTES || bytes.len() < expected {
                    return None;
                }
                encode_uncompressed_png(width, height, 2, &bytes[..expected])?
            }
            PixelFormat::Rgba => {
                let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
                if expected > MAX_BYTES || bytes.len() < expected {
                    return None;
                }
                encode_uncompressed_png(width, height, 6, &bytes[..expected])?
            }
        };
        // The store holds all three, so all three are charged: `MAX_BYTES` is what a pane may spend on pictures. The two bytes' worth first (b2687: a store that was charged for the first alone held up
        // to twice as much as it said), and the pixels of the painted picture, which the window keeps in its cache for as long as the picture is held, as the third (b2812). A picture whose copies are
        // more than the bound is refused here, before any picture that is held is evicted for it.
        let byte_len = bytes.len().checked_add(png_bytes.len())?.checked_add(decoded)?;
        if byte_len > MAX_BYTES {
            return None;
        }

        let assigned_id = id.filter(|&id| id > 0).unwrap_or_else(|| {
            self.next_id = self.next_id.wrapping_add(1).max(1);
            while self.images.iter().any(|img| img.id == self.next_id) {
                self.next_id = self.next_id.wrapping_add(1).max(1);
            }
            self.next_id
        });

        // If an image with the same ID already exists, remove it before accounting for space.
        if let Some(pos) = self.images.iter().position(|img| img.id == assigned_id) {
            let removed = self.images.remove(pos);
            self.total_bytes = self.total_bytes.saturating_sub(removed.byte_len);
            self.retire(removed);
        }

        // Evict least-recently-used images until both count and byte caps fit the new image.
        while (self.images.len() >= MAX_IMAGES || self.total_bytes + byte_len > MAX_BYTES) && !self.images.is_empty() {
            let Some((lru_idx, _)) = self.images.iter().enumerate().min_by_key(|(_, img)| img.last_used) else {
                break;
            };
            let evicted = self.images.remove(lru_idx);
            self.total_bytes = self.total_bytes.saturating_sub(evicted.byte_len);
            self.placements.retain(|p| p.image_id != evicted.id);
            self.retire(evicted);
        }

        if self.images.len() >= MAX_IMAGES || self.total_bytes + byte_len > MAX_BYTES {
            return None;
        }

        self.clock = self.clock.wrapping_add(1);
        self.total_bytes += byte_len;
        self.images.push(StoredImage {
            id: assigned_id,
            format,
            width,
            height,
            bytes,
            png_bytes,
            byte_len,
            last_used: self.clock,
            render_cache: Arc::new(OnceLock::new()),
        });
        Some(assigned_id)
    }

    /// Anchors a stored image at `(line, col)` and bumps its LRU timestamp.
    #[allow(clippy::too_many_arguments)]
    pub fn place_image(
        &mut self,
        image_id: u32,
        placement_id: Option<u32>,
        line: i32,
        col: u16,
        history_size: usize,
        cols: Option<u16>,
        rows: Option<u16>,
        width_px: Option<u32>,
        height_px: Option<u32>,
    ) -> Option<u32> {
        if !self.touch(image_id) {
            return None;
        }
        let pid = placement_id.filter(|&p| p > 0).unwrap_or_else(|| {
            self.next_placement_id = self.next_placement_id.wrapping_add(1).max(1);
            self.next_placement_id
        });
        if let Some(p) = placement_id.filter(|&p| p > 0) {
            self.placements.retain(|existing| !(existing.image_id == image_id && existing.placement_id == p));
        }
        if self.placements.len() >= MAX_PLACEMENTS {
            self.placements.remove(0);
        }
        let placement = Placement {
            image_id,
            placement_id: pid,
            line,
            col,
            history_size,
            cols,
            rows,
            width_px,
            height_px,
        };
        self.landed = Some(Landing { placement: placement.clone(), keep_cursor: self.keep_cursor });
        self.placements.push(placement);
        Some(pid)
    }

    /// Forgets the picture that an earlier sequence put on the screen: called before each sequence is read, so that `take_landing` says only
    /// what this one did.
    pub fn forget_landing(&mut self) {
        self.landed = None;
        self.keep_cursor = false;
    }

    /// The picture that the sequence just read put on the screen, once (b569: the parser moves the cursor past it).
    pub fn take_landing(&mut self) -> Option<Landing> {
        self.landed.take()
    }

    /// Removes images and/or placements according to `target`.
    pub fn delete(&mut self, target: DeleteTarget) {
        match target {
            DeleteTarget::All => self.clear(),
            DeleteTarget::ById(id) => {
                if let Some(pos) = self.images.iter().position(|img| img.id == id) {
                    let removed = self.images.remove(pos);
                    self.total_bytes = self.total_bytes.saturating_sub(removed.byte_len);
                    self.retire(removed);
                }
                self.placements.retain(|p| p.image_id != id);
                if self.pending_kitty.as_ref().and_then(|p| p.id) == Some(id) {
                    self.pending_kitty = None;
                }
            }
            DeleteTarget::ByPlacement { image_id, placement_id } => {
                self.placements.retain(|p| {
                    if p.image_id != image_id {
                        return true;
                    }
                    match placement_id {
                        Some(pid) => p.placement_id != pid,
                        None => false,
                    }
                });
            }
        }
    }

    pub fn clear(&mut self) {
        for image in std::mem::take(&mut self.images) {
            self.retire(image);
        }
        self.placements.clear();
        self.total_bytes = 0;
        self.pending_kitty = None;
    }

    /// Parses and executes a Kitty Graphics payload (`<key=val,...>;<base64>`, after `ESC _ G`).
    pub fn handle_kitty(&mut self, payload: &[u8], line: i32, col: u16, history_size: usize) -> Option<u32> {
        let (header, data) = match payload.iter().position(|&b| b == b';') {
            Some(at) => (&payload[..at], &payload[at + 1..]),
            None => (payload, &[][..]),
        };

        let mut action: Option<char> = None;
        let mut format: Option<u32> = None;
        let mut compression: Option<u8> = None;
        let mut id: Option<u32> = None;
        let mut placement_id: Option<u32> = None;
        let mut width: Option<u32> = None;
        let mut height: Option<u32> = None;
        let mut cols: Option<u16> = None;
        let mut rows: Option<u16> = None;
        let mut more = false;
        let mut keep = false;
        let mut delete_what = b'a';
        let mut medium: Option<u8> = None;
        let mut offset: Option<u64> = None;
        let mut size: Option<u64> = None;

        for pair in header.split(|&b| b == b',') {
            let Some(eq) = pair.iter().position(|&b| b == b'=') else { continue };
            let (k, v) = (&pair[..eq], &pair[eq + 1..]);
            let Ok(val_str) = std::str::from_utf8(v) else {
                self.pending_kitty = None;
                return None;
            };
            match k {
                b"a" => action = val_str.chars().next(),
                b"f" => format = val_str.parse().ok(),
                b"t" => medium = v.first().copied(),
                b"O" => offset = val_str.parse().ok(),
                b"S" => size = val_str.parse().ok(),
                b"o" => compression = v.first().copied(),
                b"i" => id = val_str.parse().ok(),
                b"p" => placement_id = val_str.parse().ok(),
                b"s" => width = val_str.parse().ok(),
                b"v" => height = val_str.parse().ok(),
                b"c" => cols = val_str.parse().ok(),
                b"r" => rows = val_str.parse().ok(),
                b"m" => more = val_str == "1",
                b"C" => keep = val_str == "1",
                b"d" => delete_what = v.first().copied().unwrap_or(b'a'),
                _ => {}
            }
        }

        // If a new transmit starts with a different id or fresh image headers while a previous multi-chunk
        // transmit was left unfinished, discard the stale partial buffer first.
        if matches!(action, None | Some('T' | 't'))
            && self.pending_kitty.as_ref().is_some_and(|prev| {
                (id.is_some() && prev.id.is_some() && id != prev.id)
                    || (id.is_some() && prev.id.is_none() && (format.is_some() || width.is_some() || height.is_some()))
                    || (!more && (format.is_some() || width.is_some() || height.is_some()) && id != prev.id)
            })
        {
            self.pending_kitty = None;
        }

        // Handle multi-chunk continuation (`m=1` followed by `m=0`) for transmit actions only.
        if matches!(action, None | Some('T' | 't')) && (more || self.pending_kitty.is_some()) {
            let pending = self.pending_kitty.get_or_insert_with(|| PendingKitty {
                action: action.unwrap_or('T'),
                format: format.unwrap_or(100),
                compression,
                id,
                placement_id,
                width: width.unwrap_or(0),
                height: height.unwrap_or(0),
                cols,
                rows,
                source: Source { medium, offset: offset.unwrap_or(0), size },
                encoded: Vec::new(),
                keep_cursor: false,
            });
            pending.keep_cursor |= keep;
            if let Some(a) = action {
                pending.action = a;
            }
            if medium.is_some() {
                pending.source.medium = medium;
            }
            if let Some(from) = offset {
                pending.source.offset = from;
            }
            if size.is_some() {
                pending.source.size = size;
            }
            if let Some(f) = format {
                pending.format = f;
            }
            if compression.is_some() {
                pending.compression = compression;
            }
            if id.is_some() {
                pending.id = id;
            }
            if placement_id.is_some() {
                pending.placement_id = placement_id;
            }
            if let Some(w) = width {
                pending.width = w;
            }
            if let Some(h) = height {
                pending.height = h;
            }
            if cols.is_some() {
                pending.cols = cols;
            }
            if rows.is_some() {
                pending.rows = rows;
            }
            if pending.encoded.len().saturating_add(data.len()) > MAX_APC_PAYLOAD {
                self.pending_kitty = None;
                return None;
            }
            pending.encoded.extend_from_slice(data);
            if more {
                return None;
            }
            let finished = self.pending_kitty.take()?;
            self.keep_cursor = finished.keep_cursor;
            return self.finish_kitty_transmit(
                finished.action,
                finished.format,
                finished.compression,
                finished.id,
                finished.placement_id,
                finished.width,
                finished.height,
                finished.cols,
                finished.rows,
                finished.source,
                &finished.encoded,
                line,
                col,
                history_size,
            );
        }

        let action = action.unwrap_or('T');
        self.keep_cursor = keep;
        match action {
            'T' | 't' => self.finish_kitty_transmit(
                action,
                format.unwrap_or(100),
                compression,
                id,
                placement_id,
                width.unwrap_or(0),
                height.unwrap_or(0),
                cols,
                rows,
                Source { medium, offset: offset.unwrap_or(0), size },
                data,
                line,
                col,
                history_size,
            ),
            'p' => {
                let image_id = id.or_else(|| self.images.last().map(|img| img.id))?;
                self.place_image(image_id, placement_id, line, col, history_size, cols, rows, None, None)?;
                Some(image_id)
            }
            'd' => {
                let target = match delete_what {
                    b'i' | b'I' => DeleteTarget::ById(id?),
                    b'p' | b'P' => DeleteTarget::ByPlacement { image_id: id?, placement_id },
                    _ => match id {
                        Some(image_id) => DeleteTarget::ById(image_id),
                        None => DeleteTarget::All,
                    },
                };
                self.delete(target);
                id.or(Some(0))
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_kitty_transmit(
        &mut self,
        action: char,
        format: u32,
        compression: Option<u8>,
        id: Option<u32>,
        placement_id: Option<u32>,
        width: u32,
        height: u32,
        cols: Option<u16>,
        rows: Option<u16>,
        source: Source,
        encoded: &[u8],
        line: i32,
        col: u16,
        history_size: usize,
    ) -> Option<u32> {
        // A picture that is named by a file or by shared memory has the pixels that s and v say, or it is no picture (see `check_named_size`):
        // what s and v ask for is looked at before anything is read, so that a size that no store could hold costs no read at all.
        let named = matches!(source.medium, Some(b'f' | b't' | b's'));
        if named && matches!(format, 24 | 32) {
            let inside = (1..=MAX_IMAGE_DIM).contains(&width) && (1..=MAX_IMAGE_DIM).contains(&height);
            if !inside || raw_size(format, width, height).is_none_or(|size| size > MAX_BYTES) {
                self.refused_for("the size that s and v say is more than a terminal keeps".into());
                return None;
            }
        }
        // An object of shared memory is a whole number of pages long, so one that holds raw pixels and says no S is read for the pixels that s
        // and v say and no further: its size is what the program said, but for the size that it was given by the system.
        let said_size = source.size;
        let mut source = source;
        if source.medium == Some(b's') && source.size.is_none() && compression.is_none() {
            source.size = raw_size(format, width, height).map(|size| size as u64);
        }
        // The payload is the picture, or the name of the file (`t=f`, `t=t`) or of the shared memory (`t=s`) that holds it.
        let decoded = decode_base64(encoded)?;
        let decoded = self.bytes_of(source, decoded)?;
        let raw = match compression {
            None => decoded,
            Some(b'z') => decompress_zlib(&decoded, MAX_BYTES)?,
            Some(_) => return None,
        };
        let mut raw = raw;
        if named && !self.check_named_size(source.medium, said_size, format, compression, width, height, &mut raw) {
            return None;
        }
        let (pixel_format, w, h) = match format {
            100 => {
                let read = image_dimensions(&raw);
                // What a program names is read to be drawn, so a file or an object of shared memory that holds no picture is no picture: it is
                // refused, and not kept as a sliver of one pixel. A program that sends the bytes itself keeps what it always had.
                if named && read.is_none() {
                    let place = if source.medium == Some(b's') { "shared memory" } else { "file" };
                    self.refused_for(format!("the {place} does not hold a picture"));
                    return None;
                }
                let (pw, ph) = read.unwrap_or((width.max(1), height.max(1)));
                (PixelFormat::Png, if width > 0 { width } else { pw }, if height > 0 { height } else { ph })
            }
            24 => (PixelFormat::Rgb, width, height),
            32 => (PixelFormat::Rgba, width, height),
            _ => return None,
        };
        let image_id = self.insert_image(id, pixel_format, w, h, raw)?;
        if action == 'T' {
            self.place_image(image_id, placement_id, line, col, history_size, cols, rows, None, None);
        }
        Some(image_id)
    }

    /// Whether what a file or shared memory held is as many bytes as the raw pixels that s and v say (`format` 24 or 32; a PNG says its own size):
    /// a file is exactly that, an object of shared memory at least that (a system gives it a whole number of pages, and only what s and v ask for
    /// is taken), and an `S` that is no more than the size that s and v say is the one that a program that means what it says gives. A size that
    /// does not match is no picture that the program meant, and the reason is kept (`refused_for`). What is kept of a picture that does is its
    /// pixels and no more (`raw` is cut to them).
    #[allow(clippy::too_many_arguments)]
    fn check_named_size(
        &mut self,
        medium: Option<u8>,
        said_size: Option<u64>,
        format: u32,
        compression: Option<u8>,
        width: u32,
        height: u32,
        raw: &mut Vec<u8>,
    ) -> bool {
        let Some(size) = raw_size(format, width, height) else { return true };
        let shared = medium == Some(b's');
        let held = raw.len();
        let wrong_length = if shared { held < size } else { held != size };
        // S is the size of what is read, which is the compressed size when the data is compressed.
        let wrong_said = compression.is_none() && said_size.is_some_and(|said| said != size as u64);
        if wrong_length || wrong_said {
            let place = if shared { "shared memory" } else { "file" };
            self.refused_for(format!("the {place} does not hold the {size} bytes that s and v say"));
            return false;
        }
        raw.truncate(size);
        true
    }

    /// Parses and executes an iTerm2 inline image payload (`File=...:<base64>`, after `OSC 1337 ;`).
    pub fn handle_iterm2(&mut self, payload: &[u8], line: i32, col: u16, history_size: usize) -> Option<u32> {
        let rest = payload.strip_prefix(b"File=").or_else(|| payload.strip_prefix(b"File"))?;
        let colon = rest.iter().position(|&b| b == b':')?;
        let (args, encoded) = (&rest[..colon], &rest[colon + 1..]);

        let mut inline = true;
        let mut cols: Option<u16> = None;
        let mut rows: Option<u16> = None;
        let mut width_px: Option<u32> = None;
        let mut height_px: Option<u32> = None;

        for part in args.split(|&b| b == b';') {
            if part.is_empty() {
                continue;
            }
            let Some(eq) = part.iter().position(|&b| b == b'=') else { continue };
            let (k, v) = (&part[..eq], &part[eq + 1..]);
            let Ok(val) = std::str::from_utf8(v) else { continue };
            match k {
                b"inline" => inline = val != "0",
                b"width" => {
                    if let Some(px) = val.strip_suffix("px") {
                        width_px = px.parse().ok();
                    } else if !val.ends_with('%') && val != "auto" {
                        cols = val.parse().ok();
                    }
                }
                b"height" => {
                    if let Some(px) = val.strip_suffix("px") {
                        height_px = px.parse().ok();
                    } else if !val.ends_with('%') && val != "auto" {
                        rows = val.parse().ok();
                    }
                }
                _ => {}
            }
        }
        if !inline {
            return None;
        }
        let raw = decode_base64(encoded)?;
        let (w, h) = image_dimensions(&raw).unwrap_or((width_px.unwrap_or(64).max(1), height_px.unwrap_or(64).max(1)));
        let image_id = self.insert_image(None, PixelFormat::Png, w, h, raw)?;
        self.keep_cursor = false;
        self.place_image(image_id, None, line, col, history_size, cols, rows, width_px, height_px);
        Some(image_id)
    }
}

/// The bytes that `width` by `height` pixels take in the raw format `format` (24 or 32 bits), none for another format or a size that is no number.
fn raw_size(format: u32, width: u32, height: u32) -> Option<usize> {
    let per_pixel = match format {
        24 => 3,
        32 => 4,
        _ => return None,
    };
    (width as usize).checked_mul(height as usize)?.checked_mul(per_pixel)
}

/// Whether a Kitty graphics payload (what follows `ESC _ G`) is a question (`a=q`): a program that wants to draw a picture asks whether
/// the terminal does, and in which way a picture may be sent, before it sends one.
pub fn is_query(payload: &[u8]) -> bool {
    let header = payload.split(|&byte| byte == b';').next().unwrap_or_default();
    header.split(|&byte| byte == b',').any(|pair| pair == b"a=q")
}

/// The answer to a Kitty graphics question (`ESC _ G a=q,i=31,s=1,v=1,t=d,f=24;AAAA ESC \`), as the protocol words it: `ESC _ G i=31;OK ESC \`,
/// or the name of the error and what is wrong after a colon. A program that asks reads this before the device attributes that it sends
/// after the question (`kitten icat`, `yazi`), and one that is told nothing draws no picture. Nothing is answered to a question that has
/// no id to answer by, or to one that asked for quiet (`q=1` for no `OK`, `q=2` for no error either).
///
/// What is promised is what the window takes whatever computer the program is on: a picture sent in the payload, as 24-bit or 32-bit
/// pixels or as a PNG. A picture named by a file is read when it is sent (`ImageStore`) and is not promised here: the file is on the
/// computer of the program, which the window that draws it may not be, so a program that is told no sends the picture itself.
pub fn query_reply(payload: &[u8]) -> Option<String> {
    let (header, data) = match payload.iter().position(|&byte| byte == b';') {
        Some(at) => (&payload[..at], &payload[at + 1..]),
        None => (payload, &payload[payload.len()..]),
    };
    let (mut query, mut quiet, mut medium) = (false, 0_u8, b'd');
    let (mut id, mut number, mut placement) = (None::<u32>, None::<u32>, None::<u32>);
    let (mut format, mut width, mut height, mut compression) = (32_u32, 0_u32, 0_u32, None::<u8>);
    for pair in header.split(|&byte| byte == b',') {
        let Some(eq) = pair.iter().position(|&byte| byte == b'=') else { continue };
        let (key, value) = (&pair[..eq], &pair[eq + 1..]);
        let number_of = || std::str::from_utf8(value).ok().and_then(|text| text.parse::<u32>().ok());
        match key {
            b"a" => query = value == b"q",
            b"i" => id = number_of(),
            b"I" => number = number_of(),
            b"p" => placement = number_of(),
            b"q" => quiet = number_of().unwrap_or(0) as u8,
            b"t" => medium = value.first().copied().unwrap_or(b'd'),
            b"f" => format = number_of().unwrap_or(0),
            b"s" => width = number_of().unwrap_or(0),
            b"v" => height = number_of().unwrap_or(0),
            b"o" => compression = value.first().copied(),
            _ => {}
        }
    }
    if !query || (id.is_none() && number.is_none()) {
        return None;
    }
    let verdict = promise(medium, format, (width, height), compression, data);
    let mut name = match (id, number) {
        (Some(id), Some(number)) => format!("i={id},I={number}"),
        (Some(id), None) => format!("i={id}"),
        (None, number) => format!("I={}", number.unwrap_or(0)),
    };
    if let Some(placement) = placement {
        name.push_str(&format!(",p={placement}"));
    }
    match (verdict, quiet) {
        (Ok(()), 0) => Some(format!("\x1b_G{name};OK\x1b\\")),
        (Err(error), 0 | 1) => Some(format!("\x1b_G{name};{error}\x1b\\")),
        _ => None,
    }
}

/// Whether a picture that a question describes is one that `ImageStore` takes, as the error that a program reads when it is not.
fn promise(medium: u8, format: u32, (width, height): (u32, u32), compression: Option<u8>, data: &[u8]) -> Result<(), String> {
    if medium != b'd' {
        return Err("EINVAL:only a picture sent directly (t=d) is promised, a file is read when it is sent".into());
    }
    let bytes_per_pixel = match format {
        24 => 3,
        32 => 4,
        100 => 0,
        other => return Err(format!("EINVAL:the format {other} is not drawn")),
    };
    let bad = |words: &str| Err(format!("EINVAL:{words}"));
    let decoded = decode_base64(data).filter(|bytes| !bytes.is_empty());
    let Some(decoded) = decoded else { return bad("there is no picture in the data") };
    let raw = match compression {
        None => decoded,
        Some(b'z') => match decompress_zlib(&decoded, MAX_BYTES) {
            Some(raw) => raw,
            None => return bad("the data is not compressed as o=z says"),
        },
        Some(_) => return bad("only o=z is known as a way to compress"),
    };
    if bytes_per_pixel == 0 {
        return image_dimensions(&raw).map(|_| ()).ok_or_else(|| "EINVAL:the data is not a picture file".to_string());
    }
    let wanted = (width as usize).checked_mul(height as usize).and_then(|pixels| pixels.checked_mul(bytes_per_pixel));
    match wanted {
        Some(wanted) if (1..=MAX_IMAGE_DIM).contains(&width) && (1..=MAX_IMAGE_DIM).contains(&height) && wanted <= MAX_BYTES && raw.len() >= wanted => Ok(()),
        _ => bad("the pixels do not fill the size that s and v say"),
    }
}

/// Decodes base64 (ignoring ASCII whitespace).
pub fn decode_base64(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut bits = 0_u32;
    let mut have = 0_u8;
    for &byte in input {
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\t' | b'\r' | b'\n' => continue,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(val);
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    Some(out)
}

/// Reads pixel dimensions from PNG, GIF, BMP, JPEG, or WebP headers without decoding the full image. A size beyond what a pane takes (`MAX_IMAGE_DIM`) is none, as is a head that is cut.
/// A JPEG and a WebP are read from their own heads since b2687: a picture that came through `OSC 1337` is held to the pixels that it says it has (`handle_iterm2`), and not to the 64 by 64 that is
/// taken where the sender says nothing or the one pixel that it may say; a Kitty `f=100` that names a file or shared memory that holds one of them is taken as a PNG is.
pub fn image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    size_in_head(bytes).filter(|&(w, h)| w <= MAX_IMAGE_DIM && h <= MAX_IMAGE_DIM)
}

/// The size that the head of a picture says it has, held to nothing but being a size: a side of nothing is none, as is a head that is cut and bytes that are no picture's. `image_dimensions` is this
/// held to what a pane takes. The store asks this one, to tell a picture that says it is larger than a pane takes from a head that cannot be read (b4537): the first is refused, and the second keeps
/// the size that the sender said.
fn size_in_head(bytes: &[u8]) -> Option<(u32, u32)> {
    // PNG: 8-byte signature + 4-byte length + "IHDR" + u32 width + u32 height.
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    // GIF87a / GIF89a: 6-byte signature + u16 LE width + u16 LE height.
    if bytes.len() >= 10 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        let w = u16::from_le_bytes([bytes[6], bytes[7]]) as u32;
        let h = u16::from_le_bytes([bytes[8], bytes[9]]) as u32;
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    // BMP: "BM" + 16 bytes + i32 LE width + i32 LE height.
    if bytes.len() >= 26 && &bytes[0..2] == b"BM" {
        let w = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]).unsigned_abs();
        let h = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]).unsigned_abs();
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    // JPEG and WebP: the size is in the head, after the segments or the chunk header that come first.
    jpeg_head(bytes).or_else(|| webp_head(bytes)).filter(|&(w, h)| w > 0 && h > 0)
}

/// How many segments at the head of a JPEG are walked to find its frame: a real file has a handful (`APP0`, the `EXIF` and the colour profile, the tables), and a file that is a long run of empty
/// ones costs no more than a short file.
const JPEG_SEGMENTS: usize = 256;

/// The size of a JPEG, from the first frame header (`SOF0` to `SOF15`, but not `C4`, the table of codes, `C8`, the extension, and `CC`, the table of the arithmetic coding): the segment says the
/// precision, then the height and the width as two bytes each. None for a head that is cut, a file that is no JPEG, a scan that comes before any frame, and a size of nothing.
fn jpeg_head(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut at = 2;
    for _ in 0..JPEG_SEGMENTS {
        if at + 4 > bytes.len() || bytes[at] != 0xFF {
            return None;
        }
        let marker = bytes[at + 1];
        // Filler bytes, and the markers that stand alone and have no length.
        if marker == 0xFF {
            at += 1;
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            at += 2;
            continue;
        }
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            if at + 9 > bytes.len() {
                return None;
            }
            let height = u32::from(u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]));
            let width = u32::from(u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]));
            return Some((width, height));
        }
        // The scan is the end of the head: no frame came before it.
        if marker == 0xDA {
            return None;
        }
        // The length counts its own two bytes; a length that says less is no length, and the walk goes on by the least that a segment is.
        let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        at += 2 + length.max(2);
    }
    None
}

/// The size of a WebP, from the first chunk after its RIFF header: `VP8 ` (lossy; 14 bits each, after the frame tag and the start code, with two bits of scale above that are no part of the size),
/// `VP8L` (lossless; 14 bits each, less one) or `VP8X` (extended: the canvas, 24 bits each, less one). None for a head that is cut and for a file that is another RIFF's.
fn webp_head(bytes: &[u8]) -> Option<(u32, u32)> {
    // A lossless head is 25 bytes long, the other two 30.
    if bytes.len() < 25 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    match &bytes[12..16] {
        b"VP8L" if bytes[20] == 0x2F => {
            let bits = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
            Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
        }
        b"VP8 " if bytes.len() >= 30 && bytes[23..26] == [0x9D, 0x01, 0x2A] => {
            Some((u32::from(u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3FFF), u32::from(u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3FFF)))
        }
        b"VP8X" if bytes.len() >= 30 => Some((u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0]) + 1, u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0]) + 1)),
        _ => None,
    }
}

/// Decompresses an RFC 1950 zlib stream (`o=z` in Kitty Graphics) up to `max_out` bytes,
/// validating the zlib header, deflate blocks (stored, fixed Huffman, and dynamic Huffman),
/// and trailing Adler-32 checksum. Returns `None` on malformed, truncated, or oversized streams.
pub fn decompress_zlib(data: &[u8], max_out: usize) -> Option<Vec<u8>> {
    if data.len() < 6 {
        return None;
    }
    let cmf = data[0];
    let flg = data[1];
    if (cmf & 0x0f) != 8 || (cmf >> 4) > 7 || (flg & 0x20) != 0 {
        return None;
    }
    if !((u16::from(cmf) << 8) | u16::from(flg)).is_multiple_of(31) {
        return None;
    }
    let deflate = &data[2..data.len() - 4];
    let expected_adler = u32::from_be_bytes([
        data[data.len() - 4],
        data[data.len() - 3],
        data[data.len() - 2],
        data[data.len() - 1],
    ]);

    struct Bits<'a> {
        buf: &'a [u8],
        pos: usize,
        bit_buf: u64,
        bit_cnt: u8,
    }
    impl<'a> Bits<'a> {
        fn fill(&mut self, need: u8) {
            while self.bit_cnt < need && self.pos < self.buf.len() {
                self.bit_buf |= u64::from(self.buf[self.pos]) << self.bit_cnt;
                self.pos += 1;
                self.bit_cnt += 8;
            }
        }
        fn read(&mut self, n: u8) -> Option<u32> {
            if n == 0 {
                return Some(0);
            }
            self.fill(n);
            if self.bit_cnt < n {
                return None;
            }
            let val = (self.bit_buf & ((1u64 << n) - 1)) as u32;
            self.bit_buf >>= n;
            self.bit_cnt -= n;
            Some(val)
        }
        fn align_byte(&mut self) {
            let rem = self.bit_cnt & 7;
            self.bit_buf >>= rem;
            self.bit_cnt -= rem;
        }
        fn read_bytes(&mut self, len: usize) -> Option<&'a [u8]> {
            self.align_byte();
            let rewind = (self.bit_cnt / 8) as usize;
            self.pos = self.pos.checked_sub(rewind)?;
            self.bit_buf = 0;
            self.bit_cnt = 0;
            let end = self.pos.checked_add(len)?;
            let slice = self.buf.get(self.pos..end)?;
            self.pos = end;
            Some(slice)
        }
    }

    struct Huff {
        counts: [u16; 16],
        symbols: Vec<u16>,
    }
    impl Huff {
        fn build(lengths: &[u8]) -> Option<Self> {
            let mut counts = [0u16; 16];
            for &len in lengths {
                if len as usize >= counts.len() {
                    return None;
                }
                if len > 0 {
                    counts[len as usize] = counts[len as usize].checked_add(1)?;
                }
            }
            let mut offsets = [0u16; 16];
            let mut total = 0u16;
            for bits in 1..=15 {
                offsets[bits] = total;
                total = total.checked_add(counts[bits])?;
            }
            let mut symbols = vec![0u16; total as usize];
            for (sym, &len) in lengths.iter().enumerate() {
                if len > 0 {
                    let idx = offsets[len as usize] as usize;
                    offsets[len as usize] += 1;
                    *symbols.get_mut(idx)? = sym as u16;
                }
            }
            Some(Self { counts, symbols })
        }
        fn decode(&self, bits: &mut Bits<'_>) -> Option<u16> {
            let mut code = 0i32;
            let mut first = 0i32;
            let mut index = 0i32;
            for len in 1..=15 {
                code |= bits.read(1)? as i32;
                let count = i32::from(self.counts[len]);
                if code - count < first {
                    return self.symbols.get((index + (code - first)) as usize).copied();
                }
                index += count;
                first = (first + count) << 1;
                code <<= 1;
            }
            None
        }
    }

    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025,
        1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    let mut bits = Bits { buf: deflate, pos: 0, bit_buf: 0, bit_cnt: 0 };
    let mut out = Vec::new();

    loop {
        let bfinal = bits.read(1)?;
        let btype = bits.read(2)?;
        match btype {
            0 => {
                let hdr = bits.read_bytes(4)?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]);
                let nlen = u16::from_le_bytes([hdr[2], hdr[3]]);
                if len != !nlen {
                    return None;
                }
                let len_usize = len as usize;
                if out.len().checked_add(len_usize)? > max_out {
                    return None;
                }
                let block = bits.read_bytes(len_usize)?;
                out.extend_from_slice(block);
            }
            1 | 2 => {
                let (lit_huff, dist_huff) = if btype == 1 {
                    let mut lit = vec![8u8; 144];
                    lit.extend( std::iter::repeat_n(9u8, 112));
                    lit.extend(std::iter::repeat_n(7u8, 24));
                    lit.extend(std::iter::repeat_n(8u8, 8));
                    let dist = vec![5u8; 32];
                    (Huff::build(&lit)?, Huff::build(&dist)?)
                } else {
                    let hlit = bits.read(5)? as usize + 257;
                    let hdist = bits.read(5)? as usize + 1;
                    let hclen = bits.read(4)? as usize + 4;
                    if hlit > 286 || hdist > 30 {
                        return None;
                    }
                    let mut cl_lens = [0u8; 19];
                    for &idx in CL_ORDER.iter().take(hclen) {
                        cl_lens[idx] = bits.read(3)? as u8;
                    }
                    let cl_huff = Huff::build(&cl_lens)?;
                    let mut lens = Vec::with_capacity(hlit + hdist);
                    while lens.len() < hlit + hdist {
                        let sym = cl_huff.decode(&mut bits)?;
                        match sym {
                            0..=15 => lens.push(sym as u8),
                            16 => {
                                let prev = *lens.last()?;
                                let rep = bits.read(2)? as usize + 3;
                                if lens.len() + rep > hlit + hdist {
                                    return None;
                                }
                                lens.resize(lens.len() + rep, prev);
                            }
                            17 => {
                                let rep = bits.read(3)? as usize + 3;
                                if lens.len() + rep > hlit + hdist {
                                    return None;
                                }
                                lens.resize(lens.len() + rep, 0);
                            }
                            18 => {
                                let rep = bits.read(7)? as usize + 11;
                                if lens.len() + rep > hlit + hdist {
                                    return None;
                                }
                                lens.resize(lens.len() + rep, 0);
                            }
                            _ => return None,
                        }
                    }
                    (Huff::build(&lens[..hlit])?, Huff::build(&lens[hlit..])?)
                };

                loop {
                    let sym = lit_huff.decode(&mut bits)?;
                    if sym < 256 {
                        if out.len() >= max_out {
                            return None;
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let l_idx = (sym as usize).checked_sub(257)?;
                        let base_len = *LEN_BASE.get(l_idx)? as usize;
                        let extra_len = bits.read(*LEN_EXTRA.get(l_idx)?)? as usize;
                        let length = base_len + extra_len;
                        let d_sym = dist_huff.decode(&mut bits)? as usize;
                        let base_dist = *DIST_BASE.get(d_sym)? as usize;
                        let extra_dist = bits.read(*DIST_EXTRA.get(d_sym)?)? as usize;
                        let dist = base_dist + extra_dist;
                        if dist == 0 || dist > out.len() || out.len().checked_add(length)? > max_out {
                            return None;
                        }
                        for _ in 0..length {
                            let b = out[out.len() - dist];
                            out.push(b);
                        }
                    }
                }
            }
            _ => return None,
        }
        if bfinal != 0 {
            break;
        }
    }

    if adler32(&out) != expected_adler {
        return None;
    }
    Some(out)
}

/// Wraps raw RGB (`color_type = 2`) or RGBA (`color_type = 6`) pixels into a valid PNG stream
/// using stored (uncompressed) deflate blocks so GPUI can render raw Kitty `f=24` / `f=32` images.
pub fn encode_uncompressed_png(width: u32, height: u32, color_type: u8, pixels: &[u8]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width > MAX_IMAGE_DIM || height > MAX_IMAGE_DIM {
        return None;
    }
    let channels: usize = match color_type {
        2 => 3,
        6 => 4,
        _ => return None,
    };
    let row_bytes = (width as usize).checked_mul(channels)?;
    let expected = row_bytes.checked_mul(height as usize)?;
    if expected > MAX_BYTES || pixels.len() < expected {
        return None;
    }

    let scanline_cap = row_bytes.checked_add(1)?.checked_mul(height as usize)?;
    let mut raw_scanlines = Vec::with_capacity(scanline_cap);
    for row in 0..height as usize {
        raw_scanlines.push(0u8); // Filter type 0 (None).
        let start = row * row_bytes;
        raw_scanlines.extend_from_slice(&pixels[start..start + row_bytes]);
    }

    // Zlib stream: CMF=0x78, FLG=0x01, uncompressed deflate blocks, Adler-32 checksum.
    let mut zlib = Vec::with_capacity(raw_scanlines.len() + 64);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let chunks: Vec<&[u8]> = if raw_scanlines.is_empty() {
        vec![&[]]
    } else {
        raw_scanlines.chunks(65_535).collect()
    };
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_last = idx + 1 == chunks.len();
        zlib.push(u8::from(is_last));
        let len = chunk.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    zlib.extend_from_slice(&adler32(&raw_scanlines).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, color_type, 0, 0, 0]);
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    Some(png)
}

const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

fn crc32(kind: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for &b in kind.iter().chain(data.iter()) {
        let idx = ((crc ^ u32::from(b)) & 0xff) as usize;
        crc = (crc >> 8) ^ CRC32_TABLE[idx];
    }
    !crc
}

fn write_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(kind, data).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1_u32;
    let mut b = 0_u32;
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

/// Maximum bytes accumulated for a single APC (`ESC _ ... ST`) or iTerm2 (`OSC 1337`) sequence (4 MiB).
pub const APC_MAX_PAYLOAD: usize = MAX_APC_PAYLOAD;

#[derive(Clone, Debug, PartialEq)]
pub enum ApcEvent {
    KittyImage(u32),
    ItermImage(u32),
    AgentEvent(serde_json::Value),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ApcKind {
    #[default]
    Apc,
    Osc,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ApcState {
    #[default]
    Ground,
    Escape,
    Collect(ApcKind),
    CollectEscape(ApcKind),
    /// A string that is left out (one of an OSC that is no picture of iTerm2, or one that is longer than the bound), by the kind of the string, which says what ends it (`step`).
    Skip(ApcKind),
    SkipEscape,
}

/// Stateful stream scanner for APC (`ESC _ ... ST`) and iTerm2 (`OSC 1337 ; File=... : <base64> ST`) sequences.
/// Enforces a hard `APC_MAX_PAYLOAD` (4 MiB) cap per sequence so malformed streams never grow memory unboundedly.
#[derive(Default)]
pub struct ApcParser {
    state: ApcState,
    payload: Vec<u8>,
    /// The width and height of a cell in points, as the window draws it (`set_cell`): with it the parser knows how many rows and columns a
    /// picture covers and moves the cursor past them. Nothing until the window has said (a pane that has no window yet).
    cell: (f32, f32),
}

impl ApcParser {
    #[cfg(any(test, test_support))]
    pub fn buffered_len(&self) -> usize {
        self.payload.len()
    }

    /// Says how big a cell is in points, as the window draws the pane (`Terminal::set_size`).
    pub fn set_cell(&mut self, width: f32, height: f32) {
        self.cell = (width, height);
    }

    /// The bytes that move the cursor past the picture that the sequence just read put on the screen, as a terminal that shows pictures does
    /// (Kitty's protocol, which pictures of iTerm2 follow where both are taken): down by the rows that the picture covers less one, and right
    /// by the columns that it covers (on Windows not by the columns: the console host does not know them), so that what the program prints next, a newline and the prompt, is under the picture and not behind it.
    /// None for a picture that the program asked to leave the cursor alone (`C=1`), and for a cell whose size the window has not said: the
    /// picture then covers what is printed after it, as it did (b569). The size of the picture in cells is what the window draws
    /// (`Placement::layout_size`, as `images_view` takes it), and never more than the screen, whose rows the program can scroll but not outgrow.
    fn past_the_picture<T: alacritty_terminal::event::EventListener>(
        &self,
        images: &mut ImageStore,
        term: &alacritty_terminal::term::Term<T>,
    ) -> Option<Vec<u8>> {
        use alacritty_terminal::grid::Dimensions as _;
        let landing = images.take_landing()?;
        let (cell_w, cell_h) = self.cell;
        if landing.keep_cursor || !(cell_w >= 1.0 && cell_h >= 1.0) {
            return None;
        }
        let stored = images.get(landing.placement.image_id)?;
        let columns = term.columns();
        let (width, height) = landing.placement.layout_size(stored, cell_w, cell_h, columns);
        let rows = ((height / cell_h).ceil().max(1.0) as usize).min(term.screen_lines().max(1));
        let covered = (width / cell_w).ceil().max(1.0) as usize;
        // Not on Windows: the console host between the program and the pane keeps a screen of its own and does not know that a picture took columns. Its cursor stays in the column where the picture began, so
        // for the line that follows it sends a line feed and no carriage return, and with the cursor moved right that line began at the picture's right edge (looked at, A875 item 4). The rows it can
        // not be told either, but they are right where the program is at the foot of the screen, which is where a pane in use is (a picture printed higher is out of step with it: the notes of `os_conpty`).
        let column = if cfg!(windows) {
            landing.placement.col as usize
        } else {
            (landing.placement.col as usize).saturating_add(covered).min(columns.saturating_sub(1))
        };
        let mut bytes = vec![b'\n'; rows - 1];
        bytes.extend_from_slice(format!("\x1b[{}G", column + 1).as_bytes());
        Some(bytes)
    }

    /// Advances the terminal emulator and intercepts APC / OSC 1337 sequences at the exact cursor position where
    /// they finish.
    pub fn advance<T: alacritty_terminal::event::EventListener>(
        &mut self,
        parser: &mut alacritty_terminal::vte::ansi::Processor,
        term: &mut alacritty_terminal::term::Term<T>,
        taps: &mut crate::osc::Taps,
        images: &mut ImageStore,
        bytes: &[u8],
    ) {
        use alacritty_terminal::grid::Dimensions as _;
        let mut cursor = 0usize;
        let mut i = 0usize;
        while i < bytes.len() {
            if self.state == ApcState::Ground {
                let Some(off) = bytes[i..].iter().position(|&b| b == 0x1b) else {
                    break;
                };
                i += off;
            } else if matches!(self.state, ApcState::Skip(_)) {
                let Some(off) = bytes[i..].iter().position(|&b| matches!(b, 0x07 | 0x1b | 0x18 | 0x1a)) else {
                    break;
                };
                i += off;
            }
            let byte = bytes[i];
            if let Some(kind) = self.step(byte) {
                if cursor <= i {
                    crate::osc::advance(parser, term, taps, None, &bytes[cursor..=i]);
                    cursor = i + 1;
                }
                let point = term.grid().cursor.point;
                let history = term.grid().history_size();
                let payload = std::mem::take(&mut self.payload);
                images.forget_landing();
                let event = Self::dispatch(kind, &payload, images, point.line.0, point.column.0 as u16, history);
                if matches!(event, Some(ApcEvent::KittyImage(_) | ApcEvent::ItermImage(_)))
                    && let Some(past) = self.past_the_picture(images, term)
                {
                    crate::osc::advance(parser, term, taps, None, &past);
                }
            }
            i += 1;
        }
        if cursor < bytes.len() {
            crate::osc::advance(parser, term, taps, None, &bytes[cursor..]);
        }
    }

    /// Feeds raw bytes directly against `images` at `(grid_line, col, history_size)` and returns decoded events.
    #[cfg(any(test, test_support))]
    pub fn feed(
        &mut self,
        bytes: &[u8],
        images: &mut ImageStore,
        grid_line: i32,
        col: u16,
        history_size: usize,
    ) -> Vec<ApcEvent> {
        let mut out = Vec::new();
        for &byte in bytes {
            if let Some(kind) = self.step(byte) {
                let payload = std::mem::take(&mut self.payload);
                if let Some(ev) = Self::dispatch(kind, &payload, images, grid_line, col, history_size) {
                    out.push(ev);
                }
            }
        }
        out
    }

    fn dispatch(
        kind: ApcKind,
        payload: &[u8],
        images: &mut ImageStore,
        grid_line: i32,
        col: u16,
        history_size: usize,
    ) -> Option<ApcEvent> {
        match kind {
            ApcKind::Apc => {
                if let Some(rest) = payload.strip_prefix(b"G") {
                    images.handle_kitty(rest, grid_line, col, history_size).map(ApcEvent::KittyImage)
                } else if payload.starts_with(b"cursio;") {
                    crate::tsp::parse_apc_cursio(payload).map(ApcEvent::AgentEvent)
                } else {
                    None
                }
            }
            ApcKind::Osc => {
                let rest = payload.strip_prefix(b"1337;")?;
                images.handle_iterm2(rest, grid_line, col, history_size).map(ApcEvent::ItermImage)
            }
        }
    }

    fn step(&mut self, byte: u8) -> Option<ApcKind> {
        match self.state {
            ApcState::Ground => {
                if byte == 0x1b {
                    self.state = ApcState::Escape;
                }
                None
            }
            ApcState::Escape => {
                self.state = match byte {
                    b'_' => {
                        self.payload.clear();
                        ApcState::Collect(ApcKind::Apc)
                    }
                    b']' => {
                        self.payload.clear();
                        ApcState::Collect(ApcKind::Osc)
                    }
                    0x1b => ApcState::Escape,
                    _ => ApcState::Ground,
                };
                None
            }
            ApcState::Collect(kind) => match byte {
                // A `BEL` ends the string of an OSC (the picture of iTerm2) and not the string of an APC (the picture of Kitty), which ends at `ESC \` only: the emulator keeps what follows a `BEL` in an APC
                // string as a part of it, and a scanner that took the `BEL` for the end would place a picture and be out of a string where the emulator is in it. In the string of an APC a `BEL` is data of the
                // picture, which is not one then (the data of a picture is base64).
                0x07 if kind == ApcKind::Osc => {
                    self.state = ApcState::Ground;
                    Some(kind)
                }
                0x1b => {
                    self.state = ApcState::CollectEscape(kind);
                    None
                }
                0x18 | 0x1a => {
                    self.payload = Vec::new();
                    self.state = ApcState::Ground;
                    None
                }
                _ => {
                    if kind == ApcKind::Osc && self.payload.len() < 5 && b"1337;"[self.payload.len()] != byte {
                        self.payload.clear();
                        self.state = ApcState::Skip(kind);
                        return None;
                    }
                    if self.payload.len() >= APC_MAX_PAYLOAD {
                        self.payload = Vec::new();
                        self.state = ApcState::Skip(kind);
                    } else {
                        self.payload.push(byte);
                    }
                    None
                }
            },
            ApcState::CollectEscape(kind) => match byte {
                b'\\' => {
                    self.state = ApcState::Ground;
                    Some(kind)
                }
                b'_' => {
                    self.payload.clear();
                    self.state = ApcState::Collect(ApcKind::Apc);
                    None
                }
                b']' => {
                    self.payload.clear();
                    self.state = ApcState::Collect(ApcKind::Osc);
                    None
                }
                0x1b => {
                    self.state = ApcState::Escape;
                    None
                }
                _ => {
                    self.payload = Vec::new();
                    self.state = ApcState::Ground;
                    None
                }
            },
            ApcState::Skip(kind) => {
                self.state = match byte {
                    0x07 if kind == ApcKind::Osc => ApcState::Ground,
                    0x18 | 0x1a => ApcState::Ground,
                    0x1b => ApcState::SkipEscape,
                    _ => ApcState::Skip(kind),
                };
                None
            }
            ApcState::SkipEscape => {
                self.state = match byte {
                    b'\\' => ApcState::Ground,
                    b'_' => {
                        self.payload.clear();
                        ApcState::Collect(ApcKind::Apc)
                    }
                    b']' => {
                        self.payload.clear();
                        ApcState::Collect(ApcKind::Osc)
                    }
                    0x1b => ApcState::Escape,
                    _ => ApcState::Ground,
                };
                None
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn sample_png(width: u32, height: u32) -> Vec<u8> {
        let pixels = vec![255u8; (width * height * 4) as usize];
        encode_uncompressed_png(width, height, 6, &pixels).unwrap()
    }

    #[test]
    fn kitty_png_rgb_and_rgba_transmit_place_and_delete() {
        let mut store = ImageStore::new();
        let png = sample_png(4, 2);
        let b64 = crate::mcp::base64(&png);

        // `a=T,f=100,i=7`: transmit PNG and place immediately at (line=3, col=5).
        let id = store.handle_kitty(format!("a=T,f=100,i=7,c=10,r=4;{b64}").as_bytes(), 3, 5, 12).unwrap();
        assert_eq!(id, 7);
        assert_eq!(store.len(), 1);
        assert_eq!(store.get(7).unwrap().width, 4);
        assert_eq!(store.get(7).unwrap().height, 2);
        assert_eq!(store.placements().len(), 1);
        assert_eq!(store.placements()[0].line, 3);
        assert_eq!(store.placements()[0].col, 5);
        assert_eq!(store.placements()[0].current_line(15), 0);

        // `a=t,f=24,s=2,v=2,i=8`: transmit 24-bit RGB without placing, then `a=p,i=8` places it.
        let rgb_b64 = crate::mcp::base64(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0]);
        let id2 = store.handle_kitty(format!("a=t,f=24,s=2,v=2,i=8;{rgb_b64}").as_bytes(), 0, 0, 12).unwrap();
        assert_eq!(id2, 8);
        assert_eq!(store.len(), 2);
        assert_eq!(store.placements().len(), 1);
        store.handle_kitty(b"a=p,i=8,c=4,r=2", 6, 2, 12).unwrap();
        assert_eq!(store.placements().len(), 2);
        assert_eq!(store.placements()[1].image_id, 8);
        assert_eq!(store.placements()[1].line, 6);
        assert_eq!(store.placements()[1].col, 2);

        // `a=T,f=32,s=1,v=1,i=9`: transmit 32-bit RGBA.
        let rgba_b64 = crate::mcp::base64(&[10, 20, 30, 255]);
        store.handle_kitty(format!("a=T,f=32,s=1,v=1,i=9;{rgba_b64}").as_bytes(), 7, 0, 12).unwrap();
        assert_eq!(store.len(), 3);
        assert_eq!(store.get(9).unwrap().format, PixelFormat::Rgba);

        // `a=d,d=i,i=8`: delete image 8 and its placements.
        store.handle_kitty(b"a=d,d=i,i=8;", 0, 0, 12);
        assert_eq!(store.len(), 2);
        assert!(store.get(8).is_none());
        assert!(store.placements().iter().all(|p| p.image_id != 8));

        // `a=d`: delete all remaining images and placements.
        store.handle_kitty(b"a=d;", 0, 0, 12);
        assert!(store.is_empty());
        assert!(store.placements().is_empty());
        assert_eq!(store.total_bytes(), 0);
    }

    #[test]
    fn iterm2_osc_1337_parses_inline_images_and_dimensions() {
        let mut store = ImageStore::new();
        let png = sample_png(8, 6);
        let b64 = crate::mcp::base64(&png);

        let id = store
            .handle_iterm2(format!("File=inline=1;width=12;height=4;size={}:{b64}", png.len()).as_bytes(), 4, 1, 0)
            .unwrap();
        assert_eq!(store.len(), 1);
        let img = store.get(id).unwrap();
        assert_eq!((img.width, img.height), (8, 6));
        assert_eq!(store.placements().len(), 1);
        assert_eq!(store.placements()[0].cols, Some(12));
        assert_eq!(store.placements()[0].rows, Some(4));

        // Non-inline downloads (`inline=0`) are ignored by the inline image store.
        assert!(store.handle_iterm2(format!("File=inline=0:{b64}").as_bytes(), 0, 0, 0).is_none());
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn lru_evicts_oldest_when_image_count_or_total_bytes_exceeds_cap() {
        let mut store = ImageStore::new();
        for i in 1..=(MAX_IMAGES as u32 + 4) {
            store.insert_image(Some(i), PixelFormat::Rgba, 1, 1, vec![i as u8, 0, 0, 255]).unwrap();
            if i == 1 {
                // Touch image 1 after image 2 so image 2 becomes the oldest when eviction starts.
            }
        }
        assert_eq!(store.len(), MAX_IMAGES);
        assert!(store.get(1).is_none());
        assert!(store.get(4).is_none());
        assert!(store.get(5).is_some());
        assert!(store.get(MAX_IMAGES as u32 + 4).is_some());

        // Touching image 5 keeps it alive when one more image is inserted.
        assert!(store.touch(5));
        store.insert_image(Some(100), PixelFormat::Rgba, 1, 1, vec![1, 2, 3, 4]).unwrap();
        assert_eq!(store.len(), MAX_IMAGES);
        assert!(store.get(5).is_some());
        assert!(store.get(6).is_none());

        // Byte cap (32 MiB): two 10 MiB images cannot coexist, for each is held twice (as it came and as the PNG that is drawn from; mended to the NEW fact, b2687, when the charge was the first
        // copy alone and the test took 20 MiB ones); inserting the second evicts the first. The 400 bytes more are the pixels of the 10 by 10 that it is painted as (b2812: the head of these bytes
        // says no size, so the size that was given is the one that is charged for).
        let mut byte_store = ImageStore::new();
        let ten_mib: usize = 10 * 1024 * 1024;
        byte_store.insert_image(Some(1), PixelFormat::Png, 10, 10, vec![0u8; ten_mib]).unwrap();
        assert_eq!(byte_store.total_bytes(), 2 * ten_mib + 10 * 10 * 4);
        byte_store.insert_image(Some(2), PixelFormat::Png, 10, 10, vec![1u8; ten_mib]).unwrap();
        assert_eq!(byte_store.len(), 1);
        assert_eq!(byte_store.total_bytes(), 2 * ten_mib + 10 * 10 * 4);
        assert!(byte_store.get(1).is_none());
        assert!(byte_store.get(2).is_some());

        // Decompression-bomb PNG whose decoded RGBA exceeds MAX_BYTES (e.g. 16384x16384 = 1 GiB) is rejected even when compressed bytes are tiny.
        assert!(byte_store.insert_image(Some(3), PixelFormat::Png, 16_384, 16_384, vec![0u8; 64]).is_none());
        assert!(byte_store.get(3).is_none());
    }

    #[test]
    fn utf8_emojis_and_smart_quotes_do_not_trigger_c1_apc_or_truncate_apc_payloads() {
        let mut parser = ApcParser::default();
        let mut store = ImageStore::new();

        // Normal UTF-8 text containing 0x9f (😀 = F0 9F 98 80), 0x9d (🤔 = F0 9F A4 94), and 0x9c (“ = E2 80 9C)
        // must never enter Collect state or buffer bytes.
        let utf8_stream = "Hello 😀 world 🤔 “smart quotes” and more text\r\n";
        let events = parser.feed(utf8_stream.as_bytes(), &mut store, 0, 0, 0);
        assert!(events.is_empty());
        assert_eq!(parser.buffered_len(), 0);

        // An APC agent JSON payload containing “ (E2 80 9C, which ends in 0x9c) must not be truncated mid-string.
        let apc_json = "\x1b_cursio;{\"title\":\"Say \u{201c}hello\u{201d} 😀\"}\x1b\\";
        let events = parser.feed(apc_json.as_bytes(), &mut store, 0, 0, 0);
        assert_eq!(
            events,
            vec![ApcEvent::AgentEvent(serde_json::json!({"title": "Say \u{201c}hello\u{201d} 😀"}))]
        );
    }

    #[test]
    fn kitty_chunked_transmit_survives_unrelated_delete_and_resets_on_new_image_id() {
        let mut store = ImageStore::new();
        let png = sample_png(4, 4);
        let b64 = crate::mcp::base64(&png);
        let mid = b64.len() / 2;
        let (part1, part2) = (&b64[..mid], &b64[mid..]);

        // Seed an unrelated image 99 first.
        store.handle_kitty(format!("a=t,f=100,i=99;{b64}").as_bytes(), 0, 0, 0).unwrap();
        assert!(store.get(99).is_some());

        // Start chunked transmit for image 10 (`m=1`), then delete unrelated image 99 mid-transfer, then finish `m=0`.
        assert!(store.handle_kitty(format!("a=T,f=100,i=10,m=1;{part1}").as_bytes(), 1, 0, 0).is_none());
        store.handle_kitty(b"a=d,d=i,i=99;", 1, 0, 0);
        assert!(store.get(99).is_none());
        let finished_id = store.handle_kitty(format!("m=0;{part2}").as_bytes(), 1, 0, 0);
        assert_eq!(finished_id, Some(10), "unrelated delete must not abort in-flight chunked transmit");
        assert!(store.get(10).is_some());

        // Start an aborted chunked transmit for image 20 (`m=1` with garbage), then send a fresh single-chunk image 21.
        assert!(store.handle_kitty(format!("a=T,f=100,i=20,m=1;{part1}").as_bytes(), 2, 0, 0).is_none());
        let fresh_id = store.handle_kitty(format!("a=T,f=100,i=21;{b64}").as_bytes(), 2, 0, 0);
        assert_eq!(fresh_id, Some(21), "new transmit with different id must discard stale partial state");
        assert!(store.get(21).is_some());
    }

    #[test]
    fn table_crc32_matches_ieee_standard_check_value() {
        // Standard IEEE 802.3 CRC-32 of "123456789" is 0xCBF43926.
        assert_eq!(crc32(b"1234", b"56789"), 0xcbf4_3926);
    }
}

#[cfg(test)]
#[path = "term_images_shared_tests.rs"]
mod shared_tests;

#[cfg(test)]
#[path = "term_images_kitty_media_tests.rs"]
mod kitty_media_tests;

#[cfg(test)]
#[path = "term_images_decoded_tests.rs"]
mod decoded_tests;

/// Where the cursor is after a picture on Windows, where a console host sits in front of the pane.
#[cfg(test)]
#[path = "term_images_console_tests.rs"]
mod console_tests;

/// A picture whose head says a side that no pane takes is refused, and is not kept as a sliver.
#[cfg(test)]
#[path = "term_images_head_cap_tests.rs"]
mod head_cap_tests;

#[cfg(test)]
#[path = "term_images_interrupted_tests.rs"]
mod interrupted_tests;

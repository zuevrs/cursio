//! The picture kind of the plugin protocol (b2696): what a plugin PROCESS may send as a picture, and how the host reads it.
//!
//! A picture is a file of the plugin's own folder (`src`, a path below it) or its bytes (`data`, in base64), and never an address: the window has no HTTP client
//! (`outbound_tests::hosts` pins it), so a plugin never makes this computer fetch anything, and a word that is written as an address (`https://`, `data:`, `file:`,
//! `//host`) is refused with the reason, not read as a path. It is a PNG, a JPEG or a WebP by what its first bytes say, with a size that can be read from its head, and
//! it stays within four caps: the bytes of one picture (`MAX_PICTURE_BYTES`, the scenes' own), its pixels (`MOST_PIXELS`), how many a document holds (`MOST_PICTURES`) and
//! what they weigh together (`MOST_TOGETHER`).
//!
//! The host reads and checks the picture where the plugin runs and then WRITES what it checked as a file of its own, named by its bytes, in a folder of Cursio's data that
//! only the person may use (`kept_dir`): what the window is told is that file (`Picture`), so that what is drawn is what was checked (a file of the plugin's folder that is
//! swapped for another one after the check is never what is drawn), and the window draws it through `picture_cache::source`, which holds a few decoded and no more. A
//! window that shows another Computer is told a path of that computer, not of its own: it reads no picture of a foreign machine (`tsp_view`).
//!
//! Plain functions over bytes and files, with no state of their own but the `Budget` of the one document that is being read.

use super::MAX_PICTURE_BYTES;
use crate::plugin_scenes::{PictureFormat, sniff};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// The most pictures that one document (or one place) may hold.
pub const MOST_PICTURES: usize = 8;
/// The most that the pictures of one document weigh together, in bytes. A picture is kept as a file once, and the same picture again is no new file, but what a document asks
/// to have read and written is bounded all the same: a document is told again up to ten times a second.
pub const MOST_TOGETHER: u64 = 4 << 20;
/// The most pixels of one picture, width times height: 2048 by 2048. What the window holds of a picture it draws is four bytes for each pixel, so this is 16 MiB for the
/// largest, and the sizes in a head of a file are the sender's word, which a decoder is not made to believe.
pub const MOST_PIXELS: u64 = 4 << 20;
/// The most characters of the base64 that holds one picture's bytes (what `MAX_PICTURE_BYTES` weighs, a third more): a longer text is not read at all.
pub const MOST_BASE64: usize = (MAX_PICTURE_BYTES as usize).div_ceil(3) * 4;
/// The most that the pictures of all the plugins weigh in the folder of kept pictures: the one that was used longest ago goes first (`kept_pictures`). It is its own folder and
/// its own cap, so that a plugin that sends many pictures never takes the place of the pictures of a person's Threads (`kept_pictures::images_dir`).
pub const MOST_KEPT: u64 = 64 << 20;

/// Why a picture was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// More than a document may hold of pictures (how many, how big, how many pixels): the plugin is to say less.
    Cap(String),
    /// Not a picture that the protocol reads (an address, a path that leads out of the folder, a file that is no picture).
    Bad(String),
}

impl Refusal {
    pub fn message(&self) -> &str {
        match self {
            Refusal::Cap(why) | Refusal::Bad(why) => why,
        }
    }
}

/// A picture that was read, checked and kept: the file that holds it, and its size in pixels. This is what a window is told, and it is the only thing that is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    /// Whole, a PNG, a JPEG or a WebP, written by Cursio itself into `kept_dir` on the computer where the plugin runs.
    pub file: String,
    pub width: u32,
    pub height: u32,
}

/// What one document has used of the caps that are for all its pictures together.
#[derive(Clone, Debug, Default)]
pub struct Budget {
    pictures: usize,
    bytes: u64,
}

impl Budget {
    fn count(&mut self) -> Result<(), Refusal> {
        if self.pictures >= MOST_PICTURES {
            return Err(Refusal::Cap(format!("more than {MOST_PICTURES} pictures, and a document may have {MOST_PICTURES}")));
        }
        self.pictures += 1;
        Ok(())
    }

    fn weigh(&mut self, bytes: u64) -> Result<(), Refusal> {
        if self.bytes.saturating_add(bytes) > MOST_TOGETHER {
            return Err(Refusal::Cap(format!("the pictures weigh more than {} MiB together", MOST_TOGETHER >> 20)));
        }
        self.bytes += bytes;
        Ok(())
    }
}

/// Where the pictures that plugins sent are kept: a folder of Cursio's data, for the person alone.
pub fn kept_dir() -> PathBuf {
    crate::config::data_dir().join("plugin-pictures")
}

/// Whether `file` is a file that the host kept: one directly in `kept_dir`. The folder is compared whole, so a name with `..` in it, or one that lies a folder deeper, is not. A
/// window draws no file of a picture node that is not, and a document that is not a plugin's draws none at all (`tsp_view`): the path in a node is the host's word, never a plugin's.
/// On another Computer the folder is that computer's, whose path is not this one's; a window that shows it takes no chip (`plugin_places`) and no picture from it.
pub fn is_kept(file: &str) -> bool {
    Path::new(file).parent().is_some_and(|parent| parent == kept_dir().as_path())
}

/// Whether `text` is written as an address: a scheme before a colon (`https:`, `data:`, `file:`), or two slashes first. A path of a plugin's folder is neither.
fn is_address(text: &str) -> bool {
    let text = text.trim_start();
    text.starts_with("//") || text.split_once(':').is_some_and(|(scheme, _)| !scheme.is_empty() && scheme.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.')))
}

/// The text of `key` in `spec`: none when it is not said, and a refusal when it is said as anything but text.
fn text_of<'a>(spec: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, Refusal> {
    match spec.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(Refusal::Bad(format!("`{key}` of a picture is text"))),
    }
}

/// The bytes of the file `src` below `folder`: the path is written as a manifest's must be (no `.` or `..`, no root, one of the three kinds of name), the file is a plain file
/// that lies inside the folder once every link is followed (`plugin_scenes` reads a scene's layers by the same rules), and it weighs at most `MAX_PICTURE_BYTES`.
fn from_folder(src: &str, folder: &Path) -> Result<Vec<u8>, Refusal> {
    let shown = crate::program_status::shown(src, 60);
    if is_address(src) {
        return Err(Refusal::Bad(format!(
            "picture `{shown}` is an address, and a picture is a file of the plugin's folder (`src`) or its bytes (`data`): this computer fetches nothing from the web"
        )));
    }
    if let Some(problem) = crate::plugin_host::backgrounds::picture_path_problem(src) {
        return Err(Refusal::Bad(format!("picture `{shown}` {problem}")));
    }
    let root = std::fs::canonicalize(folder).map_err(|error| Refusal::Bad(format!("the plugin's folder cannot be read: {}", crate::io_words::why_at(folder, &error))))?;
    let joined = root.join(src);
    let real = std::fs::canonicalize(&joined).map_err(|error| Refusal::Bad(format!("picture `{shown}` cannot be read: {}", crate::io_words::why_at(&joined, &error))))?;
    if !real.starts_with(&root) {
        return Err(Refusal::Bad(format!("picture `{shown}` lies outside the plugin's folder (a link leads out of it)")));
    }
    let meta = std::fs::metadata(&real).map_err(|error| Refusal::Bad(format!("picture `{shown}` cannot be read: {}", crate::io_words::why_at(&real, &error))))?;
    if !meta.is_file() {
        return Err(Refusal::Bad(format!("picture `{shown}` is not a file")));
    }
    if meta.len() > MAX_PICTURE_BYTES {
        return Err(Refusal::Cap(format!("picture `{shown}` is {} bytes, and a picture may have {} MiB", meta.len(), MAX_PICTURE_BYTES >> 20)));
    }
    // One byte more than the cap is asked for: a file that grew after it was measured is told by its length and not cut short.
    let mut bytes = Vec::new();
    std::fs::File::open(&real)
        .and_then(|file| file.take(MAX_PICTURE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| Refusal::Bad(format!("picture `{shown}` cannot be read: {}", crate::io_words::why_at(&real, &error))))?;
    if bytes.len() as u64 > MAX_PICTURE_BYTES {
        return Err(Refusal::Cap(format!("picture `{shown}` is more than {} MiB, and a picture may have that", MAX_PICTURE_BYTES >> 20)));
    }
    Ok(bytes)
}

/// The bytes that `data` holds in base64: its length is looked at before anything is decoded.
fn from_base64(data: &str) -> Result<Vec<u8>, Refusal> {
    if data.len() > MOST_BASE64 {
        return Err(Refusal::Cap(format!("the bytes of a picture are more than {} MiB, and a picture may have that", MAX_PICTURE_BYTES >> 20)));
    }
    if is_address(data) {
        return Err(Refusal::Bad("`data` of a picture is its bytes in base64, not an address: this computer fetches nothing from the web".to_string()));
    }
    let bytes = crate::term_images::decode_base64(data.as_bytes()).ok_or_else(|| Refusal::Bad("`data` of a picture is not base64".to_string()))?;
    if bytes.is_empty() {
        return Err(Refusal::Bad("`data` of a picture is empty".to_string()));
    }
    if bytes.len() as u64 > MAX_PICTURE_BYTES {
        return Err(Refusal::Cap(format!("the bytes of a picture are more than {} MiB, and a picture may have that", MAX_PICTURE_BYTES >> 20)));
    }
    Ok(bytes)
}

/// What the bytes are: a PNG, a JPEG or a WebP by their first bytes, never by a name, with a size that their head says and that is within `MOST_PIXELS`.
fn vet(bytes: &[u8]) -> Result<(PictureFormat, u32, u32), Refusal> {
    let format = sniff(&bytes[..bytes.len().min(12)]).ok_or_else(|| Refusal::Bad("a picture is a PNG, a JPEG or a WebP (the start of its bytes says it is something else)".to_string()))?;
    let (width, height) = crate::term_images::image_dimensions(bytes).ok_or_else(|| {
        Refusal::Bad(format!("the size of the picture cannot be read (cut short, damaged, or more than {} pixels on a side)", crate::term_images::MAX_IMAGE_DIM))
    })?;
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(Refusal::Cap(format!("a picture of {width} by {height} pixels, and a picture may have {MOST_PIXELS} pixels")));
    }
    Ok((format, width, height))
}

/// The picture as a file of `keep_in`, named by what it is made of so that the same picture twice is one file: a folder that is not the person's own, or that others can write
/// in, is refused before anything is written, the file is written whole and renamed, and the folder is held to `MOST_KEPT` (the picture that was used longest ago goes first).
fn keep(bytes: &[u8], format: PictureFormat, keep_in: &Path) -> std::io::Result<PathBuf> {
    use crate::os_fs::DirBuilderExt as _;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(keep_in)?;
    let folder = std::fs::symlink_metadata(keep_in)?;
    if !crate::os_fs::is_own_private_folder(&folder) {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "the folder for the pictures of plugins is not the user's alone"));
    }
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3));
    let extension = if format == PictureFormat::Jpeg { "jpg" } else { format.word() };
    let path = keep_in.join(format!("plugin-{:x}-{hash:016x}.{extension}", bytes.len()));
    if !std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() == bytes.len() as u64) {
        crate::scrollsave::write_atomic_file(&path, bytes, 0o600)?;
    }
    crate::kept_pictures::held_to(&path, keep_in, MOST_KEPT);
    Ok(path)
}

/// One picture as a plugin says it (`{ "src": "img/logo.png" }` or `{ "data": "<base64>" }`, any other words of the object are not its business): read from the plugin's
/// `folder` or decoded, checked, kept in `keep_in`, and counted in the document's `budget`. A picture that is refused leaves nothing kept.
pub fn take(spec: &Map<String, Value>, folder: &Path, keep_in: &Path, budget: &mut Budget) -> Result<Picture, Refusal> {
    let (src, data) = (text_of(spec, "src")?, text_of(spec, "data")?);
    let ((Some(_), None) | (None, Some(_))) = (src, data) else {
        return Err(Refusal::Bad("a picture has `src` (a file of the plugin's folder) or `data` (its bytes in base64), one of the two".to_string()));
    };
    // Counted before a file is opened: a document of nine pictures is refused by its count, not after it has read eight.
    budget.count()?;
    let bytes = match (src, data) {
        (Some(src), _) => from_folder(src, folder)?,
        (_, Some(data)) => from_base64(data)?,
        (None, None) => Vec::new(),
    };
    let (format, width, height) = vet(&bytes)?;
    budget.weigh(bytes.len() as u64)?;
    let file = keep(&bytes, format, keep_in).map_err(|error| Refusal::Bad(format!("the picture cannot be kept: {}", crate::io_words::why(&error))))?;
    Ok(Picture { file: file.to_string_lossy().into_owned(), width, height })
}

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;

#[cfg(all(test, windows))]
#[path = "picture_junction_tests.rs"]
mod junction_tests;

//! A file that is dropped on the field, picked with the `+` or copied as a file, judged as a picture by what is in it and not by its ending alone, and made a picture that an agent can read.
//!
//! `is_picture` knows seven endings, so a photo that came with another one (a TIFF or a BMP, a HEIC from a phone) went along as an ordinary file with no word that the agent could not read it, and a JPEG that
//! was called `.png` went with a name that tells the agent the wrong kind. Here the first bytes decide what a file is (`kind_of`); a kind that an agent takes, under the name of its own kind, goes as it is;
//! any other file that is a picture is made one that the agent takes (`make`): a TIFF and a BMP a PNG (`picture_png`), a HEIC a JPEG by the system's own tool (`sips`, on a Mac), run apart from the window
//! and held to a time and a size. What is made is kept as a file of the pictures that were pasted (`keep_file`) and the file that was dropped is never touched. Where nothing can be made the words of
//! `why_words` say it, and nothing goes along. A TIFF that holds more than one picture (the sheets of a scan, the small copies in a camera's raw file) is made none of them: the decoder reads the first and
//! the rest would be lost without a word, so it goes along as the file that it is (`tiff_directories`).

use super::{Picture, keep_file, picture_png};
use crate::chat;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

mod tiff_directories;

/// What a file is, as its first bytes say. Only the kinds that a photo comes in are told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Png,
    Jpeg,
    Gif,
    Webp,
    Tiff,
    Bmp,
    Heic,
}

/// How many bytes of a file are read to tell what it is: the longest sign is the twelve bytes of a WebP and of a HEIC, and a BMP is told by the size of its header, which stands at the fourteenth.
const HEAD: usize = 32;

/// How long the system's tool may take for one photo; a photo of a phone takes a fraction of a second.
const HEIC_WITHIN: Duration = Duration::from_secs(20);

/// How often the tool is looked at while it works.
const LOOK_EVERY: Duration = Duration::from_millis(25);

/// The brands that a HEIC or a HEIF names in its first box, as a phone and the Photos app write them.
const HEIC_BRANDS: [&[u8; 4]; 9] = [b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"hevm", b"hevs", b"mif1"];

/// What `head`, the first bytes of a file, says it is; none for any other kind, and for bytes that are too few to say.
pub(super) fn kind_of(head: &[u8]) -> Option<Kind> {
    let at = |from: usize, to: usize| head.get(from..to);
    let says = |from: usize, to: usize, word: &[u8]| at(from, to) == Some(word);
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Kind::Png)
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Kind::Jpeg)
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        Some(Kind::Gif)
    } else if head.starts_with(b"RIFF") && at(8, 12).is_some_and(|word| word.starts_with(b"WEBP")) {
        Some(Kind::Webp)
    } else if head.starts_with(b"II*\0") || head.starts_with(b"MM\0*") {
        Some(Kind::Tiff)
    } else if head.starts_with(b"BM") && at(14, 18).and_then(|size| <[u8; 4]>::try_from(size).ok()).is_some_and(|size| matches!(u32::from_le_bytes(size), 12 | 40 | 52 | 56 | 64 | 108 | 124)) {
        // Two letters are no proof: a text that begins with them has no header of a known size after them.
        Some(Kind::Bmp)
    } else if says(4, 8, b"ftyp") && at(8, 12).is_some_and(|brand| HEIC_BRANDS.iter().any(|known| known.as_slice() == brand)) {
        Some(Kind::Heic)
    } else {
        None
    }
}

/// What the file at `path` is, by its first bytes. A file that cannot be opened or read says nothing: the way that it is told of to the person is `attach`'s own, which opens it as well.
pub(super) fn sniff(path: &Path) -> Option<Kind> {
    use std::io::Read as _;
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0u8; HEAD];
    let mut filled = 0;
    while filled < HEAD {
        match file.read(&mut head[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    kind_of(&head[..filled])
}

impl Kind {
    /// What this kind is called as the ending of a file: the one that the agents' adapters know it by.
    fn ending(self) -> &'static str {
        match self {
            Kind::Png => "png",
            Kind::Jpeg => "jpg",
            Kind::Gif => "gif",
            Kind::Webp => "webp",
            Kind::Tiff => "tiff",
            Kind::Bmp => "bmp",
            Kind::Heic => "heic",
        }
    }

    /// Whether an agent takes a file of this kind as it is, when its name says the kind (`acp::wire::mime_of`).
    fn goes_as_it_is(self) -> bool {
        matches!(self, Kind::Png | Kind::Jpeg | Kind::Gif | Kind::Webp)
    }

    /// Whether the ending of `path` is one that this kind goes by, in any case.
    fn is_named_so(self, path: &Path) -> bool {
        let Some(ending) = path.extension().map(|ending| ending.to_string_lossy().to_ascii_lowercase()) else { return false };
        let endings: &[&str] = match self {
            Kind::Png => &["png"],
            Kind::Jpeg => &["jpg", "jpeg", "jfif", "jpe"],
            Kind::Gif => &["gif"],
            Kind::Webp => &["webp"],
            Kind::Tiff => &["tif", "tiff"],
            Kind::Bmp => &["bmp"],
            Kind::Heic => &["heic", "heif"],
        };
        endings.contains(&ending.as_str())
    }
}

/// Whether the file at `path`, which is of this kind, has to be made before an agent can be given it as a picture: it is a kind that no agent takes, or its name says another kind than the
/// one it is (a JPEG that is called `.png` would be told to the agent as a PNG), or its name says none.
pub(super) fn must_be_made(path: &Path, kind: Kind) -> bool {
    !(kind.goes_as_it_is() && kind.is_named_so(path))
}

/// Why a file was not made a picture that an agent can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// This computer has no way to read the kind (a HEIC where no tool of the system makes a JPEG of it): the agent cannot be given it as a picture, and the line says so.
    NoWay,
    /// The file is too large, or is not what its first bytes said, or the decoder or the tool met a fault in it, or the tool was too slow: nothing was made, and the line says one thing for all of it.
    Refused,
    /// A TIFF that holds more than one picture: a picture made of it would be of the first and the others would be lost, so nothing is made, and no line is said, for the file goes along as the file it is
    /// (`attach_made`).
    Several,
}

/// The words after `was not attached:` for a file that was not made a picture; `who` is the agent of the Thread (it may be empty, where the Thread has not said).
pub(super) fn why_words(why: Why, who: &str) -> String {
    match why {
        Why::NoWay => {
            let who = if who.is_empty() { tr!("The agent") } else { who };
            tr_f!("{who} cannot read this kind of picture", who = who)
        }
        Why::Refused | Why::Several => tr!("it cannot be read as a picture").to_string(),
    }
}

/// The picture made of the file at `path`, which is of `kind`, kept as a file in `dir` (the folder of the pictures that were pasted): its path. Called off the window's thread.
pub(super) fn make(path: &Path, kind: Kind, dir: &Path) -> Result<PathBuf, Why> {
    make_with(path, kind, dir, heic_tool().as_deref(), HEIC_WITHIN)
}

/// `make` with the tool that reads a HEIC and the time it has, so that a test is given a stand-in for the tool.
fn make_with(path: &Path, kind: Kind, dir: &Path, tool: Option<&Path>, within: Duration) -> Result<PathBuf, Why> {
    let (bytes, ending) = match kind {
        // A kind that an agent takes, under the name of another: the same bytes under the name of their own kind.
        Kind::Png | Kind::Jpeg | Kind::Gif | Kind::Webp => (read_within_the_most(path)?, kind.ending()),
        Kind::Tiff | Kind::Bmp => {
            let picture = Picture { bytes: read_within_the_most(path)?, extension: kind.ending() };
            if kind == Kind::Tiff && tiff_directories::holds_several(&picture.bytes) {
                return Err(Why::Several);
            }
            let png = picture_png::png_of(&picture).map_err(|_| Why::Refused)?;
            (png.bytes, png.extension)
        }
        Kind::Heic => (heic_as_jpeg(path, dir, tool, within)?, Kind::Jpeg.ending()),
    };
    let made = keep_file(&bytes, &stem_of(path), ending, dir).map_err(|_| Why::Refused)?;
    crate::kept_pictures::kept(&made, dir);
    Ok(made)
}

/// What the made file is called before its hash: the name of the file it was made of, in letters, digits and the marks of a name, so that a chip says which photo it is; `photo` where there is none.
fn stem_of(path: &Path) -> String {
    let stem: String = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let kept: String = stem.chars().map(|ch| if ch.is_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' }).collect();
    let kept = crate::graphemes::head(kept.trim_matches('_'), 40);
    if kept.is_empty() { "photo".to_string() } else { kept.to_string() }
}

/// The bytes of a plain file that is no larger than the most that goes with a message (`chat::MOST_FILE`); nothing for a file that is larger, is no plain file or cannot be read.
fn read_within_the_most(path: &Path) -> Result<Vec<u8>, Why> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).map_err(|_| Why::Refused)?;
    let meta = file.metadata().map_err(|_| Why::Refused)?;
    if !meta.is_file() || meta.len() > chat::MOST_FILE {
        return Err(Why::Refused);
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(chat::MOST_FILE + 1).read_to_end(&mut bytes).map_err(|_| Why::Refused)?;
    if bytes.len() as u64 > chat::MOST_FILE { Err(Why::Refused) } else { Ok(bytes) }
}

/// The system's own tool that makes a JPEG of a HEIC: `sips` on a Mac, which reads what the phones and the Photos app write. Another system has none that is a plain program (a Windows has
/// its own decoder, which is a library to be asked), so a HEIC there is a kind that no agent can be given (`Why::NoWay`).
fn heic_tool() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let tool = PathBuf::from("/usr/bin/sips");
        tool.is_file().then_some(tool)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// A folder for one conversion, inside the folder of the pictures that were pasted (which only the person can enter), that is removed when it is dropped, whatever became of the conversion.
struct Work(PathBuf);

impl Work {
    fn in_folder(dir: &Path) -> Option<Work> {
        use crate::os_fs::DirBuilderExt as _;
        static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).ok()?;
        if !crate::os_fs::is_own_private_folder(&std::fs::symlink_metadata(dir).ok()?) {
            return None;
        }
        let path = dir.join(format!(".photo-{}-{}", std::process::id(), MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::DirBuilder::new().mode(0o700).create(&path).ok()?;
        Some(Work(path))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The JPEG that `tool` makes of the HEIC at `path`: the bytes of it. The tool is run as a program of its own in a group of its own, that is ended when `within` has gone, with nothing to read
/// and nothing to say; the file is no larger than the most that goes with a message, and what comes out is looked at (a JPEG is what it must be) before it is taken for one. The folder that the tool
/// writes in is removed at the end of every way out.
fn heic_as_jpeg(path: &Path, dir: &Path, tool: Option<&Path>, within: Duration) -> Result<Vec<u8>, Why> {
    let tool = tool.ok_or(Why::NoWay)?;
    let meta = std::fs::metadata(path).map_err(|_| Why::Refused)?;
    if !meta.is_file() || meta.len() > chat::MOST_FILE {
        return Err(Why::Refused);
    }
    // An absolute path never begins with a dash, which the tool would take for one of its own words.
    let from = std::path::absolute(path).map_err(|_| Why::Refused)?;
    let work = Work::in_folder(dir).ok_or(Why::Refused)?;
    let to = work.0.join("photo.jpg");
    let mut command = crate::os_exec::command(tool);
    command.args(["-s", "format", "jpeg"]).arg(&from).arg("--out").arg(&to).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    crate::os_process::own_group(&mut command);
    let mut child = command.spawn().map_err(|_| Why::Refused)?;
    let begun = Instant::now();
    let done = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if begun.elapsed() < within => std::thread::sleep(LOOK_EVERY),
            _ => {
                let _ = crate::os_process::kill_hard_group(child.id() as crate::os_process::Pid);
                #[cfg(windows)]
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    if !done {
        return Err(Why::Refused);
    }
    let made = read_within_the_most(&to)?;
    if kind_of(&made) == Some(Kind::Jpeg) { Ok(made) } else { Err(Why::Refused) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::RgbaImage::from_pixel(1, 1, image::Rgba([200, 30, 90, 255])).write_to(&mut Cursor::new(&mut bytes), format).unwrap();
        bytes
    }

    /// The first bytes of a JPEG, and as much of the rest as a test needs: `kind_of` reads no more than the head.
    fn jpeg_bytes() -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0];
        bytes.extend([0u8; 40]);
        bytes
    }

    fn heic_bytes() -> Vec<u8> {
        let mut bytes = b"\0\0\0\x18ftypheic\0\0\0\0mif1heic".to_vec();
        bytes.extend([0u8; 40]);
        bytes
    }

    fn scratch(name: &str) -> PathBuf {
        crate::testkit::scratch::fresh(name)
    }

    #[test]
    fn the_first_bytes_tell_the_kinds_of_a_photo_and_nothing_else() {
        let webp = {
            let mut bytes = b"RIFF\x24\0\0\0WEBPVP8 ".to_vec();
            bytes.extend([0u8; 20]);
            bytes
        };
        let table: Vec<(&str, Vec<u8>, Option<Kind>)> = vec![
            ("png", encoded(image::ImageFormat::Png), Some(Kind::Png)),
            ("jpeg", jpeg_bytes(), Some(Kind::Jpeg)),
            ("gif 89", b"GIF89a\x01\0\x01\0\0\0\0".to_vec(), Some(Kind::Gif)),
            ("gif 87", b"GIF87a\x01\0\x01\0\0\0\0".to_vec(), Some(Kind::Gif)),
            ("webp", webp, Some(Kind::Webp)),
            ("tiff, little end", encoded(image::ImageFormat::Tiff), Some(Kind::Tiff)),
            ("tiff, big end", b"MM\0*\0\0\0\x08".to_vec(), Some(Kind::Tiff)),
            ("bmp", encoded(image::ImageFormat::Bmp), Some(Kind::Bmp)),
            ("heic", heic_bytes(), Some(Kind::Heic)),
            ("nothing", Vec::new(), None),
            ("a few bytes", vec![0xFF, 0xD8], None),
            ("text", b"just some words that a person wrote down".to_vec(), None),
            ("two letters of a bmp and a text after them", b"BMW is a make of cars, and this is a text".to_vec(), None),
            ("a wave", b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec(), None),
            ("a video, whose box is a ftyp as a HEIC's is", b"\0\0\0\x18ftypmp42\0\0\0\0mp42isom".to_vec(), None),
            ("a document", b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec(), None),
        ];
        for (what, bytes, kind) in table {
            assert_eq!(kind_of(&bytes), kind, "{what}");
        }
    }

    #[test]
    fn a_file_is_told_by_its_bytes_whatever_it_is_called_and_a_file_that_cannot_be_read_says_nothing() {
        let dir = scratch("photo-sniff");
        for (name, bytes, kind) in [("shot", encoded(image::ImageFormat::Png), Some(Kind::Png)), ("notes.png", b"words".to_vec(), None), ("scan.dat", encoded(image::ImageFormat::Tiff), Some(Kind::Tiff))] {
            std::fs::write(dir.join(name), bytes).unwrap();
            assert_eq!(sniff(&dir.join(name)), kind, "{name}");
        }
        assert_eq!(sniff(&dir.join("not-there.png")), None);
        assert_eq!(sniff(&dir), None, "a folder is no file");
    }

    #[test]
    fn a_file_is_made_a_picture_unless_it_is_a_kind_that_an_agent_takes_under_its_own_name() {
        let named = |name: &str, kind: Kind| must_be_made(Path::new(name), kind);
        assert!(!named("a.png", Kind::Png) && !named("A.PNG", Kind::Png) && !named("a.jpg", Kind::Jpeg) && !named("a.JPEG", Kind::Jpeg) && !named("a.webp", Kind::Webp) && !named("a.gif", Kind::Gif));
        assert!(named("a.png", Kind::Jpeg), "a JPEG that is called a PNG would be told to the agent as one");
        assert!(named("a", Kind::Png) && named("a.dat", Kind::Gif), "no ending, or one that is none of its kind's");
        for kind in [Kind::Tiff, Kind::Bmp, Kind::Heic] {
            assert!(named(&format!("a.{}", kind.ending()), kind), "{kind:?} is a kind that no agent takes");
        }
    }

    #[test]
    fn a_tiff_and_a_bmp_are_made_a_png_that_is_kept_once_and_the_file_that_was_given_is_left_as_it_was() {
        let dir = scratch("photo-make");
        for (name, format, kind) in [("scan.tif", image::ImageFormat::Tiff, Kind::Tiff), ("picture.bmp", image::ImageFormat::Bmp, Kind::Bmp)] {
            let kept = dir.join(format!("kept-{name}"));
            let given = dir.join(name);
            let bytes = encoded(format);
            std::fs::write(&given, &bytes).unwrap();
            let made = make_with(&given, kind, &kept, None, HEIC_WITHIN).unwrap_or_else(|why| panic!("{name}: {why:?}"));
            assert!(made.extension().is_some_and(|ending| ending == "png") && made.starts_with(&kept), "{made:?}");
            assert_eq!(sniff(&made), Some(Kind::Png), "{name}");
            let now = image::load_from_memory_with_format(&std::fs::read(&made).unwrap(), image::ImageFormat::Png).unwrap().into_rgba8();
            assert_eq!((now.width(), now.height(), now.get_pixel(0, 0).0), (1, 1, [200, 30, 90, 255]), "{name}: the same point");
            assert_eq!(std::fs::read(&given).unwrap(), bytes, "{name}: the file that was given is left as it was");
            assert_eq!(make_with(&given, kind, &kept, None, HEIC_WITHIN), Ok(made), "{name}: the same photo is the one file");
            assert!(std::fs::read_dir(&kept).unwrap().all(|entry| entry.unwrap().file_name().to_string_lossy().starts_with(&name[..4])), "{name}: it is named for the file it was made of");
        }
    }

    #[test]
    fn a_kind_that_an_agent_takes_under_the_name_of_another_is_kept_under_its_own() {
        let dir = scratch("photo-rename");
        let given = dir.join("holiday.png");
        std::fs::write(&given, jpeg_bytes()).unwrap();
        let made = make_with(&given, Kind::Jpeg, &dir.join("kept"), None, HEIC_WITHIN).unwrap();
        assert!(made.extension().is_some_and(|ending| ending == "jpg"), "{made:?}");
        assert_eq!(std::fs::read(&made).unwrap(), jpeg_bytes(), "the same bytes");
        assert!(!must_be_made(&made, Kind::Jpeg), "and an agent takes it as it is");
    }

    #[test]
    fn a_file_that_says_one_kind_and_is_not_it_and_a_picture_that_claims_too_much_are_refused_and_nothing_is_kept() {
        let dir = scratch("photo-hostile");
        let kept = dir.join("kept");
        // The head of a TIFF, and nothing that follows it.
        let broken = dir.join("broken.tiff");
        std::fs::write(&broken, b"II*\0\x08\0\0\0 and no picture").unwrap();
        assert_eq!(make_with(&broken, Kind::Tiff, &kept, None, HEIC_WITHIN), Err(Why::Refused));
        // A BMP whose header says forty thousand points across and as many down, in a file of a few dozen bytes: the decoder is not asked to make room for it.
        let mut claims = b"BM".to_vec();
        claims.extend([0u8; 12]);
        claims.extend(40u32.to_le_bytes());
        claims.extend(40_000u32.to_le_bytes());
        claims.extend(40_000u32.to_le_bytes());
        claims.extend([1, 0, 24, 0, 0, 0, 0, 0]);
        claims.extend([0u8; 20]);
        assert_eq!(kind_of(&claims), Some(Kind::Bmp));
        let bomb = dir.join("bomb.bmp");
        std::fs::write(&bomb, &claims).unwrap();
        let begun = Instant::now();
        assert_eq!(make_with(&bomb, Kind::Bmp, &kept, None, HEIC_WITHIN), Err(Why::Refused));
        assert!(begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "it is told at once");
        assert!(!kept.exists() || std::fs::read_dir(&kept).unwrap().next().is_none(), "nothing was kept");
        assert_eq!(picture_png::png_of(&Picture { bytes: claims, extension: "bmp" }), Err(picture_png::Fault::TooBig));
    }

    #[test]
    fn a_file_over_the_most_that_goes_with_a_message_is_not_read_and_the_tool_is_not_run() {
        let dir = scratch("photo-large");
        let given = dir.join("big.heic");
        std::fs::File::create(&given).unwrap().set_len(chat::MOST_FILE + 1).unwrap();
        assert_eq!(read_within_the_most(&given), Err(Why::Refused));
        assert_eq!(make_with(&given, Kind::Heic, &dir.join("kept"), Some(Path::new("/does/not/run")), HEIC_WITHIN), Err(Why::Refused));
        assert_eq!(make_with(&given, Kind::Png, &dir.join("kept"), None, HEIC_WITHIN), Err(Why::Refused));
    }

    #[test]
    fn a_heic_with_no_tool_to_read_it_is_a_kind_that_the_agent_cannot_be_given() {
        let dir = scratch("photo-no-tool");
        let given = dir.join("IMG_0001.HEIC");
        std::fs::write(&given, heic_bytes()).unwrap();
        assert_eq!(make_with(&given, Kind::Heic, &dir.join("kept"), None, HEIC_WITHIN), Err(Why::NoWay));
    }

    /// A program of the system that stands in for `sips`: a script that is given the words of a conversion and does what `body` says (`$4` is the file read and `$6` the file written).
    #[cfg(unix)]
    fn stand_in(dir: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let tool = dir.join("sips-stand-in");
        std::fs::write(&tool, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        tool
    }

    /// What is left in the folder of the pictures after a conversion: none of the folders that the conversions work in.
    #[cfg(unix)]
    fn work_folders_left(kept: &Path) -> Vec<String> {
        std::fs::read_dir(kept).map(|entries| entries.filter_map(|entry| entry.ok()).map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with(".photo-")).collect()).unwrap_or_default()
    }

    #[cfg(unix)]
    #[test]
    fn a_heic_is_made_a_jpeg_by_the_tool_given_the_words_it_takes_and_its_folder_is_gone_after() {
        let dir = scratch("photo-heic");
        let (kept, given) = (dir.join("kept"), dir.join("IMG_0042.HEIC"));
        std::fs::write(&given, heic_bytes()).unwrap();
        std::fs::write(dir.join("a.jpg"), jpeg_bytes()).unwrap();
        // The words are the ones of `sips -s format jpeg FILE --out FILE`, and the file that is read is the one that was given.
        let words = dir.join("words");
        let tool = stand_in(&dir, &format!("echo \"$1 $2 $3 $5\" > {words:?}\ntest \"$4\" = {given:?} || exit 3\ncp {:?} \"$6\"", dir.join("a.jpg")));
        let made = make_with(&given, Kind::Heic, &kept, Some(&tool), HEIC_WITHIN).unwrap();
        assert!(made.extension().is_some_and(|ending| ending == "jpg") && made.starts_with(&kept), "{made:?}");
        assert_eq!(sniff(&made), Some(Kind::Jpeg));
        assert_eq!(std::fs::read_to_string(&words).unwrap().trim(), "-s format jpeg --out");
        assert!(work_folders_left(&kept).is_empty(), "the folder that the tool worked in is gone: {:?}", work_folders_left(&kept));
        assert_eq!(std::fs::read(&given).unwrap(), heic_bytes(), "the file that was given is left as it was");
    }

    #[cfg(unix)]
    #[test]
    fn a_tool_that_is_too_slow_is_ended_and_one_that_fails_or_makes_no_jpeg_is_refused_and_nothing_stays() {
        let dir = scratch("photo-tool-faults");
        let (kept, given) = (dir.join("kept"), dir.join("slow.heic"));
        std::fs::write(&given, heic_bytes()).unwrap();
        let ways = [
            ("never ends", "sleep 60", Duration::from_millis(300)),
            ("fails", "exit 1", HEIC_WITHIN),
            ("makes no file", "exit 0", HEIC_WITHIN),
            ("makes a text", "echo not a picture > \"$6\"", HEIC_WITHIN),
            ("makes a picture of another kind", "printf 'GIF89a' > \"$6\"", HEIC_WITHIN),
        ];
        for (what, body, within) in ways {
            let tool = stand_in(&dir, body);
            let begun = Instant::now();
            assert_eq!(make_with(&given, Kind::Heic, &kept, Some(&tool), within), Err(Why::Refused), "{what}");
            assert!(begun.elapsed() < crate::testkit::slack_below(Duration::from_secs(20), Duration::from_secs(60)), "{what}: it is over in the time it was given, and not in the time that the tool wanted");
            assert!(work_folders_left(&kept).is_empty(), "{what}: nothing is left of the conversion");
        }
        assert!(!kept.exists() || std::fs::read_dir(&kept).unwrap().filter_map(|entry| entry.ok()).all(|entry| entry.file_name().to_string_lossy().starts_with('.')), "no picture was kept");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_systems_own_tool_makes_a_jpeg_of_a_heic_where_it_can_make_one_for_the_test() {
        let Some(tool) = heic_tool() else { return };
        let dir = scratch("photo-sips");
        std::fs::write(dir.join("one.png"), encoded(image::ImageFormat::Png)).unwrap();
        let made = std::process::Command::new(&tool).args(["-s", "format", "heic"]).arg(dir.join("one.png")).arg("--out").arg(dir.join("one.heic")).output();
        // A system that cannot write a HEIC has no fixture to read: the conversion is then owed to a run where it can.
        if !made.is_ok_and(|done| done.status.success()) || sniff(&dir.join("one.heic")) != Some(Kind::Heic) {
            return;
        }
        let kept = dir.join("kept");
        let jpeg = make(&dir.join("one.heic"), Kind::Heic, &kept).unwrap_or_else(|why| panic!("{why:?}"));
        assert_eq!(sniff(&jpeg), Some(Kind::Jpeg));
        assert!(jpeg.extension().is_some_and(|ending| ending == "jpg"));
    }

    #[test]
    fn a_name_for_the_made_file_is_the_files_own_in_plain_letters_and_a_photo_where_it_has_none() {
        assert_eq!(stem_of(Path::new("/x/IMG_0042.HEIC")), "IMG_0042");
        assert_eq!(stem_of(Path::new("/x/my photo (1).tif")), "my_photo__1");
        assert_eq!(stem_of(Path::new("/x/снимок.bmp")), "снимок");
        assert_eq!(stem_of(Path::new("/x/.heic")), "heic");
        assert_eq!(stem_of(Path::new("/x/...bmp")), "photo");
        assert_eq!(stem_of(Path::new("/x/../etc/passwd")), "passwd");
        assert!(stem_of(Path::new(&format!("/x/{}.png", "a".repeat(300)))).chars().count() <= 40);
    }
}

// What the first bytes of a file say against its name (any case, no ending, the ending of another kind, letters of any script, a file that is empty or cut short, one that changed after it was told of), and a TIFF of several pictures.
#[cfg(test)]
mod signs_and_names_tests;

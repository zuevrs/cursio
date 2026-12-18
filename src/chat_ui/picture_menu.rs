//! The menu of a picture in a Thread (`chat-picture-menu`): `Copy image`, `Save image as…` and, where the picture is a file of this
//! computer, `Open in default app`. It opens where the right button is let go on a picture that was drawn: one in an answer or a
//! thought, in the card of a tool's row, in what the person sent, or in a question that comes with pictures. A picture that could not
//! be drawn (the words `Picture unavailable` stand in its place) has no menu, since there is nothing to copy or keep.
//!
//! What is copied and kept is the picture as it came, in its own kind (`Image` with the bytes of the file, or of the `data:` address):
//! nothing is decoded and drawn again, so a JPEG stays a JPEG and a GIF keeps its frames. The bytes of a file are read off the thread
//! that draws, and a file that is over `MOST_BYTES` is not copied. Where it is kept is asked by the one door of the Thread for it
//! (`ChatView::save_visual`: the system's own dialog, and a note in the Thread that says where it went or why not).

use super::small_menu::Line;
use super::*;
use gpui_kit::{Image, ImageFormat};
use std::cell::Cell;
use std::rc::Rc;

/// The most that is read of a file to put it on the clipboard or in another file: what `pictures` draws is at most 10 MiB, and a file
/// that a card names can be bigger. A picture of more than this is a file to open in its own program, as it is for the Files preview.
const MOST_BYTES: u64 = crate::picture_cache::MOST_FILE_BYTES;

/// A picture of the Thread, as the menu and the viewer are asked about it: where its pixels are, and the words it was given.
#[derive(Clone, Debug)]
pub struct ThreadPicture {
    pub(crate) of: Of,
    pub(crate) alt: String,
}

/// Where the pixels of a picture are.
#[derive(Clone, Debug)]
pub enum Of {
    /// A file of this computer: drawn through the bounded cache (`picture_cache`), and read when it is copied or kept.
    File(PathBuf),
    /// The bytes that came with it (a `data:` address, or a file that is on another computer).
    Bytes(Arc<Image>),
}

impl ThreadPicture {
    pub(crate) fn file(path: PathBuf, alt: &str) -> Self {
        ThreadPicture { of: Of::File(path), alt: alt.to_string() }
    }

    pub(crate) fn bytes(image: Arc<Image>, alt: &str) -> Self {
        ThreadPicture { of: Of::Bytes(image), alt: alt.to_string() }
    }

    /// What the dialog of `Save image as…` first calls the file: the name of its own file, or its words (cut whole, and with no slash,
    /// colon or other mark that a name cannot hold) and the ending of its kind.
    pub(crate) fn file_name(&self) -> String {
        match &self.of {
            Of::File(path) => path.file_name().map(|name| name.to_string_lossy().into_owned()).filter(|name| !name.is_empty()).unwrap_or_else(|| "image".to_string()),
            Of::Bytes(image) => format!("{}.{}", stem_of(&self.alt), kind_of(&image.bytes).unwrap_or(image.format).extension()),
        }
    }

    /// The picture as bytes of its own kind, read where it is: off the thread that draws, for a file. A file that is gone, is no regular
    /// file or is over `MOST_BYTES` is an error that says so.
    pub(crate) fn read(&self) -> std::io::Result<Image> {
        match &self.of {
            Of::Bytes(image) => Ok((**image).clone()),
            Of::File(path) => {
                use std::io::Read as _;
                let meta = std::fs::metadata(path)?;
                if !meta.is_file() {
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, tr!("it is not a file")));
                }
                if meta.len() > MOST_BYTES {
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, tr!("it is too big")));
                }
                let mut bytes = Vec::with_capacity(meta.len() as usize);
                std::fs::File::open(path)?.take(MOST_BYTES).read_to_end(&mut bytes)?;
                let format = kind_of(&bytes).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, tr!("it is no picture that can be kept")))?;
                Ok(Image::from_bytes(format, bytes))
            }
        }
    }
}

/// The words of a picture as the start of a file's name: no slash, colon or other mark that a name cannot hold, one space between
/// words, cut whole at 48 letters (`graphemes::head`), and `image` where nothing is left.
fn stem_of(alt: &str) -> String {
    let marks = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    let plain: String = alt.chars().map(|ch| if ch.is_control() || marks.contains(&ch) { ' ' } else { ch }).collect();
    let words = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let stem = crate::graphemes::head(&words, 48).trim().trim_matches('.').trim();
    if stem.is_empty() { "image".to_string() } else { stem.to_string() }
}

/// The kind of picture that these bytes begin as, by their own first bytes: the ending of a file's name says what it was called, not what
/// it is, so a file is kept as a picture only when its bytes say so.
fn kind_of(bytes: &[u8]) -> Option<ImageFormat> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some(ImageFormat::Png),
        [0xFF, 0xD8, 0xFF, ..] => Some(ImageFormat::Jpeg),
        [b'G', b'I', b'F', b'8', ..] => Some(ImageFormat::Gif),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(ImageFormat::Webp),
        [b'B', b'M', ..] => Some(ImageFormat::Bmp),
        _ => None,
    }
}

/// The lines of the menu of a picture, which the window `door` is asked for what needs the window. `can_comment` is whether this Thread can take a part of the picture along with what is written
/// (`ChatView::can_comment_on_a_picture`): where it can, the menu has `Comment on a part…`.
fn lines_of(picture: &ThreadPicture, door: &WeakEntity<ChatView>, can_comment: bool) -> Vec<Line> {
    let mut lines = Vec::new();
    let (copied, on) = (picture.clone(), door.clone());
    lines.push(Line::new(tr!("Copy image"), "copy", move |_, cx| copy_image(copied.clone(), on.clone(), cx)));
    let (kept, on) = (picture.clone(), door.clone());
    lines.push(Line::new(tr!("Save image as\u{2026}"), "save", move |_, cx| {
        on.update(cx, |this, cx| this.save_picture(kept.clone(), cx)).ok();
    }));
    if can_comment {
        let (picture, on) = (picture.clone(), door.clone());
        lines.push(Line::new(tr!("Comment on a part\u{2026}"), "comment", move |_, cx| {
            on.update(cx, |this, cx| this.comment_on_picture(picture.clone(), cx)).ok();
        }));
    }
    if let Of::File(path) = &picture.of
        && crate::links::is_picture_file(path)
    {
        let path = path.clone();
        lines.push(Line::new(tr!("Open in default app"), "open", move |_, _| crate::links::open_picture(&path)));
    }
    lines
}

/// Puts the picture on the clipboard as a picture: read off the window's thread, and a note in the Thread where that cannot be done.
fn copy_image(picture: ThreadPicture, door: WeakEntity<ChatView>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let read = cx.background_executor().spawn(async move { picture.read() }).await;
        match read {
            Ok(image) => {
                cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_image(&image)));
            }
            Err(error) => {
                door.update(cx, |this, cx| this.picture_note(tr_f!("The picture was not copied: {}", crate::io_words::why(&error)), cx)).ok();
            }
        }
    })
    .detach();
}

impl ChatView {
    /// Opens the menu of a picture at `at`.
    pub(super) fn open_picture_menu(&mut self, picture: ThreadPicture, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let lines = lines_of(&picture, &cx.entity().downgrade(), self.can_comment_on_a_picture(cx));
        self.open_small_menu("chat-picture-menu", at, lines, window, cx);
    }

    /// Keeps the picture in a file that the person chooses: the bytes are read off the thread that draws, and the dialog is the Thread's one
    /// (`save_visual`).
    pub(super) fn save_picture(&mut self, picture: ThreadPicture, cx: &mut Context<Self>) {
        let name = picture.file_name();
        cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { picture.read() }).await;
            this.update(cx, |this, cx| match read {
                Ok(image) => this.save_visual(name, image.bytes, cx),
                Err(error) => this.picture_note(tr_f!("The picture was not saved: {}", crate::io_words::why(&error)), cx),
            })
            .ok();
        })
        .detach();
    }

    /// Says in the Thread why a picture was not copied or kept.
    pub(super) fn picture_note(&mut self, words: String, cx: &mut Context<Self>) {
        self.terminal.update(cx, |terminal, cx| terminal.chat_put(Item::Note { text: words, bad: true }, cx));
    }
}

/// What a thing that draws a picture of the Thread does with the right button: it opens the menu of the picture where the button is let
/// go (as an answer's own menu does, `said_row`, and a press is only the start of it), and the answer's menu does not open over it. A
/// picture that turned out not to be one (`failed`, set by the words that stand in its place) is left to the answer's own menu.
pub(super) fn handed<E: InteractiveElement>(element: E, picture: ThreadPicture, door: &WeakEntity<ChatView>, failed: &Rc<Cell<bool>>) -> E {
    let (on, failed_down, failed_up) = (door.clone(), failed.clone(), failed.clone());
    element
        .on_mouse_down(gpui_kit::MouseButton::Right, move |_, _, cx| {
            if !failed_down.get() {
                cx.stop_propagation();
            }
        })
        .on_mouse_up(gpui_kit::MouseButton::Right, move |event: &gpui_kit::MouseUpEvent, window, cx| {
            if failed_up.get() {
                return;
            }
            cx.stop_propagation();
            let (picture, at) = (picture.clone(), event.position);
            on.update(cx, |this, cx| this.open_picture_menu(picture, at, window, cx)).ok();
        })
}

/// The double click that opens the viewer, for a picture that has no press of its own (one in an answer or a thought, and a thumbnail of
/// what the person sent): the second press of the pair is taken, so that the text round it does not select a word on it.
pub(super) fn looked_at<E: InteractiveElement>(element: E, picture: ThreadPicture, door: &WeakEntity<ChatView>, failed: &Rc<Cell<bool>>) -> E {
    let (on, failed) = (door.clone(), failed.clone());
    element.on_mouse_down(gpui_kit::MouseButton::Left, move |event: &gpui_kit::MouseDownEvent, _, cx| {
        if event.click_count == 2 && !failed.get() {
            cx.stop_propagation();
            on.update(cx, |this, cx| this.view_picture(picture.clone(), cx)).ok();
        }
    })
}

impl ChatView {
    /// Asks the window to show this picture as large as it goes (`picture_viewer`).
    pub(super) fn view_picture(&mut self, picture: ThreadPicture, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::ViewPicture(picture));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png() -> Vec<u8> {
        crate::region::placeholder()
    }

    #[test]
    fn a_file_that_is_named_as_a_picture_has_the_line_that_opens_it_and_bytes_have_only_copy_and_save() {
        let door = WeakEntity::<ChatView>::new_invalid();
        // A Thread that cannot take a part of a picture along (another computer, an agent that takes no pictures) has no line that comments on one.
        let names = |picture: &ThreadPicture| lines_of(picture, &door, false).iter().map(|line| line.name.to_string()).collect::<Vec<_>>();
        assert_eq!(names(&ThreadPicture::file(PathBuf::from("/tmp/shot.PNG"), "")), ["copy", "save", "open"]);
        assert_eq!(names(&ThreadPicture::file(PathBuf::from("/tmp/run.command"), "")), ["copy", "save"], "a file that runs is never handed to the system");
        assert_eq!(names(&ThreadPicture::bytes(Arc::new(Image::from_bytes(ImageFormat::Png, png())), "inline")), ["copy", "save"]);
        let labels = lines_of(&ThreadPicture::file(PathBuf::from("/tmp/a.png"), ""), &door, false).iter().map(|line| line.label.to_string()).collect::<Vec<_>>();
        assert_eq!(labels, ["Copy image", "Save image as\u{2026}", "Open in default app"]);
        // Where a part can be taken along, its line comes after the two that keep the picture and before the one that hands it to another program, for a picture of bytes as for a file.
        let with = |picture: &ThreadPicture| lines_of(picture, &door, true).into_iter().map(|line| line.name.to_string()).collect::<Vec<_>>();
        assert_eq!(with(&ThreadPicture::file(PathBuf::from("/tmp/shot.PNG"), "")), ["copy", "save", "comment", "open"]);
        assert_eq!(with(&ThreadPicture::bytes(Arc::new(Image::from_bytes(ImageFormat::Png, png())), "inline")), ["copy", "save", "comment"]);
    }

    #[test]
    fn a_kind_is_read_from_the_first_bytes_and_from_nothing_else() {
        assert_eq!(kind_of(&png()), Some(ImageFormat::Png));
        assert_eq!(kind_of(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10]), Some(ImageFormat::Jpeg));
        assert_eq!(kind_of(b"GIF89a\x01\0\x01\0"), Some(ImageFormat::Gif));
        assert_eq!(kind_of(b"RIFF\0\0\0\0WEBPVP8 "), Some(ImageFormat::Webp));
        assert_eq!(kind_of(b"BM\0\0"), Some(ImageFormat::Bmp));
        assert_eq!(kind_of(b"these words are no picture"), None);
        assert_eq!(kind_of(b""), None);
        assert_eq!(kind_of(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"), None, "a drawing can name files of its own: it is never kept as a picture");
    }

    #[test]
    fn the_words_of_a_picture_make_a_name_that_a_file_can_have() {
        assert_eq!(stem_of("The login page"), "The login page");
        assert_eq!(stem_of("a/b\\c:d*e?f\"g<h>i|j"), "a b c d e f g h i j");
        assert_eq!(stem_of("  \n\t "), "image");
        assert_eq!(stem_of(""), "image");
        assert_eq!(stem_of("..."), "image", "dots alone are no name");
        assert_eq!(stem_of("line one\nline two"), "line one line two");
        let long = "x".repeat(200);
        assert_eq!(stem_of(&long).chars().count(), 48);
        // Cut between whole clusters: a family of emoji, a flag and a letter with its accents are never torn.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let words = format!("{}{family}", "a".repeat(46));
        let cut = stem_of(&words);
        assert!(cut == "a".repeat(46) || cut.ends_with(family), "no half of a family: {cut:?}");
        let flags = "\u{1F1F7}\u{1F1FA}".repeat(40);
        assert!(stem_of(&flags).chars().count().is_multiple_of(2), "a flag is two letters, and half of one is no flag");
        assert_eq!(stem_of("\u{5E9}\u{5DC}\u{5D5}\u{5DD} image"), "\u{5E9}\u{5DC}\u{5D5}\u{5DD} image", "right to left words are kept as they are");
        assert_eq!(stem_of("cafe\u{301}"), "cafe\u{301}", "a letter keeps its accent");
    }

    #[test]
    fn the_file_a_dialog_suggests_is_the_files_own_name_or_the_words_with_the_ending_of_the_kind() {
        let file = ThreadPicture::file(PathBuf::from("/tmp/some place/shot one.png"), "ignored");
        assert_eq!(file.file_name(), "shot one.png");
        let bytes = ThreadPicture::bytes(Arc::new(Image::from_bytes(ImageFormat::Png, png())), "The login page / v2");
        assert_eq!(bytes.file_name(), "The login page v2.png");
        let jpeg = ThreadPicture::bytes(Arc::new(Image::from_bytes(ImageFormat::Png, vec![0xFF, 0xD8, 0xFF, 0xE0])), "photo");
        assert_eq!(jpeg.file_name(), "photo.jpg", "the bytes say what it is, whatever the address said");
        let nameless = ThreadPicture::bytes(Arc::new(Image::from_bytes(ImageFormat::Gif, b"GIF89a".to_vec())), "");
        assert_eq!(nameless.file_name(), "image.gif");
    }

    #[test]
    fn a_picture_is_read_as_it_is_and_what_is_no_picture_or_too_big_or_gone_is_an_error_that_says_so() {
        let dir = crate::testkit::scratch::fresh("picture-menu-read");
        let path = dir.join("shot.png");
        std::fs::write(&path, png()).unwrap();
        let image = ThreadPicture::file(path.clone(), "shot").read().unwrap();
        assert_eq!((image.format, image.bytes), (ImageFormat::Png, png()), "the bytes of the file, in the kind they are");
        // The name is a guess that the bytes overrule.
        let jpeg = dir.join("really.png");
        std::fs::write(&jpeg, [0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10]).unwrap();
        assert_eq!(ThreadPicture::file(jpeg, "").read().unwrap().format, ImageFormat::Jpeg);
        // What is no picture by its bytes is none, whatever its name says.
        let words = dir.join("words.png");
        std::fs::write(&words, "some words that are no picture").unwrap();
        assert_eq!(ThreadPicture::file(words, "").read().unwrap_err().kind(), std::io::ErrorKind::InvalidData);
        // A folder, a file that is gone, and one that is too big.
        assert!(ThreadPicture::file(dir.clone(), "").read().is_err());
        assert!(ThreadPicture::file(dir.join("gone.png"), "").read().is_err());
        let big = dir.join("big.png");
        std::fs::File::create(&big).unwrap().set_len(MOST_BYTES + 1).unwrap();
        let error = ThreadPicture::file(big, "").read().unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    }
}

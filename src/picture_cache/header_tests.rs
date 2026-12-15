//! The header of a picture is read before GPUI is given the picture (`bytes_are_too_big`, `file_is_too_big`), so that a picture that says it is bigger than any screen is never decoded: the decoder makes room for what the header says before it reads
//! one pixel, and room for a billion rows is an allocation that ends the whole program. The headers here are the few dozen bytes that a file or an agent's answer can hand over.

use super::*;
use crate::testkit::picture_heads as heads;
use gpui_kit::TestAppContext;

/// The longest side as the kinds of header that hold a side in sixteen bits say it.
const LONGEST: u16 = MOST_HEADER_SIDE as u16;

/// A picture of every kind that has a reader of its header here, and the sizes that count: a side of a billion, both sides at the most that the kind holds, and the first size over the longest side.
fn too_big() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("a PNG of a billion rows", heads::png(32_864, 1_073_768_488)),
        ("a PNG of 65,535 by 65,535", heads::png(65_535, 65_535)),
        ("a PNG one too wide", heads::png(MOST_HEADER_SIDE + 1, 1)),
        ("a PNG one too high", heads::png(1, MOST_HEADER_SIDE + 1)),
        ("a JPEG of 65,535 by 65,535", heads::jpeg(65_535, 65_535, false)),
        ("a progressive JPEG one too wide", heads::jpeg(LONGEST + 1, 1, true)),
        ("a GIF of 65,535 by 65,535", heads::gif(65_535, 65_535)),
        ("a GIF one too high", heads::gif(1, LONGEST + 1)),
        ("a BMP of 65,535 by 65,535", heads::bmp(65_535, 65_535)),
        ("a BMP one too wide", heads::bmp(MOST_HEADER_SIDE as i32 + 1, 1)),
    ]
}

#[test]
fn a_picture_whose_header_says_more_than_the_longest_side_is_refused_of_every_kind() {
    for (what, bytes) in too_big() {
        assert!(bytes_are_too_big(&bytes), "{what}");
    }
}

#[test]
fn a_picture_whose_header_says_the_longest_side_or_less_is_not_refused() {
    let mut real = Vec::new();
    RgbaImage::from_pixel(40, 30, image::Rgba([9, 8, 7, 255])).write_to(&mut std::io::Cursor::new(&mut real), image::ImageFormat::Png).unwrap();
    for (what, bytes) in [
        ("a picture that an encoder made", real),
        ("a PNG of one pixel", heads::png(1, 1)),
        ("a PNG of the longest side both ways", heads::png(MOST_HEADER_SIDE, MOST_HEADER_SIDE)),
        ("a JPEG of the longest side both ways", heads::jpeg(LONGEST, LONGEST, false)),
        ("a GIF of the longest side", heads::gif(LONGEST, 1)),
        ("a BMP of the longest side", heads::bmp(MOST_HEADER_SIDE as i32, 1)),
    ] {
        assert!(!bytes_are_too_big(&bytes), "{what}");
    }
}

#[test]
fn what_is_no_picture_or_is_cut_short_is_left_for_the_decoder_to_say_so() {
    let png = heads::png(1, 1);
    for (what, bytes) in [
        ("nothing", &b""[..]),
        ("words", &b"this is no picture at all"[..]),
        ("a drawing", &b"<svg xmlns='http://www.w3.org/2000/svg' width='999999' height='999999'/>"[..]),
        ("a PNG that stops before its size", &png[..20]),
        ("a PNG that stops after its signature", &png[..8]),
    ] {
        assert!(!bytes_are_too_big(bytes), "{what}");
    }
}

#[test]
fn a_reader_that_panics_on_a_header_makes_the_picture_a_refused_one() {
    assert!(says_too_big(|| panic!("a header that the reader cannot take")));
    assert!(!says_too_big(|| None), "a header that cannot be read is the decoder's to say");
}

#[test]
fn a_file_is_refused_by_its_header_not_by_its_name_and_what_is_no_plain_picture_file_is_not() {
    let dir = crate::testkit::scratch::fresh("picture-header-file");
    std::fs::write(dir.join("huge.png"), heads::png(65_535, 65_535)).unwrap();
    std::fs::write(dir.join("disguised.jpg"), heads::png(32_864, 1_073_768_488)).unwrap();
    std::fs::write(dir.join("small.png"), heads::png(8, 8)).unwrap();
    std::fs::write(dir.join("words.png"), "this is no picture").unwrap();
    std::fs::write(dir.join("empty.png"), "").unwrap();
    std::fs::create_dir(dir.join("folder.png")).unwrap();
    for name in ["huge.png", "disguised.jpg"] {
        assert!(file_is_too_big(&dir.join(name)), "{name}");
        assert!(is_refused(&dir.join(name)), "{name}: as the window asks it");
    }
    for name in ["small.png", "words.png", "empty.png", "folder.png", "no such file.png"] {
        assert!(!file_is_too_big(&dir.join(name)), "{name}");
        assert!(!is_refused(&dir.join(name)), "{name}: as the window asks it");
    }
}

#[cfg(unix)]
#[test]
fn a_pipe_is_not_opened_to_read_its_header() {
    let dir = crate::testkit::scratch::fresh("picture-header-pipe");
    let at = std::ffi::CString::new(dir.join("pipe.png").to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0);
    let (tell, told) = std::sync::mpsc::channel();
    let look = dir.join("pipe.png");
    std::thread::spawn(move || {
        let _ = tell.send(file_is_too_big(&look));
    });
    let refused = told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).expect("a pipe is not opened: its open waits for a writer that may never come");
    assert!(!refused);
}

#[gpui_kit::test]
fn a_file_whose_header_says_too_much_is_never_given_to_the_decoder_and_a_file_beside_it_is_drawn(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let dir = crate::testkit::scratch::fresh("picture-cache-header");
    let (huge, fine) = (dir.join("huge.png"), dir.join("fine.png"));
    std::fs::write(&huge, heads::png(32_864, 1_073_768_488)).unwrap();
    RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255])).save(&fine).unwrap();
    super::fit_window_tests::draw(cx, vec![huge.clone(), fine.clone()], false);
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let held_of = |path: &Path| pictures.held.iter().find(|held| held.path == path).expect("the file was asked for");
        let huge = held_of(&huge);
        assert!(huge.item.is_none() && matches!(huge.fitting, Fitting::Refused), "GPUI was never given the file");
        assert_eq!(huge.weight(), 0, "and nothing is held for it");
        let fine = held_of(&fine);
        assert!(fine.item.is_some() && matches!(fine.decoded(), Some(Ok(_))), "the picture beside it is drawn as it was");
    });
}

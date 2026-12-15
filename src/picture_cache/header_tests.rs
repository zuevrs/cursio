//! The header of a picture is read before GPUI is given the picture (`bytes_are_too_big`, `file_is_too_big`), so that a picture that says it is bigger than any screen is never decoded: the decoder makes room for what the header says before it reads
//! one pixel, and room for a billion rows is an allocation that ends the whole program. The headers here are the few dozen bytes that a file or an agent's answer can hand over.
//! A picture that moves is asked more: GPUI holds a picture of the whole screen for every frame, so its frames are counted from the blocks of the file (`frames`) with not one pixel decoded.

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
    let (huge, bomb, fine) = (dir.join("huge.png"), dir.join("bomb.gif"), dir.join("fine.png"));
    std::fs::write(&huge, heads::png(32_864, 1_073_768_488)).unwrap();
    std::fs::write(&bomb, heads::gif_of_frames(8192, 8192, 4)).unwrap();
    RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255])).save(&fine).unwrap();
    super::fit_window_tests::draw(cx, vec![huge.clone(), bomb.clone(), fine.clone()], false);
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let held_of = |path: &Path| pictures.held.iter().find(|held| held.path == path).expect("the file was asked for");
        for refused in [held_of(&huge), held_of(&bomb)] {
            assert!(refused.item.is_none() && matches!(refused.fitting, Fitting::Refused), "GPUI was never given the file");
            assert_eq!(refused.weight(), 0, "and nothing is held for it");
        }
        let fine = held_of(&fine);
        assert!(fine.item.is_some() && matches!(fine.decoded(), Some(Ok(_))), "the picture beside it is drawn as it was");
    });
}

/// A picture that moves of the kinds that GPUI decodes a picture of the whole screen for every frame of, with frames enough that all of them together are more than is held.
fn moving_too_much() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("a GIF of four frames of 8,192 by 8,192", heads::gif_of_frames(8192, 8192, 4)),
        ("a GIF of two frames of the longest side both ways", heads::gif_of_frames(LONGEST, LONGEST, 2)),
        ("a GIF of two hundred frames of 1,000 by 1,000", heads::gif_of_frames(1000, 1000, 200)),
        ("a WebP of four frames of 8,192 by 8,192", heads::webp_of_frames(8192, 8192, 4)),
        ("a WebP of two hundred frames of 1,000 by 1,000", heads::webp_of_frames(1000, 1000, 200)),
        ("a WebP whose canvas is one too wide", heads::webp_of_frames(MOST_HEADER_SIDE + 1, 1, 1)),
    ]
}

#[test]
fn a_picture_that_moves_is_refused_when_its_frames_together_say_more_than_is_held() {
    for (what, bytes) in moving_too_much() {
        assert!(bytes_are_too_big(&bytes), "{what}");
    }
}

#[test]
fn a_picture_that_moves_within_what_is_held_is_not_refused() {
    let mut real = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut real);
        for step in 0..5_u8 {
            encoder.encode_frame(image::Frame::new(RgbaImage::from_pixel(32, 24, image::Rgba([step * 40, 20, 30, 255])))).unwrap();
        }
    }
    for (what, bytes) in [
        ("a GIF that an encoder made, of five frames", real),
        ("a GIF of two hundred frames of 480 by 270", heads::gif_of_frames(480, 270, 200)),
        ("a GIF of two frames of 8,192 by 8,192, which is just what is held", heads::gif_of_frames(8192, 8192, 2)),
        ("a GIF of one frame of the longest side both ways, which does not move", heads::gif_of_frames(LONGEST, LONGEST, 1)),
        ("a GIF of no frame at all", heads::gif_of_frames(64, 64, 0)),
        ("a WebP of two hundred frames of 480 by 270", heads::webp_of_frames(480, 270, 200)),
        ("a WebP of two frames of 8,192 by 8,192, which is just what is held", heads::webp_of_frames(8192, 8192, 2)),
    ] {
        assert!(!bytes_are_too_big(&bytes), "{what}");
    }
}

#[test]
fn the_frames_of_a_picture_that_moves_are_counted_from_its_blocks_and_stop_at_what_is_held() {
    let counted = |bytes: &[u8], screen: u64, most: u64| frames::moving_pixels(&mut std::io::Cursor::new(bytes), screen, most);
    for (what, bytes) in [("a GIF", heads::gif_of_frames(300, 200, 7)), ("a WebP", heads::webp_of_frames(300, 200, 7))] {
        assert_eq!(counted(&bytes, 60_000, u64::MAX), 7 * 60_000, "{what}: every frame");
        assert_eq!(counted(&bytes, 60_000, 100_000), 2 * 60_000, "{what}: counting stops once it is more than is held, and never short of a second frame");
        assert_eq!(counted(&bytes, 60_000, 200_000), 4 * 60_000, "{what}: and one over that");
    }
    for (what, bytes) in [("a PNG", heads::png(300, 200)), ("a JPEG", heads::jpeg(300, 200, false)), ("a BMP", heads::bmp(300, 200)), ("nothing", Vec::new())] {
        assert_eq!(counted(&bytes, 60_000, u64::MAX), 0, "{what} does not move");
    }
    assert_eq!(counted(&heads::gif_of_frames(300, 200, 1), 60_000, u64::MAX), 0, "a GIF of one frame does not move");
}

#[test]
fn a_moving_picture_that_is_cut_short_or_broken_anywhere_is_counted_without_a_panic() {
    for file in [heads::gif_of_frames(64, 48, 3), heads::webp_of_frames(64, 48, 3)] {
        for cut in 0..=file.len() {
            let counted = frames::moving_pixels(&mut std::io::Cursor::new(&file[..cut]), 64 * 48, MOST_MOVING_PIXELS);
            assert!(counted <= 3 * 64 * 48, "a cut at {cut} counts no frame that is not there");
        }
        for at in 0..file.len() {
            for byte in [0x00, 0x2c, 0x21, 0x80, 0xff] {
                let mut broken = file.clone();
                broken[at] = byte;
                let _ = frames::moving_pixels(&mut std::io::Cursor::new(&broken), 64 * 48, MOST_MOVING_PIXELS);
            }
        }
    }
}

#[test]
fn a_moving_picture_whose_blocks_claim_more_than_the_file_has_is_counted_by_what_the_file_has() {
    // A GIF whose first block says it is longer than the file is, and a WebP whose RIFF and chunk sizes say it is four billion bytes long.
    let mut gif = heads::gif_of_frames(10, 10, 1);
    let first = gif.iter().position(|byte| *byte == 0x21).unwrap();
    gif[first + 1..first + 8].copy_from_slice(&[0xff; 7]);
    let mut webp = heads::webp_of_frames(10, 10, 2);
    webp[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    let at = webp.windows(4).position(|window| window == b"ANMF").unwrap();
    webp[at + 4..at + 8].copy_from_slice(&u32::MAX.to_le_bytes());
    for (what, bytes) in [("a GIF", gif), ("a WebP", webp)] {
        let counted = frames::moving_pixels(&mut std::io::Cursor::new(&bytes), 100, MOST_MOVING_PIXELS);
        assert!(counted <= 2 * 100, "{what}: {counted}");
    }
}

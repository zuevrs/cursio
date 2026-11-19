//! What a pane's image store charges for the pixels that a picture is drawn from (b2812), and which pictures a Kitty `f=100` takes by the name of a file.
//!
//! A picture is held three times: as it came (`bytes`), as the PNG that the window hands to its decoder (`png_bytes`) and, from its first drawing, as the pixels that the decoder made of it
//! (`StoredImage::render_image`: 4 bytes each, kept in the picture for as long as the store holds it). `MAX_BYTES` is what a pane may spend on pictures, so the charge is all three. It was the first two
//! (b2687), and a PNG that is a few kilobytes of one colour was charged a few kilobytes and then drew 32 MiB of pixels, in each of the `MAX_IMAGES` places of the store.

use super::*;
use crate::atomic_file::kit;
use crate::term_images_charge_tests::{jpeg, webp};

/// The head of a PNG that says `width` by `height` and holds one pixel: what the store reads of a PNG when it takes it, and all that it reads (it decodes nothing; the window does, when it draws).
fn png_that_says(width: u32, height: u32) -> Vec<u8> {
    let mut png = encode_uncompressed_png(1, 1, 6, &[255; 4]).expect("a png");
    png[16..20].copy_from_slice(&width.to_be_bytes());
    png[20..24].copy_from_slice(&height.to_be_bytes());
    png
}

/// What the window decodes the picture to.
fn decoded(image: &StoredImage) -> usize {
    image.width as usize * image.height as usize * 4
}

/// `header` and the base64 of `payload`, as one Kitty payload (what comes after `ESC _ G`).
fn sent(header: &str, payload: &[u8]) -> Vec<u8> {
    format!("{header};{}", crate::mcp::base64(payload)).into_bytes()
}

#[test]
fn a_png_of_a_few_bytes_that_says_a_large_size_is_charged_for_the_pixels_that_it_is_drawn_from() {
    let png = png_that_says(1600, 1000);
    let mut store = ImageStore::new();
    assert_eq!(store.insert_image(Some(1), PixelFormat::Png, 1600, 1000, png.clone()), Some(1));
    let image = store.get(1).expect("kept");
    assert_eq!(image.byte_len, 2 * png.len() + 1600 * 1000 * 4, "the bytes as they came, the PNG that is drawn from, and the 6,400,000 bytes of pixels that it is drawn as");
    assert_eq!(store.total_bytes(), image.byte_len);
    // The pixels are what `MAX_BYTES` is for: of pictures that are a hundred bytes each and 6.4 MB when drawn, the store holds as many as the bound allows, and not 32 of them (`MAX_IMAGES`).
    let mut store = ImageStore::new();
    for id in 1..=12u32 {
        assert_eq!(store.insert_image(Some(id), PixelFormat::Png, 1600, 1000, png.clone()), Some(id), "picture {id}");
        let drawn: usize = (1..=id).filter_map(|id| store.get(id)).map(decoded).sum();
        assert!(drawn <= MAX_BYTES && store.total_bytes() <= MAX_BYTES, "after {id}: {drawn} bytes of pixels, {} charged", store.total_bytes());
    }
    let kept: Vec<u32> = (1..=12).filter(|&id| store.get(id).is_some()).collect();
    assert_eq!(kept, [8, 9, 10, 11, 12], "five of 6.4 MB are 32 MB; the oldest went as each of the rest came");
}

#[test]
fn a_png_is_charged_for_the_size_that_its_head_says_and_not_for_the_one_that_the_sender_said() {
    // A transmit that says `s=1,v=1` of a PNG whose head says 2000 by 2000: the window decodes what the head says, and so that is what is charged.
    let png = png_that_says(2000, 2000);
    let mut store = ImageStore::new();
    assert_eq!(store.handle_kitty(&sent("a=t,f=100,s=1,v=1,i=1", &png), 0, 0, 0), Some(1), "{:?}", store.refusal());
    assert_eq!(store.get(1).expect("kept").byte_len, 2 * png.len() + 2000 * 2000 * 4, "16,000,000 bytes of pixels, whatever s and v said");
    // A head that says more pixels than the store could hold is refused, as one that says so itself is, and nothing that is held goes for it.
    let bomb = png_that_says(4000, 4000);
    assert_eq!(store.handle_kitty(&sent("a=t,f=100,s=1,v=1,i=2", &bomb), 0, 0, 0), None);
    assert!(store.get(2).is_none() && store.get(1).is_some(), "the picture of 64,000,000 bytes of pixels is not kept, and the one that was there is");
}

#[test]
fn a_raw_picture_is_charged_for_its_pixels_its_png_and_the_pixels_that_the_png_is_drawn_as() {
    for (format, per_pixel) in [(PixelFormat::Rgb, 3), (PixelFormat::Rgba, 4)] {
        let mut store = ImageStore::new();
        let id = store.insert_image(Some(1), format, 300, 200, vec![7; 300 * 200 * per_pixel]).expect("taken");
        let image = store.get(id).expect("kept");
        assert_eq!(image.byte_len, image.bytes.len() + image.png_bytes.len() + 300 * 200 * 4, "{format:?}");
    }
}

// WANTED (b2812): a Kitty `f=100` that names a file, or an object of shared memory, that holds a JPEG or a WebP is TAKEN, at the size that the head of the file says, as a PNG is. The protocol says a PNG for
// `f=100`, but the window draws what its decoder reads (the one that `OSC 1337` feeds with JPEG and WebP already), a program that names such a file gets its picture and not a refusal that the terminals
// that decode with a general library do not give, and what is kept is charged as a PNG is (both copies and the pixels). What is refused is what has no size that a pane takes: a head that does not read,
// a size beyond `MAX_IMAGE_DIM` (a JPEG or a WebP wider than that reads as no size, as a PNG's does), and a file that holds no picture at all.
#[test]
fn a_kitty_f100_file_that_holds_a_jpeg_or_a_webp_is_taken_at_the_size_its_head_says_and_one_that_holds_no_picture_is_refused() {
    let dir = kit::folder("kitty-jpeg-webp");
    let pictures = [
        ("jpeg", jpeg(300, 200, false)),
        ("progressive jpeg", jpeg(300, 200, true)),
        ("extended webp", webp("VP8X", 300, 200)),
        ("lossless webp", webp("VP8L", 300, 200)),
        ("lossy webp", webp("VP8 ", 300, 200)),
    ];
    for (what, file) in &pictures {
        let path = dir.join(format!("{}.bin", what.replace(' ', "-")));
        std::fs::write(&path, file).unwrap();
        let mut store = ImageStore::new();
        assert_eq!(store.handle_kitty(&sent("a=T,f=100,t=f,i=1", path.to_string_lossy().as_bytes()), 0, 0, 0), Some(1), "{what}: {:?}", store.refusal());
        let image = store.get(1).expect("kept");
        assert_eq!((image.width, image.height), (300, 200), "{what}: the size is the head's");
        assert_eq!(image.bytes, *file, "{what}: what is stored is what the file holds");
        assert_eq!(image.byte_len, 2 * file.len() + 300 * 200 * 4, "{what}: charged as a PNG is");
        assert_eq!(store.placements().len(), 1, "{what}: a=T places it");
        assert!(path.exists(), "{what}: t=f is the program's file, and stays");
    }
    // What the sender puts in the payload itself keeps the size that the head says where s and v say none.
    for (what, file) in &pictures {
        let mut store = ImageStore::new();
        assert_eq!(store.handle_kitty(&sent("a=t,f=100,i=2", file), 0, 0, 0), Some(2), "{what} in the payload: {:?}", store.refusal());
        assert_eq!(store.get(2).map(|image| (image.width, image.height)), Some((300, 200)), "{what} in the payload");
    }
    // A file that holds no picture, a head that is cut, and a head that says more than a pane takes are refused, with the reason, and nothing is stored.
    let refused = [
        ("text", b"not a picture, only words".to_vec()),
        ("a cut jpeg", jpeg(300, 200, false)[..12].to_vec()),
        ("a cut webp", webp("VP8X", 300, 200)[..20].to_vec()),
        ("a jpeg wider than a pane takes", jpeg(u16::MAX, 100, false)),
        ("a webp wider than a pane takes", webp("VP8X", 20_000, 100)),
    ];
    for (what, file) in &refused {
        let path = dir.join("refused.bin");
        std::fs::write(&path, file).unwrap();
        let mut store = ImageStore::new();
        assert_eq!(store.handle_kitty(&sent("a=T,f=100,t=f,i=3", path.to_string_lossy().as_bytes()), 0, 0, 0), None, "{what}");
        assert!(store.is_empty(), "{what}: nothing is stored");
        assert!(store.refusal().is_some_and(|why| why.contains("does not hold a picture")), "{what}: {:?}", store.refusal());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

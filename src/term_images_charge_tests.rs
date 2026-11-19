//! What a pane's image store charges for a picture, and how it reads the size of one that a program sends inline (b2687). The store keeps a picture twice, as it came (`bytes`) and as the PNG
//! that the window hands to its decoder (`png_bytes`: the very same bytes for a PNG, and a copy made of the pixels for raw RGB and RGBA), and `MAX_BYTES` is the memory that a pane may
//! spend on pictures, so the charge is both: it was the first copy alone, and a store that was full of the largest pictures held twice what it said. And the pixels that the window decodes the PNG to
//! when it paints it (4 bytes a pixel, kept in the picture's cache for as long as it is held) are a third copy, charged as well (b2812). The size of a picture that comes as a JPEG or a
//! WebP through `OSC 1337` is read from the file's own head, as a PNG's, a GIF's and a BMP's are, and not taken from the `width` and `height` that the sender says (or from 64 by 64 where it says
//! nothing): the bound on the pixels that a picture may have (`MAX_BYTES / 4`: what drawing it takes) is then held to what the file is, and a head that says a billion pixels is refused.

use crate::mcp::base64;
use crate::term_images::{ImageStore, MAX_BYTES, MAX_IMAGE_DIM, PixelFormat, encode_uncompressed_png, image_dimensions};

/// A picture of `width` by `height` as raw RGBA, all of the byte `letter`.
fn rgba(width: u32, height: u32, letter: u8) -> Vec<u8> {
    vec![letter; width as usize * height as usize * 4]
}

/// What the pictures of `store` that are there hold in memory: both copies of each, and the pixels that each is painted as (4 bytes a pixel, b2812).
fn held(store: &ImageStore, ids: &[u32]) -> usize {
    ids.iter().filter_map(|&id| store.get(id)).map(|image| image.bytes.len() + image.png_bytes.len() + image.width as usize * image.height as usize * 4).sum()
}

/// The head of a JPEG file, with a frame (`SOF0`, or `SOF2` where `progressive`) that says `width` by `height`, and a little of what follows a head.
pub(crate) fn jpeg(width: u16, height: u16, progressive: bool) -> Vec<u8> {
    let mut file = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0];
    file.extend([0xFF, if progressive { 0xC2 } else { 0xC0 }, 0x00, 0x11, 8]);
    file.extend(height.to_be_bytes());
    file.extend(width.to_be_bytes());
    file.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    file.extend([0xFF, 0xDA, 0x00, 0x0C, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);
    file.extend([0x12; 64]);
    file
}

/// The head of a WebP file of the three kinds (`VP8X`, the extended one, `VP8L`, lossless, and `VP8 `, lossy) that says `width` by `height`.
pub(crate) fn webp(kind: &str, width: u32, height: u32) -> Vec<u8> {
    let mut file = b"RIFF\x40\0\0\0WEBP".to_vec();
    match kind {
        "VP8X" => {
            file.extend(b"VP8X\x0a\0\0\0\0\0\0\0");
            file.extend(&(width - 1).to_le_bytes()[..3]);
            file.extend(&(height - 1).to_le_bytes()[..3]);
        }
        "VP8L" => {
            file.extend(b"VP8L\x40\0\0\0\x2f");
            file.extend(((width - 1) | ((height - 1) << 14)).to_le_bytes());
        }
        _ => {
            file.extend(b"VP8 \x40\0\0\0\0\0\0\x9d\x01\x2a");
            file.extend((width as u16).to_le_bytes());
            file.extend((height as u16).to_le_bytes());
        }
    }
    file.extend([0; 40]);
    file
}

/// What a program sends for a picture it names `width` and `height` for: `File=inline=1;...:` and the file in base64.
fn inline(file: &[u8], width: u32, height: u32) -> Vec<u8> {
    format!("File=inline=1;width={width}px;height={height}px:{}", base64(file)).into_bytes()
}

#[test]
fn a_picture_is_charged_for_the_bytes_it_came_in_and_the_png_that_the_window_draws_from() {
    let mut store = ImageStore::new();
    let pixels = rgba(64, 32, 7);
    let png = encode_uncompressed_png(64, 32, 6, &pixels).expect("a png");
    let kinds = [(1, PixelFormat::Png, png.clone()), (2, PixelFormat::Rgba, pixels.clone()), (3, PixelFormat::Rgb, vec![9; 64 * 32 * 3])];
    for (id, format, bytes) in kinds {
        assert_eq!(store.insert_image(Some(id), format, 64, 32, bytes), Some(id), "{format:?}");
        let image = store.get(id).expect("kept");
        assert_eq!(image.byte_len, image.bytes.len() + image.png_bytes.len() + 64 * 32 * 4, "{format:?}: charged for what it holds, and for the pixels that it is painted as");
    }
    assert_eq!(store.total_bytes(), held(&store, &[1, 2, 3]));
    // A PNG is held twice, as it came and as the one that is drawn from; a raw picture once as pixels and once as the PNG made of them. The pixels that it is painted as are a third copy of each
    // (mended to the NEW fact, b2812, when the charge was the two copies and the pixels were held beside the store's bound).
    let image = store.get(1).expect("the png");
    assert_eq!((image.bytes.len(), image.png_bytes.len(), image.byte_len), (png.len(), png.len(), 2 * png.len() + 64 * 32 * 4));
    // What is taken away is given back: the charge goes with the picture.
    let charged = store.get(2).expect("the rgba").byte_len;
    let before = store.total_bytes();
    store.insert_image(Some(2), PixelFormat::Png, 64, 32, png.clone()).expect("replaced");
    assert_eq!(store.total_bytes(), before - charged + 2 * png.len() + 64 * 32 * 4);
}

#[test]
fn a_store_filled_with_the_largest_pictures_it_takes_charges_what_they_hold_and_never_more_than_its_bound() {
    let mut store = ImageStore::new();
    // 1600 by 1600 pixels: 10,240,000 bytes of RGBA, which with the PNG that is made of them and the pixels that it is painted as is 30.7 million of the store's 33.5 million, so each picture is one
    // that a store can have beside none (mended to the NEW fact, b2812: 2048 by 2000 was that while the pixels that it is painted as were not charged).
    let (width, height) = (1600, 1600);
    let mut ids = Vec::new();
    for round in 1..=4u32 {
        let id = store.insert_image(Some(round), PixelFormat::Rgba, width, height, rgba(width, height, round as u8)).expect("a picture of this size is taken");
        ids.push(id);
        let kept: Vec<u32> = ids.iter().copied().filter(|&id| store.get(id).is_some()).collect();
        assert_eq!(kept, vec![id], "round {round}: each is taken in place of the one before, for two of them hold more than the store may");
        assert_eq!(store.total_bytes(), held(&store, &kept), "round {round}: the charge is what the store holds");
        assert!(store.total_bytes() <= MAX_BYTES, "round {round}: {} bytes", store.total_bytes());
    }
    // Smaller ones fill it as far as the charge says: pictures of 2 MiB of pixels hold 6 MiB each, so five fit and the sixth takes the first one's place (seven were sent: the last five stay).
    let mut small = ImageStore::new();
    for id in 1..=7u32 {
        small.insert_image(Some(id), PixelFormat::Rgba, 512, 1024, rgba(512, 1024, id as u8)).expect("taken");
    }
    let kept: Vec<u32> = (1..=7u32).filter(|&id| small.get(id).is_some()).collect();
    assert_eq!(kept, vec![3, 4, 5, 6, 7], "the ones that were used longest ago are the ones that go");
    assert_eq!((small.len(), small.total_bytes()), (5, held(&small, &kept)));
    assert!(small.total_bytes() > 5 * 3 * 2 * 1024 * 1024, "all three copies are charged: {}", small.total_bytes());
    // A picture whose pixels alone are the whole store is no picture that it can hold: its PNG has no room, and nothing that was there is thrown away for it.
    assert_eq!(small.insert_image(Some(9), PixelFormat::Rgba, 4096, 2048, rgba(4096, 2048, 1)), None);
    assert_eq!(small.len(), 5, "a picture that cannot fit takes nothing out");
    assert_eq!(store.insert_image(Some(9), PixelFormat::Rgba, 4096, 2048, rgba(4096, 2048, 1)), None);
    assert_eq!(store.len(), 1);
}

#[test]
fn the_size_of_a_jpeg_and_of_a_webp_is_read_from_its_own_head() {
    for (width, height) in [(1, 1), (640, 480), (3000, 2000), (16384, 16384)] {
        assert_eq!(image_dimensions(&jpeg(width as u16, height as u16, false)), Some((width, height)), "jpeg {width}x{height}");
        assert_eq!(image_dimensions(&jpeg(width as u16, height as u16, true)), Some((width, height)), "progressive jpeg {width}x{height}");
        for kind in ["VP8X", "VP8L", "VP8 "] {
            if kind == "VP8 " && width > 16383 {
                continue;
            }
            assert_eq!(image_dimensions(&webp(kind, width, height)), Some((width, height)), "webp {kind} {width}x{height}");
        }
    }
    // What is no size that the store takes is none, as for a PNG: a size beyond the bound, a head that is cut, and a file that only begins like one.
    const _: () = assert!(MAX_IMAGE_DIM < 20000);
    assert_eq!(image_dimensions(&jpeg(20000, 100, false)), None);
    assert_eq!(image_dimensions(&webp("VP8X", 20000, 100)), None);
    assert_eq!(image_dimensions(&jpeg(0, 100, false)), None);
    for cut in [0, 1, 2, 3, 10, 24, 26, 27] {
        assert_eq!(image_dimensions(&jpeg(640, 480, false)[..cut]), None, "a jpeg cut at {cut}");
    }
    for cut in [0, 4, 11, 12, 19, 25, 29] {
        assert_eq!(image_dimensions(&webp("VP8X", 640, 480)[..cut]), None, "a webp cut at {cut}");
    }
    assert_eq!(image_dimensions(b"RIFF\0\0\0\0WAVEfmt "), None, "a RIFF file that is not a picture");
    assert_eq!(image_dimensions(b"\xff\xd8\xff"), None);
    // The three that were read still are.
    let png = encode_uncompressed_png(5, 7, 6, &rgba(5, 7, 0)).expect("a png");
    assert_eq!(image_dimensions(&png), Some((5, 7)));
}

#[test]
fn a_jpeg_or_a_webp_that_a_program_sends_inline_is_stored_at_the_size_that_its_head_says() {
    // Whatever the program says its size is. A head that says 3000 by 2000 is a picture of that size (24 MB of pixels to draw), and not the 64 by 64 that is taken where the sender says nothing
    // or the 1 by 1 that it may say.
    for (what, file) in [("jpeg", jpeg(3000, 2000, false)), ("progressive jpeg", jpeg(3000, 2000, true)), ("webp", webp("VP8X", 3000, 2000)), ("lossless webp", webp("VP8L", 3000, 2000))] {
        for (said_width, said_height) in [(1, 1), (64, 64), (3000, 2000)] {
            let mut store = ImageStore::new();
            let id = store.handle_iterm2(&inline(&file, said_width, said_height), 0, 0, 0).unwrap_or_else(|| panic!("{what} said as {said_width}x{said_height} is taken"));
            let image = store.get(id).expect("kept");
            assert_eq!((image.width, image.height), (3000, 2000), "{what} said as {said_width}x{said_height}");
            assert_eq!(image.byte_len, 2 * file.len() + 3000 * 2000 * 4, "{what}: held as it came and as the one that is drawn from, and the pixels that it is painted as");
        }
    }
    // A head that says a billion pixels is refused, whatever the program says: it would be decoded at that size when it is drawn.
    for (what, file) in [("jpeg", jpeg(16000, 16000, false)), ("webp", webp("VP8X", 16000, 16000)), ("lossless webp", webp("VP8L", 16000, 16000))] {
        let mut store = ImageStore::new();
        assert_eq!(store.handle_iterm2(&inline(&file, 1, 1), 0, 0, 0), None, "{what} that says 16000x16000 and is sent as 1x1");
        assert!(store.is_empty(), "{what}: nothing was kept");
    }
    // A file whose head cannot be read keeps the size that the sender says, as it did.
    let mut store = ImageStore::new();
    let id = store.handle_iterm2(&inline(&[0xFF, 0xD8, 0xFF, 0xD9], 30, 20), 0, 0, 0).expect("taken at the size that was said");
    assert_eq!((store.get(id).expect("kept").width, store.get(id).expect("kept").height), (30, 20));
}

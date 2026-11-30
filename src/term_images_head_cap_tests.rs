//! A picture whose head says a side that no pane takes is refused, and is not kept as a sliver (b4537). `image_dimensions` holds what it reads to `MAX_IMAGE_DIM`, and a store that took its "none"
//! for "the sender did not say" kept a PNG that says 20000 by 6000 pixels as the 1 by 1 (a Kitty `f=100` that said so) or the 64 by 64 (`OSC 1337`, which says nothing) that the sender claimed,
//! charged it for that, and the window decoded it at the size it has when it drew it: 480 MB of pixels for a few bytes. A head that is READ and says more than a pane takes is refused, with the
//! reason; a head that is cut keeps the size that the sender said, as it did.

use super::*;
use crate::mcp::base64;
use crate::term_images_charge_tests::{jpeg, webp};

/// The head of a PNG that says `width` by `height`, and nothing after it: the signature, the length and the name of the header, and the two sizes (24 bytes).
fn png_head(width: u32, height: u32) -> Vec<u8> {
    let mut head = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    head.extend(width.to_be_bytes());
    head.extend(height.to_be_bytes());
    head
}

/// The head of a GIF: the signature, and the two sizes as two bytes each (little end first).
fn gif_head(width: u16, height: u16) -> Vec<u8> {
    let mut head = b"GIF89a".to_vec();
    head.extend(width.to_le_bytes());
    head.extend(height.to_le_bytes());
    head.extend([0; 3]);
    head
}

/// The head of a BMP: its two letters, 16 bytes that hold no size, and the two sizes as four bytes each (a negative height is a picture whose rows go the other way).
fn bmp_head(width: i32, height: i32) -> Vec<u8> {
    let mut head = b"BM".to_vec();
    head.extend([0; 16]);
    head.extend(width.to_le_bytes());
    head.extend(height.to_le_bytes());
    head
}

/// A Kitty transmit of a picture in the payload itself (`f=100`, the direct way), with `said` after the header: what the sender says of its size (`,s=4,v=4`), or nothing.
fn kitty(file: &[u8], said: &str) -> Vec<u8> {
    format!("a=t,f=100,i=7{said};{}", base64(file)).into_bytes()
}

/// An iTerm2 inline picture whose sender says `width` by `height` pixels for it.
fn iterm(file: &[u8], width: u32, height: u32) -> Vec<u8> {
    format!("File=inline=1;width={width}px;height={height}px:{}", base64(file)).into_bytes()
}

/// The heads that say a side over the cap, one of each kind that a head is read from.
fn too_big() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("a png of 20000 by 6000", png_head(20_000, 6_000)),
        ("a png one pixel over the cap", png_head(100, MAX_IMAGE_DIM + 1)),
        ("a gif of 20000 by 100", gif_head(20_000, 100)),
        ("a bmp of 20000 by 100", bmp_head(20_000, 100)),
        ("a bmp of 20000 by -100", bmp_head(20_000, -100)),
        ("a jpeg of 20000 by 100", jpeg(20_000, 100, false)),
        ("a webp of 20000 by 100", webp("VP8X", 20_000, 100)),
    ]
}

fn says_the_cap(store: &ImageStore, what: &str) {
    assert!(store.refusal().is_some_and(|why| why.contains(&MAX_IMAGE_DIM.to_string())), "{what}: the reason says what a pane takes: {:?}", store.refusal());
}

#[test]
fn a_head_that_says_a_side_over_the_cap_is_refused_by_the_direct_kitty_way_whatever_the_sender_says() {
    for (what, head) in too_big() {
        // The sender says nothing (the size that a sliver gets is 1 by 1), or says what a sliver is, or says a size that a pane takes.
        for said in ["", ",s=1,v=1", ",s=4,v=4"] {
            let mut store = ImageStore::new();
            assert_eq!(store.handle_kitty(&kitty(&head, said), 0, 0, 0), None, "{what}, kitty{said}");
            assert_eq!((store.len(), store.total_bytes()), (0, 0), "{what}, kitty{said}: nothing is stored");
            says_the_cap(&store, what);
        }
    }
}

#[test]
fn a_head_that_says_a_side_over_the_cap_is_refused_by_iterm2_whatever_the_sender_says() {
    for (what, head) in too_big() {
        for (width, height) in [(1, 1), (64, 64), (4, 4)] {
            let mut store = ImageStore::new();
            assert_eq!(store.handle_iterm2(&iterm(&head, width, height), 0, 0, 0), None, "{what}, iterm2 {width} by {height}");
            assert_eq!((store.len(), store.total_bytes()), (0, 0), "{what}, iterm2 {width} by {height}: nothing is stored");
            says_the_cap(&store, what);
        }
        // The size that is left out is the 64 by 64 that a program that says nothing gets.
        let mut store = ImageStore::new();
        assert_eq!(store.handle_iterm2(format!("File=inline=1:{}", base64(&head)).as_bytes(), 0, 0, 0), None, "{what}, iterm2 with no size");
        assert!(store.is_empty(), "{what}");
    }
}

#[test]
fn the_store_takes_no_png_whose_head_is_over_the_cap_whatever_size_it_is_handed() {
    let mut store = ImageStore::new();
    assert_eq!(store.insert_image(Some(1), PixelFormat::Png, 4, 4, png_head(20_000, 6_000)), None);
    assert_eq!((store.len(), store.total_bytes()), (0, 0));
    says_the_cap(&store, "a png handed in as 4 by 4");
    // A picture that is held stays when another is refused: nothing is thrown away for it.
    assert_eq!(store.insert_image(Some(2), PixelFormat::Png, 4, 4, png_head(4, 4)), Some(2));
    assert_eq!(store.insert_image(Some(3), PixelFormat::Png, 4, 4, png_head(6_000, 20_000)), None);
    assert_eq!(store.len(), 1);
    assert!(store.get(2).is_some());
}

#[test]
fn the_same_heads_with_a_size_that_a_pane_takes_are_stored_as_before() {
    let taken = [
        ("a png of 4 by 4", png_head(4, 4), (4, 4)),
        ("a png as wide as the cap", png_head(MAX_IMAGE_DIM, 1), (MAX_IMAGE_DIM, 1)),
        ("a gif of 8 by 6", gif_head(8, 6), (8, 6)),
        ("a bmp of 8 by 6", bmp_head(8, 6), (8, 6)),
        ("a jpeg of 300 by 200", jpeg(300, 200, false), (300, 200)),
        ("a webp of 300 by 200", webp("VP8X", 300, 200), (300, 200)),
    ];
    for (what, head, (width, height)) in taken {
        let mut store = ImageStore::new();
        let id = store.handle_kitty(&kitty(&head, ",s=1,v=1"), 0, 0, 0).unwrap_or_else(|| panic!("{what} is taken by the direct kitty way: {:?}", store.refusal()));
        // The sender's own size is the one that is kept, as it was; what is charged is what the head says.
        assert_eq!((store.get(id).expect("kept").width, store.get(id).expect("kept").height), (1, 1), "{what}: the sender's size is kept");
        assert_eq!(store.total_bytes(), 2 * head.len() + (width * height * 4) as usize, "{what}: charged for the pixels that the head says");
        let mut store = ImageStore::new();
        let id = store.handle_iterm2(&iterm(&head, 1, 1), 0, 0, 0).unwrap_or_else(|| panic!("{what} is taken by iterm2: {:?}", store.refusal()));
        assert_eq!((store.get(id).expect("kept").width, store.get(id).expect("kept").height), (width, height), "{what}: iterm2 holds a picture to its head's size");
        assert_eq!(store.refusal(), None, "{what}");
    }
}

#[test]
fn a_head_that_is_cut_is_stored_at_the_size_the_sender_said_as_it_was() {
    // The signature, the header's name and the width are there, and the height is not: the head says no size, and the sender's is what there is.
    let cut = png_head(20_000, 6_000)[..20].to_vec();
    let mut store = ImageStore::new();
    let id = store.handle_kitty(&kitty(&cut, ",s=4,v=4"), 0, 0, 0).expect("taken at the size that was said");
    assert_eq!((store.get(id).expect("kept").width, store.get(id).expect("kept").height), (4, 4));
    let mut store = ImageStore::new();
    let id = store.handle_kitty(&kitty(&cut, ""), 0, 0, 0).expect("taken as the sliver that it always was");
    assert_eq!((store.get(id).expect("kept").width, store.get(id).expect("kept").height), (1, 1));
    let mut store = ImageStore::new();
    let id = store.handle_iterm2(&iterm(&cut, 30, 20), 0, 0, 0).expect("taken at the size that was said");
    assert_eq!((store.get(id).expect("kept").width, store.get(id).expect("kept").height), (30, 20));
    assert_eq!(store.refusal(), None);
}

#[test]
fn the_size_of_a_head_is_read_without_the_cap_and_a_size_that_a_pane_takes_is_that_size_held_to_it() {
    for (what, head) in too_big() {
        assert!(size_in_head(&head).is_some_and(|(width, height)| width > MAX_IMAGE_DIM || height > MAX_IMAGE_DIM), "{what}: the head is read");
        assert_eq!(image_dimensions(&head), None, "{what}: and no pane takes it");
    }
    assert_eq!(size_in_head(&png_head(20_000, 6_000)), Some((20_000, 6_000)));
    assert_eq!(size_in_head(&jpeg(u16::MAX, 100, false)), Some((u32::from(u16::MAX), 100)));
    assert_eq!(size_in_head(&webp("VP8X", 20_000, 100)), Some((20_000, 100)));
    assert_eq!(size_in_head(&bmp_head(20_000, -100)), Some((20_000, 100)), "a negative height is the size of the picture the other way up");
    // What is no size at all is none, as it was: a head that is cut, a side of nothing, and bytes that are no picture's.
    assert_eq!(size_in_head(&png_head(20_000, 6_000)[..20]), None);
    assert_eq!(size_in_head(&png_head(0, 6_000)), None);
    assert_eq!(size_in_head(&gif_head(0, 100)), None);
    assert_eq!(size_in_head(b"a head that is no picture's, with words in it"), None);
    // `image_dimensions` is that, held to what a pane takes: the sizes that it gave are the ones that it gives.
    assert_eq!(image_dimensions(&png_head(300, 200)), Some((300, 200)));
    assert_eq!(image_dimensions(&png_head(MAX_IMAGE_DIM, MAX_IMAGE_DIM)), Some((MAX_IMAGE_DIM, MAX_IMAGE_DIM)));
    assert_eq!(image_dimensions(&png_head(MAX_IMAGE_DIM + 1, 1)), None);
}

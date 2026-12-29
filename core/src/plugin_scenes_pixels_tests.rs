//! A layer is held to the pixels that its picture says it has (b2966): the BYTES of a layer are bounded (`MAX_PICTURE_BYTES`), but a file of a few dozen bytes can say that it is a bitmap of a hundred
//! thousand by a hundred thousand pixels, and the window decodes what a file says: four bytes for each pixel, in memory, on the thread that draws. The size is read from the head of the file
//! (`term_images::image_dimensions`, as a picture that a plugin PROCESS sends is: `plugin_proto::picture`) and a layer with more pixels than such a picture may have (`MOST_PIXELS`) is refused with its
//! reason, and the scene with it, as any layer that cannot be read is. No program runs.

use super::*;
use crate::testkit::scratch::Scratch;
use std::fs;

/// The start of a PNG whose header says `width` by `height`, and nothing else after it.
fn png_saying(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes
}

/// The start of a JPEG whose frame header says `width` by `height`.
fn jpeg_saying(width: u16, height: u16) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xC0, 0, 0x0B, 8];
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&[1, 1, 0x11, 0]);
    bytes
}

/// The start of a WebP (the extended kind) whose header says `width` by `height`.
fn webp_saying(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&[22, 0, 0, 0]);
    bytes.extend_from_slice(b"WEBPVP8X");
    bytes.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 0]);
    bytes.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
    bytes.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
    bytes
}

/// What the reader makes of a layer whose file holds `bytes` under the name `name`.
fn read(name: &str, bytes: &[u8]) -> Result<SceneLayer, String> {
    let root = Scratch::new("scene-pixels");
    root.create();
    let dir = root.join("forest");
    fs::create_dir_all(&dir).expect("the plugin's folder");
    fs::write(dir.join(name), bytes).expect("the picture");
    let inside = fs::canonicalize(&dir).expect("the folder");
    read_layer(&inside, &PluginBackgroundLayer { picture: name.to_string(), depth: 0.0, ..PluginBackgroundLayer::default() })
}

#[test]
fn a_small_file_that_says_it_is_a_huge_bitmap_is_refused_with_its_size_before_anything_decodes_it() {
    for (name, bytes) in [
        ("wide.png", png_saying(8_000, 8_000)),
        ("square.png", png_saying(2_049, 2_048)),
        ("photo.jpg", jpeg_saying(9_000, 9_000)),
        ("sky.webp", webp_saying(9_000, 9_000)),
    ] {
        assert!(bytes.len() < 64, "{name}: a few dozen bytes, nowhere near the bound of the bytes");
        let said = read(name, &bytes).expect_err(name);
        assert!(said.contains(&format!("picture `{name}` is ")) && said.contains(&format!(" pixels (at most {MOST_PIXELS} allowed)")), "{name}: {said}");
    }
    let said = read("huge.png", &png_saying(100_000, 100_000)).expect_err("a side that no decoder of ours takes");
    assert!(said.contains("picture `huge.png` has a size that cannot be read") && said.contains(&MAX_IMAGE_DIM.to_string()), "{said}");
    let said = read("cut.png", &png_saying(1, 1)[..16]).expect_err("a header that was cut short");
    assert!(said.contains("picture `cut.png` has a size that cannot be read"), "{said}");
}

#[test]
fn a_picture_of_exactly_the_most_pixels_and_one_that_is_long_and_thin_are_read() {
    // 2048 by 2048 is exactly the bound, and 16384 by 256 is the longest side that is read, with as many pixels.
    for (name, bytes) in [("exact.png", png_saying(2_048, 2_048)), ("panorama.png", png_saying(16_384, 256)), ("tiny.png", png_saying(1, 1)), ("photo.jpg", jpeg_saying(2_048, 2_048)), ("sky.webp", webp_saying(2_048, 2_048))] {
        let layer = read(name, &bytes).unwrap_or_else(|why| panic!("{name} is within the bound: {why}"));
        assert_eq!(layer.bytes, bytes.len() as u64, "{name}: the weight is still the file's");
    }
}

#[test]
fn a_scene_with_a_layer_of_too_many_pixels_is_left_out_with_its_reason_and_the_others_stay() {
    let root = Scratch::new("scene-pixels-pack");
    root.create();
    let dir = root.join("forest");
    fs::create_dir_all(&dir).expect("the plugin's folder");
    fs::write(dir.join("ok.png"), png_saying(64, 64)).expect("a picture");
    fs::write(dir.join("big.png"), png_saying(8_000, 8_000)).expect("a picture that says it is huge");
    let layer = |picture: &str, depth: f32| format!("[[backgrounds.layers]]\npicture = '{picture}'\ndepth = {depth}\n");
    let scene = |id: &str, name: &str, layers: &str| format!("[[backgrounds]]\nid = \"{id}\"\nname = \"{name}\"\nparallax = {{ x = 12, y = 6 }}\nreduced_motion = \"off\"\n{layers}");
    let scenes = [scene("fine", "Fine", &layer("ok.png", 0.0)), scene("huge", "Huge", &(layer("ok.png", 0.0) + &layer("big.png", 1.0))), scene("last", "Last", &layer("ok.png", 0.0))].concat();
    // Mended to the NEW fact (b2702, b2703): the ground behind an empty Thread is a place, so a plugin that gives scenes declares `places`; `read_pack` leaves every scene of one that does not out
    // (`places::check`), which is what this manifest got before the line below was added.
    let text = format!("id = \"forest\"\nname = \"forest\"\nversion = \"0.1.0\"\nprotocol = 1\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{}\"\n{scenes}", crate::plugin_proto::BACKGROUNDS_SINCE);
    let manifest = crate::plugin_host::parse_manifest(&text, "forest").unwrap_or_else(|why| panic!("{text:?}: {why}"));
    let found = read_pack(&manifest, &dir);
    let keys: Vec<String> = found.scenes.iter().map(SceneData::key).collect();
    assert_eq!(keys, ["forest/fine", "forest/last"], "the scene with the huge layer is out and stops none of the others");
    let why = &found.skipped.iter().find(|skipped| skipped.scene == "huge").expect("the scene that was left out says so").why;
    assert!(why.contains("picture `big.png` is 8000 by 8000 pixels"), "{why}");
}

use super::*;
use crate::term_images::{encode_uncompressed_png, image_dimensions};
use std::path::{Path, PathBuf};

// ---- the pictures of the tests: whole, and made here ----

/// A whole PNG of 3 by 2 pixels.
fn plain_png() -> Vec<u8> {
    encode_uncompressed_png(3, 2, 6, &[200; 3 * 2 * 4]).expect("a PNG")
}

/// One part of a PNG with its length and its checksum.
fn part(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out.extend_from_slice(&crc32(kind, body).to_be_bytes());
    out
}

/// A PNG with `extra` put right after its header.
fn png_with(extra: &[Vec<u8>]) -> Vec<u8> {
    let png = plain_png();
    let header_end = 8 + 12 + 13;
    let mut out = png[..header_end].to_vec();
    for one in extra {
        out.extend_from_slice(one);
    }
    out.extend_from_slice(&png[header_end..]);
    out
}

/// One segment of a JPEG.
fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(body);
    out
}

/// A JPEG that is whole as far as its structure goes (a frame, a scan with a stuffed byte and a restart marker in it, an end), with `extra` after its first segment.
fn jpeg_with(extra: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    out.extend(segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"));
    for one in extra {
        out.extend_from_slice(one);
    }
    out.extend(segment(0xDB, &[0; 65]));
    out.extend(segment(0xC0, &[8, 0, 2, 0, 3, 1, 0x11, 0]));
    out.extend(segment(0xC4, &[0; 17]));
    out.extend(segment(0xDA, &[1, 1, 0, 0, 63, 0]));
    out.extend_from_slice(&[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56]);
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

/// A WebP of the given chunks, each with the pad that an odd length asks for.
fn webp_of(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    for (kind, data) in chunks {
        body.extend_from_slice(*kind);
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(data);
        if data.len() % 2 == 1 {
            body.push(0);
        }
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// The header of an extended WebP that says `flags` and a size of 4 by 4.
fn vp8x(flags: u8) -> Vec<u8> {
    vec![flags, 0, 0, 0, 3, 0, 0, 3, 0, 0]
}

fn contains(haystack: &[u8], word: &[u8]) -> bool {
    haystack.windows(word.len()).any(|window| window == word)
}

// ---- a PNG ----

#[test]
fn a_png_loses_its_words_its_time_and_its_camera_and_nothing_else() {
    let extra = [
        part(b"tEXt", b"Author\0Roman Zuev"),
        part(b"iTXt", b"XML:com.adobe.xmp\0\0\0\0\0<x:xmpmeta>/Users/roman/secret</x:xmpmeta>"),
        part(b"tIME", &[7, 234, 12, 18, 1, 2, 3]),
        part(b"eXIf", b"MM\0*GPS 55.75N 37.61E"),
        part(b"prVt", b"a maker's own"),
        part(b"gAMA", &[0, 1, 0x86, 0xA0]),
    ];
    let dirty = png_with(&extra);
    let clean = clean(&dirty).expect("a whole PNG");
    assert_eq!(clean.format, PictureFormat::Png);
    // Only the gamma, which the pixels are drawn by, stays; so the result is the plain picture with that one part after its header.
    assert_eq!(clean.bytes, png_with(&[part(b"gAMA", &[0, 1, 0x86, 0xA0])]));
    for word in [&b"Roman"[..], b"secret", b"GPS", b"prVt", b"xmpmeta"] {
        assert!(!contains(&clean.bytes, word), "{}", String::from_utf8_lossy(word));
    }
    assert_eq!(clean.left_out, dirty.len() - clean.bytes.len());
    assert!(clean.left_out > 0);
}

#[test]
fn a_png_with_nothing_extra_is_given_back_as_it_was() {
    let plain = plain_png();
    let clean = clean(&plain).expect("a whole PNG");
    assert_eq!(clean.bytes, plain);
    assert_eq!(clean.left_out, 0);
    assert_eq!(image_dimensions(&clean.bytes), Some((3, 2)));
}

#[test]
fn a_second_file_after_the_end_of_a_png_is_left_out() {
    let mut hidden = plain_png();
    hidden.extend_from_slice(b"PK\x03\x04 a program that rides behind the picture");
    let clean = clean(&hidden).expect("the picture is whole");
    assert_eq!(clean.bytes, plain_png());
}

#[test]
fn a_png_with_a_wrong_checksum_is_refused() {
    let mut damaged = plain_png();
    // A byte inside the pixels' own part (its first byte after the header and the part's length and name).
    let at = 8 + 12 + 13 + 8 + 4;
    damaged[at] ^= 0x01;
    assert_eq!(clean(&damaged), Err("has a part whose checksum is wrong"));
}

#[test]
fn a_png_that_is_cut_short_anywhere_is_refused_and_never_stops_the_reader() {
    let whole = plain_png();
    for length in 0..whole.len() {
        assert!(clean(&whole[..length]).is_err(), "a PNG of {length} bytes is not whole");
    }
    assert!(clean(&whole).is_ok());
}

#[test]
fn a_png_whose_parts_are_not_a_picture_is_refused() {
    let png = plain_png();
    let header_end = 8 + 12 + 13;
    // No pixels at all.
    let mut no_data = png[..header_end].to_vec();
    no_data.extend(part(b"IEND", &[]));
    assert_eq!(clean(&no_data), Err("is cut short"));
    // The header twice.
    assert_eq!(clean(&png_with(&[png[8..header_end].to_vec()])), Err("has its header twice"));
    // Not the header first.
    let mut wrong_first = PNG_START.to_vec();
    wrong_first.extend(part(b"tEXt", b"Comment\0x"));
    wrong_first.extend_from_slice(&png[8..]);
    assert_eq!(clean(&wrong_first), Err("does not begin with its header"));
    // A part with a length that runs far beyond the file.
    let mut huge = png[..8].to_vec();
    huge.extend_from_slice(&u32::MAX.to_be_bytes());
    huge.extend_from_slice(b"IHDR");
    huge.extend_from_slice(&[0; 20]);
    assert_eq!(clean(&huge), Err("is cut short"));
}

// ---- a JPEG ----

#[test]
fn a_jpeg_loses_its_camera_its_comments_and_its_editor_and_keeps_what_draws_it() {
    let extra = [
        segment(0xE1, b"Exif\0\0GPS 55.75N 37.61E Roman Zuev"),
        segment(0xE1, b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>/Users/roman</x:xmpmeta>"),
        segment(0xED, b"Photoshop 3.0\08BIM"),
        segment(0xFE, b"made on my laptop"),
        segment(0xE2, b"ICC_PROFILE\0\x01\x01profile"),
        segment(0xEE, b"Adobe\0\x64\0\0\0\0\x01"),
    ];
    let dirty = jpeg_with(&extra);
    let clean = clean(&dirty).expect("a whole JPEG");
    assert_eq!(clean.format, PictureFormat::Jpeg);
    // What stays is the colour profile and Adobe's word, and the scan's stuffed byte and restart marker are as they were.
    assert_eq!(clean.bytes, jpeg_with(&[segment(0xE2, b"ICC_PROFILE\0\x01\x01profile"), segment(0xEE, b"Adobe\0\x64\0\0\0\0\x01")]));
    for word in [&b"Roman"[..], b"GPS", b"laptop", b"Photoshop", b"xmpmeta"] {
        assert!(!contains(&clean.bytes, word), "{}", String::from_utf8_lossy(word));
    }
}

#[test]
fn a_second_file_after_the_end_of_a_jpeg_is_left_out() {
    let mut hidden = jpeg_with(&[]);
    hidden.extend_from_slice(b"PK\x03\x04 a program that rides behind the picture");
    assert_eq!(clean(&hidden).expect("the picture is whole").bytes, jpeg_with(&[]));
}

#[test]
fn a_jpeg_that_is_cut_short_anywhere_is_refused_and_never_stops_the_reader() {
    let whole = jpeg_with(&[segment(0xFE, b"a comment")]);
    for length in 0..whole.len() {
        assert!(clean(&whole[..length]).is_err(), "a JPEG of {length} bytes is not whole");
    }
    assert!(clean(&whole).is_ok());
}

#[test]
fn a_jpeg_that_is_not_a_picture_is_refused() {
    // The end of the picture straight after its start.
    assert_eq!(clean(&[0xFF, 0xD8, 0xFF, 0xD9]), Err("holds no picture (no frame or no scan before its end)"));
    // A scan before any frame.
    let mut scan_first = vec![0xFF, 0xD8];
    scan_first.extend(segment(0xDA, &[1, 1, 0, 0, 63, 0]));
    scan_first.extend_from_slice(&[0x12, 0xFF, 0xD9]);
    assert_eq!(clean(&scan_first), Err("has a scan before its frame"));
    // Bytes where a segment should begin, and a segment shorter than its own length word.
    assert_eq!(clean(&[0xFF, 0xD8, 0xFF, 0x00, 0x00, 0x00]), Err("has a segment that no picture has"));
    assert_eq!(clean(&[0xFF, 0xD8, 0xFF, 0xDB, 0x00, 0x01, 0, 0]), Err("has a segment that is shorter than its own length"));
    let mut stray = vec![0xFF, 0xD8, 0xFF, 0xE0];
    stray.extend_from_slice(&[0, 4, 0, 0]);
    stray.extend_from_slice(b"stray bytes");
    assert_eq!(clean(&stray), Err("has bytes where a segment should begin"));
}

// ---- a WebP ----

#[test]
fn a_webp_loses_its_exif_and_its_xmp_and_its_header_stops_saying_it_has_them() {
    // Bits of the header's flags: 0x20 a colour profile, 0x10 alpha, 0x08 Exif, 0x04 XMP.
    let dirty = webp_of(&[
        (b"VP8X", vp8x(0x20 | 0x10 | 0x08 | 0x04)),
        (b"ICCP", b"profile".to_vec()),
        (b"VP8L", vec![0x2F, 1, 2, 3, 4, 5]),
        (b"EXIF", b"MM\0*GPS 55.75N Roman".to_vec()),
        (b"XMP ", b"<x:xmpmeta>/Users/roman</x:xmpmeta>".to_vec()),
        (b"mine", b"a maker's own".to_vec()),
    ]);
    let clean = clean(&dirty).expect("a whole WebP");
    assert_eq!(clean.format, PictureFormat::Webp);
    let expected = webp_of(&[(b"VP8X", vp8x(0x20 | 0x10)), (b"ICCP", b"profile".to_vec()), (b"VP8L", vec![0x2F, 1, 2, 3, 4, 5])]);
    assert_eq!(clean.bytes, expected);
    for word in [&b"Roman"[..], b"GPS", b"xmpmeta", b"mine"] {
        assert!(!contains(&clean.bytes, word), "{}", String::from_utf8_lossy(word));
    }
}

#[test]
fn a_plain_webp_is_given_back_as_it_was_and_what_lies_after_it_is_left_out() {
    let plain = webp_of(&[(b"VP8L", vec![0x2F, 1, 2, 3, 4, 5, 6])]);
    assert_eq!(clean(&plain).expect("whole").bytes, plain);
    let mut hidden = plain.clone();
    hidden.extend_from_slice(b"MZ a program behind the picture");
    assert_eq!(clean(&hidden).expect("whole").bytes, plain);
}

#[test]
fn a_webp_that_is_cut_short_or_says_a_wrong_size_is_refused() {
    let whole = webp_of(&[(b"VP8X", vp8x(0)), (b"VP8L", vec![0x2F, 1, 2, 3, 4, 5, 6]), (b"EXIF", b"x".to_vec())]);
    for length in 0..whole.len() {
        assert!(clean(&whole[..length]).is_err(), "a WebP of {length} bytes is not whole");
    }
    // A chunk that says it is longer than the file (the length of the first one stands after the RIFF head and the chunk's name).
    let mut long = whole.clone();
    long[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(clean(&long).is_err());
    // No picture in it.
    assert_eq!(clean(&webp_of(&[(b"EXIF", b"x".to_vec())])), Err("holds no picture"));
}

// ---- all three ----

#[test]
fn a_file_that_is_no_picture_is_refused() {
    for bytes in [&b""[..], b"GIF89a....", b"just some words in a file", b"<svg xmlns='http://www.w3.org/2000/svg'/>", &[0u8; 64]] {
        assert!(clean(bytes).is_err());
    }
}

#[test]
fn cleaning_a_cleaned_picture_changes_nothing() {
    let fixtures = [
        png_with(&[part(b"tEXt", b"Author\0x")]),
        jpeg_with(&[segment(0xFE, b"x")]),
        webp_of(&[(b"VP8X", vp8x(0x08)), (b"VP8L", vec![0x2F, 1, 2, 3, 4, 5, 6]), (b"EXIF", b"x".to_vec())]),
    ];
    for fixture in fixtures {
        let once = clean(&fixture).expect("whole");
        let twice = clean(&once.bytes).expect("still whole");
        assert_eq!(once.bytes, twice.bytes);
        assert_eq!(twice.left_out, 0);
    }
}

/// Every picture in a folder below `dir`.
fn pictures_below(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            pictures_below(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| matches!(ext, "png" | "webp" | "jpg" | "jpeg")) {
            out.push(path);
        }
    }
}

#[test]
fn the_pictures_that_ship_with_cursio_are_all_taken_with_the_same_size() {
    let mut found = Vec::new();
    pictures_below(&Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins"), &mut found);
    assert!(!found.is_empty(), "the folder of the shipped plugins holds pictures");
    for path in found {
        let bytes = std::fs::read(&path).expect("a shipped picture");
        let clean = clean(&bytes).unwrap_or_else(|why| panic!("{} {why}", path.display()));
        assert_eq!(image_dimensions(&clean.bytes), image_dimensions(&bytes), "{}", path.display());
        assert_eq!(super::clean(&clean.bytes).expect("still whole").bytes, clean.bytes, "{}", path.display());
    }
}

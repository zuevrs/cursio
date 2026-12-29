//! The picture kind of the plugin protocol (b2696): a picture is a file of the plugin's folder or its bytes and never an address; it is read, checked and kept as a file of the host's own;
//! and it stays within its caps (the bytes of one, its pixels, how many a document holds, what they weigh together). Plain files in a scratch folder: no program runs and nothing is fetched.

use super::*;
use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::fs;

/// A real PNG of `width` by `height`.
fn png(width: u32, height: u32) -> Vec<u8> {
    crate::term_images::encode_uncompressed_png(width, height, 6, &vec![200u8; (width * height * 4) as usize]).expect("a PNG")
}

/// The head of a PNG that says `width` by `height` and then `fill` bytes of `letter`: all that the size and the kind of a picture are read from, and as heavy as the test wants.
fn png_head(width: u32, height: u32, fill: usize, letter: u8) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend(13u32.to_be_bytes());
    bytes.extend(b"IHDR");
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes.extend(std::iter::repeat_n(letter, fill));
    bytes
}

/// The head of a JPEG file whose frame says `width` by `height`.
fn jpeg(width: u16, height: u16) -> Vec<u8> {
    let mut file = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0];
    file.extend([0xFF, 0xC0, 0x00, 0x11, 8]);
    file.extend(height.to_be_bytes());
    file.extend(width.to_be_bytes());
    file.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    file.extend([0xFF, 0xDA, 0x00, 0x0C, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);
    file.extend([0x12; 64]);
    file
}

/// The head of an extended WebP file that says `width` by `height`.
fn webp(width: u32, height: u32) -> Vec<u8> {
    let mut file = b"RIFF\x40\0\0\0WEBP".to_vec();
    file.extend(b"VP8X\x0a\0\0\0\0\0\0\0");
    file.extend(&(width - 1).to_le_bytes()[..3]);
    file.extend(&(height - 1).to_le_bytes()[..3]);
    file.extend([0; 40]);
    file
}

/// A plugin's folder and the folder that the host keeps pictures in, both inside one scratch folder that goes away with the test. The kept folder is not made: `take` makes it.
struct Place {
    _scratch: Scratch,
    plugin: std::path::PathBuf,
    kept: std::path::PathBuf,
}

fn place(name: &str) -> Place {
    let scratch = Scratch::new(name);
    let plugin = scratch.create().join("plugin");
    fs::create_dir_all(&plugin).expect("the plugin's folder");
    let kept = scratch.path().join("kept");
    Place { _scratch: scratch, plugin, kept }
}

fn spec(value: Value) -> Map<String, Value> {
    value.as_object().cloned().expect("an object")
}

fn put(place: &Place, rel: &str, bytes: &[u8]) {
    let path = place.plugin.join(rel);
    fs::create_dir_all(path.parent().expect("a file has a folder")).expect("the folder");
    fs::write(path, bytes).expect("the file");
}

fn take_one(place: &Place, what: Value) -> Result<Picture, Refusal> {
    take(&spec(what), &place.plugin, &place.kept, &mut Budget::default())
}

fn bad(result: Result<Picture, Refusal>) -> String {
    match result {
        Err(Refusal::Bad(why)) => why,
        other => panic!("a picture that is not one: {other:?}"),
    }
}

fn cap(result: Result<Picture, Refusal>) -> String {
    match result {
        Err(Refusal::Cap(why)) => why,
        other => panic!("a picture over a cap: {other:?}"),
    }
}

#[test]
fn a_picture_of_the_plugins_folder_is_kept_as_a_file_of_the_hosts_own_and_what_is_drawn_is_what_was_checked() {
    let place = place("picture-folder");
    let bytes = png(3, 2);
    put(&place, "img/logo.png", &bytes);
    let got = take_one(&place, json!({ "src": "img/logo.png" })).expect("a picture");
    assert_eq!((got.width, got.height), (3, 2));
    let kept = Path::new(&got.file);
    assert_eq!(kept.parent(), Some(place.kept.as_path()), "it is a file of the host's folder, not of the plugin's");
    let name = kept.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("plugin-") && name.ends_with(".png"), "{name}");
    assert_eq!(fs::read(kept).unwrap(), bytes);
    // The same picture again is the same file, not another.
    let again = take_one(&place, json!({ "src": "img/logo.png" })).expect("the same picture");
    assert_eq!(again, got);
    assert_eq!(fs::read_dir(&place.kept).unwrap().count(), 1);
    // A file that the plugin swaps after the check changes nothing of what is drawn.
    fs::write(place.plugin.join("img/logo.png"), b"not a picture any more").unwrap();
    assert_eq!(fs::read(kept).unwrap(), bytes);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(fs::metadata(kept).unwrap().permissions().mode() & 0o777, 0o600, "the person's alone");
        assert_eq!(fs::metadata(&place.kept).unwrap().permissions().mode() & 0o777, 0o700);
    }
}

#[test]
fn a_picture_sent_as_bytes_is_decoded_checked_and_kept_the_same_way() {
    let place = place("picture-bytes");
    let bytes = png(4, 5);
    let got = take_one(&place, json!({ "data": crate::mcp::base64(&bytes) })).expect("a picture");
    assert_eq!((got.width, got.height), (4, 5));
    assert_eq!(fs::read(&got.file).unwrap(), bytes);
    assert_eq!(Path::new(&got.file).parent(), Some(place.kept.as_path()));
    // The same bytes sent from a file are the same file.
    put(&place, "a.png", &bytes);
    assert_eq!(take_one(&place, json!({ "src": "a.png" })).expect("the same picture"), got);
    // What is no base64 is told so, and so is nothing.
    assert!(bad(take_one(&place, json!({ "data": "!!! not base64 !!!" }))).contains("base64"));
    assert!(bad(take_one(&place, json!({ "data": "" }))).contains("empty") || bad(take_one(&place, json!({ "data": "" }))).contains("base64"));
}

#[test]
fn a_picture_is_known_by_its_first_bytes_and_never_by_its_name() {
    let place = place("picture-sniff");
    // A JPEG called a PNG and a WebP called a JPEG are what their bytes say, and are kept under that kind.
    put(&place, "a.png", &jpeg(30, 20));
    put(&place, "b.jpg", &webp(64, 48));
    let a = take_one(&place, json!({ "src": "a.png" })).expect("a JPEG");
    let b = take_one(&place, json!({ "src": "b.jpg" })).expect("a WebP");
    assert_eq!(((a.width, a.height), (b.width, b.height)), ((30, 20), (64, 48)));
    assert!(a.file.ends_with(".jpg") && b.file.ends_with(".webp"), "{} {}", a.file, b.file);
    // Text with the name of a picture is not one, and nothing of it is kept.
    put(&place, "c.png", b"<svg xmlns='http://www.w3.org/2000/svg'></svg>");
    assert!(bad(take_one(&place, json!({ "src": "c.png" }))).contains("PNG, a JPEG or a WebP"));
    put(&place, "d.png", &png_head(1, 1, 0, 0)[..20]);
    assert!(bad(take_one(&place, json!({ "src": "d.png" }))).contains("size"), "a head that is cut says no size");
    assert_eq!(fs::read_dir(&place.kept).unwrap().count(), 2, "only the two pictures are there");
}

#[test]
fn a_word_that_is_written_as_an_address_is_never_a_path_and_nothing_is_read_or_kept_for_it() {
    let place = place("picture-address");
    let words = [
        "https://example.com/a.png",
        "http://example.com/a.png",
        "HTTPS://EXAMPLE.COM/A.PNG",
        "  https://example.com/a.png",
        "//example.com/a.png",
        "data:image/png;base64,iVBORw0KGgo=",
        "file:///etc/passwd",
        "ftp://example.com/a.png",
        "s3+x://bucket/a.png",
    ];
    for word in words {
        let why = bad(take_one(&place, json!({ "src": word })));
        assert!(why.contains("address") && why.contains("fetches nothing"), "{word}: {why}");
        let why = bad(take_one(&place, json!({ "data": word })));
        assert!(why.contains("address") || why.contains("base64"), "{word}: {why}");
    }
    assert!(!place.kept.exists(), "a word that is no picture leaves nothing on the disk");
    // A path that only has a colon far in it is a path (and the manifest's own rule refuses the colon).
    assert!(bad(take_one(&place, json!({ "src": "img/a:b.png" }))).contains("character"));
}

#[test]
fn a_path_that_leads_out_of_the_folder_or_is_not_a_plain_file_is_refused() {
    let place = place("picture-escape");
    let outside = place.plugin.parent().unwrap().join("secret.png");
    fs::write(&outside, png(2, 2)).unwrap();
    for path in ["../secret.png", "img/../../secret.png", "/etc/hosts.png", "./a.png", "img//a.png", "a.png/", "back\\slash.png", "a.gif", "noext", ""] {
        let why = bad(take_one(&place, json!({ "src": path })));
        assert!(!why.is_empty(), "{path:?}");
    }
    // A folder with the name of a picture is not one.
    fs::create_dir_all(place.plugin.join("dir.png")).unwrap();
    assert!(bad(take_one(&place, json!({ "src": "dir.png" }))).contains("not a file"));
    // A file that is not there says so.
    assert!(bad(take_one(&place, json!({ "src": "gone.png" }))).contains("cannot be read"));
    // A link that leads out of the folder is no picture of it, whatever it points at.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, place.plugin.join("link.png")).unwrap();
        assert!(bad(take_one(&place, json!({ "src": "link.png" }))).contains("outside"));
        std::os::unix::fs::symlink(place.plugin.parent().unwrap(), place.plugin.join("up")).unwrap();
        assert!(bad(take_one(&place, json!({ "src": "up/secret.png" }))).contains("outside"));
        // One that stays inside is as good as the file.
        put(&place, "real.png", &png(2, 2));
        std::os::unix::fs::symlink(place.plugin.join("real.png"), place.plugin.join("alias.png")).unwrap();
        assert!(take_one(&place, json!({ "src": "alias.png" })).is_ok());
    }
    assert!(!place.kept.exists() || fs::read_dir(&place.kept).unwrap().count() <= 1, "a refused path keeps nothing");
}

#[test]
fn a_picture_says_its_source_once_and_as_text() {
    let place = place("picture-one-of-two");
    put(&place, "a.png", &png(2, 2));
    let both = bad(take_one(&place, json!({ "src": "a.png", "data": crate::mcp::base64(&png(2, 2)) })));
    assert!(both.contains("one of the two"), "{both}");
    assert!(bad(take_one(&place, json!({}))).contains("one of the two"));
    assert!(bad(take_one(&place, json!({ "src": null, "data": null }))).contains("one of the two"));
    assert!(bad(take_one(&place, json!({ "src": 5 }))).contains("is text"));
    assert!(bad(take_one(&place, json!({ "data": ["a"] }))).contains("is text"));
    // The other words of the object are not the picture's business.
    assert!(take_one(&place, json!({ "src": "a.png", "alt": "logo", "w": 10, "file": "/etc/passwd" })).is_ok());
}

#[test]
fn the_pixels_and_the_bytes_of_a_picture_are_held_to_their_caps_before_anything_is_kept() {
    let place = place("picture-caps");
    // Exactly the most pixels is a picture, one more row is over the cap.
    put(&place, "edge.png", &png_head(2048, 2048, 8, 1));
    put(&place, "over.png", &png_head(2049, 2048, 8, 2));
    assert_eq!(take_one(&place, json!({ "src": "edge.png" })).expect("at the cap").width, 2048);
    assert!(cap(take_one(&place, json!({ "src": "over.png" }))).contains("pixels"));
    // A head that says a size that no pane takes has none that can be read.
    put(&place, "huge.png", &png_head(60_000, 1, 8, 3));
    assert!(bad(take_one(&place, json!({ "src": "huge.png" }))).contains("cannot be read"));
    // A file over the size of a picture is not read: a sparse file says its length and holds none of it.
    let heavy = place.plugin.join("heavy.png");
    fs::write(&heavy, png_head(1, 1, 8, 4)).unwrap();
    fs::OpenOptions::new().write(true).open(&heavy).unwrap().set_len(MAX_PICTURE_BYTES + 1).unwrap();
    assert!(cap(take_one(&place, json!({ "src": "heavy.png" }))).contains("bytes"));
    // The base64 is measured before it is decoded.
    let long = "A".repeat(MOST_BASE64 + 1);
    assert!(cap(take_one(&place, json!({ "data": long }))).contains("MiB"));
    // And the picture that is exactly as heavy as the cap is a picture.
    put(&place, "full.png", &png_head(1, 1, MAX_PICTURE_BYTES as usize - 33, 5));
    assert!(take_one(&place, json!({ "src": "full.png" })).is_ok());
}

#[test]
fn a_document_holds_a_few_pictures_that_weigh_a_few_megabytes_together_and_the_count_comes_first() {
    let place = place("picture-budget");
    // The count: eight are taken, the ninth is told by its count, and is refused before its file is opened (it is not there).
    let mut budget = Budget::default();
    for n in 0..MOST_PICTURES {
        put(&place, &format!("p{n}.png"), &png_head(2, 2, 8, n as u8));
        take(&spec(json!({ "src": format!("p{n}.png") })), &place.plugin, &place.kept, &mut budget).expect("a picture within the count");
    }
    let ninth = cap(take(&spec(json!({ "src": "not-even-there.png" })), &place.plugin, &place.kept, &mut budget));
    assert!(ninth.contains("more than 8 pictures"), "{ninth}");
    // The weight: pictures of a megabyte and a half, three of them are more than four together.
    let mut budget = Budget::default();
    let half = 3 << 19;
    for n in 0..2 {
        put(&place, &format!("w{n}.png"), &png_head(2, 2, half, 100 + n as u8));
        take(&spec(json!({ "src": format!("w{n}.png") })), &place.plugin, &place.kept, &mut budget).expect("within the weight");
    }
    put(&place, "w2.png", &png_head(2, 2, half, 120));
    let third = cap(take(&spec(json!({ "src": "w2.png" })), &place.plugin, &place.kept, &mut budget));
    assert!(third.contains("together"), "{third}");
}

#[test]
fn a_file_is_a_kept_picture_only_when_it_lies_directly_in_the_hosts_own_folder() {
    let dir = kept_dir();
    assert!(dir.ends_with("plugin-pictures"));
    assert!(is_kept(&dir.join("plugin-3-ab.png").to_string_lossy()));
    let outside = [
        dir.join("sub").join("plugin-3-ab.png"),
        dir.join("..").join("x.png"),
        dir.join("..").join("plugin-pictures").join("x.png"),
        dir.parent().unwrap().join("x.png"),
        std::path::PathBuf::from("/etc/hosts"),
        std::path::PathBuf::from("plugin-3-ab.png"),
        std::path::PathBuf::from("/"),
        std::path::PathBuf::new(),
    ];
    for file in outside {
        assert!(!is_kept(&file.to_string_lossy()), "{file:?}");
    }
}

#[test]
fn a_folder_that_is_not_the_persons_alone_keeps_nothing() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let place = place("picture-open-folder");
        fs::create_dir_all(&place.kept).unwrap();
        fs::set_permissions(&place.kept, fs::Permissions::from_mode(0o777)).unwrap();
        put(&place, "a.png", &png(2, 2));
        let why = bad(take_one(&place, json!({ "src": "a.png" })));
        assert!(why.contains("cannot be kept"), "{why}");
        assert_eq!(fs::read_dir(&place.kept).unwrap().count(), 0);
    }
}

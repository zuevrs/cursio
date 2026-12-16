//! What the first bytes of a file say of it against what its name says, for the files that a Windows folder has: a name in capitals, none or the ending of another kind, letters of any script, one name in two folders,
//! a file that is empty or cut short or changed after it was told of, a scan of several sheets; and what is made of each. No window, no agent and no tool of the system runs (`make_with` is given none): the fixtures
//! are written in folders of this run's own.

use super::*;
use crate::testkit::tiff_pages::{Directory, sheets, tiff};
use std::io::Cursor;

/// A picture of `side` by `side` points as `format` writes it, with the red that `red` says, so that two of them are two pictures.
fn picture(format: image::ImageFormat, side: u32, red: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_fn(side, side, |x, y| image::Rgba([red, (x * 20) as u8, (y * 20) as u8, 255])).write_to(&mut Cursor::new(&mut bytes), format).unwrap();
    bytes
}

fn folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(name)
}

/// What is in a folder, by name: none where it is not made.
fn names_in(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// The least bytes that tell each kind: its sign.
fn signs() -> Vec<(Kind, Vec<u8>)> {
    let mut bmp = b"BM".to_vec();
    bmp.extend([0u8; 12]);
    bmp.extend(40u32.to_le_bytes());
    vec![
        (Kind::Png, b"\x89PNG\r\n\x1a\n".to_vec()),
        (Kind::Jpeg, vec![0xFF, 0xD8, 0xFF]),
        (Kind::Gif, b"GIF87a".to_vec()),
        (Kind::Webp, b"RIFF\0\0\0\0WEBP".to_vec()),
        (Kind::Tiff, b"MM\0*".to_vec()),
        (Kind::Bmp, bmp),
        (Kind::Heic, b"\0\0\0\x18ftypheic".to_vec()),
    ]
}

#[test]
fn a_kind_is_told_by_the_whole_of_its_sign_and_by_no_part_of_it_and_what_follows_the_sign_does_not_matter() {
    for (kind, sign) in signs() {
        for cut in 0..sign.len() {
            assert_eq!(kind_of(&sign[..cut]), None, "{kind:?}: {cut} bytes of its sign of {} say nothing", sign.len());
        }
        assert_eq!(kind_of(&sign), Some(kind), "{kind:?}: the sign alone");
        for after in [0x00u8, 0xFF, b'x'] {
            let mut head = sign.clone();
            head.resize(HEAD, after);
            assert_eq!(kind_of(&head), Some(kind), "{kind:?}: the sign and the bytes of {after:#x} after it");
        }
    }
}

#[test]
fn what_is_in_a_file_decides_its_kind_under_any_name_and_its_name_decides_only_whether_it_has_to_be_made() {
    let dir = folder("photo-names");
    // The endings that an agent takes each kind by (`acp::wire::mime_of`): a kind that is not in this table is made whatever its name is.
    let taken_as = |kind: Kind| -> &'static [&'static str] {
        match kind {
            Kind::Png => &["png"],
            Kind::Jpeg => &["jpg", "jpeg", "jfif", "jpe"],
            Kind::Gif => &["gif"],
            Kind::Webp => &["webp"],
            Kind::Tiff | Kind::Bmp | Kind::Heic => &[],
        }
    };
    let spellings = |ending: &str| -> Vec<String> {
        if ending.is_empty() {
            return vec![String::new()];
        }
        vec![ending.to_string(), ending.to_uppercase(), format!("{}{}", ending[..1].to_uppercase(), &ending[1..])]
    };
    let endings = ["png", "jpg", "jpeg", "jfif", "jpe", "gif", "webp", "tif", "tiff", "bmp", "heic", "heif", "dat", "txt", ""];
    for (kind, sign) in signs() {
        let mut bytes = sign.clone();
        bytes.resize(HEAD, 0);
        for ending in endings {
            for spelled in spellings(ending) {
                let name = if spelled.is_empty() { "IMG_0001".to_string() } else { format!("IMG_0001.{spelled}") };
                let path = dir.join(&name);
                std::fs::write(&path, &bytes).unwrap();
                assert_eq!(sniff(&path), Some(kind), "{kind:?} under the name {name}");
                assert_eq!(must_be_made(&path, kind), !taken_as(kind).contains(&ending), "{kind:?} under the name {name}");
            }
        }
    }
    // Two endings, and a name that is nothing but an ending: the last ending is the one that counts, and a file called `.png` has none.
    let png = signs().remove(0).1;
    for (name, made) in [("photo.png.tmp", true), ("photo.tmp.PNG", false), (".png", true)] {
        std::fs::write(dir.join(name), &png).unwrap();
        assert_eq!(must_be_made(&dir.join(name), Kind::Png), made, "{name}");
    }
}

#[test]
fn what_other_programs_leave_under_the_names_of_pictures_is_no_kind_of_photo() {
    let table: [(&str, &[u8]); 21] = [
        ("an icon", b"\0\0\x01\0\x01\0\x10\x10\0\0\x01\0\x20\0\x68\x04\0\0"),
        ("a cursor", b"\0\0\x02\0\x01\0\x20\x20\0\0\x01\0\x20\0\xa8\x08\0\0"),
        ("an AVIF", b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf"),
        ("an AVIF of frames", b"\0\0\0\x1cftypavis\0\0\0\0avismsf1miaf"),
        ("a QuickTime movie", b"\0\0\0\x14ftypqt  \0\0\x02\0qt  "),
        ("an MP4 video", b"\0\0\0\x18ftypisom\0\0\x02\0isomiso2"),
        ("a 3GP video", b"\0\0\0\x14ftyp3gp4\0\0\0\0isom3gp4"),
        ("a JPEG XR", b"II\xBC\x01\x08\0\0\0\x10\0\0\0"),
        ("a JPEG XL", b"\xFF\x0A\0\0\0\0\0\0\0\0\0\0"),
        ("a JPEG XL in boxes", b"\0\0\0\x0cJXL \r\n\x87\n\0\0\0\x14ftypjxl "),
        ("a PDF", b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n"),
        ("a Word file", b"PK\x03\x04\x14\0\x06\0\x08\0\0\0\x21\0"),
        ("an older Office file", b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1\0\0\0\0\0\0\0\0"),
        ("a program", b"MZ\x90\0\x03\0\0\0\x04\0\0\0\xFF\xFF\0\0\xb8"),
        ("a drawing", b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"/>"),
        ("a page", b"<!DOCTYPE html><html><body>403 Forbidden</body></html>"),
        ("a text that begins as a BMP does", b"BM: a note that a person wrote about it, long enough to have a fourteenth byte"),
        ("a text that begins as a TIFF does", b"II* is a heading that a person wrote, with words after it"),
        ("a sound", b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0"),
        ("a video of AVI", b"RIFF\x24\0\0\0AVI LIST\0\0\0\0hdrl"),
        ("a Photoshop file", b"8BPS\0\x01\0\0\0\0\0\0\0\x03\0\0\0\x01"),
    ];
    for (what, bytes) in table {
        assert_eq!(kind_of(bytes), None, "{what}");
    }
    // And the same as files, under the names of pictures: the file is no photo, whatever it is called.
    let dir = folder("photo-others");
    for (what, bytes) in table {
        for name in ["picture.png", "picture.JPG", "picture.tif", "picture"] {
            std::fs::write(dir.join(name), bytes).unwrap();
            assert_eq!(sniff(&dir.join(name)), None, "{what} called {name}");
        }
    }
}

#[test]
fn a_file_with_nothing_in_it_or_with_a_byte_of_it_is_no_kind_and_a_folder_and_a_file_that_is_gone_say_nothing() {
    let dir = folder("photo-empty");
    for (name, bytes) in [("empty.png", Vec::new()), ("one-byte.jpg", vec![0xFF]), ("one-zero.tif", vec![0]), ("two-letters.bmp", b"BM".to_vec())] {
        std::fs::write(dir.join(name), bytes).unwrap();
        assert_eq!(sniff(&dir.join(name)), None, "{name}");
    }
    assert_eq!(sniff(&dir), None, "a folder");
    assert_eq!(sniff(&dir.join("gone.png")), None, "a file that is not there");
}

#[test]
fn a_tiff_or_a_bmp_that_is_cut_short_is_refused_or_is_made_of_the_whole_picture_and_never_of_a_part_of_it() {
    let dir = folder("photo-cut");
    let points = |path: &Path| image::load_from_memory(&std::fs::read(path).unwrap()).unwrap().into_rgba8();
    for (kind, ending, whole, sign) in [(Kind::Tiff, "tif", picture(image::ImageFormat::Tiff, 8, 200), 4), (Kind::Bmp, "bmp", picture(image::ImageFormat::Bmp, 8, 200), 18)] {
        let given = dir.join(format!("whole.{ending}"));
        std::fs::write(&given, &whole).unwrap();
        assert_eq!(kind_of(&whole[..whole.len().min(HEAD)]), Some(kind));
        let made = make_with(&given, kind, &dir.join(format!("kept-whole-{ending}")), None, HEIC_WITHIN).unwrap_or_else(|why| panic!("{kind:?}: the whole file is made: {why:?}"));
        assert_eq!(sniff(&made), Some(Kind::Png), "{kind:?}");
        let of_the_whole = points(&made);
        for cut in [0, 1, 3, 4, 8, 17, 18, 30, whole.len() / 2, whole.len() - 1] {
            let path = dir.join(format!("cut-{cut}.{ending}"));
            std::fs::write(&path, &whole[..cut]).unwrap();
            // A file that is cut before its sign is told is no kind, and goes along as the file that it is: nothing is made of it. Past the sign it is told, and what is made of it is its whole picture
            // (where only what a decoder has no use for was cut) or nothing at all: a line says so, and nothing is kept.
            assert_eq!(sniff(&path).is_some(), cut >= sign, "{kind:?} cut at {cut} of {}", whole.len());
            if cut < sign {
                continue;
            }
            let kept = dir.join(format!("kept-{ending}-{cut}"));
            match make_with(&path, kind, &kept, None, HEIC_WITHIN) {
                Err(why) => {
                    assert_eq!(why, Why::Refused, "{kind:?} cut at {cut} of {}", whole.len());
                    assert!(names_in(&kept).is_empty(), "{kind:?} cut at {cut}: nothing was kept: {:?}", names_in(&kept));
                }
                Ok(made) => assert_eq!(points(&made), of_the_whole, "{kind:?} cut at {cut} of {}: a part of the picture is not what goes along", whole.len()),
            }
        }
    }
}

#[test]
fn a_file_that_changes_after_it_was_told_to_be_a_tiff_is_made_of_nothing_that_it_is_not_and_what_is_gone_is_refused() {
    let dir = folder("photo-changed");
    let kept = dir.join("kept");
    let path = dir.join("scan.tif");
    std::fs::write(&path, picture(image::ImageFormat::Tiff, 4, 10)).unwrap();
    assert_eq!(sniff(&path), Some(Kind::Tiff));
    for (what, change) in [("words are put in its place", b"the scan was taken away and this was put where it was".to_vec()), ("a BMP is put in its place", picture(image::ImageFormat::Bmp, 4, 10)), ("it is emptied", Vec::new())] {
        std::fs::write(&path, change).unwrap();
        assert_eq!(make_with(&path, Kind::Tiff, &kept, None, HEIC_WITHIN), Err(Why::Refused), "{what}");
    }
    std::fs::remove_file(&path).unwrap();
    assert_eq!(make_with(&path, Kind::Tiff, &kept, None, HEIC_WITHIN), Err(Why::Refused), "it is taken away");
    std::fs::create_dir(&path).unwrap();
    assert_eq!(make_with(&path, Kind::Tiff, &kept, None, HEIC_WITHIN), Err(Why::Refused), "a folder of its name is put in its place");
    assert!(names_in(&kept).is_empty(), "nothing was kept: {:?}", names_in(&kept));
    // A file that changes to another picture of the kind that it was told to be is made of what it is then.
    std::fs::remove_dir(&path).unwrap();
    std::fs::write(&path, picture(image::ImageFormat::Tiff, 4, 99)).unwrap();
    let made = make_with(&path, Kind::Tiff, &kept, None, HEIC_WITHIN).unwrap();
    assert_eq!(image::load_from_memory(&std::fs::read(made).unwrap()).unwrap().into_rgba8().get_pixel(0, 0).0[0], 99, "the picture that is there when it is made");
}

#[test]
fn the_letters_of_any_script_stay_in_the_name_of_what_is_made_and_it_is_read_back_by_the_name_that_it_is_given() {
    let (from, kept) = (folder("photo-letters"), folder("photo-letters-kept"));
    let long = format!("{}.bmp", "ж".repeat(100));
    let cases: [(String, String); 6] = [
        ("снимок 1.BMP".into(), "снимок_1-".into()),
        ("写真 2026.TIFF".into(), "写真_2026-".into()),
        ("Ünïcödé (1).bmp".into(), "Ünïcödé__1-".into()),
        ("صورة.bmp".into(), "صورة-".into()),
        ("😀.bmp".into(), "photo-".into()),
        (long, format!("{}-", "ж".repeat(40))),
    ];
    for (at, (name, starts)) in cases.iter().enumerate() {
        let (kind, format) = if name.to_lowercase().ends_with("tiff") { (Kind::Tiff, image::ImageFormat::Tiff) } else { (Kind::Bmp, image::ImageFormat::Bmp) };
        let path = from.join(name);
        std::fs::write(&path, picture(format, 2, at as u8)).unwrap();
        assert_eq!(sniff(&path), Some(kind), "{name}");
        let made = make_with(&path, kind, &kept, None, HEIC_WITHIN).unwrap_or_else(|why| panic!("{name}: {why:?}"));
        let called = made.file_name().and_then(|called| called.to_str()).unwrap_or_else(|| panic!("{name}: a name that is text: {made:?}"));
        assert!(called.starts_with(starts.as_str()) && called.ends_with(".png"), "{name} is made {called}");
        assert!(called.len() <= 255, "{name}: a name that any file system takes: {} bytes", called.len());
        assert_eq!(made.parent(), Some(kept.as_path()), "{name}");
        assert!(made.to_str().is_some(), "{name}: the path that a chip holds is text");
        assert_eq!(sniff(&made), Some(Kind::Png), "{name}");
        let now = image::load_from_memory(&std::fs::read(&made).unwrap()).unwrap().into_rgba8();
        assert_eq!((now.width(), now.get_pixel(0, 0).0[0]), (2, at as u8), "{name}: the picture of the file");
    }
}

#[test]
fn a_photo_of_the_one_name_in_two_folders_is_two_files_where_the_pictures_differ_and_one_where_they_are_the_same() {
    let kept = folder("photo-roots-kept");
    let roots: Vec<PathBuf> = ["a", "b", "c"].iter().map(|name| folder(&format!("photo-root-{name}"))).collect();
    let (red, blue) = (picture(image::ImageFormat::Bmp, 3, 250), picture(image::ImageFormat::Bmp, 3, 5));
    for (root, bytes) in roots.iter().zip([&red, &blue, &red]) {
        std::fs::write(root.join("photo.bmp"), bytes).unwrap();
    }
    let made: Vec<PathBuf> = roots.iter().map(|root| make_with(&root.join("photo.bmp"), Kind::Bmp, &kept, None, HEIC_WITHIN).unwrap()).collect();
    assert_ne!(made[0], made[1], "two pictures of one name are two files");
    assert_eq!(made[0], made[2], "one picture is one file, from whichever folder it came");
    let red_of = |path: &Path| image::load_from_memory(&std::fs::read(path).unwrap()).unwrap().into_rgba8().get_pixel(0, 0).0[0];
    assert_eq!((red_of(&made[0]), red_of(&made[1])), (250, 5), "each file is the picture of its own");
    assert_eq!(names_in(&kept).len(), 2, "two files were kept: {:?}", names_in(&kept));
}

#[test]
fn a_tiff_that_holds_several_pictures_is_not_made_one_of_them_and_a_tiff_of_one_picture_is() {
    let dir = folder("photo-sheets");
    let kept = dir.join("kept");
    let plain = |grey: u8| Directory { grey, ..Directory::default() };
    let several: [(&str, bool, Vec<Directory>); 4] = [
        ("three sheets of a scan", true, sheets(3)),
        ("two sheets, as the other end writes them", false, sheets(2)),
        ("a raw picture, whose first directory is a small copy that holds the picture", true, vec![Directory { kind: Some(1), holds_next: true, grey: 9, ..Directory::default() }, plain(200)]),
        ("a small copy and then the picture, in a line", false, vec![Directory { kind: Some(1), grey: 9, ..Directory::default() }, plain(200)]),
    ];
    for (what, little, directories) in several {
        let path = dir.join("scan.tif");
        std::fs::write(&path, tiff(little, &directories)).unwrap();
        assert_eq!(sniff(&path), Some(Kind::Tiff), "{what}");
        assert_eq!(make_with(&path, Kind::Tiff, &kept, None, HEIC_WITHIN), Err(Why::Several), "{what}: made of the first of them, and the others are gone");
        assert!(names_in(&kept).is_empty(), "{what}: nothing is kept: {:?}", names_in(&kept));
        assert_eq!(std::fs::read(&path).unwrap(), tiff(little, &directories), "{what}: the file is as it was");
    }
    // The ordinary ones are made, as they were: a picture of one directory, one that has a smaller copy of itself after it, one that has a mask, one that holds smaller copies of itself, a small copy that is
    // all there is of its picture.
    let copy = |grey: u8| Directory { kind: Some(1), grey, ..Directory::default() };
    let one: [(&str, bool, Vec<Directory>); 6] = [
        ("one picture", true, vec![plain(77)]),
        ("one picture, as the other end writes it", false, vec![plain(77)]),
        ("a picture and a smaller copy of it", true, vec![plain(77), copy(70)]),
        ("a picture and its mask", true, vec![plain(77), Directory { kind: Some(4), grey: 255, ..Directory::default() }]),
        ("a picture that holds a smaller copy of itself", false, vec![Directory { holds_next: true, grey: 77, ..Directory::default() }, copy(70)]),
        ("a small copy that is all there is of its picture", true, vec![copy(77)]),
    ];
    for (what, little, directories) in one {
        let path = dir.join("single.tif");
        std::fs::write(&path, tiff(little, &directories)).unwrap();
        let made = make_with(&path, Kind::Tiff, &kept, None, HEIC_WITHIN).unwrap_or_else(|why| panic!("{what}: {why:?}"));
        assert_eq!(image::load_from_memory(&std::fs::read(made).unwrap()).unwrap().into_luma8().get_pixel(0, 0).0, [77], "{what}: the point of the first");
    }
}

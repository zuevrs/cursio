//! A pick of photos from a Windows folder, as the field of a Thread takes it: each file is judged by what is in it, a file that needs no making goes as the very path that was picked, what is made of a photo
//! is kept once and is named for it, the files that are no pictures an agent can be given go as the files that they are, a file that is taken away or replaced before it is made is refused in a line,
//! and what the message carries is what the chips hold, in their order and each once. No agent runs: what is said to it is what the window tells (`said_so`), and nothing is sent.

use super::send_flip::pressed;
use super::*;
use crate::chat_ui::picture_files::{Kind, sniff};
use crate::testkit::tiff_pages::{Directory, sheets, tiff};

/// What the Thread has said as notes, in order.
fn notes(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        terminal
            .read(cx)
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Note { text, .. } => Some(text.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// A picture of one point, written as `format` writes it.
fn one_point(format: image::ImageFormat) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(1, 1, image::Rgba([200, 30, 90, 255])).write_to(&mut std::io::Cursor::new(&mut bytes), format).unwrap();
    bytes
}

/// The first bytes of a JPEG, and as much of the rest as a test needs: what is looked at is the head.
fn jpeg_head() -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0];
    bytes.extend([0u8; 40]);
    bytes
}

/// The files of a folder as the picker gives them: a path for each, written with its bytes.
fn given(dir: &Path, files: &[(&str, Vec<u8>)]) -> Vec<PathBuf> {
    files
        .iter()
        .map(|(name, bytes)| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        })
        .collect()
}

/// The files are picked, and what is made of them is made off the window's thread and goes along when it is done.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, files: &[PathBuf]) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(files, cx))).unwrap();
    cx.run_until_parked();
}

/// The files that stand in the field, as the paths that go with the message.
fn chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).attached())
}

/// The chip of the photo that was made of the file `name` of the folder of the pictures that were pasted: the one whose name begins with `stem`.
fn made_of<'a>(chips: &'a [String], stem: &str) -> &'a str {
    chips.iter().find(|chip| Path::new(chip).file_name().is_some_and(|called| called.to_string_lossy().starts_with(stem))).unwrap_or_else(|| panic!("a chip that begins with {stem}: {chips:?}"))
}

fn said_not_attached(told: &[String]) -> Vec<&String> {
    told.iter().filter(|note| note.contains("was not attached")).collect()
}

#[gpui_kit::test]
fn a_pick_of_photos_goes_along_each_by_what_is_in_it_and_a_file_that_needs_no_making_goes_as_the_path_that_was_picked(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-picked");
    let (png, jpeg) = (one_point(image::ImageFormat::Png), jpeg_head());
    let files: [(&str, Vec<u8>); 7] = [
        ("IMG_0001.JPG", jpeg.clone()),
        ("Screenshot 2026-12-16 070000.png", png.clone()),
        ("снимок.jpeg", jpeg.clone()),
        ("scan 1.TIF", one_point(image::ImageFormat::Tiff)),
        ("Paint drawing.BMP", one_point(image::ImageFormat::Bmp)),
        // A JPEG that is called a PNG, and a PNG that is called nothing.
        ("holiday.png", jpeg.clone()),
        ("photo", png.clone()),
    ];
    let paths = given(&dir, &files);
    pick(cx, handle, &view, &paths);
    let chips = chips(cx, &view);
    assert_eq!(chips.len(), 7, "one chip for each file of the pick: {chips:?}");
    for name in ["IMG_0001.JPG", "Screenshot 2026-12-16 070000.png", "снимок.jpeg"] {
        assert!(chips.contains(&dir.join(name).to_string_lossy().into_owned()), "{name} goes as the very file that was picked: {chips:?}");
    }
    let kept = crate::chat_ui::pasted_dir();
    for (stem, ending, kind) in [("scan_1-", "png", Kind::Png), ("Paint_drawing-", "png", Kind::Png), ("holiday-", "jpg", Kind::Jpeg), ("photo-", "png", Kind::Png)] {
        let made = Path::new(made_of(&chips, stem));
        assert_eq!(made.parent(), Some(kept.as_path()), "{stem}: it is kept with the pictures that were pasted");
        assert_eq!(made.extension().and_then(|ending| ending.to_str()), Some(ending), "{stem}");
        assert_eq!(sniff(made), Some(kind), "{stem}: it is the kind that its name says");
        assert!(!paths.iter().any(|path| path == made), "{stem}: and it is not the file that was picked");
    }
    for ((name, bytes), path) in files.iter().zip(&paths) {
        assert_eq!(&std::fs::read(path).unwrap(), bytes, "{name}: the file that was picked is left as it was");
    }
    assert!(said_not_attached(&notes(cx, &terminal)).is_empty(), "nothing was refused: {:?}", notes(cx, &terminal));
}

#[gpui_kit::test]
fn the_files_that_go_as_they_are_and_the_pictures_that_are_made_each_keep_the_order_of_the_pick_and_every_file_is_one_chip(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-order");
    let paths = given(
        &dir,
        &[
            ("a first.tif", one_point(image::ImageFormat::Tiff)),
            ("b second.png", one_point(image::ImageFormat::Png)),
            ("c third.bmp", one_point(image::ImageFormat::Bmp)),
            ("d fourth.jpg", jpeg_head()),
            ("e fifth.TIFF", one_point(image::ImageFormat::Tiff)),
            ("f sixth.gif", b"GIF89a\x01\0\x01\0\0\0\0;".to_vec()),
        ],
    );
    pick(cx, handle, &view, &paths);
    let chips = chips(cx, &view);
    assert_eq!(chips.len(), 6, "{chips:?}");
    let picked: Vec<String> = paths.iter().map(|path| path.to_string_lossy().into_owned()).collect();
    let as_they_are: Vec<&String> = chips.iter().filter(|chip| picked.contains(chip)).collect();
    assert_eq!(as_they_are, [&picked[1], &picked[3], &picked[5]], "the files that need no making: in the order of the pick");
    let made: Vec<String> = chips.iter().filter(|chip| !picked.contains(chip)).map(|chip| Path::new(chip).file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(made.len(), 3, "{chips:?}");
    for (name, stem) in made.iter().zip(["a_first-", "c_third-", "e_fifth-"]) {
        assert!(name.starts_with(stem), "the pictures that were made: in the order of the pick: {made:?}");
    }
}

#[gpui_kit::test]
fn files_that_are_no_photos_and_pictures_that_no_agent_can_be_made_to_take_go_as_the_files_that_they_are(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-others");
    let files: [(&str, Vec<u8>); 8] = [
        ("notes.txt", b"a few words\n".to_vec()),
        ("report.pdf", b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec()),
        ("archive.zip", b"PK\x03\x04\x14\0\x06\0".to_vec()),
        ("icon.ico", b"\0\0\x01\0\x01\0\x10\x10\0\0\x01\0\x20\0\x68\x04\0\0".to_vec()),
        ("logo.svg", b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"/>".to_vec()),
        ("holiday.avif", b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf".to_vec()),
        ("scan.jxr", b"II\xBC\x01\x08\0\0\0\x10\0\0\0".to_vec()),
        ("empty.png", Vec::new()),
    ];
    let paths = given(&dir, &files);
    pick(cx, handle, &view, &paths);
    let expected: Vec<String> = paths.iter().map(|path| path.to_string_lossy().into_owned()).collect();
    assert_eq!(chips(cx, &view), expected, "every file goes as the file that it is, in the order of the pick");
    let kept = crate::chat_ui::pasted_dir();
    assert!(expected.iter().all(|chip| !Path::new(chip).starts_with(&kept)), "nothing was made of any of them");
    assert!(said_not_attached(&notes(cx, &terminal)).is_empty(), "and none was refused: {:?}", notes(cx, &terminal));
    for ((name, bytes), path) in files.iter().zip(&paths) {
        assert_eq!(&std::fs::read(path).unwrap(), bytes, "{name}: left as it was");
    }
}

#[gpui_kit::test]
fn a_tiff_of_several_sheets_goes_along_as_the_file_that_it_is_and_a_tiff_of_one_picture_is_made_a_png(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-sheets");
    let (scan, single, plain) = (dir.join("Scan of 3 sheets.TIF"), dir.join("single.tif"), dir.join("plain.jpg"));
    std::fs::write(&scan, tiff(true, &sheets(3))).unwrap();
    std::fs::write(&single, tiff(false, &[Directory { grey: 77, ..Directory::default() }])).unwrap();
    std::fs::write(&plain, jpeg_head()).unwrap();
    pick(cx, handle, &view, &[scan.clone(), single.clone(), plain.clone()]);
    let held = chips(cx, &view);
    assert_eq!(held.len(), 3, "{held:?}");
    assert!(held.contains(&scan.to_string_lossy().into_owned()), "the scan goes as the very file that was picked, with every sheet of it: {held:?}");
    assert!(held.contains(&plain.to_string_lossy().into_owned()), "{held:?}");
    let made = Path::new(made_of(&held, "single-"));
    assert_eq!(sniff(made), Some(Kind::Png), "a TIFF of one picture is made a PNG, as it was");
    assert!(!held.iter().any(|chip| Path::new(chip).file_name().is_some_and(|called| called.to_string_lossy().starts_with("Scan_of_3_sheets-"))), "no sheet of the scan was made a picture of its own: {held:?}");
    assert!(said_not_attached(&notes(cx, &terminal)).is_empty(), "and nothing was refused: {:?}", notes(cx, &terminal));
    // Picked again, it is the one chip that it was.
    pick(cx, handle, &view, std::slice::from_ref(&scan));
    assert_eq!(chips(cx, &view), held, "once");
}

#[gpui_kit::test]
fn a_photo_that_is_taken_away_or_replaced_after_it_was_picked_and_before_it_is_made_is_refused_in_a_line_and_the_rest_of_the_pick_goes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-vanish");
    let paths = given(
        &dir,
        &[("gone.tif", one_point(image::ImageFormat::Tiff)), ("swapped.bmp", one_point(image::ImageFormat::Bmp)), ("fine.tif", one_point(image::ImageFormat::Tiff)), ("plain.jpg", jpeg_head())],
    );
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&paths, cx))).unwrap();
    // The pick is told of, and what is to be made of it is not made yet: the files change under it.
    std::fs::remove_file(&paths[0]).unwrap();
    std::fs::write(&paths[1], b"words where a picture was").unwrap();
    cx.run_until_parked();
    let chips = chips(cx, &view);
    assert_eq!(chips.len(), 2, "the photo that is there and the file that needs no making: {chips:?}");
    assert!(chips.contains(&paths[3].to_string_lossy().into_owned()), "{chips:?}");
    assert!(Path::new(made_of(&chips, "fine-")).is_file(), "{chips:?}");
    let told = notes(cx, &terminal);
    for name in ["gone.tif", "swapped.bmp"] {
        assert!(told.iter().any(|note| note.contains(name) && note.contains("was not attached")), "{name} is named, and said not to be attached: {told:?}");
    }
    assert_eq!(said_not_attached(&told).len(), 2, "a line for each, and no more: {told:?}");
    assert!(told.iter().all(|note| !note.contains("Err(") && !note.contains("Refused") && !note.contains("os error")), "in the Thread's words: {told:?}");
    assert_eq!(std::fs::read(&paths[1]).unwrap(), b"words where a picture was", "what was put in its place is left as it is");
}

#[gpui_kit::test]
fn a_pick_that_holds_a_file_twice_or_one_that_is_picked_again_goes_along_once_and_the_message_carries_what_the_chips_hold_in_their_order(cx: &mut TestAppContext) {
    let idle = vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle);
    let dir = crate::testkit::scratch::fresh("photos-outbound");
    let paths = given(&dir, &[("a.jpg", jpeg_head()), ("notes.txt", b"a few words\n".to_vec()), ("b.png", one_point(image::ImageFormat::Png)), ("c.pdf", b"%PDF-1.7\n".to_vec())]);
    // A pick that has the first and the second twice, and then the first three picked again.
    pick(cx, handle, &view, &[paths[0].clone(), paths[1].clone(), paths[0].clone(), paths[2].clone(), paths[1].clone()]);
    pick(cx, handle, &view, &paths[..3]);
    pick(cx, handle, &view, &paths[3..]);
    let held = chips(cx, &view);
    let expected: Vec<String> = paths.iter().map(|path| path.to_string_lossy().into_owned()).collect();
    assert_eq!(held, expected, "each file is one chip, in the order that it came to the field");
    let told = pressed(cx, handle, &view, "compare these", &[], "enter");
    assert_eq!(told, vec![chat::Input::Say { text: "compare these".into(), files: held.clone() }], "one message, with the files of the chips, in their order");
    assert!(held.iter().all(|file| Path::new(file).is_file()), "and every one of them is a file that is there");
}

#[gpui_kit::test]
fn photos_of_one_name_from_three_folders_are_a_chip_for_each_picture_and_one_chip_for_the_picture_that_is_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let tiff_of = |red: u8| {
        let mut bytes = Vec::new();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([red, 20, 40, 255])).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Tiff).unwrap();
        bytes
    };
    // The same name in three folders of this run's own: a red picture, a picture of another red, and the first again.
    let reds = [250u8, 5, 250];
    let paths: Vec<PathBuf> = ["first", "second", "third"]
        .iter()
        .zip(reds)
        .map(|(name, red)| {
            let path = crate::testkit::scratch::fresh(&format!("photos-one-name-{name}")).join("Photo 1.TIF");
            std::fs::write(&path, tiff_of(red)).unwrap();
            path
        })
        .collect();
    pick(cx, handle, &view, &paths);
    let held = chips(cx, &view);
    assert_eq!(held.len(), 2, "two pictures, and the third is the first again: {held:?}");
    assert!(held.iter().all(|chip| Path::new(chip).file_name().is_some_and(|called| called.to_string_lossy().starts_with("Photo_1-"))), "{held:?}");
    let red_of = |chip: &String| image::open(chip).unwrap().into_rgba8().get_pixel(0, 0).0[0];
    assert_eq!(held.iter().map(red_of).collect::<Vec<u8>>(), [250, 5], "each chip is the picture of its own, in the order of the pick");
    for (path, red) in paths.iter().zip(reds) {
        assert_eq!(std::fs::read(path).unwrap(), tiff_of(red), "the file that was picked is left as it was");
    }
}

/// Where this system has no tool that makes a JPEG of a HEIC (a Windows has none that is a program; the tool of a Mac is run for real by nothing here), a photo of a phone is no picture that any agent can be given.
#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
fn a_heic_where_there_is_no_tool_to_read_it_is_said_not_to_be_attached_by_the_name_of_the_agent_and_the_rest_of_the_pick_goes(cx: &mut TestAppContext) {
    let hello = vec![Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, hello);
    let dir = crate::testkit::scratch::fresh("photos-heic");
    let heic = b"\0\0\0\x18ftypheic\0\0\0\0mif1heic".to_vec();
    let paths = given(&dir, &[("IMG_0042.HEIC", heic.clone()), ("IMG_0043.jpg", jpeg_head()), ("IMG_0044.heif", heic.clone())]);
    pick(cx, handle, &view, &paths);
    assert_eq!(chips(cx, &view), [paths[1].to_string_lossy().into_owned()], "only the JPEG goes, as the file that was picked");
    let told = notes(cx, &terminal);
    let lines = said_not_attached(&told);
    assert_eq!(lines.len(), 2, "a line for each of the two, and no more: {told:?}");
    for (line, name) in lines.iter().zip(["IMG_0042.HEIC", "IMG_0044.heif"]) {
        assert!(line.contains(name) && line.contains("Codex cannot read this kind of picture"), "{name}: {told:?}");
    }
    for path in [&paths[0], &paths[2]] {
        assert_eq!(std::fs::read(path).unwrap(), heic, "the file that was picked is left as it was");
    }
}

/// The file held open so that no other program can open it, as one is while another program saves it, until the handle is dropped: any other open is `ERROR_SHARING_VIOLATION`, and the size can still be asked.
#[cfg(windows)]
fn held(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new().read(true).share_mode(0).open(path).expect("the first open is the holder's")
}

#[cfg(windows)]
#[gpui_kit::test]
fn photos_that_another_program_holds_open_when_they_are_picked_are_each_said_not_to_be_attached_and_they_go_when_they_are_picked_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-held");
    let paths = given(&dir, &[("held.jpg", jpeg_head()), ("fine.png", one_point(image::ImageFormat::Png)), ("held scan.tif", one_point(image::ImageFormat::Tiff))]);
    let holders = [held(&paths[0]), held(&paths[2])];
    pick(cx, handle, &view, &paths);
    assert_eq!(chips(cx, &view), [paths[1].to_string_lossy().into_owned()], "only the picture that nothing holds goes");
    let told = notes(cx, &terminal);
    let lines = said_not_attached(&told);
    assert_eq!(lines.len(), 2, "a line for each, and no more: {told:?}");
    for (line, name) in lines.iter().zip(["held.jpg", "held scan.tif"]) {
        assert!(line.contains(name) && line.contains("another program is using it"), "{name}: {told:?}");
    }
    // Let go, and the same pick takes them: a file that was refused is not remembered as one that is attached or is being made.
    drop(holders);
    pick(cx, handle, &view, &paths);
    let now = chips(cx, &view);
    assert_eq!(now.len(), 3, "{now:?}");
    assert!(now.contains(&paths[0].to_string_lossy().into_owned()) && now.contains(&paths[1].to_string_lossy().into_owned()), "{now:?}");
    assert_eq!(sniff(Path::new(made_of(&now, "held_scan-"))), Some(Kind::Png), "{now:?}");
    assert_eq!(said_not_attached(&notes(cx, &terminal)).len(), 2, "and nothing more is said");
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_photo_that_another_program_takes_hold_of_after_it_was_picked_and_before_it_is_made_is_refused_in_a_line_and_is_made_when_it_is_picked_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-taken-hold-of");
    let paths = given(&dir, &[("saving.tif", one_point(image::ImageFormat::Tiff)), ("fine.bmp", one_point(image::ImageFormat::Bmp))]);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&paths, cx))).unwrap();
    // The pick is told of and nothing is made yet: another program opens the first, and lets nobody else.
    let holder = held(&paths[0]);
    cx.run_until_parked();
    let first = chips(cx, &view);
    assert_eq!(first.len(), 1, "the photo that is free: {first:?}");
    assert!(Path::new(made_of(&first, "fine-")).is_file(), "{first:?}");
    let told = notes(cx, &terminal);
    let lines = said_not_attached(&told);
    assert!(lines.len() == 1 && lines[0].contains("saving.tif"), "one line, that names the photo: {told:?}");
    assert!(told.iter().all(|note| !note.contains("Err(") && !note.contains("os error")), "in the Thread's words: {told:?}");
    drop(holder);
    pick(cx, handle, &view, &paths[..1]);
    let now = chips(cx, &view);
    assert_eq!(now.len(), 2, "{now:?}");
    assert_eq!(sniff(Path::new(made_of(&now, "saving-"))), Some(Kind::Png), "{now:?}");
    assert_eq!(std::fs::read(&paths[0]).unwrap(), one_point(image::ImageFormat::Tiff), "the photo that was held is as it was");
}

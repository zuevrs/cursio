//! A photo that is dropped, picked or copied as a FILE goes to the agent as a picture it can read (`picture_files.rs`, `ChatView::attach`): it is judged by what is in it as well as by its ending; a
//! TIFF or a BMP is made a PNG that is kept once; a picture that has the name of another kind goes under its own; and a file that says it is a picture and cannot be read as one is refused in one
//! plain line, and nothing of it goes along. No agent runs, and the system's own tool for a HEIC is not asked: a file that says it is a TIFF is what the refusal here is made of.

use super::*;

/// What the Thread has said as quiet or red notes, in order.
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

fn drop_files(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, files: &[PathBuf]) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(files, cx))).unwrap();
    // What is made is made off the window's thread, and goes along when it is done.
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_tiff_that_is_dropped_goes_along_as_a_png_that_is_kept_once_and_the_file_itself_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-tiff");
    let photo = dir.join("IMG_0001.tiff");
    let bytes = one_point(image::ImageFormat::Tiff);
    std::fs::write(&photo, &bytes).unwrap();
    drop_files(cx, handle, &view, std::slice::from_ref(&photo));
    let attached = cx.update(|cx| view.read(cx).attached());
    assert_eq!(attached.len(), 1, "one file goes along, and it is not the TIFF: {attached:?}");
    assert!(attached[0].ends_with(".png") && attached[0] != photo.to_string_lossy(), "{attached:?}");
    assert!(std::fs::read(&attached[0]).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"), "what goes along is a PNG");
    assert!(attached[0].contains("IMG_0001"), "and it is named for the photo, so that a chip says which one it is: {attached:?}");
    assert_eq!(std::fs::read(&photo).unwrap(), bytes, "the photo that was dropped is left as it was");
    assert!(notes(cx, &terminal).iter().all(|note| !note.contains("was not attached")), "nothing was refused: {:?}", notes(cx, &terminal));
    // The same photo dropped again is the one file that was kept, and goes along once.
    drop_files(cx, handle, &view, std::slice::from_ref(&photo));
    assert_eq!(cx.update(|cx| view.read(cx).attached()), attached, "once");
}

#[gpui_kit::test]
fn a_picture_that_has_the_name_of_another_kind_goes_along_under_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-misnamed");
    // The first bytes of a JPEG, in a file that is called a PNG: an agent that is told `image/png` of it would be told the wrong kind.
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0];
    jpeg.extend([0u8; 40]);
    let photo = dir.join("holiday.png");
    std::fs::write(&photo, &jpeg).unwrap();
    // A file that is called a PNG and is no picture at all is no picture: it goes along as the file that it is.
    let words = dir.join("notes.png");
    std::fs::write(&words, b"just some words").unwrap();
    drop_files(cx, handle, &view, &[photo.clone(), words.clone()]);
    let attached = cx.update(|cx| view.read(cx).attached());
    assert_eq!(attached.len(), 2, "{attached:?}");
    assert!(attached.iter().any(|path| path.ends_with(".jpg") && std::fs::read(path).unwrap() == jpeg), "the picture goes under the name of its own kind: {attached:?}");
    assert!(attached.contains(&words.to_string_lossy().to_string()), "and the file that is no picture goes as it was: {attached:?}");
}

#[gpui_kit::test]
fn a_file_that_says_it_is_a_tiff_and_cannot_be_read_as_one_is_refused_in_one_line_and_nothing_goes_along(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-hostile");
    let broken = dir.join("scan.tif");
    std::fs::write(&broken, b"II*\0\x08\0\0\0 and no picture").unwrap();
    drop_files(cx, handle, &view, std::slice::from_ref(&broken));
    assert!(cx.update(|cx| view.read(cx).attached()).is_empty(), "nothing of it goes along");
    let told = notes(cx, &terminal);
    assert!(told.iter().any(|note| note.contains("scan.tif") && note.contains("was not attached")), "the file is named, and said not to be attached: {told:?}");
    assert!(told.iter().all(|note| !note.contains("Err(") && !note.contains("Refused") && !note.contains("os error")), "in the Thread's words: {told:?}");
}

#[gpui_kit::test]
fn a_tiff_that_is_made_after_its_message_went_is_not_put_on_the_next_one_and_is_told(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("photos-late");
    let (late, next) = (dir.join("late.tiff"), dir.join("next.tiff"));
    std::fs::write(&late, one_point(image::ImageFormat::Tiff)).unwrap();
    let mut other = Vec::new();
    image::RgbaImage::from_pixel(1, 1, image::Rgba([10, 120, 200, 255])).write_to(&mut std::io::Cursor::new(&mut other), image::ImageFormat::Tiff).unwrap();
    std::fs::write(&next, &other).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&late), cx);
            // The message goes (or the draft is put aside) while the first picture is being made: what is in the field from here on is another draft, and it asks for its own.
            view.clear_field(window, cx);
            view.attach(std::slice::from_ref(&next), cx);
        })
    })
    .unwrap();
    // What is made is made off the window's thread, and is put on the draft that asked for it when it is done.
    cx.run_until_parked();
    let attached = cx.update(|cx| view.read(cx).attached());
    assert_eq!(attached.len(), 1, "only the picture that the draft in the field asked for goes along: {attached:?}");
    assert!(attached[0].contains("next"), "{attached:?}");
    let told = notes(cx, &terminal);
    assert!(told.iter().any(|note| note.contains("late.tiff") && note.contains("was not attached")), "the picture of the draft that went is told by name, and not lost without a word: {told:?}");
    assert!(told.iter().all(|note| !note.contains("next.tiff")), "and the one that was asked for in this draft is not: {told:?}");
}

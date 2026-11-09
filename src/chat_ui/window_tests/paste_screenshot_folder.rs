//! The clipboard pin of the owner's A579 message (2026-11-05 19:42, `fix208_thread_send_to_top`, item 6; the rule it pins is `fix205_thread_paste_picture`'s,
//! `chat_ui/paste_files.rs`, and its other cases are `paste_picture_file.rs`): a screenshot's file that was copied out of a folder called `Copied Screenshots`, under
//! the name that macOS gives it (words that are not English, spaces and dots in it), with no words beside it on the clipboard, is a chip over the field when it is pasted
//! and not one word of its path is in the field. A file that the Finder leaves has its name beside it as words; this one has not, and that is the case that a paste of
//! "a file of the clipboard" has to tell from a paste of a path that a person typed.

use super::*;
use crate::testkit::chords;

/// The smallest picture there is: a 1 x 1 PNG, so that a chip that is drawn for it has a picture to draw.
const PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
    0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
    0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// The name that macOS gives a screenshot in a Russian system, and the folder that the screenshots that were copied out of the corner thumbnail are kept in.
const FOLDER: &str = "Copied Screenshots";
const NAME: &str = "Снимок экрана 2026-11-05 at 19.42.38.png";

#[gpui_kit::test]
fn a_screenshot_copied_out_of_the_copied_screenshots_folder_is_a_chip_and_none_of_its_path_is_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let folder = crate::testkit::scratch::fresh("paste-screenshot-folder").join(FOLDER);
    std::fs::create_dir_all(&folder).unwrap();
    let picture = folder.join(NAME);
    std::fs::write(&picture, PNG).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        // What is on the clipboard: the file, and nothing beside it (no name as words, no bytes of the picture).
        cx.write_to_clipboard(ClipboardItem { entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths(vec![picture.clone()].into()))] });
        window.press(&chords::secondary("v"), cx);
        let field = view.read(cx);
        assert_eq!(field.attached(), [picture.to_string_lossy().into_owned()], "the screenshot's own file goes along with the message, as a dropped one does");
        let words = field.draft(cx);
        assert!(words.is_empty(), "no word of its path is in the field: {words:?}");
        for part in [FOLDER, NAME, "Снимок", "19.42.38"] {
            assert!(!words.contains(part), "{part:?} is in the field: {words:?}");
        }
        let drawn = super::composer_and_bar::frames_of(window, cx);
        assert!(drawn.contains_key("chat-file-0"), "the screenshot is a chip over the field: {:?}", drawn.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

//! A picture that is copied and is over the most that goes with a message is weighed before it is copied, hashed and written to the disk to be refused after: the paste says why in a few
//! words and nothing is kept. No agent runs.

use super::*;
use crate::testkit::chords;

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

/// How many files the folder of the pasted pictures has now.
fn pasted_files() -> usize {
    std::fs::read_dir(pasted_dir()).map(|entries| entries.flatten().count()).unwrap_or(0)
}

#[gpui_kit::test]
fn a_picture_over_the_most_is_weighed_before_it_is_written_and_refused_in_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let before = pasted_files();
    let too_big = vec![0u8; chat::MOST_FILE as usize + 1];
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(ClipboardItem::new_image(&gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, too_big)));
        window.press(&chords::secondary("v"), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).attached()).is_empty(), "a picture that is too large goes along with nothing");
    assert_eq!(pasted_files(), before, "and nothing of it was written to the disk to be refused after");
    let told = notes(cx, &terminal);
    assert!(told.iter().any(|note| note.contains("Pasted image") && note.contains("is larger than 50 MB") && note.contains("was not attached")), "the paste says why in a few words: {told:?}");
}

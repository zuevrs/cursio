//! The pencil on the thumbnail of a picture that goes along with what is being written (b3284, Cursor's drawing on an attached picture): it asks the window to
//! open the sheet of that picture for drawing (`ChatEvent::MarkUp`), and the copy that the sheet makes takes the picture's place among the files, where it stood.
//! The sheet's own part is `picture_viewer_sheet/marking.rs`. No agent runs: the pictures are files of this run's own.
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// A picture of this run's own, 8 by 8 pixels, a real PNG.
fn a_png(name: &str) -> PathBuf {
    let path = a_file(name);
    let pixels: Vec<u8> = (0..64).flat_map(|at| [at as u8 * 3, 40, 90, 255]).collect();
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(8, 8, 6, &pixels).unwrap()).unwrap();
    path
}

fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// What the window is asked to open for drawing: the paths that the pencils named, in order.
fn asked_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<PathBuf>>>, impl Sized + use<>) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::MarkUp(path) = event {
                kept.borrow_mut().push(path.clone());
            }
        })
    });
    (asked, listening)
}

#[gpui_kit::test]
fn the_pencil_of_a_thumbnail_asks_for_that_picture_and_no_file_or_gone_picture_is_asked_for(cx: &mut TestAppContext) {
    let (a, notes, b) = (a_png("mark-a.png"), a_file("mark-notes.txt"), a_png("mark-b.png"));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let (asked, _listening) = asked_of(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.attach(&[a.clone(), notes.clone(), b.clone()], cx));
        let boxes = frames_of(window, cx);
        // Each picture has a pencil. A file has none: it is a card, and nothing is drawn on it.
        assert!(boxes.contains_key("chat-file-0-mark") && boxes.contains_key("chat-file-2-mark"), "{:?}", names_with(&boxes, "chat-file"));
        assert!(!boxes.contains_key("chat-file-1-mark"), "{:?}", names_with(&boxes, "chat-file"));
        // A press on the pencil asks for that picture, and takes nothing off.
        click_named(window, cx, "chat-file-2-mark");
        click_named(window, cx, "chat-file-0-mark");
        assert_eq!(view.read(cx).attached().len(), 3);
    })
    .unwrap();
    assert_eq!(*asked.borrow(), vec![b.clone(), a.clone()], "each press asked for the picture whose pencil it was");
    // A picture that is not among the files is not asked for.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.mark_up("/nowhere/else.png", cx))).unwrap();
    assert_eq!(asked.borrow().len(), 2);
}

#[gpui_kit::test]
fn the_copy_with_the_marks_takes_the_place_of_the_picture_and_the_picture_s_own_file_is_left_as_it_was(cx: &mut TestAppContext) {
    let (a, notes, b, copy) = (a_png("copy-a.png"), a_file("copy-notes.txt"), a_png("copy-b.png"), a_png("copy-marked.png"));
    let original = std::fs::read(&b).unwrap();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.attach(&[a.clone(), notes.clone(), b.clone()], cx);
            view.replace_attached(&text_of(&b), &copy, cx);
        });
        assert_eq!(view.read(cx).attached(), [text_of(&a), text_of(&notes), text_of(&copy)], "the copy stands where the picture stood, and the others keep their places");
        // The picture that was drawn on is no longer among the files, so a second copy of it takes no place.
        view.update(cx, |view, cx| view.replace_attached(&text_of(&b), &a, cx));
        assert_eq!(view.read(cx).attached(), [text_of(&a), text_of(&notes), text_of(&copy)], "a picture that was taken off is not put back");
        // A copy that is not a file leaves the files as they are.
        view.update(cx, |view, cx| view.replace_attached(&text_of(&a), &PathBuf::from("/nowhere/else.png"), cx));
        assert_eq!(view.read(cx).attached().len(), 3);
        // A copy that is among the files already (the same marks twice make the one file) leaves one of it.
        view.update(cx, |view, cx| view.replace_attached(&text_of(&a), &copy, cx));
        assert_eq!(view.read(cx).attached(), [text_of(&notes), text_of(&copy)]);
    })
    .unwrap();
    assert_eq!(std::fs::read(&b).unwrap(), original, "the picture that was drawn on was never written to");
}

//! The sheet of a picture for drawing on it (b3284, Cursor's drawing on an attached picture): a drag lays a pen mark on the picture and does not pan it, a press beside the
//! picture draws nothing, Undo (the key and the button) and Clear take marks back, Escape leaves with nothing, and Done keeps a copy of the picture with the marks burnt into
//! it and tells the window where it is, while the picture's own file is never written to. No agent runs: the pictures are files of this run's own.

use super::*;
use crate::chat_ui::Marked;
use std::cell::RefCell;

// Undo with Control and Z on a PC, where the Windows key is not the Command key.
mod pc_undo;

/// A window with the sheet of a picture for drawing, its picture read, the keyboard on it.
fn marking_window(cx: &mut TestAppContext, picture: ThreadPicture, size: (f32, f32)) -> (WindowGuard, AnyWindowHandle, Entity<PictureViewer>) {
    let guard = crate::probe::lock_window();
    cx.update(gpui_kit::init);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|cx| PictureViewer::for_marking(picture, Theme::new(Appearance::Dark), None, cx))).expect("a window")
    });
    size_to(cx, handle, size.0, size.1);
    for _ in 0..20 {
        cx.run_until_parked();
        settle(cx, handle);
        if !said(cx, &view).contains("reading") {
            break;
        }
    }
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_keyboard(window, cx))).unwrap();
    settle(cx, handle);
    (guard, handle, view)
}

/// A press and a let-go at the middle of the control that a script knows by `name`.
pub(super) fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let found = boxes(cx, handle);
    let at = found.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn: {:?}", found.keys().collect::<Vec<_>>()));
    let middle = (at.0 + at.2 / 2.0, at.1 + at.3 / 2.0);
    down(cx, handle, middle, 1);
    up(cx, handle, middle);
}

/// How many strokes the sheet says it holds.
fn marks_of(cx: &mut TestAppContext, view: &Entity<PictureViewer>) -> usize {
    let words = said(cx, view);
    let after = words.split("picture viewer marks: ").nth(1).unwrap_or_else(|| panic!("a sheet for drawing says so: {words:?}"));
    after.split(' ').next().and_then(|number| number.parse().ok()).unwrap_or_else(|| panic!("no count in {words:?}"))
}

/// A stroke by the hand: down at `from`, along to `through`, and up at `to`.
fn stroke(cx: &mut TestAppContext, handle: AnyWindowHandle, from: (f32, f32), through: (f32, f32), to: (f32, f32)) {
    down(cx, handle, from, 1);
    drag_to(cx, handle, through);
    drag_to(cx, handle, to);
    up(cx, handle, to);
}

#[gpui_kit::test]
fn a_drag_lays_a_mark_and_pans_nothing_a_press_beside_the_picture_draws_nothing_and_undo_and_clear_take_marks_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("mark-drag.png", 1600, 1000);
    let (_guard, handle, view) = marking_window(cx, picture_of(&path), (800.0, 500.0));
    assert_eq!(marks_of(cx, &view), 0, "nothing is drawn yet");
    let (x, y) = middle_of_area(cx, handle);
    stroke(cx, handle, (x, y), (x + 60.0, y), (x + 60.0, y + 40.0));
    let drawn = said(cx, &view);
    assert_eq!(marks_of(cx, &view), 1, "{drawn:?}");
    assert_eq!(shift_of(&drawn), (0.0, 0.0), "the drag drew and did not pan: {drawn:?}");
    stroke(cx, handle, (x - 50.0, y - 30.0), (x - 80.0, y - 30.0), (x - 90.0, y - 10.0));
    assert_eq!(marks_of(cx, &view), 2);
    // A double click draws a dot, and does not fit the picture as it does on a sheet for looking.
    down(cx, handle, (x + 100.0, y - 60.0), 2);
    up(cx, handle, (x + 100.0, y - 60.0));
    assert_eq!(marks_of(cx, &view), 3, "a click is a dot");
    // The wheel still zooms, so that a small thing can be marked from near, and a mark made then is where it was put on the picture.
    wheel(cx, handle, (x, y), 120.0);
    assert!(said(cx, &view).contains("zoomed"), "{:?}", said(cx, &view));
    stroke(cx, handle, (x + 10.0, y + 10.0), (x + 40.0, y + 10.0), (x + 40.0, y + 30.0));
    assert_eq!(marks_of(cx, &view), 4);
    // Command and Z take the last stroke back; so does the button of the bar; Clear takes the rest.
    key(cx, handle, "cmd-z");
    assert_eq!(marks_of(cx, &view), 3);
    press_named(cx, handle, "viewer-mark-undo");
    assert_eq!(marks_of(cx, &view), 2);
    press_named(cx, handle, "viewer-mark-clear");
    assert_eq!(marks_of(cx, &view), 0);
    // A press where there is no picture (the dark beside it) draws nothing.
    key(cx, handle, "0");
    // MENDED to the new fact (b3409): the picture glides back to the fit in 150 ms, and the dark beside it is there when the glide is over.
    super::glide::later(cx, handle, &view, 200);
    let area = boxes(cx, handle)["viewer-picture"];
    down(cx, handle, (area.0 + 8.0, y), 1);
    drag_to(cx, handle, (area.0 + 12.0, y));
    up(cx, handle, (area.0 + 12.0, y));
    assert_eq!(marks_of(cx, &view), 0, "the picture is narrower than the area, and the dark beside it is no picture");
}

/// Counts what the sheet tells whoever holds it: the copies that it made, and how many times it was put away.
fn listen(cx: &mut TestAppContext, view: &Entity<PictureViewer>) -> (Rc<RefCell<Vec<PathBuf>>>, Rc<Cell<usize>>, impl Sized + use<>) {
    let marked = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
    let closed = Rc::new(Cell::new(0usize));
    let (heard, gone) = (marked.clone(), closed.clone());
    let listening = cx.update(|cx| {
        (
            cx.subscribe(view, move |_, event: &Marked, _| heard.borrow_mut().push(event.0.clone())),
            cx.subscribe(view, move |_, _: &DismissEvent, _| gone.set(gone.get() + 1)),
        )
    });
    (marked, closed, listening)
}

#[gpui_kit::test]
fn escape_leaves_the_sheet_and_keeps_nothing_of_what_was_drawn(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("mark-escape.png", 1600, 1000);
    let (_guard, handle, view) = marking_window(cx, picture_of(&path), (800.0, 500.0));
    let (marked, closed, _listening) = listen(cx, &view);
    let (x, y) = middle_of_area(cx, handle);
    stroke(cx, handle, (x, y), (x + 30.0, y), (x + 60.0, y));
    assert_eq!(marks_of(cx, &view), 1);
    key(cx, handle, "escape");
    assert_eq!((closed.get(), marked.borrow().len()), (1, 0), "Escape leaves, and no copy was made or told");
}

#[gpui_kit::test]
fn done_with_nothing_drawn_only_leaves_and_the_close_button_of_a_sheet_for_drawing_says_cancel(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("mark-nothing.png", 1600, 1000);
    let (_guard, handle, view) = marking_window(cx, picture_of(&path), (800.0, 500.0));
    let (marked, closed, _listening) = listen(cx, &view);
    // The bar of this sheet has what a drawing needs and the close button, and not the line that opens the file in another program.
    let found = boxes(cx, handle);
    for name in ["viewer-mark-undo", "viewer-mark-clear", "viewer-mark-done", "viewer-close"] {
        assert!(found.contains_key(name), "{name} is in the bar: {:?}", found.keys().collect::<Vec<_>>());
    }
    assert!(!found.contains_key("viewer-open"), "a copy is made, and the original is not to be opened from here");
    press_named(cx, handle, "viewer-mark-done");
    assert_eq!((closed.get(), marked.borrow().len()), (1, 0), "Done with nothing drawn is no copy");
}

#[gpui_kit::test]
fn done_keeps_a_copy_with_the_marks_burnt_in_and_tells_where_it_is_and_the_picture_s_own_file_is_never_written_to(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("mark-done.png", 1600, 1000);
    let original = std::fs::read(&path).unwrap();
    let (_guard, handle, view) = marking_window(cx, picture_of(&path), (800.0, 500.0));
    let (marked, closed, _listening) = listen(cx, &view);
    // A stroke through the middle of the area, which at the fit is the middle of the picture.
    let (x, y) = middle_of_area(cx, handle);
    stroke(cx, handle, (x - 40.0, y), (x, y), (x + 40.0, y));
    press_named(cx, handle, "viewer-mark-done");
    // The copy is made off the thread that draws: let it come.
    for _ in 0..60 {
        cx.run_until_parked();
        settle(cx, handle);
        if closed.get() > 0 {
            break;
        }
    }
    assert_eq!(closed.get(), 1, "the sheet goes when the copy is kept: {:?}", said(cx, &view));
    let made = marked.borrow().clone();
    assert_eq!(made.len(), 1, "the window is told once where the copy is");
    let copy = image::open(&made[0]).expect("the copy is a picture").into_rgba8();
    assert_eq!((copy.width(), copy.height()), (1600, 1000), "the same size as the picture");
    assert_eq!(&copy.get_pixel(800, 500).0[..3], &[0xE5, 0x39, 0x35], "the middle of the picture is where the stroke went");
    // Far from the stroke the picture is as it was: red from the column, green from the row, blue 90.
    let was = |x: u32, y: u32| [(x * 255 / 1600) as u8, (y * 255 / 1000) as u8, 90, 255];
    for (px_x, px_y) in [(10, 10), (1500, 900), (200, 800)] {
        assert_eq!(copy.get_pixel(px_x, px_y).0, was(px_x, px_y), "({px_x}, {px_y}) is not marked");
    }
    assert_eq!(std::fs::read(&path).unwrap(), original, "the picture that was drawn on was never written to");
    assert_ne!(made[0], path, "the copy is a file of its own");
}

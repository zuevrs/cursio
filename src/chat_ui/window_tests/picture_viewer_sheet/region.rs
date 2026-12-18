//! The sheet of a picture for choosing a part of it to comment on: a drag sets the part, in the pixels of the picture, and does not pan; a click or a sliver sets none; Clear takes the part back;
//! Escape leaves with nothing; Attach keeps the part as a picture of its own and tells the window where it is, while the picture's own file is never written to. The bar says that it is of
//! an image. No agent runs: the pictures are files of this run's own.

use super::marking::press_named;
use super::*;
use crate::chat_ui::Cropped;
use std::cell::RefCell;

/// A window with the sheet of a picture for choosing a part, its picture read, the keyboard on it.
fn region_window(cx: &mut TestAppContext, picture: ThreadPicture, size: (f32, f32)) -> (WindowGuard, AnyWindowHandle, Entity<PictureViewer>) {
    let guard = crate::probe::lock_window();
    cx.update(gpui_kit::init);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|cx| PictureViewer::for_region(picture, Theme::new(Appearance::Dark), None, cx))).expect("a window")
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

/// The part that the sheet says it holds: its place and size in the picture's pixels, or none.
fn part_of(cx: &mut TestAppContext, view: &Entity<PictureViewer>) -> Option<[u32; 4]> {
    let words = said(cx, view);
    let line = words.lines().find(|line| line.starts_with("picture viewer region: ")).unwrap_or_else(|| panic!("a sheet for choosing a part says so: {words:?}"));
    let part = line.trim_start_matches("picture viewer region: ").split(" saving").next().unwrap_or_default();
    if part == "none" {
        return None;
    }
    let numbers: Vec<u32> = part.split(' ').map(|number| number.parse().unwrap_or_else(|_| panic!("no number in {line:?}"))).collect();
    Some([numbers[0], numbers[1], numbers[2], numbers[3]])
}

/// A drag by the hand: down at `from`, along to `to`, and up there.
fn drag(cx: &mut TestAppContext, handle: AnyWindowHandle, from: (f32, f32), to: (f32, f32)) {
    down(cx, handle, from, 1);
    drag_to(cx, handle, ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0));
    drag_to(cx, handle, to);
    up(cx, handle, to);
}

/// Counts what the sheet tells whoever holds it: the parts that it made, and how many times it was put away.
fn listen(cx: &mut TestAppContext, view: &Entity<PictureViewer>) -> (Rc<RefCell<Vec<PathBuf>>>, Rc<Cell<usize>>, impl Sized + use<>) {
    let cropped = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
    let closed = Rc::new(Cell::new(0usize));
    let (heard, gone) = (cropped.clone(), closed.clone());
    let listening = cx.update(|cx| {
        (
            cx.subscribe(view, move |_, event: &Cropped, _| heard.borrow_mut().push(event.0.clone())),
            cx.subscribe(view, move |_, _: &DismissEvent, _| gone.set(gone.get() + 1)),
        )
    });
    (cropped, closed, listening)
}

/// The sheet is let go of its work: what is made off the thread that draws has come.
fn until_closed(cx: &mut TestAppContext, handle: AnyWindowHandle, closed: &Rc<Cell<usize>>) {
    for _ in 0..60 {
        cx.run_until_parked();
        settle(cx, handle);
        if closed.get() > 0 {
            break;
        }
    }
}

#[gpui_kit::test]
fn a_drag_sets_the_part_in_the_pixels_of_the_picture_and_pans_nothing_and_a_click_sets_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("region-drag.png", 1600, 1000);
    let (_guard, handle, view) = region_window(cx, picture_of(&path), (800.0, 500.0));
    assert_eq!(part_of(cx, &view), None, "nothing is chosen yet");
    let (x, y) = middle_of_area(cx, handle);
    // 160 points by 100 round the middle of the area, which at the fit is the middle of the picture.
    drag(cx, handle, (x - 80.0, y - 50.0), (x + 80.0, y + 50.0));
    let said_now = said(cx, &view);
    let [left, top, width, height] = part_of(cx, &view).unwrap_or_else(|| panic!("the drag set a part: {said_now:?}"));
    assert_eq!(shift_of(&said_now), (0.0, 0.0), "the drag set a part and did not pan: {said_now:?}");
    assert!((width as f32 / height as f32 - 1.6).abs() < 0.05, "the part has the shape of the drag, 160 by 100: {width} by {height}");
    assert!(((left + width / 2) as i32 - 800).abs() <= 2 && ((top + height / 2) as i32 - 500).abs() <= 2, "round the middle of the picture: {left} {top} {width} {height}");
    // The part is where it is in the PICTURE: zoomed in, the same drag on the screen is a smaller part of the picture, and a drag the other way round makes the same part.
    drag(cx, handle, (x + 80.0, y + 50.0), (x - 80.0, y - 50.0));
    assert_eq!(part_of(cx, &view), Some([left, top, width, height]), "from the far corner it is the same part");
    wheel(cx, handle, (x, y), 240.0);
    assert!(said(cx, &view).contains("zoomed"), "{:?}", said(cx, &view));
    assert_eq!(part_of(cx, &view), Some([left, top, width, height]), "the zoom does not move the part: it is the picture's");
    drag(cx, handle, (x - 80.0, y - 50.0), (x + 80.0, y + 50.0));
    let [_, _, closer_width, _] = part_of(cx, &view).expect("a part");
    assert!(closer_width < width, "the same drag covers less of a picture that is larger on the screen: {closer_width} against {width}");
    // A click sets nothing, and neither does a press on the dark beside the picture.
    key(cx, handle, "0");
    super::glide::later(cx, handle, &view, 200);
    down(cx, handle, (x, y), 1);
    up(cx, handle, (x, y));
    assert_eq!(part_of(cx, &view), None, "a click is no part");
    let area = boxes(cx, handle)["viewer-picture"];
    down(cx, handle, (area.0 + 8.0, y), 1);
    drag_to(cx, handle, (area.0 + 12.0, y));
    up(cx, handle, (area.0 + 12.0, y));
    assert_eq!(part_of(cx, &view), None, "the picture is narrower than the area, and the dark beside it is no picture");
}

#[gpui_kit::test]
fn clear_takes_the_part_back_and_attach_with_no_part_stays_open_and_says_so(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("region-clear.png", 1600, 1000);
    let (_guard, handle, view) = region_window(cx, picture_of(&path), (800.0, 500.0));
    let (cropped, closed, _listening) = listen(cx, &view);
    // The bar has what choosing needs, the close button, and the line that says it is an image; not the one that opens the file in another program.
    let found = boxes(cx, handle);
    for name in ["viewer-region-note", "viewer-region-clear", "viewer-region-done", "viewer-close"] {
        assert!(found.contains_key(name), "{name} is in the bar: {:?}", found.keys().collect::<Vec<_>>());
    }
    assert!(!found.contains_key("viewer-open"), "a part is cut, and the original is not to be opened from here");
    // Attach with no part keeps nothing and does not leave: the bar says why.
    press_named(cx, handle, "viewer-region-done");
    assert_eq!((closed.get(), cropped.borrow().len()), (0, 0), "no part is no picture, and the sheet stays to choose one");
    assert!(boxes(cx, handle).contains_key("viewer-region-problem"), "the bar says that there is no part: {:?}", boxes(cx, handle).keys().collect::<Vec<_>>());
    let (x, y) = middle_of_area(cx, handle);
    drag(cx, handle, (x - 40.0, y - 40.0), (x + 40.0, y + 40.0));
    assert!(part_of(cx, &view).is_some());
    assert!(!boxes(cx, handle).contains_key("viewer-region-problem"), "a new part takes the words away");
    press_named(cx, handle, "viewer-region-clear");
    assert_eq!(part_of(cx, &view), None, "Clear takes the part back");
    assert_eq!((closed.get(), cropped.borrow().len()), (0, 0));
}

#[gpui_kit::test]
fn escape_leaves_the_sheet_and_keeps_nothing_of_the_part(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("region-escape.png", 1600, 1000);
    let (_guard, handle, view) = region_window(cx, picture_of(&path), (800.0, 500.0));
    let (cropped, closed, _listening) = listen(cx, &view);
    let (x, y) = middle_of_area(cx, handle);
    drag(cx, handle, (x - 60.0, y - 40.0), (x + 60.0, y + 40.0));
    assert!(part_of(cx, &view).is_some());
    key(cx, handle, "escape");
    assert_eq!((closed.get(), cropped.borrow().len()), (1, 0), "Escape leaves, and no part was made or told");
}

#[gpui_kit::test]
fn attach_keeps_the_part_as_a_picture_of_its_own_and_tells_where_it_is_and_the_picture_s_own_file_is_never_written_to(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("region-done.png", 1600, 1000);
    let original = std::fs::read(&path).unwrap();
    let (_guard, handle, view) = region_window(cx, picture_of(&path), (800.0, 500.0));
    let (cropped, closed, _listening) = listen(cx, &view);
    let (x, y) = middle_of_area(cx, handle);
    drag(cx, handle, (x - 70.0, y - 30.0), (x + 50.0, y + 40.0));
    let [left, top, width, height] = part_of(cx, &view).expect("a part");
    key(cx, handle, "enter");
    until_closed(cx, handle, &closed);
    assert_eq!(closed.get(), 1, "the sheet goes when the part is kept: {:?}", said(cx, &view));
    let made = cropped.borrow().clone();
    assert_eq!(made.len(), 1, "the window is told once where the part is");
    let part = image::open(&made[0]).expect("the part is a picture").into_rgba8();
    assert_eq!((part.width(), part.height()), (width, height), "the part has the size that the sheet said");
    // Red from the column, green from the row, blue 90: the pixels of the part are the pixels of the picture where the part was.
    let was = |x: u32, y: u32| [(x * 255 / 1600) as u8, (y * 255 / 1000) as u8, 90, 255];
    for (column, row) in [(0, 0), (width - 1, 0), (0, height - 1), (width / 2, height / 2), (width - 1, height - 1)] {
        assert_eq!(part.get_pixel(column, row).0, was(left + column, top + row), "({column}, {row}) of the part is ({}, {}) of the picture", left + column, top + row);
    }
    assert_eq!(std::fs::read(&path).unwrap(), original, "the picture that was cut from was never written to");
    assert_ne!(made[0], path, "the part is a file of its own");
}

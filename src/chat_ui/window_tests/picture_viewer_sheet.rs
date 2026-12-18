//! The picture viewer (`t4` of `build98_g2_threads_small_hands`) in a window of GPUI's test context, through the real input path: the wheel
//! zooms where the pointer is, a drag pans, a double click fits, `+` `-` `0` the arrows and Escape do what they say, and what cannot be shown
//! (a picture of 20,000 by 20,000 pixels, a file that is gone, bytes that are no picture) says so and is never decoded. No agent runs: the
//! pictures are files of this run's own.

use super::message_time::{boxes, settle, size_to};
use super::*;
use crate::chat_ui::PictureViewer;
use crate::chat_ui::picture_menu::{Of, ThreadPicture};
use gpui_kit::{DismissEvent, Modifiers, MouseButton, ScrollDelta, ScrollEvent};
use std::cell::Cell;
use std::rc::Rc;

// The bar over the picture in a window of Windows: read in its own file.
mod windows_bar;
// The sheet for drawing on a picture before it goes (b3284).
mod marking;
// The sheet for choosing a part of a picture to comment on.
mod region;
// The keys of bigger and smaller text zoom the picture while the sheet has the keyboard (b3606): read in its own file.
mod zoom_keys;
// A zoom that a button or a key sets glides, the wheel's does not (b3409).
mod glide;
// The sheet comes up: its backdrop, its frame and its bar fade in (b3410).
mod arrival;

/// A real PNG of this size, in a folder of this run's own.
fn png(name: &str, width: u32, height: u32) -> PathBuf {
    let dir = crate::testkit::scratch::dir("picture-viewer");
    let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
    let path = dir.join(name);
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
    path
}

/// The head of a PNG that says it is this large, and nothing after it: what a decoder is never to be given.
fn head_of_png(name: &str, width: u32, height: u32) -> PathBuf {
    let dir = crate::testkit::scratch::dir("picture-viewer");
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend(13u32.to_be_bytes());
    bytes.extend(b"IHDR");
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// A GIF of `frames` pictures of 4 by 4 pixels that a decoder reads: a code that clears the table stands before each pixel, so that every
/// code is three bits and nothing has to be remembered.
fn gif(frames: usize) -> Vec<u8> {
    let mut gif = b"GIF89a".to_vec();
    gif.extend([4, 0, 4, 0, 0x81, 0, 0]);
    gif.extend([0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255]);
    for frame in 0..frames {
        gif.extend([0x21, 0xF9, 4, 0, 10, 0, 0, 0]);
        gif.extend([0x2C, 0, 0, 0, 0, 4, 0, 4, 0, 0]);
        gif.push(2);
        let (mut bits, mut held, mut data) = (0u32, 0u32, Vec::new());
        let mut codes = Vec::new();
        for pixel in 0..16usize {
            codes.push(4u32);
            codes.push(((pixel + frame) % 4) as u32);
        }
        codes.push(5);
        for code in codes {
            bits |= code << held;
            held += 3;
            while held >= 8 {
                data.push((bits & 0xFF) as u8);
                bits >>= 8;
                held -= 8;
            }
        }
        if held > 0 {
            data.push(bits as u8);
        }
        gif.push(data.len() as u8);
        gif.extend(data);
        gif.push(0);
    }
    gif.push(0x3B);
    gif
}

fn picture_of(path: &Path) -> ThreadPicture {
    ThreadPicture { of: Of::File(path.to_path_buf()), alt: String::new() }
}

/// A window with the viewer of a picture in it, its picture read, in a window of this size, the keyboard on the sheet. The guard of the
/// window tests is the caller's, so that two windows can stand in one test.
fn open_in(cx: &mut TestAppContext, picture: ThreadPicture, size: (f32, f32)) -> (AnyWindowHandle, Entity<PictureViewer>) {
    let (handle, view) = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|cx| PictureViewer::new(picture, Theme::new(Appearance::Dark), None, cx)))
            .expect("a window")
    });
    size_to(cx, handle, size.0, size.1);
    // The file is read and decoded away from the thread that draws: the picture is there a moment later.
    for _ in 0..20 {
        cx.run_until_parked();
        settle(cx, handle);
        if !said(cx, &view).contains("reading") {
            break;
        }
    }
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_keyboard(window, cx))).unwrap();
    settle(cx, handle);
    (handle, view)
}

fn viewer_window(cx: &mut TestAppContext, picture: ThreadPicture, size: (f32, f32)) -> (WindowGuard, AnyWindowHandle, Entity<PictureViewer>) {
    let guard = crate::probe::lock_window();
    cx.update(gpui_kit::init);
    let (handle, view) = open_in(cx, picture, size);
    (guard, handle, view)
}

/// What the sheet says of itself, as a script reads it.
fn said(cx: &mut TestAppContext, view: &Entity<PictureViewer>) -> String {
    cx.update(|cx| view.read(cx).describe())
}

/// The shift in what the sheet says: how far the middle of the picture is from the middle of the area, in points.
fn shift_of(words: &str) -> (f32, f32) {
    let after = words.split("shift ").nth(1).unwrap_or_else(|| panic!("no shift in {words:?}"));
    let mut numbers = after.split([' ', ',', '\n']).filter_map(|part| part.parse::<f32>().ok());
    (numbers.next().unwrap_or(f32::NAN), numbers.next().unwrap_or(f32::NAN))
}

/// The zoom in what the sheet says, in percent.
fn percent_of(words: &str) -> f32 {
    let after = words.split("zoom ").nth(1).unwrap_or_else(|| panic!("no zoom in {words:?}"));
    after.split('%').next().and_then(|number| number.parse().ok()).unwrap_or(f32::NAN)
}

fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32), up: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = ScrollEvent {
            position: gpui_kit::point(px(at.0), px(at.1)),
            delta: ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
            ..Default::default()
        };
        window.dispatch_event(gpui_kit::PlatformInput::Scroll(event), cx);
    })
    .unwrap();
    settle(cx, handle);
}

fn mouse(cx: &mut TestAppContext, handle: AnyWindowHandle, event: gpui_kit::PlatformInput) {
    cx.update_window(handle, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
    settle(cx, handle);
}

fn down(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32), count: usize) {
    let position = gpui_kit::point(px(at.0), px(at.1));
    mouse(cx, handle, gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: count, first_mouse: false }));
}

fn drag_to(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    let position = gpui_kit::point(px(at.0), px(at.1));
    mouse(cx, handle, gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), modifiers: Modifiers::none() }));
}

fn up(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    let position = gpui_kit::point(px(at.0), px(at.1));
    mouse(cx, handle, gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: 1 }));
}

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
    settle(cx, handle);
}

/// The middle of the area that the picture is shown in: the window's, under the bar.
fn middle_of_area(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32) {
    let found = boxes(cx, handle);
    let area = found.get("viewer-picture").copied().unwrap_or_else(|| panic!("the picture's area is drawn: {:?}", found.keys().collect::<Vec<_>>()));
    (area.0 + area.2 / 2.0, area.1 + area.3 / 2.0)
}

#[gpui_kit::test]
fn a_picture_opens_fitted_and_the_wheel_zooms_where_the_pointer_is_and_keeps_the_point_under_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("large.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let opened = said(cx, &view);
    assert!(opened.contains("1600 x 1000") && opened.contains("fit") && shift_of(&opened) == (0.0, 0.0), "fitted and in the middle: {opened:?}");
    let middle = middle_of_area(cx, handle);
    // The pointer is 100 points right of the middle and 40 under it, and the wheel turns by 120 points: the picture grows about that point.
    wheel(cx, handle, (middle.0 + 100.0, middle.1 + 40.0), 120.0);
    let zoomed = said(cx, &view);
    let grew = percent_of(&zoomed) / percent_of(&opened);
    assert!(zoomed.contains("zoomed") && grew > 1.2 && grew < 1.5, "the picture grew by about e^0.3: {opened:?} then {zoomed:?}");
    let k = (120.0f32 * 0.0025).exp();
    let (shift_x, shift_y) = shift_of(&zoomed);
    // The point under the pointer stays under it: the middle of the picture moved by (1 - k) times the pointer's distance from the middle.
    assert!((shift_x - 100.0 * (1.0 - k)).abs() <= 2.0 && (shift_y - 40.0 * (1.0 - k)).abs() <= 2.0, "k {k}: {zoomed:?}");
    // The wheel turned the other way gives it back: the fit again, in the middle.
    wheel(cx, handle, (middle.0 + 100.0, middle.1 + 40.0), -120.0);
    let back = said(cx, &view);
    assert!(back.contains("fit") && shift_of(&back) == (0.0, 0.0), "{back:?}");
}

#[gpui_kit::test]
fn a_drag_pans_a_zoomed_picture_by_as_much_as_the_hand_moved_and_a_double_click_fits_it_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("pan.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    for _ in 0..4 {
        key(cx, handle, "+");
    }
    // MENDED to the new fact (b3409): a zoom that a key sets takes 150 ms to arrive, and a hand that takes hold sooner takes hold of the picture where it is on the way, so the clock goes on first.
    glide::later(cx, handle, &view, 200);
    let before = said(cx, &view);
    assert!(before.contains("zoomed"), "{before:?}");
    let (x, y) = middle_of_area(cx, handle);
    down(cx, handle, (x, y), 1);
    drag_to(cx, handle, (x - 50.0, y - 20.0));
    up(cx, handle, (x - 50.0, y - 20.0));
    let (was, now) = (shift_of(&before), shift_of(&said(cx, &view)));
    assert!((now.0 - (was.0 - 50.0)).abs() <= 1.0 && (now.1 - (was.1 - 20.0)).abs() <= 1.0, "panned by the hand: {was:?} then {now:?}");
    // A move after the button was let go pans nothing.
    drag_to(cx, handle, (x - 200.0, y));
    assert_eq!(shift_of(&said(cx, &view)), now);
    // A double click puts it back.
    down(cx, handle, (x, y), 2);
    let fitted = said(cx, &view);
    assert!(fitted.contains("fit") && shift_of(&fitted) == (0.0, 0.0), "{fitted:?}");
}

#[gpui_kit::test]
fn the_keys_of_the_sheet_zoom_fit_pan_and_close_and_a_key_with_command_on_it_is_not_the_sheets(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("keys.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let closed = Rc::new(Cell::new(false));
    let heard = closed.clone();
    let _listening = cx.update(|cx| cx.subscribe(&view, move |_, _: &DismissEvent, _| heard.set(true)));
    let fit = percent_of(&said(cx, &view));
    key(cx, handle, "+");
    let more = percent_of(&said(cx, &view));
    assert!((more / fit - 1.25).abs() < 0.05, "`+` is a quarter more, as 1.25: {fit} then {more}");
    key(cx, handle, "-");
    assert!(said(cx, &view).contains("fit"), "`-` goes back to the fit, which is where it was: {:?}", said(cx, &view));
    key(cx, handle, "+");
    key(cx, handle, "+");
    key(cx, handle, "+");
    // MENDED to the new fact (b3409): the zoom has arrived before an arrow pans (an arrow in the middle of a glide stops it where it is, which `glide` pins).
    glide::later(cx, handle, &view, 200);
    let zoomed = said(cx, &view);
    // The arrows pan: left shows more of the left, so the picture goes right.
    key(cx, handle, "left");
    assert!((shift_of(&said(cx, &view)).0 - (shift_of(&zoomed).0 + 48.0)).abs() <= 1.0, "left pans 48 points");
    key(cx, handle, "down");
    assert!((shift_of(&said(cx, &view)).1 - (shift_of(&zoomed).1 - 48.0)).abs() <= 1.0, "down pans 48 points");
    // Command with `0` is the window's (the size of its text, a shortcut of the person's): the sheet does not take it. Command with `=`, `+` or `-` is the window's bigger and smaller text, which the
    // sheet takes for the picture while it has the keyboard (`zoom_keys`, b3606), and not through this key handler.
    let unchanged = said(cx, &view);
    key(cx, handle, "cmd-0");
    key(cx, handle, "ctrl-+");
    assert_eq!(said(cx, &view), unchanged, "a key with Command or Control on it is not the sheet's");
    key(cx, handle, "0");
    assert!(said(cx, &view).contains("fit"), "`0` fits");
    assert!(!closed.get(), "nothing closed the sheet yet");
    key(cx, handle, "escape");
    assert!(closed.get(), "Escape closes it: the window that holds it is told");
}

#[gpui_kit::test]
fn a_picture_of_20000_by_20000_pixels_is_never_decoded_and_the_sheet_says_so_and_offers_the_system_s_program(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = head_of_png("huge.png", 20_000, 20_000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let words = said(cx, &view);
    assert!(words.contains("failed") && words.contains("too large"), "it is too large, and the sheet says so: {words:?}");
    let found = boxes(cx, handle);
    assert!(found.contains_key("viewer-failed") && found.contains_key("viewer-open"), "the words and the way out: {:?}", found.keys().collect::<Vec<_>>());
    assert!(!found.contains_key("viewer-picture"), "nothing of the picture is drawn");
    // Keys on a sheet with no picture do nothing and do not fail; Escape still closes it.
    key(cx, handle, "+");
    key(cx, handle, "left");
    assert!(said(cx, &view).contains("failed"));
}

#[gpui_kit::test]
fn a_picture_within_the_side_limit_that_has_too_many_pixels_in_all_is_refused_with_its_size(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = head_of_png("wide.png", 8_000, 8_000);
    let (_guard, _handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let words = said(cx, &view);
    assert!(words.contains("8000") && words.contains("too large"), "64 million pixels are more than the sheet holds: {words:?}");
}

#[gpui_kit::test]
fn a_picture_of_one_pixel_is_shown_as_large_as_a_dot_that_can_be_found_and_does_not_fail(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("dot.png", 1, 1);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let words = said(cx, &view);
    assert!(words.contains("1 x 1") && words.contains("fit"), "{words:?}");
    assert!(percent_of(&words) >= 9_000.0, "at least 96 points for its one pixel, not a speck: {words:?}");
    // The wheel and the keys do not break a picture that is one pixel.
    let middle = middle_of_area(cx, handle);
    for _ in 0..30 {
        wheel(cx, handle, middle, 400.0);
    }
    key(cx, handle, "0");
    assert!(said(cx, &view).contains("fit"));
}

#[gpui_kit::test]
fn a_gif_that_moves_shows_its_first_frame_and_the_sheet_says_so(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let dir = crate::testkit::scratch::dir("picture-viewer");
    let (still, moving) = (dir.join("still.gif"), dir.join("moving.gif"));
    std::fs::write(&still, gif(1)).unwrap();
    std::fs::write(&moving, gif(3)).unwrap();
    let (_guard, handle, view) = viewer_window(cx, picture_of(&moving), (800.0, 500.0));
    let words = said(cx, &view);
    assert!(words.contains("4 x 4") && words.contains("first frame of an animation"), "{words:?}");
    assert!(boxes(cx, handle).contains_key("viewer-note"), "the note is drawn over the picture");
    let (other, view_two) = open_in(cx, picture_of(&still), (800.0, 500.0));
    assert!(!said(cx, &view_two).contains("animation"), "a GIF of one picture is not said to move: {:?}", said(cx, &view_two));
    assert!(!boxes(cx, other).contains_key("viewer-note"));
}

#[gpui_kit::test]
fn a_file_that_is_gone_or_is_no_picture_says_so_and_a_file_that_goes_while_it_is_shown_changes_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let dir = crate::testkit::scratch::dir("picture-viewer");
    let (_guard, handle, view) = viewer_window(cx, picture_of(&dir.join("never-was.png")), (800.0, 500.0));
    let words = said(cx, &view);
    assert!(words.contains("failed") && words.contains("could not be opened"), "{words:?}");
    assert!(boxes(cx, handle).contains_key("viewer-failed"));
    // Bytes that are no picture, with the name of one.
    let fake = dir.join("fake.png");
    std::fs::write(&fake, b"these words are no picture, whatever the name says").unwrap();
    let (_, view_two) = open_in(cx, picture_of(&fake), (800.0, 500.0));
    assert!(said(cx, &view_two).contains("failed"), "{:?}", said(cx, &view_two));
    // A picture that is taken away while it is shown stays, as it was read.
    let kept = png("kept.png", 400, 300);
    let (other, view_three) = open_in(cx, picture_of(&kept), (800.0, 500.0));
    std::fs::remove_file(&kept).unwrap();
    key(cx, other, "+");
    settle(cx, other);
    assert!(said(cx, &view_three).contains("400 x 300") && !said(cx, &view_three).contains("failed"), "{:?}", said(cx, &view_three));
}

#[gpui_kit::test]
fn a_picture_that_is_only_bytes_opens_and_has_no_open_chip_and_two_windows_do_not_share_a_zoom(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let bytes = std::fs::read(png("bytes.png", 1600, 1000)).unwrap();
    let image = Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes));
    let picture = ThreadPicture { of: Of::Bytes(image), alt: "what was pasted".into() };
    let (_guard, first, view_one) = viewer_window(cx, picture.clone(), (800.0, 500.0));
    assert!(said(cx, &view_one).contains("1600 x 1000"), "{:?}", said(cx, &view_one));
    assert!(!boxes(cx, first).contains_key("viewer-open"), "no file of its own to hand to the system");
    let (second, view_two) = open_in(cx, picture, (800.0, 500.0));
    key(cx, first, "+");
    key(cx, first, "+");
    assert!(said(cx, &view_one).contains("zoomed"));
    assert!(said(cx, &view_two).contains("fit"), "the other window's picture is where it was: {:?}", said(cx, &view_two));
    // Closing one does not close the other.
    let closed = Rc::new(Cell::new(0));
    let heard = closed.clone();
    let _listening = cx.update(|cx| cx.subscribe(&view_two, move |_, _: &DismissEvent, _| heard.set(heard.get() + 1)));
    key(cx, first, "escape");
    assert_eq!(closed.get(), 0, "the sheet of the other window was not asked to close");
    key(cx, second, "escape");
    assert_eq!(closed.get(), 1);
}

#[gpui_kit::test]
fn with_less_motion_the_zoom_is_there_in_the_frame_after_the_key_and_the_sheet_moves_nothing_by_itself(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("calm.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    super::effort_card::without_motion(cx, |cx| {
        let fit = percent_of(&said(cx, &view));
        cx.update_window(handle, |_, window, cx| {
            window.press("+", cx);
            window.render_frame(cx);
        })
        .unwrap();
        let after = percent_of(&said(cx, &view));
        assert!((after / fit - 1.25).abs() < 0.05, "one frame after the key the zoom is the whole step, not a tween on its way: {fit} then {after}");
        let before = said(cx, &view);
        crate::widgets::advance_clock(std::time::Duration::from_secs(3));
        settle(cx, handle);
        assert_eq!(said(cx, &view), before, "and it does not go on by itself");
    });
}

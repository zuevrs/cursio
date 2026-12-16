//! A window that draws pictures from bytes through `source_of_bytes` holds at most the room of them decoded, and one that draws them the way GPUI does by itself holds every one it ever drew. The
//! pictures here are 1 x 1, so that what is counted is how many are held and not what they weigh (the rule of the weights is pinned in `tests`).

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, Image, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, div, img, px};

/// How many pictures a long stretch of use draws here, each once: three times what the room holds.
const DRAWN: usize = ROOM_OF_BYTES.most * 3;

/// How many pictures of one screen are drawn together.
const SCREEN: usize = 4;

/// A 1 x 1 picture of a colour of its own for each `n`: the bytes make the number that GPUI knows it by.
fn picture(n: usize) -> Arc<Image> {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(1, 1, image::Rgba([(n % 256) as u8, (n / 256) as u8, 7, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    Arc::new(Image::from_bytes(gpui_kit::ImageFormat::Png, png))
}

fn pictures(count: usize) -> Vec<Arc<Image>> {
    (0..count).map(picture).collect()
}

/// A window that draws the pictures it is told of, one under another, as the answer of a Thread does: through `source_of_bytes` where `held`, and the way GPUI keeps them by itself where not.
struct Shown {
    pictures: Vec<Arc<Image>>,
    held: bool,
}

impl Render for Shown {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let held = self.held;
        div().flex().flex_col().children(self.pictures.iter().map(move |picture| {
            let source = if held { source_of_bytes(picture) } else { ImageSource::Image(picture.clone()) };
            img(source).w(px(8.0)).h(px(8.0))
        }))
    }
}

/// A window with nothing drawn yet.
fn window(cx: &mut TestAppContext, held: bool) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<Shown>) {
    start_over();
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Shown { pictures: Vec::new(), held })).expect("a window")
    })
}

/// Draws `these` as one screen: the window draws them, they are decoded, the window draws them again.
fn look_at(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &gpui_kit::Entity<Shown>, these: &[Arc<Image>]) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.pictures = these.to_vec();
            cx.notify();
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// What a Thread does after each frame it draws: gives back the pictures that were not drawn for a while and are over the bound.
fn give_back(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| let_go_of_bytes(window, cx)).expect("the window is open");
}

/// Lets a minute go by, as it does while a person reads.
fn a_minute_goes_by() {
    crate::widgets::advance_clock(Duration::from_secs(60));
}

/// How many of `these` GPUI holds in the table of its own, decoded or on the way.
fn kept_by_gpui(cx: &mut TestAppContext, these: &[Arc<Image>]) -> usize {
    cx.update(|cx| these.iter().filter(|picture| picture.is_asset_cached(cx)).count())
}

#[gpui_kit::test]
fn a_picture_that_gpui_draws_from_bytes_by_itself_is_held_for_good_so_the_window_never_gives_back_what_it_drew(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let all = pictures(DRAWN);
    let (handle, view) = window(cx, false);
    for screen in all.chunks(SCREEN) {
        look_at(cx, handle, &view, screen);
        a_minute_goes_by();
    }
    // This is the growth: a diagram a thousand pixels across is 4 MB of pixels and as much of texture, and nothing in GPUI takes one out again.
    assert_eq!(kept_by_gpui(cx, &all), DRAWN, "every picture that was drawn is still held");
}

#[gpui_kit::test]
fn the_pictures_drawn_through_the_note_are_held_at_the_room_and_the_ones_given_back_are_gone_from_gpuis_table(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let all = pictures(DRAWN);
    let (handle, view) = window(cx, true);
    let mut most = 0;
    for screen in all.chunks(SCREEN) {
        look_at(cx, handle, &view, screen);
        give_back(cx, handle);
        most = most.max(noted().len());
        a_minute_goes_by();
    }
    let (given_back, held) = all.split_at(DRAWN - ROOM_OF_BYTES.most);
    assert!(most <= ROOM_OF_BYTES.most, "{most} pictures were noted at the most");
    assert_eq!(noted().len(), ROOM_OF_BYTES.most, "a window that drew {DRAWN} pictures holds the {} drawn last", ROOM_OF_BYTES.most);
    assert_eq!(kept_by_gpui(cx, held), held.len(), "the ones drawn last are still held by GPUI");
    assert_eq!(kept_by_gpui(cx, given_back), 0, "the ones drawn long ago are not: their pixels and textures were given back");
}

#[gpui_kit::test]
fn a_picture_that_was_given_back_is_drawn_again_when_it_comes_back(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let all = pictures(DRAWN);
    let (handle, view) = window(cx, true);
    for screen in all.chunks(SCREEN) {
        look_at(cx, handle, &view, screen);
        give_back(cx, handle);
        a_minute_goes_by();
    }
    let first = &all[..SCREEN];
    assert_eq!(kept_by_gpui(cx, first), 0, "the first screen was given back long ago");
    look_at(cx, handle, &view, first);
    assert_eq!(kept_by_gpui(cx, first), SCREEN, "drawn again, it is decoded again and held");
    assert!(noted().ends_with(&first.iter().map(|picture| picture.id).collect::<Vec<_>>()), "and it is the one drawn last");
    give_back(cx, handle);
    assert_eq!(noted().len(), ROOM_OF_BYTES.most, "the room is still the room");
}

#[gpui_kit::test]
fn a_screen_with_more_pictures_than_the_room_is_kept_whole_until_it_is_no_longer_drawn(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let more = ROOM_OF_BYTES.most + 10;
    let all = pictures(more);
    let (handle, view) = window(cx, true);
    look_at(cx, handle, &view, &all);
    give_back(cx, handle);
    assert_eq!(kept_by_gpui(cx, &all), more, "what a frame drew a moment ago is not given back, however many there are");
    a_minute_goes_by();
    give_back(cx, handle);
    assert_eq!(noted().len(), ROOM_OF_BYTES.most, "a minute later the room is the room");
    assert_eq!(kept_by_gpui(cx, &all[more - ROOM_OF_BYTES.most..]), ROOM_OF_BYTES.most, "the ones that were drawn last stay");
    assert_eq!(kept_by_gpui(cx, &all[..more - ROOM_OF_BYTES.most]), 0, "the ones that were drawn first go");
}

#[gpui_kit::test]
fn the_look_after_a_frame_gives_back_what_is_over_the_room_once_the_frame_is_done(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let more = ROOM_OF_BYTES.most + 10;
    let all = pictures(more);
    let (handle, view) = window(cx, true);
    look_at(cx, handle, &view, &all);
    a_minute_goes_by();
    cx.update_window(handle, |_, window, cx| let_go_of_bytes_after_the_frame(window, cx)).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(noted().len(), ROOM_OF_BYTES.most, "the pictures over the room were given back after the frame");
}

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

/// How many of the weak handles that were made of pictures still lead to their bytes: the bytes of a picture are in memory for as long as a handle to it is held, by the window, by what noted it
/// (`HANDED`) or by the table that GPUI keeps its decoded copy in (it is keyed by the picture).
fn bytes_in_memory(these: &[std::sync::Weak<Image>]) -> usize {
    these.iter().filter(|picture| picture.strong_count() > 0).count()
}

/// A place of a Thread shows one picture after another (a diagram that is made again, a picture that an agent writes over), and nothing else holds what it showed before. What was replaced long
/// ago is gone from memory with its bytes and not only from GPUI's table; the room holds the ones that were shown last.
#[gpui_kit::test]
fn the_bytes_of_pictures_that_were_replaced_are_freed_once_the_room_is_full_of_the_ones_that_came_after(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, view) = window(cx, true);
    let mut weak: Vec<std::sync::Weak<Image>> = Vec::new();
    for n in 0..DRAWN {
        let shown = picture(n);
        weak.push(Arc::downgrade(&shown));
        // The one place of the window takes this picture; what it showed before is replaced and no one else holds it.
        look_at(cx, handle, &view, &[shown]);
        give_back(cx, handle);
        a_minute_goes_by();
    }
    let (replaced, last) = weak.split_at(DRAWN - ROOM_OF_BYTES.most);
    assert_eq!(bytes_in_memory(replaced), 0, "the bytes of the pictures that were replaced long ago are freed");
    assert_eq!(bytes_in_memory(last), ROOM_OF_BYTES.most, "the pictures shown last are held, as many as the room says");
    assert_eq!(noted().len(), ROOM_OF_BYTES.most);
}

/// The same place shows one picture and is given another that is made of the same bytes: GPUI knows a picture by its bytes, so it is one picture that was drawn again, and not a second one that
/// the room fills with. It is still drawn and held after the frames that give back what is over the room.
#[gpui_kit::test]
fn a_picture_that_is_replaced_by_another_handle_of_the_same_bytes_is_one_picture_and_stays_held(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, view) = window(cx, true);
    let (first, again) = (picture(7), picture(7));
    assert_eq!(first.id, again.id, "the same bytes make the same number");
    look_at(cx, handle, &view, &[first.clone()]);
    look_at(cx, handle, &view, &[again.clone()]);
    give_back(cx, handle);
    assert_eq!(noted(), vec![first.id], "one picture is noted, and not one for each handle");
    assert_eq!(kept_by_gpui(cx, &[again]), 1, "and it is held by GPUI, drawn as it was");
}

/// Two places of a window (two panes) draw one picture that they share, and one of them is given a new picture at each frame. The shared one is drawn by the other pane at each frame, so the room never
/// takes it back, and the pictures that the first pane replaced go from memory as they do where nothing is shared.
#[gpui_kit::test]
fn a_picture_that_two_panes_draw_stays_while_one_of_them_draws_it_and_the_pictures_replaced_beside_it_are_freed(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, view) = window(cx, true);
    let shared = picture(DRAWN);
    let mut replaced: Vec<std::sync::Weak<Image>> = Vec::new();
    for n in 0..DRAWN {
        let own = picture(n);
        replaced.push(Arc::downgrade(&own));
        look_at(cx, handle, &view, &[shared.clone(), own]);
        give_back(cx, handle);
        a_minute_goes_by();
    }
    assert!(noted().contains(&shared.id), "the shared picture is noted, and was not taken back by the room");
    assert_eq!(kept_by_gpui(cx, &[shared.clone()]), 1, "and GPUI still holds it");
    // The room has the shared picture in one of its places.
    let (gone, held) = replaced.split_at(DRAWN - (ROOM_OF_BYTES.most - 1));
    assert_eq!(bytes_in_memory(gone), 0, "the pictures that were replaced beside the shared one are freed");
    assert_eq!(bytes_in_memory(held), ROOM_OF_BYTES.most - 1, "the ones that were shown last are held with it");
    assert_eq!(noted().len(), ROOM_OF_BYTES.most);
}

/// The picture of a person's whole screen, shown to ask them about it, is not one that the room keeps for a later day: let go of by itself, it is gone at once from the note and from GPUI's table,
/// however few pictures were drawn after it and however lately it was drawn, and its bytes are freed with it, while the picture drawn beside it is held as it was.
#[gpui_kit::test]
fn a_picture_that_is_let_go_of_by_itself_is_gone_at_once_whatever_room_the_others_leave(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, view) = window(cx, true);
    let (screen, beside) = (picture(1), picture(2));
    let weak = Arc::downgrade(&screen);
    look_at(cx, handle, &view, &[screen.clone(), beside.clone()]);
    assert_eq!(kept_by_gpui(cx, &[screen.clone(), beside.clone()]), 2, "both are drawn and held");
    assert_eq!(noted(), vec![screen.id, beside.id], "and both are noted");

    cx.update_window(handle, |_, window, cx| let_go_of_this(&screen, window, cx)).expect("the window is open");
    assert_eq!(noted(), vec![beside.id], "the one that was let go of is not noted any more");
    assert_eq!(kept_by_gpui(cx, &[screen.clone()]), 0, "GPUI holds nothing of it");
    assert_eq!(kept_by_gpui(cx, &[beside.clone()]), 1, "and the one beside it is held as it was");

    // The window draws only the other one from now on, and of the picture that was let go of nothing is left in memory once the handle of this test is gone.
    look_at(cx, handle, &view, &[beside.clone()]);
    look_at(cx, handle, &view, &[beside]);
    drop(screen);
    assert_eq!(bytes_in_memory(&[weak]), 0, "its bytes are freed with it");
}

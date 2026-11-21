//! The list in the frames after the SECOND message of a short Thread is sent (b3088 (2), `07_A979k_4_second_sent_16ms.png` of the looks' screens, his A979k): the Thread of one short turn fits its box, the
//! list is not following its end when the next message is sent, so the page takes it to the message at once (the rows before it are out of sight at that very frame) while the message came in with
//! the fade of a row that arrives (`motion::arrive`), and for the frames of that fade the list showed nothing whole: empty at 16 ms in 7 of 7 runs of the scene. Read from what the window
//! painted (`Window::painted_quads`: a card's fill is painted with the opacity of the row it is on) at every look of a stepped clock (`ticks`, the `tick 16` of a script), as the scene draws it.

use super::*;

/// The cards that the window painted in the box of the list: `(top, bottom, alpha of the fill)`, as high as a message's card and not as high as the pane, the window or the Thread's own ground.
fn cards(seen: &Seen, cx: &mut TestAppContext) -> Vec<(f32, f32, f32)> {
    let (top, bottom) = list_box();
    cx.update_window(seen.handle, |_, window, _| {
        let scale = window.scale_factor();
        let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
        window
            .painted_quads()
            .into_iter()
            .filter_map(|quad| {
                let fill = quad.background.as_solid()?;
                let (y, width, height) = (points(quad.bounds.origin.y), points(quad.bounds.size.width), points(quad.bounds.size.height));
                (width >= 100.0 && (16.0..=200.0).contains(&height) && y + height > top && y < bottom).then_some((y, y + height, fill.a))
            })
            .collect()
    })
    .unwrap()
}

/// The rows of the list that are in view: `(item, top, bottom)`, in points of the window.
fn in_view(seen: &Seen, cx: &mut TestAppContext) -> Vec<(usize, f32, f32)> {
    let (top, bottom) = list_box();
    cx.update(|cx| seen.view.read(cx).spans.borrow().rows().iter().copied().filter(|&(_, row_top, row_bottom)| row_bottom > top && row_top < bottom).collect())
}

/// The window of the scene (900 wide, a pane of 560) after a first turn that is short: a message and its answer, with the turn over and the move of the message to its line done.
fn after_a_short_turn(cx: &mut TestAppContext) -> Seen {
    let seen = window_at(cx, 900.0, 560.0, 0);
    seen.sends("Short one: say one short thing.", cx);
    seen.says_text("Short answer one.", true, cx);
    seen.ends(cx);
    seen
}

/// The message that the page takes the list to, in the frame the page takes it there and in every look after it: it is in view and painted whole. Before b3088 (2) its card was painted at 0 of its colour in
/// the frame of the send (the list shows nothing else: the rows before it are out of sight), at 0.52 sixteen milliseconds later and whole only after about 150 ms: empty for the picture of the scene.
#[gpui_kit::test]
fn the_message_that_the_page_takes_the_list_to_stands_whole_in_the_frame_it_comes_and_in_every_one_after(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let seen = after_a_short_turn(cx);
    assert!(!in_view(&seen, cx).is_empty(), "the first turn is in view before the second message is sent");
    let message = seen.sends_now("Short two: say another short thing.", cx);
    for look in 0..=14 {
        if look > 0 {
            seen.ticks(16, cx);
        }
        let rows = in_view(&seen, cx);
        assert!(rows.iter().any(|&(item, _, _)| item == message), "at +{} ms the message (item {message}) is not in view: rows {rows:?}", 16 * look);
        let strongest = cards(&seen, cx).into_iter().map(|(_, _, alpha)| alpha).fold(0.0_f32, f32::max);
        assert!(strongest >= 0.99, "at +{} ms nothing in the list is painted whole: the strongest card is at {strongest} of its colour, rows {rows:?}", 16 * look);
    }
}

/// A Thread that has nothing in view yet is not changed by that: its first message comes in with the fade of a row that arrives, as it did (the frame of the send paints it at less than whole).
#[gpui_kit::test]
fn the_first_message_of_a_thread_with_nothing_in_view_still_comes_in_with_its_fade(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let seen = window_at(cx, 900.0, 560.0, 0);
    assert!(in_view(&seen, cx).is_empty(), "a Thread that has said nothing has no row in view");
    let message = seen.sends_now("Short one: say one short thing.", cx);
    let strongest = cards(&seen, cx).into_iter().map(|(_, _, alpha)| alpha).fold(0.0_f32, f32::max);
    assert!(strongest < 0.99, "the first message (item {message}) comes in at {strongest} of its colour in the frame of the send: the fade is as it was");
}

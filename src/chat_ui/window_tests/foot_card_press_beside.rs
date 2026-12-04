//! A press on the room of the row of chips to the right of what is in it (`Files 2`, `127.0.0.1:8790 Open`) is a press on nothing: the card that is open over the row shuts, as it does for a
//! press anywhere else away from it. The row is as wide as the field, and the card took the whole of that width for the chips' own, so a press beside the chips did nothing at all: the card
//! stayed up and the press went nowhere (the owner's recording of a real run, 2026-12-06: he pressed beside the chips with the list of the changed files open, and it stayed).

use super::edit_and_revert::click_named;
use super::scroll_scan::*;
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;

const FILES: &str = "chat-foot-chip-files";
const PANE: (f32, f32) = (860.0, 700.0);

#[gpui_kit::test]
fn a_press_on_the_room_of_the_row_beside_its_chips_shuts_the_card_that_is_open_over_it(cx: &mut TestAppContext) {
    let scene = Scene { name: "foot_card_press_beside", history: finished(2), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, PANE);
    let files: Vec<String> = ["offer_a.rs", "offer_b.rs"].iter().map(|name| a_file(name).to_string_lossy().into_owned()).collect();
    cx.update(|cx| opened.view.update(cx, |view, cx| view.set_suggested_files(files, cx)));
    opened.settle(cx, 600);
    cx.update_window(opened.handle, |_, window, cx| click_named(window, cx, FILES)).expect("the window is open");
    opened.settle(cx, 600);
    assert_eq!(cx.update(|cx| opened.view.read(cx).foot_open()), Some(FILES), "the card of the files is open");

    // The line of the chips, near the right end of the row: the room that no chip has.
    let boxes = cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open");
    let (row, chip) = (*boxes.get("chat-foot-row").expect("the row is drawn"), *boxes.get(FILES).expect("the chip is drawn"));
    let (x, y) = (row.0 + row.2 - 40.0, chip.1 + chip.3 / 2.0);
    assert!(x > chip.0 + chip.2 + 60.0, "the point is well beside the chip: row {row:?}, chip {chip:?}");
    press(cx, opened.handle, x, y, MouseButton::Left, 1);
    opened.settle(cx, 600);
    assert_eq!(cx.update(|cx| opened.view.read(cx).foot_open()), None, "a press beside the chips is away from the card, which shuts");
}

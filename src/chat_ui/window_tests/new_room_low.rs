//! The empty Thread's room in a pane that is LOW (b1893, his A790 and A621): three Threads of one tab are three cards one over another, and the body of one of them
//! is 103 points high. The block of the room (the row over the field, the gap under the row and the card of the field) keeps its height, the pane is shorter than
//! it, and the foot of the card, with its round buttons, was drawn past the pane's foot, where the card of the Thread clips it. The test reads where the block is drawn
//! in panes from the low card of three up to a tall one: its foot is inside the pane wherever the block can be, and in a pane that is tall enough it stands as it
//! always did (`new_room::an_empty_thread_has_its_field_in_the_middle_...` reads that at 600 and 700).

use super::new_room::{bottom, drawn, room_window};
use super::*;

#[gpui_kit::test]
fn the_foot_of_the_card_of_the_field_is_inside_a_pane_as_low_as_one_of_three_cards_of_a_tab(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = room_window(cx, "/home/someone/projects/work", Vec::new());
    let (mut seen, mut cut) = (Vec::new(), Vec::new());
    cx.update_window(handle, |_, window, cx| {
        for width in [1000.0f32, 520.0, 320.0] {
            for height in [103.0f32, 112.0, 120.0, 140.0, 200.0] {
                let boxes = drawn(window, cx, width, height);
                let (room, field, row) = (boxes.get("chat-state-room").copied(), boxes.get("chat-field").copied(), boxes.get("chat-new-agent").copied());
                let foot = room.map(bottom);
                let line = format!("{width}x{height}: block {room:?} (foot {foot:?}), field {field:?}, the agent of the row {row:?}");
                if foot.is_none_or(|foot| foot > height + 0.5) || field.is_none_or(|field| bottom(field) > height + 0.5) {
                    cut.push(line.clone());
                }
                seen.push(line);
            }
        }
    })
    .unwrap();
    assert!(cut.is_empty(), "the foot of the block is past the pane's foot in {} of {} panes:\n{}", cut.len(), seen.len(), seen.join("\n"));
}

//! The empty Thread's room in a pane that is LOW (b1893, his A790 and A621): three Threads of one tab are three cards one over another, and the body of one of them
//! is 103 points high. The block of the room (the row over the field, the gap under the row and the card of the field) keeps its height, the pane is shorter than
//! it, and the foot of the card, with its round buttons, was drawn past the pane's foot, where the card of the Thread clips it. The test reads where the block is drawn
//! in panes from the low card of three up to a tall one: its foot is inside the pane wherever the block can be, and in a pane that is tall enough it stands as it
//! always did (`new_room::an_empty_thread_has_its_field_in_the_middle_...` reads that at 600 and 700). The second test is fix435 (his A790 again): the row gave way last,
//! so a pane with a few points left for it drew it with the lower half of its words behind the card; now it stands whole or it is not drawn.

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
                let (room, field, row) = (boxes.get("chat-state-room").copied(), boxes.get("chat-field").copied(), boxes.get("chat-new-folder").copied());
                let foot = room.map(bottom);
                let line = format!("{width}x{height}: block {room:?} (foot {foot:?}), field {field:?}, the folder of the row {row:?}");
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

/// The parts of the row over the field, by their probe names.
const ROW: [&str; 2] = ["chat-new-folder", "chat-new-where"];

/// The row over the field is whole or it is not drawn (fix435, his A790 again): in a pane lower than the row, the gap over the card and the card together, the block squeezed the row
/// to the few points that were left, and its parts stood half behind the card. At each width and height of the first test the parts that the row has in a tall pane are ALL drawn, each
/// over the card, inside the block and the pane and as tall as in the tall pane, or NONE is; the row is there exactly where the pane has the room for it (the block's own height less the
/// 8 points under the card, which are the first that it gives), a higher pane never lacks a row that a lower one had, and the foot of the card is inside the pane in each.
/// MENDED for r294 (build305's row, deliberate): the block is 108 now and the row needs 100, so the card of three, 103 points, has the room for it and no height of the first test leaves
/// the row out any more; the list of this test begins with 94, a pane lower than any card of three, which is where the row gives way. MENDED again (the row is 24, the gap 8 and the card 40 now,
/// so a pane of 72 has the room for the row, and 94 never leaves it out): the list begins with two panes lower than that, 56 and 64, which are where the row gives way.
#[gpui_kit::test]
fn the_row_over_the_field_is_drawn_whole_or_not_at_all_in_a_pane_as_low_as_one_of_three_cards_of_a_tab(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = room_window(cx, "/home/someone/projects/work", Vec::new());
    let (mut seen, mut faults, mut stood_at_all, mut left_out_at_all) = (Vec::new(), Vec::new(), false, false);
    cx.update_window(handle, |_, window, cx| {
        for width in [1000.0f32, 520.0, 320.0] {
            // A pane that is tall: the parts that the row has at this width, how high its chip is, and how high a pane has to be for it.
            let tall = drawn(window, cx, width, 700.0);
            let (tall_parts, chip_high) = (ROW.iter().copied().filter(|name| tall.contains_key(*name)).collect::<Vec<_>>(), tall.get("chat-new-folder").map(|chip| chip.3));
            let (Some(chip_high), Some(block)) = (chip_high, tall.get("chat-state-room").copied()) else {
                faults.push(format!("{width}x700: no chip or no block in a tall pane, parts {tall_parts:?}"));
                continue;
            };
            let needs = block.3 - crate::scale::lens(S2);
            seen.push(format!("{width}: the row has {tall_parts:?}, its chip is {chip_high} high, the block {} and a pane needs {needs} for the row", block.3));
            let mut stood = Vec::new();
            for height in [56.0f32, 64.0, 94.0, 103.0, 112.0, 120.0, 140.0, 200.0] {
                let boxes = drawn(window, cx, width, height);
                let (room, field) = (boxes.get("chat-state-room").copied(), boxes.get("chat-field").copied());
                let parts = ROW.iter().copied().filter(|name| boxes.contains_key(*name)).collect::<Vec<_>>();
                let line = format!("{width}x{height}: block {room:?}, field {field:?}, drawn {}: {:?}", parts.len(), parts.iter().map(|name| boxes[*name]).collect::<Vec<_>>());
                seen.push(line.clone());
                if !parts.is_empty() && parts != tall_parts {
                    faults.push(format!("a part of the row is drawn and a part of it is not ({parts:?} of {tall_parts:?}): {line}"));
                }
                let over_the_card = |part: (f32, f32, f32, f32)| field.is_some_and(|field| bottom(part) <= field.1 + 0.5) && room.is_some_and(|room| part.1 >= room.1 - 0.5);
                let inside = |part: (f32, f32, f32, f32)| part.0 >= -0.5 && part.1 >= -0.5 && part.0 + part.2 <= width + 0.5 && bottom(part) <= height + 0.5;
                for name in &parts {
                    let part = boxes[*name];
                    if !over_the_card(part) || !inside(part) || (*name == "chat-new-folder" && (part.3 - chip_high).abs() > 0.5) {
                        faults.push(format!("{name} is drawn and is not whole: {part:?} in {line}"));
                    }
                }
                let stands = parts.contains(&"chat-new-folder");
                if (height - needs).abs() > 1.0 && stands != (height > needs) {
                    faults.push(format!("the row {} in a pane of {height} that needs {needs} for it: {line}", if stands { "is drawn" } else { "is not drawn" }));
                }
                if room.is_none_or(|room| bottom(room) > height + 0.5) || field.is_none_or(|field| bottom(field) > height + 0.5) {
                    faults.push(format!("the foot of the block or of the card is past the pane's foot: {line}"));
                }
                stood.push(stands);
            }
            if stood.windows(2).any(|pair| pair[0] && !pair[1]) {
                faults.push(format!("{width}: a higher pane has no row where a lower one had it: {stood:?}"));
            }
            stood_at_all |= stood.iter().any(|stands| *stands);
            left_out_at_all |= stood.iter().any(|stands| !*stands);
        }
    })
    .unwrap();
    for line in &seen {
        eprintln!("fix435 {line}");
    }
    if !(stood_at_all && left_out_at_all) {
        faults.push(format!("the heights of this test show the row both drawn and left out: drawn {stood_at_all}, left out {left_out_at_all}"));
    }
    assert!(faults.is_empty(), "the row over the field is not whole or not there in {} places:\n{}\n\nall the panes:\n{}", faults.len(), faults.join("\n"), seen.join("\n"));
}

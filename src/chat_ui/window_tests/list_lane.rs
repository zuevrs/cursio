//! The bar of the Thread's list is over the cards it passes (`build155_thread_holds_from_tern`, C8; Tern 0.9.8 and 0.9.9 drew the scrollbar UNDER a
//! card that sat in its list, where nothing could press it). Verified, not seen here: the bar is the last child of the viewport that the list is in
//! (`scroller.rs`: `viewport` has the list and then `vertical_scrollbar`), so it is painted and hit after every row, and the rows keep 12 points
//! clear at each side (`px_3`), which is where its thumb stands: `THUMB_ACTIVE_INSET` 4 and `THUMB_ACTIVE_WIDTH` 8 of the library
//! (`gpui-base`, `scrollbar.rs`). What this keeps is the second half, which a restyle could take away without any picture saying so: no card
//! of the list reaches the lane of the thumb, at the narrowest width that has a Thread at all.

use super::*;
use crate::acp::Detail;
use crate::chat::How;

/// The room that the thumb of the bar takes at the edge of the list: its inset and its width when it is held (`gpui-base` 0.7.3, `scrollbar.rs`).
const THUMB_LANE: f32 = 4.0 + 8.0;

fn a_thread_of_cards() -> Vec<Event> {
    let lines: Vec<Detail> = (1..=30).map(|n| Detail::Output(format!("{n}\tlet value_number_{n} = compute({n}, \"a string of some length\");"))).collect();
    vec![
        Event::User { text: "show me the file and then what it comes to".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "read".into(), title: "Read src/main.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "read".into(), title: "Read src/main.rs".into(), ok: true, details: lines, stopped: false },
        Event::Said { text: "It comes to:\n\n| Date | Commit |\n| --- | --- |\n| 2026-11-05 | 9fceb02d3a1b4c5d6e7f8a9b0c1d2e3f4a5b6c7d |\n\n```rust\nfn main() { println!(\"a line of code that is a good deal longer than a pane of 410 points\"); }\n```\n".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

#[gpui_kit::test]
fn the_scrollbar_is_over_the_cards_it_passes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_thread_of_cards());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        for width in [410.0f32, 560.0, 900.0] {
            let boxes = drawn_at(window, cx, width);
            let cards: Vec<(&String, &(f32, f32, f32, f32))> = boxes
                .iter()
                .filter(|(name, _)| ["chat-tool-body-", "chat-code-", "chat-said-", "msg-box-"].iter().any(|prefix| name.starts_with(prefix)))
                .filter(|(name, _)| !["copy", "more", "less"].iter().any(|word| name.contains(&format!("chat-code-{word}-"))))
                .collect();
            assert!(cards.len() >= 4, "the card of the read, the block of code, the answer and his message are drawn at {width}: {:?}", boxes.keys().collect::<Vec<_>>());
            for (name, place) in cards {
                assert!(place.0 + place.2 <= width - THUMB_LANE + 0.01, "at {width} {name} reaches the lane of the bar: it ends at {} and the lane begins at {}", place.0 + place.2, width - THUMB_LANE);
            }
        }
    })
    .unwrap();
}

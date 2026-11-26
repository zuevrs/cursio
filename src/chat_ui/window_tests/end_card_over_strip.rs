//! A card that ends the Thread is not behind the strip of facts (b2254, b2222 and b2317; the strip is docked on the field's top edge since build326, his A948e). The strip stands out of
//! the list's flow on purpose (a chip that comes or goes moves no row) and reaches `foot_chips::STRIP` over the field, and the list keeps room under its last row: a card that ends the
//! Thread (`/help`, the card of git) had its last points behind the strip while the room that the list kept was less than what the strip reaches. The rule: nothing of the last row of
//! a Thread lies behind the strip.

use super::follow_and_line::{drawn, pass};
use super::menus_and_slash::{claude_settings, slash_window, write_and_send};
use super::mentions_and_drafts::a_project;
use super::*;
use crate::chat::Detail;

/// Turns that are over, more than the pane shows, the last of which read a file: the Thread is taller than the window and ends at the foot of the list, and the strip says `Files 1`.
fn long_thread_that_read_a_file(dir: &Path) -> Vec<Event> {
    let mut told = vec![Event::Hello { who: "Claude".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-end-card".into()) }, claude_settings("default")];
    for turn in 0..8 {
        told.push(Event::User { text: format!("question {turn}"), queued: false, files: Vec::new() });
        told.push(Event::Started);
        if turn == 7 {
            told.push(Event::ToolBegan { id: "r0".into(), title: "Read src/lib.rs".into(), kind: "read".into(), parent: None, agent: None, args: None });
            told.push(Event::ToolEnded { id: "r0".into(), title: "Read src/lib.rs".into(), ok: true, details: vec![Detail::File("src/lib.rs".into())], stopped: false });
        }
        told.push(Event::Said { text: format!("answer {turn}\n\nthe second paragraph of answer {turn}, which is a line or two long"), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told
}

/// The box of a name as the last frame drew it, to the fraction of a point (the table of `boxes_drawn` is whole points).
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn"));
    (x, y, w, h)
}

#[gpui_kit::test]
fn the_card_that_ends_the_thread_is_not_behind_the_strip_of_facts(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let dir = a_project("end-card");
    let (_guard, handle, _terminal, view) = slash_window(cx, long_thread_that_read_a_file(&dir));
    drawn(cx, handle, &view);
    pass(600);
    let before = drawn(cx, handle, &view);
    assert!(before.contains_key("chat-foot-chip-files"), "the strip says `Files 1`: {:?}", names_with(&before, "chat-foot-"));
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/help", window, cx)).unwrap();
    pass(600);
    let boxes = drawn(cx, handle, &view);
    let name = boxes.keys().filter(|name| name.strip_prefix("chat-help-").is_some_and(|rest| rest.parse::<usize>().is_ok())).max().cloned();
    let name = name.unwrap_or_else(|| panic!("the card is drawn at the end of the Thread: {:?}", names_with(&boxes, "chat-help-")));
    let (card, strip) = (exact(&name), exact("chat-foot-row"));
    assert!(card.1 + card.3 <= strip.1 + 0.5, "the card ends {} points behind the strip: {card:?} over {strip:?}", card.1 + card.3 - strip.1);
}

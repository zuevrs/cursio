//! The well that an open row of work opens to stands at the two edges of the row's header (b4544). The header is the box that the pointer lights, and the well under it was 12 points
//! inside it at each side, so a lit header over an open Read was a bar that overhung a smaller box, a T on its side; the diff of a change and the card of a command already stood out to
//! the header's edges. A well is named `chat-well-ROW` (`rich::hung`), and each kind of row that holds one is pressed open here and its two edges are read against its header's.

use super::*;
use crate::chat::{Detail, How};

/// A box that the window names: x, y, width, height.
type Rect = (f32, f32, f32, f32);

/// A turn of one call that printed `lines`: the person's message is the item 0 and the call is the item 1.
fn turn_of(kind: &str, title: &str, lines: &[&str]) -> Vec<Event> {
    let details: Vec<Detail> = lines.iter().map(|line| Detail::Output((*line).into())).collect();
    vec![
        Event::User { text: "show me".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "c1".into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "c1".into(), title: title.into(), ok: true, details, stopped: false },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The boxes that the window names, as row 1 stands open. A row that is shut at rest (`press`) is pressed open first, and has no well until then; a row that is open of itself (a slash
/// reply) is read as it stands.
fn open_row(cx: &mut TestAppContext, events: Vec<Event>, press: bool) -> std::collections::BTreeMap<String, Rect> {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let rest = drawn_at(window, cx, 860.0);
        assert!(rest.contains_key("chat-tool-1"), "the row is drawn: {:?}", names_with(&rest, "chat-"));
        assert_eq!(rest.contains_key("chat-well-1"), !press, "a row that opens by a press has no well while it is shut, and one that is open of itself has it: {:?}", names_with(&rest, "chat-"));
        if press {
            // The verb is pressed, not the header's middle: where a path fills the header the middle is the path, a link of its own that opens the file and does not open the row.
            click_on(window, cx, "chat-verb-1");
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            for _ in 0..3 {
                window.render_frame(cx);
            }
            crate::probe::forget();
            window.render_frame(cx);
        }
        if press { boxes_drawn() } else { rest }
    })
    .unwrap()
}

/// The boxes of the header of row 1 and of its well.
fn header_and_well(cx: &mut TestAppContext, events: Vec<Event>, press: bool) -> (Rect, Rect) {
    let open = open_row(cx, events, press);
    let header = open.get("chat-tool-1").copied().unwrap_or_else(|| panic!("the header is drawn: {:?}", names_with(&open, "chat-")));
    let well = open.get("chat-well-1").copied().unwrap_or_else(|| panic!("the open row has a well: {:?}", names_with(&open, "chat-")));
    (header, well)
}

/// The well begins and ends where the header does.
fn flush(header: Rect, well: Rect, what: &str) {
    assert!((well.0 - header.0).abs() <= 0.5, "{what}: the well begins at {} and the header at {}", well.0, header.0);
    assert!((well.0 + well.2 - header.0 - header.2).abs() <= 0.5, "{what}: the well ends at {} and the header at {}", well.0 + well.2, header.0 + header.2);
}

#[gpui_kit::test]
fn the_well_of_an_open_read_stands_at_the_edges_of_its_header(cx: &mut TestAppContext) {
    let (header, well) = header_and_well(cx, turn_of("read", "Read src/main.rs", &["fn main() {", "    run();", "}"]), true);
    flush(header, well, "a read");
}

#[gpui_kit::test]
fn the_well_of_an_open_fetch_stands_at_the_edges_of_its_header(cx: &mut TestAppContext) {
    let (header, well) = header_and_well(cx, turn_of("fetch", "Fetch https://example.com/docs/start", &["Getting started", "Install it and run it once."]), true);
    flush(header, well, "a fetch");
}

#[gpui_kit::test]
fn the_well_of_an_open_slash_reply_stands_at_the_edges_of_its_header(cx: &mut TestAppContext) {
    let (header, well) = header_and_well(cx, turn_of(crate::activity::SLASH, "/context", &["* system   4,102", "* tools    11,630", "  total   15,732 of 200,000"]), false);
    flush(header, well, "a slash reply");
}

#[gpui_kit::test]
fn the_well_of_an_open_row_with_a_long_path_stands_at_the_edges_of_its_header(cx: &mut TestAppContext) {
    let title = "Read crates/engine/src/very/deeply/nested/module/that/keeps/going/and/going/until/it/is/longer/than/the/column/can/hold/lib.rs";
    let (header, well) = header_and_well(cx, turn_of("read", title, &["pub fn run() {}"]), true);
    flush(header, well, "a read of a long path");
}

/// The link under the well of an open fetch is a chip with padding of its own, and its words were that padding to the right of the words above it (the header's); it hangs out by the
/// padding now, so that its words stand where the header's do and only the pill that the pointer lights is outside the line.
#[gpui_kit::test]
fn the_words_of_the_link_of_an_open_fetch_stand_where_the_words_of_its_header_do(cx: &mut TestAppContext) {
    let open = open_row(cx, turn_of("fetch", "Fetch https://example.com/docs/start", &["Getting started", "Install it and run it once."]), true);
    let verb = open.get("chat-verb-1").copied().unwrap_or_else(|| panic!("the header's words are drawn: {:?}", names_with(&open, "chat-")));
    let link = open.get("chat-tool-link-1").copied().unwrap_or_else(|| panic!("the open fetch has its link: {:?}", names_with(&open, "chat-")));
    assert!((link.0 + crate::chat_ui::S2 - verb.0).abs() <= 0.5, "the link's words begin at {} and the header's at {}", link.0 + crate::chat_ui::S2, verb.0);
}

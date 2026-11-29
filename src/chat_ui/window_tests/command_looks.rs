//! The row of a command that is sent through a shell or only looks (b1665): the command as the agent worded it is the first line of the card that
//! the row opens to, a row that says it in fewer words opens even when the command printed nothing, and a command that was said as it was
//! worded has no such line. The words of the row are `chat_tools::said`, pinned in `chat_tools/command_looks_tests.rs`.

use super::*;
use crate::chat::{Detail, How};

fn call(id: &str, title: &str, details: Vec<Detail>) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false },
    ]
}

/// A turn of four commands (the items 1 to 4): a cat through the shell that printed two lines, an ls through it that printed nothing, a plain
/// cargo test that printed its result, and a build in a folder, through the shell, that printed its end.
fn turn() -> Vec<Event> {
    let out = |text: &str| Detail::Output(text.into());
    let mut said = vec![Event::User { text: "look".into(), queued: false, files: Vec::new() }, Event::Started];
    said.extend(call("c1", "/bin/zsh -lc 'cat src/main.rs'", vec![out("fn main() {"), out("}")]));
    said.extend(call("c2", "/bin/zsh -lc 'ls'", Vec::new()));
    said.extend(call("c3", "Run cargo test", vec![out("test result: ok. 3 passed")]));
    said.extend(call("c4", "/bin/zsh -lc 'cd /w && cargo build'", vec![out("Finished")]));
    said.push(Event::Said { text: "Done.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

/// The window at `width`, with the run open, drawn until it settles, and the boxes of what is named in it.
fn at_rest(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, width: f32) -> Boxes {
    view.update(cx, |view, cx| {
        view.folds.insert(1, true);
        cx.notify();
    });
    // The run opens with a move: the rows are where they stand when it is over, and a press is made where they stand.
    drawn_at(window, cx, width);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn_at(window, cx, width)
}

/// A press on the row that a script knows by `name`, and the window drawn again once the move that it makes is over.
fn opened(window: &mut Window, cx: &mut App, name: &str) -> Boxes {
    click_on(window, cx, name);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 0.5 && inner.1 >= outer.1 - 0.5 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.5 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.5
}

/// The four commands of `turn()` in a window of its own at `width` (each width has a window, as a card that was opened stays open): what the shut
/// rows say and what each card opens to.
fn the_four_cards(cx: &mut TestAppContext, width: f32) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn());
    cx.update_window(handle, |_, window, cx| {
        let rest = at_rest(window, cx, &view, width);
        let when = format!("at {width}px");
        for ix in 1..=4 {
            assert!(rest.contains_key(&format!("chat-tool-{ix}")), "the row {ix} is drawn {when}: {:?}", names_with(&rest, "chat-"));
            assert!(!rest.contains_key(&format!("chat-raw-{ix}")), "the command is in the card, not on the shut row {when}");
            assert!(rest[&format!("chat-tool-{ix}")].3 <= 30.0, "and the row is one line {when}");
        }
        // The cat: the command is the first line of its card, over the two lines that it printed.
        let cat = opened(window, cx, "chat-tool-1");
        let (body, raw) = (cat.get("chat-tool-body-1").copied().unwrap_or_else(|| panic!("the card of the cat is open {when}: {:?}", names_with(&cat, "chat-"))), cat.get("chat-raw-1").copied().unwrap_or_else(|| panic!("the card of the cat holds its command {when}: {:?}", names_with(&cat, "chat-"))));
        assert!(inside(raw, body), "the command is inside the card {when}: {raw:?} in {body:?}");
        assert!(body.3 >= raw.3 + 2.0 * 16.0, "and what it printed is under it {when}: {body:?}, {raw:?}");
        // The ls printed nothing and still opens: its card is the command that ran.
        let ls = opened(window, cx, "chat-tool-2");
        let (body, raw) = (ls.get("chat-tool-body-2").copied().unwrap_or_else(|| panic!("the card of the ls is open {when}: {:?}", names_with(&ls, "chat-"))), ls.get("chat-raw-2").copied().unwrap_or_else(|| panic!("the ls opens to its command {when}: {:?}", names_with(&ls, "chat-"))));
        assert!(inside(raw, body), "the command is inside the card {when}: {raw:?} in {body:?}");
        // A command that was said as it was worded has the lines that it printed and no line of its own.
        let plain = opened(window, cx, "chat-tool-3");
        assert!(plain.contains_key("chat-tool-body-3") && !plain.contains_key("chat-raw-3"), "a plain command opens to what it printed alone {when}: {:?}", names_with(&plain, "chat-"));
        // The build in a folder, through the shell: said as `cargo build`, and its card keeps the line of the shell.
        let build = opened(window, cx, "chat-tool-4");
        assert!(build.contains_key("chat-raw-4"), "the build keeps its command {when}: {:?}", names_with(&build, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_row_that_says_its_command_in_fewer_words_opens_to_the_command_first_and_a_plain_one_does_not(cx: &mut TestAppContext) {
    the_four_cards(cx, 860.0);
}

#[gpui_kit::test]
fn the_same_four_cards_in_a_narrow_pane(cx: &mut TestAppContext) {
    the_four_cards(cx, 420.0);
}

#[gpui_kit::test]
fn the_command_in_a_card_is_set_as_lines_and_a_long_script_is_cut(cx: &mut TestAppContext) {
    let script = format!("/bin/zsh -lc 'cd /w && {}'", (0..40).map(|n| format!("echo {n}")).collect::<Vec<_>>().join("\n"));
    let mut said = vec![Event::User { text: "look".into(), queued: false, files: Vec::new() }, Event::Started];
    said.extend(call("c1", &script, vec![Detail::Output("0".into())]));
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx, &view, 860.0);
        let open = opened(window, cx, "chat-tool-1");
        let raw = open.get("chat-raw-1").copied().unwrap_or_else(|| panic!("the card holds the command: {:?}", names_with(&open, "chat-")));
        // Mended to the new fact (pack_thread_blocks_like_cursor_1129): the box of a command holds a script to `MOST_RAW` lines (his picture of Cursor's card has nine), and was six.
        let line = well::line();
        assert!(raw.3 > 7.0 * line && raw.3 <= (rich::MOST_RAW as f32 + 2.0) * line, "forty lines of a script are `MOST_RAW` lines and a mark that there is more: {raw:?}");
    })
    .unwrap();
}

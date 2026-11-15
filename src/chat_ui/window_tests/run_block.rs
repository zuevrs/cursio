//! The Run button in the head of a block of shell in the Thread (`chat_ui::run_block`): a block of shell has it before the copy sign, inside the head, at 860 and at 420
//! points; a block of Rust, a session (`console`), a block with no language and a block with nothing to run have not; a press asks the window to type the block into a new
//! Terminal tab and says nothing to the agent. The window that opens the tab is `workspace::block_run_tests`. No agent runs.

use super::*;
use crate::chat::How;

/// An answer that is one block in `lang` with `body` in it.
fn thread(lang: &str, body: &str) -> Vec<Event> {
    vec![
        Event::User { text: "how do I build it".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Run this:\n\n```{lang}\n{body}```\n"), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap()
}

/// What the Thread asked the window to type, in the order it asked.
fn typing(cx: &mut TestAppContext, view: &Entity<ChatView>) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let listening = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::RunInTerminal(lines) = event {
                listening.borrow_mut().push(lines.clone());
            }
        })
        .detach()
    });
    asked
}

#[gpui_kit::test]
fn a_block_of_shell_has_run_in_its_head_before_the_copy_sign_and_inside_the_block(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread("sh", "ls\necho all done\n"));
    for width in [860.0f32, 420.0] {
        let boxes = drawn(cx, handle, width);
        let run = names_with(&boxes, "chat-block-run-");
        let copy = names_with(&boxes, "chat-code-copy-");
        assert_eq!((run.len(), copy.len()), (1, 1), "one Run and one Copy at {width}px: {:?}", names_with(&boxes, "chat-code"));
        let lines = names_with(&boxes, "chat-block-lines-");
        let block = boxes[&format!("chat-code-{}", lines[0].trim_start_matches("chat-block-lines-"))];
        let (run, copy) = (boxes[&run[0]], boxes[&copy[0]]);
        assert!(run.1 >= block.1 && run.1 + run.3 <= block.1 + 28.5, "in the head of 28 points at {width}px: {run:?} in the block {block:?}");
        assert!(run.0 + run.2 <= copy.0 + 0.5, "before the copy sign, not over it, at {width}px: {run:?} and {copy:?}");
        assert!(run.0 >= block.0 && copy.0 + copy.2 <= block.0 + block.2 + 0.5, "both inside the block at {width}px: {run:?} {copy:?} in {block:?}");
        let middle = |place: (f32, f32, f32, f32)| place.1 + place.3 / 2.0;
        assert!((middle(run) - middle(copy)).abs() < 1.5, "in one row with Copy at {width}px: {run:?} {copy:?}");
        // The rule of the hit areas of a Thread: a control is 24 points each way at the least, in the box that the pointer finds it in.
        let small: Vec<String> = crate::controls::under_hit(super::super::hit_tests::NOT_PRESSED).into_iter().filter(|line| line.starts_with("chat-block-run-")).collect();
        assert!(small.is_empty() && run.3 >= crate::controls::HIT - 0.05, "a pointer finds Run at {width}px: {small:?} {run:?}");
    }
}

#[gpui_kit::test]
fn bash_and_zsh_have_run_too(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "how do I look".into(), queued: false, files: Vec::new() },
        Event::Said { text: "First:\n\n```bash\ngit status --short\n```\n\nThen:\n\n```zsh\ngit log --oneline\n```\n".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let boxes = drawn(cx, handle, 860.0);
    assert_eq!(names_with(&boxes, "chat-block-run-").len(), 2, "one for each of the two blocks: {:?}", names_with(&boxes, "chat-code"));
}

#[gpui_kit::test]
fn a_block_of_rust_has_no_run(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread("rust", "fn main() {}\n"));
    let boxes = drawn(cx, handle, 860.0);
    assert!(names_with(&boxes, "chat-block-run-").is_empty(), "{:?}", names_with(&boxes, "chat-code"));
    assert_eq!(names_with(&boxes, "chat-code-copy-").len(), 1, "it has the copy sign it had");
}

#[gpui_kit::test]
fn a_block_with_no_language_has_no_run(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread("", "ls\n"));
    let boxes = drawn(cx, handle, 860.0);
    assert!(names_with(&boxes, "chat-block-run-").is_empty(), "a block that does not say what it is is not run: {:?}", names_with(&boxes, "chat-code"));
}

#[gpui_kit::test]
fn a_session_has_no_run_because_it_holds_what_was_printed_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread("console", "$ ls\nCargo.toml  src\n"));
    let boxes = drawn(cx, handle, 860.0);
    assert!(names_with(&boxes, "chat-block-run-").is_empty(), "{:?}", names_with(&boxes, "chat-code"));
}

#[gpui_kit::test]
fn a_block_of_shell_with_only_comments_has_no_run(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread("sh", "# first build it\n"));
    let boxes = drawn(cx, handle, 860.0);
    assert!(names_with(&boxes, "chat-block-run-").is_empty(), "nothing to run: {:?}", names_with(&boxes, "chat-code"));
}

#[gpui_kit::test]
fn a_press_on_run_asks_the_window_to_type_the_block_and_says_nothing_to_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread("sh", "$ ls\n$ echo all done\n"));
    let asked = typing(cx, &view);
    let rows = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    let boxes = drawn(cx, handle, 860.0);
    let run = names_with(&boxes, "chat-block-run-").first().cloned().unwrap_or_else(|| panic!("Run is drawn: {:?}", names_with(&boxes, "chat-code")));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, &run)).unwrap();
    assert_eq!(*asked.borrow(), vec!["ls\recho all done\r".to_string()], "the lines of the block, the prompt taken off, each ended by Return");
    assert!(said_so().is_empty(), "nothing is said to the agent: {:?}", said_so());
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len())), rows, "and nothing is added to the Thread");
    assert!(cx.update(|cx| view.read(cx).draft(cx)).is_empty(), "the field is as it was");
}

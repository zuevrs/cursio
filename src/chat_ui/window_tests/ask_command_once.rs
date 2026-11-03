//! The card of a permission for a command, in a window, says the command once (`fix182_threads_real_runs`, t3, b718): the question over the
//! block is the short one, the block has the command with what the agent says it is for under it, and a banner of the system, which has no
//! block, still says the command whole. How the card is made from an ask, for each way that an agent titles the call, is
//! `ask_card/said_once_tests.rs`.

use super::*;

/// A window whose Thread has been asked leave to run a command by an agent that titled the call `title`, with the block that the engine makes.
fn asked(cx: &mut TestAppContext, title: &str, block: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let details = block.iter().map(|line| Detail::Output(line.to_string())).collect();
    let mut said = vec![Event::User { text: "list the files".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    said.extend(permission(1, title, "execute", details));
    let (guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    (guard, handle, view)
}

/// What the card of the ask that waits asks, as the window makes it, and what the banner of the system says of it.
fn question_and_banner(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (String, Option<String>) {
    cx.update_window(handle, |_, _, cx| {
        let (ask, ix) = view.read(cx).ask_now(cx).expect("the ask that waits");
        (view.read(cx).ask_spec(&ask, ix, cx).question, view.read(cx).banner_line(ask.id, cx))
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_card_of_claude_codes_ask_says_the_command_once_with_what_it_is_for_under_it(cx: &mut TestAppContext) {
    // Claude Code titles the call by the command in backticks, gives the command as a line of its own and says what it is for under it.
    let (_guard, handle, view) = asked(cx, "`ls -la ~`", &["$ ls -la ~", "List the files in the home folder"]);
    let (question, banner) = question_and_banner(cx, handle, &view);
    assert_eq!(question, "Run this command?");
    assert_eq!(banner, None, "words of the agent under the command are more than a banner says: no yes is pressed there, as it was");
    for width in [860.0f32, 360.0] {
        let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
        assert!(boxes.contains_key("chat-ask-1-code"), "the block with the command is there at {width} points");
        assert!(!boxes.contains_key("chat-ask-1-more"), "a question of three words has no `more` at {width} points");
    }
}

#[gpui_kit::test]
fn the_banner_of_that_ask_says_the_command_whole_where_the_agent_adds_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = asked(cx, "`ls -la ~`", &["$ ls -la ~"]);
    let (question, banner) = question_and_banner(cx, handle, &view);
    assert_eq!(question, "Run this command?");
    assert_eq!(banner.as_deref(), Some("Run `ls -la ~`"), "a banner has no block: its words are the command, as they were");
}

#[gpui_kit::test]
fn the_card_of_an_ask_that_is_titled_by_the_name_of_the_tool_says_the_command_once_too(cx: &mut TestAppContext) {
    // OpenCode titles the call `bash` and gives the command in the call's input.
    let (_guard, handle, view) = asked(cx, "bash", &["$ cargo test --release"]);
    let (question, banner) = question_and_banner(cx, handle, &view);
    assert_eq!(question, "Run this command?");
    assert_eq!(banner.as_deref(), Some("Run `cargo test --release`"), "it was `bash: `cargo test --release``");
}

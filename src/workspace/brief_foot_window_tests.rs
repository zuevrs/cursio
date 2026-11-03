//! The foot of the brief that a switch writes (`fix179_switch_followups`, t8, b627). A brief that had to leave something out ends by saying where the whole of
//! the earlier Thread is. It named the tool that reads it, `thread_read`, as if every Thread had it, but a new Thread has Cursio's tools only when `chat_tools`
//! (the Tools page, or the folder's own level) gives them: with none, the agent was pointed at a tool that is not there. The foot now says the tool only where
//! the Thread that is started has it, and otherwise says only where the earlier Thread is.
//!
//! The Thread here is a switch of Claude Code to Codex in the same pane, as a person makes it (`pick_agent`), after more questions than a brief tells one by
//! one. Nothing starts an agent: the catalogue is the test's own, and what is read is the brief that the switch kept in its file.

use super::across_window_tests::{PANE, after_a_turn, go_on_with, hear, pointer_state};
use super::limit_continue_window_tests::{Scene, no_accounts};
use crate::chat::{Event, How};
use crate::config::ChatTools;
use crate::handoff;
use gpui_kit::TestAppContext;

/// The Thread is asked a dozen long questions in all, so a brief cannot tell them one by one and its foot says what it left out.
fn asked_a_dozen(cx: &mut TestAppContext, scene: &Scene) {
    let mut said = Vec::new();
    for n in 0..11 {
        said.push(Event::User { text: format!("question {n}: {}", "word ".repeat(100)), queued: false, files: Vec::new() });
        said.push(Event::Started);
        said.push(Event::Said { text: format!("answer {n}"), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    hear(cx, scene, PANE, &said);
}

/// The brief of a switch to Codex, as the switch kept it in its file, when the Thread it starts is given Cursio's tools at `level`. The folder is
/// the project's, and the session is the one that the Thread of Claude Code said it was in.
fn brief_of_a_switch(cx: &mut TestAppContext, name: &str, level: ChatTools) -> (String, String) {
    let _store = no_accounts(name);
    let scene = after_a_turn(cx, name, How::Fine, "Arithmetic");
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.config.chat_tools = Some(level)));
    asked_a_dozen(cx, &scene);
    let codex = go_on_with(cx, &scene, "codex");
    // A switch after a good turn waits for the person's first words: the pointer to the brief waits with it.
    let (prelude, _) = pointer_state(cx, &scene, codex);
    let prelude = prelude.expect("the pointer waits for the first words");
    let pointer = handoff::pointer_of_prelude(&prelude).expect("it is the pointer of a quiet switch");
    let carried = handoff::carried_from(pointer).expect("a pointer of ours is read");
    let file = carried.file.expect("the brief was kept in a file");
    let brief = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    (brief, carried.folder)
}

#[gpui_kit::test]
fn a_brief_for_a_thread_that_has_cursios_tools_names_the_tool_that_reads_the_earlier_one(cx: &mut TestAppContext) {
    let (brief, _) = brief_of_a_switch(cx, "foot-with-tools", ChatTools::Panes);
    assert!(brief.contains("## Left out to fit"), "a dozen questions do not fit one by one:\n{brief}");
    assert!(
        brief.contains("- Earlier Thread, session foot-with-tools-claude: read it with the `thread_read` tool\n"),
        "the Thread has the tool, so the foot names it:\n{brief}"
    );
}

#[gpui_kit::test]
fn a_brief_for_a_thread_with_no_tools_says_where_the_earlier_one_is_and_names_no_tool(cx: &mut TestAppContext) {
    let (brief, folder) = brief_of_a_switch(cx, "foot-no-tools", ChatTools::None);
    assert!(brief.contains("## Left out to fit"), "a dozen questions do not fit one by one:\n{brief}");
    assert!(!brief.contains("thread_read"), "the Thread has no such tool, and the brief must not send the agent to it:\n{brief}");
    assert!(
        brief.contains(&format!("- Earlier Thread: Claude Code, session foot-no-tools-claude, in {folder}\n")),
        "where the earlier Thread is, with no word of a tool:\n{brief}"
    );
}

#[gpui_kit::test]
fn the_window_asks_the_line_as_the_pane_will_be_given_it_and_the_level_of_the_settings_decides(cx: &mut TestAppContext) {
    let _store = no_accounts("foot-asks-the-line");
    let scene = after_a_turn(cx, "foot-asks-the-line", How::Fine, "Arithmetic");
    let line = "\"$CURSIO_BIN\" acp --name \"Codex\" -- codex-acp";
    let reads = |cx: &mut TestAppContext, level: Option<ChatTools>, remote: bool, line: &str| {
        cx.update(|cx| {
            scene.ws.update(cx, |ws, _| {
                ws.config.chat_tools = level;
                ws.config.remote_control = remote;
                ws.thread_reads_threads(line, None)
            })
        })
    };
    // The level that the settings say is put into the line, as `spawn_pane_with_program` does, and a level of none gives the Thread no tool.
    assert!(!reads(cx, Some(ChatTools::None), true, line));
    for level in [ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        assert!(reads(cx, Some(level), true, line), "{level:?}");
    }
    // A chat that names its tools keeps them, so a line that says none stays without; a line that is no chat has no tool whatever the level.
    assert!(!reads(cx, Some(ChatTools::All), true, "\"$CURSIO_BIN\" acp --name \"Codex\" --tools none -- codex-acp"));
    assert!(!reads(cx, Some(ChatTools::All), true, "codex"));
    // Remote control off gives no Thread any of Cursio's tools, whatever the level was written.
    assert!(!reads(cx, Some(ChatTools::All), false, line));
}

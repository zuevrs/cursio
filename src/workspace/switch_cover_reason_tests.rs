//! What the card of a start that failed names as its reason: the last line that the program printed before the shell's prompt came back.
//!
//! A Thread that goes to the agent's own screen types the agent's start line into the shell of a pane. A program that does not like the line (OpenCode 2.4.5 was given a flag it
//! does not take) says why and ends, and the card that says `did not open in Terminal` hid the pane that holds the reason. The panes are stand-ins (`switch_unwritten_tests`):
//! nothing is spawned, and what the shell would have printed is the server's picture of the pane with the marks of its prompts, as that picture carries them (`marks`).

use super::popover_kit;
use super::switch_unwritten_tests::{Scene, folder, homes_in, let_card_in, scene as thread_scene, session_of, stand_in_wrote, with};
use super::*;
use crate::sessions::Product;
use gpui_kit::TestAppContext;
use std::path::PathBuf;

/// A row of the picture of a pane that a prompt ended on: the mark is the link on its first cell, and `id` says what the shell said of the command typed there.
fn marked(id: &str, row: &str) -> String {
    let (first, rest) = row.split_at(1);
    format!("\x1b]8;id={id};cursio-mark:prompt\x1b\\{first}\x1b]8;;\x1b\\{rest}")
}

/// What the pane of the owner's showed when the start line carried a flag that OpenCode 2.4.5 does not take: the line, the usage, the reason last, and the prompt that came back.
fn unknown_flag_picture() -> String {
    format!(
        "{}\r\nUSAGE\r\n  opencode <subcommand> [flags] [<directory>]\r\n\r\n\x1b[0;1;31mERROR\x1b[0m\r\n  Unrecognized flag: --model in command opencode\r\n{}",
        marked("up0,c13,s1000,e1040,x1", "uevrs@host % opencode --model opencode-go/hy4-flash"),
        marked("up0,c13", "uevrs@host % "),
    )
}

/// The pane `pane` ended before its form was up: the card of a start that failed.
fn ends(ws: &mut Workspace, pane: PaneId, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.exited = Some(3));
    let_card_in(ws, pane, Duration::from_millis(400));
    ws.watch_switch(pane, cx);
}

/// A Thread of Claude Code in a folder that is there, switched to the agent's own screen, whose pane shows `picture` and then ends: the folder of the test, the window, what keeps
/// the homes of the test, and the pane that holds the card.
fn failed_start(cx: &mut TestAppContext, pane: PaneId, name: &str, picture: &str) -> (PathBuf, Scene, Box<dyn std::any::Any>, PaneId) {
    let dir = folder(name);
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let scene = thread_scene(cx, pane, Product::Claude, &session, &root);
    let (handle, workspace) = (scene.1, scene.2.clone());
    let picture = picture.to_string();
    let screen = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let screen = ws.tabs[0].focused;
        assert_ne!(screen, pane, "the press switched");
        ws.panes[&screen].terminal.update(cx, |terminal, _| terminal.first_screen_for_test(picture.as_bytes()));
        ends(ws, screen, cx);
        screen
    });
    (dir, scene, Box::new(homes), screen)
}

#[gpui_kit::test]
fn the_card_of_a_start_that_failed_names_what_the_program_said_last_above_the_way_back(cx: &mut TestAppContext) {
    let (dir, scene, homes, screen) = failed_start(cx, 176, "reason-named", &unknown_flag_picture());
    let (handle, workspace) = (scene.1, scene.2.clone());
    let seen = popover_kit::spots(cx, handle, "switch-cover");
    let back = seen.get("switch-cover-back").unwrap_or_else(|| panic!("the way back is drawn: {seen:?}"));
    let reason = seen.get("switch-cover-reason").unwrap_or_else(|| panic!("the reason is drawn: {seen:?}"));
    assert!(reason[1] + reason[3] <= back[1] + 0.5, "the reason is above the button: {reason:?} {back:?}");
    with(cx, handle, &workspace, |ws, _, cx| {
        let report = ws.switching_report(screen, cx).expect("the pane is still switched");
        assert!(report.contains(r#"failed "Claude Code did not open in Terminal""#), "{report}");
        let said = ws.panes[&screen].terminal.read(cx).last_failed_line();
        assert_eq!(said.as_deref(), Some("Unrecognized flag: --model in command opencode"));
    });
    drop((scene, homes));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_card_of_a_start_whose_shell_marked_nothing_has_no_reason_and_is_as_it_was(cx: &mut TestAppContext) {
    let picture = "$ opencode --model x\r\nERROR\r\n  Unrecognized flag: --model in command opencode\r\n$ ";
    let (dir, scene, homes, _screen) = failed_start(cx, 177, "reason-unmarked", picture);
    let seen = popover_kit::spots(cx, scene.1, "switch-cover");
    assert!(seen.contains_key("switch-cover-back"), "the card is drawn: {seen:?}");
    assert!(!seen.contains_key("switch-cover-reason"), "a shell that says nothing of its commands has no last line to name: {seen:?}");
    drop((scene, homes));
    let _ = std::fs::remove_dir_all(&dir);
}

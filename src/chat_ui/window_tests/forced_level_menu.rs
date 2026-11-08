//! The model's first menu of Claude Code where the person's own settings force a level of effort (`build196_claude_pick_beats_forced`, e3; A635 and A656): the Thread's
//! pick outranks the file through the door that the adapter has (`vendors::forced_effort::LevelDoor`, told by `chat::Event::LevelDoor`), so the menu has its slider as for any
//! agent and says nothing of where the level is set; an adapter that has no door keeps the one quiet line that says so.

use super::effort_card::{FIVE, settings_with, without_motion};
use super::effort_menu_block::menu_as;
use super::*;

#[gpui_kit::test]
fn the_menu_of_claude_code_has_its_slider_where_the_persons_file_forces_max_once_the_adapter_says_it_has_the_door(cx: &mut TestAppContext) {
    // The person's home is a folder of this run with a settings file of its own that forces `max`; it is the home of this thread before the window takes its lock, which
    // would put a throwaway home there.
    let dir = crate::testkit::scratch::dir("forced-level-menu");
    std::fs::create_dir_all(dir.join("home/.claude")).unwrap();
    std::fs::write(dir.join("home/.claude/settings.json"), r#"{"env":{"CLAUDE_CODE_EFFORT_LEVEL":"max"}}"#).unwrap();
    let _home = crate::procinfo::pin_home_in_test(dir.join("home"));
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let items = settings_with(&FIVE, "medium");
        // The adapter has said nothing of a door: the file wins, and the menu says so in one line, where it has no slider.
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &items);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-effort-forced") && !boxes.contains_key("chat-effort-card"), "no door: the line and no slider: {names:?}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        // The adapter says, when it starts, that it has the door: the slider is in the menu with a stop for each level, and the line is gone.
        cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::LevelDoor { open: true }], cx))).unwrap();
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &items);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-effort-card") && !boxes.contains_key("chat-effort-forced"), "the door: the slider and no line: {names:?}");
        assert_eq!(names_with(&boxes, "chat-effort-stop-").len(), 5, "a stop for each of the agent's levels: {names:?}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    let _ = std::fs::remove_dir_all(&dir);
}

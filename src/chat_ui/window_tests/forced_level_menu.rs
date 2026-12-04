//! The model's first menu of Claude Code where the person's own settings force a level of effort (`fix294_claude_forced_level_respected`, which took out build196's door; A635, A656, A675): the
//! Thread does not try to beat the file, so the chip says the level that is in force, and the menu has no slider and says in one quiet line where the level is set.

use super::effort_card::{FIVE, settings_with, without_motion};
use super::effort_menu_block::menu_as;
use super::*;

#[gpui_kit::test]
fn the_menu_of_claude_code_has_one_line_and_no_slider_where_the_persons_file_forces_max_and_the_chip_says_the_level(cx: &mut TestAppContext) {
    // MENDED to the new fact (rule 8): this had a second half where the adapter said that it had the door (`Event::LevelDoor`) and the slider came back. There is no door any more; the half that
    // stays is the line and no slider, and the chip says the level in force after the model's name.
    // The person's home is a folder of this run with a settings file of its own that forces `max`; it is the home of this thread before the window takes its lock, which
    // would put a throwaway home there.
    let dir = crate::testkit::scratch::dir("forced-level-menu");
    std::fs::create_dir_all(dir.join("home/.claude")).unwrap();
    std::fs::write(dir.join("home/.claude/settings.json"), r#"{"env":{"CLAUDE_CODE_EFFORT_LEVEL":"max"}}"#).unwrap();
    let _home = crate::testkit::procinfo::pin_home_in_test(dir.join("home"));
    let _environment = crate::testkit::vendors::forced_effort::pin_environment_in_test(&[]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let items = settings_with(&FIVE, "medium");
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &items);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-effort-forced") && !boxes.contains_key("chat-effort-card"), "the line and no slider: {names:?}");
        assert!(names_with(&boxes, "chat-effort-stop-").is_empty(), "no stop of a track either: {names:?}");
        assert!(boxes.contains_key("chat-model-level"), "the chip says the level in force after the model's name: {names:?}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    let _ = std::fs::remove_dir_all(&dir);
}

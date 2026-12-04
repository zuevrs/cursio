//! The model's first menu of Claude Code where the agent's own report says that its last turn ran at another level than the one that was set (`build203_claude_level_in_force`, items 2 and 3):
//! the chip says the level that ran and ONE quiet line under the block of the levels says so (`chat-effort-ran`, `Claude ran max`), while the slider stays the Thread's own. Where the turn ran at
//! the pick, where no report has come, where the pick was made after the report and for another agent, the menu is what it always was.

use super::effort_card::{FIVE, settings_with, without_motion};
use super::effort_menu_block::{menu_as, within};
use super::*;

type Box4 = (f32, f32, f32, f32);

/// The person's home for one test: a folder of this run, with the settings file of Claude's that `file` says (none: no file), held as the home of this thread before the window takes its lock
/// (which would put a throwaway home there), and the environment of the process held at nothing. A settings file of the machine that runs the test must not force a level here.
fn home(name: &str, file: Option<&str>) -> (PathBuf, crate::testkit::procinfo::HomePin, crate::testkit::vendors::forced_effort::EnvPin) {
    let dir = crate::testkit::scratch::dir(name);
    std::fs::create_dir_all(dir.join("home/.claude")).unwrap();
    if let Some(file) = file {
        std::fs::write(dir.join("home/.claude/settings.json"), file).unwrap();
    }
    let pinned = crate::testkit::procinfo::pin_home_in_test(dir.join("home"));
    (dir, pinned, crate::testkit::vendors::forced_effort::pin_environment_in_test(&[]))
}

/// The agent says what it is set to and then the level that its last turn ran at, as its hook does: the pane keeps the pick that stood then (`Terminal::hear_ran`).
fn turn_ran_at(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, who: &str, items: &[chat::Setting], level: &str) {
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
            terminal.hear_ran(Some(level.to_string()));
        });
    })
    .unwrap();
}

/// What the chip of the model says after its name: the level, in the Thread's own words.
fn chip_level(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).setup(cx).footer.model.and_then(|model| crate::chat_ui::cards::level_words(&model)))
}

fn box_of(boxes: &std::collections::BTreeMap<String, Box4>, name: &str) -> Box4 {
    *boxes.get(name).unwrap_or_else(|| panic!("no {name} among {:?}", names_with(boxes, "chat-")))
}

#[gpui_kit::test]
fn a_turn_that_ran_above_the_pick_is_said_by_the_chip_and_by_one_quiet_line_under_the_slider(cx: &mut TestAppContext) {
    let (dir, _home, _environment) = home("ran-level-menu-above", None);
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let items = settings_with(&FIVE, "low");
        // No report has come: the menu is the one that it always was, and the chip says the pick.
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &items);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-effort-card") && !boxes.contains_key("chat-effort-ran"), "the slider and no line: {names:?}");
        assert_eq!(chip_level(cx, &view).as_deref(), Some("Low"));
        // Claude says that its turn ran at `max`: the chip says that, and one line under the block says it in words.
        turn_ran_at(cx, handle, &terminal, "Claude Code", &items, "max");
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &items);
        let names = names_with(&boxes, "chat-");
        let (menu, card, line) = (box_of(&boxes, "chat-model-menu"), box_of(&boxes, "chat-effort-card"), box_of(&boxes, "chat-effort-ran"));
        assert!(within(card, menu) && within(line, menu), "the block and the line are inside the one panel: {card:?} {line:?} {menu:?}");
        assert!(line.1 >= card.1 + card.3 - 0.5, "the line stands under the block: {card:?} {line:?}");
        assert!(line.3 < 40.0, "one quiet line, a hand's breadth of ink: {line:?}");
        assert!(!boxes.contains_key("chat-effort-forced") && !names_with(&boxes, "chat-effort-stop-").is_empty(), "no force, and the slider stays the pick's: {names:?}");
        assert!(boxes.contains_key("chat-model-level"), "the chip says a level after the model's name: {names:?}");
        assert_eq!(chip_level(cx, &view).as_deref(), Some("Max"), "the level that ran");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_turn_that_ran_where_nothing_was_set_is_said_too_and_the_slider_stays(cx: &mut TestAppContext) {
    let (dir, _home, _environment) = home("ran-level-menu-default", None);
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let items = settings_with(&FIVE, "default");
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &items);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-effort-card") && !boxes.contains_key("chat-effort-ran"), "nothing set and nothing said yet: {names:?}");
        assert_eq!(chip_level(cx, &view), None, "the chip says no level");
        // The agent says that its turn ran at `max` (a file that is not read here sets it): the line and the chip say so, and the slider is still the Thread's own.
        turn_ran_at(cx, handle, &terminal, "Claude Code", &items, "max");
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &items);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-effort-ran") && boxes.contains_key("chat-effort-card"), "the line, and the slider stays: {names:?}");
        assert_eq!(chip_level(cx, &view).as_deref(), Some("Max"), "the level that ran");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_turn_that_ran_at_the_pick_and_a_pick_made_since_leave_the_menu_as_it_was(cx: &mut TestAppContext) {
    let (dir, _home, _environment) = home("ran-level-menu-equal", None);
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let low = settings_with(&FIVE, "low");
        turn_ran_at(cx, handle, &terminal, "Claude Code", &low, "low");
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &low);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-effort-card") && !boxes.contains_key("chat-effort-ran"), "it ran what was set: the slider and no line: {names:?}");
        assert_eq!(chip_level(cx, &view).as_deref(), Some("Low"));
        // It says `max` under `low`, and the line stands, so that the step after it proves something.
        turn_ran_at(cx, handle, &terminal, "Claude Code", &low, "max");
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &low);
        assert!(boxes.contains_key("chat-effort-ran"), "the line stands under the pick that the report came under: {:?}", names_with(&boxes, "chat-"));
        // The person picks `high` after that: the turn that ran before the pick is none of the new pick's business.
        let high = settings_with(&FIVE, "high");
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &high);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-effort-card") && !boxes.contains_key("chat-effort-ran"), "a pick made since the report: {names:?}");
        assert_eq!(chip_level(cx, &view).as_deref(), Some("High"));
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn another_agent_is_never_told_what_claude_ran(cx: &mut TestAppContext) {
    let (dir, _home, _environment) = home("ran-level-menu-another", None);
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let items = settings_with(&FIVE, "low");
        turn_ran_at(cx, handle, &terminal, "Codex", &items, "max");
        let boxes = menu_as(cx, handle, &terminal, &view, "Codex", &items);
        let names = names_with(&boxes, "chat-");
        assert!(!boxes.contains_key("chat-effort-ran") && !boxes.contains_key("chat-effort-forced"), "nothing of Claude's is said for Codex: {names:?}");
        assert_eq!(chip_level(cx, &view).as_deref(), Some("Low"), "the chip says the pick");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_level_forced_by_the_file_keeps_its_line_and_a_turn_that_ran_otherwise_adds_one_under_it(cx: &mut TestAppContext) {
    let (dir, _home, _environment) = home("ran-level-menu-file", Some(r#"{"env":{"CLAUDE_CODE_EFFORT_LEVEL":"high"}}"#));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let items = settings_with(&FIVE, "medium");
        // It ran what the file forces: the line of the force and nothing under it, and the chip says the level in force.
        turn_ran_at(cx, handle, &terminal, "Claude Code", &items, "high");
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &items);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-effort-forced") && !boxes.contains_key("chat-effort-ran") && !boxes.contains_key("chat-effort-card"), "{names:?}");
        assert_eq!(chip_level(cx, &view).as_deref(), Some("High"));
        // It says `max` (a file that outranks this one, a project's own): the chip says that, the line of the force stays and one more stands under it.
        turn_ran_at(cx, handle, &terminal, "Claude Code", &items, "max");
        let boxes = menu_as(cx, handle, &terminal, &view, "Claude Code", &items);
        let names = names_with(&boxes, "chat-");
        let (menu, forced, line) = (box_of(&boxes, "chat-model-menu"), box_of(&boxes, "chat-effort-forced"), box_of(&boxes, "chat-effort-ran"));
        assert!(within(forced, menu) && within(line, menu), "both lines are inside the one panel: {forced:?} {line:?} {menu:?}");
        assert!(line.1 >= forced.1 + forced.3 - 0.5, "the new line stands under the line of the force: {forced:?} {line:?}");
        assert!(!boxes.contains_key("chat-effort-card"), "a forced level has no slider and the line does not bring one: {names:?}");
        assert_eq!(chip_level(cx, &view).as_deref(), Some("Max"), "the level that ran");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    let _ = std::fs::remove_dir_all(&dir);
}

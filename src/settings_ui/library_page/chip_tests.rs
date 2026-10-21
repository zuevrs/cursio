//! What the chips under a skill or a server say (`P2-6`): what a press does or that it was done, with the agent's name, and "not
//! found" only for an agent whose program is missing, which has no chip and is named once by the note under the list.

use super::*;
use crate::settings_ui::window_tests::{drawn, said, settings_window};
use gpui_kit::TestAppContext;

#[test]
fn a_chip_says_what_a_press_does_in_each_state_that_has_a_chip() {
    for (agent, has, words) in [
        (Who::Claude, Has::Not, "Give to Claude Code"),
        (Who::Codex, Has::Installed, "Given to Codex"),
        (Who::Cursor, Has::Different("a file of its own is there".to_string()), "Changed in Cursor Agent"),
    ] {
        assert_eq!(chip_words(agent, &has), words);
        // The word that scripts read (`library skill NAME: claude not installed`) is the library's and stays; the chip's is not it.
        assert!(!words.to_lowercase().contains("installed"), "{words}");
    }
}

#[gpui_kit::test]
fn the_chips_of_a_skill_are_one_for_each_agent_that_is_here_and_the_ones_that_are_not_are_said_once_as_not_found(cx: &mut TestAppContext) {
    let home = std::env::temp_dir().join(format!("cursio-library-chips-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("a home to read");
    set_test_library_home(Some(home.clone()));
    let (_guard, handle, view) = settings_window(cx, Page::Library, &Config::default());
    // What was read of the empty home is in before the rows of this test are: a later read would put its own over them.
    cx.background_executor.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            // omp and pi have no folder here: they are the programs that are missing. dsh is one of the library's agents since
            // `fix16_agent_dsh_gemini`, so it is here too (three that are missing are said as a number, not as names).
            view.library.here = vec![Who::Claude, Who::Codex, Who::Cursor, Who::Gemini, Who::OpenCode, Who::Dsh];
            view.library.skills = vec![SkillRow {
                name: "review".to_string(),
                about: "Reads a change before it is merged".to_string(),
                chips: vec![
                    (Who::Claude, Has::Not),
                    (Who::Codex, Has::Installed),
                    (Who::Cursor, Has::Different("a skill of its own is there".to_string())),
                ],
            }];
            cx.notify();
        })
    })
    .expect("the window is open");
    let boxes = drawn(cx, handle);

    // One chip for each agent that is here, and each says what a press does.
    for agent in ["claude", "codex", "cursor"] {
        assert!(boxes.has(&format!("library-chip-skill-review-{agent}")), "no chip for {agent}");
    }
    let seen = said(cx, &view);
    assert!(
        seen.contains("library chips review: Give to Claude Code | Given to Codex | Changed in Cursor Agent"),
        "what the chips say: {seen}"
    );
    // "Not installed" is gone from what a chip says: it read as the program being absent.
    let line = seen.lines().find(|line| line.contains("library chips review")).unwrap_or_default();
    assert!(!line.contains("installed"), "{line}");
    // The programs that are missing have no chip, and the page says "not found" once, for them.
    assert!(!boxes.has("library-chip-skill-review-omp") && !boxes.has("library-chip-skill-review-pi"));
    let note = cx.update(|cx| view.read(cx).library_servers_note());
    assert_eq!(note.as_deref(), Some("Not found on this Mac: omp, pi"));

    set_test_library_home(None);
    let _ = std::fs::remove_dir_all(&home);
}

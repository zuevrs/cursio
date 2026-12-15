//! Settings: what is typed in one of the three text areas and not kept yet is written to a draft after a pause, and the window after a kill starts the area with it (`typed_kept.rs`). A killed
//! window sends no word of the keyboard leaving and is not asked for its owed picks (`typed_picks`), so the words of a text that took minutes to write went with it.

use super::*;
use crate::scrollsave;
use crate::testkit::scrollsave::use_test_draft_dir;
use ask_words::Ask;
use typed_kept::Area;

/// Long enough for the pause that the words are written after.
fn pause(cx: &mut TestAppContext) {
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
}

/// The words that the draft of an area holds.
fn draft(area: Area) -> Option<String> {
    scrollsave::read_draft_in(&scrollsave::draft_state_dir().expect("a folder of drafts"), &[area.key()])
}

#[gpui_kit::test]
fn words_typed_and_not_kept_are_in_a_draft_after_a_pause_and_the_window_after_a_kill_starts_with_them(cx: &mut TestAppContext) {
    let _drafts = use_test_draft_dir("settings-typed");
    let _guard = lock_window();
    let (handle, view) = settings_window_held(cx, Page::Agents, &Config::default());
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_custom_instructions("Answer in French.", window, cx);
            view.type_ask_words(Ask::Commit, "Commit in small steps.", window, cx);
        })
    })
    .expect("the window is open");
    assert_eq!(draft(Area::Instructions), None, "words that were typed this moment wait for a pause");
    pause(cx);
    assert_eq!(draft(Area::Instructions).as_deref(), Some("Answer in French."));
    assert_eq!(draft(Area::Ask(Ask::Commit)).as_deref(), Some("Commit in small steps."));
    assert_eq!(draft(Area::Ask(Ask::PullRequest)), None, "an area where nothing was typed has no draft");

    // The window is killed: nothing of it is put away, and the file of Settings says what it said. The window after it starts with the words, ready to be kept.
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    let (next, again) = settings_window_held(cx, Page::Agents, &Config::default());
    drawn(cx, next);
    let owed = cx.update(|cx| again.read(cx).typed_picks(cx));
    assert_eq!(owed, [Pick::CustomInstructions("Answer in French.".to_string()), Pick::CommitAsk("Commit in small steps.".to_string())]);
    cx.update_window(next, |_, window, _| window.remove_window()).expect("the window is open");
}

#[gpui_kit::test]
fn the_draft_goes_when_the_file_of_settings_says_the_words(cx: &mut TestAppContext) {
    let _drafts = use_test_draft_dir("settings-typed-kept");
    let _guard = lock_window();
    let (handle, view) = settings_window_held(cx, Page::Agents, &Config::default());
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_custom_instructions("Answer in French.", window, cx))).expect("the window is open");
    pause(cx);
    assert!(draft(Area::Instructions).is_some(), "typed and not kept: a draft");

    // The shell has written the words (`Use`, or the keyboard leaving) and tells the window what the file says now.
    let kept = Config { custom_instructions: "Answer in French.".to_string(), ..Config::default() };
    cx.update(|cx| view.update(cx, |view, cx| view.show(&kept, ThemeChoice::Auto, cx)));
    pause(cx);
    assert_eq!(draft(Area::Instructions), None, "what the file says is nobody's draft");
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
}

//! `/settings` typed in a Thread of omp (`chat_offer::Sheet::Settings`, `build66_omp_overlays` o6): the sheet of omp's settings that this window has had
//! since b289 opens, in any case and with words after it, and nothing is said to the model. The exact `/settings` was the door of `send` already
//! (`omp_sheet_doors`); the others went to the quiet note that says the command is a screen of omp's terminal. No omp is run: its `config` is a stand-in.

use super::omp_sheet_kit::StandInOmp;
use super::*;

fn omp_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) }];
    events.extend(one_turn());
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

fn is_open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).omp_settings_report(cx).is_some()
    })
    .unwrap()
}

#[gpui_kit::test]
fn typed_settings_in_any_case_or_with_words_opens_the_sheet_and_says_nothing_to_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    let stand_in = StandInOmp::new();
    let _in_place = crate::chat_ui::stand_in_for_omp(stand_in.runner());
    for text in ["/Settings", "/settings theme", "/settings"] {
        forget_told();
        cx.update_window(handle, |_, window, cx| write_and_send(&view, text, window, cx)).unwrap();
        assert!(is_open(cx, handle, &view), "{text}: the sheet of omp's settings is open");
        assert!(said_so().is_empty(), "{text}: nothing is said to the agent: {:?}", said_so());
        cx.update_window(handle, |_, _, cx| {
            assert!(quiet_notes(&terminal, cx).is_empty(), "{text}: the sheet is the answer, no note says where the command is: {:?}", quiet_notes(&terminal, cx));
            assert_eq!(view.read(cx).draft(cx), "", "{text}: the field is emptied, as for any command that was run");
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_omp_settings(window, cx))).unwrap();
        assert!(!is_open(cx, handle, &view), "{text}: and it is put away");
    }
}

#[gpui_kit::test]
fn a_thread_of_another_agent_keeps_the_way_that_typed_settings_had(cx: &mut TestAppContext) {
    let mut events = vec![Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: true, session: Some("s-dsh".into()) }];
    events.extend(one_turn());
    let (_guard, handle, terminal, view) = slash_window(cx, events);
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/settings now", window, cx)).unwrap();
    assert!(!is_open(cx, handle, &view), "dsh has no sheet of omp's");
    cx.update_window(handle, |_, _, cx| {
        let notes = quiet_notes(&terminal, cx);
        assert!(notes.iter().any(|note| note.starts_with("/settings is ")), "the command says where it is, as before: {notes:?}");
    })
    .unwrap();
    assert!(said_so().is_empty(), "and is not said to the model: {:?}", said_so());
}

#[gpui_kit::test]
fn the_exact_word_and_the_typed_one_reach_one_function_and_open_one_sheet(cx: &mut TestAppContext) {
    // `send` took the exact `/settings` before anything else and opened the sheet by a way of its own, while the same word with others after it went
    // through `Said::Sheet`: two doors to one sheet (found by `build66_omp_overlays`, mended in q1 of `build72_omp_windows_2`). Both end in
    // `open_settings_by_command` now, and each way goes through it once and only once.
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let stand_in = StandInOmp::new();
    let _in_place = crate::chat_ui::stand_in_for_omp(stand_in.runner());
    for text in ["/settings", "/Settings", "/settings theme", "/settings  "] {
        let before = crate::chat_ui::omp_sheets::settings_door_calls();
        forget_told();
        cx.update_window(handle, |_, window, cx| write_and_send(&view, text, window, cx)).unwrap();
        assert!(is_open(cx, handle, &view), "{text}: the sheet is open");
        assert_eq!(crate::chat_ui::omp_sheets::settings_door_calls(), before + 1, "{text}: through the one function, once");
        assert!(said_so().is_empty(), "{text}: nothing is said to the agent");
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_omp_settings(window, cx))).unwrap();
        assert!(!is_open(cx, handle, &view), "{text}: put away");
    }
}

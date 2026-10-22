//! A click beside a settings sheet of a Thread puts the sheet away, and the keyboard is in the Thread afterwards, not in the sheet that is gone.
//!
//! It is the fault of the sheets of a task (`workspace::tasks::click_away_tests`): the root of a sheet tracks its focus handle, and GPUI gives the
//! focus to a tracked element after the element's own listeners have run, so the keyboard that the Thread had been given back was taken into the
//! handle of the sheet that was gone, and nothing typed went anywhere until the next click on the field.

use super::agent_sheet::{is_open, open, thread_of};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::omp_config::{Error, Out, Runner};
use std::sync::Arc;

/// A press and a let-go of the left button at the top left of the window, which is the scrim beside the card (the card stands in the middle).
fn click_beside_the_card(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(px(4.0), px(4.0));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

/// An omp that has one setting and nothing else to say.
struct OneSetting;

impl Runner for OneSetting {
    fn run(&self, args: &[String]) -> Result<Out, Error> {
        let strs: Vec<&str> = args.iter().map(String::as_str).collect();
        let stdout = match strs.as_slice() {
            ["config", "list", "--json"] => r#"{"theme.dark":{"type":"string","value":"gruvbox","description":"Theme file for dark mode"}}"#,
            ["config", "list"] => "[appearance]\n  theme.dark = gruvbox (Theme file for dark mode)\n",
            _ => "",
        };
        Ok(Out { status: 0, stdout: stdout.to_string(), stderr: String::new() })
    }
}

#[gpui_kit::test]
fn a_click_beside_the_settings_sheet_of_an_agent_puts_it_away_and_the_keyboard_is_in_the_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("click-away");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Claude Code", &home);
    open(cx, handle, &view);
    assert!(is_open(cx, handle, &view), "the sheet is open");
    click_beside_the_card(cx, handle);
    assert!(!is_open(cx, handle, &view), "the click beside the card puts the sheet away");
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).focus.is_focused(window), "the keyboard is in the Thread again, not in the sheet that is gone");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_click_beside_the_omp_sheet_puts_it_away_and_the_keyboard_is_in_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) }], cx);
        });
        let runner: Arc<dyn Runner + Send + Sync> = Arc::new(OneSetting);
        view.update(cx, |view, cx| view.open_omp_settings_with_runner(runner, None, None, window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).omp_settings_report(cx).is_some(), "the sheet is open");
    })
    .unwrap();
    click_beside_the_card(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).omp_settings_report(cx).is_none(), "the click beside the card puts the sheet away");
        assert!(view.read(cx).focus.is_focused(window), "the keyboard is in the Thread again, not in the sheet that is gone");
    })
    .unwrap();
}

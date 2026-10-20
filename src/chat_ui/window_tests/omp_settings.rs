use super::*;
use crate::omp_config::{Error, Out, Runner};
use std::sync::{Arc, Mutex};

struct StandInOmpRunner {
    calls: Mutex<Vec<Vec<String>>>,
}

impl StandInOmpRunner {
    fn new() -> Self {
        Self { calls: Mutex::new(Vec::new()) }
    }

    fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }
}

impl Runner for StandInOmpRunner {
    fn run(&self, args: &[String]) -> Result<Out, Error> {
        self.calls.lock().unwrap().push(args.to_vec());
        let strs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = match strs.as_slice() {
            ["config", "list", "--json"] => {
                r#"{"theme.dark":{"type":"string","value":"gruvbox","description":"Theme file for dark mode"}}"#
            }
            ["config", "list"] => "[appearance]\n  theme.dark = gruvbox (Theme file for dark mode)\n",
            ["config", "reset", "theme.dark", "--json"] => r#"{"key":"theme.dark","value":"dark"}"#,
            other => {
                return Ok(Out {
                    status: 1,
                    stdout: String::new(),
                    stderr: format!("unexpected args: {other:?}"),
                });
            }
        };
        Ok(Out { status: 0, stdout: out.to_string(), stderr: String::new() })
    }
}

#[gpui_kit::test]
fn clearing_a_text_setting_in_the_omp_sheet_calls_reset_and_shows_its_default(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(crate::app::bind_keys);
    let runner = Arc::new(StandInOmpRunner::new());
    let runner_dyn: Arc<dyn Runner + Send + Sync> = runner.clone();

    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) }],
                cx,
            );
        });
        view.update(cx, |view, cx| {
            view.open_omp_settings_with_runner(runner_dyn, None, None, window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();

    // A Thread's sheet begins on the Model tab (`omp_sheet_start`), and `theme.dark` is in Appearance: the person goes there first.
    super::omp_sheet_kit::click(cx, handle, "omp-tab-appearance");

    // Open the inline editor on `theme.dark` with Down arrow + Enter, clear the text, and submit with Enter.
    cx.update_window(handle, |_, window, cx| {
        let report = view.read(cx).omp_settings_report(cx).expect("sheet open");
        assert!(
            report.contains(r#"omp row theme.dark: Theme › Dark = "gruvbox", idle"#),
            "before clearing, theme.dark shows gruvbox:\n{report}"
        );
        window.press("down", cx);
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        let editing = view.read(cx).omp_settings_report(cx).expect("sheet open");
        assert!(editing.contains("omp editing: theme.dark"), "Enter opened the field for theme.dark:\n{editing}");
        window.press("backspace", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();

    let calls = runner.calls();
    assert!(
        calls.contains(&vec!["config".into(), "reset".into(), "theme.dark".into(), "--json".into()]),
        "clearing a non-empty text setting must call `omp config reset theme.dark --json`, got calls: {calls:?}"
    );
    assert!(
        !calls.iter().any(|c| c.get(1).map(String::as_str) == Some("set")),
        "clearing a text setting must not call `omp config set`, got calls: {calls:?}"
    );

    cx.update_window(handle, |_, _, cx| {
        let report = view.read(cx).omp_settings_report(cx).expect("sheet open");
        assert!(
            report.contains(r#"omp row theme.dark: Theme › Dark = "dark", saved"#),
            "after reset completes, theme.dark shows its default (`dark`, saved):\n{report}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn omp_settings_sheet_foot_says_at_once_for_native_rpc_thread_and_from_the_next_thread_for_acp_fallback(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(crate::app::bind_keys);
    let runner: Arc<dyn Runner + Send + Sync> = Arc::new(StandInOmpRunner::new());

    // 1. Native `omp --mode rpc` thread (`Rewindable { can: true }`) -> foot says "at once".
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) },
                    Event::Rewindable { can: true },
                ],
                cx,
            );
        });
        view.update(cx, |view, cx| {
            view.open_omp_settings_with_runner(runner.clone(), None, None, window, cx);
        });
        window.render_frame(cx);
        let report = view.read(cx).omp_settings_report(cx).expect("sheet open");
        assert!(
            report.contains("a running thread picks changes up at once"),
            "native omp --mode rpc thread must say 'at once' in foot:\n{report}"
        );
        view.update(cx, |view, cx| view.close_omp_settings(window, cx));
    })
    .unwrap();
    cx.run_until_parked();

    // 2. Fallback `omp acp` thread (`Rewindable { can: false }`) -> foot says "from the next thread".
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Rewindable { can: false }], cx);
        });
        view.update(cx, |view, cx| {
            view.open_omp_settings_with_runner(runner, None, None, window, cx);
        });
        window.render_frame(cx);
        let report = view.read(cx).omp_settings_report(cx).expect("sheet open");
        assert!(
            report.contains("a running thread picks changes up from the next thread"),
            "fallback omp acp thread must say 'from the next thread' in foot:\n{report}"
        );
    })
    .unwrap();
}

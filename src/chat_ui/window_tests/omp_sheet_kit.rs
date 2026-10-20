//! What the window tests of the sheet of omp's settings share: an `omp config` that is a stand-in (it lists a few settings in four tabs
//! and takes every change), the way to open the sheet over a Thread of omp, and a click on what the sheet drew by its name.

use super::*;
use crate::omp_config::{Error, Out, Runner};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The `omp config` of these tests: it lists a setting or two in Appearance, Model, Shell and Tools, and answers every `set` and `reset`
/// with the value that was asked. What it was asked is in `calls`.
pub(super) struct StandInOmp {
    calls: Mutex<Vec<Vec<String>>>,
}

impl StandInOmp {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self { calls: Mutex::new(Vec::new()) })
    }

    pub(super) fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }

    /// The same, as the `Runner` that a sheet is opened with.
    pub(super) fn runner(self: &Arc<Self>) -> Arc<dyn Runner + Send + Sync> {
        self.clone()
    }
}

const LIST_JSON: &str = r#"{
  "theme.dark": {"type": "string", "value": "gruvbox", "description": "Theme file for dark mode"},
  "defaultThinkingLevel": {"type": "enum", "value": "high", "description": "How much the model thinks by default"},
  "prewalk.enabled": {"type": "boolean", "value": false, "description": "Walk the project before the first message"},
  "shell.timeout": {"type": "number", "value": 120, "description": "Default shell command timeout in seconds"},
  "edit.mode": {"type": "enum", "value": "replace", "description": "Default file editing mode"}
}"#;

const LIST_TEXT: &str = "[appearance]\n  theme.dark = gruvbox (string)\n\n[model]\n  defaultThinkingLevel = high (minimal|low|medium|high|xhigh|max|auto)\n  prewalk.enabled = false (boolean)\n\n[shell]\n  shell.timeout = 120 (number)\n\n[tools]\n  edit.mode = replace (replace|patch|hashline|vim|apply|diff)\n";

impl Runner for StandInOmp {
    fn run(&self, args: &[String]) -> Result<Out, Error> {
        self.calls.lock().unwrap().push(args.to_vec());
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let stdout = match words.as_slice() {
            ["config", "list", "--json"] => LIST_JSON.to_string(),
            ["config", "list"] => LIST_TEXT.to_string(),
            ["config", "set", id, value, "--json"] => format!(r#"{{"key":"{id}","value":"{value}"}}"#),
            ["config", "reset", id, "--json"] => format!(r#"{{"key":"{id}","value":"dark"}}"#),
            other => {
                return Ok(Out { status: 1, stdout: String::new(), stderr: format!("unexpected args: {other:?}") });
            }
        };
        Ok(Out { status: 0, stdout, stderr: String::new() })
    }
}

/// The agent of the Thread says it is omp: the sheet is for its settings.
pub(super) fn as_omp(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>) {
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) }], cx);
        });
    })
    .unwrap();
}

/// The sheet is opened over the Thread with this runner and has read the settings (the stand-in answers at once).
pub(super) fn open_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, runner: Arc<dyn Runner + Send + Sync>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_omp_settings_with_runner(runner, None, None, window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

/// The same, over a Thread whose profile is the folder `dir` (omp's own folder on this computer, where `config.yml` is): the roles are
/// the ones that file names, and are written into it.
pub(super) fn open_sheet_over(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ChatView>,
    dir: &Path,
    runner: Arc<dyn Runner + Send + Sync>,
) {
    cx.update_window(handle, |_, window, cx| {
        crate::acp::omp_rpc::with_test_omp_agent_dir(dir, || {
            view.update(cx, |view, cx| view.open_omp_settings_with_runner(runner, None, None, window, cx));
        });
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

/// A folder of this run's own that holds the `config.yml` of an omp profile.
pub(super) fn a_profile(name: &str, config: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-omp-sheet-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.yml"), config).unwrap();
    dir
}

/// What the agent says of its models: the option `model`, with these ids as its choices (the first is the one in use).
pub(super) fn offering(models: &[&str]) -> Event {
    let choose = |id: &str| crate::chat::Choose { value: id.to_string(), name: id.to_string(), note: String::new(), group: String::new() };
    Event::Settings {
        items: vec![crate::chat::Setting {
            id: "model".into(),
            name: "Model".into(),
            category: "model".into(),
            current: models.first().map(|id| id.to_string()).unwrap_or_default(),
            choices: models.iter().map(|id| choose(id)).collect(),
            note: String::new(),
        }],
    }
}

/// The sheet put away, as Esc or its close button does.
pub(super) fn close_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.close_omp_settings(window, cx));
        window.render_frame(cx);
    })
    .unwrap();
}

/// What the sheet says of itself (`ChatView::omp_settings_report`); the test fails when the sheet is shut.
pub(super) fn report(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, _, cx| view.read(cx).omp_settings_report(cx).expect("the sheet is open")).unwrap()
}

/// A click on the middle of the control that the last frame drew under this name, through the window's own input path.
pub(super) fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
        let position = gpui_kit::point(px(x), px(y));
        let (button, modifiers) = (gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }), cx);
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button, position, modifiers, click_count: 1 }), cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

/// Whether the last frame drew a control of this name.
pub(super) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::centre(name).is_some()
    })
    .unwrap()
}

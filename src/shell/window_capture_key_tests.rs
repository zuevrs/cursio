//! The key that takes the window in front, in the window's shell (b2604, a): off until the person switches it on, and then the picture of the app in front is made off the window's
//! thread and what became of it is said. A scripted shell has a screen that is not there (`window_capture::StandIn`), so nothing is asked of macOS and no real picture is taken, and the
//! key is not asked of the system (`Shell::register_shortcuts` is not run for it).

use super::window_capture_key::wanted;
use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::sync::Arc;

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The key, as the window's shell takes it up, and the capture it starts is let run to its end.
fn press(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.command(Command::CaptureWindow, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What the shell kept of the last press: the picture that was made, and the words said of it on the pill.
fn kept(cx: &mut TestAppContext, o: &Opened) -> (Option<std::path::PathBuf>, Option<String>) {
    o.shell.read_with(cx, |shell, _| (shell.capture.last.clone(), shell.capture.said.clone()))
}

#[gpui_kit::test]
fn the_key_does_nothing_while_the_capture_is_off_and_that_is_how_the_config_starts(cx: &mut TestAppContext) {
    let config = Config::default();
    assert!(!config.capture.enabled, "off until a person switches it on");
    let o = opened(cx, config);
    press(cx, &o);
    assert_eq!(kept(cx, &o), (None, None), "no picture was made and nothing was said");
}

#[gpui_kit::test]
fn switched_on_the_key_makes_the_picture_of_the_app_in_front_and_says_where_it_went(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.capture.enabled = true;
    let o = opened(cx, config);
    press(cx, &o);
    let (path, words) = kept(cx, &o);
    let path = path.expect("a picture was made");
    assert!(path.starts_with(crate::window_capture::directory()), "kept in the folder of the captures: {path:?}");
    let bytes = std::fs::read(&path).expect("the picture is on the disk");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "a PNG");
    // Notes is the app in front of the stand-in screen, and Cursio's own window lies above it: the picture is the Notes window, not the window of the person's own app.
    let words = words.unwrap_or_default();
    assert!(words.contains("Notes") && !words.contains("Cursio"), "what was said names the app of the window: {words}");
    // Nothing is sent by it: the line of the pill is a notice or a trouble, and the picture waits where it is for the person to say what it is about.
    assert!(path.exists());
}

#[test]
fn the_system_is_asked_for_the_key_only_while_the_capture_is_on_and_has_one() {
    let mut config = Config::default();
    assert_eq!(wanted(&config), Ok(None), "off: the key is not taken from another program");
    config.capture.enabled = true;
    let key = wanted(&config).unwrap().expect("on: the key that the config says");
    assert_eq!(key.describe(), hotkey::parse(crate::config::CAPTURE_KEY).unwrap().describe());
    config.capture.key = "  ".to_string();
    assert_eq!(wanted(&config), Ok(None), "no key is no key to ask for");
    config.capture.key = "ctrl-alt-q-z".to_string();
    let why = wanted(&config).unwrap_err();
    assert!(!why.is_empty() && !why.contains("os error"), "a key that is not one says why: {why:?}");
    config.capture.enabled = false;
    assert_eq!(wanted(&config), Ok(None), "off says nothing of a key that is wrong");
}

#[gpui_kit::test]
fn the_words_of_the_window_asked_for_without_the_leave_to_read_other_apps_leave_the_picture_alone_and_the_pill_says_why(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.capture.enabled = true;
    config.capture.text = true;
    let o = opened(cx, config);
    o.shell.update(cx, |shell, _| shell.capture.eyes = Arc::new(crate::window_capture::StandIn { reading: false, ..crate::window_capture::StandIn::sample() }));
    press(cx, &o);
    let (path, words) = kept(cx, &o);
    assert!(path.is_some_and(|path| path.exists()), "the picture was made all the same");
    let words = words.unwrap_or_default();
    assert!(words.contains("Notes") && words.contains("without its text"), "the pill says what happened to the words: {words}");

    // The lock of the windows is one for the process and is not taken twice by one test: this window lets go of it before the next opens.
    drop(o);
    // With the leave, and with the words switched off, the pill has nothing to add.
    for (text, reading) in [(true, true), (false, false)] {
        let mut config = Config::default();
        config.capture.enabled = true;
        config.capture.text = text;
        let o = opened(cx, config);
        o.shell.update(cx, |shell, _| shell.capture.eyes = Arc::new(crate::window_capture::StandIn { reading, ..crate::window_capture::StandIn::sample() }));
        press(cx, &o);
        let words = kept(cx, &o).1.unwrap_or_default();
        assert!(words.contains("Notes") && !words.contains("without its text"), "text {text}, reading {reading}: {words}");
    }
}

/// How many times one press of the key asked for the tone, on a shell made with this config and, where one is given, this screen.
fn chimes_after_a_press(cx: &mut TestAppContext, config: Config, eyes: Option<Arc<dyn crate::window_capture::Eyes>>) -> usize {
    let o = opened(cx, config);
    if let Some(eyes) = eyes {
        o.shell.update(cx, |shell, _| shell.capture.eyes = eyes);
    }
    press(cx, &o);
    o.shell.read_with(cx, |shell, _| shell.capture.chimes)
}

#[gpui_kit::test]
fn a_tone_says_that_the_picture_is_made_only_where_a_sound_of_the_notifications_is_on_and_only_when_it_is_made(cx: &mut TestAppContext) {
    let mut quiet = Config::default();
    quiet.capture.enabled = true;
    assert_eq!(chimes_after_a_press(cx, quiet.clone(), None), 0, "every sound is off as a file starts: the capture is as quiet as the rest");
    let mut loud = quiet;
    loud.notifications.done_sound = true;
    assert_eq!(chimes_after_a_press(cx, loud.clone(), None), 1, "one sound on: the picture that was made is told by a tone");
    let blind: Arc<dyn crate::window_capture::Eyes> = Arc::new(crate::window_capture::StandIn { recording: false, ..crate::window_capture::StandIn::sample() });
    assert_eq!(chimes_after_a_press(cx, loud, Some(blind)), 0, "a press that made no picture has no tone");
}

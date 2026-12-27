use super::keyboard_page::touch;
use super::*;

#[gpui_kit::test]
fn only_the_pair_explicitly_enabled_reaches_the_file(cx: &mut TestAppContext) {
    let mut text = "[voice]\nwindow_model = \"existing\"\n".to_string();
    let config = Config::parse(&text).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &config);
    let (picks, _subscription) = listen(cx, &view);
    let press = |cx: &mut TestAppContext, id| touch(cx, handle, &view, id);
    let fill = |cx: &mut TestAppContext, id, value: &str| {
        press(cx, id);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| assert!(view.type_in_focus(value, window, cx)))
        }).unwrap();
        drawn(cx, handle);
    };
    let mut save = |cx: &mut TestAppContext| {
        let pick = picks.borrow_mut().pop().unwrap();
        text = crate::config_edit::apply(&text, &pick.changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).unwrap();
        drawn(cx, handle);
        config.voice
    };

    fill(cx, "voice-conversation-port", "70000");
    fill(cx, "voice-conversation-model", "north/one");
    press(cx, "voice-conversation-apply");
    assert!(picks.borrow().is_empty());
    fill(cx, "voice-conversation-port", "41925");
    fill(cx, "voice-window-port", "36012");
    assert!(picks.borrow().is_empty());
    press(cx, "voice-conversation-apply");
    // Simulate a refused write. No change has come back from the file.
    picks.borrow_mut().pop().unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.fail("write refused".into(), cx)));
    drawn(cx, handle);
    press(cx, "voice-conversation-apply");
    let voice = save(cx);
    assert_eq!((voice.conversation_port, voice.conversation_model.as_str()), (41925, "north/one"));
    assert_eq!((voice.window_port, voice.window_model.as_str()), (0, "existing"));
    press(cx, "voice-window-apply");
    let voice = save(cx);
    assert_eq!((voice.window_port, voice.window_model.as_str()), (36012, "existing"));
    press(cx, "voice-conversation-disable");
    let voice = save(cx);
    assert_eq!((voice.conversation_port, voice.conversation_model.as_str()), (0, ""));
    assert_eq!((voice.window_port, voice.window_model.as_str()), (36012, "existing"));
    assert!(picks.borrow().is_empty());
}

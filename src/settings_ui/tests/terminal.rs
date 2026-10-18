use super::*;


#[test]
fn escape_in_history_file_or_fallback_defocuses_before_closing() {
    assert!(escape_defocuses_field(true, false));
    assert!(escape_defocuses_field(false, true));
    assert!(!escape_defocuses_field(false, false));
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn escape_in_history_file_and_fallback_keeps_text_and_defocuses_then_second_escape_closes(
    cx: &mut gpui_kit::TestAppContext,
) {
    use crate::theme::Appearance;
    use gpui_kit::WindowOptions;
    use std::cell::Cell;
    use std::rc::Rc;

    let closed = Rc::new(Cell::new(false));
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        let theme = Theme::new(Appearance::Dark);
        let mut config = Config::default();
        config.terminal.history_file = "~/.zsh_history".to_string();
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let view = cx.new(|cx| SettingsView::new(&config, theme, ThemeChoice::Auto, window, cx));
            let closed_flag = closed.clone();
            cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
                if matches!(event, SettingsEvent::Close) {
                    closed_flag.set(true);
                }
            })
            .detach();
            view
        })
        .expect("settings window")
    });

    let esc = KeyDownEvent {
        keystroke: gpui_kit::Keystroke::parse("escape").expect("escape"),
        is_held: false,
        prefer_character_input: false,
    };

    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // 1. Focus `history_file`: first Esc defocuses and keeps text; second Esc closes.
            let hf_focus = view.history_file.read(cx).focus.clone();
            window.focus(&hf_focus, cx);
            assert!(view.history_file.read(cx).focus.is_focused(window));
            view.key_down(&esc, window, cx);
            assert!(!view.history_file.read(cx).focus.is_focused(window));
            assert_eq!(view.history_file.read(cx).text(), "~/.zsh_history");
            assert!(!closed.get());

            // 2. Focus `fallback`: first Esc defocuses and keeps text; second Esc closes.
            let fb_text = view.fallback.read(cx).text().to_string();
            assert!(!fb_text.is_empty());
            let fb_focus = view.fallback.read(cx).focus.clone();
            window.focus(&fb_focus, cx);
            assert!(view.fallback.read(cx).focus.is_focused(window));
            view.key_down(&esc, window, cx);
            assert!(!view.fallback.read(cx).focus.is_focused(window));
            assert_eq!(view.fallback.read(cx).text(), fb_text);
            assert!(!closed.get());

            // 3. Second Esc when neither field has focus closes Settings.
            view.key_down(&esc, window, cx);
        });
    })
    .unwrap();
    assert!(closed.get());
}

#[test]
fn a_command_that_ends_has_one_name_and_one_number_and_the_rows_of_notifications_say_something() {
    assert_eq!(terminal_page::told_after_words(10), "Over 10 seconds, while Cursio is behind");
    assert_eq!(terminal_page::told_after_words(60), "Over 60 seconds, while Cursio is behind", "the number is the live one");
    assert_eq!(terminal_page::told_after_words(0), "Off in Notifications");
}


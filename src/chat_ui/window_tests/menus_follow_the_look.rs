//! The menu of a message that is open when the scheme changes (b329). Its rows are made with a copy of the colours of the scheme it was
//! opened in, so the Thread puts it away when it is told of a new one (`ChatView::set_theme`), as the omp sheet puts away its list; a menu
//! that stayed would have been the old scheme's rows over the new scheme's Thread.

use super::*;
use crate::chat::{Event, How};

#[gpui_kit::test]
fn the_menu_of_a_message_is_put_away_when_the_scheme_changes_and_one_opened_after_it_is_the_new_ones(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "an answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_theme(dark, cx));
        for _ in 0..3 {
            window.render_frame(cx);
        }
        view.update(cx, |view, cx| view.open_msg_menu(0, gpui_kit::point(px(80.0), px(80.0)), window, cx));
        assert!(view.read(cx).msg_menu.is_some(), "the menu of the first message is open");
    })
    .unwrap();
    // The same scheme again changes no colour, and the menu stays.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(dark, cx))).unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).msg_menu.is_some()), "a theme that is the same one puts nothing away");
    // Another scheme: the menu says it is let go and the Thread closes it, as it does for a click away.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(light, cx))).unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).msg_menu.is_none()), "the menu made in the old scheme is gone");
    // A menu that is opened now is made in the new one.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_msg_menu(0, gpui_kit::point(px(80.0), px(80.0)), window, cx));
        assert!(view.read(cx).msg_menu.is_some(), "a menu can be opened again");
    })
    .unwrap();
}

//! The text fields that a Thread keeps are told when the scheme changes (b304, fix95 p6): the field of its Find strip, which lives as long as the
//! Thread does, and the place to answer that a helper's row has while that helper asks in words. The model menu's field and the sheets' are told
//! already (`ChatView::set_theme`); these two were not, so after a switch of the scheme they drew the ink of the scheme they were made in.

use super::*;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use std::rc::Rc;

#[gpui_kit::test]
fn the_find_field_of_a_thread_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    assert_ne!(dark, light);
    let field = cx.update(|cx| view.read(cx).find_field.clone());
    for told in [light, dark] {
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(told, cx))).unwrap();
        assert_eq!(cx.update(|cx| field.read(cx).theme()), told, "the Find field is in the scheme that the Thread changed to");
    }
}

#[gpui_kit::test]
fn the_place_to_answer_a_helper_that_asks_in_words_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_theme(dark, cx));
        // A pane that asks and has no offers to press: its row has a well to write the answer in.
        let asking = Kin { pane: 5, name: "scout".into(), look: Look::Waiting, said: Some("Which folder?".into()), offers: None, how: None, mark: None, held: None };
        view.update(cx, |view, cx| {
            let bar = Bar::new(vec![asking], None);
            view.set_family_source(Rc::new(move |_| bar.clone()));
            cx.notify();
        });
        window.resize(gpui_kit::size(px(720.0), px(900.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        // The row is in the card of the chip `Agents` (build125), and the place to answer is made when the card opens.
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
    })
    .unwrap();
    let fields: Vec<Entity<Field>> = cx.update(|cx| view.read(cx).family_fields());
    assert_eq!(fields.len(), 1, "the row of the pane that asks in words keeps a field to answer in");
    for told in [light, dark] {
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(told, cx))).unwrap();
        assert_eq!(cx.update(|cx| fields[0].read(cx).theme()), told, "the place to answer is in the scheme that the Thread changed to");
    }
}

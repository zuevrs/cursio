//! The scaffold of the tests that draw the card: a window with the card over a state that the test changes as the shell changes it, and what the person does in it.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) struct Scene {
    pub(super) handle: AnyWindowHandle,
    pub(super) state: Entity<RailState>,
    pub(super) card: Entity<CardView>,
}

/// A window with the card of `shown` over a state that holds `agents`.
pub(super) fn scene(cx: &mut TestAppContext, shown: &Agent, agents: Vec<Agent>) -> Scene {
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents,
        card: Some(plain_card(shown.clone())),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let (handle, card) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
            .expect("the card's window")
    });
    Scene { handle, state, card }
}

/// The state shows `card` (none: no card), and a frame is drawn.
pub(super) fn show(cx: &mut TestAppContext, scene: &Scene, card: Option<Card>) {
    cx.update(|cx| {
        scene.state.update(cx, |state, cx| {
            state.card = card;
            cx.notify();
        })
    });
    cx.update_window(scene.handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

/// What the person types in the field, as the input method would.
pub(super) fn type_in(cx: &mut TestAppContext, scene: &Scene, text: &str) {
    cx.update_window(scene.handle, |_, window, cx| scene.card.update(cx, |card, cx| card.type_text(text, window, cx))).unwrap();
}

/// The words in the field, and where the caret is in them.
pub(super) fn held(cx: &mut TestAppContext, scene: &Scene) -> (String, usize) {
    cx.update(|cx| {
        let field = scene.card.read(cx).field.read(cx);
        (field.text().to_string(), field.caret(cx))
    })
}

/// The words in the field.
pub(super) fn said(cx: &mut TestAppContext, scene: &Scene) -> String {
    held(cx, scene).0
}

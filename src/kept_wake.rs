//! The window is asked to repaint when an answer that it keeps changed (`os_exec::Kept`): those answers come in on threads of their own, long after the draw that read the one before, so a draw
//! that said "not known yet" or an old word is drawn again once the new answer is in, and no timer of the window has to look at them.

use futures::StreamExt as _;
use gpui_kit::App;

/// Listens for the swaps of kept answers, once for the app. Every window is repainted for a swap, which is rare (an answer that says what it said before asks for nothing).
pub fn start(cx: &mut App) {
    let (tell, mut told) = futures::channel::mpsc::unbounded::<()>();
    crate::os_exec::kept::on_swap(move || tell.unbounded_send(()).is_ok());
    cx.spawn(async move |cx| {
        while told.next().await.is_some() {
            cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
}

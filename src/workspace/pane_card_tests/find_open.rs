//! The card that a pane's head opens when it is rested on does not come while the pane's own bar of the find is open: the bar stands under the head, where the card hangs, and a card of
//! 320 points at the pointer lay over its field and its buttons (the head says one thing at a time, `pane_view`).

use super::*;

/// The frame of the window as it stands.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

#[gpui_kit::test]
fn the_head_of_a_pane_whose_find_is_open_brings_no_card_over_the_bar(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx);
    drawn(cx, handle, "pane-proc-");
    let heads = spots(cx, handle, "pane-head-");
    let head = heads.get(&format!("pane-head-{SECOND}")).copied().expect("the head of the second pane is drawn");
    // Right of the head's middle, short of its buttons: where nothing of the head has a tip of its own.
    let at = (head[0] + head[2] * 0.55, head[1] + head[3] / 2.0);
    point_to(cx, handle, at);
    pass(cx, Duration::from_millis(1600));
    frame(cx, handle);
    assert!(crate::probe::drawn_of("tab-card-0").is_some(), "with no find open the pointer at rest on the head brings the card of its pane");

    // The find of that pane opens, as the key does it with the keyboard in the pane: the card goes in the frame that the bar comes.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.focus_pane(SECOND, window, cx);
            ws.run_command(Command::Find, window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    frame(cx, handle);
    let open = cx.update(|cx| workspace.read(cx).panes[&SECOND].view.read(cx).find.is_some());
    assert!(open, "the key opens the bar of the find of the pane that has the keyboard");
    assert!(crate::probe::drawn_of("tab-card-0").is_none(), "the card is gone while the bar is up");
    // The pointer rests where it was and nothing brings the card back over the bar.
    pass(cx, Duration::from_millis(1600));
    frame(cx, handle);
    assert!(crate::probe::drawn_of("tab-card-0").is_none(), "and none comes while the pointer rests on the head");
}

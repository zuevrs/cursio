//! The keys that page a Thread: `PageUp` and `PageDown` take the list a page, `Home` and `End` take it to the start and to the end. They work where the keyboard is on
//! the Thread and not in the text of its field, which has the same keys for itself (the caret a page up or down, to the start and to the end of a line): they are
//! bound in the context of the Thread only, and the field's are in a deeper one and win while it has the keyboard.
//!
//! What a key does to the list is the list's own (`MessageScrollerState::page_key`, `glide_to_start`, `glide_to_end`): a move that a press on its way goes on from, and
//! a cut where motion is not wanted. A page key that has nowhere to go (the list is at the end that way, or all of the Thread is in view) is not taken, and is left to
//! whoever is next in line, as the keys between messages are where there is no message to go to; `Home` and `End` are always the Thread's (except while the strip at
//! its side or the block of the levels in the model's menu has the keyboard, where they are its own; the strip has `PageUp` and `PageDown` for itself too), and where the
//! list is there already they put it there again and move nothing.

use super::*;

/// One of the four keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PageKey {
    Up,
    Down,
    Start,
    End,
}

impl ChatView {
    /// A page key as the window hears it. A sheet over the Thread has the keys for itself, and a key that moved nothing is passed on. The strip at the side
    /// has all four keys for itself while it has the keyboard (the first and the last of his messages, and a page of its ticks), and so has the block of the levels in
    /// the model's menu (Home and End: the first stop and the last): a bound key is asked before the keys of an element, so a key that is taken here would never reach it, and it is passed on.
    pub(super) fn page_by_key(&mut self, key: PageKey, window: &Window, cx: &mut Context<Self>) {
        if self.omp_sheet.is_some() || self.picker_sheet.is_some() {
            cx.propagate();
            return;
        }
        if crate::controls::stop_here(window).as_deref() == Some("history-rail") {
            cx.propagate();
            return;
        }
        // The block of the levels in the first menu of the model has Home and End for itself too (the first stop and the last): the menu is a popover of this view, so its keys come
        // through the Thread's context, and a bound key that is taken here would never reach the block's own.
        if matches!(key, PageKey::Start | PageKey::End) && window.context_stack().iter().any(|context| context.contains("EffortCard")) {
            cx.propagate();
            return;
        }
        let now = widgets::now();
        let took = self.list.update(cx, |list, cx| match key {
            PageKey::Up => list.page_key(false, now, cx),
            PageKey::Down => list.page_key(true, now, cx),
            PageKey::Start => list.glide_to_start(cx),
            PageKey::End => {
                list.glide_to_end(cx);
                true
            }
        });
        if took {
            // A move of the list is the reader's: a walk between messages that was on its way is over, and the mark of the one that was gone to goes with it.
            self.walk_let_go();
            cx.notify();
        } else {
            cx.propagate();
        }
    }
}

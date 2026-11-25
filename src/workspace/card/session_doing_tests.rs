//! The funnel of the Sessions list asks for the agents by how they stand (b3710): the ones that need the person, the ones at work, the ones that finished and were not looked
//! at, and the rest (an agent that is quiet, and every session that is over).

use super::session_archive_tests::{settle};
use super::*;
use crate::workspace::popover_kit::{spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// Words typed in the field of the head, as the person's own.
pub(super) fn type_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, words: &str) {
    spots(cx, handle, "session-");
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the panel has its filter");
        field.update(cx, |field, cx| field.preset(words, window, cx));
        view.update(cx, |_, cx| cx.notify());
    })
    .expect("the window is open");
    settle(cx, handle);
}

// DELETED (his A1089a, rule 8): the tests of rows of the Running group of the old panel at the left (and of the walks and fields that read them): no row of the group is drawn any more, a Thread at work is a row of the list's tabs.
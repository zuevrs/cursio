//! The query that picks a branch is made when the picker opens and is kept while it is open, so it is told when the scheme changes (b304, fix95
//! p6). It was told of nothing: a window that went from light to dark with the picker open drew the query in the ink of the scheme it was made in.

use super::*;
use crate::theme::{Appearance, schemes};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_query_of_the_branch_picker_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1, 2], "main", window, cx);
        ws
    });
    // The picker is put open by hand: opening it asks git for the branches of a folder, and the stand-in window has none.
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let theme = ws.theme;
            let query = cx.new(|cx| Field::new("Find a branch, or name a new one", theme, 12.0, window, cx));
            let typing = cx.subscribe_in(&query, window, |_, _, _: &FieldEvent, _, cx| cx.notify());
            ws.files.card.ship.branch_menu =
                Some(BranchMenu { root: PathBuf::from("/nowhere"), query, state: BranchState::Loading, work: None, held: false, _typing: typing });
        })
    })
    .expect("the window is open");
    let field = cx.update(|cx| ws.read(cx).files.card.ship.branch_menu.as_ref().expect("the picker is open").query.clone());
    let before = cx.update(|cx| field.read(cx).theme());
    let told = cx
        .update_window(handle, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.set_scheme(schemes::default_for(Appearance::Light), window, cx);
                ws.theme
            })
        })
        .expect("the window is open");
    assert_ne!(told, before, "the scheme changed");
    assert_eq!(cx.update(|cx| field.read(cx).theme()), told, "the query of the picker is in the scheme that the window changed to");
}

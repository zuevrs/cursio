//! The Help menu's line that copies the diagnostics (b2577) sends the action that the shell answers with `Shell::copy_diagnostics`, and no line of Help sends it twice.
use super::*;
use gpui_kit::{OwnedMenuItem, TestAppContext};

#[gpui_kit::test]
fn a_line_of_the_help_menu_sends_copy_diagnostics_and_only_one_does(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        set_menus(cx);
    });
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let help = menus.iter().find(|menu| menu.name.as_ref() == "Help").expect("a Help menu");
    let sends = help.items.iter().filter(|item| matches!(item, OwnedMenuItem::Action { action, .. } if action.partial_eq(&CopyDiagnostics))).count();
    assert_eq!(sends, 1, "Help has one line that copies the diagnostics");
}

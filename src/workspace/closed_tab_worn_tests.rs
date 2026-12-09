//! A tab that is closed and brought back says what it said when it was closed (`ClosedTab::worn`). A screen that went on wearing the title of its Thread
//! (`Terminal::wears`) is made again as a new pane when the tab comes back, and the program in it names itself, or, as the screens of some agents do, says no title at all:
//! without the name that the pane wore the tab fell back to the program's word until the Thread was shown again. The panes are stand-ins (`switch_back_tests`): nothing is started.

use super::switch_back_tests::{scene, with};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_screen_that_wore_the_name_of_its_thread_wears_it_again_when_its_tab_is_brought_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 61, crate::agents::Form::Terminal, "wore-a-name", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        // The folder it stood in is one that is there: a tab whose folder is gone is not brought back (`reopen_closed_tab`).
        ws.panes[&61].terminal.update(cx, |terminal, _| {
            terminal.cwd = Some(std::env::temp_dir());
            terminal.wears("Arithmetic".to_string());
        });
        // A second tab first, so that the window keeps one when the first is closed.
        ws.open_tab(None, None, window, cx);
        ws.request_close_tab(0, window, cx);
        assert_eq!(ws.closed.first().and_then(|closed| closed.worn.as_deref()), Some("Arithmetic"), "the closed tab keeps the name that its pane wore");

        ws.reopen_closed_tab(0, window, cx);
        // Mended to the new fact (`ClosedTab::at`): the tab comes back where it stood, the first of the two, and not at the end of the row.
        let back = ws.tabs.first().map(|tab| tab.focused).expect("the tab is back");
        assert_eq!(ws.panes[&back].terminal.read(cx).worn(), Some("Arithmetic"), "and the pane that comes back wears it");
    });
}

#[test]
fn a_record_of_a_closed_tab_that_a_build_before_wrote_has_no_worn_name_and_is_read() {
    let old = r#"{"title":"build","chat":false,"agent":"claude","session":"5f2c"}"#;
    let tab: crate::config::ClosedTab = serde_json::from_str(old).expect("an old record is read");
    assert_eq!(tab.worn, None);
    assert!(!serde_json::to_string(&tab).expect("written").contains("worn"), "and is written as it was: no empty key");
}

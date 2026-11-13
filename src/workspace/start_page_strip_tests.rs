//! b1444: the card in front of a tab in the strip (`bar.rs`, `tab_stack.rs`) and the project that the tab is grouped under (`tab_project`) go by the pane that names the tab
//! (`naming_pane`), as the row of the vertical list and the Go-to row do since b1373. A split of a Thread puts a page beside it with the keyboard in the page: the strip showed the
//! page's neutral plus in front, and the page's folder as the tab's project, where the title and the row were the Thread's. Windows of stand-in panes; no agent runs.

use super::*;

#[gpui_kit::test]
fn a_thread_with_a_page_beside_it_keeps_its_own_card_in_front_in_the_strip_and_its_own_project_with_the_keyboard_in_the_page(cx: &mut TestAppContext) {
    let home = TestHome::new("strip-front-card");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    assert!(is_page(cx, &ws, page) && front(cx, &ws) == page, "the page is beside the Thread and has the keyboard");

    // A page is a pane with a project of its own, read from its own folder: here it stands in another folder than the Thread. The tab is grouped under the Thread's, which its title
    // and its row go by, and not under the page's, which has the keyboard.
    let thread_root = home.project();
    let (mine, theirs) = (crate::projects::Found::new(thread_root.clone(), None), crate::projects::Found::new(std::path::PathBuf::from("/elsewhere/project"), None));
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.panes.get_mut(&BASE).expect("the Thread").project = Some(mine);
            ws.panes.get_mut(&page).expect("the page").project = Some(theirs);
        })
    });
    let root_of_tab = cx.update(|cx| {
        let ws = ws.read(cx);
        ws.tab_project(&ws.tabs[0]).map(|found| found.root.clone())
    });
    assert_eq!(root_of_tab, Some(thread_root), "the tab is in the project of the Thread, though the keyboard is in the page");

    // The card in front of the strip is a door to the pane that it stands for (`tab-disc-0-0`): it is the Thread's, not the page's plus, so a press on it brings the Thread to the
    // keyboard, where a press on the page's own card would leave it in the page.
    click(cx, handle, "tab-disc-", "tab-disc-0-0");
    assert_eq!(front(cx, &ws), BASE, "the card in front stands for the page, which has the keyboard already: a press on it did not bring the Thread");
    // The page's card is behind the Thread's, a strip at its right: a press on it gives the keyboard to the page, and the Thread's card stays in front of it.
    click(cx, handle, "tab-disc-", "tab-disc-0-1");
    assert_eq!(front(cx, &ws), page, "the card behind is the page's");
    click(cx, handle, "tab-disc-", "tab-disc-0-0");
    assert_eq!(front(cx, &ws), BASE, "the Thread's card is in front also while the keyboard is in the page");
}

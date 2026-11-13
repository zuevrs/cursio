//! b1444: the card in front of a tab in the strip (`bar.rs`, `tab_stack.rs`) and the project that the tab is grouped under (`tab_project`) go by the pane that names the tab
//! (`naming_pane`), as the row of the vertical list and the Go-to row do since b1373. A split of a Thread puts a page beside it with the keyboard in the page: the strip showed the
//! page's neutral plus in front, and the page's folder as the tab's project, where the title and the row were the Thread's. Windows of stand-in panes; no agent runs.
//! b1457: the Board's card stands the same stack, and every list asks whether a card shows its colour of the card's own pane (`stack_colours`).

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

// b1457: the Board's card put the pane that has the keyboard in front of its stack (`tab.focused`), so a split of a Thread showed the page's neutral plus where the strip, the
// vertical list and the title go by the Thread.
#[gpui_kit::test]
fn the_boards_card_of_a_thread_with_a_page_beside_it_stands_the_thread_in_front_with_the_keyboard_in_the_page(cx: &mut TestAppContext) {
    let home = TestHome::new("board-front-card");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    assert!(is_page(cx, &ws, page) && front(cx, &ws) == page, "the page is beside the Thread and has the keyboard");

    let order = cx.update(|cx| {
        let ws = ws.read(cx);
        let agents = ws.agents(cx);
        ws.card_badges(&ws.tabs[0], &agents).into_iter().map(|badge| badge.pane).collect::<Vec<_>>()
    });
    assert_eq!(order, [BASE, page], "the Thread is the card in front of the Board's stack and the page that has the keyboard stands behind it");
}

// b1457: `active_panes` shows the colour of the icon of the pane that has the keyboard and of no other. The strip and the Board's card asked it of the card IN FRONT as if that
// pane had the keyboard, which a page beside a Thread has instead (b1444 put the Thread in front); the vertical list asks it of the pane, and the three say one thing.
#[gpui_kit::test]
fn a_card_of_a_stack_shows_its_colour_by_its_own_pane_and_the_thread_in_front_of_a_page_that_has_the_keyboard_is_quiet_where_only_that_pane_has_colour(cx: &mut TestAppContext) {
    let home = TestHome::new("stack-colours");
    let (_guard, handle, ws) = opened(cx, &home);
    let page = split(cx, handle, &ws, Command::SplitRight);
    assert!(is_page(cx, &ws, page) && front(cx, &ws) == page, "the page is beside the Thread and has the keyboard");
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.tab_icon_colour = crate::config::TabIconColour::ActivePanes));

    // The cards in the order the Board stands them (the strip stands the same, b1444), whether each shows its colour, and what the row of the vertical list says of its one mark.
    let stack = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let ws = ws.read(cx);
            let agents = ws.agents(cx);
            let badges = ws.card_badges(&ws.tabs[0], &agents);
            (badges.iter().map(|badge| badge.pane).collect::<Vec<_>>(), ws.stack_colours(0, &badges), ws.sidebar_rows(cx).remove(0).colour)
        })
    };
    let (panes, colours, row) = stack(cx);
    assert_eq!(panes, [BASE, page]);
    assert_eq!(colours, [false, true], "the keyboard is in the page: the Thread in front is not the pane that has it, so its colour is not shown, and the page's card behind is");
    assert_eq!(colours[0], row, "the strip's card in front and the row of the list say the same of the Thread's mark");

    // A press on the card in front brings the Thread to the keyboard: now it is the one that shows its colour.
    click(cx, handle, "tab-disc-", "tab-disc-0-0");
    assert_eq!(front(cx, &ws), BASE, "the keyboard is in the Thread");
    let (panes, colours, row) = stack(cx);
    assert_eq!(panes, [BASE, page]);
    assert_eq!(colours, [true, false], "the Thread has the keyboard and shows its colour, the page behind does not");
    assert_eq!(colours[0], row, "and the row of the list says the same");
}

//! Where the keyboard goes when a tab or a pane of the Browser is moved, taken out into a window of its own, given back or closed while the page has it (the rule and the stand-in for the
//! system's view are in `native_keyboard_tests.rs`): a page that is not drawn any more gives the keyboard back to the window's own view in that frame, nobody is left holding a keyboard that
//! hears no letter, and a page that is drawn again takes it where the window's focus is in it. The window that a tab is taken out into is never drawn here, so no system view is made for it.
use super::*;
use crate::workspace::agent_window_move_tests::{move_it, press_the_red_button, seat_of, tab_panes};

/// The Browser, in a tab that it shares with a shell.
const BROWSER: PaneId = 7810;
/// The shell beside it.
const BESIDE: PaneId = 7811;

/// A window with a shell's tab behind and, in front, a tab of two panes side by side: the Browser, whose page has the keyboard, and a shell. The file asks for native pages and the stand-in is
/// the pages (`a_page_with_the_keyboard`, with a pane beside the Browser).
fn a_browser_beside_a_shell(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = Some(BrowserView::Native);
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    let seen = Rc::new(Seen::default());
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                // No frame is drawn between the tab and the pages that stand in: a frame that draws the Browser with no pages would ask the system for them.
                ws.browser_being_reached();
                tab_of(ws, &[BROWSER, BESIDE], "split", window, cx);
                ws.active = 1;
                ws.make_browser(BROWSER, window, cx);
                ws.native_stand_in(Rc::new(StandIn(seen.clone())), window, cx);
                let focus = ws.browser.focus.clone();
                window.focus(&focus, cx);
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    assert!(seen.held.get(), "the frame gave the keyboard to the page that is drawn beside the shell: {:?}", seen.asked.borrow());
    (guard, handle, ws, seen)
}

/// The tabs of the window, by number, in the order of the strip.
fn tab_numbers(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<u64> {
    cx.update(|cx| ws.read(cx).tabs.iter().map(|tab| tab.id).collect())
}

#[gpui_kit::test]
fn tabs_moved_past_the_browser_leave_it_in_front_with_the_keyboard_in_its_page(cx: &mut TestAppContext) {
    let (_guard, handle, ws, seen) = a_page_with_the_keyboard(cx);
    let (shell, browser) = cx.update(|cx| (ws.read(cx).tabs[0].id, ws.read(cx).tabs[1].id));
    // The shell's tab is taken past the Browser's, and then the Browser's is taken back before it: the tab in front is the Browser's all the while, and its page keeps the keyboard.
    for (tab, order) in [(shell, [browser, shell]), (browser, [shell, browser])] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.move_tab(tab, 1, cx)));
        frame(cx, handle);
        assert_eq!(tab_numbers(cx, &ws), order, "the tab moved");
        cx.update(|cx| {
            let ws = ws.read(cx);
            assert_eq!(ws.tabs[ws.active].id, browser, "the Browser's tab is the one in front");
        });
        assert!(seen.held.get(), "the page has the keyboard still ({:?})", seen.asked.borrow());
        assert!(!seen.lost.get(), "the keyboard did not fall to the window itself ({:?})", seen.asked.borrow());
        assert_eq!(seen.gave_back.get(), 0, "the page was not asked to give the keyboard back ({:?})", seen.asked.borrow());
    }
}

#[gpui_kit::test]
fn a_browser_tab_taken_out_into_a_window_gives_the_keyboard_back_in_that_frame(cx: &mut TestAppContext) {
    went_back_in_that_frame(cx, "the tab of the Browser taken out into a window", |ws, window, cx| {
        let browser = ws.browser_pane().expect("a pane of the Browser");
        assert!(ws.move_pane_to_window(browser, window, cx), "the tab went out");
    });
}

#[gpui_kit::test]
fn a_browser_tab_that_comes_back_from_its_window_has_the_keyboard_in_its_page_again(cx: &mut TestAppContext) {
    let (_guard, handle, ws, seen) = a_page_with_the_keyboard(cx);
    let browser = cx.update(|cx| ws.read(cx).browser_pane()).expect("a pane of the Browser");
    assert!(move_it(cx, handle, &ws, browser), "the tab went out");
    frame(cx, handle);
    assert!(!seen.held.get() && !seen.lost.get(), "while it is out the page is not drawn and nobody has lost the keyboard ({:?})", seen.asked.borrow());
    assert_eq!(seen.gave_back.get(), 1, "the keyboard was given back once, in that frame ({:?})", seen.asked.borrow());
    let (torn, _) = seat_of(cx, &ws, browser);
    press_the_red_button(cx, torn);
    settle(cx, handle);
    assert_eq!(tab_panes(cx, &ws), vec![vec![SHELL], vec![browser]], "the tab is back at the place it stood");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs[ws.active].focused, browser, "and it is the tab in front, with the keyboard in its pane");
        assert!(ws.panes[&browser].browser.is_some(), "it is the Browser again");
        assert!(ws.moved.is_empty(), "nothing is out any more");
    });
    assert!(seen.held.get(), "the page that is drawn again has the keyboard ({:?})", seen.asked.borrow());
    assert!(!seen.lost.get(), "and it did not fall to the window itself ({:?})", seen.asked.borrow());
    assert_eq!(seen.gave_back.get(), 1, "it was given back the once, and not again ({:?})", seen.asked.borrow());
    assert_eq!(seen.ended_holding.get(), None, "the pages are the window's own and did not end with the tab's window");
}

#[gpui_kit::test]
fn the_pane_beside_the_browser_closed_gives_the_keyboard_to_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, ws, seen) = a_browser_beside_a_shell(cx);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_pane(BESIDE, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert!(!seen.held.get() && !seen.lost.get(), "the shell has the keyboard and the page, which is drawn still, does not ({:?})", seen.asked.borrow());
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::ClosePane, window, cx))).expect("the window is open");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(!ws.panes.contains_key(&BESIDE), "the shell is closed");
        assert_eq!(ws.tabs[ws.active].focused, BROWSER, "the pane that is left has the keyboard");
    });
    assert!(seen.held.get(), "and it is the page's: it has the keyboard in the frame that follows ({:?})", seen.asked.borrow());
    assert!(!seen.lost.get(), "nobody lost it ({:?})", seen.asked.borrow());
}

#[gpui_kit::test]
fn the_browser_closed_beside_a_shell_gives_the_keyboard_back_in_that_frame(cx: &mut TestAppContext) {
    let (_guard, handle, ws, seen) = a_browser_beside_a_shell(cx);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::ClosePane, window, cx))).expect("the window is open");
    frame(cx, handle);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(!ws.panes.contains_key(&BROWSER), "the pane of the Browser is closed");
        assert_eq!(ws.tabs[ws.active].focused, BESIDE, "the shell that stood beside it has the keyboard");
    });
    assert!(!seen.lost.get(), "the keyboard fell to the window itself, which hears no letter ({:?})", seen.asked.borrow());
    assert!(!seen.held.get(), "the page is not drawn and still has the keyboard ({:?})", seen.asked.borrow());
    assert_eq!(seen.gave_back.get(), 1, "the keyboard was given back to the window's own view once, in that frame ({:?})", seen.asked.borrow());
    frame(cx, handle);
    assert_ne!(seen.ended_holding.get(), Some(true), "the pages ended with the keyboard in them");
}

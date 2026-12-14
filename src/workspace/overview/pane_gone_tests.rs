//! A pane that is closed takes what it told with it (`pane_gone.rs`): its notices leave the Notices list, the shell is told to take back what is on show for it (`PaneClosed`), and a press that
//! still comes for it lands on a quiet word that the tab was closed, where it used to bring the window forward and say nothing. The windows are GPUI's test platform with plain panes.

use super::names_tests::{Opened, attach_seen_tab, pane_info, quiet_workspace, status_of};
use super::*;
use crate::notices::Notice;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// What the window says of the panes that were closed: the computer (none for this Mac) and the pane.
type Closed = Rc<RefCell<Vec<(Option<String>, PaneId)>>>;

/// A window of two tabs, one pane each (panes 1 and 2, the first in front), and what it says of a pane that is closed.
fn two_tabs(cx: &mut TestAppContext) -> (Opened, Closed) {
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in [1, 2] {
            let info = pane_info(id, "claude", Some(status_of(AgentState::Working, "Working", "the task", 1)));
            attach_seen_tab(&mut ws, &info, Some(&format!("pane {id}")), window, cx);
        }
        ws.active = 0;
        ws
    });
    let closed: Closed = Rc::default();
    let heard = closed.clone();
    cx.update(|cx| {
        cx.subscribe(&opened.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::PaneClosed { machine, pane } = event {
                heard.borrow_mut().push((machine.clone(), *pane));
            }
        })
        .detach();
    });
    (opened, closed)
}

/// The person closes the pane.
fn close(cx: &mut TestAppContext, (_, handle, workspace): &Opened, pane: PaneId) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_by_id(pane, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_notices_of_a_pane_that_is_closed_leave_the_list_and_the_others_stay(cx: &mut TestAppContext) {
    let (opened, _closed) = two_tabs(cx);
    opened.2.update(cx, |ws, cx| {
        ws.tell_notice(Notice::problem("docs did not start. Continuing without it.").about(1, "pane 1", "omp"), cx);
        ws.tell_notice(Notice::problem("docs did not start. Continuing without it.").about(2, "pane 2", "omp"), cx);
        ws.notice_of_the_foot("Saved", false, cx);
    });
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.notices_unseen()), 2);
    close(cx, &opened, 1);
    let (panes, unseen) = opened.2.read_with(cx, |ws, _| (ws.notices_list.list.newest_first().map(|notice| notice.pane).collect::<Vec<_>>(), ws.notices_unseen()));
    assert_eq!(panes, [None, Some(2)], "what the pane told is gone; the line of the foot and the other pane's notice stay");
    assert_eq!(unseen, 1, "and a problem of a pane that is gone is not counted any more");
}

#[gpui_kit::test]
fn a_pane_that_is_closed_tells_the_shell_to_take_back_what_is_on_show_for_it(cx: &mut TestAppContext) {
    let (opened, closed) = two_tabs(cx);
    assert!(closed.borrow().is_empty());
    close(cx, &opened, 2);
    assert_eq!(*closed.borrow(), [(None, 2)], "the pane, and the computer it is on (none: this Mac), once");
}

#[gpui_kit::test]
fn a_press_for_a_pane_that_is_closed_lands_on_a_quiet_word_and_one_for_a_pane_that_is_here_says_nothing(cx: &mut TestAppContext) {
    let (opened, _closed) = two_tabs(cx);
    let (handle, workspace) = (opened.1, opened.2.clone());
    let press = |cx: &mut TestAppContext, pane: PaneId| {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.reveal_or_say(pane, window, cx))).expect("the window is open")
    };
    let said = |cx: &mut TestAppContext| workspace.read_with(cx, |ws, _| ws.panes.values().filter_map(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad, note.plain))).collect::<Vec<_>>());
    assert!(press(cx, 2), "a pane that is here is brought in front");
    assert!(said(cx).is_empty(), "and nothing is said");
    close(cx, &opened, 2);
    assert!(!press(cx, 2), "a pane that was closed is not brought anywhere");
    assert_eq!(said(cx), [(tr!(crate::update_check::follow::CLOSED).to_string(), false, true)], "a quiet word, not a fault: the tab was closed");
}

#[gpui_kit::test]
fn a_press_for_what_was_never_a_pane_of_a_tab_says_nothing(cx: &mut TestAppContext) {
    let (opened, _closed) = two_tabs(cx);
    let (handle, workspace) = (opened.1, opened.2.clone());
    // The words of Cursio's own belong to no pane (number 0), and an agent that runs outside Cursio has a number of its own from `elsewhere::FIRST` on: neither was closed.
    for pane in [0, crate::workspace::elsewhere::FIRST] {
        let found = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.reveal_or_say(pane, window, cx))).expect("the window is open");
        assert!(!found);
    }
    assert!(workspace.read_with(cx, |ws, _| ws.panes.values().all(|pane| pane.note.is_none())), "nothing was said: no tab was closed");
}

//! The page of a new pane beside a pane whose Thread is asked a question (b6023): words typed on it start a Thread with those words in its field, as they do beside a Thread that is
//! asked nothing, and no Browser opens in their place. No agent runs: the panes are stand-ins whose session is closed, and the catalogue is the config's own (`own_catalogue`).

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch_tests::own_catalogue;
use super::*;
use crate::chat::{AskKind, Event};
use crate::palette::Command;
use crate::testkit::agent_sheet::test_home::TestHome;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const BASE: PaneId = 76;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The first question of a set of two that the program keeps, with a row for words of the person's own.
fn question() -> Event {
    Event::Ask {
        id: 31,
        what: AskKind::Question,
        title: "Which license?".into(),
        details: vec![],
        offers: vec!["MIT".into(), "Apache".into()],
        shape: crate::chat::Shape { free: Some("Other (type your own)".into()), kept: true, step: Some((0, 2)), ..crate::chat::Shape::default() },
    }
}

/// A window with one Thread of the agent `Alpha`, that has been asked something (`asked`) or has only been spoken to, in a tab where a new pane is the page.
fn opened(cx: &mut TestAppContext, home: &TestHome, asked: bool) -> Scene {
    let (guard, handle, ws) = window_of(cx, home, &[(BASE, "claude")], false);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
            ws.projects.agents = Default::default();
        })
    });
    begins_a_thread(&ws, BASE, "Alpha", home, cx);
    let said = if asked {
        vec![Event::User { text: "choose".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }, question()]
    } else {
        vec![Event::User { text: "choose".into(), queued: false, files: Vec::new() }, Event::Said { text: "Here.".into(), fresh: true }]
    };
    let terminal = cx.update(|cx| ws.read(cx).panes[&BASE].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&said, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    frames(cx, handle);
    (guard, handle, ws)
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The pane that has the keyboard in the tab in front.
fn front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| ws.read(cx).front_pane_for_test().expect("a pane in front"))
}

/// What is in the field of the Thread in `pane`.
fn field_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| ws.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

/// What is in the field of every Thread of the window, by pane.
fn fields_of_all(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<(PaneId, String)> {
    cx.update(|cx| {
        let ws = ws.read(cx);
        let mut fields: Vec<(PaneId, String)> = ws.panes.iter().filter_map(|(pane, state)| state.chat.as_ref().map(|chat| (*pane, chat.read(cx).draft(cx)))).collect();
        fields.sort();
        fields
    })
}

/// A window that is drawn for ever is ended here after two minutes of drawing and says so, and does not hold the lock of the windows against every other test for the ten that the
/// general bound gives it.
fn bounded() -> crate::testkit::wall::Moved {
    crate::testkit::wall::move_bound(std::time::Duration::from_secs(120), std::time::Duration::ZERO)
}

/// How many panes of the window are the Browser.
fn browsers(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| {
        let ws = ws.read(cx);
        ws.panes.keys().filter(|pane| ws.is_browser_pane(**pane)).count()
    })
}

/// What the page of the Thread in `pane` says of itself, as a script reads it (`chips 4 hint | alpha lit ring | beta | browser | terminal`); none where the pane is no page.
fn page_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| ws.read(cx).panes.get(&pane)?.chat.as_ref().and_then(|chat| chat.read(cx).page_describe(cx)))
}

/// A split to the right by the command that the key and the palette run: the pane that has the keyboard after it, once the motion of the new pane has ended.
fn split_right(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> PaneId {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::SplitRight, window, cx))).expect("the window is open");
    cx.run_until_parked();
    super::float_window_tests::settle(cx, handle);
    front(cx, ws)
}

#[gpui_kit::test]
fn words_typed_on_the_page_of_a_new_pane_start_a_thread_beside_a_pane_that_is_asked_a_question_as_beside_one_that_is_not(cx: &mut TestAppContext) {
    let _bound = bounded();
    // Every way is walked and what is wrong with each is said, so that one run tells which of them fail and how.
    let mut found: Vec<String> = Vec::new();
    for asked in [false, true] {
        for by_keys in [false, true] {
            let name = format!("beside-{asked}-{by_keys}");
            let _drafts = crate::testkit::scrollsave::use_test_draft_dir(&name);
            let home = TestHome::new(&name);
            let (_guard, handle, ws) = opened(cx, &home, asked);
            let page = split_right(cx, handle, &ws);
            frames(cx, handle);
            let when = format!("(a question is open: {asked}, typed by the keys: {by_keys})");
            let looks = page_of(cx, &ws, page);
            if page == BASE || looks.is_none() {
                found.push(format!("the split did not leave the page in front {when}: pane {page}, the page said {looks:?}"));
                continue;
            }
            if by_keys {
                cx.simulate_keystrokes(handle, "f i x");
            } else {
                cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.type_text("fix", window, cx))).unwrap();
            }
            cx.run_until_parked();
            frames(cx, handle);
            let now = front(cx, &ws);
            let (opened, in_front, fields, after) = (browsers(cx, &ws), field_of(cx, &ws, now), fields_of_all(cx, &ws), page_of(cx, &ws, page));
            if opened != 0 || in_front != "fix" {
                found.push(format!(
                    "{when}: Browsers {opened}, pane in front {now} (the page was {page}), the fields {fields:?}, the page said {looks:?} before and {after:?} after"
                ));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

//! `/mcp`, `/mcps` and `/connectors` in a Thread of Cursor Agent, OpenCode and pi: the sheet of Customize on its Servers pill, narrowed to the agent, which is what the Servers door opens
//! (`slash_doors`). Until then each word was a screen of the agent's terminal. Which words and which agents are the door's is `tests/slash_servers_door.rs`; here the door is run in a window.

use super::menus_and_slash::{one_turn, quiet_notes, slash_window, write_and_send};
use super::*;
use crate::vendors::{VendorId, customize::Kind};
use std::cell::RefCell;
use std::rc::Rc;

type Asked = Rc<RefCell<Vec<(Option<Kind>, Option<VendorId>)>>>;

/// What the Thread asks of the window for Customize, in the order it was asked.
fn customize_asked(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Asked, gpui_kit::Subscription) {
    let asked: Asked = Rc::new(RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::Customize(kind, agent) = event {
                kept.borrow_mut().push((*kind, *agent));
            }
        })
    });
    (asked, listening)
}

/// What a Thread of `who` has been told: the agent is up, says the commands that `advertised` names, and one turn is done.
fn thread_events(who: &str, advertised: &[&str]) -> Vec<Event> {
    let mut said = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s-servers".into()) }];
    if !advertised.is_empty() {
        said.push(Event::Commands { items: advertised.iter().map(|name| chat::Command { name: (*name).into(), about: "The agent's own".into(), hint: None }).collect() });
    }
    said.extend(one_turn());
    said
}

/// `word` typed and sent in a Thread of `who`: the sheet of the servers of `vendor` is asked for, and nothing reaches the model.
fn asks_for_the_servers_of(cx: &mut TestAppContext, who: &str, vendor: VendorId, word: &str) {
    let (_guard, handle, terminal, view) = slash_window(cx, thread_events(who, &[]));
    let (asked, _listening) = customize_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, word, window, cx);
        assert!(said_so().is_empty(), "{who}: {word} is the window's: it does not reach the model, {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "", "{who}: the field is emptied, as it is for a message that was sent");
        assert!(
            quiet_notes(&terminal, cx).iter().all(|note| !note.contains("screen of")),
            "{who}: the Thread does not send the person to a terminal for what it does itself: {:?}",
            quiet_notes(&terminal, cx)
        );
    })
    .unwrap();
    assert_eq!(*asked.borrow(), [(Some(Kind::Servers), Some(vendor))], "{who}: the Servers pill, for the agent of the Thread");
}

#[gpui_kit::test]
fn mcps_in_a_thread_of_cursor_agent_asks_for_the_servers_of_that_agent_and_is_not_said_to_it(cx: &mut TestAppContext) {
    asks_for_the_servers_of(cx, "Cursor Agent", VendorId::Cursor, "/mcps");
}

#[gpui_kit::test]
fn connectors_in_a_thread_of_opencode_asks_for_the_servers_of_that_agent_and_is_not_said_to_it(cx: &mut TestAppContext) {
    asks_for_the_servers_of(cx, "OpenCode", VendorId::OpenCode, "/connectors");
}

#[gpui_kit::test]
fn mcp_in_a_thread_of_pi_asks_for_the_servers_of_that_agent_and_is_not_said_to_it(cx: &mut TestAppContext) {
    asks_for_the_servers_of(cx, "pi", VendorId::Pi, "/MCP");
}

#[gpui_kit::test]
fn a_word_that_the_agent_advertises_is_told_to_it_as_it_was_typed_and_opens_no_sheet(cx: &mut TestAppContext) {
    // OpenCode says it has a `/mcps` of its own here: it is the agent's, and is not taken from it.
    let (_guard, handle, _terminal, view) = slash_window(cx, thread_events("OpenCode", &["mcps"]));
    let (asked, _listening) = customize_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/mcps", window, cx);
        let said: Vec<String> = said_so().into_iter().filter_map(|input| if let chat::Input::Say { text, .. } = input { Some(text) } else { None }).collect();
        assert_eq!(said, ["/mcps"], "a command of the agent's own is the agent's: it is not taken from it");
    })
    .unwrap();
    assert!(asked.borrow().is_empty(), "and no sheet is asked for: {:?}", asked.borrow());
}

#[gpui_kit::test]
fn omp_runs_its_own_mcp_in_the_thread_and_no_sheet_is_asked_for(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, thread_events("omp", &["mcp"]));
    let (asked, _listening) = customize_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/mcp", window, cx);
        let said: Vec<String> = said_so().into_iter().filter_map(|input| if let chat::Input::Say { text, .. } = input { Some(text) } else { None }).collect();
        assert_eq!(said, ["/mcp"], "omp advertises /mcp: it is the agent's");
    })
    .unwrap();
    assert!(asked.borrow().is_empty(), "{:?}", asked.borrow());
}

#[gpui_kit::test]
fn the_row_of_the_menu_asks_for_the_same_sheet_and_is_listed_once_beside_the_row_of_the_screen(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, thread_events("Cursor Agent", &[]));
    let (asked, _listening) = customize_asked(cx, &view);
    forget_told();
    // A word begun and not finished: a word that is all of one command is left for Return to send, and the list is not drawn for it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/mc", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().expect("the list is open").0;
        assert_eq!(rows.iter().filter(|row| *row == "/mcp").count(), 1, "the window's row, and not that of the agent's screen beside it: {rows:?}");
        assert!(!rows.iter().any(|row| row == "/mcps"), "the screen's row of the other word is not listed beside the door: {rows:?}");
        let at = rows.iter().position(|row| row == "/mcp").unwrap();
        view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx));
        assert_eq!(view.read(cx).draft(cx), "", "the word that was begun is not left in the field");
        assert!(view.read(cx).offers().is_none(), "and the list is shut");
        assert!(said_so().is_empty(), "{:?}", said_so());
    })
    .unwrap();
    assert_eq!(*asked.borrow(), [(Some(Kind::Servers), Some(VendorId::Cursor))]);
}

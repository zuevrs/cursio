//! `/skills` in a Thread (b2400): the sheet of Customize on its Skills pill, narrowed to the Thread's agent, which is what `Manage skills…` at the foot of the `/` menu
//! opens. Until then the word was a screen of the agent's terminal for Claude Code, Cursor Agent, OpenCode and omp.

use super::menus_and_slash::{claude_settings, one_turn, quiet_notes, slash_window, write_and_send};
use super::omp_sheet_kit::click;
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

#[gpui_kit::test]
fn skills_asks_for_the_sheet_of_the_skills_of_this_agent_and_is_not_said_to_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    let (asked, _listening) = customize_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/skills", window, cx);
        assert!(said_so().is_empty(), "the word is the window's: it does not reach the model, {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as it is for a message that was sent");
        assert!(
            quiet_notes(&terminal, cx).iter().all(|note| !note.contains("screen of")),
            "the Thread does not send the person to a terminal for what it does itself: {:?}",
            quiet_notes(&terminal, cx)
        );
    })
    .unwrap();
    let who = cx.update(|cx| terminal.read(cx).chat().map(|chat| chat.who.clone()).unwrap_or_default());
    let agent = crate::vendors::by_name(&who);
    assert!(agent.is_some(), "the Thread's agent is one that the cards know: {who}");
    assert_eq!(*asked.borrow(), [(Some(Kind::Skills), agent)], "the Skills pill, for the agent of the Thread: what `Manage skills…` asks");
}

#[gpui_kit::test]
fn the_row_of_the_menu_and_the_link_at_its_foot_ask_for_the_same_sheet(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    let (asked, _listening) = customize_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/ski", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().expect("the list is open").0;
        assert_eq!(rows.iter().filter(|row| *row == "/skills").count(), 1, "the window's row, and not that of the agent's screen beside it: {rows:?}");
        let at = rows.iter().position(|row| row == "/skills").unwrap();
        view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx));
        assert_eq!(view.read(cx).draft(cx), "", "the word that was begun is not left in the field");
        assert!(view.read(cx).offers().is_none(), "and the list is shut");
        assert!(said_so().is_empty(), "{:?}", said_so());
    })
    .unwrap();
    // The link at the foot of the menu, pressed in its turn.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/mod", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    click(cx, handle, "chat-offers-manage");
    let asked = asked.borrow();
    assert_eq!(asked.len(), 2, "the row asked once and the link asked once: {asked:?}");
    assert_eq!(asked[0], asked[1], "and it is the same sheet that they ask for");
}

#[gpui_kit::test]
fn an_agent_that_the_cards_do_not_know_gets_the_sheet_with_no_agent_chosen(cx: &mut TestAppContext) {
    // Not one of the nine (a custom ACP server): the sheet is the whole of Customize, on the Skills pill.
    let mut said = vec![Event::Hello { who: "Helper".into(), cwd: "/w".into(), ready: true, session: Some("s-helper".into()) }];
    said.extend(one_turn());
    let (_guard, handle, _terminal, view) = slash_window(cx, said);
    let (asked, _listening) = customize_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/skills", window, cx)).unwrap();
    assert_eq!(*asked.borrow(), [(Some(Kind::Skills), None)]);
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn an_agent_that_advertises_a_skills_of_its_own_is_told_it_as_it_was_typed(cx: &mut TestAppContext) {
    // Codex is one: its own `/skills` lists them, and is not taken from it.
    let commands = vec![chat::Command { name: "skills".into(), about: "List the skills".into(), hint: None }];
    let mut said = vec![claude_settings("default"), Event::Commands { items: commands }];
    said.extend(one_turn());
    let (_guard, handle, _terminal, view) = slash_window(cx, said);
    let (asked, _listening) = customize_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/skills", window, cx);
        let said: Vec<String> = said_so().into_iter().filter_map(|input| if let chat::Input::Say { text, .. } = input { Some(text) } else { None }).collect();
        assert_eq!(said, ["/skills"], "a command of the agent's own is the agent's: it is not taken from it");
    })
    .unwrap();
    assert!(asked.borrow().is_empty(), "and no sheet is asked for: {:?}", asked.borrow());
}

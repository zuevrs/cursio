//! The row of Antigravity in the Thread's list of agents (the row `Agent` of the model's first menu), made from the facts of its CARD and not written out: its name, its program,
//! and what the card lacks, so that the day a card gains a way (a side question, a steer into the turn) the row's tip follows it. The list is the one `agent_list_way_in` opens,
//! here with the agent that is in use first and Antigravity, which is installed and waits for a sign-in, after it: a row of ONE line inside the list, in the order the window gave, with
//! its tip saying the command and the three things that the card lacks as sentences.

use super::effort_card::without_motion;
use super::model_menu_narrow_lists::every_row;
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow, lacks_line};
use crate::vendors::antigravity::SPEC;
use std::rc::Rc;

/// How wide the pane is, and how high.
const WIDTH: f32 = 360.0;
const HEIGHT: f32 = 700.0;

fn row(name: &str, word: &str, command: &str, lacks: String, in_use: bool) -> AgentRow {
    AgentRow { id: name.to_lowercase().replace(' ', "-"), name: name.into(), word: word.into(), command: command.into(), note: String::new(), lacks, in_use, open: 0 }
}

/// Antigravity as the window tells it for a computer where its program is and nobody has signed in: the name, the program and the lacks of the card, and the word `Sign in`.
fn antigravity() -> AgentRow {
    row(SPEC.display_name, "Sign in", SPEC.tui_binary, lacks_line(SPEC.display_name), false)
}

#[test]
fn its_tip_says_the_command_and_each_thing_its_card_lacks_as_a_sentence() {
    let row = antigravity();
    assert_eq!(
        row.tip_lines(),
        [
            "agy",
            "Ask on the side is not offered for Antigravity",
            "Send now stops Antigravity's turn and sends the message as a new one",
            "Antigravity does not tell how much of its plan is left",
        ]
    );
}

#[gpui_kit::test]
fn the_row_of_antigravity_is_one_line_inside_the_list_after_the_agent_in_use(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let list = AgentList { rows: vec![row("Claude Code", "", "claude", String::new(), true), antigravity()], current: "Claude Code".into(), ..AgentList::default() };
    let told = list.clone();
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(told.clone()))));
    without_motion(cx, |cx| {
        let open = cx
            .update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(WIDTH), px(HEIGHT)));
                window.bounds_changed(cx);
                let items = every_row();
                terminal.update(cx, |terminal, cx| {
                    let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
                    terminal.hears(&[hello, Event::Settings { items: items.clone() }], cx);
                });
                view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
                window.click(("setting", chip_of(&items, "model")), cx);
                window.render_frame(cx);
                click_on(window, cx, "chat-model-row-agent");
                drawn_again(window, cx)
            })
            .unwrap();
        let name = |row: &AgentRow| format!("agent-list-{}", crate::probe::slug(&row.name, || "agent".to_string()));
        let side = *open.get("chat-model-side").expect("the list opened beside the row `Agent`");
        let (first, second) = (*open.get(&name(&list.rows[0])).expect("the agent in use is a row"), *open.get(&name(&list.rows[1])).expect("Antigravity is a row"));
        assert!(second.1 >= first.1 + first.3 - 0.5, "Antigravity comes after the agent in use: {first:?} {second:?}");
        assert!(second.3 <= crate::controls::MENU_ROW + 0.5, "its row is one line tall, not {}: {second:?}", second.3);
        assert!(second.0 >= side.0 - 0.5 && second.0 + second.2 <= side.0 + side.2 + 0.5, "its row stands inside the list: {second:?} {side:?}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

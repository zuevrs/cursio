//! The row `Agent` of the model's first menu is one of the three ways into the ONE list of agents (the other two are the name of the agent in the head of a Thread and
//! the row over the field of an empty Thread: `workspace::agent_ways_in_tests`, which need the window's panes; this menu is the Thread's own). `build162_agent_list_plain`
//! item 5 (the owner's A610): the rows of the list are ONE line each now (they were two or three, with a quiet line under the name), so the list that opens beside the row
//! must still open where it did, inside a pane of 200 to 400 points: every agent that is here a row of one line in the order the window gave, `Add an agent…` the last line
//! and whole, the list not over the row that opened it, and that row where it was before it was pressed. The pane is the window here, as in `model_menu_under_300`.

use super::effort_card::without_motion;
use super::model_menu_narrow_lists::every_row;
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use std::rc::Rc;

/// How near the pane's edge the menu and its lists are kept (`model_menu::EDGE`).
const EDGE: f32 = 4.0;
/// The widths of a pane of 200 to 400 points: the narrowest that draws its field, one under 300 where the list is as wide as the pane's room, and the wider ones.
const WIDTHS: [f32; 6] = [200.0, 226.0, 299.0, 300.0, 360.0, 400.0];
/// How high the pane is.
const HEIGHT: f32 = 700.0;

fn agent(name: &str, word: &str, lacks: &str, in_use: bool, open: usize) -> AgentRow {
    AgentRow { id: name.to_lowercase().replace(' ', "-"), name: name.into(), word: word.into(), command: name.to_lowercase(), note: String::new(), lacks: lacks.into(), in_use, open }
}

/// The seven agents of the owner's picture and the longest name the catalogue takes (40 characters), as the window tells them for a Thread whose agent is the only one that is
/// ready: each a row of one line, however much the card says it lacks (that is the tip's, and only the tip's). Mended to the new fact (the owner's A871): where two agents are ready
/// the menu has a row of tabs and no row `All agents` (the `+` of the tabs lists the others: `composer_one_row`), so this list has ONE agent that is ready, the Thread's own, and
/// the row is the way to the rest.
fn the_picture() -> AgentList {
    AgentList {
        rows: vec![
            agent("Claude Code", "", "", true, 1),
            agent("Codex", "Sign in", "", false, 0),
            agent("omp", "Sign in", "no usage numbers", false, 0),
            agent("pi", "Sign in", "no side questions \u{b7} stops to send \u{b7} no usage numbers", false, 0),
            agent("OpenCode", "Sign in", "", false, 0),
            agent("dsh", "Sign in", "", false, 0),
            agent("Cursor Agent", "Sign in", "stops to send \u{b7} no usage numbers", false, 0),
            agent("An agent whose name is much too long for", "Sign in", "", false, 0),
        ],
        current: "Claude Code".into(),
        ..AgentList::default()
    }
}

/// What a script knows a row of the list by.
fn probe_of(row: &AgentRow) -> String {
    format!("agent-list-{}", crate::probe::slug(&row.name, || "agent".to_string()))
}

/// The first menu of an agent that has every row, opened in a pane `width` wide and then its row `Agent` pressed: what is drawn before the press and after it.
fn menu_then_list(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, width: f32) -> (Boxes, Boxes) {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(HEIGHT)));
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
        let at_rest = drawn_again(window, cx);
        click_on(window, cx, "chat-model-row-agent");
        (at_rest, drawn_again(window, cx))
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_row_agent_opens_the_list_of_one_line_rows_inside_a_pane_of_200_to_400_and_the_row_stays_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let list = the_picture();
    let told = list.clone();
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(told.clone()))));
    without_motion(cx, |cx| {
        for width in WIDTHS {
            let (at_rest, open) = menu_then_list(cx, handle, &terminal, &view, width);
            let names = || open.keys().filter(|name| name.starts_with("chat-model") || name.starts_with("agent-list") || name.starts_with("chat-agent")).collect::<Vec<_>>();
            let side = *open.get("chat-model-side").unwrap_or_else(|| panic!("{width}: the list opened beside the row `Agent`: {:?}", names()));
            // The row that opened the list is where it was: the shorter rows of the list do not move the way in.
            let (then, now) = (at_rest["chat-model-row-agent"], open["chat-model-row-agent"]);
            assert!(
                (then.0 - now.0).abs() <= 0.5 && (then.1 - now.1).abs() <= 0.5 && (then.2 - now.2).abs() <= 0.5 && (then.3 - now.3).abs() <= 0.5,
                "{width}: the row `Agent` is where it was before the press: {then:?} {now:?}"
            );
            // The list is inside the pane, from the sides and from the top and the foot, and is not over the row that opened it.
            assert!(side.0 >= EDGE - 0.5 && side.0 + side.2 <= width - EDGE + 0.5, "{width}: the list stands inside the pane, an edge from its sides: {side:?}");
            assert!(side.1 >= EDGE - 0.5 && side.1 + side.3 <= HEIGHT - EDGE + 0.5, "{width}: the list stands inside the pane from its top to its foot: {side:?}");
            let (across, down) = ((side.0 + side.2).min(now.0 + now.2) - side.0.max(now.0), (side.1 + side.3).min(now.1 + now.3) - side.1.max(now.1));
            assert!(across <= 0.5 || down <= 0.5, "{width}: the list covers the row that opened it ({across:.0} wide, {down:.0} high): {side:?} {now:?}");
            // Every agent that is here is a row of ONE line, inside the list, in the order the window gave.
            let mut stood = Vec::new();
            for row in &list.rows {
                let name = probe_of(row);
                let one = *open.get(&name).unwrap_or_else(|| panic!("{width}: {name} is a row of the list: {:?}", names()));
                assert!(one.0 >= side.0 - 0.5 && one.0 + one.2 <= side.0 + side.2 + 0.5, "{width}: {name} stands inside the list: {one:?} {side:?}");
                assert!(one.3 <= crate::controls::MENU_ROW + 0.5, "{width}: {name} is one line tall, not {}: {one:?}", one.3);
                stood.push(one);
            }
            assert!(stood.windows(2).all(|pair| pair[1].1 >= pair[0].1 + pair[0].3 - 0.5 && (pair[1].3 - pair[0].3).abs() <= 0.5), "{width}: the rows are in order and of one height: {stood:?}");
            // The last line is `Add an agent…`, whole, of the height of a row, under the last row; the quiet lines that were under the names are in no box.
            let add = *open.get("chat-agent-add").unwrap_or_else(|| panic!("{width}: `Add an agent…` is the last line: {:?}", names()));
            let last = stood[stood.len() - 1];
            assert!(add.1 >= last.1 + last.3 - 0.5 && (add.3 - last.3).abs() <= 0.5, "{width}: `Add an agent…` is under the last row and one line tall: {add:?} {last:?}");
            assert!(add.0 >= side.0 - 0.5 && add.0 + add.2 <= side.0 + side.2 + 0.5 && add.1 + add.3 <= side.1 + side.3 + 0.5, "{width}: `Add an agent…` is inside the list: {add:?} {side:?}");
            assert!(!open.keys().any(|name| name.ends_with("-lacks") || name == "chat-agent-more"), "{width}: no quiet line under a name and no folded row: {:?}", names());
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

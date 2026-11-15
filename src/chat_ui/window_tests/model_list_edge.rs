//! The list of models and its long names (`fix204` t6, b887 and b920): the backlog said that at 410 points the list passes the pane's edge by a few points since the
//! star's place was added to every row. What passed was the ROW, never the list's box (that stands inside the pane at 410 and 560 on the old code too): a name with no
//! room made a row as wide as the name and its star, in a list that holds a row of 300. In the test's font a name of 38 wide letters made a row 315 wide, 3 points past
//! the list's edge, one of 40 passed it by 18 and the pane's edge at 410 by 8, and a name of 90 letters (705 points) or thirty families of emoji (1,830) hung out of the
//! list altogether. The list is opened beside its row of the first menu, as the lists of `model_menu_narrow_lists` are, in a pane of 300, 410 and 560 points that has
//! nothing beside it, with those names and the star that a card's agent has on every row, and read from the boxes that were drawn: every row is inside its list, the star
//! is inside its row, the name ends before the star, and a list that has room is inside the pane with its rows. A pane that has no room for the list and its two margins
//! (the list is 340 wide, so under 348 points) has it begin at the margin and the foot of its width cut off (`model_menu::stand`), as it always did: there the list is
//! not asked to be inside the pane. No agent runs.

use super::effort_card::without_motion;
use super::*;
use gpui_kit::{Context, IntoElement, Render};

/// How near the pane's edge a list is kept (`model_menu::EDGE`).
const EDGE: f32 = 4.0;

/// The values of the rows, and what each is called: two that are just too long for their room, a name of ninety letters, thirty families of emoji and a line of
/// Hebrew (right to left), and a short one.
fn names() -> Vec<(&'static str, String)> {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let hebrew = "\u{5de}\u{5d5}\u{5d3}\u{5dc} \u{5e9}\u{5e4}\u{5d4} \u{5d2}\u{5d3}\u{5d5}\u{5dc} \u{5de}\u{5d0}\u{5d5}\u{5d3} \u{5e2}\u{5dd} \u{5e9}\u{5dd} \u{5d0}\u{5e8}\u{5d5}\u{5da} ";
    // The first two are the rows that b887 saw, measured on the old code in the test's font (a wide letter is 7.5 points): 38 of them (285 points) were a row 315 wide with
    // the star's place, which a list of 340 holds up to 300, so the row passed the list's edge by 3 points; 40 (300) passed it by 18, and the pane's edge at 410 by 8.
    vec![
        ("near", "m".repeat(38)),
        ("edge", "m".repeat(40)),
        ("ninety", "m".repeat(90)),
        ("families", family.repeat(30)),
        ("hebrew", hebrew.repeat(3)),
        ("short", "Sonnet 4.5".to_string()),
    ]
}

/// An agent that says it has two settings, its model and how much it thinks, so that the models stand in a list beside a row of the first menu. The list has ten
/// rows, the four above and six more: a list of nine or more is searched, which is the list that is as wide as a list gets.
fn items() -> Vec<chat::Setting> {
    let fillers = ["Alpha", "Beta", "Gamma", "Delta"];
    let rows = names();
    let mut wanted: Vec<(&str, &str, &str, &str)> = fillers.iter().map(|name| ("", *name, *name, "")).collect();
    wanted.extend(rows.iter().map(|(value, name)| ("", *value, name.as_str(), "")));
    vec![models_of(&wanted, "short"), levels_of("medium")]
}

/// The Thread alone in its window: the pane is the window, so the window's edge is the pane's.
struct Whole {
    chat: Entity<ChatView>,
}

impl Render for Whole {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().child(div().flex_1().min_w_0().child(self.chat.clone()))
    }
}

/// A window with Claude's Thread in it and nothing beside the Thread (`model_menu_narrow_lists::in_a_pane` has margins; here there are none).
pub(super) fn in_a_window(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, first, _terminal, view) = chat_window(cx, true, vec![]);
    let theme = Theme::new(Appearance::Dark);
    let terminal = view.read_with(cx, |view, _| view.terminal.clone());
    // The window of the chat alone only lent its conversation: it is not the window that is looked at.
    cx.update_window(first, |_, window, _| window.remove_window()).unwrap();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(gpui_kit::point(px(0.0), px(0.0)), gpui_kit::size(px(1000.0), px(760.0))))),
        ..Default::default()
    };
    let (handle, chat) = cx.update(|cx| {
        let (handle, app) = gpui_kit::open_window(options, cx, |window, cx| {
            let chat = cx.new(|cx| {
                let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                view.draft_task = None;
                view.mentions = Default::default();
                view
            });
            cx.new(|_| Whole { chat })
        })
        .expect("a window");
        let chat = app.read(cx).chat.clone();
        (handle, chat)
    });
    (guard, handle, terminal, chat)
}

/// The list of models beside its row of the first menu, in a pane that is `width` wide, and what is drawn.
fn open(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, items: &[chat::Setting], width: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(760.0)));
        window.bounds_changed(cx);
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.click(("setting", chip_of(items, "model")), cx);
        window.render_frame(cx);
        let first = drawn_again(window, cx);
        if !first.contains_key("chat-model-row-model") {
            return first;
        }
        click_on(window, cx, "chat-model-row-model");
        drawn_again(window, cx)
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_long_name_never_pushes_its_row_past_its_list_and_a_list_that_has_room_stands_inside_the_pane_at_300_410_and_560(cx: &mut TestAppContext) {
    let items = items();
    let (_guard, handle, terminal, view) = in_a_window(cx);
    let mut wrong = Vec::new();
    without_motion(cx, |cx| {
        for width in [300.0, 410.0, 560.0] {
            let drawn = open(cx, handle, &terminal, &view, &items, width);
            let Some(list) = drawn.get("chat-model-side").copied() else {
                wrong.push(format!("{width}: the list of models is not drawn: {:?}", drawn.keys().filter(|key| key.starts_with("chat-model")).collect::<Vec<_>>()));
                continue;
            };
            if list.2 <= width - 2.0 * EDGE + 0.5 {
                if list.0 < EDGE - 0.5 || list.0 + list.2 > width - EDGE + 0.5 {
                    wrong.push(format!("{width}: the list has room and passes the pane's edge: {list:?}"));
                }
            } else if (list.0 - EDGE).abs() > 0.5 {
                wrong.push(format!("{width}: a list with no room in the pane begins at the margin: {list:?}"));
            }
            for (value, _) in names() {
                let (Some(row), Some(title), Some(star)) = (
                    drawn.get(&format!("chat-setting-model-{value}")),
                    drawn.get(&format!("chat-menu-model-{value}-title")),
                    drawn.get(&format!("chat-model-star-{value}")),
                ) else {
                    wrong.push(format!("{width}: the row of {value} is not drawn with its name and star: {:?}", drawn.keys().filter(|key| key.contains(value)).collect::<Vec<_>>()));
                    continue;
                };
                if row.0 < list.0 - 0.5 || row.0 + row.2 > list.0 + list.2 + 0.5 {
                    wrong.push(format!("{width}: the row of {value} passes the edge of its list: {row:?} {list:?}"));
                }
                if list.2 <= width - 2.0 * EDGE + 0.5 && row.0 + row.2 > width - EDGE + 0.5 {
                    wrong.push(format!("{width}: the row of {value} passes the edge of the pane: {row:?}"));
                }
                if star.0 < row.0 - 0.5 || star.0 + star.2 > row.0 + row.2 + 0.5 {
                    wrong.push(format!("{width}: the star of {value} is outside its row: {star:?} {row:?}"));
                }
                if title.0 + title.2 > star.0 + 0.5 {
                    wrong.push(format!("{width}: the name of {value} runs under its star: {title:?} {star:?}"));
                }
            }
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

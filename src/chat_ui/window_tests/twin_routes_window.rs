//! Models of one name on two routes, followed to the places a person meets them after choosing one: the chip of a card that is narrow, the quiet line that the Thread keeps of the
//! choice and of the way back to the first, the line of a fallback that the agent made, and the rows that `/model` lists for the name. The list of the models tells the two apart (a second
//! line under the name, `model_menu::repeats`); what is chosen has to stay told apart wherever the choice is read again. No agent runs: the settings are told by hand, and the engine takes
//! what is asked as `model_notes` has it. The text system of a test measures every letter at the same width, wider than a real font does, so the widths where a chip is cut are the test's own.

use super::composer_and_bar::boxes_drawn;
use super::effort_card::without_motion;
use super::field_glide::settle;
use super::menus_and_slash::{chip_of, levels_of, menu_boxes, models_of, one_turn, slash_window, write_and_send};
use super::model_notes::{engine_now, engine_takes, lines, press, seen, set, step};
use super::*;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// The rows of a list of models: where the agent lists each (the label of its provider, or none), its value and its name.
type Rows = Vec<(&'static str, &'static str, &'static str)>;

const OPENAI: &str = "openai/gpt-5";
const AZURE: &str = "azure-openai/gpt-5";
const CLAUDE: &str = "anthropic/claude-sonnet-4";

/// Lists of an agent's models, each with two rows of one name (the first two) and one that has no twin.
fn lists() -> Vec<(&'static str, Rows)> {
    vec![
        // The two providers end in the same letters: what is cut off the end of the words says nothing that tells them apart.
        ("OpenAI and Azure OpenAI", vec![("OpenAI", OPENAI, "GPT-5"), ("Azure OpenAI", AZURE, "GPT-5"), ("Anthropic", CLAUDE, "Claude Sonnet 4")]),
        // The same, with a name that is longer.
        ("a longer name", vec![("OpenAI", OPENAI, "Claude Opus 4.1"), ("Azure OpenAI", AZURE, "Claude Opus 4.1"), ("Anthropic", CLAUDE, "Claude Sonnet 4")]),
        // No provider is listed and the two ids begin alike: only the ends of the ids tell them apart, as in the list that omp recorded (`provider-a/model-e`, `provider-a/model-g`).
        ("two ids of one beginning", vec![("", "openai/gpt-5-fast", "GPT-5"), ("", "openai/gpt-5-slow", "GPT-5"), ("", CLAUDE, "Claude Sonnet 4")]),
        // Providers that have little in common.
        ("Anthropic and Bedrock Anthropic", vec![("Anthropic", CLAUDE, "Claude Sonnet 4.5"), ("Bedrock Anthropic", "bedrock/claude-sonnet-4", "Claude Sonnet 4.5"), ("OpenAI", OPENAI, "GPT-5")]),
    ]
}

/// The agent's model setting for `rows` with `current` in use, and how much it thinks (a Thread of this agent has both).
fn items_of(rows: &Rows, current: &str) -> Vec<chat::Setting> {
    let list: Vec<(&str, &str, &str, &str)> = rows.iter().map(|(group, value, name)| (*group, *value, *name, "")).collect();
    vec![models_of(&list, current), levels_of("high")]
}

/// A Thread of an agent that has answered once and says these settings.
fn thread_with(items: Vec<chat::Setting>) -> Vec<Event> {
    let mut said = one_turn();
    said.push(Event::Settings { items });
    said
}

/// What the engine tells of the settings after it took a change, or at the start of a session: a frame of them, with the window looking at it.
fn engine_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, items: Vec<chat::Setting>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
}

/// The card `width` wide, drawn until the bar has settled (the bar is measured a frame after the card), and what the window names in it.
fn drawn_at(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, width: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(760.0)));
    window.bounds_changed(cx);
    view.update(cx, |_, cx| cx.notify());
    for _ in 0..4 {
        window.render_frame(cx);
    }
    settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// What the chip says of the model in use: its name and, where another model has that name, where it comes from.
fn chip_says(cx: &mut App, view: &Entity<ChatView>) -> Option<(String, Option<String>)> {
    let control = view.read(cx).setup(cx).footer.model?;
    let route = crate::chat_ui::model_menu::chip_route(&control).map(|route| route.short);
    Some((control.chip.to_string(), route))
}

/// What the layout leaves of `words` in a box `width` wide, cut as the element cuts it: from the end for a name, from the middle for a route. The same call of the text system that the element
/// makes, at the size of the chip's words.
fn cut(cx: &mut App, window: &Window, words: &str, width: f32, from: gpui_kit::TruncateFrom) -> String {
    let style = window.text_style();
    let text = SharedString::from(words.to_string());
    let runs = vec![style.to_run(text.len())];
    let mut wrapper = cx.text_system().line_wrapper(style.font(), px(META));
    let (shown, _) = wrapper.truncate_line(text, px(width), "\u{2026}", &runs, from);
    shown.to_string()
}

/// What the chip reads at one pane: the name as its box leaves it and the route as its box leaves it, with how much room each box has. None where the chip says no name.
struct Reads {
    name: String,
    route: String,
    name_room: f32,
    name_whole: bool,
    route_whole: bool,
}

fn reads(cx: &mut App, window: &Window, boxes: &Boxes, name: &str, route: &str) -> Option<Reads> {
    let whole = boxes.get("chat-model-name")?;
    // A chip that says the name of a model with a twin says the route in a box of its own, inside the box of the name.
    let route_box = boxes.get("chat-model-route").unwrap_or_else(|| panic!("the chip says {name} and not where it comes from: {boxes:?}"));
    let name_room = (whole.2 - route_box.2).max(0.0);
    let said = format!(" \u{b7} {route}");
    let (shown_name, shown_route) = (cut(cx, window, name, name_room, gpui_kit::TruncateFrom::End), cut(cx, window, &said, route_box.2, gpui_kit::TruncateFrom::Middle));
    Some(Reads { name_whole: shown_name == name, route_whole: shown_route == said, name: shown_name, route: shown_route, name_room })
}

/// The panes that the scan of the chip visits: from the narrowest, where the chip says its mark alone, to the width where it says all.
fn panes() -> Vec<f32> {
    (300..=480).step_by(5).chain((500..=900).step_by(50)).map(|pane| pane as f32).collect()
}

#[gpui_kit::test]
fn the_chip_of_a_card_of_any_width_keeps_two_models_of_one_name_apart_and_gives_up_the_name_before_the_route(cx: &mut TestAppContext) {
    let first = lists().remove(0).1;
    let (_guard, handle, terminal, view) = slash_window(cx, thread_with(items_of(&first, OPENAI)));
    let (mut wrong, mut table, mut said_a_name) = (Vec::new(), Vec::new(), 0usize);
    without_motion(cx, |cx| {
        for (label, rows) in lists() {
            let twins = [rows[0].1, rows[1].1];
            for pane in panes() {
                let mut read: Vec<Option<Reads>> = Vec::new();
                for value in twins {
                    engine_says(cx, &terminal, &view, items_of(&rows, value));
                    let shown = step(cx, handle, |window, cx| {
                        let boxes = drawn_at(window, cx, &view, pane);
                        let (name, route) = chip_says(cx, &view).expect("the agent lists models");
                        let route = route.unwrap_or_else(|| panic!("{label}: the chip of {value} says where it comes from: {name}"));
                        reads(cx, window, &boxes, &name, &route)
                    });
                    read.push(shown);
                }
                table.push(format!(
                    "{label} at {pane}: {:?} | {:?}",
                    read[0].as_ref().map(|read| format!("{}{}", read.name, read.route)),
                    read[1].as_ref().map(|read| format!("{}{}", read.name, read.route))
                ));
                for (value, read) in twins.iter().zip(&read) {
                    // The name gives way first: where it is cut but still has room of its own the route is whole, and a route that is cut leaves the name no room.
                    if let Some(read) = read.as_ref().filter(|read| !read.name_whole && read.name_room > 1.0 && !read.route_whole) {
                        wrong.push(format!("{label} at {pane}: {value} cuts the route ({:?}) while its name ({:?}) still has {} points", read.route, read.name, read.name_room));
                    }
                }
                if let (Some(one), Some(other)) = (&read[0], &read[1]) {
                    said_a_name += 1;
                    if (&one.name, &one.route) == (&other.name, &other.route) {
                        wrong.push(format!("{label} at {pane}: both chips read {:?}", format!("{}{}", one.name, one.route)));
                    }
                }
            }
        }
    });
    eprintln!("what the chip reads at each pane (the first model | the second):\n{}", table.join("\n"));
    assert!(said_a_name > 30, "the scan reaches panes where the chip says a name: {said_a_name}");
    assert!(wrong.is_empty(), "{} panes where two models of one name read alike in the chip, or the route is cut before the name:\n{}", wrong.len(), wrong.join("\n"));
}

#[gpui_kit::test]
fn the_chip_of_a_model_that_has_no_twin_is_one_box_as_it_was(cx: &mut TestAppContext) {
    let rows = lists().remove(0).1;
    let (_guard, handle, _terminal, view) = slash_window(cx, thread_with(items_of(&rows, CLAUDE)));
    without_motion(cx, |cx| {
        for pane in [300.0, 420.0, 600.0, 900.0] {
            let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, &view, pane));
            assert!(!boxes.contains_key("chat-model-route"), "a name that no other model has says no route at {pane}: {boxes:?}");
        }
        let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, &view, 900.0));
        assert!(boxes.contains_key("chat-model-name"), "and the chip says its name where there is room: {boxes:?}");
    });
}

/// The values of the rows that the list lights as the model in use, which is one row and the row of the value the agent said.
fn in_use(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).setup(cx).footer.model.map(|control| control.rows.iter().filter(|row| row.current).map(|row| row.value.clone()).collect()).unwrap_or_default())
}

/// The model `value` chosen in the list that the chip opens, which the engine takes: the way a hand does it (`model_notes::choose_model` is the same for Claude's own list, whose values
/// need no slug).
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, value: &str) {
    let items = engine_now(cx, terminal);
    let boxes = menu_boxes(cx, handle, terminal, view, "Claude", &items, chip_of(&items, "model"));
    let name = format!("chat-setting-model-{}", crate::probe::slug(value, || "value".to_string()));
    assert!(boxes.contains_key(&name), "the list has a row for {value}: {:?}", boxes.keys().filter(|name| name.contains("model")).collect::<Vec<_>>());
    press(cx, handle, &name);
    engine_takes(cx, terminal, "model", value);
    seen(cx, handle);
}

#[gpui_kit::test]
fn a_model_chosen_among_two_of_one_name_is_told_in_the_thread_with_its_route_and_the_way_back_takes_the_line_away(cx: &mut TestAppContext) {
    let rows = lists().remove(0).1;
    let (_guard, handle, terminal, view) = slash_window(cx, thread_with(items_of(&rows, OPENAI)));
    without_motion(cx, |cx| {
        forget_told();
        let route = |cx: &mut TestAppContext| step(cx, handle, |_, cx| chip_says(cx, &view)).and_then(|(_, route)| route);
        assert_eq!(route(cx).as_deref(), Some("OpenAI"), "the chip says the route of the model in use");
        // The second of the two is chosen: the agent is asked for it, the chip says its route, and the Thread's line says which GPT-5 it is.
        choose(cx, handle, &terminal, &view, AZURE);
        assert_eq!(said_so(), [set("model", AZURE)], "the agent is asked for the value of the row that was pressed");
        assert_eq!(route(cx).as_deref(), Some("Azure OpenAI"), "the chip follows the value that was chosen");
        assert_eq!(in_use(cx, &view), [AZURE], "and the list lights that row and not the row of the same name");
        let line = lines(cx, &terminal);
        assert_eq!(line.len(), 1, "one line for the choice: {line:?}");
        assert!(line[0].contains("GPT-5") && line[0].contains("Azure OpenAI"), "the line of the Thread says which of the two it is: {line:?}");
        // The agent says its settings again (a Thread that is read again, a session that starts over): the second is still the one in use, and nothing is said twice.
        engine_says(cx, &terminal, &view, items_of(&rows, AZURE));
        seen(cx, handle);
        assert_eq!(route(cx).as_deref(), Some("Azure OpenAI"), "the chip is the second's after the agent said its settings again");
        assert_eq!(in_use(cx, &view), [AZURE], "and so is the row of the list that is lit");
        assert_eq!(lines(cx, &terminal), line, "and the line is the same");
        // The way back to the first is to where the run of changes began: its line goes, and the chip is the first's again.
        choose(cx, handle, &terminal, &view, OPENAI);
        assert_eq!(said_so(), [set("model", AZURE), set("model", OPENAI)]);
        assert_eq!(route(cx).as_deref(), Some("OpenAI"), "and the chip is the first's again");
        assert_eq!(in_use(cx, &view), [OPENAI], "with its row lit");
        assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "a change that comes back to where it began leaves nothing to say");
        // The second again, and the line is the second's and not a line of the first that was left behind.
        choose(cx, handle, &terminal, &view, AZURE);
        assert_eq!(lines(cx, &terminal), line);
    });
}

#[gpui_kit::test]
fn a_model_that_the_agent_moves_to_its_twin_is_told_with_the_route_of_each(cx: &mut TestAppContext) {
    let rows = lists().remove(0).1;
    let (_guard, _handle, terminal, view) = slash_window(cx, thread_with(items_of(&rows, OPENAI)));
    // The window looks at the Thread, as it does when the agent first speaks, and the seconds in which the agent settles pass.
    cx.update(|cx| view.update(cx, |view, cx| view.sync(cx)));
    crate::widgets::advance_clock(std::time::Duration::from_secs(10));
    engine_says(cx, &terminal, &view, items_of(&rows, AZURE));
    let said = lines(cx, &terminal);
    assert_eq!(said.len(), 1, "one line for the fallback: {said:?}");
    let (left, took) = said[0].split_once('\u{2192}').unwrap_or_else(|| panic!("the line has an arrow: {said:?}"));
    assert!(left.contains("OpenAI") && !left.contains("Azure"), "the model that was left is the first: {said:?}");
    assert!(took.contains("Azure OpenAI"), "the model that was taken is the second: {said:?}");
}

#[gpui_kit::test]
fn the_rows_of_a_typed_model_command_that_two_models_fit_tell_them_apart(cx: &mut TestAppContext) {
    let rows = lists().remove(0).1;
    let (_guard, handle, terminal, view) = slash_window(cx, thread_with(items_of(&rows, OPENAI)));
    forget_told();
    // `GPT-5` is just the name of both, so neither is chosen: the field keeps the words and the two are listed under it.
    step(cx, handle, |window, cx| write_and_send(&view, "/model gpt-5", window, cx));
    assert!(said_so().is_empty(), "nothing is switched while two fit: {:?}", said_so());
    let listed: Vec<(String, String)> = cx.update(|cx| {
        let view = view.read(cx);
        let offering = view.offering.as_ref().expect("the two models are listed under the field");
        offering.rows.iter().map(|offer| (offer.title(), offer.note_shown(false))).collect()
    });
    assert_eq!(listed.len(), 2, "the two models of the name: {listed:?}");
    assert_ne!(listed[0], listed[1], "the two rows of the list say which model each is: {listed:?}");
    // The second row is chosen in the list: the agent is asked for the model of that row, and the Thread says which GPT-5 it is.
    step(cx, handle, |window, cx| view.update(cx, |view, cx| view.offer_accept(Some(1), window, cx)));
    assert_eq!(said_so(), [set("model", AZURE)], "the row that was chosen is the model that the agent is asked for");
    let told = lines(cx, &terminal);
    assert!(told.len() == 1 && told[0].contains("Azure OpenAI"), "the line of the Thread says which of the two it chose: {told:?}");
}

//! The first menu's tab of an agent that has no list of models, in a window (the owner's A986f, «дсх чет не подгружает модели»): dsh, Gemini CLI and Grok cannot be asked for their models
//! with no Thread of them, so until a Thread of theirs had listed some their tab was a field that searched nothing over the one row `Continue with dsh`. The tab now has no field, says why
//! in one quiet line over the row, and the menu keeps its foot at the chip. With the field not drawn the keyboard must still be the menu's: a focus handle that no drawn element holds is none,
//! and a key then goes to the window and not to the menu, so Escape, Return, the arrows and Left and Right are pinned here. A tab that has a list keeps its field. No agent runs.

use super::menus_and_slash::{chip_of, close_menu, names_with, open_menu};
use super::model_agent_tabs::{click, lit_tab, press, seen, settings, tell, watch_picks, window_of};
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};

fn ready(name: &str, in_use: bool) -> AgentRow {
    AgentRow { id: crate::catalogue::slug(name), name: name.into(), word: String::new(), command: String::new(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// The window's list when Claude Code is the Thread's agent and dsh and Codex are ready too.
fn agents() -> AgentList {
    AgentList { rows: vec![ready("Claude Code", true), ready("dsh", false), ready("Codex", false)], current: "Claude Code".into(), ..AgentList::default() }
}

fn key_of(name: &str) -> &'static str {
    crate::vendors::by_name(name).unwrap_or_else(|| panic!("{name} is a card")).spec().key
}

/// The first menu of the Thread's chip of the model, opened in a window of 860 by 760 (a menu that is open is shut first).
fn opened(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> Boxes {
    let items = settings();
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, terminal, view, "Claude Code", &items, chip_of(&items, "model"))
    })
    .unwrap()
}

/// What is drawn once what eases in (about 200 ms of the wall clock) has come to rest.
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    crate::widgets::advance_clock(std::time::Duration::from_millis(400));
    seen(cx, handle)
}

/// How far the first menu reaches in what is drawn: its top and its foot.
fn reach(boxes: &Boxes) -> (f32, f32) {
    let menu = boxes.get("chat-model-menu").unwrap_or_else(|| panic!("the first menu is drawn: {:?}", names_with(boxes, "chat-")));
    (menu.1, menu.1 + menu.3)
}

/// The rows of dsh's models that the list draws (`chat-setting-model-dsh-...`).
fn rows_of_dsh(boxes: &Boxes) -> Vec<String> {
    names_with(boxes, "chat-setting-model-dsh-").into_iter().filter(|name| !name.contains("-star")).collect()
}

#[gpui_kit::test]
fn the_tab_of_an_agent_with_no_list_has_no_field_says_why_over_its_row_and_the_menu_keeps_its_foot_at_the_chip(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    crate::testkit::small_jobs::forget(key_of("dsh"));
    tell(cx, &view, agents);
    let open = opened(cx, handle, &terminal, &view);
    assert!(open.contains_key("chat-model-search"), "the Thread's own tab has its field, as it had: {open:?}");
    let (top, foot) = reach(&open);

    click(cx, handle, "chat-model-tab-dsh");
    let boxes = settled(cx, handle);
    let drawn = names_with(&boxes, "chat-model-");
    assert_eq!(lit_tab(&boxes), ["dsh"], "{drawn:?}");
    assert!(!boxes.contains_key("chat-model-search"), "there is nothing to search on the tab of an agent that listed no models, so no field: {drawn:?}");
    let (line, row, menu) = (boxes.get("chat-model-nolist"), boxes.get("chat-model-continue-dsh"), boxes["chat-model-menu"]);
    let (line, row) = (line.unwrap_or_else(|| panic!("the line that says why is drawn: {drawn:?}")), row.unwrap_or_else(|| panic!("the row that goes on with dsh stays: {drawn:?}")));
    assert!(line.1 < row.1, "the line stands over the row: {line:?} {row:?}");
    assert!(line.0 >= menu.0 && line.0 + line.2 <= menu.0 + menu.2 + 0.5, "the line is inside the menu: {line:?} {menu:?}");
    assert!(boxes.contains_key("chat-model-tabs"), "the row of tabs is where it was: {drawn:?}");
    assert!(rows_of_dsh(&boxes).is_empty(), "and no model is made up: {drawn:?}");
    // The menu opens upward from its chip, so its foot stays where it was; its top edge follows the rows (the one row and the line over it, with no blank foot), and it is never taller than the
    // Thread's own tab, which the plan of the menu is made for.
    let (shown_top, shown_foot) = reach(&boxes);
    assert!((shown_foot - foot).abs() <= 0.5, "the menu's foot stays at the chip: {foot} against {shown_foot}");
    assert!(shown_foot - shown_top <= foot - top + 0.5, "the tab with no list is no taller than the tab with the field: {top} {foot} against {shown_top} {shown_foot}");

    // Back on the Thread's own tab the field is drawn again, in the same place.
    click(cx, handle, "chat-model-tab-claude-code");
    let back = settled(cx, handle);
    assert!(back.contains_key("chat-model-search") && !back.contains_key("chat-model-nolist"), "{:?}", names_with(&back, "chat-model-"));
    assert_eq!(reach(&back), (top, foot), "and the menu is where it was");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

/// The window's list with an agent of a long name ready too, one that Cursio has no card for, so its tab says the plain sentence that dsh's does.
const LONG_NAME: &str = "Stand-in Agent With A Long Name";

fn with_long_name() -> AgentList {
    let mut list = agents();
    list.rows.push(ready(LONG_NAME, false));
    list
}

/// His A1013d (`pack_cards_text_walls_1119`): the line began with the name of the agent, which the tab, the row under the line and the chip say already, and it ran to two lines for
/// `Gemini CLI` where it was one for `dsh` (the picture `83_models_gemini`). It is one line whatever the name is. The test platform sets every character 0.6 of its size wide (7.2 points at 12), about 1.4
/// times the app's face, and the menu's words are about 38 characters wide there: the old sentence was two lines for BOTH names here and could not tell them apart, so the test asks for one line.
/// MENDED to the new fact (b4748): the card of Gemini CLI names the command that would list its models and its line says that Cursio has not run it, a second sentence and so two lines on purpose;
/// what the pin keeps is that the NAME makes no line longer, so it is asked of a name of thirty-one letters whose line is the plain one, against dsh's.
#[gpui_kit::test]
fn the_line_that_says_why_there_is_no_list_is_one_line_for_a_long_name_as_for_a_short_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    crate::testkit::small_jobs::forget(key_of("dsh"));
    tell(cx, &view, with_long_name);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-dsh");
    let short = settled(cx, handle).get("chat-model-nolist").copied().expect("the line of dsh is drawn");
    let tab = crate::catalogue::slug(LONG_NAME);
    click(cx, handle, &format!("chat-model-tab-{tab}"));
    let boxes = settled(cx, handle);
    assert_eq!(lit_tab(&boxes), [tab.as_str()], "{:?}", names_with(&boxes, "chat-model-"));
    let long = boxes.get("chat-model-nolist").copied().unwrap_or_else(|| panic!("the line of the long name is drawn: {:?}", names_with(&boxes, "chat-model-")));
    assert!((long.3 - short.3).abs() <= 0.5, "one line for dsh, {} points, and as tall for the long name: {short:?} {long:?}", short.3);
    assert!(long.3 < 2.0 * crate::chat_ui::META, "and it is one line of the quiet size, not two: {long:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

/// The window's list with Gemini CLI ready too: its card names the command that would list its models, so the line over its row is the plain sentence and a second one.
fn with_gemini() -> AgentList {
    let mut list = agents();
    list.rows.push(ready("Gemini CLI", false));
    list
}

/// A picture of the Gemini CLI tab showed the row that goes on cut across its middle by the foot of its list: the line over the row runs to two lines and the box was as tall as one row and
/// a line. What is pinned is that what the tab holds is inside the box that holds it, the box following what it holds and no size of its own.
#[gpui_kit::test]
fn the_row_that_goes_on_is_whole_inside_its_list_when_the_line_over_it_runs_to_two_lines(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    crate::testkit::small_jobs::forget(key_of("Gemini CLI"));
    tell(cx, &view, with_gemini);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-gemini-cli");
    let boxes = settled(cx, handle);
    let drawn = names_with(&boxes, "chat-model-");
    assert_eq!(lit_tab(&boxes), ["gemini-cli"], "{drawn:?}");
    let line = boxes.get("chat-model-nolist").copied().unwrap_or_else(|| panic!("the line that says why is drawn: {drawn:?}"));
    let row = boxes.get("chat-model-continue-gemini-cli").copied().unwrap_or_else(|| panic!("the row that goes on is drawn: {drawn:?}"));
    let list = boxes.get("chat-model-inline-list").copied().unwrap_or_else(|| panic!("the list that holds them is drawn: {drawn:?}"));
    assert!(line.3 >= 2.0 * crate::chat_ui::META, "the premise: the card's sentence is two lines here, or this proves nothing: {line:?}");
    assert!(row.1 + row.3 <= list.1 + list.3 + 0.5, "the row that goes on is whole inside the list that holds it: {row:?} in {list:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

/// b4862: a tab with no list holds the card at the height of the Thread's own tab, so that the strip stays where it was, and a sentence of two lines and one row stood over about two thirds of
/// blank air. The sentence stands under the strip and the row that goes on with the agent at the foot of the card, near the composer, as the row under a list stands; the card is as it was.
#[gpui_kit::test]
fn the_row_that_goes_on_stands_at_the_foot_of_the_card_and_the_line_that_says_why_under_the_strip(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    crate::testkit::small_jobs::forget(key_of("Gemini CLI"));
    tell(cx, &view, with_gemini);
    let open = opened(cx, handle, &terminal, &view);
    let reached = reach(&open);
    click(cx, handle, "chat-model-tab-gemini-cli");
    let boxes = settled(cx, handle);
    let drawn = names_with(&boxes, "chat-model-");
    let get = |name: &str| boxes.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn: {drawn:?}"));
    let (line, row, rule, menu) = (get("chat-model-nolist"), get("chat-model-continue-gemini-cli"), get("chat-model-tabs-rule"), get("chat-model-menu"));
    let (between, over_line, under_row) = (row.1 - (line.1 + line.3), line.1 - (rule.1 + rule.3), menu.1 + menu.3 - (row.1 + row.3));
    assert!(line.1 >= rule.1 - 0.5 && over_line < between, "the line that says why stands right under the strip, nearer to it than to the row: {line:?} under {rule:?}");
    assert!(row.1 >= line.1 + line.3 - 0.5, "the row that goes on is under the line: {row:?} {line:?}");
    assert!(under_row < between, "the row that goes on stands at the foot of the card, nearer to it than to the line, and not under the line with the air below it: {row:?} in {menu:?}");
    let now = reach(&boxes);
    assert!((now.0 - reached.0).abs() <= 0.5 && (now.1 - reached.1).abs() <= 0.5, "and the card is the height and the place that it had, so that the strip stays where it was: {reached:?} against {now:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn with_no_field_drawn_escape_still_closes_the_menu_and_return_takes_the_row_that_is_lit(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    crate::testkit::small_jobs::forget(key_of("dsh"));
    tell(cx, &view, agents);
    let (asked, _listening) = watch_picks(&view, cx);

    // Escape closes the menu from the tab that has no field.
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-dsh");
    let boxes = settled(cx, handle);
    assert!(!boxes.contains_key("chat-model-search") && boxes.contains_key("chat-model-nolist"), "{:?}", names_with(&boxes, "chat-model-"));
    press(cx, handle, "escape");
    cx.run_until_parked();
    let gone = seen(cx, handle);
    assert!(!gone.contains_key("chat-model-menu") && !gone.contains_key("chat-model-tabs"), "one Escape shuts the menu: {:?}", names_with(&gone, "chat-"));
    assert!(asked.borrow().is_empty(), "and chooses nothing: {:?}", asked.borrow());

    // Down lights the one row and Return takes it: the Thread goes on with dsh and no model is carried.
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-dsh");
    let again = settled(cx, handle);
    assert!(!again.contains_key("chat-model-search"), "{:?}", names_with(&again, "chat-model-"));
    press(cx, handle, "down");
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["agent dsh alt=false"], "Return on the lit row switches the Thread to dsh, with no model");
    let done = seen(cx, handle);
    assert!(!done.contains_key("chat-model-menu"), "and the menu is done: {:?}", names_with(&done, "chat-"));
}

#[gpui_kit::test]
fn the_same_tab_has_its_field_once_a_list_is_kept_and_left_and_right_walk_the_tabs_when_the_list_goes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    crate::testkit::small_jobs::forget(key_of("dsh"));
    tell(cx, &view, agents);
    crate::small_jobs::seen(key_of("dsh"), vec![("m1".to_string(), "Model One".to_string()), ("m2".to_string(), "Model Two".to_string())]);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-dsh");
    let boxes = settled(cx, handle);
    let drawn = names_with(&boxes, "chat-model-");
    assert!(boxes.contains_key("chat-model-search"), "an agent that listed models has the field that searches them: {drawn:?}");
    assert!(!boxes.contains_key("chat-model-nolist") && !boxes.contains_key("chat-model-continue-dsh"), "and no line that says it has none: {drawn:?}");
    assert_eq!(rows_of_dsh(&boxes).len(), 2, "{drawn:?}");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("two", window, cx))).unwrap();
    let narrowed = seen(cx, handle);
    assert_eq!(rows_of_dsh(&narrowed).len(), 1, "the words went into the field: {:?}", names_with(&narrowed, "chat-model-"));

    // The list goes (the store forgets it) while words stand in the field: the tab says why and has no field, and the words are nobody's caret, so the keys walk the tabs.
    crate::testkit::small_jobs::forget(key_of("dsh"));
    let gone = seen(cx, handle);
    assert!(!gone.contains_key("chat-model-search") && gone.contains_key("chat-model-nolist"), "{:?}", names_with(&gone, "chat-model-"));
    let walked = press(cx, handle, "right");
    assert_eq!(lit_tab(&walked), ["codex"], "Right walks to the next tab: {:?}", names_with(&walked, "chat-model-"));
    // Codex has told nothing either, and no read of its models goes on in a window test, so its tab is the same quiet line over its own row: the rule is every other agent's, not dsh's alone.
    let drawn = names_with(&walked, "chat-model-");
    assert!(walked.contains_key("chat-model-nolist") && walked.contains_key("chat-model-continue-codex") && !walked.contains_key("chat-model-search"), "{drawn:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

/// The window's list with every agent whose tab has no list ready too: the ones whose card names the command that would list their models (a second sentence, so two lines), dsh and Codex, whose sentence is
/// the plain one, and one that Cursio has no card for.
fn with_every_tab_that_has_no_list() -> AgentList {
    let mut list = agents();
    for name in ["Gemini CLI", "Antigravity", "Devin", "Droid", LONG_NAME] {
        list.rows.push(ready(name, false));
    }
    list
}

/// The screens of `83_models_gemini` showed the row that goes on cut across its middle under a sentence that ran to two lines, and a note that grows on any other tab would cut its row the same way. The card is the
/// card of the Thread's own tab, at the width it has there, and on EVERY tab that has no list the sentence and the row under it are whole inside it.
#[gpui_kit::test]
fn on_every_tab_that_has_no_list_the_sentence_and_the_row_that_goes_on_are_whole_inside_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let names = ["dsh", "Codex", "Gemini CLI", "Antigravity", "Devin", "Droid", LONG_NAME];
    for name in names {
        if let Some(card) = crate::vendors::by_name(name) {
            crate::testkit::small_jobs::forget(card.spec().key);
        }
    }
    tell(cx, &view, with_every_tab_that_has_no_list);
    let own = opened(cx, handle, &terminal, &view);
    let (top, foot) = reach(&own);
    let width = own["chat-model-menu"].2;
    let mut two_lines = 0;
    for name in names {
        let slug = crate::catalogue::slug(name);
        click(cx, handle, &format!("chat-model-tab-{slug}"));
        let boxes = settled(cx, handle);
        let drawn = names_with(&boxes, "chat-model-");
        assert_eq!(lit_tab(&boxes), [slug.as_str()], "{name}: {drawn:?}");
        let get = |what: &str| boxes.get(what).copied().unwrap_or_else(|| panic!("{name}: {what} is drawn: {drawn:?}"));
        let (line, row, menu) = (get("chat-model-nolist"), get(&format!("chat-model-continue-{slug}")), get("chat-model-menu"));
        assert!((menu.2 - width).abs() <= 0.5, "{name}: the card is the one of the Thread's own tab, {width} wide: {menu:?}");
        assert!(line.1 >= menu.1 && line.0 >= menu.0 && line.0 + line.2 <= menu.0 + menu.2 + 0.5, "{name}: the sentence is inside the card: {line:?} in {menu:?}");
        assert!(row.1 >= line.1 + line.3 - 0.5, "{name}: the row stands under the sentence: {row:?} {line:?}");
        assert!(row.0 >= menu.0 && row.0 + row.2 <= menu.0 + menu.2 + 0.5 && row.1 + row.3 <= menu.1 + menu.3 + 0.5, "{name}: the row is whole inside the card: {row:?} in {menu:?}");
        let (shown_top, shown_foot) = reach(&boxes);
        assert!(shown_foot - shown_top <= foot - top + 0.5, "{name}: the card is no taller than the Thread's own tab makes it: {top} {foot} against {shown_top} {shown_foot}");
        two_lines += usize::from(line.3 >= 2.0 * crate::chat_ui::META);
    }
    assert!(two_lines >= 4, "the premise: the four tabs whose card names a command have a sentence of two lines, or this proves nothing: {two_lines}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    for name in names {
        if let Some(card) = crate::vendors::by_name(name) {
            crate::testkit::small_jobs::forget(card.spec().key);
        }
    }
}

/// The window's list with the agents whose tab can show models and no Effort row, each with a quiet note under its models.
fn with_every_tab_that_has_a_note_under_its_models() -> AgentList {
    let mut list = AgentList { rows: vec![ready("Claude Code", true)], current: "Claude Code".into(), ..AgentList::default() };
    for name in ["Cursor Agent", "Gemini CLI", "Devin", "Droid", "Codex"] {
        list.rows.push(ready(name, false));
    }
    list
}

/// The same for a tab that has models: the quiet note under them, the card's own reason or the one that says the agent offered no levels, is whole inside the card on every tab that shows one.
#[gpui_kit::test]
fn on_every_tab_with_models_and_a_note_under_them_the_note_is_whole_inside_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let names = ["Cursor Agent", "Gemini CLI", "Devin", "Droid", "Codex"];
    for name in names {
        let key = key_of(name);
        crate::testkit::small_jobs::forget(key);
        crate::small_jobs::seen(key, vec![("m1".to_string(), "Model One".to_string()), ("m2".to_string(), "Model Two".to_string())]);
        crate::small_jobs::heard(key, None);
    }
    tell(cx, &view, with_every_tab_that_has_a_note_under_its_models);
    let own = opened(cx, handle, &terminal, &view);
    let width = own["chat-model-menu"].2;
    for name in names {
        let slug = crate::catalogue::slug(name);
        click(cx, handle, &format!("chat-model-tab-{slug}"));
        let boxes = settled(cx, handle);
        let drawn = names_with(&boxes, "chat-model-");
        assert_eq!(lit_tab(&boxes), [slug.as_str()], "{name}: {drawn:?}");
        let get = |what: &str| boxes.get(what).copied().unwrap_or_else(|| panic!("{name}: {what} is drawn: {drawn:?}"));
        let (note, menu) = (get("chat-model-foot-unknown"), get("chat-model-menu"));
        assert!((menu.2 - width).abs() <= 0.5, "{name}: the card is the one of the Thread's own tab, {width} wide: {menu:?}");
        assert!(note.0 >= menu.0 && note.0 + note.2 <= menu.0 + menu.2 + 0.5, "{name}: the note is inside the card across: {note:?} in {menu:?}");
        assert!(note.1 >= menu.1 && note.1 + note.3 <= menu.1 + menu.3 + 0.5, "{name}: the note is whole inside the card down: {note:?} in {menu:?}");
    }
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    for name in names {
        crate::testkit::small_jobs::forget(key_of(name));
    }
}

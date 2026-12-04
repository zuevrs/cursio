//! The switches of the pack "agents you can name and hear" (`build105`) on the Agents page, in the card of the page for every agent and behind More (the five lines of the note): each is off
//! until the file says otherwise, says in its row what it does and what off is, and a press picks its own key. The fold opens by itself for a line that is off (`tests/agents_told.rs`). The
//! walk of the whole pack is one script (`$RUN/agents_told_gui.sh`).

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (see `retry_turns_switch.rs`).
pub(super) fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
    let (body, at) = (first.at("settings-body"), first.at(name));
    let gone = cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y + gone - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// The titles of the rows of More on the Agents page, in their order, and the words under the row with this title, which is a row of More or of the card above it.
pub(super) fn rows_of_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, title: &str) -> (Vec<&'static str>, Option<String>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let card: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let words = rows.iter().chain(card.iter()).find(|row| row.title == title).and_then(|row| row.detail.as_ref().map(|(words, _)| words.to_string()));
            (rows.iter().map(|row| row.title).collect(), words)
        })
    })
    .expect("the window is open")
}

/// The titles of the rows of the card of the page for every agent, in their order: the rows that stand on the page itself and not behind More.
pub(super) fn rows_of_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.items(Page::Agents, window, cx).iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect())
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_switch_for_naming_tabs_is_off_to_begin_with_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "agents-name-tabs");
    let switch = boxes.at("agents-name-tabs");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window: {body:?} {switch:?}");
    assert!(said(cx, &view).contains("agents name tabs: off"), "{}", said(cx, &view));
    // A press turns it on and says only its own key.
    click(cx, handle, "agents-name-tabs");
    assert_eq!(*picked.borrow(), [Pick::AgentsNameTabs(true)]);
    // The file says it is on: the page says so, and a press turns it off.
    let on = Config { agents_name_tabs: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "agents-name-tabs");
    assert!(said(cx, &view).contains("agents name tabs: on"), "{}", said(cx, &view));
    click(cx, handle, "agents-name-tabs");
    assert_eq!(*picked.borrow(), [Pick::AgentsNameTabs(true), Pick::AgentsNameTabs(false)]);
}

#[gpui_kit::test]
fn the_row_of_the_switch_for_naming_tabs_stands_under_the_note_and_says_that_a_typed_name_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (_, off_words) = rows_of_more(cx, handle, &view, "Agents name their tabs");
    let card = rows_of_card(cx, handle, &view);
    let note = card.iter().position(|title| *title == "Note at the start of a session").expect("the row of the note is there");
    // Mended to the NEW fact: the row for naming holds for every agent, so it is in the card of the page, right under the note; the five lines of the note are behind More.
    assert_eq!(card.get(note + 1), Some(&"Agents name their tabs"), "it comes right under the note: {card:?}");
    assert_eq!(card.iter().filter(|title| **title == "Agents name their tabs").count(), 1, "one row: {card:?}");
    let off_words = off_words.expect("the row has words under its title");
    assert!(off_words.starts_with("Off:") && off_words.contains("A name that you typed always stays"), "{off_words}");
    drop(_guard);

    let on = Config { agents_name_tabs: true, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &on);
    let (_, on_words) = rows_of_more(cx, handle, &view, "Agents name their tabs");
    let on_words = on_words.expect("the row has words under its title");
    assert!(on_words.starts_with("On:") && on_words.contains("two to four words") && on_words.contains("A name that you typed stays"), "{on_words}");
}

// ---- t4: the five lines of the note ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_five_lines_of_the_note_have_a_row_each_under_the_note_and_say_what_the_line_tells(cx: &mut TestAppContext) {
    use crate::hint::Line;
    use crate::settings_ui::teach_page::tell_line_words;
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (titles, words) = rows_of_more(cx, handle, &view, "Tell it where it is, in the note");
    assert!(rows_of_card(cx, handle, &view).contains(&"Note at the start of a session"), "the row of the note is there");
    let rows: Vec<&str> = Line::SWITCHED.iter().map(|line| tell_line_words(*line).title).collect();
    // Mended to the NEW fact: the note's own row is in the card of the page, and the five rows of its lines are the first of More, in the order of its lines.
    assert_eq!(&titles[..5], rows.as_slice(), "the five rows begin More, in the order of the lines of the note: {titles:?}");
    // The note is off: each says so, so that a switch that is on and tells nothing is not a riddle.
    let words = words.expect("the row has words under its title");
    assert!(words.starts_with("That it is in a Cursio pane") && words.ends_with("Said when the note is on"), "{words}");
    drop(_guard);

    // The note is on: the row says what the line tells and no more.
    let on = Config { tell_agents: true, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &on);
    let (_, words) = rows_of_more(cx, handle, &view, "Tell it where it is, in the note");
    assert_eq!(words.as_deref(), Some("That it is in a Cursio pane, with other agents in the tab"));
}

#[gpui_kit::test]
fn a_press_on_the_switch_of_a_line_picks_that_lines_key_and_nothing_else(cx: &mut TestAppContext) {
    use crate::hint::Line;
    use crate::settings_ui::teach_page::tell_line_words;
    // Mended to the NEW fact (fix405): the switches of the five lines are shut while the note is off (`tell_lines_shut` says so), so the keys are
    // picked with the note on, which is when a press on a line means anything.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config { tell_agents: true, ..Config::default() });
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let body = drawn(cx, handle).at("settings-body");
    let mut expected = Vec::new();
    for line in Line::SWITCHED {
        let name = tell_line_words(line).probe;
        let boxes = page_down_to(cx, handle, &view, name);
        let switch = boxes.at(name);
        assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "{name} is in the page's window: {body:?} {switch:?}");
        click(cx, handle, name);
        expected.push(Pick::TellLine(line, false));
        assert_eq!(*picked.borrow(), expected, "a press on {name} picks its key and no other");
    }
}

#[gpui_kit::test]
fn a_line_that_the_file_turned_off_shows_its_switch_off_and_a_press_turns_it_on(cx: &mut TestAppContext) {
    use crate::hint::Line;
    let off = Config { tell_agents: true, tell_pictures: false, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &off);
    let (picked, _listening) = listen(cx, &view);
    // The fold opens by itself for a line that is off (`more_is_set`); `open_more` presses nothing when it is open already.
    super::agents_calm::open_more(cx, handle, &view);
    page_down_to(cx, handle, &view, "tell-pictures");
    click(cx, handle, "tell-pictures");
    assert_eq!(*picked.borrow(), [Pick::TellLine(Line::Pictures, true)]);
}

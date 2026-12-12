//! The switch of the pack "agents you can name and hear" (`build105`) on the Agents page, in the card of the page for every agent: it is off until the file says otherwise, says in its row what it
//! does and what off is, and a press picks its own key. The five lines of the note have no row (the page keeps the note as one switch); the helpers below are the other tests' too.

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again.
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

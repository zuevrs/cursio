//! The switch `Draw visuals in replies` on the Agents page, behind More: one row, with the words that say what it is and that what it draws has no network, and a switch that is
//! off until the file says it is on and writes its key (`Pick::DrawVisuals`). A file that says it is on opens More, as the other choices of a Thread do, and a search finds the row.
//! What the key does to a reply is in `chat_ui::visual`.

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (see `retry_turns_switch.rs`).
fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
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

fn is_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS))
}

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_one_row_for_the_visuals_that_says_what_it_is_and_that_it_has_no_network(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Draw visuals in replies").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the task says: {titles:?}");
            // Mended to the new fact (b2780 landed first): the row `Ask before an old Thread` came after `Carry on agents after a restart`, so the last of the choices that were there is that one.
            // Mended again to the new fact (b2837): `Offer to compact a quiet Thread` stands right after it (the two questions about a Thread that has been left), so the last of them is that one.
            // Mended to the new fact (b1702): `Fence OpenCode, omp and Pi` stands between the two, so the last of the choices that were there is that one.
            let last = titles.iter().position(|title| *title == "Fence OpenCode, omp and Pi").expect("the row of the fence is there");
            assert_eq!(at[0], last + 1, "it comes right after the last of the choices that were there, so that the rows above it keep their places: {titles:?}");
            let hint = rows[at[0]].detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            assert_eq!(
                hint.as_ref().map(|(words, _)| words.as_str()),
                Some("A chart, mockup or demo that an agent draws in a reply is shown in place, in a view with no network."),
                "its words say what it is, and that it has no network"
            );
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_switch_is_off_until_the_file_says_it_is_on_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "settings-draw-visuals");
    let switch = boxes.at("settings-draw-visuals");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-draw-visuals-in-replies"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: the switch is off, so a press turns it on.
    click(cx, handle, "settings-draw-visuals");
    assert_eq!(*picked.borrow(), [Pick::DrawVisuals(true)]);
    // The file says it is on: a press turns it off.
    let on = Config { draw_visuals: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-draw-visuals");
    click(cx, handle, "settings-draw-visuals");
    assert_eq!(*picked.borrow(), [Pick::DrawVisuals(true), Pick::DrawVisuals(false)]);
}

#[gpui_kit::test]
fn the_more_of_agents_opens_for_visuals_that_are_on_and_stays_shut_for_the_default_said_in_words(cx: &mut TestAppContext) {
    {
        // (One window at a time: a window holds the lock of the tests until its guard goes, so the first is closed before the next is opened.)
        let said = Config::parse("draw_visuals = false").unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &said);
        assert!(!drawn(cx, handle).has("settings-draw-visuals") && !is_open(cx, &view), "the default in as many words is no reason to open More");
    }
    let on = Config::parse("draw_visuals = true").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &on);
    let boxes = drawn(cx, handle);
    assert!(is_open(cx, &view), "More is open from the first frame for visuals that are on");
    assert!(boxes.has("settings-draw-visuals"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_search_finds_the_row_behind_more_and_opens_the_fold_on_the_hit(cx: &mut TestAppContext) {
    for typed in ["visual", "chart", "mockup", "draw visuals", "network"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        let rows = super::agent_list::found(cx, handle, &view, typed);
        let wanted = "agents/Draw visuals in replies";
        let at = rows.iter().position(|row| row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).unwrap();
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("  advanced open: agents\n"), "{typed:?}: {}", said(cx, &view));
        assert!(boxes.has("settings-draw-visuals"), "{typed:?}: the switch is drawn after the hit opened More");
    }
}

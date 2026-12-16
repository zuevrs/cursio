//! The switch `Draw visuals in replies` on the Agents page, on the tab Thread in view: one row, with the words that say what it is and that what it draws has no network, and a switch that is
//! off until the file says it is on and writes its key (`Pick::DrawVisuals`). A file that says it is on opens no fold, as it is in view, and a search finds the row and goes to its tab.
//! What the key does to a reply is in `chat_ui::visual`.

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (see `agents_told.rs`).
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
fn the_tab_thread_has_one_row_for_the_visuals_that_says_what_it_is_and_that_it_has_no_network(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the row is in view on the tab Thread and no fold holds it.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Thread has no fold");
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Draw visuals").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the task says: {titles:?}");
            // DELETED (rule 8, a pin of look): that the row came right after the row of the fence. The tab Thread is cut into groups now, and the row stands in the group of the reading.
            let hint = rows[at[0]].detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            let says = hint.as_ref().map(|(words, _)| words.clone()).unwrap_or_default();
            assert!(says.contains("chart") && says.contains("no network"), "its words say what it is, and that it has no network: {says}");
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_switch_is_off_until_the_file_says_it_is_on_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "settings-draw-visuals");
    let switch = boxes.at("settings-draw-visuals");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-draw-visuals"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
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
fn the_switch_is_in_view_on_the_tab_thread_whatever_the_file_says_and_no_fold_opens_for_visuals_that_are_on(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the switch is not behind a line that has to be found, so visuals that are on are no reason to open More, and the tab with the list does not draw it.
    for file in ["draw_visuals = false", "draw_visuals = true"] {
        // (One window at a time: a window holds the lock of the tests until its guard goes, so the first is closed before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::parse(file).unwrap());
        assert!(!drawn(cx, handle).has("settings-draw-visuals"), "{file}: the tab with the list has no such switch");
        let boxes = super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
        assert!(boxes.has("settings-draw-visuals") && !is_open(cx, &view), "{file}: in view on the tab Thread, with no fold: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_search_finds_the_row_and_goes_to_the_tab_thread_with_no_fold_to_open(cx: &mut TestAppContext) {
    for typed in ["visual", "chart", "mockup", "draw visuals", "network"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        // Mended to the new fact (the harness opens `More` of Terminal and Appearance for a test that starts there): the search starts on General, where no fold is open. Mended to the NEW fact (the tabs): the hit
        // shows the tab Thread of the Agents page, and no fold opens for it.
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
        let rows = super::agent_list::found(cx, handle, &view, typed);
        let wanted = "agents/Draw visuals";
        let at = rows.iter().position(|row| row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).unwrap();
        let boxes = drawn(cx, handle);
        assert!(!said(cx, &view).contains("  advanced open: agents\n") && said(cx, &view).contains("  agent tab: thread |"), "{typed:?}: {}", said(cx, &view));
        assert!(boxes.has("settings-draw-visuals"), "{typed:?}: the switch is drawn after the hit showed its tab");
    }
}

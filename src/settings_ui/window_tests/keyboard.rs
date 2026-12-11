use super::*;


/// A key as a person presses it, through the window's own dispatch: the bindings of the library first, then the listeners.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// Who has the keyboard, as the window says it, and whether its ring is drawn.
fn keyboard_is(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (String, bool) {
    let said = said(cx, view);
    let line = said.lines().find_map(|line| line.trim().strip_prefix("keyboard: ")).expect("the window says where the keyboard is");
    match line.strip_suffix(" (ring)") {
        Some(name) => (name.to_string(), true),
        None => (line.to_string(), false),
    }
}

/// Tab until the keyboard is on `name`, as far as `most` presses: whether it got there.
fn tab_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str, most: usize) -> bool {
    (0..most).any(|_| {
        press(cx, handle, "tab");
        keyboard_is(cx, view).0 == name
    })
}

/// How many presses of Tab it is from the list of pages round to the list of pages again: every other stop of the window is reached in fewer. What the page makes into stops decides it (`stop_of`), so no count of
/// them is kept by hand where a test walks to a control (b4004: it was 40 and 60 presses, and a row more on the page made them too few).
fn one_round_from_the_pages(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> usize {
    assert_eq!(keyboard_is(cx, view).0, "pages", "the round is counted from the list of pages");
    let mut presses = 0;
    loop {
        press(cx, handle, "tab");
        presses += 1;
        if keyboard_is(cx, view).0 == "pages" {
            return presses;
        }
        assert!(presses < 1000, "Tab does not come round to the list of pages");
    }
}

#[gpui_kit::test]
fn tab_goes_from_the_search_to_the_list_of_pages_to_the_file_and_on_to_the_page_and_round_and_never_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    assert_eq!(keyboard_is(cx, &view), ("settings".to_string(), false), "the window itself has it to begin with");
    let mut walked = Vec::new();
    for _ in 0..130 {
        press(cx, handle, "tab");
        walked.push(keyboard_is(cx, &view));
    }
    // The pages are one stop between the search and the file; the controls of the page come after them.
    assert_eq!(walked[..3].iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["search", "pages", "open-config"], "{walked:?}");
    assert!(walked[3..].iter().any(|(name, _)| name == "compact-layout"), "the controls of the page are stops too: {walked:?}");
    assert!(walked[3..].iter().any(|(name, _)| name == "ui-scale"), "the steppers are stops too: {walked:?}");
    // The ring is drawn wherever a key put the keyboard, and it never leaves the settings: it comes round to the search again.
    assert!(walked.iter().skip(1).all(|(_, ring)| *ring), "{walked:?}");
    // (A button of the library, the menu of the colour scheme for one, is a stop with a ring of its own and no name here.)
    assert!(walked.iter().all(|(name, _)| name != "none"), "the keyboard left the settings: {walked:?}");
    let again = walked[3..].iter().position(|(name, _)| name == "search").expect("round to the first stop") + 3;
    // Mended to the new fact twice: build118 t4 (the row `Sidebar swipe` is three stops more on this page: 47 presses to come round, it was under 40) and r149 (build117's five
    // rows, `Idle processes in activity` to `Tab icon bounce`, are stops of their own on a page that is already long: the walk is longer than 60, so it is given 130).
    assert!(again < 130, "round at the end of the page: {again}");
    // Shift-Tab goes back along the same way, and from the first stop round to the last, with its ring.
    assert!(tab_to(cx, handle, &view, "search", 130), "round to the first stop");
    press(cx, handle, "tab");
    press(cx, handle, "tab");
    assert_eq!(keyboard_is(cx, &view).0, "open-config");
    press(cx, handle, "shift-tab");
    assert_eq!(keyboard_is(cx, &view).0, "pages");
    press(cx, handle, "shift-tab");
    assert_eq!(keyboard_is(cx, &view).0, "search");
    press(cx, handle, "shift-tab");
    let (name, ring) = keyboard_is(cx, &view);
    assert!(ring && name != "none" && name != "search", "{name}");
}

#[gpui_kit::test]
fn the_arrows_open_the_pages_while_the_list_has_the_keyboard_and_leave_a_row_of_choices_to_itself(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    let (picked, _listening) = listen(cx, &view);
    assert!(tab_to(cx, handle, &view, "pages", 4));
    let page = |cx: &mut TestAppContext| said(cx, &view).lines().find_map(|line| line.trim().strip_prefix("page: ")).unwrap().to_string();
    assert_eq!(page(cx), "appearance");
    // The presses that it takes to walk to a control of this page are no more than the round of the walk, which the page's own stops make (b4004).
    let round = one_round_from_the_pages(cx, handle, &view);
    // Mended to the new fact (the list of nine with the fold `Advanced`): the page after Appearance is Terminal, and Notifications is the fifth.
    press(cx, handle, "down");
    assert_eq!(page(cx), "terminal");
    assert_eq!(keyboard_is(cx, &view), ("pages".to_string(), true), "the keyboard stays on the list");
    // Mended to the new fact (the same): End goes to the last of the nine, and pressed there again it opens the fold and goes to the last page, About.
    press(cx, handle, "end");
    assert_eq!(page(cx), "schedules");
    press(cx, handle, "end");
    assert_eq!(page(cx), "about");
    press(cx, handle, "down");
    // Mended to the new fact (build242, item 3): the first page is General now, so the arrows go round to it, and Home goes to it; the rest of the test is on
    // Appearance, the page after it, and one Down from General brings it back.
    assert_eq!(page(cx), "general", "round at the end, as the arrows always went");
    press(cx, handle, "up");
    assert_eq!(page(cx), "about");
    press(cx, handle, "home");
    assert_eq!(page(cx), "general");
    press(cx, handle, "down");
    assert_eq!(page(cx), "appearance");
    // On a row of choices the arrows choose inside the row, and the page stays.
    // MENDED to the new fact (his A1163d): `Density` was the row of choices that this walked to; it is the switch `Compact layout` now, and the next row of choices on the page is `Agent icons` (Plain, Colour).
    assert!(tab_to(cx, handle, &view, "agent-icons", round), "a row of choices is a stop");
    press(cx, handle, "right");
    assert_eq!(*picked.borrow(), [Pick::AgentIcons(config::AgentIcons::Colour)]);
    assert_eq!(page(cx), "appearance", "the arrows did not turn the page");
    press(cx, handle, "left");
    // The picks are only listened to here, so the row is still at its first choice: a left arrow comes round to the last (the one rule of
    // the arrows, `controls::walk`: they go round everywhere, and a held key stops), and it is the row's: the page stays.
    assert_eq!(*picked.borrow(), [Pick::AgentIcons(config::AgentIcons::Colour), Pick::AgentIcons(config::AgentIcons::Colour)]);
    assert_eq!(page(cx), "appearance");
    // A stepper goes up and down with them.
    // (It is forward from Agent icons, round the end of the page past the rows that follow it: how many presses that is, is the page's, and the walk is given a round of them: b4004.)
    assert!(tab_to(cx, handle, &view, "ui-scale", round), "a stepper is a stop");
    press(cx, handle, "up");
    press(cx, handle, "down");
    let scales: Vec<u32> = picked.borrow().iter().filter_map(|pick| if let Pick::UiScale(scale) = pick { Some(*scale) } else { None }).collect();
    let now = Config::default().ui_scale;
    assert_eq!(scales, [now.stepped(true).0, now.stepped(false).0]);
}

/// Every title the search can find, page by page, as the rows are built now.
fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(Page, &'static str)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let mut all = Vec::new();
            for page in Page::ALL {
                let items = view.items(page, window, cx);
                let mut seen = Vec::new();
                searchable(&items, None, &mut seen);
                all.extend(seen.into_iter().map(|(title, ..)| (page, title)));
            }
            all
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_key_of_dictation_and_pointing_at_the_screen_are_each_set_on_one_page_with_a_link_from_the_other_and_every_key_well_ends_at_one_edge(
    cx: &mut TestAppContext,
) {
    let mut config = Config::default();
    config.region.enabled = true;
    config.voice.enabled = true;
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    // The switch for talking after the frame and the link to the key of dictation stand behind `More`, which a person opens with a press.
    let boxes = drawn_to(cx, handle, &view, "region-talk");
    // On Shortcuts the key for pointing at the screen and the switch for talking after the frame are set; the key of dictation
    // is not, and a link goes to the page that has it.
    assert!(boxes.has("shortcut-3") && boxes.has("region-talk"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("shortcut-1") && boxes.has("link-dictation-key"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // Every well that is drawn has one width and ends at one edge, with the button that turns it off or the room it keeps.
    let wells: Vec<Spot> = (0..6).filter_map(|id| boxes.0.get(&format!("shortcut-{id}")).copied()).collect();
    assert!(wells.len() >= 4, "{wells:?}");
    assert!(wells.iter().all(|well| same(well.x, wells[0].x) && same(well.right(), wells[0].right())), "{wells:?}");
    // The link goes to the page and the key is there.
    click(cx, handle, "link-dictation-key");
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Dictation);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("shortcut-1") && !boxes.has("link-dictation-key"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // On Tools the key for pointing at the screen and its talk are not set: a link goes to Shortcuts, and the button that tries
    // pointing out stays.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Tools, window, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("shortcut-3") && !boxes.has("region-talk"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The calm Tools page (build6_settings_pages2) keeps the link and the button inside `More`, which is shut when the page opens: they are
    // not drawn until the line of `More` is pressed. That line is under the fold of the page, so the page is taken down to it first, as a
    // script would scroll, and back to its top after, since the next scroll is measured from there.
    assert!(!boxes.has("link-point-at-the-screen") && !boxes.has("region-now"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let (body, fold) = (boxes.at("settings-body"), boxes.at("settings-advanced-tools"));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(fold.y - body.y - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle);
    click(cx, handle, "settings-advanced-tools");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
            cx.notify();
        });
    })
    .expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("link-point-at-the-screen") && boxes.has("region-now"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The link is under the fold, and a click goes where the page is, so the page is taken down to the link first, as a script would scroll.
    let (body, at) = (boxes.at("settings-body"), boxes.at("link-point-at-the-screen"));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle);
    click(cx, handle, "link-point-at-the-screen");
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Shortcuts);
}

#[gpui_kit::test]
fn a_shortcut_has_one_title_in_its_row_and_in_the_message_that_another_has_its_keys(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.voice.enabled = true;
    config.region.enabled = true;
    // Mended to the NEW fact (b1929): a PC has no key for Show Cursio, Answer agents and Quick Entry at the start, so the three are set here as the switch of the page sets them
    // (`Pick::PcKeys`), and the six shortcuts are on in every system, as they are on a Mac from the start.
    config.hotkey.enabled = true;
    config.rail.key = crate::config::ANSWER_KEY.to_string();
    config.quick_entry.key = crate::config::QUICK_KEY.to_string();
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    let all = titles(cx, handle, &view);
    let (hotkey, voice, rail, region, waiting, quick) =
        (config.hotkey.key.clone(), config.voice.key.clone(), config.rail.key.clone(), config.region.key.clone(), config.next_waiting.clone(), config.quick_entry.key.clone());
    let keys = [
        (Shortcut::Window, hotkey),
        (Shortcut::Dictation, voice),
        (Shortcut::Agents, rail),
        (Shortcut::Region, region),
        (Shortcut::NextWaiting, waiting),
        (Shortcut::QuickEntry, quick),
    ];
    for (which, _) in &keys {
        // The title of its row is found once in the settings, and it is the one the message says.
        let name = shortcut_name(*which);
        assert_eq!(all.iter().filter(|(_, title)| *title == name).count(), 1, "{name} is not the title of one row: {all:?}");
    }
    // Another shortcut that is asked for the keys of one that is on is told by that name.
    cx.update(|cx| {
        let view = view.read(cx);
        for (which, spec) in &keys {
            if spec.trim().is_empty() || hotkey::parse(spec).is_err() {
                continue;
            }
            let other = keys.iter().map(|(other, _)| *other).find(|other| other != which).expect("another shortcut");
            assert_eq!(view.used_by(other, spec), Some(shortcut_name(*which)), "{which:?}");
        }
    });
}

use super::cursor_rows::into_view;
use super::select::choose;
use super::*;


#[gpui_kit::test]
fn the_pictures_of_a_look_are_cards_of_one_size_side_by_side_inside_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let body = boxes.at("settings-body");
    let theme = ["theme-dark", "theme-light", "theme-auto"].map(|name| boxes.at(name));
    let tabs = ["tabs-layout-horizontal", "tabs-layout-vertical"].map(|name| boxes.at(name));
    for row in [&theme[..], &tabs[..]] {
        for pair in row.windows(2) {
            assert!(same(pair[0].w, pair[1].w) && same(pair[0].h, pair[1].h), "{pair:?}: not one size");
            assert!(same(pair[0].y, pair[1].y), "{pair:?}: not on one line");
            assert!(pair[0].right() < pair[1].x, "{pair:?}: not apart, in the order of the words");
        }
        assert!(row.iter().all(|card| card.x >= body.x && card.right() <= body.right()), "{row:?}: outside of the page");
    }
    // The pictures of the tabs are of the same size as those of the theme, and come after them.
    assert!(same(tabs[0].w, theme[0].w) && same(tabs[0].h, theme[0].h));
    assert!(tabs[0].y > theme[0].bottom());
    // A picture is a window that is wider than it is tall, with its word under it.
    assert!(theme[0].w > theme[0].h);
}

/// A group of rows is a card that stands in the page's margin of 24, a section's name stands where a row's words do, 24 under the card
/// before it and 4 over the card it names, and two cards with no name between them are 16 apart.
#[gpui_kit::test]
fn every_group_of_rows_is_a_card_in_the_margin_of_the_page_and_a_section_has_its_room(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let body = boxes.at("settings-body");
    let (first, second) = (boxes.at("settings-card-0"), boxes.at("settings-card-1"));
    let header = boxes.at("settings-header-size-and-text");
    assert!(same(first.x, body.x + 24.0) && same(first.right(), body.right() - 24.0), "{first:?} is not in the margin of {body:?}");
    assert!(same(second.x, first.x) && same(second.w, first.w), "the cards are one column: {first:?} {second:?}");
    assert!(same(header.x, first.x + 12.0), "the name of a section is where the words of a row are: {header:?} over {first:?}");
    assert!(same(header.y, first.bottom() + 24.0), "24 between a card and the next section's name: {first:?} {header:?}");
    assert!(same(header.h, 22.0), "the name has a line of 22: {header:?}");
    assert!(same(second.y, header.bottom() + 4.0), "the card is close under its name: {header:?} {second:?}");
    // Every page that has rows has them in a card, and cards with no name between them are one step of the scale apart.
    let mut bare_pairs = 0;
    for page in [Page::Appearance, Page::Notifications, Page::Shortcuts, Page::Dictation, Page::Terminal, Page::Agents, Page::Rail, Page::Tools] {
        // The window stays: a second one would wait for the lock that this one holds.
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
        let boxes = drawn(cx, handle);
        assert!(boxes.has("settings-card-0"), "{page:?}: its rows are not in a card");
        let mut cards: Vec<Spot> = (0..).map_while(|n| boxes.0.get(&format!("settings-card-{n}")).copied()).collect();
        cards.sort_by(|a, b| a.y.total_cmp(&b.y));
        let heads: Vec<Spot> = boxes.0.iter().filter(|(name, _)| name.starts_with("settings-header-")).map(|(_, spot)| *spot).collect();
        for pair in cards.windows(2) {
            let named_between = heads.iter().any(|head| head.y >= pair[0].bottom() && head.bottom() <= pair[1].y + 0.5);
            if !named_between {
                bare_pairs += 1;
                assert!(same(pair[1].y - pair[0].bottom(), 16.0), "{page:?}: {:?} and {:?} are not 16 apart", pair[0], pair[1]);
            }
        }
    }
    assert!(bare_pairs > 0, "no page had two cards with no name between them: the 16 was not looked at");
}

/// The Library is three cards, one for each kind of what it keeps: a tile, the name, one line of what it is, and an Add. An empty card says
/// how to begin with an example, and the Add of a card gives the form its kind and the keyboard its name field, and shows the form.
#[gpui_kit::test]
fn the_library_is_three_cards_and_the_add_of_a_card_opens_the_form_of_its_kind_with_the_keyboard_in_its_name(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Library, &Config::default());
    let boxes = drawn(cx, handle);
    let body = boxes.at("settings-body");
    let mut above: Option<Spot> = None;
    for kind in ["prompt", "skill", "server"] {
        let at = |what: &str| boxes.at(&format!("library-{what}-{kind}"));
        let (card, tile, title, about, add) = (at("card"), at("tile"), at("title"), at("about"), at("add"));
        assert!(same(card.x, body.x + 24.0) && same(card.right(), body.right() - 24.0), "{kind}: {card:?} is not in the margin of {body:?}");
        for (what, spot) in [("tile", tile), ("title", title), ("line", about), ("Add", add), ("start", at("start")), ("example", at("example"))] {
            assert!(
                spot.x >= card.x - 0.5 && spot.right() <= card.right() + 0.5 && spot.y >= card.y - 0.5 && spot.bottom() <= card.bottom() + 0.5,
                "{kind}: the {what} {spot:?} is not inside {card:?}"
            );
        }
        // The tile, the words and the Add stand in one row, in this order, with the Add at the card's right.
        assert!(tile.right() <= title.x && title.right() <= add.x + 0.5 && about.right() <= add.x + 0.5, "{kind}: {tile:?} {title:?} {add:?}");
        assert!(same(tile.h, 28.0) && same(tile.w, 28.0), "{kind}: the tile is 28 square: {tile:?}");
        assert!(same(title.h, 22.0) && same(about.h, 17.0), "{kind}: a title of one line of 22 over one line of 17: {title:?} {about:?}");
        // The box a button reports is its words: its 14 of padding at each side is outside it, so it is 12 + 14 from the card's edge.
        assert!(same(add.right() + 14.0, card.right() - 12.0), "{kind}: the Add is 12 in from the card's edge: {add:?} in {card:?}");
        assert!(same(tile.middle(), add.middle()), "{kind}: the tile and the Add are on one line: {tile:?} {add:?}");
        // What an empty card says is under what the card is, and the example is a line of its own.
        let (start, example) = (at("start"), at("example"));
        assert!(start.y >= about.bottom() && example.y >= start.bottom(), "{kind}: {about:?} {start:?} {example:?}");
        if let Some(above) = above {
            assert!(same(card.y, above.bottom() + 16.0), "{kind}: the cards are 16 apart: {above:?} {card:?}");
        }
        above = Some(card);
    }
    assert!(boxes.has("library-import"), "nothing is lost: what agents have can still be taken in");
    // The Add of a card: the form is of its kind and the name field has the keyboard, wherever the form was.
    let described = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).describe(cx));
    assert!(described(cx).contains("library form: prompt"));
    for (button, kind) in [("library-add-server", "server"), ("library-add-skill", "skill"), ("library-add-prompt", "prompt")] {
        // The page was taken down to the form by the Add before: the card is shown again to be pressed, as a hand would.
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                view.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
                cx.notify();
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        click(cx, handle, button);
        let after = drawn(cx, handle);
        assert!(described(cx).contains(&format!("library form: {kind}")), "{button}: the form is not of its kind");
        let keyboard = cx
            .update_window(handle, |_, window, cx| {
                let [name, first, second] = view.read(cx).library.fields();
                (name.read(cx).focus.is_focused(window), first.read(cx).focus.is_focused(window), second.read(cx).focus.is_focused(window))
            })
            .expect("the window is open");
        assert_eq!(keyboard, (true, false, false), "{button}: the keyboard is in the name field");
        let name = after.at("library-name");
        let body = after.at("settings-body");
        assert!(name.y >= body.y - 0.5 && name.bottom() <= body.bottom() + 0.5, "{button}: the form is shown: {name:?} in {body:?}");
    }
}

#[gpui_kit::test]
fn the_dots_of_the_colour_scheme_are_on_the_line_of_the_button_that_opens_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let (dots, button) = (boxes.at("settings-scheme"), boxes.at("theme-picker"));
    assert!(dots.right() <= button.x, "{dots:?} is not left of {button:?}");
    assert!(same(dots.middle(), button.middle()), "{dots:?} and {button:?} are not on one line");
    assert!(dots.w > 0.0 && dots.h > 0.0);
}

#[gpui_kit::test]
fn a_click_on_a_picture_is_the_choice_it_shows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let picked = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let heard = picked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::Pick(pick) = event {
                heard.borrow_mut().push(pick.clone());
            }
        })
    });
    drawn(cx, handle);
    for name in ["theme-light", "theme-auto", "tabs-layout-vertical", "tabs-layout-horizontal", "theme-dark"] {
        click(cx, handle, name);
    }
    assert_eq!(
        *picked.borrow(),
        [
            Pick::Theme(ThemeChoice::Light),
            Pick::Theme(ThemeChoice::Auto),
            Pick::Tabs(config::TabsLayout::Vertical),
            Pick::Tabs(config::TabsLayout::Horizontal),
            Pick::Theme(ThemeChoice::Dark),
        ]
    );
}

/// The scripts of the e2e suite click `ctl NAME` where a control was last drawn and never scroll to it: what they click first is in view
/// on the page of the window they run in, and what they click after the page was taken to its end is near that end. The numbers are
/// what the page was before the pictures came, as far as those controls go (`scale_gui.sh` runs in a window 700 high, where the page
/// is 543 high; `settings_gui.sh` takes the page to its end and clicks the size of the text). A restyle that moves a control
/// further from where its script looks says so here, and not in a run that is three minutes long.
#[gpui_kit::test]
fn what_the_scripts_click_on_the_appearance_page_is_where_they_look_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let body = boxes.at("settings-body");
    const PAGE_AT_700: f32 = 543.0;
    // `glass` (the switch of the translucent window) was a control of the first screen. Since build119 it is the two cards `style-card-glass` and
    // `style-card-classic`, which stand at the END of the page (`Window style`): a tall row above `ui-scale-up` pushed it to 624 down a page of 543.
    for name in ["theme-light", "theme-picker", "ui-scale-up", "density-compact", "density-comfortable"] {
        let seen = boxes.at(name).bottom() - body.y;
        assert!(seen <= PAGE_AT_700, "{name} ends {seen} down the page; a page of 543 shows no more");
    }
    assert!(
        !boxes.has("size-up") && !boxes.has("font-menlo"),
        "Pane text size and Pane font live on the Terminal page alone, not on Appearance"
    );
    // The import, which is an act and not a setting, is the last thing on the page.
    let last = boxes.at("import-terminal");
    assert!(boxes.0.iter().filter(|(name, _)| !name.starts_with("page-") && !name.starts_with("settings-")).all(|(_, spot)| spot.y <= last.y + 0.5));
}

/// The families that the Terminal page offers are what the Mac has: SF Mono, where its text system lists it, is the first of them, and the
/// one that is set stays on offer. (The window of a test lists the families it is given, SF Mono among them.)
#[gpui_kit::test]
fn the_terminal_page_offers_sf_mono_first_where_the_mac_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let mut chips: Vec<(String, Spot)> = drawn(cx, handle)
        .0
        .into_iter()
        .filter(|(name, _)| name.starts_with("font-family-"))
        .collect();
    assert!(chips.len() >= 4, "the families are offered: {:?}", chips.iter().map(|(name, _)| name).collect::<Vec<_>>());
    chips.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
    assert_eq!(chips[0].0, "font-family-sf-mono", "SF Mono is the first of what is offered: {:?}", chips.iter().map(|(name, _)| name).collect::<Vec<_>>());
    assert!(chips.iter().any(|(name, _)| name == "font-family-menlo"), "the family that is set is on offer");
    // A Mac whose list has no SF Mono is not offered one.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.mono = Some(vec!["Menlo".into(), "Monaco".into(), "Courier New".into()]);
            cx.notify();
            let _ = window;
        })
    })
    .expect("the window is open");
    let without = drawn(cx, handle);
    assert!(!without.has("font-family-sf-mono"), "a font the Mac lacks is not offered");
    assert!(without.has("font-family-menlo") && without.has("font-family-monaco"));
}

#[gpui_kit::test]
fn the_advanced_line_opens_and_shuts_what_is_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // The line is under the rows of the page, and the page is taken down to it (150 under the top, where a press finds it).
    let first = drawn(cx, handle);
    let (body, at) = (first.at("settings-body"), first.at("settings-advanced-terminal"));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .unwrap();
    let shut = drawn(cx, handle);
    assert!(shut.has("settings-advanced-terminal"), "the line is there");
    assert!(!shut.has("history-file-field") && !shut.has("history-file-use"), "and what is behind it is not");
    click(cx, handle, "settings-advanced-terminal");
    let open = drawn(cx, handle);
    let (line, field) = (open.at("settings-advanced-terminal"), open.at("history-file-field"));
    assert!(open.has("history-file-use") && open.has("history-file-clear"));
    // Under its line and in the same place as the line was; the fonts, which came after the line, are lower.
    assert!(field.y >= line.bottom() && same(line.y, shut.at("settings-advanced-terminal").y));
    assert!(open.at("font-family").y > field.bottom());
    click(cx, handle, "settings-advanced-terminal");
    let shut_again = drawn(cx, handle);
    assert!(!shut_again.has("history-file-field"));
    assert!(
        (shut_again.at("font-family").y - shut.at("font-family").y).abs() <= 4.0,
        "the page is as long as it was: shut_again={:?} shut={:?}",
        shut_again.at("font-family"),
        shut.at("font-family")
    );
}

#[gpui_kit::test]
fn what_a_person_set_is_open_behind_its_advanced_line_from_the_first_frame(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.terminal.history_file = "/somewhere/history".into();
    let (_guard, handle, _view) = settings_window(cx, Page::Terminal, &config);
    let open = drawn(cx, handle);
    assert!(open.has("history-file-field") && open.has("history-file-clear"), "a file that was named is in view, and can be taken back");
}

#[gpui_kit::test]
fn the_pages_are_down_the_side_in_groups_that_room_keeps_apart_and_the_file_is_below_them(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let page = |page: Page| boxes.at(&format!("page-{}", page.name()));
    let words = Page::ALL.iter().map(|page| page.group()).fold(Vec::<&str>::new(), |mut seen, group| {
        if !seen.contains(&group) {
            seen.push(group);
        }
        seen
    });
    // Six since the About page (`about_page.rs`), which stands last and alone: the room above it is the room between groups.
    assert_eq!(words.len(), 6, "{words:?}");
    // The groups have no word over them: the room between the last page of one and the first of the next is more than the room
    // between two pages of a group, and that is all that tells them apart.
    let (mut within, mut between) = (Vec::<f32>::new(), Vec::<f32>::new());
    for pair in Page::ALL.windows(2) {
        assert!(page(pair[0]).bottom() <= page(pair[1]).y + 0.5, "{:?} is not over {:?}", pair[0], pair[1]);
        assert!(same(page(pair[0]).x, page(pair[1]).x), "the pages are one column");
        let room = page(pair[1]).y - page(pair[0]).bottom();
        if pair[0].group() == pair[1].group() { within.push(room) } else { between.push(room) }
    }
    let (most_within, least_between) =
        (within.iter().cloned().fold(f32::MIN, f32::max), between.iter().cloned().fold(f32::MAX, f32::min));
    assert!(most_within < least_between, "within a group {most_within}, between groups {least_between}");
    assert!(!boxes.0.keys().any(|name| name.starts_with("settings-group-")), "a group has no word over it");
    assert!(page(*Page::ALL.last().unwrap()).bottom() <= boxes.at("open-config").y, "the list runs into the file under it");
}
/// The words of the settings changed (Automation for Schedule, Thread for Chat): a person who types an old word finds the row that
/// has the new one, and the new word finds it too.
#[gpui_kit::test]
fn the_old_word_finds_the_row_that_has_the_new_one_in_the_settings(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &a_schedule());
    let search = |cx: &mut TestAppContext, text: &str| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(text, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        said(cx, &view)
    };
    for (typed, row) in [
        ("schedule", "schedules/New automation"),
        ("schedules", "schedules/Your automations"),
        ("automation", "schedules/New automation"),
        ("hooks", "agents/Agents on this computer"),
        ("thread", "agents/Agents on this computer"),
        // Thread has its capital (fix6_thread_capital). The calm Tools page (build6_settings_pages2) has no row for the Threads of its own:
        // the card of the list that has the switch of the Threads is what a search lists, as `Threads in Cursio and each agent`.
        ("chat", "tools/Threads in Cursio and each agent"),
        ("chat", "agents/Add a Thread agent"),
    ] {
        let seen = search(cx, typed);
        assert!(seen.contains(row), "{typed:?} must find {row:?}: {seen}");
    }
}

/// The first row that a search finds is the one the keyboard is on, and its page is the first page of the results: "chat" goes to the
/// rows about threads, and not to Density (the words it keeps out of sight have "changes", a letter from "chat") on the page that
/// stands highest in the list.
#[gpui_kit::test]
fn the_best_row_of_a_search_is_the_first_and_so_is_its_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("chat", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let seen = said(cx, &view);
    let results = seen.lines().find_map(|line| line.trim_start().strip_prefix("results: ")).expect("a search lists what it found");
    let first = results.split(';').next().unwrap_or_default();
    assert!(first.to_lowercase().contains("thread"), "the first of the results is about threads: {results}");
    assert!(!results.contains("Density"), "a near miss of a hidden word is not a result: {results}");
}

#[gpui_kit::test]
fn the_browser_section_picks_when_the_panel_opens_and_asks_twice_before_it_resets_the_profile(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The calm Tools page (build6_settings_pages2) keeps the browser's rows inside `More`, which is shut when the page opens: the line of
    // `More` is under the fold of the page, so the page is taken down to it and the line is pressed, as a hand does, and then the page
    // goes back to its top (the next scroll is measured from there).
    let shut = drawn(cx, handle);
    assert!(!shut.has("settings-browser-reset") && !shut.has("settings-browser-panel-auto"), "the browser's rows are behind More while it is shut");
    let (body, fold) = (shut.at("settings-body"), shut.at("settings-advanced-tools"));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(fold.y - body.y - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .unwrap();
    drawn(cx, handle);
    click(cx, handle, "settings-advanced-tools");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
            cx.notify();
        });
    })
    .unwrap();
    // The section is under the region's rows: the page is taken down to it, as a script would scroll.
    let first = drawn(cx, handle);
    let (body, reset) = (first.at("settings-body"), first.at("settings-browser-reset"));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(reset.y - body.y - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .unwrap();
    let boxes = drawn(cx, handle);
    for name in ["settings-browser-panel-auto", "settings-browser-panel-manual", "settings-browser-reset"] {
        assert!(boxes.has(name), "{name} is not on the page; what is: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let (auto, manual) = (boxes.at("settings-browser-panel-auto"), boxes.at("settings-browser-panel-manual"));
    assert!(same(auto.middle(), manual.middle()) && auto.right() <= manual.x, "Auto and Manual are one choice on a line");
    assert!(boxes.at("settings-browser-reset").y >= auto.bottom(), "the reset is under the choice of the panel");
    click(cx, handle, "settings-browser-panel-manual");
    assert_eq!(*picked.borrow(), [Pick::BrowserPanel(config::BrowserPanel::Manual)]);

    // One press only: the second would clear the real profile of this computer's agents' browser.
    assert!(said(cx, &view).contains("reset ready"));
    click(cx, handle, "settings-browser-reset");
    let told = said(cx, &view);
    assert!(told.contains("browser: panel auto") && told.contains("reset asked once"), "{told}");
}

#[gpui_kit::test]
fn the_browsers_found_are_the_ones_the_window_says_the_mac_has_and_the_first_is_the_one_agents_use(cx: &mut TestAppContext) {
    // Which browsers a Mac has is whose Mac it is (a runner has Chrome, Chrome for Testing and Edge), so the window says its own
    // (`stand_in_computer`) and the section shows exactly those, the first of them lit as the one that is run.
    let (_guard, _handle, view) = settings_window(cx, Page::Tools, &Config::default());
    let told = said(cx, &view);
    let chrome = "/stand-in/Google Chrome.app/Contents/MacOS/Google Chrome";
    assert!(told.contains(&format!("browser: panel auto | found Google Chrome, Brave Browser | used {chrome} | reset ready")), "{told}");
}

#[gpui_kit::test]
fn at_the_smallest_window_the_pages_are_one_row_the_file_is_beside_the_search_and_the_page_keeps_most_of_the_height(
    cx: &mut TestAppContext,
) {
    let (_guard, handle, _view) = settings_window(cx, Page::Plugins, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(560.0), px(360.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    // (The row of pages is brought to the page that is open one frame after it is known where each chip stands.)
    drawn(cx, handle);
    let boxes = drawn(cx, handle);
    let (body, search, link) = (boxes.at("settings-body"), boxes.at("search"), boxes.at("open-config"));
    assert!(body.h >= 0.6 * 360.0, "the page has {} of 360 points", body.h);
    // The way to the file is in the row of the search, after the field and on its line.
    assert!(same(search.middle(), link.middle()) && search.right() <= link.x + 0.5, "{search:?} {link:?}");
    // The pages are one row, over the page, with the one that is open in view although the row is longer than the card.
    let chips: Vec<Spot> = Page::ALL.iter().map(|page| boxes.at(&format!("page-{}", page.name()))).collect();
    assert!(chips.iter().all(|chip| same(chip.y, chips[0].y)), "{chips:?}: not one row");
    assert!(chips[0].bottom() <= body.y, "the row is over the page");
    let open = boxes.at("page-plugins");
    // (In a narrow window the page is as wide as the card.)
    assert!(open.x >= body.x - 0.5 && open.right() <= body.right() + 0.5, "the page that is open is out of view: {open:?} in {body:?}");
}

// Mended to the new fact (`build116`, t1): the Option row no longer offers only On and Off but Alt, Special, Left, Right and Auto (the first two
// are the old On and Off, and the file still says them as `true` and `false`), so its probes and its picks are those. And again (`build169`, k2): five
// words are a select, so the page draws the chip `select-option-as-meta` and the five stand in its list, under their old names, while it is open.
#[gpui_kit::test]
fn terminal_page_lists_the_option_key_choices_paste_confirm_and_min_contrast_and_search_finds_fonts_on_terminal(
    cx: &mut TestAppContext,
) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["copy-on-select", "paste-confirm", "terminal-min-contrast", "select-option-as-meta"] {
        assert!(boxes.has(name), "{name} must be on the Terminal page");
    }
    click(cx, handle, "select-option-as-meta");
    let list = drawn(cx, handle);
    for name in ["option-as-meta-alt", "option-as-meta-special", "option-as-meta-left", "option-as-meta-right", "option-as-meta-auto"] {
        assert!(list.has(name), "{name} must be in the list of the Option row");
    }
    assert!(
        !list.has("option-as-meta-on") && !list.has("option-as-meta-off"),
        "the Option row says Alt and Special where it said On and Off"
    );

    click(cx, handle, "option-as-meta-special");
    choose(cx, handle, "select-option-as-meta", "option-as-meta-left");
    choose(cx, handle, "select-option-as-meta", "option-as-meta-alt");
    click(cx, handle, "paste-confirm");
    // Mended to the new fact (`build170`, p5): the first card of thirteen rows is three cards under heads now, so `Make hard-to-read colours readable`
    // stands under the first screen of the page; it is brought into the body as a script would do it before the press, as the other Terminal rows' tests do.
    into_view(cx, handle, &view, "terminal-min-contrast");
    click(cx, handle, "terminal-min-contrast");
    assert_eq!(
        *picked.borrow(),
        [
            Pick::OptionKey(crate::config::OptionKey::Special),
            Pick::OptionKey(crate::config::OptionKey::Left),
            Pick::OptionKey(crate::config::OptionKey::Alt),
            Pick::PasteConfirm(false),
            Pick::TerminalMinContrast(false),
        ]
    );

    for (query, expected_title) in [
        ("font", "Family"),
        ("size", "Size"),
        ("family", "Family"),
        ("weight", "Weight"),
        ("line height", "Line height"),
    ] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            });
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            hits.iter().any(|(page, title, _)| *page == Page::Terminal && *title == expected_title),
            "searching for {query:?} must find {expected_title:?} on Terminal: {hits:?}"
        );
        assert!(
            !hits.iter().any(|(page, title, _)| *page == Page::Appearance && (*title == "Pane font" || *title == "Pane text size")),
            "searching for {query:?} must not find duplicate font rows on Appearance: {hits:?}"
        );
    }
}

#[gpui_kit::test]
fn cmd_k_clears_screen_in_terminal_and_toggles_palette_in_thread_while_cmd_p_toggles_palette_in_both(
    cx: &mut TestAppContext,
) {
    let (_guard, handle, _view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(
        boxes.has("settings-row-command-palette") && boxes.has("settings-row-clear-screen"),
        // Mended to the new fact (k3 of build83_keys_layer): the page lists each command of the table by the table's name, "Clear screen".
        "the Shortcuts page lists both Command palette and Clear screen"
    );

    cx.update(crate::app::bind_keys);

    use crate::actions::{ClearScreen, TogglePalette};
    use gpui_kit::{AppContext as _, FocusHandle, Focusable, InteractiveElement as _, IntoElement, Keystroke, ParentElement as _, Render, div};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct KeyProbe {
        focus: FocusHandle,
        pane_context: &'static str,
        heard: Rc<RefCell<Vec<&'static str>>>,
    }
    impl Focusable for KeyProbe {
        fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
            self.focus.clone()
        }
    }
    impl Render for KeyProbe {
        fn render(&mut self, _: &mut gpui_kit::Window, _: &mut gpui_kit::Context<Self>) -> impl IntoElement {
            let heard_clear = self.heard.clone();
            let heard_palette = self.heard.clone();
            div()
                .key_context("Workspace")
                .on_action(move |_: &TogglePalette, _, _| heard_palette.borrow_mut().push("TogglePalette"))
                .child(
                    div()
                        .track_focus(&self.focus)
                        .key_context(self.pane_context)
                        .on_action(move |_: &ClearScreen, _, _| heard_clear.borrow_mut().push("ClearScreen")),
                )
        }
    }

    let resolve = |cx: &mut TestAppContext, pane_context: &'static str, key_str: &str| -> Vec<&'static str> {
        let heard = Rc::new(RefCell::new(Vec::new()));
        let heard_out = heard.clone();
        let (win, probe) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                cx.new(|cx| KeyProbe {
                    focus: cx.focus_handle(),
                    pane_context,
                    heard,
                })
            })
            .expect("window open")
        });
        cx.update_window(win, |_, window, cx| {
            let focus = probe.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.render_frame(cx);
            window.dispatch_keystroke(Keystroke::parse(key_str).expect("valid keystroke"), cx);
        })
        .expect("window open");
        heard_out.borrow().clone()
    };

    assert_eq!(
        resolve(cx, "Terminal", "cmd-k"),
        vec!["ClearScreen"],
        "Cmd-K in a Terminal pane dispatches ClearScreen and not TogglePalette"
    );
    assert_eq!(
        resolve(cx, "Chat", "cmd-k"),
        vec!["TogglePalette"],
        "Cmd-K in a Thread pane dispatches TogglePalette"
    );
    assert_eq!(
        resolve(cx, "Terminal", "cmd-p"),
        vec!["TogglePalette"],
        "Cmd-P in a Terminal pane dispatches TogglePalette"
    );
    assert_eq!(
        resolve(cx, "Chat", "cmd-p"),
        vec!["TogglePalette"],
        "Cmd-P in a Thread pane dispatches TogglePalette"
    );
    assert_eq!(
        resolve(cx, "Terminal", "cmd-shift-p"),
        vec!["TogglePalette"],
        "Cmd-Shift-P in a Terminal pane dispatches TogglePalette"
    );
}

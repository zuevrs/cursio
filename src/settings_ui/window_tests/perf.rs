use super::window_tests::*;

#[gpui_kit::test]
fn rendering_the_appearance_page_twice_asks_for_the_fonts_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    cx.background_executor.run_until_parked();
    crate::termfont::reset_font_lookup_count();
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, _| {
            view.mono = None;
            view.mono_looking = None;
        });
    })
    .expect("the window is open");

    // Rendering the Appearance page does not ask for the system monospace font list at all.
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget();
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(
        crate::termfont::font_lookup_count(),
        0,
        "rendering the Appearance page does not enumerate system monospace fonts"
    );

    // Switching to the Terminal page starts the background font lookup once.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.go(Page::Terminal, window, cx));
        crate::probe::forget();
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    // MENDED to the new fact: the family is ONE select (`select-font-family`), and the rows of its list are drawn while it is open, so the list is opened before it is read.
    click(cx, handle, "select-font-family");
    assert!(
        crate::probe::drawn_of("font-family-menlo").is_some() && crate::probe::drawn_of("font-family-sf-mono").is_none(),
        "the Terminal page shows its current font while the font list is still on the way"
    );

    // Let the background executor finish discovering fonts and notify the view, then render twice more.
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    let _boxes_second = drawn(cx, handle);
    assert!(
        boxes.has("font-family-sf-mono") && boxes.has("font-family-menlo") && boxes.has("font-family-monaco"),
        "once the background lookup completes, the Terminal page offers the discovered fonts"
    );
    assert_eq!(
        crate::termfont::font_lookup_count(),
        1,
        "rendering the Terminal page multiple times asks for the fonts only once"
    );
}

fn search_results_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, query: &str) -> Vec<(Page, &'static str, Option<&'static str>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(query, window, cx);
        });
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.clone())
}

/// Every page, as the table of the search has its rows (`searchable_of`) and as the page lists them, in the language that this window speaks: one line for each page or row where the two have drifted
/// apart, with a plain config and with one that turns on the rows that need it. Every page of both configs is compared before it says so, so that one run says all that has drifted apart.
fn table_and_pages_drift(cx: &mut TestAppContext) -> Vec<String> {
    let rich_config = Config::parse(
        "[voice]\nenabled = true\n[region]\nenabled = true\n[notifications]\nenabled = true\n\
         [[schedule]]\nname = \"Morning triage\"\nwhen = \"daily 09:00\"\ncommand = \"echo ok\"\n",
    )
    .expect("valid config");

    let mut drifted = Vec::new();
    for (which, config) in [("default config", Config::default()), ("rich config", rich_config)] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // What the Agents page says depends on how the first agent of the computer stands (an agent that is not here has no frames): the page is given one that is here and
                // signed in, the same on every computer, and has not read its files yet.
                let claude = crate::catalogue::merged(&Config::default()).entries.into_iter().find(|entry| entry.name == "Claude Code").expect("Claude Code is in the catalogue");
                view.catalogue_stand_in(vec![(claude, crate::catalogue::State::Ready)]);
                for page in Page::ALL {
                    // Mended to the new fact (the two tabs of Tools): the page draws one tab at a time and its table holds both, so each tab is compared with the rows of the table that the tab has. The
                    // rows of the browser's tab are `browser_searchable`; the tab that opens with the page is the first, which draws none of them.
                    if page == Page::Tools {
                        use crate::settings_ui::tools_page::tabs::Tab;
                        for tab in [Tab::Permissions, Tab::Browser] {
                            view.tools_show_tab(tab, cx);
                            let items = view.items(page, window, cx);
                            let mut from_items = Vec::new();
                            super::searchable(&items, None, &mut from_items);
                            let browser = view.browser_searchable();
                            let mut from_table = view.searchable_of(page);
                            from_table.retain(|row| browser.contains(row) == (tab == Tab::Browser));
                            if from_table.len() != from_items.len() {
                                drifted.push(format!("{which}, {page:?} tab {tab:?}: the table has {} rows and the page {}", from_table.len(), from_items.len()));
                            }
                            for (at, (table, page_row)) in from_table.iter().zip(&from_items).enumerate() {
                                if table != page_row {
                                    drifted.push(format!("{which}, {page:?} tab {tab:?} row {at}:\n  table {table:?}\n  page  {page_row:?}"));
                                }
                            }
                        }
                        view.tools_show_tab(Tab::Permissions, cx);
                        continue;
                    }
                    // The Agents page draws one tab at a time and its table holds all of them, so each tab that the page draws for every agent is compared with the rows of the table that the tab has. The tab of
                    // an agent is left out: the frames of a card are in the table so that a search finds them and opens the card, but the page that opens with the window is the list, which draws none of them.
                    let tabs: Vec<Option<crate::settings_ui::agent_card::Tab>> = if page == Page::Agents {
                        use crate::settings_ui::agent_card::Tab;
                        [Tab::Connections, Tab::Thread, Tab::Workers].into_iter().map(Some).collect()
                    } else {
                        vec![None]
                    };
                    for tab in tabs {
                        if let Some(tab) = tab {
                            view.agent_page_show(tab, None, window, cx);
                        }
                        let items = view.items(page, window, cx);
                        let mut from_items = Vec::new();
                        super::searchable(&items, None, &mut from_items);
                        let mut from_table = view.searchable_of(page);
                        if let Some(tab) = tab {
                            let of_tab: Vec<&str> = view.agents_entries().into_iter().filter(|(of, _)| *of == tab).map(|(_, hit)| hit.0).collect();
                            from_table.retain(|(title, ..)| of_tab.contains(title));
                        }
                        let named = tab.map_or(String::new(), |tab| format!(" tab {}", tab.word()));
                        if from_table.len() != from_items.len() {
                            drifted.push(format!("{which}, {page:?}{named}: the table has {} rows and the page {}", from_table.len(), from_items.len()));
                        }
                        for (at, (table, page_row)) in from_table.iter().zip(&from_items).enumerate() {
                            if table != page_row {
                                drifted.push(format!("{which}, {page:?}{named} row {at}:\n  table {table:?}\n  page  {page_row:?}"));
                            }
                        }
                    }
                }
            });
        })
        .expect("the window is open");
    }
    drifted
}

/// The lock-step again in a window that speaks Russian. In English `tr!` changes nothing, so a name or a line that the table gives in English and its page in Russian (or the other way round) reads
/// equal there, and a search then lists a hit in English in the middle of a Russian window, and a press on it, a door of the palette or a link does not find the row by the name that the page draws it by.
#[gpui_kit::test]
fn the_table_of_the_search_gives_the_same_rows_as_the_pages_in_a_window_that_speaks_russian(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let drifted = table_and_pages_drift(cx);
    assert!(drifted.is_empty(), "searchable_of(page) must match searchable(items(page)) exactly in Russian too:\n{}", drifted.join("\n"));
}

#[gpui_kit::test]
fn search_queries_give_the_same_rows_in_order_including_library_and_automations(cx: &mut TestAppContext) {
    let drifted = table_and_pages_drift(cx);
    assert!(drifted.is_empty(), "searchable_of(page) must match searchable(items(page)) exactly:\n{}", drifted.join("\n"));

    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());

    // Every list is read before one of them is judged, so that one run says all that has drifted.
    let mut off: Vec<String> = Vec::new();
    let prompt_hits = search_results_of(cx, handle, &view, "prompt");
    drift(
        &mut off,
        "prompt",
        prompt_hits,
        vec![
            // Mended to the new fact (the calm Terminal page): the rows of the page that a person sets once stand behind its `More`, in the named folds of it (`terminal-commands`, `terminal-keys`), so a hit on
            // one of them names its fold.
            (Page::Terminal, "Fold old prompts", Some("terminal-commands")),
            // Mended to the NEW fact (the pack of fewer rows): the row that stood here with `prompt` in its title (`Protect password prompts`, the key `auto_secure_input`) is one choice of three with `Secure
            // Keyboard Entry` now, so the word that finds it is in the words of that row.
            (Page::Terminal, "Secure Keyboard Entry", Some("terminal-keys")),
            // b3631, mended to the NEW fact: the row `Option-click moves cursor` (Terminal, Keyboard) has `prompt` among the words that find it (it moves the cursor of the prompt's line) and not in its
            // title, so it is one more row of this list, after `Secure Keyboard Entry`.
            (Page::Terminal, "Option-click moves cursor", Some("terminal-keys")),
            (Page::Terminal, "Shell integration", Some("terminal-commands")),
            // Mended to the NEW fact: the row is called `Completion menu` (the tab of a window is another thing), and the word still finds it through what it says under its title.
            (Page::Terminal, "Completion menu", Some("terminal-commands")),
            // build172, MENDED to the new fact: the Library page is Customize, whose one row has `prompts` among its words (the Commands pill) and
            // not in its title, so it stands after every row that says the word in its title (it was two rows, `Prompts` and `Add to the library`,
            // and stood after the Shortcuts).
            (Page::Customize, "Customize", None),
            // build117, t5, mended to the NEW fact: the row `Shell icons` of the Appearance page says `Plain is one prompt for every tab with no
            // agent`, so the word finds it, after everything that is about the prompts themselves.
            // Mended to the new fact (the pack of fewer rows): the row stands in the fold of the icons, `appearance-icons`.
            (Page::Appearance, "Shell icons", Some("appearance-icons")),
            // b1544, mended to the NEW fact: the switch `Thread briefing` (Tools, under More) has `system prompt` among its words and not in its title, so the word finds it, after every row
            // that says it in its title.
            // MENDED to the new fact (the calm Tools page): the title is `Thread briefing`, fifteen letters where it was `Tell a Thread’s agent where it runs`, and two rows that the word finds the
            // same way stand shorter title first (`settings_search::rank`), so it now stands before `Custom instructions`, whose title has nineteen.
            (Page::Tools, "Thread briefing", Some("tools")),
            // b2751, MENDED to the new fact: the block `Custom instructions` (Agents) has `system prompt` among its words and not in its title, so
            // the word finds it too, after the Tools row that is found the same way. It is on the page for every agent itself now and no more under its fold More, so it has no group.
            (Page::Agents, "Custom instructions", None),
            // Mended to the new fact (`page_after_the_rest`): the Keyboard page lists every command, so a word that many of them share would list them before any setting, and its rows stand after the
            // other pages' unless what was typed is the page's own name or the whole title of a command. The two commands that go to a prompt have the word in their names, and the command `Add to prompt`
            // (Cmd-L over a change or a file that is looked at) ranks above the two that move between prompts.
            (Page::Shortcuts, "Add to prompt", None),
            (Page::Shortcuts, "Go to the next prompt", None),
            (Page::Shortcuts, "Go to the previous prompt", None),
            (Page::Shortcuts, "Quick entry", None),
        ]
    );

    let schedule_hits = search_results_of(cx, handle, &view, "schedule");
    drift(&mut off, "schedule", schedule_hits, vec![(Page::Schedules, "New automation", None), (Page::Schedules, "Start from a template", None)]);

    let ligature_hits = search_results_of(cx, handle, &view, "ligatures");
    // Mended to the new fact (the calm Terminal page): `Ligatures` is one of the rows behind the `More` of the page, in its fold of the font, so a hit on it names the fold `terminal-font`.
    drift(&mut off, "ligatures", ligature_hits, vec![(Page::Terminal, "Ligatures", Some("terminal-font"))]);

    let history_hits = search_results_of(cx, handle, &view, "histfile");
    // The row of the history file is in the fold of the history of the page, `terminal-history`.
    drift(&mut off, "histfile", history_hits, vec![(Page::Terminal, "History file", Some("terminal-history"))]);
    assert!(off.is_empty(), "a search gave other rows than these:\n{}", off.join("\n"));
}

/// Say, in `off`, that a search for `query` gave `got` and not `wanted`.
fn drift(off: &mut Vec<String>, query: &str, got: Vec<(Page, &'static str, Option<&'static str>)>, wanted: Vec<(Page, &'static str, Option<&'static str>)>) {
    if got != wanted {
        off.push(format!("{query:?}:\n  got    {got:?}\n  wanted {wanted:?}"));
    }
}

#[gpui_kit::test]
fn searching_for_text_that_matches_nothing_builds_no_element_at_all(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);

    let (results, built_controls, result_elements) = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search("xyznonexistentquery987", window, cx);
            });
            super::BUILT.with(|built| built.borrow_mut().clear());
            window.render_frame(cx);
            let built_controls = super::BUILT.with(|built| built.borrow().len());
            let results = view.read(cx).results_shown.clone();
            let result_elements = view.update(cx, |view, cx| view.result_rows(&[], cx).len());
            (results, built_controls, result_elements)
        })
        .expect("the window is open");

    assert!(results.is_empty(), "a query that matches nothing returns no results");
    assert_eq!(built_controls, 0, "searching builds no page control at all");
    assert_eq!(result_elements, 0, "searching for text that matches nothing builds no result row element");
}

#[gpui_kit::test]
fn opening_settings_on_appearance_with_200_library_items_does_not_read_library_until_library_page_is_opened(
    cx: &mut TestAppContext,
) {
    let dir = std::env::temp_dir().join(format!("cursio-perf-lib-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let lib_root = dir.join("library");
    let prompts_dir = lib_root.join("prompts");
    let skills_dir = lib_root.join("skills");
    std::fs::create_dir_all(&prompts_dir).expect("prompts dir");
    std::fs::create_dir_all(&skills_dir).expect("skills dir");

    for i in 0..120 {
        std::fs::write(
            prompts_dir.join(format!("prompt-{i:03}.md")),
            format!("---\nname: prompt-{i:03}\ndescription: Prompt {i}\n---\nCheck {{{{file_{i}}}}}\n"),
        )
        .expect("write prompt");
    }
    for i in 0..50 {
        let sdir = skills_dir.join(format!("skill-{i:03}"));
        std::fs::create_dir_all(&sdir).expect("skill dir");
        std::fs::write(
            sdir.join("SKILL.md"),
            format!("---\nname: skill-{i:03}\ndescription: Skill {i}\n---\nInstructions {i}\n"),
        )
        .expect("write skill");
    }
    let mut mcp_toml = String::new();
    for i in 0..30 {
        mcp_toml.push_str(&format!(
            "[[server]]\nname = \"server-{i:03}\"\ncommand = \"npx\"\nargs = [\"-y\", \"pkg-{i:03}\"]\n\n"
        ));
    }
    std::fs::write(lib_root.join("mcp.toml"), mcp_toml).expect("write mcp.toml");

    super::library_page::set_test_library_home(Some(dir.clone()));
    super::library_page::reset_library_read_count();

    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    cx.background_executor.run_until_parked();
    assert_eq!(
        super::library_page::library_read_count(),
        0,
        "opening Settings on the Appearance page does not read the Library folder"
    );

    // Switching to the Library page schedules the read on the background executor, not on the UI thread.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.go(Page::Customize, window, cx));
    })
    .expect("the window is open");
    assert_eq!(
        super::library_page::library_read_count(),
        0,
        "switching to the Library page does not read the Library folder synchronously on the UI thread"
    );

    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    assert_eq!(
        super::library_page::library_read_count(),
        1,
        "the Library folder is read once on the background executor when the Library page is opened"
    );
    let said = cx.update(|cx| view.read(cx).describe(cx));
    assert!(
        said.contains("library prompt prompt-000")
            && said.contains("library prompt prompt-119")
            && said.contains("library skill skill-049")
            && said.contains("library server server-029"),
        "all 200 items are loaded and shown on the Library page"
    );

    super::library_page::set_test_library_home(None);
    let _ = std::fs::remove_dir_all(&dir);
}

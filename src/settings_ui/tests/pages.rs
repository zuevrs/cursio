use super::*;


#[test]
fn the_folders_that_are_not_there_are_told_and_a_file_is_not_a_folder() {
    let dir = std::env::temp_dir().join(format!("cursio-roots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("code")).unwrap();
    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    let (code, notes, gone) = (dir.join("code"), dir.join("notes.txt"), dir.join("gone"));
    assert_eq!(missing_folders(&[code.clone(), notes.clone(), gone.clone()]), [notes, gone]);
    assert!(missing_folders(&[code]).is_empty() && missing_folders(&[]).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_steps_stay_inside_what_is_allowed() {
    assert!(TEXT_SIZES.0 < TEXT_SIZES.1 && UNDO_SECONDS.0 < UNDO_SECONDS.1);
    // Zero is where the undo is off, and a step lands on it.
    assert_eq!(UNDO_SECONDS.0 % UNDO_STEP, 0.0);
    assert!(
        QUIET_SECONDS.0 < QUIET_SECONDS.1
            && QUIET_SECONDS.0.is_multiple_of(QUIET_STEP)
            && QUIET_SECONDS.1.is_multiple_of(QUIET_STEP)
    );
}

#[test]
fn seconds_step_by_five_and_land_on_the_steps() {
    assert_eq!((shorter(10), longer(10)), (Some(5), Some(15)));
    // A number that was written by hand goes to the step next to it.
    assert_eq!((shorter(7), longer(7)), (Some(5), Some(10)));
    assert_eq!((shorter(5), longer(5)), (Some(0), Some(10)));
    // Zero is off, and there is nothing below it; nor above the top.
    assert_eq!((shorter(0), longer(0)), (None, Some(5)));
    assert_eq!(longer(QUIET_SECONDS.1), None);
    assert_eq!(longer(QUIET_SECONDS.1 - 1), Some(QUIET_SECONDS.1));
    assert_eq!(seconds_shown(0), "Off");
    assert_eq!(seconds_shown(30), "30s");
}

#[test]
fn the_well_of_a_shortcut_holds_what_a_person_presses_or_reads() {
    assert_eq!(shortcut_shown(false, true, "ctrl-alt-i"), "\u{2303}\u{2325}I");
    // While it is recorded the well says what to do, whether the shortcut was on or off.
    assert_eq!(shortcut_shown(true, false, ""), "Press the keys\u{2026}");
    assert_eq!(shortcut_shown(true, true, "ctrl-alt-i"), "Press the keys\u{2026}");
}

#[test]
fn a_shortcut_is_told_as_a_person_reads_it() {
    assert_eq!(describe_key(true, "ctrl-alt-i"), "\u{2303}\u{2325}I");
    assert_eq!(describe_key(false, "ctrl-alt-i"), "off");
    assert!(describe_key(true, "i").contains("not valid"));
    // What can be written in the file is what the languages list holds.
    assert!(LANGUAGES.iter().all(|(label, _)| !label.is_empty()));
    assert_eq!(LANGUAGES[0].1, crate::voice::AUTO, "the first is the one that goes by the keyboard, and the system's is next");
    assert_eq!(LANGUAGES[1].1, "");
}

#[test]
fn the_fonts_offered_are_installed_ones_and_the_one_that_is_set() {
    let installed: Vec<String> =
        ["Arial", "Courier New", "Menlo", "Monaco", "Hack", "JetBrains Mono", "Fira Code"].map(String::from).to_vec();
    let names = |set: &str| -> Vec<String> {
        fonts_to_choose(set, &installed).into_iter().map(|(_, name)| name).collect()
    };
    // Known programming fonts that are there, in the order of the list, four at most.
    assert_eq!(names("Menlo"), ["Menlo", "Monaco", "JetBrains Mono", "Fira Code"]);
    // What is set stays on offer, whatever it is, and is not offered twice.
    assert_eq!(names("Comic Mono"), ["Menlo", "Monaco", "JetBrains Mono", "Comic Mono"]);
    assert_eq!(names("monaco"), ["Menlo", "monaco", "JetBrains Mono", "Fira Code"]);
    // Nothing installed that is known: only what is set.
    assert_eq!(fonts_to_choose("Menlo", &[]).len(), 1);
    assert!(fonts_to_choose("", &[]).is_empty());
}

#[test]
fn sf_mono_is_offered_first_where_the_mac_has_it_and_never_where_it_has_not() {
    let with: Vec<String> = ["Courier New", "Menlo", "Monaco", "SF Mono"].map(String::from).to_vec();
    let without: Vec<String> = ["Courier New", "Menlo", "Monaco"].map(String::from).to_vec();
    let names = |set: &str, installed: &[String]| -> Vec<String> {
        fonts_to_choose(set, installed).into_iter().map(|(_, name)| name).collect()
    };
    assert_eq!(names("Menlo", &with), ["SF Mono", "Menlo", "Monaco", "Courier New"]);
    assert_eq!(names("SF Mono", &with)[0], "SF Mono");
    assert_eq!(names("Courier New", &with)[0], "SF Mono", "first, whatever is set");
    assert_eq!(names("Menlo", &without), ["Menlo", "Monaco", "Courier New"]);
    assert!(!names("Monaco", &without).iter().any(|name| name == "SF Mono"), "a font the Mac lacks is not on offer");
}

#[test]
fn sf_mono_goes_to_the_front_of_a_list_that_has_it_and_a_list_that_has_not_is_left_alone() {
    let mut with: Vec<String> = ["Andale Mono", "Menlo", "Monaco", "sf mono", "Courier New"].map(String::from).to_vec();
    own_mono_first(&mut with);
    assert_eq!(with, ["sf mono", "Andale Mono", "Menlo", "Monaco", "Courier New"], "as the system writes it, once");
    let mut without: Vec<String> = ["Andale Mono", "Menlo", "Monaco"].map(String::from).to_vec();
    own_mono_first(&mut without);
    assert_eq!(without, ["Andale Mono", "Menlo", "Monaco"], "nothing is added where the Mac lacks it");
    let mut none: Vec<String> = Vec::new();
    own_mono_first(&mut none);
    assert!(none.is_empty());
}

#[test]
fn each_page_is_in_the_list_once_and_the_arrows_walk_the_list_as_it_is_shown() {
    let mut titles: Vec<&str> = Page::ALL.iter().map(|page| page.title()).collect();
    titles.sort_unstable();
    titles.dedup();
    assert_eq!(titles.len(), Page::ALL.len());
    // MENDED to the NEW fact (the calm list: nine entries in two clusters and a fold, no group names): the groups Personal, Work, Agents, Integrations, Automation and About are gone, so the
    // old pin that each group is one run of `Page::ALL` is gone with them; what stays is that every page has its place in the list once, and that the settings open on General, which stands first.
    assert_eq!(Page::ALL[0], Page::General);
    assert_eq!(calm::LIST[0], Page::General);
    let mut listed: Vec<Page> = calm::LIST.to_vec();
    listed.sort_by_key(|page| Page::ALL.iter().position(|other| other == page));
    assert_eq!(listed, Page::ALL.to_vec(), "the list has every page, once");
    // The arrows walk the entries as shown (the fold is shut) and come round again at the ends; the nine are the first entries of the list.
    let nine = calm::shown(false);
    for at in 1..nine.len() {
        assert_eq!(calm::walk(nine[at - 1], "down", false, false), Some((nine[at], false)));
    }
    assert_eq!(calm::walk(nine[0], "up", false, false), Some((nine[nine.len() - 1], false)));
}

#[test]
fn a_group_has_room_over_it_by_what_is_over_it_and_the_room_is_a_step_of_the_scale() {
    // Nothing over the first thing of a page, a little under a word, a step between two groups.
    assert_eq!(room_over(Laid::Nothing, Laid::Heading), 0.0);
    assert_eq!(room_over(Laid::Nothing, Laid::Card), 0.0);
    // MENDED to the new fact (design51, his A835): the room under a label was `XS` (4) and is `SM` (8), and the room over one was `XL` (24) and is `XL` and
    // `MD` (36), which is the room that his page has over a label at our type (`rhythm::ROOM_OVER_LABEL`, `rhythm::LABEL_TO_CARD`).
    assert_eq!(room_over(Laid::Heading, Laid::Card), controls::SM);
    assert_eq!(room_over(Laid::Card, Laid::Card), controls::LG);
    // A word that starts another section has more room over it than a group has, so that it belongs to what is under it.
    assert!(room_over(Laid::Card, Laid::Heading) > room_over(Laid::Card, Laid::Card));
    assert_eq!(room_over(Laid::Card, Laid::Heading), rhythm::ROOM_OVER_LABEL);
    // Every room there is, is a step of the 4, 8, 12, 16, 24 scale, and the one room that is two steps (XL and MD) which the label's measure asks for.
    let steps = [controls::XS, controls::SM, controls::MD, controls::LG, controls::XL, 0.0, rhythm::ROOM_OVER_LABEL];
    for before in [Laid::Nothing, Laid::Heading, Laid::Card] {
        for next in [Laid::Heading, Laid::Card] {
            assert!(steps.contains(&room_over(before, next)), "{before:?} then {next:?}");
        }
    }
}

#[test]
fn a_group_of_advanced_settings_is_opened_and_shut_by_its_line() {
    let mut open = HashSet::new();
    assert!(flip_advanced(&mut open, terminal_folds::HISTORY_ID));
    assert!(open.contains(terminal_folds::HISTORY_ID));
    // The other group does not follow the first.
    assert!(flip_advanced(&mut open, ADVANCED_AGENTS));
    assert!(!flip_advanced(&mut open, terminal_folds::HISTORY_ID));
    assert!(!open.contains(terminal_folds::HISTORY_ID) && open.contains(ADVANCED_AGENTS));
}

#[test]
fn what_a_person_set_is_never_behind_a_line_they_have_to_find() {
    let mut config = Config::default();
    for page in Page::ALL {
        assert!(advanced_set(page, &config, false).is_empty(), "{} opens a group with nothing set", page.title());
    }
    config.terminal.history_file = "~/.cache/zsh/history".into();
    // MENDED to the new fact: the Terminal page has a fold for each group of its rows, and a setting opens the fold that holds its row and no other (`terminal_folds.rs` has the table of them).
    assert_eq!(advanced_set(Page::Terminal, &config, false), [terminal_folds::HISTORY_ID]);
    // Only the page that has the group opens it, and a path of spaces is nothing.
    assert!(advanced_set(Page::Agents, &config, false).is_empty() && advanced_set(Page::Appearance, &config, false).is_empty());
    config.terminal.history_file = "  ".into();
    assert!(advanced_set(Page::Terminal, &config, false).is_empty());
    // Any other row behind a fold of the page opens the fold it stands in.
    config.terminal.smooth_scroll = !config.terminal.smooth_scroll;
    assert_eq!(advanced_set(Page::Terminal, &config, false), [terminal_folds::SCROLLING_ID]);
    config.terminal.smooth_scroll = !config.terminal.smooth_scroll;
    config.font.line_height = 1.2;
    assert_eq!(advanced_set(Page::Terminal, &config, false), [terminal_folds::FONT_ID]);
    config.font.line_height = Config::default().font.line_height;
    config.font.size += 2.0;
    config.terminal.copy_on_select = !config.terminal.copy_on_select;
    config.terminal.scrollback += 1;
    // MENDED to the new fact (the page in five tabs): the rows that stood in a first card outside the folds (the size of the face, copy on select, the lines kept) are rows of the folds of their
    // groups now, so each opens the fold that holds it, listed in the order of the tabs.
    assert_eq!(advanced_set(Page::Terminal, &config, false), [terminal_folds::FONT_ID, terminal_folds::PASTING_ID, terminal_folds::SCROLLING_ID]);
    config.font = Config::default().font;
    config.terminal = Config::default().terminal;
    config.agent_programs = vec!["my-agent".to_string()];
    assert_eq!(advanced_set(Page::Agents, &config, false), [ADVANCED_AGENTS]);
    // The folds of the pages made calm open for what was set in them, and for nothing that stands before them.
    // MENDED to the new fact (General has a fold for what asks first and the mask for a screen share, `Confirmations & privacy`, and the fold `More` holds the trackpad and the artwork of the icon): a
    // setting opens the fold that holds its row and no other.
    let config = Config { hide_private: true, ..Config::default() };
    assert_eq!(advanced_set(Page::General, &config, false), [general_page::PRIVACY_ID]);
    let config = Config { trackpad_gestures: !Config::default().trackpad_gestures, ..Config::default() };
    assert_eq!(advanced_set(Page::General, &config, false), [general_page::MORE_ID]);
    let mut config = Config::default();
    config.voice.enabled = !config.voice.enabled;
    assert!(advanced_set(Page::Dictation, &config, false).is_empty(), "the switch of the page stands before the fold");
    config.voice.send = !config.voice.send;
    assert_eq!(advanced_set(Page::Dictation, &config, false), [dictation_page::MORE_ID]);
    let mut config = Config::default();
    config.notifications.agent_idle += 1;
    assert_eq!(advanced_set(Page::Notifications, &config, false), [notifications_page::AGENTS_ID]);
    // MENDED to the new fact: the tone of an event is on the line of the event in the events card and no longer behind the fold `Sounds`, so a tone that was set opens no fold.
    config.notifications.working_tone = config::SoundTone::Knock;
    assert_eq!(advanced_set(Page::Notifications, &config, false), [notifications_page::AGENTS_ID]);
}

#[test]
fn the_more_of_the_tools_page_opens_for_the_limits_that_are_on_and_for_nothing_of_the_browsers_card() {
    let mut config = Config::default();
    // As it starts: Claude Code's limits off.
    assert!(advanced_set(Page::Tools, &config, false).is_empty());
    // Claude Code's limits are not in the config, so the page says what it read of them.
    assert_eq!(advanced_set(Page::Tools, &config, true), [tools_page::ADVANCED_TOOLS]);
    // Mended to the new fact (b3783): the browser's rows (the panel, the browser by hand, the engine, the zoom) are a card of the page and no longer behind `More`, so what is set there opens nothing.
    config.browser_panel = config::BrowserPanel::Manual;
    config.browser_path = Some("/opt/brave/brave".to_string());
    assert!(advanced_set(Page::Tools, &config, false).is_empty());
    // And the limits that are on are still one group, named once.
    assert_eq!(advanced_set(Page::Tools, &config, true), [tools_page::ADVANCED_TOOLS]);
    // What is set on Tools opens no group of another page, and the other pages' settings open nothing on Tools.
    for page in Page::ALL.into_iter().filter(|page| *page != Page::Tools) {
        assert!(advanced_set(page, &config, true).is_empty(), "{} opens a group for what is set on Tools", page.title());
    }
    config.browser_panel = config::BrowserPanel::Auto;
    config.terminal.history_file = "~/.cache/zsh/history".into();
    config.agent_programs = vec!["my-agent".to_string()];
    assert!(advanced_set(Page::Tools, &config, false).is_empty());
}

#[test]
fn a_search_looks_into_a_group_that_is_shut_and_says_which_it_is_in() {
    let row = |title: &'static str, words: &'static str| {
        Item::Row(Row { title, detail: None, words, control: div().into_any_element(), fit: crate::settings_ui::RowFit::Line, flip: None, differs: crate::settings_ui::project_scope::Differs::Never, pointed: None, detail_name: None, words_least: None, searched: true, tipped: false, calm: false, room: 0.0 })
    };
    let items = vec![
        Item::Heading("A heading is not looked for"),
        row("On the page", "plain"),
        Item::About("neither is a line that says what a heading is about"),
        Item::Advanced(Advanced {
            id: "group",
            open: false,
            header: div().into_any_element(),
            items: vec![row("In the group", "hidden"), Item::Block { label: "A form", words: "form", body: div().into_any_element() }],
        }),
        row("After the group", ""),
    ];
    let mut seen = Vec::new();
    searchable(&items, None, &mut seen);
    let seen: Vec<_> = seen.into_iter().map(|(title, _, words, group)| (title, words, group)).collect();
    assert_eq!(
        seen,
        [
            ("On the page", "plain", None),
            ("In the group", "hidden", Some("group")),
            ("A form", "form", Some("group")),
            ("After the group", "", None),
        ]
    );
}

#[test]
fn a_card_is_found_by_a_search_as_a_block_is_and_a_heading_is_not() {
    let items = vec![
        Item::Heading("Not looked for"),
        Item::Card { label: "Prompts", words: "library prompts", body: div().into_any_element() },
        Item::Block { label: "A form", words: "form", body: div().into_any_element() },
    ];
    let mut seen = Vec::new();
    searchable(&items, None, &mut seen);
    let seen: Vec<_> = seen.into_iter().map(|(title, _, words, group)| (title, words, group)).collect();
    assert_eq!(seen, [("Prompts", "library prompts", None), ("A form", "form", None)]);
}

#[test]
fn the_page_of_the_automations_keeps_the_name_that_scripts_know_it_by() {
    assert_eq!(Page::Schedules.title(), "Automations");
    assert_eq!(Page::Schedules.name(), "schedules");
    // Since k3 of build83_keys_layer the page is titled Keyboard (it lists every command and its keys); scripts still open it as `shortcuts`.
    assert_eq!(Page::Shortcuts.title(), "Keyboard");
    assert_eq!(Page::Shortcuts.name(), "shortcuts");
    // Since build172 (C7) the page is titled Cursio plugins (it lists Cursio's own, and the plugins an agent has are in Customize); scripts still open
    // it as `plugins` (`page-plugins`, `page: plugins`).
    assert_eq!(Page::Plugins.title(), "Cursio plugins");
    assert_eq!(Page::Plugins.name(), "plugins");
    // Since fix417 (his A852: "I did not understand Subscriptions") the page is titled Usage and limits; scripts still open it as `subscriptions`.
    assert_eq!(Page::Subscriptions.title(), "Usage and limits");
    assert_eq!(Page::Subscriptions.name(), "subscriptions");
    // Mended to the NEW fact (b2608): the page of what macOS lets Cursio do is titled `macOS permissions`, and scripts open it as `permissions` (`page-permissions`, `page: permissions`):
    // a name with a blank in it would be a name that no probe can be written with.
    assert_eq!(Page::Permissions.title(), "macOS permissions");
    assert_eq!(Page::Permissions.name(), "permissions");
    // Mended to the NEW fact (the page Set up this PC, `pack_bl_choice_win_setup_page_1125`): a name with blanks is a name that no probe can be written with, so the page
    // that is titled with four words is opened as `set-up-this-pc` (`page-set-up-this-pc`, `page: set-up-this-pc`).
    assert_eq!(Page::PcSetup.title(), "Set up this PC");
    assert_eq!(Page::PcSetup.name(), "set-up-this-pc");
    for page in Page::ALL.into_iter().filter(|page| !matches!(page, Page::Schedules | Page::Shortcuts | Page::Plugins | Page::Subscriptions | Page::Permissions | Page::PcSetup)) {
        assert_eq!(page.name(), page.title().to_lowercase(), "{}", page.title());
    }
}

#[test]
fn a_narrow_and_low_window_gives_the_page_most_of_its_height() {
    // (width, height, pages as a strip, the strip of two lines)
    for (width, height, narrow, compact) in [
        (1320.0, 800.0, false, false),
        (820.0, 360.0, false, false),
        (759.0, 499.0, true, true),
        (759.0, 500.0, true, false),
        (560.0, 360.0, true, true),
        (560.0, 720.0, true, false),
    ] {
        let shape = card_shape(width, height);
        assert_eq!((shape.narrow, shape.compact), (narrow, compact), "{width} x {height}");
        assert!(shape.card + shape.top <= height, "the card is inside the window at {width} x {height}");
    }
    // The smallest window the app allows: what the head and the strip leave of the card is the page, and it is 60 % of the
    // window. (It was about 175 of 360 pt: a card of 88 %, a head of 56 and a strip of 140.)
    let smallest = card_shape(560.0, 360.0);
    let page = smallest.card - smallest.head - COMPACT_STRIP;
    assert!(page >= 0.6 * 360.0, "the page has {page} of 360");
    // The head of a card that has the room, and of one in a lower window, is as it was. (The pins of the card's height, 680 and 616, and of the room over it, 48, are deleted:
    // they fixed a look, and the card is the window's share of it now, up to `MOST_DOWN`; `sheet_room.rs` says how.)
    assert_eq!(card_shape(1320.0, 800.0).head, 56.0);
    assert_eq!(card_shape(600.0, 700.0).head, 56.0);
}

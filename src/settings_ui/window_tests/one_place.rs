//! One setting, one place. The rule that a setting has one control, read from every page as it is drawn; the settings that stood on two
//! pages and are on one now, with a pointer where the other was; the rows that the file alone had; and the Welcome sheet, which shows two
//! of the same settings and must say what the Settings say. Nothing is started and nothing is written to the real config: a press is
//! only heard from the window, and what is written is written to a folder of the test's own.

use super::*;
use crate::config_edit::{Change, Setting};

/// A config with everything on that a page hides while it is off (the rows of dictation, of pointing at the screen, of what a
/// notification says), so that drawing every page shows every row there is.
fn nothing_hidden() -> Config {
    Config::parse("[voice]\nenabled = true\n[region]\nenabled = true\n[notifications]\nenabled = true\n").unwrap()
}

/// What one page holds, as the search and the pointers see it.
#[derive(Default)]
struct Held {
    /// The title of each row and block, also of what is behind a line that opens the advanced settings: what a search lists.
    titles: Vec<&'static str>,
    /// The title of each pointer: a row that says where a setting is, and has no control of the setting.
    pointers: Vec<&'static str>,
    /// What the switches, the choices and the steppers built for the page write, as the keys of the file.
    keys: Vec<String>,
}

fn walk(items: &[Item], held: &mut Held) {
    for item in items {
        match item {
            Item::Row(row) => held.titles.push(row.title),
            Item::Pointer(row) => held.pointers.push(row.title),
            // MENDED to the new fact (b4156, rule 8): a block with no title is a picture that stands over rows (the strip of sample tabs is over the tab switches of two pages) and not a setting; no search
            // lists it and it has no control to keep in one place, so the empty word is not a title that two pages could share.
            Item::Block { label, .. } | Item::Card { label, .. } => {
                if !label.is_empty() {
                    held.titles.push(label);
                }
            }
            Item::Advanced(inner) => walk(&inner.items, held),
            // A setting that a block draws inside itself (b5001) has a title that no other page may share, as a row has.
            Item::Within { title, .. } => held.titles.push(title),
            Item::Heading(_) | Item::Trouble(_) | Item::About(_) | Item::Break | Item::Banner(_) => {}
        }
    }
}

/// The keys of the file that a change writes: `table.key`, or `key` at the top.
fn keys_of(change: &Change) -> Vec<String> {
    let key = |table: &str, key: &str| if table.is_empty() { key.to_string() } else { format!("{table}.{key}") };
    match change {
        Change::Set { table, key: name, .. } => vec![key(table, name)],
        Change::SetInEntry { array, key: name, .. } => vec![key(array, name)],
        // MENDED to the new fact (his A1163d, group G3): a key taken out was named by the word `Unset` for all of them, so two pages that each took out a DIFFERENT key (the blink's older speed word on the
        // Terminal page, a theme's `auto` on Appearance) were found to write the same key. It is the key that a change takes out that a page writes.
        Change::Unset { table, key: name } => vec![key(table, name)],
        Change::AddProgram(_) | Change::RemoveProgram(_) => vec!["agent_programs".to_string()],
        Change::AddRoot(_) | Change::RemoveRoot(_) => vec!["project_roots".to_string()],
        Change::AddAcp(_) | Change::RemoveAcp(_) => vec!["acp_agents".to_string()],
        Change::FollowTools(_) => vec!["chat_tools".to_string()],
        // The rest are lists and forms, which carry their own names: one is as good as another here.
        other => vec![format!("{other:?}").split(['(', ' ', '{']).next().unwrap_or_default().to_string()],
    }
}

/// Every page built once, as the window builds it, and what each holds. The page that was open is left as it was.
fn what_each_page_holds(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(Page, Held)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // The page of the plans and the Accounts page have no row in the list since what they held is on the page of the agents (mended to the new fact): the same rows are not on two pages of the settings.
            Page::ALL
                .into_iter()
                .filter(|page| agent_card::landing(*page) == *page)
                .map(|page| {
                    BUILT.with(|built| built.borrow_mut().clear());
                    let items = view.items(page, window, cx);
                    let mut held = Held::default();
                    walk(&items, &mut held);
                    let picks: Vec<Pick> = BUILT.with(|built| built.borrow_mut().drain(..).collect());
                    held.keys = picks.iter().flat_map(|pick| pick.changes()).flat_map(|change| keys_of(&change)).collect();
                    held.keys.sort();
                    held.keys.dedup();
                    (page, held)
                })
                .collect()
        })
    })
    .expect("the window is open")
}

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again.
fn bring_into_view(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn_to(cx, handle, view, name);
    let (body, at) = (first.at("settings-body"), first.at(name));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// What is found for `text`: the rows, as `page/title`, the best first.
fn searched(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(text, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let seen = said(cx, view);
    let results = seen.lines().find_map(|line| line.trim_start().strip_prefix("results: ")).unwrap_or_default();
    let results = results.rsplit_once(" (the keyboard is on").map_or(results, |(rows, _)| rows);
    results.split("; ").filter(|row| !row.is_empty()).map(str::to_string).collect()
}

/// The settings that are still set from two pages: none, now that the terminal's font family and size live on the Terminal page alone.
const STILL_TWO: &[(&str, &str)] = &[];

/// Titles that stand on two pages because one of them is the Keyboard page, which has a row for the key of every command of the palette, and the same words on the other page are the button of that
/// command: two ways to one act, and not two controls of one setting.
/// MENDED to the new fact: a command is named the same in the menus, the palette and the keys, so `Add a computer` and `Take Cursio out of agents` are the Keyboard page's rows for the keys of two commands
/// as well as the buttons of the Computers and Agents pages.
const ALSO_A_COMMAND: &[&str] = &["Add an agent\u{2026}", "Add a computer", "Take Cursio out of agents"];

#[gpui_kit::test]
fn no_row_of_the_settings_has_the_title_of_a_row_on_another_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &nothing_hidden());
    let held = what_each_page_holds(cx, handle, &view);
    // Mended to the new fact (one card for each agent): the Accounts page is gone into the cards of the agents, so every page that is built has a titled row, block or card.
    assert!(held.iter().all(|(_, one)| !one.titles.is_empty()), "every page was built");
    let mut twice = Vec::new();
    for (at, (page, one)) in held.iter().enumerate() {
        for title in &one.titles {
            for (other, there) in &held[at + 1..] {
                if there.titles.contains(title) && !ALSO_A_COMMAND.contains(title) {
                    twice.push(format!("{title:?} is on {} and on {}", page.title(), other.title()));
                }
            }
        }
    }
    assert!(
        twice.is_empty(),
        "a setting has one control: where a setting is also wanted, a pointer (`SettingsView::pointer`) says where it is, and is not a row:\n{}",
        twice.join("\n")
    );
}

#[gpui_kit::test]
fn the_controls_of_two_pages_never_write_the_same_key_but_the_ones_that_are_listed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &nothing_hidden());
    let held = what_each_page_holds(cx, handle, &view);
    let heard: usize = held.iter().map(|(_, one)| one.keys.len()).sum();
    assert!(heard > 40, "the controls of the pages were heard: {heard} keys");
    let mut pages: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (page, one) in &held {
        for key in &one.keys {
            pages.entry(key).or_default().push(page.title());
        }
    }
    let twice: Vec<String> = pages.iter().filter(|(_, on)| on.len() > 1).map(|(key, on)| format!("{key} ({})", on.join(", "))).collect();
    let listed: Vec<String> = STILL_TWO.iter().map(|(key, _)| key.to_string()).collect();
    let found: Vec<String> = pages.iter().filter(|(_, on)| on.len() > 1).map(|(key, _)| key.to_string()).collect();
    assert_eq!(
        found, listed,
        "a key that two pages write and is not in STILL_TWO is a setting with two controls; a key in STILL_TWO that one page writes is mended and goes out of it. Found: {twice:?}"
    );
}

/// The pointers: the page the row is on, its title, the name of its button, the page where the setting is, and why it is there.
const POINTERS: &[(Page, &str, &str, Page, &str)] = &[
    (
        Page::Shortcuts,
        "Dictation key",
        "link-dictation-key",
        Page::Dictation,
        "the key is no use with dictation off and sits beside how it works (Hold or Toggle): the page that is named for what the key does",
    ),
    (
        Page::Tools,
        "Point at screen",
        "link-point-at-the-screen",
        Page::Shortcuts,
        "a key like the others, and the frame's Talk after picture sits with it: the page of keys",
    ),
];

/// The lines that are drawn as a pointer and are a DOOR to another place of the window and not a pointer to a setting: the page, the title, and why. Such a
/// line has no setting at its far end, so the table above (which says where a setting is) does not list it. MENDED to the new fact (agent_page_retire): the row `Customize` that the
/// Agents page drew as a pointer went with the old list, and the page's door to the sheet is the button `agents-customize` in the head of the page for every agent, which is no row. The one door
/// that is drawn now is the line `Updates` of General, which opens the page of that name (`updates_page.rs`) and sets nothing itself.
/// Mended to the new fact (the first steps are a page of steps): the line `When Cursio opens` of General, behind `More`, says what the next start brings back and has one button, to the switch
/// `Resume agents` of the Agents page (`general_page::comes_back_pointer`). It is no pointer of the table above, whose buttons are `link-` ones that name a row of their own title; the switch is
/// found and changed where it is, and the line sets nothing.
const DOORS: &[(Page, &str, &str)] = &[
    (Page::General, "Updates", "the door to the page of the updates, which were General's card: everything that can be brought up to date is on that page"),
    (Page::General, "When Cursio opens", "the line that says what the next start brings back, with the way to the switch `Resume agents` that decides it: it is told here and set on the Agents page"),
];

#[gpui_kit::test]
fn the_pointers_of_the_settings_are_the_ones_in_the_table_and_each_names_a_row_of_the_page_it_opens(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &nothing_hidden());
    let held = what_each_page_holds(cx, handle, &view);
    let page_of = |page: Page| &held.iter().find(|(known, _)| *known == page).expect("a page").1;
    // The pointers that are drawn are the ones that are listed, each with its reason: a new one is a decision, and says so.
    let mut drawn_ones: Vec<(String, &str)> = held.iter().flat_map(|(page, one)| one.pointers.iter().map(move |title| (page.name().to_string(), *title))).collect();
    // A door is drawn like a pointer, and each of them must be drawn: it is taken out of the ones that are compared with the table.
    for (page, title, reason) in DOORS {
        let at = drawn_ones.iter().position(|(on, name)| on.as_str() == page.name() && name == title);
        assert!(at.is_some() && !reason.is_empty(), "the door {title:?} of the {} page is drawn: {drawn_ones:?}", page.title());
        drawn_ones.remove(at.unwrap());
    }
    let mut listed: Vec<(String, &str)> = POINTERS.iter().map(|(page, title, ..)| (page.name().to_string(), *title)).collect();
    drawn_ones.sort();
    listed.sort();
    assert_eq!(drawn_ones, listed, "a pointer that is drawn and is not in POINTERS, or one in POINTERS that is not drawn");
    for (page, title, link, home, reason) in POINTERS {
        assert_ne!(page, home, "{title}: a pointer to its own page");
        assert!(!reason.is_empty() && link.starts_with("link-"), "{title}");
        assert!(page_of(*home).titles.contains(title), "{title:?} is a row of {} (where the pointer on {} says it is)", home.title(), page.title());
        assert!(!page_of(*page).titles.contains(title), "{title:?} is a pointer on {}, and not a row there as well", page.title());
    }
}

#[gpui_kit::test]
fn a_pointer_opens_the_page_where_the_setting_is(cx: &mut TestAppContext) {
    for (page, title, link, home, _) in POINTERS {
        let (_guard, handle, view) = settings_window(cx, *page, &nothing_hidden());
        // The calm Tools page (build6_settings_pages2) keeps this pointer behind its `More`, shut at rest: a hand opens it first.
        if *page == Page::Tools {
            assert!(!drawn(cx, handle).has(link), "{link} is behind `More`, and is not drawn while it is shut");
            // (The line is under the fold of the page: it is taken down to it first, and back to the top after it, since the next
            // scroll is measured from there.)
            bring_into_view(cx, handle, &view, "settings-advanced-tools");
            click(cx, handle, "settings-advanced-tools");
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0))))).expect("the window is open");
            drawn(cx, handle);
        }
        bring_into_view(cx, handle, &view, link);
        assert!(said(cx, &view).contains(&format!("page: {}\n", page.name())), "{title}: the window is on {} to begin with", page.title());
        click(cx, handle, link);
        let after = said(cx, &view);
        assert!(after.contains(&format!("page: {}\n", home.name())), "{title}: a press on {link} opens {}: {after}", home.title());
        // And the row is drawn there, with the name that scripts read the page's rows by.
        let boxes = drawn(cx, handle);
        let row = format!("settings-row-{}", crate::probe::slug(title, || title.to_string()));
        assert!(boxes.has(&row), "{title}: {row} is on {} after the press; what is: {:?}", home.title(), boxes.0.keys().filter(|name| name.starts_with("settings-row-")).collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_search_for_a_setting_that_has_a_pointer_finds_the_row_where_it_is_set_first_and_not_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &nothing_hidden());
    for (page, title, _, home, _) in POINTERS {
        let found = searched(cx, handle, &view, title);
        assert_eq!(found.first().map(String::as_str), Some(format!("{}/{title}", home.name()).as_str()), "{title}: {found:?}");
        assert!(!found.contains(&format!("{}/{title}", page.name())), "{title}: the pointer on {} is not looked for: {found:?}", page.title());
    }
}

// Mended to the NEW fact: the Terminal page no longer draws a pointer to the two pages that set these, so what is left to pin is that the settings are not on it as controls.
#[gpui_kit::test]
fn the_terminal_page_has_no_control_for_the_two_settings_of_other_pages(cx: &mut TestAppContext) {
    {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, _view) = settings_window(cx, Page::Terminal, &nothing_hidden());
        let boxes = drawn(cx, handle);
        for name in ["notify-commands", "resume-agents"] {
            assert!(!boxes.has(name), "{name} is a switch of another page: what is on Terminal: {:?}", boxes.0.keys().collect::<Vec<_>>());
        }
    }
    // Each is on its own page, once.
    for (page, name) in [(Page::Notifications, "notify-commands"), (Page::Agents, "resume-agents")] {
        let (_guard, handle, view) = settings_window(cx, page, &nothing_hidden());
        // The Agents page has tabs (mended to the new fact): the restart's switch is on the tab Thread, which is pressed first.
        if page == Page::Agents {
            assert!(!drawn(cx, handle).has(name), "{name} is on the tab Thread, and the page opens on another");
            super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
        }
        assert!(drawn_to(cx, handle, &view, name).has(name), "{name} is on {}", page.title());
    }
}

/// The rows that the file alone had, and the row that a command's end gets on Notifications: the page, the title, a word that only the
/// words under the title have, the name of the switch, the key it writes, and what that key is when the switch is pressed on a file that
/// says nothing (the other way from what the file says).
#[allow(clippy::type_complexity)]
fn the_rows() -> Vec<(Page, &'static str, &'static str, &'static str, &'static str, &'static str, Setting)> {
    vec![
        (Page::Terminal, "Let programs copy", "vim", "clipboard-osc52", "", "clipboard_osc52", Setting::Text("off".into())),
        (Page::Terminal, "Shell integration", "jumping", "shell-integration", "terminal", "shell_integration", Setting::Bool(false)),
        (Page::Terminal, "Mark each command", "margin", "command-blocks", "terminal", "command_blocks", Setting::Bool(false)),
        (Page::Terminal, "Fold old prompts", "shrinks", "transient-prompts", "terminal", "transient_prompts", Setting::Bool(true)),
        (Page::Terminal, "Show recent paths", "vim", "recent-paths", "terminal", "recent_paths", Setting::Bool(false)),
        (Page::Terminal, "Record agent panes", "replay", "pane-tape", "terminal", "pane_tape", Setting::Bool(false)),
        (Page::Notifications, "Exit code banner", "exit", "notify-commands", "terminal", "notify_commands", Setting::Bool(true)),
    ]
}

#[gpui_kit::test]
fn each_row_that_the_file_alone_had_is_found_by_its_title_and_by_a_word_of_what_it_says(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &nothing_hidden());
    for (page, title, word, ..) in the_rows() {
        let by_title = searched(cx, handle, &view, title);
        assert_eq!(by_title.first().map(String::as_str), Some(format!("{}/{title}", page.name()).as_str()), "{title}: {by_title:?}");
        let by_word = searched(cx, handle, &view, word);
        assert!(by_word.contains(&format!("{}/{title}", page.name())), "{word:?} is in what {title:?} says, and finds it: {by_word:?}");
    }
}

#[gpui_kit::test]
fn each_row_that_the_file_alone_had_is_drawn_once_with_its_switch_and_the_switch_writes_its_key_when_pressed(cx: &mut TestAppContext) {
    for (page, title, _, switch, table, key, writes) in the_rows() {
        let (_guard, handle, view) = settings_window(cx, page, &nothing_hidden());
        let (picked, _listening) = listen(cx, &view);
        let boxes = bring_into_view(cx, handle, &view, switch);
        let row = format!("settings-row-{}", crate::probe::slug(title, || title.to_string()));
        assert!(boxes.has(&row), "{title}: {row} is drawn on {}", page.title());
        assert!(boxes.0.keys().filter(|name| **name == row).count() == 1, "{title} once");
        click(cx, handle, switch);
        let heard: Vec<Vec<Change>> = picked.borrow().iter().map(Pick::changes).collect();
        assert_eq!(heard, [vec![Change::Set { table, key, value: writes.clone() }]], "{title}: one press writes {key} and only it");
    }
}

#[gpui_kit::test]
fn the_switch_of_a_row_that_the_file_alone_had_shows_what_the_file_says(cx: &mut TestAppContext) {
    // Each way round, and the words that scripts read: the describe line says what each switch is.
    for (text, says) in [
        ("", "shell says where commands are on, marks on, folds prompts off, programs copy on; command end says how off"),
        (
            "clipboard_osc52 = \"off\"\n[terminal]\nshell_integration = false\ncommand_blocks = false\ntransient_prompts = true\nnotify_commands = true\n",
            "shell says where commands are off, marks off, folds prompts on, programs copy off; command end says how on",
        ),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse(text).unwrap());
        drawn(cx, handle);
        let seen = said(cx, &view);
        assert!(seen.contains(&format!("pane marks: {says}")), "{seen}");
    }
}

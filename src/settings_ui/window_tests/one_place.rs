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
            Item::Block { label, .. } | Item::Card { label, .. } => held.titles.push(label),
            Item::Advanced(inner) => walk(&inner.items, held),
            Item::Heading(_) | Item::Trouble(_) | Item::About(_) | Item::Break => {}
        }
    }
}

/// The keys of the file that a change writes: `table.key`, or `key` at the top.
fn keys_of(change: &Change) -> Vec<String> {
    let key = |table: &str, key: &str| if table.is_empty() { key.to_string() } else { format!("{table}.{key}") };
    match change {
        Change::Set { table, key: name, .. } => vec![key(table, name)],
        Change::SetInEntry { array, key: name, .. } => vec![key(array, name)],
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
            Page::ALL
                .into_iter()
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
    let first = drawn(cx, handle);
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

/// The settings that are still set from two pages: the size of the text is a row of Appearance (Pane text size, which the scripts press as
/// `size-up`) and again of the Terminal's font section (Size); the family is the same case (Pane font, `font-menlo`, and the Family chips
/// of that section), though the chips are drawn by hand and not as a row of choices, so only the size is heard here. Which page is the
/// font's is the owner's to say, and the other becomes a pointer then; until that is said it is listed so that the rule holds for
/// everything else, and so that it cannot grow: the test fails when a key is in here that is on one page now, and when a key that is not
/// here is on two.
const STILL_TWO: &[(&str, &str)] = &[("font.size", "Pane text size on Appearance, and Size of the Terminal's font section (and the family, likewise)")];

#[gpui_kit::test]
fn no_row_of_the_settings_has_the_title_of_a_row_on_another_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &nothing_hidden());
    let held = what_each_page_holds(cx, handle, &view);
    assert!(held.iter().all(|(_, one)| !one.titles.is_empty()), "every page was built");
    let mut twice = Vec::new();
    for (at, (page, one)) in held.iter().enumerate() {
        for title in &one.titles {
            for (other, there) in &held[at + 1..] {
                if there.titles.contains(title) {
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
        Page::Terminal,
        "When a command ends",
        "link-command-ends",
        Page::Notifications,
        "how a command that ends is told is a notification: the time it has to run and what the banner adds are Notifications' own rows",
    ),
    (
        Page::Terminal,
        "Carry on agents after a restart",
        "link-carry-on-agents",
        Page::Agents,
        "what is done with agents when Cursio opens again is the Agents page's; the Terminal keeps only what a pane's history does",
    ),
    (
        Page::Shortcuts,
        "Dictation key",
        "link-dictation-key",
        Page::Dictation,
        "the key is no use with dictation off and sits beside how it works (Hold or Toggle): the page that is named for what the key does",
    ),
    (
        Page::Tools,
        "Point at the screen",
        "link-point-at-the-screen",
        Page::Shortcuts,
        "a key like the others, and the frame's Talk after the picture sits with it: the page of keys",
    ),
];

#[gpui_kit::test]
fn the_pointers_of_the_settings_are_the_ones_in_the_table_and_each_names_a_row_of_the_page_it_opens(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &nothing_hidden());
    let held = what_each_page_holds(cx, handle, &view);
    let page_of = |page: Page| &held.iter().find(|(known, _)| *known == page).expect("a page").1;
    // The pointers that are drawn are the ones that are listed, each with its reason: a new one is a decision, and says so.
    let mut drawn_ones: Vec<(String, &str)> = held.iter().flat_map(|(page, one)| one.pointers.iter().map(move |title| (page.name().to_string(), *title))).collect();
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

#[gpui_kit::test]
fn the_terminal_page_has_no_control_for_the_two_settings_that_it_only_points_to(cx: &mut TestAppContext) {
    {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, _view) = settings_window(cx, Page::Terminal, &nothing_hidden());
        let boxes = drawn(cx, handle);
        for name in ["notify-commands", "resume-agents"] {
            assert!(!boxes.has(name), "{name} is a switch of another page: what is on Terminal: {:?}", boxes.0.keys().collect::<Vec<_>>());
        }
        for name in ["link-command-ends", "link-carry-on-agents"] {
            assert!(boxes.has(name), "{name} is how the Terminal says where those are");
        }
    }
    // Each is on its own page, once.
    for (page, name) in [(Page::Notifications, "notify-commands"), (Page::Agents, "resume-agents")] {
        let (_guard, handle, _view) = settings_window(cx, page, &nothing_hidden());
        assert!(drawn(cx, handle).has(name), "{name} is on {}", page.title());
    }
}

/// The rows that the file alone had, and the row that a command's end gets on Notifications: the page, the title, a word that only the
/// words under the title have, the name of the switch, the key it writes, and what that key is when the switch is pressed on a file that
/// says nothing (the other way from what the file says).
#[allow(clippy::type_complexity)]
fn the_rows() -> Vec<(Page, &'static str, &'static str, &'static str, &'static str, &'static str, Setting)> {
    vec![
        (Page::Terminal, "Let programs copy to the clipboard", "vim", "clipboard-osc52", "", "clipboard_osc52", Setting::Text("off".into())),
        (Page::Terminal, "Let shells say where commands are", "jumping", "shell-integration", "terminal", "shell_integration", Setting::Bool(false)),
        (Page::Terminal, "Mark each command", "margin", "command-blocks", "terminal", "command_blocks", Setting::Bool(false)),
        (Page::Terminal, "Fold old prompts", "shrinks", "transient-prompts", "terminal", "transient_prompts", Setting::Bool(true)),
        (Page::Notifications, "Say how it ended", "exit", "notify-commands", "terminal", "notify_commands", Setting::Bool(true)),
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

#[gpui_kit::test]
fn the_welcome_sheet_and_the_settings_agree_on_the_tools_of_threads_and_on_checkpoints(cx: &mut TestAppContext) {
    use crate::config::ChatTools;
    use crate::welcome_ui::cockpit_picks;
    // Each state that a file can be in, and the switch of the sheet turned each way from it. What the sheet writes is put into the file,
    // and the Settings, opened on that file, must show the same: a press on the switch for the tools of threads turns it the other way
    // (to the level the Tools page chose, or off), and so does one on the switch for checkpoints.
    for (what, text) in [
        ("a file that says nothing", ""),
        ("tools off", "chat_tools = \"none\"\n"),
        ("checkpoints off", "checkpoints = false\n"),
        ("tools off, checkpoints on by the person's own word", "chat_tools = \"none\"\ncheckpoints = true\n"),
        ("the Tools page chose the screen", "[tools]\nset = \"screen\"\n"),
        ("the Tools page chose look only, and the tools are off", "chat_tools = \"none\"\n[tools]\nset = \"look\"\n"),
    ] {
        let config = Config::parse(text).unwrap();
        for on in [true, false] {
            let changes: Vec<Change> = cockpit_picks(&config, on).iter().flat_map(Pick::changes).collect();
            let written = Config::parse(&crate::config_edit::apply(text, &changes).unwrap()).unwrap();
            let (_guard, handle, view) = settings_window(cx, Page::Tools, &written);
            let (picked, _listening) = listen(cx, &view);
            // The tools of threads.
            bring_into_view(cx, handle, &view, "chat-tools");
            click(cx, handle, "chat-tools");
            let level = ChatTools::of(written.tools.set);
            let turned = if on { Pick::ChatTools(ChatTools::None) } else { Pick::ChatTools(level) };
            assert_eq!(*picked.borrow(), [turned], "{what}, the sheet's switch turned {}: the Settings show the tools {}", on, if on { "on" } else { "off" });
            // Checkpoints: the sheet's switch on leaves them on; off leaves them as they were, unless they were on by a word of the
            // person's own, and then they go. The Settings show what the file says either way.
            cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Agents, window, cx))).expect("the window is open");
            bring_into_view(cx, handle, &view, "keep-checkpoints");
            click(cx, handle, "keep-checkpoints");
            let shown_on = if on { true } else if config.checkpoints == Some(true) { false } else { config.checkpoints_in_chats() };
            assert_eq!(written.checkpoints_in_chats(), shown_on, "{what}, the sheet's switch turned {on}: what the file says of checkpoints");
            assert_eq!(picked.borrow().last(), Some(&Pick::Checkpoints(!shown_on)), "{what}, the sheet's switch turned {on}: the Settings' switch is where the file has it");
        }
    }
}

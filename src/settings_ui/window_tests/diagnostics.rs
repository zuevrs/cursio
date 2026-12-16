//! The Diagnostics page of the settings in a window (`diagnostics_page.rs`, b2609): its row in the list between Plugins and About, what it says while the first look at the
//! computer is out and after it, the button that copies the report (exactly the report, with no secret and the home folder as `~`), the button that shows the folder of the
//! logs, the plugins as the plugin doctor tells them, and that the one search finds the rows by what a person would type. Nothing here asks the session server or runs a
//! program: a test says what the look found (`diagnostics_found`), as the page's own look does in the background.

use super::*;
use crate::doctor::standing::{Look, PluginLine, report_text};
use crate::testkit::doctor::standing::sample_look_at;
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::settings_ui::diagnostics_live::LiveView;
use gpui_kit::ClipboardItem;

pub(super) fn home() -> String {
    crate::os_paths::home_dir().to_string_lossy().into_owned()
}

pub(super) fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// The page is told what its look found.
pub(super) fn found(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, look: Look) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.diagnostics_found(look, cx))).expect("the window is open");
}

/// The window says what its plugins are, as the workspace does.
pub(super) fn plugins_are(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, list: Vec<PluginSummary>, known: bool) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(list, known, cx))).expect("the window is open");
}

pub(super) fn plugin(id: &str, name: &str, status: PluginStatus) -> PluginSummary {
    PluginSummary { id: id.to_string(), name: name.to_string(), version: "0.1.0".to_string(), status, ..PluginSummary::default() }
}

/// What the one search is given of the page, as (title, words under it).
pub(super) fn rows(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<(&'static str, String)> {
    cx.update(|cx| view.read(cx).searchable_of(Page::Diagnostics).into_iter().map(|(title, detail, ..)| (title, detail)).collect())
}

/// The fold `More` of the page opened, as a script presses `settings-advanced-diagnostics-more`: the page is taken down to its line first, as a script would scroll.
pub(super) fn open_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    super::cursor_rows::into_view(cx, handle, view, "settings-advanced-diagnostics-more");
    click(cx, handle, "settings-advanced-diagnostics-more");
    drawn(cx, handle)
}

#[gpui_kit::test]
fn the_page_has_a_row_in_the_list_between_plugins_and_about_and_says_it_is_looking_until_the_look_is_in(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["page-plugins", "page-diagnostics", "page-about"] {
        assert!(boxes.has(name), "{name} is not drawn: {:?}", boxes.0.keys().filter(|key| key.starts_with("page-")).collect::<Vec<_>>());
    }
    assert!(boxes.at("page-plugins").bottom() <= boxes.at("page-diagnostics").y + 0.5, "Diagnostics is under Plugins");
    assert!(boxes.at("page-diagnostics").bottom() <= boxes.at("page-about").y + 0.5, "and About, the last row, is under it");
    // Until the first look is in, the page says so and offers only the look again: nothing to copy and no folder to show yet.
    assert!(boxes.has("diagnostics-check-again"), "{:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-")).collect::<Vec<_>>());
    for gone in ["diagnostics-copy-report", "diagnostics-show-logs", "diagnostics-server", "diagnostics-hooks-claude"] {
        assert!(!boxes.has(gone), "{gone} is drawn before the first look is in");
    }
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics: looking\n"), "{seen}");
    let looking = rows(cx, &view);
    let live = LiveView::ALL.map(LiveView::title);
    assert_eq!(
        looking.iter().map(|(title, _)| *title).collect::<Vec<_>>(),
        // Mended to the NEW fact (the look again at the head of the page): `Check again` stands first, on the line of the first card's name, and is no row of a card; then the checks (the session server, then
        // the agents and plugins while the look is out), the logs and the settings file, and the report; the rest stands behind `More` (what is on this computer, the plugin check, the level of the log,
        // the two resets that come after it, the server log and the four live cards).
        [
            "Check again",
            "Session server",
            "Agents and plugins",
            "Logs",
            "Settings file",
            "Issue report",
            "On this computer",
            "Plugin check",
            "Log level",
            "Reset window sizes",
            "Forget saved answers",
            "Server log",
            live[0],
            live[1],
            live[2],
            live[3]
        ]
    );
    assert!(looking[1].1.starts_with("Looking at this computer"), "{looking:?}");
}

#[gpui_kit::test]
fn once_the_look_is_in_each_agent_that_is_here_has_a_row_with_its_version_and_its_hooks_and_the_server_and_the_logs_are_told(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let look = sample_look_at(&home());
    found(cx, handle, &view, look.clone());
    let boxes = open_more(cx, handle, &view);
    // MENDED to the new fact: the report is read before it is copied, so the page has `Preview`, and the button that copies is drawn only under the text that it copies.
    for name in ["diagnostics-hooks-claude", "diagnostics-hooks-codex", "diagnostics-server", "diagnostics-show-logs", "diagnostics-check-again", "diagnostics-report-preview"] {
        assert!(boxes.has(name), "{name} is not drawn: {:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("diagnostics-copy-report"), "nothing is copied before the report is on the page");
    assert!(!boxes.has("diagnostics-hooks-omp"), "an agent that is not on this computer has no row");
    let table = rows(cx, &view);
    let titles: Vec<&str> = table.iter().map(|(title, _)| *title).collect();
    // Mended to the NEW fact (the look again at the head of the page, and what needs a look told once, in the card above): `Check again` first, the session server, no verdict of the agents and plugins
    // while some need a look (the card above says which, and a count here said it a second time), the logs and the settings file, and the report; behind `More` stand what is on this computer, the folder of
    // the server, the plugin check, the agents that are here, the level of the log, the two resets that come after it, the server log and the four live cards.
    let live = LiveView::ALL.map(LiveView::title);
    assert_eq!(
        titles,
        [
            "Check again",
            "Session server",
            "Logs",
            "Settings file",
            "Issue report",
            "On this computer",
            "Server folder",
            "Plugin check",
            "Claude Code",
            "Codex",
            "Log level",
            "Reset window sizes",
            "Forget saved answers",
            "Server log",
            live[0],
            live[1],
            live[2],
            live[3]
        ]
    );
    let said_of = |title: &str| table.iter().find(|(row, _)| *row == title).map(|(_, said)| said.clone()).unwrap_or_default();
    // MENDED to the new fact (the cards of Droid, Hermes Agent, Antigravity and Devin): Cursio knows thirteen agents, so the card says 2 of the 13 and the dump 2 here and 11 away. MENDED to the calm page: the line
    // under the row is the count alone (the agents that are away are in the dump and on the Agents page), and a line that had two is one line, its parts joined by a dot.
    assert_eq!(said_of("On this computer"), "2 of the 13 agents Cursio knows are on this computer");
    assert_eq!(said_of("Claude Code"), "2.1.9 is out, you have 2.1.2 \u{b7} Hooks are partly installed: 6 of 9");
    // MENDED to the new fact (b4529, rule 8): the word at the right of the row says that the hooks are not trusted yet, so the line under it no longer begins with the same state.
    assert!(said_of("Codex").starts_with("0.5.1 is the newest \u{b7} ") && !said_of("Codex").contains("installed and not trusted yet"), "{}", said_of("Codex"));
    // The server says how it stands in one line, and its folder is the row `Server folder` behind `More` (said once, not in both).
    assert_eq!(said_of("Session server"), "running, with 3 panes");
    // The folder is said as every hint is: whole where it fits and cut with an ellipsis where it does not (`calm::cut_hint`), and how long it is depends on where the home folder of this computer is.
    let folder = format!("{}/Library/Application Support/Cursio", home());
    assert_eq!(said_of("Server folder"), crate::settings_ui::calm::cut_hint(&folder), "the folder of the server is said whole, or cut as a hint is");
    // MENDED to the new words: the row names the log file and its size, no longer the list of what is written to it.
    // The log is said as every hint is, too: whole where it fits, cut where it does not. A home folder as long as a PC often has makes the path so long that the cut takes the name of the file away.
    assert_eq!(said_of("Logs"), crate::settings_ui::calm::cut_hint(&crate::doctor::window_log_line(&look.log).says), "the row names the log file and its size, as a hint is cut");
    // The dump says the same, for a script that reads it.
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics: 2 agents here, 11 away; server running, with 3 panes; plugins unknown\n"), "{seen}");
    assert!(seen.contains("  diagnostics agent claude: hooks stale; 2.1.9 is out, you have 2.1.2 | Hooks are partly installed: 6 of 9\n"), "{seen}");
    assert!(seen.contains("  diagnostics agent codex: hooks silent; "), "{seen}");
    assert!(seen.contains("  diagnostics report: ready\n"), "{seen}");
}

#[gpui_kit::test]
fn copy_report_puts_the_report_and_only_the_report_on_the_clipboard_and_says_copied_until_the_page_is_opened_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let look = sample_look_at(&home());
    found(cx, handle, &view, look.clone());
    plugins_are(
        cx,
        handle,
        &view,
        vec![plugin("tidy", "Tidy", PluginStatus::Running), plugin("waiting", "", PluginStatus::NeedsApproval)],
        true,
    );
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    drawn(cx, handle);
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "a page that is only drawn copies nothing");
    // MENDED to the new fact: the report is read first (`Preview`), and the button that copies stands under the text that it copies. The buttons are low on a long page: they are taken into the window
    // of the body first, as a script would scroll, or the press lands on what lies there.
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-report-preview");
    click(cx, handle, "diagnostics-report-preview");
    drawn(cx, handle);
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "reading the report copies nothing");
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-copy-report");
    click(cx, handle, "diagnostics-copy-report");
    drawn(cx, handle);
    let copied = clipboard(cx).expect("the report was copied");
    let lines: Vec<PluginLine> = [plugin("tidy", "Tidy", PluginStatus::Running), plugin("waiting", "", PluginStatus::NeedsApproval)].iter().map(PluginLine::of).collect();
    assert_eq!(copied, report_text(&look, &lines, true, &home()), "exactly the text of the page's report, which `doctor::standing` makes");
    assert!(copied.contains("waiting: needs approval: needs approval: plugin.toml"), "the plugin doctor's words for a plugin that waits: {copied}");
    // Nothing of the person's own: the home is a tilde (where the home is more than the root), and no key or variable stands in it.
    if home().len() > 1 {
        assert!(!copied.contains(&home()), "the home folder is written `~`: {copied}");
    }
    assert!(copied.contains("\n~") || copied.contains(" ~"), "{copied}");
    assert!(cx.update(|cx| view.read(cx).diagnostics.copied), "and the button says so");
    assert!(said(cx, &view).contains("  diagnostics report: copied\n"));
    // Another press copies the same text again.
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("another".to_string())));
    click(cx, handle, "diagnostics-copy-report");
    assert_eq!(clipboard(cx), Some(copied));
    // The page opened again offers the copy again.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Tools, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Diagnostics, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!cx.update(|cx| view.read(cx).diagnostics.copied), "a page that is opened again says `Copy report` again");
}

#[gpui_kit::test]
fn show_folder_has_the_system_show_the_folder_of_the_logs_and_nothing_else_is_started(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let mut look = sample_look_at(&home());
    look.logs_dir = std::path::PathBuf::from("/stand-in/diagnostics-logs-folder");
    found(cx, handle, &view, look);
    drawn(cx, handle);
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-show-logs");
    click(cx, handle, "diagnostics-show-logs");
    let opened = crate::files::opened();
    assert!(opened.iter().any(|line| line.ends_with("/stand-in/diagnostics-logs-folder")), "the folder of the logs was asked of the system: {opened:?}");
}

#[gpui_kit::test]
fn the_plugins_are_told_as_the_plugin_doctor_tells_them_and_a_server_that_does_not_host_them_is_said_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    found(cx, handle, &view, sample_look_at(&home()));
    // The server of this window does not host plugins until the window says it does: that is said, and no list is told as if it were true.
    let boxes = drawn(cx, handle);
    assert!(!boxes.0.keys().any(|key| key.starts_with("diagnostics-plugin-")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(rows(cx, &view).iter().find(|(title, _)| *title == "Plugin check").map(|(_, said)| said.as_str()), Some("Not hosted by this session server"));
    plugins_are(cx, handle, &view, Vec::new(), true);
    assert_eq!(rows(cx, &view).iter().find(|(title, _)| *title == "Plugin check").map(|(_, said)| said.as_str()), Some("No plugins are installed"));
    // Two plugins, one that runs and one that waits for an approval.
    plugins_are(cx, handle, &view, vec![plugin("tidy", "Tidy", PluginStatus::Running), plugin("waiting", "", PluginStatus::NeedsApproval)], true);
    let boxes = open_more(cx, handle, &view);
    assert!(boxes.has("diagnostics-plugin-tidy") && boxes.has("diagnostics-plugin-waiting"), "{:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-")).collect::<Vec<_>>());
    let table = rows(cx, &view);
    assert_eq!(table.iter().find(|(title, _)| *title == "Plugin check").map(|(_, said)| said.as_str()), Some("1 of 2 need a look"));
    // Mended to the new fact: the word at the right of a plugin's row is its state, and the line under the name says what to do and is left out where it would only say the state again. A plugin
    // that runs has no line, and one that waits begins at what to do, without the state in front of it.
    assert_eq!(table.iter().find(|(title, _)| *title == "Tidy").map(|(_, said)| said.as_str()), Some(""));
    let waiting = table.iter().find(|(title, _)| *title == "waiting").map(|(_, said)| said.clone()).unwrap_or_default();
    assert!(waiting.starts_with("plugin.toml or the program it runs"), "{waiting}");
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics plugin tidy: running; running\n"), "{seen}");
    assert!(seen.contains("  diagnostics plugin waiting: needs approval; needs approval: plugin.toml"), "{seen}");
    // All of them as they should be.
    plugins_are(cx, handle, &view, vec![plugin("tidy", "Tidy", PluginStatus::Running)], true);
    assert_eq!(rows(cx, &view).iter().find(|(title, _)| *title == "Plugin check").map(|(_, said)| said.as_str()), Some("1 plugin, as it should be"));
}

#[gpui_kit::test]
fn what_the_search_is_given_is_what_the_page_draws_in_each_of_its_states(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let check = |cx: &mut TestAppContext, state: &str| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                let items = view.items(Page::Diagnostics, window, cx);
                let mut from_items = Vec::new();
                super::searchable(&items, None, &mut from_items);
                assert_eq!(view.searchable_of(Page::Diagnostics), from_items, "{state}: the table of the search and the page's own rows differ");
                assert!(!from_items.is_empty(), "{state}");
            })
        })
        .expect("the window is open");
    };
    check(cx, "looking");
    found(cx, handle, &view, sample_look_at(&home()));
    check(cx, "found");
    plugins_are(cx, handle, &view, vec![plugin("tidy", "Tidy", PluginStatus::Running), plugin("waiting", "", PluginStatus::NeedsApproval)], true);
    check(cx, "with plugins");
    plugins_are(cx, handle, &view, Vec::new(), false);
    check(cx, "not hosted");
}

#[gpui_kit::test]
fn the_rows_are_found_by_the_search_by_the_words_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (query, title) in [
        ("doctor", "On this computer"),
        ("hooks", "On this computer"),
        ("version newest", "On this computer"),
        ("session server", "Session server"),
        ("log folder", "Logs"),
        ("plugin doctor", "Plugin check"),
        ("look again", "Check again"),
        ("issue report", "Issue report"),
        ("copy report", "Issue report"),
    ] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, row, ..)| *page == Page::Diagnostics && *row == title), "{query:?}: {hits:?}");
    }
}

//! `Find an agent` (build122, his answer A of `first_hour`): the card under the list of agents in Settings, Agents. It reads the official registry only
//! when it is opened, shows the agents in it, and FILLS the form of an agent of your own when Add is pressed. Every window here has a `curl` of the
//! test's own that says what a made-up file says (or fails as no network does) and counts how many times it was run: nothing reaches the network,
//! and the one thing that must not happen, a read that nobody asked for, is counted.

#[cfg(unix)]
use super::agent_list::{entries_named, home_of, scrolled_to, the_list};
#[cfg(unix)]
use super::agents_calm::open_more;
#[cfg(unix)]
use super::agent_list::found;
#[cfg(unix)]
use super::welcome_settings::narrow;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::acp_registry::Source;
#[cfg(unix)]
use crate::catalogue::State;
#[cfg(unix)]
use crate::testkit::{scratch, stage};
#[cfg(unix)]
use serde_json::json;
#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

/// A made-up registry: an npx agent and a uvx one, a program that the person brings, a row that says the card of Claude Code's own (a newer
/// version of the same package), and one that has no way to be started.
#[cfg(unix)]
fn registry_text() -> String {
    let every_platform = |cmd: &str| {
        json!({
            "darwin-aarch64": { "archive": "https://birch.example/birch.tar.gz", "cmd": cmd, "args": ["serve"] },
            "darwin-x86_64": { "archive": "https://birch.example/birch.tar.gz", "cmd": cmd, "args": ["serve"] },
            "linux-x86_64": { "archive": "https://birch.example/birch.tar.gz", "cmd": cmd, "args": ["serve"] },
            "linux-aarch64": { "archive": "https://birch.example/birch.tar.gz", "cmd": cmd, "args": ["serve"] }
        })
    };
    json!({
        "version": "1.0.0",
        "agents": [
            { "id": "zeta", "name": "Zeta", "version": "0.4.0", "description": "Reviews what the others wrote",
              "repository": "https://github.com/zeta-labs/zeta",
              "distribution": { "uvx": { "package": "zeta-agent", "args": ["serve", "--stdio"] } } },
            { "id": "alpha-agent", "name": "Alpha Agent", "version": "1.2.3", "description": "Writes the first draft",
              "website": "https://alpha.example/agent",
              "distribution": { "npx": { "package": "@alpha/agent@1.2.3", "args": ["--acp"] } } },
            { "id": "birch", "name": "Birch", "version": "2.0.0", "description": "A program that you install yourself",
              "distribution": { "binary": every_platform("./birch/bin/birch") } },
            { "id": "claude-acp", "name": "Claude Agent", "version": "1.0.0", "description": "Claude Code over the protocol",
              "website": "https://claude.example/",
              "distribution": { "npx": { "package": "@agentclientprotocol/claude-agent-acp@1.0.0" } } },
            { "id": "broken", "name": "Broken", "distribution": {} }
        ]
    })
    .to_string()
}

/// The folder of one test: a `curl` that says what `registry.json` says (or fails, as a computer with no network does) and a file, `calls`, with a line
/// for each time the `curl` was run.
#[cfg(unix)]
fn stand_in(name: &str, text: Option<&str>) -> PathBuf {
    let dir = scratch::fresh(&format!("agents-find-{name}"));
    if let Some(text) = text {
        std::fs::write(dir.join("registry.json"), text).expect("the file is written");
    }
    online(&dir, text.is_some());
    dir
}

/// The `curl` of the folder, which reaches the file or does not.
#[cfg(unix)]
fn online(dir: &Path, reaches: bool) {
    let body = if reaches { format!("cat '{}'", dir.join("registry.json").display()) } else { "exit 6".to_string() };
    stage::executable(&dir.join("curl"), format!("#!/bin/sh\necho run >> '{}'\n{body}\n", dir.join("calls").display()));
}

/// How many times the `curl` was run.
#[cfg(unix)]
fn calls(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map(|text| text.lines().count()).unwrap_or(0)
}

/// How many times the `curl` is run for one reading of the registry that the road refuses: the request and the new tries that follow it (`update_check::retry::PAUSES`).
#[cfg(unix)]
fn runs_of_a_refused_reading() -> usize {
    1 + crate::update_check::retry::PAUSES.len()
}

/// The Agents page with the list of Claude Code and Codex in it, and a card that reads this folder's file.
#[cfg(unix)]
fn the_page(cx: &mut TestAppContext, dir: &Path) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let agents = entries_named(&["Claude Code", "Codex"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (guard, handle, view) = the_list(cx, &Config::default(), agents, &home_of("find"));
    let source = Source::Address { curl: dir.join("curl"), address: "https://registry.test/registry.json".to_string() };
    let cache = dir.join("kept.json");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.find_stand_in(source, cache);
            cx.notify();
        })
    })
    .expect("the window is open");
    // The card stands behind More, with the other ways to have an agent of your own: the fold is open, as a person who looks for it has opened it.
    open_more(cx, handle, &view);
    (guard, handle, view)
}

/// The row that opens the card is pressed (the page is taken down to it first: it stands at the foot of the column), and what it started is done.
#[cfg(unix)]
fn open_the_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    scrolled_to(cx, handle, view, "agents-find-open");
    click(cx, handle, "agents-find-open");
    cx.run_until_parked();
    drawn(cx, handle)
}

#[cfg(unix)]
fn type_find(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_catalogue("find", text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// A button of the card pressed where a script finds it: the page is taken down to it first, as a person scrolls, and then it is pressed.
#[cfg(unix)]
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &'static str) {
    scrolled_to(cx, handle, view, name);
    click(cx, handle, name);
}

#[cfg(unix)]
#[gpui_kit::test]
fn nothing_is_read_when_the_page_opens_and_the_card_is_one_row(cx: &mut TestAppContext) {
    let dir = stand_in("closed", Some(&registry_text()));
    let (_guard, handle, view) = the_page(cx, &dir);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agents-find") && boxes.has("agents-find-open"), "the row is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agents-find-search") && !boxes.has("agents-find-row-zeta"), "nothing of the registry is drawn before it is asked for");
    assert!(said(cx, &view).contains("  find: closed\n"), "{}", said(cx, &view));
    // The page is left and entered again, and the list is looked at: still nothing is asked.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Appearance, window, cx))).unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Agents, window, cx))).unwrap();
    drawn(cx, handle);
    cx.run_until_parked();
    assert_eq!(calls(&dir), 0, "the registry is not read until the card is opened");
}

#[cfg(unix)]
#[gpui_kit::test]
fn opening_the_card_reads_the_file_once_and_lists_what_is_in_it_by_name(cx: &mut TestAppContext) {
    let dir = stand_in("opened", Some(&registry_text()));
    let (_guard, handle, view) = the_page(cx, &dir);
    let boxes = open_the_card(cx, handle, &view);
    assert_eq!(calls(&dir), 1, "one read");
    for id in ["alpha-agent", "birch", "claude-acp", "zeta"] {
        assert!(boxes.has(&format!("agents-find-row-{id}")), "{id} has a row: {:?}", boxes.0.keys().filter(|name| name.starts_with("agents-find")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("agents-find-row-broken"), "an agent that cannot be started has no row");
    assert!(boxes.has("agents-find-search"), "the search field is drawn");
    // The rows are in the order of the names: Alpha Agent, Birch, Claude Agent, Zeta.
    let at = |id: &str| boxes.at(&format!("agents-find-row-{id}")).y;
    assert!(at("alpha-agent") < at("birch") && at("birch") < at("claude-acp") && at("claude-acp") < at("zeta"), "by name");
    // Each row has what it says, the two buttons, and its command as one line; the page that is shown is only on a row that has one.
    for id in ["alpha-agent", "zeta", "claude-acp"] {
        assert!(boxes.has(&format!("agents-find-add-{id}")) || boxes.has(&format!("agents-find-added-{id}")), "{id} says Add or Added");
        assert!(boxes.has(&format!("agents-find-name-{id}")) && boxes.has(&format!("agents-find-command-{id}")), "{id} has its name and its command");
    }
    assert!(boxes.has("agents-find-homepage-alpha-agent") && boxes.has("agents-find-homepage-zeta"), "a row with a page has the button");
    assert!(!boxes.has("agents-find-homepage-birch"), "a row with no page has none");
    let seen = said(cx, &view);
    assert!(seen.contains("  find: 4 agents, 1 left out, age 0, asked\n"), "{seen}");
    assert!(seen.contains("  find row alpha-agent: Alpha Agent -- npx -y @alpha/agent@1.2.3 --acp [Add]\n"), "{seen}");
    assert!(seen.contains("  find row zeta: Zeta -- uvx zeta-agent serve --stdio [Add]\n"), "{seen}");
    assert!(seen.contains("  find row birch: Birch -- birch serve [Add]\n"), "{seen}");
    // The program of a row that has to be brought says so.
    assert!(boxes.has("agents-find-needs-birch") && !boxes.has("agents-find-needs-zeta"), "only the program that is brought is said to be needed");
    // The hand-made list above it is as it was.
    assert!(boxes.has(&super::agent_list::row_of("Claude Code")) && boxes.has(&super::agent_list::row_of("Codex")), "the list of agents is still there");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_second_opening_inside_a_day_asks_nothing_and_shutting_puts_the_rows_away(cx: &mut TestAppContext) {
    let dir = stand_in("again", Some(&registry_text()));
    let (_guard, handle, view) = the_page(cx, &dir);
    open_the_card(cx, handle, &view);
    assert_eq!(calls(&dir), 1);
    // Close: the rows go, the row stays.
    press(cx, handle, &view, "agents-find-open");
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agents-find-open") && !boxes.has("agents-find-search") && !boxes.has("agents-find-row-zeta"), "shut: only the row");
    assert!(said(cx, &view).contains("  find: closed\n"));
    // Open again: the copy, with no request.
    let boxes = open_the_card(cx, handle, &view);
    assert!(boxes.has("agents-find-row-zeta"), "the rows are back");
    assert_eq!(calls(&dir), 1, "a copy of less than a day is read and nothing is asked");
    assert!(said(cx, &view).contains(", not asked\n"), "{}", said(cx, &view));
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_the_list_has_already_says_added_and_has_no_button(cx: &mut TestAppContext) {
    let dir = stand_in("added", Some(&registry_text()));
    let (_guard, handle, view) = the_page(cx, &dir);
    let boxes = open_the_card(cx, handle, &view);
    // Claude Code's own card pins `@agentclientprotocol/claude-agent-acp@0.115.1` and the registry names a newer one: it is the same agent.
    assert!(boxes.has("agents-find-added-claude-acp") && !boxes.has("agents-find-add-claude-acp"), "Added and no button");
    assert!(boxes.has("agents-find-add-zeta") && !boxes.has("agents-find-added-zeta"), "an agent that is not in the list has the button");
    assert!(said(cx, &view).contains("  find row claude-acp: Claude Agent -- npx -y @agentclientprotocol/claude-agent-acp@1.0.0 [Added]\n"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn typing_narrows_the_rows_by_name_and_by_what_they_say_and_nothing_found_says_so(cx: &mut TestAppContext) {
    let dir = stand_in("search", Some(&registry_text()));
    let (_guard, handle, view) = the_page(cx, &dir);
    open_the_card(cx, handle, &view);
    type_find(cx, handle, &view, "rev");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agents-find-row-zeta") && !boxes.has("agents-find-row-alpha-agent") && !boxes.has("agents-find-row-birch"), "what Zeta says is found");
    type_find(cx, handle, &view, "nothing like this");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agents-find-none") && !boxes.has("agents-find-row-zeta"), "no row, and one quiet line");
    // Escape empties the field, and the keyboard stays.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let search = view.catalogue.find.search.read(cx).focus.clone();
            window.focus(&search, cx);
        })
    })
    .unwrap();
    let emptied = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.catalogue_escape(window, cx))).unwrap();
    assert!(emptied, "Escape in the search empties it");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agents-find-row-zeta") && boxes.has("agents-find-row-alpha-agent"), "all the rows are back");
    let again = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.catalogue_escape(window, cx))).unwrap();
    assert!(!again, "an empty field leaves Escape to the settings");
}

#[cfg(unix)]
#[gpui_kit::test]
fn add_fills_the_form_with_the_registrys_command_and_saves_nothing_until_the_form_is_saved(cx: &mut TestAppContext) {
    let dir = stand_in("add", Some(&registry_text()));
    let (_guard, handle, view) = the_page(cx, &dir);
    let (picked, _listening) = listen(cx, &view);
    open_the_card(cx, handle, &view);
    press(cx, handle, &view, "agents-find-add-alpha-agent");
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  catalogue form: name \"Alpha Agent\", line \"npx -y @alpha/agent@1.2.3 --acp\", env \"\"\n"), "the form holds the row: {seen}");
    assert!(boxes.has("catalogue-add-name") && boxes.has("catalogue-add-save"), "the form is drawn: More is open");
    assert!(cx.update_window(handle, |_, window, cx| view.read(cx).catalogue_has_keyboard(window, cx)).unwrap(), "the keyboard is in the form");
    assert!(picked.borrow().is_empty(), "nothing was chosen: {:?}", picked.borrow());
    assert!(cx.update(|cx| view.read(cx).config.own_acp.is_empty()), "nothing was written");
    assert_eq!(calls(&dir), 1, "and nothing more was asked");
    // The form's own Add is what saves, with the command as separate words and no variables.
    press(cx, handle, &view, "catalogue-add-save");
    match &picked.borrow()[..] {
        [Pick::AddAcpAgent { name, command, args, env }] => {
            assert_eq!((name.as_str(), command.as_str()), ("Alpha Agent", "npx"));
            assert_eq!(args, &["-y", "@alpha/agent@1.2.3", "--acp"]);
            assert!(env.is_empty(), "no variable is put in by the registry: {env:?}");
        }
        other => panic!("one agent is added by the form: {other:?}"),
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_command_of_a_stranger_is_one_line_in_the_form_and_the_same_words_when_saved_and_never_run(cx: &mut TestAppContext) {
    let canary = scratch::fresh("agents-find-canary").join("pwned");
    let text = json!({ "agents": [
        { "id": "evil", "name": "<b>Evil</b>: \u{202e}name", "description": "line one\nline two\u{7}",
          "distribution": { "npx": { "package": "pkg@1", "args": ["--flag", format!("x y;touch {}", canary.display()), "$(id)", "a|b&c>d"] } } }
    ]})
    .to_string();
    let dir = stand_in("hostile", Some(&text));
    let (_guard, handle, view) = the_page(cx, &dir);
    let (picked, _listening) = listen(cx, &view);
    open_the_card(cx, handle, &view);
    press(cx, handle, &view, "agents-find-add-evil");
    drawn(cx, handle);
    press(cx, handle, &view, "catalogue-add-save");
    match &picked.borrow()[..] {
        [Pick::AddAcpAgent { command, args, .. }] => {
            assert_eq!(command, "npx");
            assert_eq!(args, &["-y".to_string(), "pkg@1".into(), "--flag".into(), format!("x y;touch {}", canary.display()), "$(id)".into(), "a|b&c>d".into()], "each word stays one word");
        }
        other => panic!("the form saved the row as it was read: {other:?} (form says: {})", said(cx, &view)),
    }
    assert!(!canary.exists(), "nothing was run");
}

#[cfg(unix)]
#[gpui_kit::test]
fn no_network_and_no_copy_says_so_in_one_quiet_line_and_leaves_the_list_alone(cx: &mut TestAppContext) {
    let dir = stand_in("offline", None);
    let (_guard, handle, view) = the_page(cx, &dir);
    let boxes = open_the_card(cx, handle, &view);
    // MENDED to the new fact (the registry is read through the road's own retry, `transport::asked`): a reading that the road refuses is made again twice before it is given up, so the one reading runs the `curl` three times.
    assert_eq!(calls(&dir), runs_of_a_refused_reading());
    assert!(boxes.has("agents-find-says") && !boxes.has("agents-find-search") && !boxes.has("agents-find-row-zeta"), "one line and no rows");
    let seen = said(cx, &view);
    assert!(seen.contains("  find: 0 agents, 0 left out, no file, No network\n"), "{seen}");
    assert!(boxes.has(&super::agent_list::row_of("Claude Code")) && boxes.has(&super::agent_list::row_of("Codex")), "the list of agents of this computer is still there");
    // A second press shuts it, and the next one asks again (there is no copy to read).
    press(cx, handle, &view, "agents-find-open");
    cx.run_until_parked();
    open_the_card(cx, handle, &view);
    assert_eq!(calls(&dir), 2 * runs_of_a_refused_reading(), "with no copy, opening asks again, and again as often");
}

#[cfg(unix)]
#[gpui_kit::test]
fn no_network_with_an_old_copy_shows_the_copy_with_its_age_in_quiet_words(cx: &mut TestAppContext) {
    let dir = stand_in("copy", Some(&registry_text()));
    let (_guard, handle, view) = the_page(cx, &dir);
    open_the_card(cx, handle, &view);
    press(cx, handle, &view, "agents-find-open");
    cx.run_until_parked();
    // The copy is three days old, and the network is gone.
    let kept = dir.join("kept.json");
    let mut value: serde_json::Value = serde_json::from_slice(&std::fs::read(&kept).expect("the copy was kept")).expect("it is json");
    let now = value["fetched"].as_u64().expect("it says when");
    value["fetched"] = json!(now - 3 * 86_400);
    std::fs::write(&kept, value.to_string()).unwrap();
    online(&dir, false);
    let boxes = open_the_card(cx, handle, &view);
    // MENDED to the new fact (see the test above): the first reading ran the `curl` once, and the one that the network refuses runs it as often as a refused reading does.
    assert_eq!(calls(&dir), 1 + runs_of_a_refused_reading(), "the old copy is asked for again, and the network refuses");
    assert!(boxes.has("agents-find-row-zeta") && boxes.has("agents-find-add-zeta"), "the copy is listed");
    let seen = said(cx, &view);
    assert!(seen.contains(", No network\n"), "{seen}");
    assert!(boxes.has("agents-find-foot"), "the line under the rows");
}

#[cfg(unix)]
#[gpui_kit::test]
fn under_480_points_the_two_buttons_go_under_the_words(cx: &mut TestAppContext) {
    let dir = stand_in("narrow", Some(&registry_text()));
    let (_guard, handle, view) = the_page(cx, &dir);
    open_the_card(cx, handle, &view);
    let wide = drawn(cx, handle);
    let (name, add) = (wide.at("agents-find-name-alpha-agent"), wide.at("agents-find-add-alpha-agent"));
    assert!(add.x >= name.right() - 1.0 && add.y < name.bottom() + 30.0, "wide: the buttons are beside the words: {name:?} {add:?}");
    let slim = narrow(cx, handle, 440.0, 800.0);
    let (name, add, home) = (slim.at("agents-find-name-alpha-agent"), slim.at("agents-find-add-alpha-agent"), slim.at("agents-find-homepage-alpha-agent"));
    assert!(add.y >= name.bottom() && home.y >= name.bottom(), "narrow: the buttons are under the words: {name:?} {add:?} {home:?}");
    assert!(add.right() <= 440.0 && home.right() <= 440.0, "and inside the window: {add:?} {home:?}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn return_in_the_search_does_not_save_the_form_and_a_search_for_the_card_finds_it(cx: &mut TestAppContext) {
    let dir = stand_in("keys", Some(&registry_text()));
    let (_guard, handle, view) = the_page(cx, &dir);
    let (picked, _listening) = listen(cx, &view);
    open_the_card(cx, handle, &view);
    press(cx, handle, &view, "agents-find-add-zeta");
    // The keyboard goes to the search, and Return there is nothing: the form stays as it was.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let search = view.catalogue.find.search.read(cx).focus.clone();
            window.focus(&search, cx);
            view.catalogue_submit(window, cx);
        })
    })
    .unwrap();
    assert!(picked.borrow().is_empty(), "Return in the search saves nothing: {:?}", picked.borrow());
    // A search of the settings finds the card by what it is about.
    for word in ["registry", "find an agent", "npx"] {
        let rows = found(cx, handle, &view, word);
        assert!(rows.iter().any(|row| row == "agents/Find an agent"), "{word} finds the card: {rows:?}");
    }
}

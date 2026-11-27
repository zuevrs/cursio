//! Settings, Computers: the block `SSH agent` (his A1065: b3513 the choice of where ssh finds its keys; the rows under it come with the items that follow). It stands with no computer in the list too
//! (`computers_empty.rs`; it stood once the list had one, as the switch `Only online` still does); the choice is `System`, `On this Mac` (a Mac's only) and `Custom`, and a press on a word picks it.

use super::keyboard_page::touch;
use super::*;
use crate::ssh_agent::Choice;

/// One computer in the list: what the block waits for.
fn with_a_computer() -> Config {
    Config { machines: vec![config::MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }], ..Config::default() }
}

/// What the search of Settings finds for `query` on the Computers page.
fn found(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, query: &str) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // The field keeps what was typed before: each query is typed into an empty one.
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(query, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.iter().filter(|(page, ..)| *page == Page::Computers).map(|(_, title, ..)| *title).collect())
}

// MENDED to the new fact (`computers_empty.rs`): the block stands with no computer too, and the switch `Only online` is what waits for the first one.
#[gpui_kit::test]
fn the_block_stands_with_no_computer_and_with_one_and_the_switch_only_online_waits_for_the_first(cx: &mut TestAppContext) {
    {
        let (_guard, handle, _view) = settings_window(cx, Page::Computers, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("ssh-agent-card") && !boxes.has("computers-only-online"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    // The lock of the windows is let go before the next window is opened: a test that held both would wait for itself.
    let (_guard, handle, _view) = settings_window(cx, Page::Computers, &with_a_computer());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("ssh-agent-card") && boxes.has("computers-only-online"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_search_finds_the_block_by_what_it_is_about_with_a_computer_and_without_one(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &with_a_computer());
        for query in ["ssh agent", "keychain", "address", "ssh-add"] {
            assert!(found(cx, handle, &view, query).contains(&"SSH agent"), "{query:?} finds the block");
        }
    }
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    assert!(found(cx, handle, &view, "ssh agent").contains(&"SSH agent"), "the page has the block with no computer, and the search has it for the page");
}

#[gpui_kit::test]
fn the_choice_is_system_on_this_mac_and_custom_where_this_is_a_mac_and_a_press_on_a_word_picks_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &with_a_computer());
    let (picks, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("ssh-agent-system") && boxes.has("ssh-agent-custom"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(boxes.has("ssh-agent-on-this-mac"), cfg!(target_os = "macos"), "the agent that a Mac runs is a Mac's: no other computer has the word");
    touch(cx, handle, &view, "ssh-agent-custom");
    assert_eq!(*picks.borrow(), [Pick::SshAgent(Choice::Custom)]);
    touch(cx, handle, &view, "ssh-agent-system");
    assert_eq!(picks.borrow().last(), Some(&Pick::SshAgent(Choice::System)));
    #[cfg(target_os = "macos")]
    {
        touch(cx, handle, &view, "ssh-agent-on-this-mac");
        assert_eq!(picks.borrow().last(), Some(&Pick::SshAgent(Choice::Mac)));
    }
}

/// The settings with the choice `Custom` and this path in the file.
fn custom(path: &str) -> Config {
    Config { ssh_agent: Choice::Custom, ssh_agent_path: path.to_string(), ..with_a_computer() }
}

fn type_path(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_ssh_path(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// The line of the dump that says what the block holds, as a script reads it.
fn line(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find(|line| line.trim_start().starts_with("ssh agent:")).unwrap_or_default().trim().to_string()
}

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) {
    cx.update_window(handle, move |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
}

fn in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).computers.agent.path.read(cx).focus.is_focused(window)).expect("the window is open")
}

#[gpui_kit::test]
fn the_field_for_the_socket_is_there_under_custom_only_with_its_button_and_starts_with_what_the_file_says(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = settings_window(cx, Page::Computers, &with_a_computer());
        assert!(!drawn(cx, handle).has("ssh-agent-path"), "the system's agent has no path to type");
        assert!(line(cx, &view).starts_with("ssh agent: system path None place None"), "{}", line(cx, &view));
    }
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &custom("~/.ssh/agent.sock"));
    touch(cx, handle, &view, "ssh-agent-path");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("ssh-agent-path") && boxes.has("ssh-agent-use") && boxes.has("ssh-agent-path-note"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let typed = cx.update(|cx| view.read(cx).computers.agent.path.read(cx).text().to_string());
    assert_eq!(typed, "~/.ssh/agent.sock", "the field starts with what the file says");
}

#[gpui_kit::test]
fn what_is_at_the_typed_path_is_said_as_it_is_typed(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join(format!("cursio-agent-note-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let plain = folder.join("plain.txt");
    std::fs::write(&plain, "x").expect("a file");
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &custom(""));
    assert!(line(cx, &view).contains("place Some(Blank)"), "nothing is typed, and nothing is said against it: {}", line(cx, &view));
    type_path(cx, handle, &view, &folder.join("none.sock").display().to_string());
    assert!(line(cx, &view).contains("place Some(Nothing)"), "{}", line(cx, &view));
    type_path(cx, handle, &view, &plain.display().to_string());
    assert!(line(cx, &view).contains("place Some(NotASocket)"), "{}", line(cx, &view));
    #[cfg(unix)]
    {
        let socket = folder.join("a.sock");
        let _listener = std::os::unix::net::UnixListener::bind(&socket).expect("a socket");
        type_path(cx, handle, &view, &socket.display().to_string());
        assert!(line(cx, &view).contains("place Some(Socket)"), "a socket is what an agent listens on: {}", line(cx, &view));
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn use_picks_the_typed_path_trimmed_return_does_the_same_and_escape_leaves_the_field_and_keeps_the_settings(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &custom(""));
    let (picks, _listening) = listen(cx, &view);
    let closes = Rc::new(RefCell::new(0usize));
    let counted = closes.clone();
    let _closing = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                *counted.borrow_mut() += 1;
            }
        })
    });
    type_path(cx, handle, &view, "  /run/me/agent.sock  ");
    touch(cx, handle, &view, "ssh-agent-use");
    assert_eq!(*picks.borrow(), [Pick::SshAgentPath("/run/me/agent.sock".to_string())]);
    // Return, with the keyboard in the field.
    type_path(cx, handle, &view, "/run/other.sock");
    touch(cx, handle, &view, "ssh-agent-path");
    assert!(in_the_field(cx, handle, &view));
    key(cx, handle, "enter");
    assert_eq!(picks.borrow().last(), Some(&Pick::SshAgentPath("/run/other.sock".to_string())));
    assert_eq!(picks.borrow().len(), 2);
    // A slash is a letter to type, and not the way to the search; Escape leaves the field with what was typed, and the settings stay.
    type_path(cx, handle, &view, "/run/third.sock");
    touch(cx, handle, &view, "ssh-agent-path");
    key(cx, handle, "/");
    let in_search = cx.update_window(handle, |_, window, cx| view.read(cx).search.read(cx).focus.is_focused(window)).expect("the window is open");
    assert!(!in_search && in_the_field(cx, handle, &view), "the slash did not take the keyboard to the search");
    key(cx, handle, "escape");
    assert!(!in_the_field(cx, handle, &view), "Escape leaves the field");
    assert_eq!(*closes.borrow(), 0, "and the settings stay");
    assert_eq!(picks.borrow().len(), 2, "Escape picks nothing");
    let typed = cx.update(|cx| view.read(cx).computers.agent.path.read(cx).text().to_string());
    assert!(typed.starts_with("/run/third.sock"), "what was typed stays in the field: {typed:?}");
}

use crate::ssh_agent::{Standing, say_in_test};

/// The settings are told what the file says now, as the shell does after it has saved a pick.
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn go(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_agent_is_asked_when_the_page_opens_and_what_it_says_is_a_line_with_a_button_that_asks_again(cx: &mut TestAppContext) {
    say_in_test(Standing::Keys(2), &[]);
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &with_a_computer());
    assert!(line(cx, &view).contains("standing Some(Keys(2)) asking false"), "{}", line(cx, &view));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("ssh-agent-status") && boxes.has("ssh-agent-check"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The button asks again and the line says what the agent says now.
    say_in_test(Standing::NoKeys, &[]);
    touch(cx, handle, &view, "ssh-agent-check");
    assert!(line(cx, &view).contains("standing Some(NoKeys) asking false"), "{}", line(cx, &view));
    say_in_test(Standing::NotRunning, &[]);
    touch(cx, handle, &view, "ssh-agent-check");
    assert!(line(cx, &view).contains("standing Some(NotRunning) asking false"), "{}", line(cx, &view));
}

#[gpui_kit::test]
fn what_was_said_stays_while_the_page_is_open_and_is_asked_again_when_it_is_opened_again(cx: &mut TestAppContext) {
    say_in_test(Standing::Keys(1), &[]);
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &with_a_computer());
    assert!(line(cx, &view).contains("standing Some(Keys(1))"), "{}", line(cx, &view));
    // The agent changes its mind; the page, left alone, does not ask: a program is not started for each frame.
    say_in_test(Standing::NotRunning, &[]);
    drawn(cx, handle);
    drawn(cx, handle);
    assert!(line(cx, &view).contains("standing Some(Keys(1))"), "{}", line(cx, &view));
    // Away, what was said is forgotten; back, the agent is asked again.
    go(cx, handle, &view, Page::Terminal);
    assert!(line(cx, &view).contains("standing None"), "{}", line(cx, &view));
    go(cx, handle, &view, Page::Computers);
    assert!(line(cx, &view).contains("standing Some(NotRunning)"), "{}", line(cx, &view));
}

#[gpui_kit::test]
fn a_change_of_the_choice_or_of_the_path_asks_again_and_a_change_of_something_else_does_not(cx: &mut TestAppContext) {
    let base = custom("/run/a.sock");
    say_in_test(Standing::Keys(2), &[]);
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &base);
    say_in_test(Standing::NoKeys, &[]);
    show(cx, handle, &view, &Config { this_mac_name: "Studio".into(), ..base.clone() });
    assert!(line(cx, &view).contains("standing Some(Keys(2))"), "an unrelated setting is no reason to ask: {}", line(cx, &view));
    show(cx, handle, &view, &Config { ssh_agent_path: "/run/b.sock".into(), ..base.clone() });
    assert!(line(cx, &view).contains("standing Some(NoKeys)"), "another path asks again: {}", line(cx, &view));
    say_in_test(Standing::NotRunning, &[]);
    show(cx, handle, &view, &Config { ssh_agent: Choice::System, ..base.clone() });
    assert!(line(cx, &view).contains("standing Some(NotRunning)"), "another choice asks again: {}", line(cx, &view));
}

#[gpui_kit::test]
fn a_change_made_while_the_page_is_away_is_not_asked_about_until_the_page_is_open(cx: &mut TestAppContext) {
    say_in_test(Standing::Keys(2), &[]);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &with_a_computer());
    assert!(line(cx, &view).contains("standing None asking false"), "the page was never open, so nothing was asked: {}", line(cx, &view));
    show(cx, handle, &view, &Config { ssh_agent: Choice::Custom, ..with_a_computer() });
    assert!(line(cx, &view).contains("standing None asking false"), "{}", line(cx, &view));
    go(cx, handle, &view, Page::Computers);
    assert!(line(cx, &view).contains("standing Some(Keys(2))"), "{}", line(cx, &view));
}

// MENDED to the new fact (`computers_empty.rs`): a page with no computer has the block, so it asks the agent once and says what it answered, as a page with one does.
#[gpui_kit::test]
fn a_page_with_no_computer_asks_the_agent_once_and_has_its_line_too(cx: &mut TestAppContext) {
    say_in_test(Standing::Keys(2), &[]);
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    assert!(line(cx, &view).contains("standing Some(Keys(2)) asking false"), "{}", line(cx, &view));
    assert!(drawn(cx, handle).has("ssh-agent-status"));
}

use super::super::ssh_agent_block::identity_words;

#[gpui_kit::test]
fn a_note_stands_for_the_computers_whose_ssh_configuration_names_an_agent_and_goes_when_none_does(cx: &mut TestAppContext) {
    say_in_test(Standing::Keys(1), &["devbox"]);
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &with_a_computer());
    assert!(line(cx, &view).contains("named [\"devbox\"]"), "{}", line(cx, &view));
    assert!(drawn(cx, handle).has("ssh-agent-note"), "the choice does not reach that computer, and the page says so");
    say_in_test(Standing::Keys(1), &[]);
    touch(cx, handle, &view, "ssh-agent-check");
    assert!(line(cx, &view).contains("named []"), "{}", line(cx, &view));
    assert!(!drawn(cx, handle).has("ssh-agent-note"), "no computer names one: no note");
}

#[test]
fn the_note_counts_the_computers_and_is_none_for_none() {
    assert!(identity_words(0).is_none());
    assert!(identity_words(1).is_some_and(|words| words.contains('1')));
    assert!(identity_words(3).is_some_and(|words| words.contains('3')));
}

#[gpui_kit::test]
fn the_button_opens_the_file_of_ssh_through_the_one_door(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &with_a_computer());
    assert!(drawn(cx, handle).has("ssh-config-open"));
    let before = crate::ssh_agent::opened_in_test();
    touch(cx, handle, &view, "ssh-config-open");
    assert_eq!(crate::ssh_agent::opened_in_test(), before + 1, "one press, one opening");
}

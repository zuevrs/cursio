//! The frame `Allowed` of the page of one agent (`agent_page/allowed.rs`): what its own rules let it do without asking, from the agent's own settings file where the card holds the place, and what
//! Cursio was told to allow for the Thread in front, each of which can be forgotten. It only reads: the files of the home that the test made are the same after every press, and a rule that
//! cannot be read says `Not read yet` and where the agent lists it, never an empty list. The home is a throwaway one (`agent_sheet::test_home`): no test reads the home of whoever runs it.

use super::accounts_page::listen_for_tabs;
use super::agent_list::scrolled_to;
use super::agent_page::{pick_open, the_page_at};
use super::welcome_settings::narrow;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::vendors::VendorId;

/// The lines that the page says of what is allowed, as a script reads them.
fn allowed_said(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<String> {
    said(cx, view).lines().filter(|line| line.trim_start().starts_with("allowed ")).map(|line| line.trim().to_string()).collect()
}

fn page_of(cx: &mut TestAppContext, home: &TestHome, key: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, Drawn) {
    let (guard, handle, view) = the_page_at(cx, home.home(), &[], Config::default());
    narrow(cx, handle, 1000.0, 900.0);
    // What an agent may do without asking is behind the fold of its page, More: the page is taken with it open.
    let boxes = pick_open(cx, handle, &view, key);
    (guard, handle, view, boxes)
}

#[gpui_kit::test]
fn the_page_of_an_agent_whose_card_holds_its_rules_says_what_its_file_allows_with_its_own_screen_to_change_them_and_the_file_opens_in_the_group_files(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("allowed-claude");
    let before = home.snapshot();
    let (_guard, handle, view, boxes) = page_of(cx, &home, "claude");
    assert!(boxes.has("agent-page-frame-allowed") && boxes.has("agent-page-allowed-own"), "{:?}", boxes.0.keys().filter(|name| name.contains("allowed")).collect::<Vec<_>>());
    // Mended to the new fact: the rules are in the settings file, and the group `Files` opens that file, so the row of the rules has the agent's own screen and no second `Open file`.
    assert!(boxes.has("agent-page-allowed-manage") && !boxes.has("agent-page-allowed-open-file") && boxes.has("agent-page-open-file"));
    let lines = allowed_said(cx, &view);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("allowed own: "), "the file's rules as the card counts them, and no rule's own words: {lines:?}");
    assert!(lines[0].ends_with("| screen /permissions"), "the agent's own screen is the one that changes them: {lines:?}");
    // Mended to the new fact: the rules are listed one by one in the fold `The rules, one by one` (`agent_page_rules.rs`), which a person opens; shut, as it is when the page opens, none of their words is on the page.
    assert!(!said(cx, &view).contains("Bash(ls"), "what a rule says is behind the fold that is shut");
    // `Manage with WORD` starts the agent in a new tab, typed and not run; `Open file` asks the Mac for the settings file as text.
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    // The frame stands at the foot of the page: a press needs it taken into the window, as a person scrolls.
    scrolled_to(cx, handle, &view, "agent-page-allowed-manage");
    click(cx, handle, "agent-page-allowed-manage");
    assert_eq!(*tabs.borrow(), [("claude".to_string(), false)], "the agent's own program is typed in a new tab, for the person to start");
    scrolled_to(cx, handle, &view, "agent-page-open-file");
    click(cx, handle, "agent-page-open-file");
    assert_eq!(home.snapshot(), before, "nothing of the agent's files was written, made or taken away");
}

#[gpui_kit::test]
fn an_agent_whose_card_holds_no_place_for_its_rules_says_not_read_yet_and_where_its_own_screen_lists_them(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("allowed-gemini");
    let (_guard, handle, view, boxes) = page_of(cx, &home, "gemini");
    assert!(boxes.has("agent-page-allowed-own") && boxes.has("agent-page-allowed-manage"));
    assert!(!boxes.has("agent-page-allowed-open-file"), "no file holds them that Cursio knows");
    let lines = allowed_said(cx, &view);
    assert!(lines.len() == 1 && lines[0].starts_with("allowed own: Not read yet | ") && lines[0].ends_with("| screen /policies"), "a list that is not read is not an empty list: {lines:?}");
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    scrolled_to(cx, handle, &view, "agent-page-allowed-manage");
    click(cx, handle, "agent-page-allowed-manage");
    assert_eq!(*tabs.borrow(), [("gemini".to_string(), false)]);
}

#[gpui_kit::test]
fn an_agent_that_answers_a_word_of_its_own_in_a_thread_says_it_and_has_no_link_to_a_screen(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("allowed-omp");
    let (_guard, _handle, view, boxes) = page_of(cx, &home, "omp");
    assert!(boxes.has("agent-page-allowed-own") && !boxes.has("agent-page-allowed-manage"), "a Thread of omp answers the word as words: nothing to leave for");
    let lines = allowed_said(cx, &view);
    assert!(lines.len() == 1 && lines[0].starts_with("allowed own: Not read yet | ") && lines[0].contains("/forget-approvals") && !lines[0].contains("screen"), "{lines:?}");
}

#[gpui_kit::test]
fn an_agent_that_nothing_is_known_of_has_no_frame_at_all(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("allowed-nothing");
    let (_guard, _handle, view, boxes) = page_of(cx, &home, "droid");
    assert!(!boxes.has("agent-page-frame-allowed"), "no rules are known of it, and no empty frame stands for them: {:?}", boxes.0.keys().filter(|name| name.contains("allowed")).collect::<Vec<_>>());
    assert!(allowed_said(cx, &view).is_empty());
}

#[gpui_kit::test]
fn what_cursio_was_told_to_allow_for_the_thread_in_front_is_listed_with_a_forget_for_each_and_a_press_asks_the_thread_for_the_event(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("allowed-cursio");
    let (_guard, handle, view, _boxes) = page_of(cx, &home, "claude");
    let told = vec![("execute:cargo test".to_string(), "`cargo test`".to_string()), ("read".to_string(), "reads".to_string())];
    cx.update(|cx| view.update(cx, |view, cx| view.agent_page_allowed(Some((VendorId::Claude, told)), cx)));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-allowed-cursio") && boxes.has("agent-page-allowed-read-forget") && boxes.has("agent-page-allowed-execute-cargo-test-forget"), "{:?}", boxes.0.keys().filter(|name| name.contains("allowed")).collect::<Vec<_>>());
    let lines = allowed_said(cx, &view);
    assert!(lines.contains(&"allowed thread: read | reads".to_string()) && lines.contains(&"allowed thread: execute:cargo test | `cargo test`".to_string()), "{lines:?}");

    // `Forget` tells the window which kind, and the line is gone at once; the other stays.
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let listening = {
        let heard = heard.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
                if let SettingsEvent::ForgetAllowed(key) = event {
                    heard.borrow_mut().push(key.clone());
                }
            })
        })
    };
    scrolled_to(cx, handle, &view, "agent-page-allowed-read-forget");
    click(cx, handle, "agent-page-allowed-read-forget");
    assert_eq!(*heard.borrow(), ["read"]);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agent-page-allowed-read-forget") && boxes.has("agent-page-allowed-execute-cargo-test-forget"));
    drop(listening);
}

#[gpui_kit::test]
fn what_a_thread_of_another_agent_allowed_is_not_listed_on_this_agents_page(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("allowed-other-agent");
    let (_guard, handle, view, _boxes) = page_of(cx, &home, "claude");
    cx.update(|cx| view.update(cx, |view, cx| view.agent_page_allowed(Some((VendorId::Codex, vec![("read".to_string(), "reads".to_string())])), cx)));
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agent-page-allowed-cursio") && !boxes.has("agent-page-allowed-read-forget"), "a Thread of Codex was told that, not this one");
}

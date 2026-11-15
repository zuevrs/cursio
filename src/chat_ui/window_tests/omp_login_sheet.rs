//! The window of the providers that omp can sign in to over the Thread (`chat_ui::omp_sheets::login`): how it opens (typed `/login`), what it lists, and what a pick tells
//! omp. No agent runs: what omp says of its providers is told to the Thread's log as the program tells it, and the Thread says it is omp.

use super::*;
use crate::chat::LoginProvider;
use std::time::Duration;

/// What the window says when omp does not answer: the test holds the words.
const NO_ANSWER: &str = "omp has not answered. If a sign-in is still waiting for its browser, omp answers when it ends.";
const WHAT_IT_DOES: &str = "Pick a provider: its page opens in your browser, and a code that omp asks for comes as a question in the Thread.";

/// The Thread of `who`, ready, in the folder `/w`.
fn login_thread(cx: &mut TestAppContext, who: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) };
    let (guard, handle, terminal, view) = slash_window(cx, vec![hello]);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

fn provider(id: &str, name: &str, available: bool, authenticated: bool) -> LoginProvider {
    LoginProvider { id: id.into(), name: name.into(), available, authenticated }
}

/// What omp lists: one signed in already, one to sign in to, one that it lists as not available.
fn the_providers() -> Vec<LoginProvider> {
    vec![
        provider("anthropic", "Anthropic (Claude Pro/Max)", true, true),
        provider("github-copilot", "GitHub Copilot", true, false),
        provider("cloudflare", "Cloudflare", false, false),
    ]
}

/// omp tells the Thread's log the providers, or why it could not, as the program does.
fn omp_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, providers: Vec<LoginProvider>, error: Option<&str>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::LoginProviders { providers, error: error.map(str::to_string) }], cx);
            // The pane says so when output has come in, as `Room::hears` does.
            cx.notify();
        })
    });
    cx.run_until_parked();
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| write_and_send(view, text, window, cx)).unwrap();
    cx.run_until_parked();
}

fn report(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_report(cx).expect("the window is open")
    })
    .unwrap()
}

fn is_shut(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_report(cx).is_none()).unwrap()
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn typed_login_opens_the_window_asks_omp_for_the_providers_and_lists_them_with_what_omp_says_of_each(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = login_thread(cx, "omp");
    forget_told();
    typed(cx, handle, &view, "/login");
    let opened = report(cx, handle, &view);
    assert!(opened.starts_with("picker omp-login: Sign in | reading"), "{opened}");
    assert_eq!(said_so(), [chat::Input::ReadLoginProviders], "omp is asked for the providers, and no word of the command goes to the model: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as for any command that was run")).unwrap();
    omp_says(cx, &terminal, the_providers(), None);
    let listed = report(cx, handle, &view);
    assert!(listed.contains("| ready |") && listed.contains("| 3 providers |") && listed.contains("buttons [Close, Sign in]"), "{listed}");
    assert!(listed.contains(&format!("note \"{WHAT_IT_DOES}\"")), "{listed}");
    let rows = cx.update(|cx| view.read(cx).picker_sheet_rows(cx));
    let expected: Vec<(usize, bool, Vec<String>, String)> = vec![
        (0, false, vec!["signed in".into()], "Anthropic (Claude Pro/Max)".into()),
        (0, false, vec![], "GitHub Copilot".into()),
        (0, true, vec!["not available".into()], "Cloudflare".into()),
    ];
    assert_eq!(rows, expected, "omp's own flags are the badges, and a provider that it lists as not available is quiet");
}

#[gpui_kit::test]
fn words_after_the_command_go_into_the_search(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = login_thread(cx, "omp");
    typed(cx, handle, &view, "/login copilot");
    omp_says(cx, &terminal, the_providers(), None);
    let said = report(cx, handle, &view);
    assert!(said.contains("search \"copilot\"") && said.contains("rows [GitHub Copilot]"), "{said}");
}

#[gpui_kit::test]
fn a_pick_closes_the_window_and_tells_omp_to_sign_in_to_that_provider_with_the_name_of_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = login_thread(cx, "omp");
    typed(cx, handle, &view, "/login");
    omp_says(cx, &terminal, the_providers(), None);
    press(cx, handle, "down");
    assert!(report(cx, handle, &view).contains("lit GitHub Copilot"));
    forget_told();
    press(cx, handle, "enter");
    assert!(is_shut(cx, handle, &view), "the window goes away: what comes next is said in the Thread");
    assert_eq!(said_so(), [chat::Input::SignIn { provider: "github-copilot".into(), name: "GitHub Copilot".into() }], "{:?}", said_so());
}

#[gpui_kit::test]
fn a_provider_that_is_signed_in_already_is_signed_in_to_again_when_it_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = login_thread(cx, "omp");
    typed(cx, handle, &view, "/login");
    omp_says(cx, &terminal, the_providers(), None);
    forget_told();
    press(cx, handle, "enter");
    assert!(is_shut(cx, handle, &view));
    assert_eq!(said_so(), [chat::Input::SignIn { provider: "anthropic".into(), name: "Anthropic (Claude Pro/Max)".into() }]);
}

#[gpui_kit::test]
fn a_provider_that_omp_lists_as_not_available_is_asked_all_the_same_and_omp_says_what_it_answers(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = login_thread(cx, "omp");
    typed(cx, handle, &view, "/login");
    omp_says(cx, &terminal, the_providers(), None);
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert!(report(cx, handle, &view).contains("lit Cloudflare"));
    forget_told();
    press(cx, handle, "enter");
    assert_eq!(said_so(), [chat::Input::SignIn { provider: "cloudflare".into(), name: "Cloudflare".into() }], "the refusal, if there is one, is omp's and is a note of the Thread");
}

#[gpui_kit::test]
fn an_omp_that_could_not_list_its_providers_says_why_in_the_place_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = login_thread(cx, "omp");
    typed(cx, handle, &view, "/login");
    omp_says(cx, &terminal, Vec::new(), Some("Unknown command: get_login_providers"));
    let said = report(cx, handle, &view);
    assert!(said.contains("failed: omp could not list its providers: Unknown command: get_login_providers"), "{said}");
}

#[gpui_kit::test]
fn an_omp_that_does_not_answer_is_told_in_words_after_the_wait_and_a_list_that_comes_later_takes_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = login_thread(cx, "omp");
    typed(cx, handle, &view, "/login");
    assert!(report(cx, handle, &view).contains("| reading |"));
    cx.executor().advance_clock(Duration::from_secs(9));
    cx.run_until_parked();
    let said = report(cx, handle, &view);
    assert!(said.contains(&format!("failed: {NO_ANSWER}")), "{said}");
    omp_says(cx, &terminal, the_providers(), None);
    let later = report(cx, handle, &view);
    assert!(later.contains("| ready |") && later.contains("rows [Anthropic (Claude Pro/Max) | GitHub Copilot | Cloudflare]"), "{later}");
}

#[gpui_kit::test]
fn a_list_that_was_told_before_the_window_opened_is_not_the_windows_and_is_asked_for_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = login_thread(cx, "omp");
    omp_says(cx, &terminal, vec![provider("old-one", "Old One", true, false)], None);
    typed(cx, handle, &view, "/login");
    let opened = report(cx, handle, &view);
    assert!(opened.contains("| reading |") && !opened.contains("Old One"), "what an earlier reading said is not shown as the answer: {opened}");
    omp_says(cx, &terminal, the_providers(), None);
    assert!(report(cx, handle, &view).contains("rows [Anthropic (Claude Pro/Max) | GitHub Copilot | Cloudflare]"));
}

#[gpui_kit::test]
fn a_thread_of_another_agent_has_no_window_of_providers_and_asks_nothing_of_omp(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = login_thread(cx, "claude");
    forget_told();
    typed(cx, handle, &view, "/login");
    assert!(is_shut(cx, handle, &view));
    assert!(!said_so().contains(&chat::Input::ReadLoginProviders), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_on_another_computer_is_not_signed_in_from_here(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = login_thread(cx, "omp");
    view.update(cx, |view, _| view.local = false);
    forget_told();
    typed(cx, handle, &view, "/login");
    assert!(is_shut(cx, handle, &view), "no window: its page would open on this computer, and omp runs on the other");
    assert!(said_so().is_empty(), "{:?}", said_so());
}

/// The page of a sign-in, as omp opens it for a provider that signs in by a code.
const PAGE: &str = "https://github.com/login/device";

/// The Thread's log is told that a page is to be opened, as the engine tells it (`Event::OpenUrl`), and the window has a frame to say it in.
fn page_told(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, url: &str) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::OpenUrl { url: url.into() }], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

#[gpui_kit::test]
fn a_page_that_is_told_while_the_window_is_there_is_opened_in_the_browser_and_only_that_page(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = login_thread(cx, "omp");
    assert_eq!(cx.opened_url(), None, "nothing is opened by the window coming");
    page_told(cx, handle, &terminal, PAGE);
    assert_eq!(cx.opened_url().as_deref(), Some(PAGE), "the page of the sign-in, and nothing else");
    // A frame that comes later opens it no more, so a second page is the next thing the browser is given.
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    page_told(cx, handle, &terminal, "https://claude.ai/oauth/authorize?code=true");
    assert_eq!(cx.opened_url().as_deref(), Some("https://claude.ai/oauth/authorize?code=true"));
}

#[gpui_kit::test]
fn an_address_that_the_door_of_the_thread_does_not_know_is_not_opened_even_if_the_log_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = login_thread(cx, "omp");
    page_told(cx, handle, &terminal, "shortcuts://run-shortcut?name=x");
    assert_eq!(cx.opened_url(), None, "the window opens the kinds of address that every link of the Thread may open, and no other");
}

#[gpui_kit::test]
fn a_page_that_was_told_before_the_window_was_made_is_not_opened_by_a_window_that_only_catches_up(cx: &mut TestAppContext) {
    let hello = Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) };
    let (_guard, handle, _terminal, _view) = slash_window(cx, vec![hello, Event::OpenUrl { url: PAGE.into() }]);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    assert_eq!(cx.opened_url(), None, "a link is opened by the window that was there when it was told");
}

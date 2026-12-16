//! The browser's card on the Tools page's second tab (build259): how the browser stands on this computer in ONE sentence, the buttons that state can use
//! and none where nothing can be done, where the row stands on the page (the first row of the card, which is on the page whatever the browser says: it was behind `More` while the
//! browser worked, until b3783), what each button does, and that the search finds the card by what a person would type. Nothing is started and nothing is
//! opened: the standing is said by the test, `Test` answers what the test says, and the address of `Install Chrome` is only heard.

use super::tools_calm::{browser_window, press_on};
use super::*;
use crate::browser::Standing;
use std::path::Path;

const CHROME: &str = "/stand-in/Google Chrome.app/Contents/MacOS/Google Chrome";
/// The app of `CHROME` as the card says it: its place is put together from the parts of the path up to the one that ends in `.app`, and a Windows puts the parts
/// together with `\` (the root too).
const APP: &str = if cfg!(windows) { r"\stand-in\Google Chrome.app" } else { "/stand-in/Google Chrome.app" };

fn ready() -> Standing {
    Standing::Ready { name: "Google Chrome".to_string(), path: CHROME.into() }
}

/// The browser stands as `standing` says, and the card looks again, as it does when the settings are shown after a choice was written.
fn stands(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, standing: Standing) {
    browser_card::set_test_browsers(Some((Vec::new(), standing)));
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.look_at_browser(cx))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_card_says_how_the_browser_stands_in_one_sentence_and_offers_what_that_state_can_use(cx: &mut TestAppContext) {
    let (_guard, handle, view) = browser_window(cx, &Config::default());
    let more = "Choose a browser\u{2026}";
    for (standing, says, buttons) in [
        (ready(), format!("Google Chrome is used: {APP}"), format!("{more}, Test")),
        (Standing::NotFound, "No Chromium browser was found on this computer".to_string(), format!("{more}, Install Chrome")),
        (Standing::NotOnThisSystemYet, "The Browser is not on Windows yet: it comes in a later build".to_string(), "none".to_string()),
        (Standing::ChosenMissing { path: "/gone/chrome".into() }, "The browser you chose is not there: /gone/chrome".to_string(), more.to_string()),
        (Standing::Chosen { path: "/opt/brave/brave".into() }, "The browser you chose is used: /opt/brave/brave".to_string(), format!("{more}, Test")),
    ] {
        stands(cx, handle, &view, standing.clone());
        let told = said(cx, &view);
        assert!(told.contains(&format!("| says {says:?} | buttons {buttons} | test idle")), "{standing:?}: {told}");
    }
}

#[gpui_kit::test]
fn a_choice_that_is_in_the_config_can_be_taken_back_and_one_of_the_variable_cannot(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = browser_window(cx, &Config { browser_path: Some("/gone/chrome".to_string()), ..Config::default() });
        stands(cx, handle, &view, Standing::ChosenMissing { path: "/gone/chrome".into() });
        assert!(said(cx, &view).contains("| buttons Choose a browser\u{2026}, Use the one Cursio finds |"), "{}", said(cx, &view));
    }
    // The same words with no key in the file (the browser was named by CURSIO_BROWSER): there is nothing of the card's to take out.
    let (_guard, handle, view) = browser_window(cx, &Config::default());
    stands(cx, handle, &view, Standing::ChosenMissing { path: "/gone/chrome".into() });
    assert!(said(cx, &view).contains("| buttons Choose a browser\u{2026} |"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_row_is_the_first_of_the_browsers_card_on_the_page_when_there_is_something_to_do_and_when_the_browser_works(cx: &mut TestAppContext) {
    let (_guard, handle, view) = browser_window(cx, &Config::default());
    // Mended to the new fact (b3783): a browser that works has its row on the page too, first in the card of the browser and not behind `More`, with the buttons that state has. The rows of the browser are
    // the second tab of the page now, which these tests start on.
    let at_rest = drawn(cx, handle);
    for name in ["settings-row-browser", "settings-browser-choose", "settings-browser-test", "settings-browser-panel-auto"] {
        assert!(at_rest.has(name), "{name} is on the page when the browser works: {:?}", at_rest.0.keys().collect::<Vec<_>>());
    }
    assert!(at_rest.at("settings-row-browser").y < at_rest.at("settings-row-open-browser-panel").y, "how it stands is the first row of the card");
    assert!(said(cx, &view).contains("; tab browser\n"));

    stands(cx, handle, &view, Standing::NotFound);
    let boxes = drawn(cx, handle);
    for name in ["settings-row-browser", "settings-browser-choose", "settings-browser-install"] {
        assert!(boxes.has(name), "{name} is on the page when no browser was found: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("settings-browser-test"), "there is nothing to try");
    assert!(said(cx, &view).contains("; tab browser\n"), "it is on the page and the page is on the browser's tab");
    let titles: Vec<_> = cx.update(|cx| view.read(cx).tools_searchable().into_iter().map(|(title, _, _, group)| (title, group)).collect());
    let at = |title: &str| titles.iter().position(|(one, _)| *one == title).unwrap_or_else(|| panic!("{title}: {titles:?}"));
    assert_eq!(titles[at("Browser")].1, None, "the search says it is on the page itself, in no fold");
    // Mended to the new fact: the rows of the first tab (and what is behind its `More`) come before the browser's, as the tabs do, and the rows of the browser are in no fold at all.
    assert!(at("Try pointing") < at("Browser"), "the search lists the first tab and then the browser: {titles:?}");
    assert!(titles[at("Browser profile")].1.is_none() && titles[at("Search engine")].1.is_none(), "no row of the browser is behind a fold: {titles:?}");

    // Where the browser cannot run yet it is a sentence and nothing to press, still on the page.
    stands(cx, handle, &view, Standing::NotOnThisSystemYet);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-row-browser"));
    for name in ["settings-browser-choose", "settings-browser-install", "settings-browser-test", "settings-browser-use-found"] {
        assert!(!boxes.has(name), "{name}: nothing is offered where the browser is not here yet");
    }
    assert!(!boxes.has("settings-row-browsers-found"), "no chips of browsers where none can be run");

    // Working again, it stays where it was, first in the card with the other rows of the browser, and the search still says that the card is on the page.
    stands(cx, handle, &view, ready());
    assert!(drawn(cx, handle).has("settings-row-browser"));
    let titles: Vec<_> = cx.update(|cx| view.read(cx).tools_searchable().into_iter().map(|(title, _, _, group)| (title, group)).collect());
    assert_eq!(titles.iter().find(|(title, _)| *title == "Browser").map(|(_, group)| *group), Some(None));
}

#[gpui_kit::test]
fn the_search_finds_the_card_by_what_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = browser_window(cx, &Config::default());
    let rows = cx.update(|cx| view.read(cx).tools_searchable());
    let (_, detail, words, _) = rows.iter().find(|(title, ..)| *title == "Browser").expect("the card is searched");
    for word in ["browser", "chrome", "edge", "brave", "path", "setup", "install"] {
        assert!(words.contains(word), "{word} finds the card: {words}");
    }
    assert!(detail.starts_with("Google Chrome is used"), "what the row says is what a search is matched against: {detail}");
}

/// `pack_settings_same_thing_twice_1129`: one chip is the browser that the row `Browser` already names in its sentence, so `Browsers found` is a row only where two or more are listed, and the
/// search lists it by the same rule.
#[gpui_kit::test]
fn the_browsers_found_are_a_row_only_where_there_are_two_to_choose_between_and_the_search_agrees(cx: &mut TestAppContext) {
    let (_guard, handle, view) = browser_window(cx, &Config::default());
    let titles = |cx: &mut TestAppContext| -> Vec<&'static str> { cx.update(|cx| view.read(cx).tools_searchable().into_iter().map(|(title, ..)| title).collect()) };
    let found = |name: &str, path: &str| browser_card::Found { name: name.to_string(), path: path.into() };
    let says = |cx: &mut TestAppContext, browsers: Vec<browser_card::Found>, standing: Standing| {
        browser_card::set_test_browsers(Some((browsers, standing)));
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.look_at_browser(cx))).expect("the window is open");
        (drawn(cx, handle).has("settings-row-browsers-found"), titles(cx).contains(&"Browsers found"))
    };
    // The Mac of these tests has two browsers and Chrome is the one used: the row is drawn and the search has it.
    let at_rest = drawn(cx, handle);
    assert!(at_rest.has("settings-row-browsers-found") && titles(cx).contains(&"Browsers found"), "two browsers: {:?}", at_rest.0.keys().collect::<Vec<_>>());
    // One browser, the one that is used: the row above names it, so there is nothing to add.
    assert_eq!(says(cx, vec![found("Google Chrome", CHROME)], ready()), (false, false), "one found, and it is the one used");
    // No browser found and one that the file names: still one chip.
    assert_eq!(says(cx, Vec::new(), Standing::Chosen { path: "/opt/brave/brave".into() }), (false, false), "only the one that was chosen");
    // None at all.
    assert_eq!(says(cx, Vec::new(), Standing::NotFound), (false, false), "none");
    // The one that was chosen and is not among the two found makes three chips.
    let two = vec![found("Google Chrome", CHROME), found("Brave Browser", "/stand-in/Brave Browser.app/Contents/MacOS/Brave Browser")];
    assert_eq!(says(cx, two.clone(), Standing::Chosen { path: "/opt/other/chromium".into() }), (true, true), "two found and a third chosen");
    assert_eq!(says(cx, two, ready()), (true, true), "two found");
}

#[gpui_kit::test]
fn choose_use_the_one_cursio_finds_and_install_do_what_they_say(cx: &mut TestAppContext) {
    let config = Config { browser_path: Some("/gone/chrome".to_string()), ..Config::default() };
    let (_guard, handle, view) = browser_window(cx, &config);
    let (picked, _listening) = listen(cx, &view);
    stands(cx, handle, &view, Standing::ChosenMissing { path: "/gone/chrome".into() });

    press_on(cx, handle, &view, "settings-browser-use-found");
    assert_eq!(*picked.borrow(), [Pick::BrowserPath(String::new())], "the key is taken out with an empty choice");

    // What the file picker answers: one program, or one app, and the key is written with it.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.browser_chosen(Path::new("/opt/brave/brave"), cx))).expect("the window is open");
    assert_eq!(picked.borrow().last(), Some(&Pick::BrowserPath("/opt/brave/brave".to_string())));

    stands(cx, handle, &view, Standing::NotFound);
    press_on(cx, handle, &view, "settings-browser-install");
    assert_eq!(cx.opened_url().as_deref(), Some("https://www.google.com/chrome/"), "Install Chrome opens the page of Chrome");
}

#[gpui_kit::test]
fn a_test_says_in_the_row_what_the_browser_did_and_is_not_started_again_while_it_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = browser_window(cx, &Config::default());
    browser_card::set_test_try(Some(Ok("Works: Chrome 131".to_string())));
    let go = |cx: &mut TestAppContext| cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.try_the_browser(cx))).expect("the window is open");
    go(cx);
    go(cx);
    assert!(said(cx, &view).contains("| test going on"), "{}", said(cx, &view));
    cx.run_until_parked();
    let told = said(cx, &view);
    let says = format!("Google Chrome is used: {APP} \u{b7} Works: Chrome 131");
    assert!(told.contains(&format!("| says {says:?} | buttons Choose a browser\u{2026}, Test | test idle")), "{told}");
    assert_eq!(browser_card::test_tries(), 1, "the second press, while the first goes on, starts nothing");

    // A failure says why in the same place, and a change of the browser takes the old answer away: it was about another one.
    browser_card::set_test_try(Some(Err("Did not work: the browser did not start in 20 seconds".to_string())));
    go(cx);
    cx.run_until_parked();
    assert!(said(cx, &view).contains("\u{b7} Did not work: the browser did not start in 20 seconds\""), "{}", said(cx, &view));
    stands(cx, handle, &view, Standing::Chosen { path: "/opt/brave/brave".into() });
    assert!(!said(cx, &view).contains("Did not work"), "{}", said(cx, &view));
}

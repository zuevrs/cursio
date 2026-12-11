//! The Updates page (`updates_page.rs`): the one place of everything that can be brought up to date. General has one line that says in a word how Cursio stands and opens the page; the page has
//! when the look was last made with `Check now`, a row for Cursio and one for each agent that has something to say, and behind `More` the four settings of the look. The rows were the card that
//! opened General, three rows of About and the words under the agents; what each says, what each is called to a script and what each writes are what they were. The windows are GPUI's test
//! platform: nothing is read from the data folder, nothing is asked of a network and `open` is only written down (`files::opened`).

use super::*;
use crate::config::UpdateChannel;
use crate::config_edit::Pick;
use crate::settings_ui::about_page::{self, AgentNewer, version_word};
use crate::settings_ui::updates_page::Says;
use crate::update_check::download::Standing;
use crate::vendors::VendorId;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";
const NEWEST: &str = "0.1.0-alpha.99";

/// The rows that a search is given from the page, by title, as the page plans them while the look is on.
const THE_ROWS: [&str; 5] = ["Last checked", "Cursio", "Look for updates", "Download updates", "Update channel"];

/// The seconds since 1970 of now, as the file of the check counts them.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("the clock is after 1970").as_secs()
}

/// What a search is given of a page, by title.
fn planned(cx: &mut TestAppContext, view: &Entity<SettingsView>, page: Page) -> Vec<&'static str> {
    cx.update(|cx| view.read(cx).searchable_of(page).iter().map(|row| row.0).collect())
}

/// What the page says under the title of a row, as a search reads it.
fn detail(cx: &mut TestAppContext, view: &Entity<SettingsView>, title: &str) -> String {
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Updates));
    rows.into_iter().find(|row| row.0 == title).unwrap_or_else(|| panic!("{title} is not a row of the page")).1
}

/// The page told of a newer version, as the check's file would tell it when the page was opened.
fn a_newer(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some((NEWEST.to_string(), LATEST.to_string()));
            cx.notify();
        })
    });
}

/// The window tells the page where the download stands.
fn tell(cx: &mut TestAppContext, view: &Entity<SettingsView>, standing: Standing) {
    cx.update(|cx| view.update(cx, |view, cx| view.update_standing(standing, cx)));
}

/// How Cursio stands, as the page says it.
fn cursio(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Says, String) {
    cx.update(|cx| view.read(cx).cursio_state())
}

fn the_file() -> PathBuf {
    PathBuf::from("/stand-in/updates/v0.1.0-alpha.99/Cursio-0.1.0-alpha.99-arm64.dmg")
}

/// The fold of the page opened, as a script presses `settings-advanced-updates-more`: the page is taken down to its line first, as a script would scroll.
pub(super) fn open_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    super::agent_list::scrolled_to(cx, handle, view, "settings-advanced-updates-more");
    click(cx, handle, "settings-advanced-updates-more");
    drawn(cx, handle)
}

/// The fold of the agents that are up to date opened, as a script presses `settings-advanced-updates-quiet`: the page is taken down to its line first.
fn open_quiet(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    super::agent_list::scrolled_to(cx, handle, view, "settings-advanced-updates-quiet");
    click(cx, handle, "settings-advanced-updates-quiet");
    drawn(cx, handle)
}

/// The words of a press of `Check now` come back, as the window tells them.
fn checked(cx: &mut TestAppContext, view: &Entity<SettingsView>, sentence: &str) {
    cx.update(|cx| view.update(cx, |view, cx| view.update_checked(sentence.to_string(), cx)));
}

#[gpui_kit::test]
fn general_has_one_line_that_points_to_the_page_and_a_press_on_it_opens_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("link-updates") && boxes.has("general-update-word"), "General has the word and the way in: {:?}", boxes.0.keys().filter(|name| name.contains("update")).collect::<Vec<_>>());
    for gone in ["update-check", "update-download-switch", "about-download", "about-channel-stable", "general-check-now", "about-check-now", "about-update"] {
        assert!(!boxes.has(gone), "{gone} is a control of the Updates page, and General draws it too: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    // One door and not two: a search is not given the line, so the rows are found where they are.
    let titles = planned(cx, &view, Page::General);
    assert!(!titles.contains(&"Updates"), "the line that points to the page is no row of the search: {titles:?}");
    click(cx, handle, "link-updates");
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("page: updates\n"), "{}", said(cx, &view));
    assert!(boxes.has("general-check-now") && !boxes.has("link-updates"), "the Updates page is open, with the button of its first row: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_page_opens_with_the_time_of_the_last_look_and_the_row_of_cursio_and_check_now_is_one_box_under_two_names(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Updates, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["settings-row-last-checked", "settings-row-cursio", "updates-checked", "updates-state-cursio", "general-check-now", "about-check-now"] {
        assert!(boxes.has(name), "{name} is on the page: {:?}", boxes.0.keys().filter(|name| name.starts_with("settings-row") || name.starts_with("updates")).collect::<Vec<_>>());
    }
    // The scripts that pressed the button where it was first press the same box.
    let (new, old) = (boxes.at("general-check-now"), boxes.at("about-check-now"));
    assert!(same(new.x, old.x) && same(new.y, old.y) && same(new.w, old.w) && same(new.h, old.h), "two names, one box: {new:?} {old:?}");
    // The settings of the look are behind `More`, shut at rest.
    assert!(boxes.has("settings-advanced-updates-more") && !boxes.has("update-check") && !boxes.has("update-download-switch") && !boxes.has("about-channel-stable"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[test]
fn the_version_is_said_in_one_word_and_a_build_written_after_a_space_is_left_out() {
    assert_eq!(version_word("0.1.0-alpha.3"), "0.1.0-alpha.3");
    assert_eq!(version_word("0.1.0 (4c2f9a1)"), "0.1.0");
    assert_eq!(version_word("  0.2.0   build 7"), "0.2.0");
    assert_eq!(version_word(""), "");
    // What the window reads is the number that the crate was built with, which has no space in it, so the row says it whole.
    assert_eq!(version_word(env!("CARGO_PKG_VERSION")), env!("CARGO_PKG_VERSION"));
}

#[gpui_kit::test]
fn the_search_finds_each_row_of_the_page_once_and_on_it_and_no_other_page_plans_one_of_them(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for title in THE_ROWS {
        let found = cx.update(|cx| view.read(cx).found_rows(title));
        let own: Vec<Page> = found.iter().filter(|hit| hit.title == title).map(|hit| hit.page).collect();
        assert_eq!(own, [Page::Updates], "`{title}` is found once, on the Updates page: {own:?}");
    }
    for page in Page::ALL.into_iter().filter(|page| *page != Page::Updates) {
        let titles = planned(cx, &view, page);
        for title in THE_ROWS {
            assert!(!titles.contains(&title), "{title} is a row of the Updates page, and {page:?} plans it too: {titles:?}");
        }
    }
}

#[gpui_kit::test]
fn the_rows_that_moved_are_found_by_the_words_they_had_where_they_were(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (typed, title) in [
        // The words of the rows that were About's and then General's.
        ("github", "Look for updates"),
        ("checksum", "Download updates"),
        ("sha256", "Download updates"),
        ("finder", "Download updates"),
        ("stable", "Update channel"),
        ("preview", "Update channel"),
        ("prerelease", "Update channel"),
        // The words of the card that opened General.
        ("last checked", "Last checked"),
        ("software", "Last checked"),
    ] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(
            found.iter().any(|hit| hit.page == Page::Updates && hit.title == title),
            "{typed:?} finds `{title}` on the Updates page; what it finds: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
        assert!(found.iter().all(|hit| hit.page != Page::General && hit.page != Page::About || hit.title != title), "{typed:?} finds no row of the page under General or About");
    }
}

#[gpui_kit::test]
fn the_time_of_the_last_look_is_said_as_an_age_and_not_at_all_where_the_file_names_none(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let ago = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).about.last_checked(SystemTime::now()));
    assert_eq!(ago(cx), None, "a look that never ran: nothing is said of when");
    for (secs, said) in [(300, "5m ago"), (3 * 3600, "3h ago"), (30, "just now")] {
        cx.update(|cx| view.update(cx, |view, _| view.about.answered = now() - secs));
        assert_eq!(ago(cx).as_deref(), Some(said));
    }
    // A time that is ahead of this clock (two clocks that differ) is said as just now, never as a negative span.
    cx.update(|cx| view.update(cx, |view, _| view.about.answered = now() + 3600));
    assert_eq!(ago(cx).as_deref(), Some("just now"));
}

#[gpui_kit::test]
fn check_now_asks_the_window_once_and_the_sentence_that_comes_back_stands_under_the_title_of_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let asked = Rc::new(RefCell::new(0));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::CheckForUpdates) {
                *heard.borrow_mut() += 1;
            }
        })
        .detach();
    });
    assert_eq!(detail(cx, &view, "Last checked"), "", "no sentence before a press");
    let (picked, _listening) = listen(cx, &view);
    click(cx, handle, "general-check-now");
    assert_eq!(*asked.borrow(), 1, "one press, one ask of the window");
    assert!(picked.borrow().is_empty(), "the button is not a press of a setting: no key is written ({:?})", picked.borrow());
    assert!(cx.update(|cx| view.read(cx).about.checking), "the button says it is looking until the sentence comes back");
    checked(cx, &view, crate::update_check::now::WORKING);
    assert!(!cx.update(|cx| view.read(cx).about.checking));
    assert_eq!(detail(cx, &view, "Last checked"), crate::update_check::now::WORKING, "a sentence that no row says is under the title of the first row");
    // The page opened again keeps what it was told: the sentence stays while the settings are open.
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert_eq!(detail(cx, &view, "Last checked"), crate::update_check::now::WORKING);
    // What the row of Cursio says in its own word is not said twice: a look that found nothing newer leaves the line empty.
    checked(cx, &view, "Cursio is up to date (0.1.0-alpha.3)");
    assert_eq!(detail(cx, &view, "Last checked"), "", "the row of Cursio says `Up to date`, so the first row does not repeat it");
    // The old name of the button presses the same one.
    click(cx, handle, "about-check-now");
    assert_eq!(*asked.borrow(), 2);
}

#[gpui_kit::test]
fn cursio_has_one_word_for_how_it_stands_and_the_line_under_its_name_says_where_the_download_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let installed = version_word(&cx.update(|cx| view.read(cx).about.installed.clone())).to_string();
    assert_eq!(cursio(cx, &view).0, Says::NotChecked, "a look that has not had an answer says so");
    cx.update(|cx| view.update(cx, |view, _| view.about.answered = now() - 300));
    assert_eq!(cursio(cx, &view), (Says::UpToDate, installed.clone()), "an answer with nothing newer says the version that runs");
    // A press that has no answer yet is a word of its own, with the version that runs under the name: the line keeps its place for the answer.
    cx.update(|cx| view.update(cx, |view, _| view.about.checking = true));
    assert_eq!(cursio(cx, &view), (Says::Checking, installed.clone()), "the row says that it looks while the press is out");
    cx.update(|cx| view.update(cx, |view, _| view.about.checking = false));
    checked(cx, &view, &format!("{} (no network)", crate::update_check::now::NOT_REACHED));
    assert_eq!(cursio(cx, &view).0, Says::Offline, "a look that could not reach GitHub says that, and not that Cursio is up to date");
    // The word says that GitHub was not reached, so the line under the name is the reason alone. MENDED to the new fact: a name that does not resolve is the sentence of no network now (below), so
    // the reason that stands for the rest is a refused connection.
    checked(cx, &view, &format!("{}: the connection was refused", crate::update_check::now::NOT_REACHED));
    assert_eq!(cursio(cx, &view), (Says::Offline, "The connection was refused".to_string()));
    // The sentence of a computer with no network has no reason after a colon: the line says it whole.
    checked(cx, &view, crate::update_check::now::NO_NETWORK);
    assert_eq!(cursio(cx, &view), (Says::Offline, crate::update_check::now::NO_NETWORK.to_string()));
    // A newer version.
    a_newer(cx, &view);
    let versions = format!("{installed} \u{2192} {NEWEST}");
    assert_eq!(cursio(cx, &view), (Says::Available, versions.clone()));
    assert_eq!(detail(cx, &view, "Cursio"), versions, "the search is given the line that the row says");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-update") && !boxes.has("about-update-show") && !boxes.has("updates-retry-cursio"), "`Update` is the button until the file is whole");
    for (standing, says, line) in [
        (Standing::Waiting, Says::Waiting, "Waits until no agent is at work"),
        (Standing::Going, Says::Updating, "Downloading 0.1.0-alpha.99"),
        (Standing::Failed("Bad checksum, so the file was removed".to_string()), Says::Failed, "Bad checksum, so the file was removed"),
    ] {
        tell(cx, &view, standing.clone());
        assert_eq!(cursio(cx, &view), (says, line.to_string()), "{standing:?}");
        let boxes = drawn(cx, handle);
        assert!(!boxes.has("about-update-show"), "{line}: no file, no `Show in Finder`");
        // A download that goes has no button to press; one that failed has `Retry` and `Copy details` and not the page of the release beside them: of the two ways to try again nothing said which was which.
        assert_eq!(boxes.has("about-update"), says == Says::Waiting, "{line}");
        assert_eq!(boxes.has("updates-retry-cursio") && boxes.has("updates-copy-cursio"), says == Says::Failed, "{line}");
    }
    tell(cx, &view, Standing::Whole(the_file()));
    assert_eq!(cursio(cx, &view), (Says::Downloaded, "Downloaded and checked".to_string()));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-update-show") && boxes.has("about-update"), "the whole file has its button, and the page of the release is the quieter one beside it");
    assert!(boxes.at("about-update").right() <= boxes.at("about-update-show").x + 0.5, "the page of the release first, the file after it");
    click(cx, handle, "about-update-show");
    let opened = crate::files::opened();
    assert_eq!(opened.last().map(String::as_str), Some("-R /stand-in/updates/v0.1.0-alpha.99/Cursio-0.1.0-alpha.99-arm64.dmg"), "shown in Finder, never opened: {opened:?}");
    click(cx, handle, "about-update");
    assert_eq!(cx.opened_url().as_deref(), Some(LATEST), "the quieter button still opens the page of the release");
}

#[gpui_kit::test]
fn a_download_that_failed_has_retry_and_copy_details_and_retry_looks_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    a_newer(cx, &view);
    tell(cx, &view, Standing::Failed("Bad checksum, so the file was removed".to_string()));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-retry-cursio") && boxes.has("updates-copy-cursio"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("updates")).collect::<Vec<_>>());
    assert!(!boxes.has("about-update"), "`Retry` is the one way to try again: no second button that opens the page of the release");
    click(cx, handle, "updates-copy-cursio");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("Bad checksum, so the file was removed"), "the words under the name are what goes on the clipboard");
    let asked = Rc::new(RefCell::new(0));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::CheckForUpdates) {
                *heard.borrow_mut() += 1;
            }
        })
        .detach();
    });
    click(cx, handle, "updates-retry-cursio");
    assert_eq!(*asked.borrow(), 1, "`Retry` makes the look again, which downloads again");
}

#[gpui_kit::test]
fn an_agent_with_a_newer_version_has_its_row_and_update_goes_to_the_window_and_update_all_where_two_can_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let said_to = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::UpdateAgent(key) => said_to.borrow_mut().push(format!("update {key}")),
            SettingsEvent::UpdateAll => said_to.borrow_mut().push("all".to_string()),
            _ => {}
        })
        .detach();
    });
    let newer = |vendor: VendorId, line: &'static str| AgentNewer { vendor, installed: "1.0.0".to_string(), newest: "1.1.0".to_string(), line: Some(line) };
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.agents = vec![newer(VendorId::Claude, "claude update")];
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-state-claude") && boxes.has("updates-update-claude"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("updates")).collect::<Vec<_>>());
    assert!(!boxes.has("update-all"), "one agent to update is one button and no `Update all`");
    click(cx, handle, "updates-update-claude");
    assert_eq!(*heard.borrow(), ["update claude"]);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.agents.push(newer(VendorId::Codex, "codex update"));
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    assert!(boxes.has("update-all") && boxes.has("updates-update-codex"), "two agents can go, so the page offers them all at once: {:?}", boxes.0.keys().filter(|name| name.starts_with("update")).collect::<Vec<_>>());
    click(cx, handle, "update-all");
    assert_eq!(*heard.borrow(), ["update claude", "all"]);
    // The badge of the page in the list counts what waits: Cursio is not newer here, the two agents are.
    assert_eq!(cx.update(|cx| view.read(cx).updates_wanted_agents()), 2);
}

#[gpui_kit::test]
fn with_the_look_off_the_page_is_the_switch_that_turns_it_on_and_nothing_that_depends_on_it_is_drawn(cx: &mut TestAppContext) {
    let off = Config { check_updates: Some(false), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &off);
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("update-check"), "the switch is the one thing there is to do");
    for gone in ["general-check-now", "updates-state-cursio", "about-download", "update-download-switch", "about-channel-stable", "settings-advanced-updates-more"] {
        assert!(!boxes.has(gone), "{gone} is not drawn while the look is off (never dimmed): {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert_eq!(planned(cx, &view, Page::Updates), ["Look for updates"], "a search is given the one row that is drawn");
    click(cx, handle, "update-check");
    assert_eq!(*picked.borrow(), [Pick::CheckUpdates(true)]);
}

#[gpui_kit::test]
fn the_switch_of_the_download_is_on_from_the_start_and_the_first_press_says_false(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = open_more(cx, handle, &view);
    assert!(boxes.has("update-download-switch") && boxes.has("about-download"), "the switch has both its names: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let (new, old) = (boxes.at("about-download"), boxes.at("update-download-switch"));
    assert!(same(new.x, old.x) && same(new.y, old.y) && same(new.w, old.w) && same(new.h, old.h), "one box under two names: {new:?} {old:?}");
    assert_eq!(detail(cx, &view, "Download updates"), about_page::download_detail());
    click(cx, handle, "update-download-switch");
    assert_eq!(*picked.borrow(), [Pick::DownloadUpdates(false)], "the key is true when it is not said, so the first press turns it off");
    let off = Config { download_updates: Some(false), ..Config::default() };
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config = off;
            cx.notify();
        })
    });
    click(cx, handle, "update-download-switch");
    assert_eq!(*picked.borrow(), [Pick::DownloadUpdates(false), Pick::DownloadUpdates(true)]);
}

#[gpui_kit::test]
fn the_channel_is_a_choice_of_two_that_says_the_line_of_the_channel_that_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = open_more(cx, handle, &view);
    assert!(boxes.has("about-channel-stable") && boxes.has("about-channel-preview"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.at("about-channel-stable").x < boxes.at("about-channel-preview").x, "stable first");
    // Nothing offers a channel that is not built.
    assert!(!boxes.0.keys().any(|name| name.contains("bleeding") || name.contains("nightly") || name.contains("edge")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let said = detail(cx, &view, "Update channel");
    assert_eq!(said, about_page::channel_detail(UpdateChannel::Stable));
    assert!(!said.contains("Preview") && !said.contains("none exists today"), "Stable says its own: {said}");
    click(cx, handle, "about-channel-preview");
    assert_eq!(*picked.borrow(), [Pick::UpdateChannel(UpdateChannel::Preview)]);
    // One window, whose file changes under it as the shell tells it after a pick: a second window would wait for the first one's lock for ever.
    let preview = Config { update_channel: Some(UpdateChannel::Preview), ..Config::default() };
    cx.update(|cx| view.update(cx, |view, cx| view.show(&preview, ThemeChoice::Auto, cx)));
    let said = detail(cx, &view, "Update channel");
    assert_eq!(said, about_page::channel_detail(UpdateChannel::Preview));
    assert!(said.contains("none exists today"), "Preview says that no preview exists today: {said}");
}

#[gpui_kit::test]
fn the_rows_behind_more_stand_in_the_order_of_the_look_the_download_the_install_and_the_channel(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let titles = planned(cx, &view, Page::Updates);
    let mut expected = vec!["Last checked", "Cursio", "Look for updates", "Download updates"];
    if about_page::installs_itself() {
        expected.push("Install updates automatically");
    }
    expected.push("Update channel");
    assert_eq!(titles, expected);
}

/// The rows that the search lists for what was typed.
fn search_titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect())
}

#[gpui_kit::test]
fn the_switch_of_the_look_is_on_from_the_start_and_the_first_press_says_false_for_the_key_of_the_config(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view);
    click(cx, handle, "update-check");
    assert_eq!(*picked.borrow(), [Pick::CheckUpdates(false)], "the key is true when it is not said, so the first press turns it off");
}

#[gpui_kit::test]
fn a_newer_version_has_its_button_that_opens_the_page_and_the_look_turned_off_takes_the_row_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    a_newer(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "about-update");
    assert_eq!(cx.opened_url().as_deref(), Some(LATEST));
    // The look is turned off: what it found is not on the page.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config.check_updates = Some(false);
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("about-update") && boxes.has("update-check"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_search_for_update_finds_the_look_on_the_updates_page_by_the_words_of_the_card_that_held_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["update", "updates", "newer version", "github"] {
        let found = search_titles(cx, handle, &view, typed);
        assert!(found.iter().any(|(page, title)| *page == Page::Updates && *title == "Look for updates"), "{typed}: {found:?}");
    }
}

#[gpui_kit::test]
fn the_card_shows_seven_rows_at_most_and_the_agents_that_are_up_to_date_and_do_not_fit_stand_under_a_fold_of_their_own_and_not_behind_more(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let found = [VendorId::Claude, VendorId::Codex, VendorId::Omp, VendorId::Pi, VendorId::Cursor, VendorId::OpenCode, VendorId::Gemini, VendorId::Grok];
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.looks = found
                .iter()
                .map(|vendor| crate::update_check::agents::AgentLook { key: vendor.spec().key.to_string(), installed: "1.0.0".to_string(), newest: "1.0.0".to_string() })
                .collect();
            cx.notify();
        })
    });
    let state = |vendor: VendorId| format!("updates-state-{}", vendor.spec().key);
    let states = |boxes: &Drawn| boxes.0.keys().filter(|name| name.starts_with("updates-state-")).count();
    let boxes = drawn(cx, handle);
    assert_eq!(states(&boxes), 6, "`Last checked`, Cursio and five of the eight agents are the seven rows of the card: {:?}", boxes.0.keys().filter(|name| name.starts_with("updates-")).collect::<Vec<_>>());
    assert!(boxes.has("updates-state-cursio") && boxes.has(&state(VendorId::Claude)) && boxes.has(&state(VendorId::Cursor)), "the first five agents stay in the card");
    assert!(!boxes.has(&state(VendorId::OpenCode)) && !boxes.has(&state(VendorId::Grok)), "the three that do not fit are under `Up to date (3)`, which is shut");
    assert!(boxes.has("settings-advanced-updates-quiet") && boxes.has("settings-advanced-updates-more"), "the agents have a fold of their own, before the one of the settings");
    // An agent that has something to say is never put behind: it goes to the head of the list and stays in the card, and one of the quiet ones that were in it goes behind `More` in its place.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.agents = vec![AgentNewer { vendor: VendorId::Grok, installed: "1.0.0".to_string(), newest: "1.1.0".to_string(), line: Some("grok update") }];
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    assert!(boxes.has(&state(VendorId::Grok)) && boxes.has(&state(VendorId::Pi)), "the agent with a newer version is in the card with the first four that are up to date");
    assert!(!boxes.has(&state(VendorId::Cursor)), "and the fifth of those is behind the fold now: {:?}", boxes.0.keys().filter(|name| name.starts_with("updates-state-")).collect::<Vec<_>>());
    // `More` holds the settings of the look and no agent: a person who opens it for a setting is not looking through agents.
    let boxes = open_more(cx, handle, &view);
    assert!(boxes.has("update-check") && boxes.has("update-download-switch"), "the settings are behind `More`: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(states(&boxes), 6, "and no agent came out with them");
    // The fold of the agents that are up to date has every one of them, and nothing else.
    let boxes = open_quiet(cx, handle, &view);
    assert_eq!(states(&boxes), 9, "with the fold open every thing that can be updated has its row: Cursio and the eight agents");
    assert!(boxes.has(&state(VendorId::Cursor)) && boxes.has(&state(VendorId::OpenCode)) && boxes.has(&state(VendorId::Gemini)));
}

//! The Updates page keeps what it updates apart (`updates_page.rs`): Cursio, the agents and the session server stand in a card each, and a thing that is not there has no card. What a restart
//! or an end of the panes would end is said from what the window counted as the page was drawn, never kept and never guessed, with what the count leaves out; where there is no count the page says
//! that, and a draw never starts anything. An agent is never called up to date for a look that was not made, and a version that is not known leaves no hole in a line. The windows are GPUI's test
//! platform: nothing is read from the data folder, nothing is asked of a network and a press is only heard.

use super::*;
use crate::remote::Build;
use crate::session::Holder;
use crate::settings_ui::about_page::{AgentNewer, AtStake};
use crate::settings_ui::updates_page::{self, Says, end_facts, restart_facts, versions_said};
use crate::update_check::agents::AgentLook;
use crate::update_check::follow::{Said, Status};
use crate::vendors::VendorId;
use crate::workspace::update_told::{Stage, Told};
use std::cell::Cell;

const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";
const NEWEST: &str = "0.1.0-alpha.99";

fn stake(sessions: usize, working: usize, panel_program: bool) -> AtStake {
    AtStake { sessions, working, panel_program }
}

/// The page told of a newer Cursio, as the check's file would tell it when the page was opened.
fn a_newer(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some((NEWEST.to_string(), LATEST.to_string()));
            cx.notify();
        })
    });
}

/// The window tells the page how the update from the window stands.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, version: &str, stage: Option<Stage>) {
    let told = Told { stage: stage.map(|stage| (version.to_string(), stage)), by_itself: true, held: false };
    cx.update(|cx| view.update(cx, |view, cx| view.update_inside(told, cx)));
}

/// What the page is asked to send the window, counted as it comes: the stand-in for `Shell::on_settings`.
fn hear_everything(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<RefCell<Vec<String>>> {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let tell = heard.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            tell.borrow_mut().push(match event {
                SettingsEvent::UpdateAgent(key) => format!("update {key}"),
                _ => "another event".to_string(),
            })
        })
        .detach();
    });
    heard
}

/// The cards of the page as they are planned: the small title over each, and the titles of its rows. The first card has no title.
fn cards(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(&'static str, Vec<&'static str>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let mut cards: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
            for item in view.items(Page::Updates, window, cx) {
                match item {
                    Item::Heading(title) => cards.push((title, Vec::new())),
                    Item::Row(row) => match cards.last_mut() {
                        Some(card) => card.1.push(row.title),
                        None => cards.push(("", vec![row.title])),
                    },
                    _ => {}
                }
            }
            cards
        })
    })
    .expect("the window is open")
}

/// The small titles of the cards, in order.
fn titles<'a>(cards: &[(&'a str, Vec<&'a str>)]) -> Vec<&'a str> {
    cards.iter().map(|card| card.0).collect()
}

#[gpui_kit::test]
fn cursio_the_agents_and_the_server_each_stand_in_a_card_of_their_own_and_a_card_is_never_empty(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    // Where nothing but Cursio is known there is the card of the app, and no card for what is not there.
    let alone = cards(cx, handle, &view);
    assert_eq!(titles(&alone), ["", tr!(updates_page::APP_GROUP)], "the look, then the app: {alone:?}");
    assert!(alone.iter().all(|card| !card.1.is_empty()), "a card has a row, or is not drawn: {alone:?}");
    // The agents that the look found and the server that the window told of come in their own cards, in that order, after the app.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.looks = vec![AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.2".into() }];
            view.set_server(Holder::Server(Build::Older), cx);
        })
    });
    drawn(cx, handle);
    let all = cards(cx, handle, &view);
    assert_eq!(titles(&all), ["", tr!(updates_page::APP_GROUP), tr!(updates_page::AGENTS_GROUP), tr!(updates_page::SERVER_GROUP)], "{all:?}");
    assert_eq!(all[1].1.len(), 1, "the app is one row: {all:?}");
    assert_eq!(all[3].1.len(), 1, "and so is the server: {all:?}");
    assert!(!all[2].1.is_empty() && all.iter().all(|card| !card.1.is_empty()), "{all:?}");
}

#[test]
fn a_version_line_never_has_a_hole_in_it_and_says_when_nothing_is_known() {
    let both = versions_said("2.1.2", "2.1.9");
    assert!(both.contains("2.1.2") && both.contains("2.1.9"), "{both}");
    // The build that follows a version after a space is not part of the version that is said.
    let built = versions_said("2.1.2 (4c2f9a1)", "2.1.9");
    assert!(!built.contains("4c2f9a1") && built.contains("2.1.2"), "{built}");
    let (no_arrow, arrow) = (|line: &str| !line.contains('\u{2192}'), '\u{2192}');
    for line in [versions_said("", "2.1.9"), versions_said("2.1.2", ""), versions_said("", ""), versions_said("  ", "\t")] {
        assert!(no_arrow(&line) && !line.starts_with(arrow) && !line.ends_with(arrow) && !line.trim().is_empty(), "a hole is not a line: {line:?}");
    }
    assert!(versions_said("", "2.1.9").contains("2.1.9"), "what is offered is said where what runs is not known");
    assert_eq!(versions_said("2.1.2", ""), "2.1.2", "what runs is said where nothing is offered");
    assert_ne!(versions_said("", ""), versions_said("2.1.2", ""), "nothing known is told apart from a version");
}

#[test]
fn a_restart_says_what_was_counted_and_that_what_was_not_is_not_there_and_a_missing_count_is_not_none() {
    let missing = restart_facts(None);
    let none = restart_facts(Some(stake(0, 0, false)));
    assert_ne!(missing, none, "a count that could not be made is never said as no session");
    let some = restart_facts(Some(stake(4, 1, false)));
    assert!(some.contains('4') && some.contains('1'), "the sessions and the ones that work: {some}");
    assert!(!missing.chars().any(|letter| letter.is_ascii_digit()), "nothing is guessed where nothing was counted: {missing}");
    // The sessions of the windows that are not this one are not counted, and the words say it wherever a count is given.
    let others = crate::i18n::text("Sessions in other windows are not counted.");
    for counted in [none.as_str(), some.as_str()] {
        assert!(counted.contains(others), "{counted}");
    }
    let program = restart_facts(Some(stake(2, 0, true)));
    assert_ne!(program, restart_facts(Some(stake(2, 0, false))), "a program in the quick terminal is said when it runs");
    assert_ne!(end_facts(true), end_facts(false), "an end that counted its own windows is told apart from one that counted nothing");
}

#[gpui_kit::test]
fn the_restart_is_said_only_where_it_ends_panes_and_from_what_the_window_counts_as_it_is_asked(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    a_newer(cx, &view);
    let words = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).restart_words(cx));
    assert_eq!(words(cx), None, "nothing was begun");
    // The new build in place that starts the panes where they are, and the steps on the way to it, end nothing: nothing is said of an end.
    for stage in [Stage::Downloading, Stage::Installing, Stage::Ready, Stage::Starting, Stage::Stopped("the download did not come".to_string())] {
        told(cx, &view, NEWEST, Some(stage.clone()));
        assert_eq!(words(cx), None, "{stage:?}");
    }
    // A build that speaks another language ends the panes: with no count in the page it says that none could be made.
    told(cx, &view, NEWEST, Some(Stage::Asks));
    assert_eq!(words(cx), Some(restart_facts(None)));
    // The count is read as the words are asked for, so a session that began or ended since is in them, and the page keeps no count of its own.
    let counted = Rc::new(Cell::new(stake(4, 1, false)));
    let read = counted.clone();
    cx.update(|cx| view.update(cx, |view, _| view.count_what_ends(move |_| read.get())));
    assert_eq!(words(cx), Some(restart_facts(Some(stake(4, 1, false)))));
    counted.set(stake(0, 0, false));
    assert_eq!(words(cx), Some(restart_facts(Some(stake(0, 0, false)))), "the count that stood a moment ago is not kept");
    // What the window says of another version is no news of this one.
    told(cx, &view, "0.0.1", Some(Stage::Asks));
    assert_eq!(words(cx), None);
}

#[gpui_kit::test]
fn the_question_of_the_server_says_what_it_does_not_count_only_while_it_asks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let counted = Rc::new(Cell::new(stake(3, 1, false)));
    let read = counted.clone();
    cx.update(|cx| view.update(cx, |view, _| view.count_what_ends(move |_| read.get())));
    cx.update(|cx| view.update(cx, |view, cx| view.set_server(Holder::Server(Build::Older), cx)));
    drawn(cx, handle);
    let words = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).end_words());
    assert_eq!(words(cx), None, "nothing is asked");
    click(cx, handle, "about-server-end");
    assert_eq!(words(cx), Some(end_facts(true)), "the window counted its own sessions, and the other windows are told apart");
    click(cx, handle, "about-server-end-no");
    assert_eq!(words(cx), None, "the question is put away with what it left out");
    // A page the window never told how to count says that it did not.
    cx.update(|cx| view.update(cx, |view, _| view.about.counts = None));
    click(cx, handle, "about-server-end");
    assert_eq!(words(cx), Some(end_facts(false)));
}

#[gpui_kit::test]
fn drawing_the_page_again_and_again_asks_the_window_for_nothing_and_ends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let heard = hear_everything(cx, &view);
    a_newer(cx, &view);
    cx.update(|cx| view.update(cx, |view, _| view.count_what_ends(|_| stake(5, 2, true))));
    cx.update(|cx| view.update(cx, |view, cx| view.set_server(Holder::Server(Build::Older), cx)));
    told(cx, &view, NEWEST, Some(Stage::Asks));
    click(cx, handle, "about-server-end");
    heard.borrow_mut().clear();
    for _ in 0..4 {
        drawn(cx, handle);
    }
    assert!(heard.borrow().is_empty(), "a frame sends nothing to the window, and nothing is looked up or ended by drawing: {:?}", heard.borrow());
}

#[gpui_kit::test]
fn an_agent_is_up_to_date_only_for_a_look_that_was_made_and_a_missing_version_leaves_no_hole(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    cx.update(|cx| view.update(cx, |view, _| view.about.looks = vec![AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.2".into() }]));
    let row = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let row = view.read(cx).agent_row(VendorId::Claude, None);
            (row.says, row.hint)
        })
    };
    let (says, hint) = row(cx);
    assert_eq!(says, Says::UpToDate, "a look found it on the newest");
    assert!(hint.contains("2.1.2"), "{hint}");
    // A look that is out says so, with the version that runs, and does not say that the agent is up to date.
    cx.update(|cx| view.update(cx, |view, _| view.about.checking = true));
    let (says, hint) = row(cx);
    assert_eq!(says, Says::Checking);
    assert!(hint.contains("2.1.2"), "{hint}");
    // A look that could not reach the network says that, and is not read as the agent being on the newest.
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.about.checking = false;
            view.about.checked = Some(crate::update_check::now::NO_NETWORK.to_string());
        })
    });
    let (says, hint) = row(cx);
    assert_eq!(says, Says::Offline);
    assert!(hint.contains("2.1.2"), "{hint}");
    // A version that was not read is said as not known, and the row still has a line.
    cx.update(|cx| view.update(cx, |view, _| view.about.looks = vec![AgentLook { key: "claude".into(), installed: String::new(), newest: String::new() }]));
    let (_, hint) = row(cx);
    assert!(!hint.trim().is_empty() && !hint.contains('\u{2192}'), "{hint:?}");
}

#[gpui_kit::test]
fn an_update_that_failed_is_offered_again_by_the_same_button_and_the_press_is_only_heard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let heard = hear_everything(cx, &view);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.agents = vec![AgentNewer {
                vendor: VendorId::Claude,
                installed: "2.1.2".into(),
                newest: "2.1.9".into(),
                line: Some("claude update"),
                give: crate::update_check::give::Give::Update,
            }];
            view.about.said = vec![Said { key: "claude", words: "The line ended with an error".to_string(), status: Status::Failed }];
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-state-claude") && boxes.has("updates-update-claude") && boxes.has("updates-copy-claude"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("updates")).collect::<Vec<_>>());
    assert_eq!(cx.update(|cx| view.read(cx).agent_row(VendorId::Claude, view.read(cx).about.agents.first()).says), Says::Failed);
    click(cx, handle, "updates-update-claude");
    assert_eq!(*heard.borrow(), ["update claude"], "one press, one thing told to the window");
}

//! The Subscriptions page of the settings (`subscriptions_page.rs`, `build280_subscriptions_place`, the owner's A812): a card for each agent that told its plan, the very block that the line under the
//! field of a Thread opens, and the Used block that the foot of the Sessions panel held. The windows are GPUI's test platform: no project is told, so no folder of an agent is read, what an agent
//! tells is the stand-in of `limits::told_in_test`, and nothing is written.

use super::*;
use crate::limits::{Pace, Part, Said};
use crate::spend_read::Source;

fn part(percent: u32) -> Part {
    Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
}

/// What an agent told: the 5 hours and the week.
fn told(five: u32, week: u32) -> Said {
    Said { five: Some(part(five)), week: Some(part(week)), month: None, resets: None, old: None }
}

/// The choices of the days of the Used block that the page told the window of, in order (`true` is 30 days).
type Days = Rc<RefCell<Vec<bool>>>;

fn listen_for_days(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Days, gpui_kit::Subscription) {
    let days = Days::default();
    let heard = days.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::UsageMonth(month) = event {
                heard.borrow_mut().push(*month);
            }
        })
    });
    (days, listening)
}

/// What the page holds, as the words of each item: its sentence, the label of a card, or the note under the cards.
fn items_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.subscription_items(cx)
                .into_iter()
                .map(|item| match item {
                    Item::About(words) => words,
                    Item::Card { label, .. } => label,
                    _ => "?",
                })
                .collect()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn with_no_plan_told_the_page_says_how_one_comes_to_be_told_and_has_the_used_block_and_no_card_of_a_plan(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    // Mended to the new fact: the plans are on Accounts, beside each agent's accounts, so Usage and limits has no row in the list of pages (it is reached by its old name, by a link and by the Used block's own doors).
    assert!(!boxes.has("page-subscriptions"), "the page has no row in the list: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("card-subscriptions-claude-code") && !boxes.has("card-subscriptions-codex"), "nobody told a plan: no card of one");
    // Mended to the new fact (b2780): the one switch of the page, `Show what's left` (a row, so `items_of` says `?`), stands between the way to be told and the Used block.
    // Mended again to the new fact (b2837): a second switch, `Limits under tabs`, stands under it.
    // Mended a third time to the new fact (7f0e17a35): a third row, `Task budget` (what a Task may cost before its agent is stopped), stands under the two switches.
    assert_eq!(
        items_of(cx, handle, &view),
        [subscriptions_page::WHAT_IT_IS, subscriptions_page::NOTHING_TOLD, "?", "?", "?", subscriptions_page::USED_LABEL],
        "the sentence, the way to be told, the two switches and the Task budget, and the Used block"
    );
    assert!(boxes.has("card-usage-7d") && boxes.has("card-usage-30d"), "the Used block has its switch of the days: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("card-usage-day-6") && !boxes.has("card-usage-day-7"), "and the chart of a week, seven columns");
}

#[gpui_kit::test]
fn an_agent_that_told_its_plan_has_a_card_with_a_block_for_each_window_and_the_refresh_sign_is_codexs_alone(cx: &mut TestAppContext) {
    for (name, stem, sign, other) in
        [("Claude Code", "card-subscriptions-claude-code", false, "card-subscriptions-codex"), ("Codex", "card-subscriptions-codex", true, "card-subscriptions-claude-code")]
    {
        let _told = crate::testkit::limits::told_in_test(name, told(15, 33));
        let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
        let boxes = drawn(cx, handle);
        let names = || boxes.0.keys().collect::<Vec<_>>();
        assert!(boxes.has(stem), "{name}: its card is on the page: {:?}", names());
        assert!(boxes.has(&format!("{stem}-0")) && boxes.has(&format!("{stem}-1")), "{name}: the 5 hours and the week, a block each: {:?}", names());
        assert!(!boxes.has(&format!("{stem}-2")), "{name}: no third window was told");
        assert_eq!(boxes.has(&format!("{stem}-refresh")), sign, "{name}: the sign that asks again is Codex's alone: {:?}", names());
        assert!(!boxes.has(other), "{name}: the other agent told nothing and has no card");
        assert_eq!(items_of(cx, handle, &view)[..2], [subscriptions_page::WHAT_IT_IS, name], "{name}: the sentence, then its card (no word of how to be told)");
    }
}

#[gpui_kit::test]
fn the_switch_of_the_days_tells_the_window_once_for_each_change_and_the_chart_follows_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let (days, _listening) = listen_for_days(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "card-usage-30d");
    let boxes = drawn(cx, handle);
    assert_eq!(*days.borrow(), [true], "30 days were asked for");
    assert!(boxes.has("card-usage-day-29") && !boxes.has("card-usage-day-30"), "the chart is a month of columns now: {:?}", boxes.0.keys().filter(|key| key.starts_with("card-usage-day")).collect::<Vec<_>>());
    click(cx, handle, "card-usage-30d");
    assert_eq!(*days.borrow(), [true], "the same choice again changes nothing, and tells nothing");
    click(cx, handle, "card-usage-7d");
    let boxes = drawn(cx, handle);
    assert_eq!(*days.borrow(), [true, false], "and the week again");
    assert!(boxes.has("card-usage-day-6") && !boxes.has("card-usage-day-7"), "the chart is a week of columns again");
}

#[gpui_kit::test]
fn the_window_says_which_days_the_switch_was_left_at_and_where_the_page_reads_from_and_a_computer_that_is_away_is_not_read(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    // The window left it at 30 days.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_subscriptions(Source::default(), true, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("card-usage-day-29"), "30 days: {:?}", boxes.0.keys().filter(|key| key.starts_with("card-usage-day")).collect::<Vec<_>>());
    // A Computer that is not this one: the plans are this computer's, and the page says so.
    let place = Source { place: Some("studio".to_string()), ..Source::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_subscriptions(place, false, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(items_of(cx, handle, &view).contains(&subscriptions_page::HERE_ONLY), "the plans are read on this computer only, and the page says it");
    // A Computer that is not reached: nothing is read, and the Used block says that instead of a chart.
    let away = Source { place: Some("studio".to_string()), away: true, ..Source::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_subscriptions(away, false, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("card-usage-away") && !boxes.has("card-usage-7d") && !boxes.has("card-usage-chart"), "{:?}", boxes.0.keys().filter(|key| key.starts_with("card-usage")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_search_for_the_plan_or_for_what_was_used_finds_the_page(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    // The Used card is always on the page, so what it is searched by finds the page even when no agent has told.
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
    assert!(rows.iter().any(|row| row.0 == subscriptions_page::USED_LABEL && row.2.contains("tokens") && row.2.contains("cost")), "{rows:?}");
    let _told = crate::testkit::limits::told_in_test("Codex", told(15, 33));
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
    assert!(rows.iter().any(|row| row.0 == "Codex" && row.2.contains("resets") && row.2.contains("five hour")), "a told plan is a row, found by its windows: {rows:?}");
}

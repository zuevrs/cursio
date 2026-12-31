//! What the plans leave to Settings, on the page of the agents (`subscriptions_page.rs`, `agent_page::everyone`; once the Subscriptions page, `build280_subscriptions_place`, the owner's A812): the three rows of
//! the plans and the Used block that the foot of the Sessions panel held. No plan is drawn on it (the part `Usage and limits` of each agent's card, the foot of the tab list and the line under the field of a
//! Thread say them). The windows are GPUI's test platform: no project is told, so no folder of an agent is read, what an agent tells is the stand-in of `limits::told_in_test`, and nothing is written.

use super::agent_list::scrolled_to;
use super::agents_calm::open_more;
use super::*;
use crate::limits::{Pace, Part, Said};
use crate::spend_read::Source;

fn part(percent: u32) -> Part {
    Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
}

/// What an agent told: the 5 hours and the week.
fn told(five: u32, week: u32) -> Said {
    Said { pools: Vec::new(), five: Some(part(five)), week: Some(part(week)), month: None, resets: None, old: None }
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

/// What the page of the agents holds of sentences and cards, as the words of each item: the label of a card, or the note over the settings. The fold More is looked into: the plans' rows stand in it.
fn plan_items(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    fn words(items: Vec<Item>, out: &mut Vec<&'static str>) {
        for item in items {
            match item {
                Item::About(words) => out.push(words),
                Item::Card { label, .. } => out.push(label),
                Item::Advanced(fold) => words(fold.items, out),
                _ => {}
            }
        }
    }
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let mut out = Vec::new();
            words(view.items(Page::Agents, window, cx), &mut out);
            out
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_old_name_of_the_page_opens_the_page_of_the_agents_which_has_the_three_rows_of_the_plans_and_the_used_block_and_no_card_of_a_plan(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    // Mended to the new fact (one card for each agent): a door that opens Usage and limits by its old name is the page of the agents, and neither it nor the Accounts page has a row in the list of pages.
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Agents, "the old name lands on the page of the agents");
    assert!(!boxes.has("page-subscriptions") && !boxes.has("page-accounts"), "the page has no row in the list: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("card-subscriptions-claude-code") && !boxes.has("card-subscriptions-codex"), "nobody told a plan: no card of one");
    // The plans left Settings, and the rows that said how they are shown stand in the group of every agent, with the Used block under the person's own words.
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    let ours = [subscriptions_page::SHOW_LEFT, subscriptions_page::IN_LIST, subscriptions_page::TASK_BUDGET, subscriptions_page::USED_LABEL];
    let found: Vec<&str> = rows.iter().map(|row| row.0).filter(|title| ours.contains(title)).collect();
    assert_eq!(found, ours, "the two switches and the Task budget, then the Used block");
    assert!(plan_items(cx, handle, &view).contains(&subscriptions_page::USED_LABEL), "the Used block is an item of the page");
    open_more(cx, handle, &view);
    let boxes = scrolled_to(cx, handle, &view, "card-usage-7d");
    assert!(boxes.has("card-usage-7d") && boxes.has("card-usage-30d"), "the Used block has its switch of the days: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("card-usage-day-6") && !boxes.has("card-usage-day-7"), "and the chart of a week, seven columns");
}

#[gpui_kit::test]
fn a_plan_that_an_agent_told_is_not_drawn_in_settings_because_the_foot_and_the_thread_say_it(cx: &mut TestAppContext) {
    for name in ["Claude Code", "Codex"] {
        let _told = crate::testkit::limits::told_in_test(name, told(15, 33));
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
        let boxes = drawn(cx, handle);
        let stem = format!("card-subscriptions-{}", name.to_lowercase().replace(' ', "-"));
        assert!(!boxes.0.keys().any(|key| key.starts_with(&stem)), "{name}: a plan has no card here, however it was told: {:?}", boxes.0.keys().collect::<Vec<_>>());
        assert!(plan_items(cx, handle, &view).contains(&subscriptions_page::USED_LABEL), "{name}: the page holds what it held with no plan told");
    }
}

#[gpui_kit::test]
fn the_switch_of_the_days_tells_the_window_once_for_each_change_and_the_chart_follows_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (days, _listening) = listen_for_days(cx, &view);
    open_more(cx, handle, &view);
    scrolled_to(cx, handle, &view, "card-usage-30d");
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
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    open_more(cx, handle, &view);
    // The window left it at 30 days.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_subscriptions(Source::default(), true, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("card-usage-day-29"), "30 days: {:?}", boxes.0.keys().filter(|key| key.starts_with("card-usage-day")).collect::<Vec<_>>());
    // A Computer that is not this one: the plans are this computer's, and the page says so.
    let place = Source { place: Some("studio".to_string()), ..Source::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_subscriptions(place, false, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(plan_items(cx, handle, &view).contains(&subscriptions_page::HERE_ONLY), "the plans are read on this computer only, and the page says it");
    // A Computer that is not reached: nothing is read, and the Used block says that instead of a chart.
    let away = Source { place: Some("studio".to_string()), away: true, ..Source::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_subscriptions(away, false, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("card-usage-away") && !boxes.has("card-usage-7d") && !boxes.has("card-usage-chart"), "{:?}", boxes.0.keys().filter(|key| key.starts_with("card-usage")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_search_for_what_was_used_finds_the_page_of_the_agents_and_a_told_plan_is_no_row_of_it(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    // The Used card is always on the page, so what it is searched by finds the page even when no agent has told.
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    assert!(rows.iter().any(|row| row.0 == subscriptions_page::USED_LABEL && row.2.contains("tokens") && row.2.contains("cost")), "{rows:?}");
    // The page that held it is no page of the index any more: a search finds nothing there.
    assert!(cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions)).is_empty(), "the page of the plans has no rows of its own");
    // Mended to the new fact (the plans left Settings): a plan that was told is a row of no page any more.
    let _told = crate::testkit::limits::told_in_test("Codex", told(15, 33));
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    assert!(!rows.iter().any(|row| row.0 == "Codex"), "a told plan is not looked through in Settings: {rows:?}");
}

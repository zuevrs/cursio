//! What the Used block of the Subscriptions page says and how it answers (`subscriptions_page/used.rs`, `build280_subscriptions_place`). Its sections came whole from the card of the Usage foot, and these
//! are the tests of `usage_card_tests` that still have something to say, put to the page: the lists of the models and of the folders that show four rows and open to every row, the money line and
//! how sure it is, the words that `describe` says for a script, a computer that cannot tell, and the hits of at least 24 points. What was used is a fixture put into the view (no folder is read).

use super::cursor_rows::into_view;
use super::*;
use crate::limits::{Pace, Part, Said};
use crate::sessions::{self, ByModel, Kinds, Usage};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn part(model: Option<&str>, fresh: u64, out: u64) -> ByModel {
    ByModel { model: model.map(str::to_string), usage: Usage { fresh, out, cached: 0, ..Default::default() } }
}

/// What the agents used in the last `days` days, in three folders, by six models: today is 336k whatever the number of days (today is today), and each day before it is 40k less than the one before.
fn spend_fixture(days: usize) -> sessions::Spend {
    let used = |claude: u64| Kinds { claude: Usage { fresh: claude, out: claude / 5, cached: 0, ..Default::default() }, ..Kinds::default() };
    sessions::Spend {
        today: 20_000,
        days: (0..days).map(|ago| used(if ago == 0 { 280_000 } else { 40_000 * (days as u64 - ago as u64) })).collect(),
        projects: ["/work/cursio", "/work/notes", "/work/site"].iter().map(|root| (PathBuf::from(root), used(90_000))).collect(),
        models: vec![
            part(Some("claude-sonnet-5-5"), 500_000, 50_000),
            part(Some("claude-opus-4-6"), 200_000, 20_000),
            part(Some("gpt-5-codex"), 100_000, 9_000),
            part(Some("claude-haiku-4-5-20251001"), 80_000, 8_000),
            part(None, 30_000, 3_000),
            part(Some("gpt-5-mini"), 10_000, 1_000),
        ],
        sessions: 9,
    }
}

/// The page, told that this is what the agents used (the week is `edit`ed first), and not to read again for an hour.
fn feed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, edit: impl FnOnce(&mut sessions::Spend)) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let mut week = spend_fixture(7);
            edit(&mut week);
            view.subs.spent = Some(subscriptions_page::Spent { week, month: spend_fixture(30), at: Instant::now() + Duration::from_secs(3600), trouble: None });
            cx.notify();
        })
    })
    .expect("the window is open");
}

/// The names that are drawn with this prefix and that stand for a row (three dashes: `card-usage-model-0`, not its `-name`).
fn rows(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> Vec<String> {
    drawn(cx, handle).0.keys().filter(|name| name.starts_with(prefix) && name.matches('-').count() == 3).cloned().collect()
}

fn told(percent: u32) -> Said {
    let part = Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: "3h 30m".to_string(), at: "17:00".to_string() };
    Said { five: Some(part.clone()), week: Some(part), month: None, resets: None, old: None }
}

#[gpui_kit::test]
fn the_models_and_the_folders_show_four_rows_and_the_rest_are_one_press_away_and_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    feed(cx, handle, &view, |week| {
        // Eight folders, so that the folders have a list that is longer than four as well.
        let used = Kinds { claude: Usage { fresh: 5_000, out: 1_000, cached: 0, ..Default::default() }, ..Kinds::default() };
        week.projects = (0..8).map(|ix| (PathBuf::from(format!("/work/folder-{ix}")), used)).collect();
    });
    // Six models: the first four are rows, then one line says what is left.
    assert_eq!(rows(cx, handle, "card-usage-model-").len(), 4, "{:?}", rows(cx, handle, "card-usage-model-"));
    assert!(drawn(cx, handle).has("card-usage-models-more"));
    // Mended to the new fact (b2837): the page has one switch more over the Used block (`Show limits in the tab list`), so the line under the models is below the first screen;
    // the page is taken down as a script would before the press.
    into_view(cx, handle, &view, "card-usage-models-more");
    click(cx, handle, "card-usage-models-more");
    drawn(cx, handle);
    assert_eq!(rows(cx, handle, "card-usage-model-").len(), 6, "the six models are all rows once the line is pressed");
    cx.update(|cx| {
        let subs = &view.read(cx).subs;
        assert!(subs.models_all && !subs.folders_all, "the folders are a list of their own");
    });
    // Mended to the new fact (b2780): the row `Show what is left` stands over the Used block, so the line under the six models is below the first screen once the list is open;
    // the page is taken down as a script would before the press.
    into_view(cx, handle, &view, "card-usage-models-more");
    click(cx, handle, "card-usage-models-more");
    drawn(cx, handle);
    assert_eq!(rows(cx, handle, "card-usage-model-").len(), 4, "and the same line shuts the list again");
    // The folders: eight, four and one line, and the line has its own state.
    assert_eq!(rows(cx, handle, "card-usage-folder-").len(), 4);
    // Mended to the new fact (design51, his A835): the head of the page has its lead, so the line of the folders stands under the first screen; the page is taken down as a script would before the press.
    into_view(cx, handle, &view, "card-usage-folders-more");
    click(cx, handle, "card-usage-folders-more");
    drawn(cx, handle);
    assert_eq!(rows(cx, handle, "card-usage-folder-").len(), 8);
    assert!(cx.update(|cx| view.read(cx).subs.folders_all));
}

#[gpui_kit::test]
fn the_money_line_is_what_it_would_cost_if_paid_per_use_and_says_how_sure_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    feed(cx, handle, &view, |_| {});
    assert!(drawn(cx, handle).has("card-usage-cost"), "the money line is drawn");
    let said = cx.update(|cx| view.read(cx).describe(cx));
    let line = said.lines().map(str::trim).find(|line| line.starts_with("usage cost: ")).unwrap_or_else(|| panic!("no cost in:\n{said}"));
    // Six models, one of them with no price and one with none named: the amount is a floor, said so, and it begins the sentence.
    assert!(line.starts_with("usage cost: At least $") && line.ends_with(" if paid per use"), "{line}");
}

#[gpui_kit::test]
fn what_a_script_reads_of_the_page_says_the_days_the_models_and_the_folders_and_follows_the_switch(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    feed(cx, handle, &view, |_| {});
    let said = cx.update(|cx| view.read(cx).describe(cx));
    assert!(said.contains("usage period: 7 days") && said.contains("usage: 336k today"), "{said}");
    assert!(said.contains("usage model: sonnet 5.5 550k $") && said.contains("usage model: other 33k no price"), "the models, with a price where there is one: {said}");
    let days = said.lines().map(str::trim).find(|line| line.starts_with("usage days: ")).expect("the days are told");
    assert_eq!(days.split_whitespace().count() - 2, 7, "{days}");
    assert!(said.contains("usage project: cursio ") && said.contains("usage project: site "), "{said}");
    click(cx, handle, "card-usage-30d");
    drawn(cx, handle);
    let said = cx.update(|cx| view.read(cx).describe(cx));
    assert!(said.contains("usage period: 30 days") && said.contains("usage: 336k today"), "today is the same in both: {said}");
    let days = said.lines().map(str::trim).find(|line| line.starts_with("usage days: ")).expect("the days are told");
    assert_eq!(days.split_whitespace().count() - 2, 30, "{days}");
}

#[gpui_kit::test]
fn a_computer_that_cannot_tell_says_why_and_a_plan_that_was_told_stands_over_the_used_block(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Codex", told(15));
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.at("card-subscriptions-codex").bottom() <= boxes.at("card-usage-caption-used").y, "the plans first, then what was used");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let empty = sessions::Spend::default();
            view.subs.spent = Some(subscriptions_page::Spent {
                week: empty.clone(),
                month: empty,
                at: Instant::now() + Duration::from_secs(3600),
                trouble: Some("Cursio on me@older is older than this one".to_string()),
            });
            cx.notify();
        })
    })
    .expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("card-usage-trouble"), "{:?}", boxes.0.keys().filter(|key| key.starts_with("card-usage")).collect::<Vec<_>>());
    assert!(cx.update(|cx| view.read(cx).describe(cx)).contains("usage: not told: Cursio on me@older is older than this one"));
}

/// Every control of the page that the pointer presses is at least 24 points in both sides (`controls::HIT`); the boxes that are named for the scripts and are not pressed are not looked at.
#[gpui_kit::test]
fn every_control_of_the_used_block_and_of_a_card_is_a_hit_of_24_points(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Codex", told(40));
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    feed(cx, handle, &view, |_| {});
    let boxes = drawn(cx, handle);
    let mut small = Vec::new();
    for name in
        ["card-usage-7d", "card-usage-30d", "card-usage-models-more", "card-usage-model-0", "card-usage-folder-0", "card-subscriptions-codex-refresh"]
    {
        let spot = boxes.at(name);
        if spot.w < controls::HIT - 0.05 || spot.h < controls::HIT - 0.05 {
            small.push(format!("{name}: {:.1} x {:.1}", spot.w, spot.h));
        }
    }
    assert!(small.is_empty(), "controls of the page under 24 points: {small:?}");
}

//! One card for each agent, in the window: what the page of the accounts and the page of the plans held is on the card of the agent it belongs to, each control in the part that answers the question it
//! goes with, and the two pages are gone from the list, the search and every way that opened them. Nothing here pins a size, a colour or a word: where a control is, what it is called to a script and
//! which page a door lands on. The stores are folders of the tests' own and no program is run.

use super::accounts_page::{four_accounts, open_card, the_page, the_page_of};
use super::agent_list::{entries_named, found, home_of, the_list};
use super::*;
use crate::catalogue::State;
use crate::limits::{Pace, Part, Said};
use crate::testkit::atomic_file::kit;

/// What an agent told of its windows: the 5 hours and the week.
fn told(five: u32, week: u32) -> Said {
    let part = |percent: u32| Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: "3h 30m".to_string(), at: "17:00".to_string() };
    Said { pools: Vec::new(), five: Some(part(five)), week: Some(part(week)), month: None, resets: None, old: None }
}

/// Whether the box of `name` lies inside the box of `part`, to the width of a hairline.
fn inside(boxes: &Drawn, part: &str, name: &str) -> bool {
    let (part, spot) = (boxes.at(part), boxes.at(name));
    spot.y >= part.y - 1.0 && spot.bottom() <= part.bottom() + 1.0
}

#[gpui_kit::test]
fn every_control_that_the_page_of_the_accounts_had_is_in_the_part_for_accounts_of_the_card_and_none_is_behind_the_fold(cx: &mut TestAppContext) {
    let base = kit::folder("one-card-accounts");
    four_accounts(&base, crate::limits::now());
    let (_guard, handle, view) = the_page(cx, &base);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-frame-accounts"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("agent-page-frame")).collect::<Vec<_>>());
    let mut doors: Vec<String> = vec!["accounts-add-claude".into(), "agent-account-auto-claude".into()];
    for account in ["work", "team", "close", "spare"] {
        for door in ["accounts-row", "accounts-sign-in", "accounts-sign-out", "agent-account-rename", "agent-account-remove"] {
            doors.push(format!("{door}-claude-{account}"));
        }
        doors.push(format!("accounts-window-claude-{account}-0-meter"));
    }
    for door in &doors {
        assert!(boxes.has(door), "{door} is on the card: {:?}", boxes.0.keys().filter(|name| name.contains("account")).collect::<Vec<_>>());
        assert!(inside(&boxes, "agent-page-frame-accounts", door), "{door} stands in the part for accounts");
    }
    let behind_the_fold = cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS));
    assert!(!behind_the_fold, "the fold of the page is shut, and every door is drawn all the same");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn the_parts_of_a_card_stand_one_under_the_other_in_the_order_of_what_a_person_asks(cx: &mut TestAppContext) {
    let base = kit::folder("one-card-order");
    four_accounts(&base, crate::limits::now());
    let (_guard, handle, _view) = the_page(cx, &base);
    let boxes = drawn(cx, handle);
    // The order the card says (`agent_card::order`) is the order that is drawn: each part that is there stands under the one before it.
    let drawn_parts: Vec<(&str, Spot)> = ["accounts", "plan", "starts", "cursio"].into_iter().filter(|name| boxes.has(&format!("agent-page-frame-{name}"))).map(|name| (name, boxes.at(&format!("agent-page-frame-{name}")))).collect();
    assert!(drawn_parts.len() >= 2, "the card has its parts: {:?}", boxes.0.keys().filter(|name| name.starts_with("agent-page-frame")).collect::<Vec<_>>());
    for pair in drawn_parts.windows(2) {
        assert!(pair[0].1.bottom() <= pair[1].1.y + 1.0, "{} stands over {}: {pair:?}", pair[0].0, pair[1].0);
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn what_an_agent_told_of_its_plan_is_in_the_part_for_usage_and_limits_under_its_accounts_and_an_agent_that_told_nothing_has_no_such_part(cx: &mut TestAppContext) {
    let base = kit::folder("one-card-plan");
    four_accounts(&base, crate::limits::now());
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(15, 33));
    let (_guard, handle, view) = the_page(cx, &base);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-frame-plan") && boxes.has("agent-page-plan"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("agent-page")).collect::<Vec<_>>());
    assert!(inside(&boxes, "agent-page-frame-plan", "agent-page-plan"), "the line of the plan stands in its part");
    assert!(boxes.at("agent-page-frame-accounts").bottom() <= boxes.at("agent-page-frame-plan").y + 1.0, "who it is signed in as is asked before what is left of the plan");
    // An agent that told nothing has no part for it, and a page of the plans is not asked for.
    open_card(cx, handle, &view, "omp");
    assert!(!drawn(cx, handle).has("agent-page-frame-plan"));
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn the_card_of_an_agent_that_is_not_here_has_no_account_and_no_plan_to_show(cx: &mut TestAppContext) {
    let base = kit::folder("one-card-missing");
    let home = home_of("one-card-missing");
    let agents = entries_named(&["Claude Code", "Codex"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), vec![(agents[0].clone(), State::Ready), (agents[1].clone(), State::NotFound)], &home);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.accounts_stand_in(base.clone()))).expect("the window is open");
    open_card(cx, handle, &view, "Codex");
    let boxes = drawn(cx, handle);
    for part in ["accounts", "plan", "starts", "cursio"] {
        assert!(!boxes.has(&format!("agent-page-frame-{part}")), "a card of an agent that is not here has no part {part}: {:?}", boxes.0.keys().filter(|name| name.starts_with("agent-page-frame")).collect::<Vec<_>>());
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn the_accounts_of_one_agent_are_not_on_the_card_of_another(cx: &mut TestAppContext) {
    let base = kit::folder("one-card-apart");
    four_accounts(&base, crate::limits::now());
    crate::accounts::add_in(&base, crate::sessions::Product::OpenCode, "main", crate::limits::now()).unwrap();
    let (_guard, handle, view) = the_page_of(cx, &base, "OpenCode");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("accounts-row-opencode-main") && !boxes.0.keys().any(|name| name.starts_with("accounts-row-claude-")), "{:?}", boxes.0.keys().filter(|name| name.starts_with("accounts-")).collect::<Vec<_>>());
    open_card(cx, handle, &view, "Claude Code");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("accounts-row-claude-work") && !boxes.has("accounts-row-opencode-main"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("accounts-")).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn the_pages_that_were_emptied_are_out_of_the_list_and_every_door_that_opened_one_opens_the_page_of_the_agents(cx: &mut TestAppContext) {
    for page in [Page::Accounts, Page::Subscriptions] {
        assert!(!page.listed(), "{} has no row in the list of the pages", page.title());
        assert!(!Page::listed_pages().contains(&page), "{} is not among the pages that are listed", page.title());
    }
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    for page in [Page::Accounts, Page::Subscriptions] {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx))).expect("the window is open");
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
        assert!(said(cx, &view).contains("page: agents\n"), "a door to {} lands on the agents: {}", page.title(), said(cx, &view));
    }
    // The palette's row and the line of the `...` menu: Usage and limits.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_subscriptions(window, cx))).expect("the window is open");
    assert!(said(cx, &view).contains("page: agents\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_words_that_found_the_old_pages_find_the_parts_of_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    for (typed, title) in [("rotation", "Accounts"), ("sign in again", "Accounts"), ("subscriptions", "Usage and limits"), ("remaining", "Usage and limits")] {
        let rows = found(cx, handle, &view, typed);
        let wanted = format!("agents/{title}");
        assert!(rows.contains(&wanted), "{typed:?} finds {wanted}: {rows:?}");
        assert!(rows.iter().all(|row| !row.starts_with("accounts/") && !row.starts_with("subscriptions/")), "{typed:?} names no page that is gone: {rows:?}");
    }
}

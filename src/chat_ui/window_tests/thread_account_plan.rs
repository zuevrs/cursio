//! What the agent told of its plan is told of the account in use, and a Thread that runs on another account has none of it as its own (`limits::shown_on`, `said_on`): no chip and no line of the plan for
//! it, and no reset of the other account's offered to it, set a message for, or waited on. A Thread that was begun on the first account and is left as it is while the second is in use is that Thread; it is
//! shown its own again when the first is in use again. A Thread that told nothing of its account (a program of an older build) is taken to be on the one in use, as before.
//!
//! Two accounts that are made up, in a store of the test's own. No agent runs and nothing is asked of one: a stand-in answers what the test said, the Threads are told by hand what their programs tell
//! (`Declared` names the account that a run was begun on), and the clock is a number that the test hands to the Thread's look. What the feed does for a snapshot that was left (one that has not yet seen
//! the account move, and the one that a run kept) is held in `limits::thread_account_tests`, with a feed of its own: a window has no stale instant to look at.

use super::*;
use crate::send_later::{AFTER_RESET, Basis, Held, Which};
use crate::sessions::Product;
use crate::testkit::chat_options::fixtures;

/// The moment that the test's clock begins at.
const NOW: i64 = 1_800_000_000;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// What the program of a Thread of `agent` tells at its start when it was begun on the account `account` of a store: the name of the folder of its profile, and nothing else of it.
fn declared_on(agent: &str, account: &str) -> Event {
    let mut said = crate::vendors::session_actions::Said::starting(1, agent, crate::vendors::session_actions::Route::Acp);
    said.on_account(Some(&std::path::Path::new("/accounts").join(agent).join(account)), true);
    Event::Declared { said }
}

/// A store of accounts that is made up, with `first` (in use, being the first) and `second` of `product`.
fn two_accounts(product: Product, label: &str) -> PathBuf {
    let store = crate::testkit::scratch::fresh(label);
    crate::accounts::add_in(&store, product, "first", NOW).unwrap();
    crate::accounts::add_in(&store, product, "second", NOW).unwrap();
    store
}

/// The person turns to the account `account` of `product`.
fn turn_to(store: &Path, product: Product, account: &str) {
    crate::accounts::use_profile_in(store, product, account, NOW).unwrap();
}

/// What Codex tells when it is asked on the account in use: its 5 hours are full and reset `five_in` seconds after `NOW`. It is asked at once and a stand-in answers (nothing starts), so that it stands
/// where a Thread reads it. What is held is given back when it is dropped, so a test holds each answer until its end.
fn codex_told(five_in: i64) -> impl Drop {
    let told = crate::limits::Limits {
        pools: Vec::new(),
        five_hour: Some(crate::limits::Window { used: 100.0, resets_at: NOW + five_in }),
        week: None,
        month: None,
        seen_at: NOW,
        plan: Some("pro".to_string()),
    };
    let answering = crate::testkit::limits::answer_in_test(Ok(told));
    assert!(crate::limits::ask_now("Codex"), "Codex is asked on the account in use");
    answering
}

/// A window over a Thread of Codex that was begun on `account`, and the state folder of this test.
fn codex_thread(cx: &mut TestAppContext, label: &str, account: &str) -> (impl Sized + use<>, WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    forget_told();
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![hello("Codex"), declared_on("codex", account)]);
    (drafts, guard, handle, terminal, view)
}

/// The person writes `words` in the field and sets them for the moment that `when` says, at `NOW`: what the palette's answer does.
fn set_for(view: &Entity<ChatView>, words: &str, when: &str, window: &mut Window, cx: &mut App) -> Result<(), String> {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
        view.later_choose(when, NOW, window, cx).map(|_| ())
    })
}

/// The window's tick at `now`, for this Thread.
fn look(view: &Entity<ChatView>, now: i64, cx: &mut App) {
    view.update(cx, |view, cx| view.later_look(now, cx));
}

/// The ticks of a window that is awake, a minute apart, from `from` up to but not including `to`.
fn ticks(view: &Entity<ChatView>, from: i64, to: i64, cx: &mut App) {
    for now in (from..to).step_by(60) {
        look(view, now, cx);
    }
}

/// The words of the messages that were said to the agent, in order.
fn said_words() -> Vec<String> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            crate::chat::Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// Why the message that waits is held, if it is.
fn held(view: &Entity<ChatView>, cx: &App) -> Option<Held> {
    view.read(cx).later_item().and_then(|later| later.held().cloned())
}

#[gpui_kit::test]
fn the_reset_that_a_thread_is_offered_is_of_the_account_it_runs_on_and_the_old_thread_of_the_first_has_none_of_the_seconds_while_the_second_is_in_use_and_its_own_again_when_the_first_is(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "thread-plan-offer");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    // What a Thread that was begun on `account` is offered to wait for (`later_reset`), in a window of its own.
    let offered = |cx: &mut TestAppContext, account: &str| {
        forget_told();
        let (_guard, _handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex"), declared_on("codex", account)]);
        let reset = cx.update(|cx| view.read(cx).later_reset(NOW, cx));
        reset
    };

    // The first account is in use, and Codex told that its 5 hours are full and reset in fifty minutes.
    let _first = codex_told(3000);
    assert_eq!(offered(cx, "first"), Some((Which::Five, NOW + 3000)), "the Thread of the account that told has its reset");
    assert_eq!(offered(cx, "second"), None, "a Thread of the second account has none of the first's");

    // The person turns to the second account, which told that its 5 hours reset in two hours: that is what stands in the feed now.
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(7000);
    assert_eq!(offered(cx, "first"), None, "the old Thread of the first is not offered the second's time, and nothing stands in its place: not known is not a time that is made up");
    assert_eq!(offered(cx, "second"), Some((Which::Five, NOW + 7000)), "the second's Thread has the second's time");

    // And back to the first: its own time is what its Thread is offered again.
    turn_to(&store, Product::Codex, "first");
    let _again = codex_told(3000);
    assert_eq!(offered(cx, "first"), Some((Which::Five, NOW + 3000)), "its own again");
    assert_eq!(offered(cx, "second"), None, "and the Thread of the second has none of it");
}

#[gpui_kit::test]
fn a_thread_that_told_nothing_of_its_account_is_offered_the_reset_of_the_account_in_use_as_before(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "thread-plan-undeclared");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let _first = codex_told(3000);
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(7000);
    // No `Declared` is heard: a program of an older build told nothing of its account.
    forget_told();
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let reset = cx.update(|cx| view.read(cx).later_reset(NOW, cx));
    assert_eq!(reset, Some((Which::Five, NOW + 7000)), "it is taken to be on the account in use");
}

#[gpui_kit::test]
fn a_thread_of_the_account_in_use_sets_a_message_for_the_reset_that_its_agent_told(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "thread-plan-set");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let _first = codex_told(3000);
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(7000);
    let (_drafts, _guard, handle, _terminal, view) = codex_thread(cx, "thread-plan-set", "second");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "run the migration", "reset", window, cx).expect("the second account is in use and told when its 5 hours reset");
        let later = view.read(cx).later_item().cloned().expect("it waits");
        assert_eq!(later.basis, Basis::Reset { which: Which::Five, account: "second".to_string(), at: NOW + 7000 }, "the reset that was told, and the account it is of");
        assert_eq!(later.due, NOW + 7000 + AFTER_RESET);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_old_thread_of_the_first_account_cannot_set_a_message_for_a_reset_while_the_second_is_in_use_and_a_time_on_the_clock_is_set_as_ever(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "thread-plan-refuse");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let _first = codex_told(3000);
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(7000);
    let (_drafts, _guard, handle, _terminal, view) = codex_thread(cx, "thread-plan-refuse", "first");
    cx.update_window(handle, |_, window, cx| {
        let refused = set_for(&view, "run the migration", "reset", window, cx);
        assert!(refused.is_err(), "the reset that Codex tells is the second's, and none of the first's is known: {refused:?}");
        assert!(view.read(cx).later_item().is_none(), "nothing is set");
        assert_eq!(view.read(cx).draft(cx), "run the migration", "and the words stay in the field");
        set_for(&view, "run the migration", "in 2h", window, cx).expect("a time on the clock is no plan's, and is set");
        assert_eq!(view.read(cx).later_item().map(|later| later.due), Some(NOW + 7200));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_clock_cannot_send_to_the_next_account_while_the_log_still_names_the_first(cx: &mut TestAppContext) {
    account_change_at_send(cx, "thread-clock-moved", "first", "second");
}

#[gpui_kit::test]
fn the_clock_holds_a_message_when_two_accounts_share_the_first_64_letters(cx: &mut TestAppContext) {
    let first = "a".repeat(64);
    account_change_at_send(cx, "thread-clock-names", &first, &format!("{first}b"));
}

fn account_change_at_send(cx: &mut TestAppContext, label: &str, first: &str, second: &str) {
    let store = crate::testkit::scratch::fresh(label);
    for name in [first, second] {
        crate::accounts::add_in(&store, Product::Codex, name, NOW).unwrap();
    }
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let (_drafts, _guard, handle, _terminal, view) = codex_thread(cx, label, first);
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "read the project", "in 30m", window, cx).unwrap();
        ticks(&view, NOW, NOW + 1800, cx);
        turn_to(&store, Product::Codex, second);
        look(&view, NOW + 1800, cx);
        assert_eq!(held(&view, cx), Some(Held::Moved { place: crate::send_later::Place::Account }));
        let id = view.read(cx).later_item().unwrap().id.clone();
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert!(said_words().is_empty());
        turn_to(&store, Product::Codex, first);
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_words(), ["read the project"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_set_for_the_reset_of_the_first_account_is_held_with_no_time_when_its_moment_comes_while_the_second_is_in_use(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "thread-plan-held");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let _first = codex_told(3000);
    let (_drafts, _guard, handle, _terminal, view) = codex_thread(cx, "thread-plan-held", "first");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "run the migration", "reset", window, cx).expect("the first account is in use and told when its 5 hours reset");
        let later = view.read(cx).later_item().cloned().expect("it waits");
        assert_eq!(later.basis, Basis::Reset { which: Which::Five, account: "first".to_string(), at: NOW + 3000 });
        assert_eq!(later.due, NOW + 3000 + AFTER_RESET);
    })
    .unwrap();
    // The person turns to the second account while the message waits, and Codex tells that the 5 hours of that account reset in two hours.
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(7000);
    cx.update_window(handle, |_, _, cx| {
        ticks(&view, NOW, NOW + 3060, cx);
        look(&view, NOW + 3060, cx);
        // The plan of the account in use is not the one the message waited for, and nothing of that plan is known to the Thread: it is held, with no time said (it is not said to be moved to the second's).
        assert_eq!(held(&view, cx), Some(Held::Reset { now: None }));
        assert!(said_so().is_empty(), "and nothing is said to the agent");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_set_for_the_reset_of_the_first_account_is_said_at_its_moment_when_the_first_is_in_use_again_after_the_second_was(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "thread-plan-back");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let _first = codex_told(3000);
    let (_drafts, _guard, handle, _terminal, view) = codex_thread(cx, "thread-plan-back", "first");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "run the migration", "reset", window, cx).expect("the first account is in use and told when its 5 hours reset");
    })
    .unwrap();
    // The second account is in use for a while, with the looks of the window all the while: the Thread is offered nothing of the second's, and the message is not due.
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(7000);
    cx.update_window(handle, |_, _, cx| {
        ticks(&view, NOW, NOW + 1500, cx);
        assert_eq!(view.read(cx).later_reset(NOW + 1500, cx), None, "not the second's time");
        assert!(view.read(cx).later_item().is_some_and(|later| later.is_waiting()), "and the message still waits");
    })
    .unwrap();
    // Then the first is in use again, and Codex tells its own windows again.
    turn_to(&store, Product::Codex, "first");
    let _again = codex_told(3000);
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).later_reset(NOW + 1500, cx), Some((Which::Five, NOW + 3000)), "its own time again");
        ticks(&view, NOW + 1500, NOW + 3060, cx);
        assert!(said_so().is_empty(), "nothing is told to the agent before the moment");
        look(&view, NOW + 3060, cx);
        assert_eq!(said_words(), ["run the migration"], "told once, at its moment: the window it waited for has reset, and it is its own plan that says so");
        assert!(view.read(cx).later_item().is_none(), "and it is the Thread's own message now");
    })
    .unwrap();
}

/// What an agent told: this much of the 5 hours and of the week used, the week at a pace that runs it out before it is over where `week_over` is.
fn told_of_the_plan(five: u32, week: u32, week_over: bool) -> crate::limits::Said {
    let part = |percent: u32, pace: crate::limits::Pace| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace, resets_in: "3h 30m".into(), at: "17:00".into() };
    let week_pace = if week_over { crate::limits::Pace::Over } else { crate::limits::Pace::On };
    crate::limits::Said { pools: Vec::new(), five: Some(part(five, crate::limits::Pace::On)), week: Some(part(week, week_pace)), month: None, resets: Some("17:00".into()), old: None }
}

/// The window drawn at the width the plan's tests draw it at, after the Thread is told to draw again (what it reads of the limits and of the accounts is read when it draws), and the boxes of what is
/// named in it.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap()
}

/// What the chip of the plan holds for the Thread now (`setup`): how much of the 5 hours is used and the plan's name, none where it holds no chip.
fn chip_of(view: &Entity<ChatView>, cx: &mut TestAppContext) -> Option<(u32, Option<String>)> {
    cx.update(|cx| {
        let left = view.read(cx).setup(cx).left?;
        Some((left.said.five?.percent, left.told.and_then(|told| told.plan)))
    })
}

/// What Codex tells when it is asked on the account in use, for a Thread that is drawn: `used` per cent of the 5 hours, which reset `five_in` seconds from the moment this runs (what is drawn leaves out
/// a window that has reset, by the clock that the limits keep), on the plan `plan`.
fn codex_told_live(used: f32, five_in: i64, plan: &str) -> impl Drop {
    let now = crate::limits::now();
    let told = crate::limits::Limits {
        pools: Vec::new(),
        five_hour: Some(crate::limits::Window { used, resets_at: now + five_in }),
        week: None,
        month: None,
        seen_at: now,
        plan: Some(plan.to_string()),
    };
    let answering = crate::testkit::limits::answer_in_test(Ok(told));
    assert!(crate::limits::ask_now("Codex"), "Codex is asked on the account in use");
    answering
}

#[gpui_kit::test]
fn the_chip_of_the_plan_is_the_account_in_uses_and_the_old_thread_of_another_account_has_none_and_has_its_own_again_when_it_is_in_use(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Claude, "thread-plan-chip");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    // What the agent told is of the account in use, whichever it is (`told_in_test` says it of that one): its plan is nearly gone, which is a chip of the bar.
    let _told = crate::testkit::limits::told_in_test("Claude Code", told_of_the_plan(95, 45, true));
    forget_told();
    let said = vec![hello("Claude Code"), declared_on("claude", "first"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    assert_eq!(chip_of(&view, cx).map(|(five, _)| five), Some(95), "the first account is in use and the Thread is on it: the chip holds what was told");
    let first = drawn(cx, handle, &view);
    assert!(first.contains_key("chat-plan-left"), "and it is drawn: {:?}", names_with(&first, "chat-"));

    // The second account is in use now, and what the agent tells is its plan. The Thread that was begun on the first has a chip of no plan: not the second's numbers under it, and no zero.
    turn_to(&store, Product::Claude, "second");
    assert_eq!(chip_of(&view, cx), None, "the plan in use is not the Thread's: the chip holds nothing");
    let second = drawn(cx, handle, &view);
    assert!(!second.contains_key("chat-plan-left"), "and none is drawn: {:?}", names_with(&second, "chat-"));
    assert!(!second.contains_key("chat-limits"), "and the line under the field is not drawn for it either");

    // The first account is in use again: the same Thread has its chip again.
    turn_to(&store, Product::Claude, "first");
    assert_eq!(chip_of(&view, cx).map(|(five, _)| five), Some(95), "its own again");
    let back = drawn(cx, handle, &view);
    assert!(back.contains_key("chat-plan-left"), "and drawn: {:?}", names_with(&back, "chat-"));
}

#[gpui_kit::test]
fn the_line_under_the_field_is_the_plan_of_the_account_the_thread_runs_on_and_an_old_thread_of_another_has_no_line(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Claude, "thread-plan-line");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    // Plenty is left: that is a quiet line under the field, in a Thread where something was said.
    let _told = crate::testkit::limits::told_in_test("Claude Code", told_of_the_plan(46, 71, false));
    forget_told();
    let said_hello = Event::User { text: "hello".into(), queued: false, files: Vec::new() };
    let said = vec![hello("Claude Code"), declared_on("claude", "first"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }, said_hello];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let first = drawn(cx, handle, &view);
    assert!(first.contains_key("chat-limits"), "the first account is in use and the Thread is on it: {:?}", names_with(&first, "chat-"));
    assert!(!first.contains_key("chat-plan-left"), "plenty left is no chip of the bar");

    turn_to(&store, Product::Claude, "second");
    let second = drawn(cx, handle, &view);
    assert!(!second.contains_key("chat-limits"), "the plan in use is not the Thread's, and no figure of it stands under its field: {:?}", names_with(&second, "chat-"));

    turn_to(&store, Product::Claude, "first");
    let back = drawn(cx, handle, &view);
    assert!(back.contains_key("chat-limits"), "its own again: {:?}", names_with(&back, "chat-"));
}

#[gpui_kit::test]
fn a_thread_that_told_nothing_of_its_account_has_the_chip_of_the_plan_in_use_as_before(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Claude, "thread-plan-chip-undeclared");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let _told = crate::testkit::limits::told_in_test("Claude Code", told_of_the_plan(95, 45, true));
    forget_told();
    // No `Declared` is heard: a program of an older build told nothing of its account.
    let said = vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    assert!(drawn(cx, handle, &view).contains_key("chat-plan-left"), "the first account is in use");
    turn_to(&store, Product::Claude, "second");
    assert!(drawn(cx, handle, &view).contains_key("chat-plan-left"), "the second is in use: the Thread is taken to be on it");
}

#[gpui_kit::test]
fn the_chip_holds_what_the_account_the_thread_runs_on_told_and_the_old_thread_of_the_first_has_none_of_the_seconds_figure_or_plan_name(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "thread-plan-codex-chip");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    // The first account is in use and Codex told that 95 per cent of its 5 hours are used, on the plan `pro`.
    let _first = codex_told_live(95.0, 3000, "pro");
    forget_told();
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex"), declared_on("codex", "first")]);
    assert_eq!(chip_of(&view, cx), Some((95, Some("pro".to_string()))), "the Thread of the account that told has the figure and the plan");

    // The person turns to the second account, which told that 40 per cent are used, on the plan `plus`: not a figure or a plan that the old Thread of the first is shown, and not a zero.
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told_live(40.0, 7000, "plus");
    assert_eq!(chip_of(&view, cx), None, "nothing of the first's plan is known while the second is in use, and nothing of the second's is the Thread's");

    // And back to the first: the chip holds its own again.
    turn_to(&store, Product::Codex, "first");
    let _again = codex_told_live(95.0, 3000, "pro");
    assert_eq!(chip_of(&view, cx), Some((95, Some("pro".to_string()))), "its own again");
}

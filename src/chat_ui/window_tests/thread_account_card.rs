//! The card of the plan that a Thread opens is of the account the Thread runs on, also while the account in use moves to another with the card open (`controls::limits_card::card_for`, `Fallback::account`).
//! The row of the plan in the model's menu opens the card beside a menu that stays where it is when the account moves, so the card is drawn for as long as it is open and must not turn into the other
//! account's: it holds what it knew and has no sign to ask with, and reads afresh when the Thread's own account is in use again. The chip of the bar is not drawn for a Thread that is not on the account in
//! use (`thread_account_plan`), and a card that hangs from it goes with it. The line under the field is the Thread's own in the same way: its ring, its figure, the reset beside them and the card that a
//! press opens say the account that the Thread runs on, where that account used nothing too, and nothing of them stands for a Thread of another.
//!
//! Two accounts that are made up, in a store of the test's own. No agent runs and nothing is asked of one: a stand-in answers what the test said, and the Threads are told by hand what their programs tell
//! (`Declared` names the account that a run was begun on). What the feed does in the moment between a move and its own look at it (it still holds the account that moved away) is held in
//! `limits::thread_account_tests`, with a feed of its own: a window has no such moment to look at, since a build for a test asks the store at once.

use super::message_time::{at, boxes, middle, move_to, pass, size_to};
use super::*;
use crate::sessions::Product;
use crate::testkit::chat_options::fixtures;
use std::rc::Rc;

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
    crate::accounts::add_in(&store, product, "first", 1_800_000_000).unwrap();
    crate::accounts::add_in(&store, product, "second", 1_800_000_000).unwrap();
    store
}

/// The person turns to the account `account` of `product`.
fn turn_to(store: &Path, product: Product, account: &str) {
    crate::accounts::use_profile_in(store, product, account, 1_800_000_000).unwrap();
}

fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

/// The Thread is told to draw again: what it reads of the limits and of the accounts is read when it draws.
fn notify(view: &Entity<ChatView>, cx: &mut TestAppContext) {
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
}

/// What Codex tells when it is asked on the account in use: `five` used of its 5 hours and `week` of its week where it tells one, the plan `plan` where it says one, told `ago` seconds ago. The stand-in
/// answers at once and nothing starts. What is held is given back when it is dropped, so a test holds each answer until its end.
fn codex_told(five: f32, week: Option<f32>, plan: Option<&str>, ago: i64) -> impl Drop {
    codex_told_by(five, week, plan, ago, 3000)
}

/// The same, with the 5 hours resetting `resets` seconds on (the account's own time: two accounts do not reset together).
fn codex_told_by(five: f32, week: Option<f32>, plan: Option<&str>, ago: i64, resets: i64) -> impl Drop {
    let now = crate::limits::now();
    let window = |used: f32, after: i64| crate::limits::Window { used, resets_at: now + after };
    let told = crate::limits::Limits { pools: Vec::new(), five_hour: Some(window(five, resets)), week: week.map(|used| window(used, 4 * 86_400)), month: None, seen_at: now - ago, plan: plan.map(str::to_string) };
    let answering = crate::testkit::limits::answer_in_test(Ok(told));
    assert!(crate::limits::ask_now("Codex"), "Codex is asked on the account in use");
    answering
}

/// What a run says of a frame, for a run with `--nocapture`: where the parts that this file looks at stand, so that what a test saw can be read and set beside the next frame.
fn frame(label: &str, boxes: &Boxes) {
    let mut line = String::new();
    for (name, (x, y, w, h)) in boxes {
        if name.starts_with("chat-limits") || name.starts_with("chat-plan-left") || name.starts_with("chat-model-row-left") {
            line.push_str(&format!(" {name}=[{x:.1},{y:.1},{w:.1},{h:.1}]"));
        }
    }
    eprintln!("{label}:{line}");
}

/// The card is open when its head is drawn: the chip that opens it and the row of the model's menu that opens the same card beside it have no head of their own.
fn is_open(boxes: &Boxes) -> bool {
    boxes.contains_key("chat-plan-left-head-title")
}

/// How many windows the card draws a block for.
fn blocks(boxes: &Boxes) -> usize {
    (0..3).filter(|at| boxes.contains_key(&format!("chat-plan-left-{at}"))).count()
}

/// The window of a Thread of Codex that was begun on `account` (none: its program told nothing of it), with the model's menu to open.
fn codex_thread(cx: &mut TestAppContext, account: Option<&str>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    forget_told();
    let mut said = vec![hello("Codex")];
    said.extend(account.map(|account| declared_on("codex", account)));
    said.push(Event::Settings { items: fixtures::learned(&fixtures::codex()) });
    chat_window(cx, true, said)
}

/// The model's menu opened, and the card of the plan beside it opened from its row: the boxes of what is drawn then.
fn open_the_card_from_the_row(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("chat-plan-left"), "plenty is left: the plan is no chip of the bar: {:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-setting-model");
        let menu = drawn_again(window, cx);
        assert!(menu.contains_key("chat-model-row-left"), "the first menu has the row of the plan: {:?}", names_with(&menu, "chat-model-row"));
        click_on(window, cx, "chat-plan-left");
        drawn_again(window, cx)
    })
}

#[gpui_kit::test]
fn the_card_that_the_row_of_the_plan_opens_keeps_what_its_threads_account_told_while_the_second_is_in_use_and_reads_afresh_when_the_first_is_back(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "card-held");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    // The first account is in use and Codex told, ten minutes ago, that 30 per cent of its 5 hours and 15 of its week are used, on the plan `pro`: plenty is left.
    let _first = codex_told(30.0, Some(15.0), Some("pro"), 600);
    let (_guard, handle, _terminal, view) = codex_thread(cx, Some("first"));
    let open = open_the_card_from_the_row(cx, handle);
    frame("row card, first in use", &open);
    assert!(is_open(&open), "the card of the plan is open: {:?}", names_with(&open, "chat-plan-left"));
    assert_eq!(blocks(&open), 2, "a block for each of the two windows that the first account told: {:?}", names_with(&open, "chat-plan-left"));
    assert!(open.contains_key("chat-plan-left-head-note"), "its plan is beside the name");
    assert!(open.contains_key("chat-plan-left-refresh"), "and the sign is there: the first account is in use and the Thread is on it");

    // The person turns to the second account while the card is open, and Codex tells what that account has: one window, and no plan.
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(80.0, None, None, 0);
    // The feed holds what the second account told, one window and no plan: a card that read the feed by the agent alone would say that.
    let by_agent = crate::limits::said_for("Codex").expect("Codex told on the account in use");
    assert!(by_agent.five.is_some() && by_agent.week.is_none(), "the feed holds the second's reading: {by_agent:?}");
    notify(&view, cx);
    let moved = step(cx, handle, |window, cx| drawn_again(window, cx));
    frame("row card, second in use", &moved);
    assert!(is_open(&moved), "the card is not shut by it: {:?}", names_with(&moved, "chat-plan-left"));
    assert_eq!(blocks(&moved), 2, "it holds the two windows that the Thread's own account told, and not the one that the second told: {:?}", names_with(&moved, "chat-plan-left"));
    assert!(moved.contains_key("chat-plan-left-head-note"), "and the Thread's plan beside the name, not none: {:?}", names_with(&moved, "chat-plan-left"));
    assert!(!moved.contains_key("chat-plan-left-refresh"), "and has no sign: a press on it would ask the second account and put its numbers on this card: {:?}", names_with(&moved, "chat-plan-left"));

    // The first account is in use again, and Codex tells its windows again, a little further on: the card reads them afresh, with the sign.
    turn_to(&store, Product::Codex, "first");
    let _again = codex_told(35.0, Some(20.0), Some("pro"), 0);
    notify(&view, cx);
    let back = step(cx, handle, |window, cx| drawn_again(window, cx));
    assert!(is_open(&back) && blocks(&back) == 2, "the card is open with its two blocks: {:?}", names_with(&back, "chat-plan-left"));
    frame("row card, first back", &back);
    assert!(back.contains_key("chat-plan-left-refresh"), "and the sign is back: {:?}", names_with(&back, "chat-plan-left"));
    // The sign asks again, and what Codex answers (a month as well) is on the card as soon as it is in: the card is the Thread's own and alive.
    let _month = crate::testkit::limits::answer_in_test(Ok(crate::limits::Limits {
        pools: Vec::new(),
        five_hour: Some(crate::limits::Window { used: 36.0, resets_at: crate::limits::now() + 3000 }),
        week: Some(crate::limits::Window { used: 21.0, resets_at: crate::limits::now() + 4 * 86_400 }),
        month: Some(crate::limits::Window { used: 8.0, resets_at: crate::limits::now() + 20 * 86_400 }),
        seen_at: crate::limits::now(),
        plan: Some("pro".to_string()),
    }));
    step(cx, handle, |window, cx| click_on(window, cx, "chat-plan-left-refresh"));
    let asked = step(cx, handle, |window, cx| drawn_again(window, cx));
    frame("row card, asked again", &asked);
    assert!(is_open(&asked) && blocks(&asked) == 3, "the month that Codex said is a third block: {:?}", names_with(&asked, "chat-plan-left"));
    // Escape shuts the card: the keyboard stayed with it through the two moves of the account.
    step(cx, handle, |window, cx| window.press("escape", cx));
    let shut = step(cx, handle, |window, cx| drawn_again(window, cx));
    assert!(!is_open(&shut), "Escape shuts the card: {:?}", names_with(&shut, "chat-plan-left"));
}

#[gpui_kit::test]
fn the_chip_of_the_bar_goes_with_the_account_that_moved_and_the_card_it_opened_with_it_and_a_press_on_the_chip_opens_the_threads_own_card_when_the_account_is_back(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "card-chip");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    // 95 per cent of the 5 hours are used: the plan is nearly gone, which is a chip of the bar.
    let _first = codex_told(95.0, Some(15.0), Some("pro"), 600);
    let (_guard, handle, _terminal, view) = codex_thread(cx, Some("first"));
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-plan-left"), "a plan that is nearly gone is a chip of the bar: {:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-plan-left");
    });
    let open = step(cx, handle, |window, cx| drawn_again(window, cx));
    assert!(is_open(&open) && blocks(&open) == 2, "the card of the first account's plan is open: {:?}", names_with(&open, "chat-plan-left"));
    frame("chip card, first in use", &open);

    // The second account is in use: the Thread's chip is not drawn, and nothing of the card that hung from it is drawn, the second's windows no more than the first's.
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(40.0, None, Some("plus"), 0);
    notify(&view, cx);
    let moved = step(cx, handle, |window, cx| drawn_again(window, cx));
    frame("chip card, second in use", &moved);
    assert!(!moved.contains_key("chat-plan-left"), "no chip for a Thread of the first account: {:?}", names_with(&moved, "chat-"));
    assert!(names_with(&moved, "chat-plan-left").is_empty(), "and no card: {:?}", names_with(&moved, "chat-plan-left"));

    // The first account is in use again: the chip is back with its own words, and a press opens the Thread's own card, afresh.
    turn_to(&store, Product::Codex, "first");
    let _again = codex_told(96.0, Some(15.0), Some("pro"), 0);
    notify(&view, cx);
    let back = step(cx, handle, |window, cx| drawn_again(window, cx));
    assert!(back.contains_key("chat-plan-left"), "the chip is back: {:?}", names_with(&back, "chat-plan-left"));
    // The card that hung from the chip went with it, and what is not drawn keeps no state, so it is shut now; where one did stay, Escape shuts it. Either way a press opens the Thread's own.
    if is_open(&back) {
        step(cx, handle, |window, cx| window.press("escape", cx));
    }
    frame("chip card, first back", &back);
    step(cx, handle, |window, cx| click_on(window, cx, "chat-plan-left"));
    let again = step(cx, handle, |window, cx| drawn_again(window, cx));
    assert!(is_open(&again) && blocks(&again) == 2 && again.contains_key("chat-plan-left-refresh"), "its own card, with the sign: {:?}", names_with(&again, "chat-plan-left"));
    step(cx, handle, |window, cx| window.press("escape", cx));
    let shut = step(cx, handle, |window, cx| drawn_again(window, cx));
    assert!(!is_open(&shut) && shut.contains_key("chat-plan-left"), "Escape shuts it and the chip stays: {:?}", names_with(&shut, "chat-plan-left"));
}

#[gpui_kit::test]
fn the_card_of_a_thread_that_told_nothing_of_its_account_follows_the_account_in_use_as_before(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "card-undeclared");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let _first = codex_told(30.0, Some(15.0), Some("pro"), 600);
    // No `Declared` is heard: a program of an older build told nothing of its account, and is taken to be on the one in use.
    let (_guard, handle, _terminal, view) = codex_thread(cx, None);
    let open = open_the_card_from_the_row(cx, handle);
    assert!(is_open(&open) && blocks(&open) == 2, "the card of the plan is open: {:?}", names_with(&open, "chat-plan-left"));
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(80.0, None, None, 0);
    notify(&view, cx);
    let moved = step(cx, handle, |window, cx| drawn_again(window, cx));
    assert!(is_open(&moved), "the card is open: {:?}", names_with(&moved, "chat-plan-left"));
    assert_eq!(blocks(&moved), 1, "it is the account in use's: the one window that the second told: {:?}", names_with(&moved, "chat-plan-left"));
    assert!(moved.contains_key("chat-plan-left-refresh"), "and has the sign: {:?}", names_with(&moved, "chat-plan-left"));
}

/// What the chip of the plan holds for the Thread now (`setup`): none where it holds no chip.
fn chip_of(view: &Entity<ChatView>, cx: &mut TestAppContext) -> Option<crate::chat_ui::cards::LeftChip> {
    cx.update(|cx| view.read(cx).setup(cx).left)
}

#[gpui_kit::test]
fn the_words_that_the_chip_and_its_tip_say_are_of_the_account_the_thread_runs_on_also_when_its_program_tells_it_late(cx: &mut TestAppContext) {
    let store = two_accounts(Product::Codex, "card-late");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    // The second account is in use, with 92 per cent of its 5 hours used (a plan that is nearly gone is a chip of the bar); the Thread has been drawn without being told what account it runs on.
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told(92.0, None, Some("plus"), 0);
    let (_guard, handle, terminal, view) = codex_thread(cx, None);
    let before = chip_of(&view, cx).expect("a program that told nothing of its account is taken to be on the one in use: its plan is the Thread's");
    assert!(before.tip.starts_with("5-hour: 8% left") && before.words.starts_with("8% left"), "what the chip and its tip say is the second's: {before:?}");
    assert_eq!(before.account, None);
    let drawn = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(drawn.contains_key("chat-plan-left"), "and the chip is drawn: {:?}", names_with(&drawn, "chat-"));

    // The program tells late that it was begun on the first account: the chip, its words and its tip are gone at once, and none of the second's is left on them.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[declared_on("codex", "first")], cx)));
    assert!(chip_of(&view, cx).is_none(), "the plan in use is not the Thread's");
    notify(&view, cx);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(!boxes.contains_key("chat-plan-left"), "and the chip is not drawn: {:?}", names_with(&boxes, "chat-"));

    // The first account is in use: the Thread's own plan is told, with the account that the card holds to.
    turn_to(&store, Product::Codex, "first");
    let _first = codex_told(97.0, Some(15.0), Some("pro"), 0);
    let own = chip_of(&view, cx).expect("its own plan, now that the first account is in use");
    assert!(own.tip.starts_with("5-hour: 3% left") && own.words.starts_with("3% left"), "what the chip and its tip say is the first's: {own:?}");
    assert_eq!(own.account.as_deref(), Some("first"));
}

#[gpui_kit::test]
fn the_state_that_the_line_under_the_field_says_of_the_agent_is_the_account_in_uses_and_a_thread_of_another_account_has_none_of_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let store = two_accounts(Product::Codex, "card-state");
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    forget_told();
    let said_hello = Event::User { text: "hello".into(), queued: false, files: Vec::new() };
    let said = vec![hello("Codex"), declared_on("codex", "first"), Event::Settings { items: fixtures::learned(&fixtures::codex()) }, said_hello];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    size_to(cx, handle, 860.0, 760.0);
    // The window knows that the agent asks for a sign-in, and the agent has told no numbers: the Thread says so under its field, where the list beside the panes has no line for the agent.
    let here = crate::limits::at_hand::Here { in_list: false, signed_out: true, on: true };
    cx.update(|cx| view.update(cx, |view, _| view.set_list_limits_source(Rc::new(move |_: &str, _: &gpui_kit::App| here))));
    pass(cx, handle, &view, 500);
    let first = boxes(cx, handle);
    assert!(first.contains_key("chat-limits"), "the first account is in use and the Thread is on it: it says that the agent asks for a sign-in: {:?}", names_with(&first, "chat-limit"));

    // The second account is in use, and it is the one that asks for a sign-in: the Thread of the first account is not the one that is signed out, and says nothing of it.
    turn_to(&store, Product::Codex, "second");
    pass(cx, handle, &view, 500);
    assert_eq!(crate::limits::at_hand::standing_of("Codex", true), Some(crate::limits::at_hand::Kind::SignIn), "by the agent alone the state is a sign-in: it is the second's, and the Thread's line must not say it");
    let second = boxes(cx, handle);
    assert!(!second.contains_key("chat-limits"), "the state is the second account's, and the Thread is on the first: {:?}", names_with(&second, "chat-limit"));

    // The first account is in use again: its own state, as before.
    turn_to(&store, Product::Codex, "first");
    pass(cx, handle, &view, 500);
    let back = boxes(cx, handle);
    assert!(back.contains_key("chat-limits"), "its own again: {:?}", names_with(&back, "chat-limit"));
}

/// What the line under the field is made of, by the names of its parts: the whole of it, its ring, its figure and the period beside it.
const LINE: [&str; 4] = ["chat-limits", "chat-limits-ring", "chat-limits-window-0", "chat-limits-period"];

fn line_parts(found: &Boxes) -> Vec<Option<(f32, f32, f32, f32)>> {
    LINE.iter().map(|name| found.get(*name).copied()).collect()
}

/// How many windows the card that the line opens draws a block for.
fn line_blocks(found: &Boxes) -> usize {
    (0..3).filter(|window| found.contains_key(&format!("chat-limits-card-{window}"))).count()
}

/// The figure that the line says for the Thread and when its window resets, as the Thread holds them for the account it runs on: none where it holds no plan.
fn figure_of(view: &Entity<ChatView>, cx: &mut TestAppContext) -> Option<(u32, String)> {
    let chip = chip_of(view, cx)?;
    chip.said.five.as_ref().map(|part| (part.percent, part.resets_in.clone()))
}

/// A Thread of Codex that was begun on the first account, which is in use, and what its line under the field and the card that the line opens say while the second account comes into use and the first
/// is back: the first used `first` per cent of its 5 hours and the second `second`, and the two reset at times of their own. The ring, the figure, the plan, the reset and the sign of the card are the first's
/// as long as the first is in use, nothing of them is drawn while the second is, and nothing moves when the pointer rests on the line.
fn through_the_switch(cx: &mut TestAppContext, label: &str, first: f32, second: f32) {
    let _clock = crate::widgets::step_clock_in_test();
    let store = two_accounts(Product::Codex, label);
    let _held = crate::testkit::accounts::accounts_dir_for_test(&store);
    let _first = codex_told_by(first, Some(first / 2.0), Some("pro"), 0, 3030);
    forget_told();
    let said_hello = Event::User { text: "hello".into(), queued: false, files: Vec::new() };
    let said = vec![hello("Codex"), declared_on("codex", "first"), Event::Settings { items: fixtures::learned(&fixtures::codex()) }, said_hello];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 500);

    // The first account is in use: the line under the field has its ring and its figure.
    let at_rest = boxes(cx, handle);
    let rest = line_parts(&at_rest);
    frame(&format!("{label}: line, first in use"), &at_rest);
    assert!(rest.iter().all(Option::is_some), "the line, its ring, its figure and its period are drawn: {:?}", names_with(&at_rest, "chat-limits"));
    let own = figure_of(&view, cx).expect("the plan of the first account, which is in use and is the Thread's");
    assert_eq!(own.0, first as u32, "the figure that the ring stands for is the first account's: {own:?}");
    // A pointer that rests on the line moves nothing of it, before its tip comes and after.
    let (x, y) = middle(at(&at_rest, "chat-limits"));
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 800);
    assert_eq!(line_parts(&boxes(cx, handle)), rest, "the pointer on the line moves none of its parts");
    frame(&format!("{label}: line, pointer on it"), &boxes(cx, handle));

    // A press opens the card over the line: a block for each window, and the sign that asks again.
    step(cx, handle, |window, cx| click_on(window, cx, "chat-limits"));
    let open = step(cx, handle, |window, cx| drawn_again(window, cx));
    assert!(open.contains_key("chat-limits-card-head-title") && line_blocks(&open) == 2, "the card of the first account's plan is open: {:?}", names_with(&open, "chat-limits-card"));
    assert!(open.contains_key("chat-limits-card-refresh"), "and has the sign: {:?}", names_with(&open, "chat-limits-card"));
    frame(&format!("{label}: line card, open"), &open);

    // The second account comes into use while the card is open, and Codex tells what that one has used and when it resets. The Thread is not on it: the line, its ring and the card that hangs from
    // them are gone, and nothing of the second's figure or reset is drawn in their place.
    turn_to(&store, Product::Codex, "second");
    let _second = codex_told_by(second, Some(second / 2.0), Some("plus"), 0, 9030);
    notify(&view, cx);
    let moved = step(cx, handle, |window, cx| drawn_again(window, cx));
    frame(&format!("{label}: line, second in use"), &moved);
    assert!(names_with(&moved, "chat-limits").is_empty(), "no line, no ring, no card and no sign for a Thread of the first account: {:?}", names_with(&moved, "chat-limits"));
    assert!(figure_of(&view, cx).is_none(), "the Thread holds no figure of the account in use");
    let in_use = crate::limits::said_for("Codex").and_then(|said| said.five).map(|part| (part.percent, part.resets_in));
    assert_eq!(in_use.as_ref().map(|figure| figure.0), Some(second as u32), "what the feed holds is the second's");
    assert_ne!(in_use.map(|figure| figure.1), Some(own.1.clone()), "and its 5 hours reset at another time, so that what stands equal below is not by chance");

    // The first account is in use again: the line is where it was, with the first's ring, figure and reset, and a press opens the card afresh.
    turn_to(&store, Product::Codex, "first");
    let _again = codex_told_by(first, Some(first / 2.0), Some("pro"), 0, 3030);
    notify(&view, cx);
    let back = step(cx, handle, |window, cx| drawn_again(window, cx));
    frame(&format!("{label}: line, first back"), &back);
    assert_eq!(line_parts(&back), rest, "the line is back where it was, with its ring and its figure");
    // The card that hung from the line went with it and is shut now (what is not drawn keeps no state); where one did stay, Escape shuts it. Either way a press opens the Thread's own.
    if back.contains_key("chat-limits-card-head-title") {
        step(cx, handle, |window, cx| window.press("escape", cx));
    }
    assert_eq!(figure_of(&view, cx), Some(own), "the first account's figure and the first account's reset, as before the second came into use");
    step(cx, handle, |window, cx| click_on(window, cx, "chat-limits"));
    let again = step(cx, handle, |window, cx| drawn_again(window, cx));
    frame(&format!("{label}: line card, opened again"), &again);
    assert!(again.contains_key("chat-limits-card-head-title") && line_blocks(&again) == 2 && again.contains_key("chat-limits-card-refresh"), "its own card, with the sign: {:?}", names_with(&again, "chat-limits-card"));
    step(cx, handle, |window, cx| window.press("escape", cx));
    let shut = step(cx, handle, |window, cx| drawn_again(window, cx));
    assert!(!shut.contains_key("chat-limits-card-head-title") && shut.contains_key("chat-limits"), "Escape shuts the card and the line stays: {:?}", names_with(&shut, "chat-limits"));
}

#[gpui_kit::test]
fn the_ring_the_figure_and_the_card_of_the_line_under_the_field_are_the_threads_own_at_nothing_used_and_through_a_switch_to_an_account_that_used_much(cx: &mut TestAppContext) {
    through_the_switch(cx, "card-line-zero", 0.0, 70.0);
}

#[gpui_kit::test]
fn the_ring_the_figure_and_the_card_of_the_line_under_the_field_are_the_threads_own_through_a_switch_to_an_account_that_used_nothing(cx: &mut TestAppContext) {
    through_the_switch(cx, "card-line-other-zero", 70.0, 0.0);
}

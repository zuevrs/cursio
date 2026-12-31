//! The card of the plan's limits that the chip after the model opens (`design39_rich_cards_modes_limits_hover`, the owner's picture of MonoCode's limits popover): the agent's
//! name with its plan beside it, a block for each window it told (one line of `N% used` with when it resets at its right, a thin bar under the line, the period under the bar, and no second figure of the same
//! window), the one foot that says when it told, the height the window was told before it opened, and the way back with Escape. No agent runs: the Thread is told by hand, and what the agent told of its plan is
//! what the test says it told.

use super::*;
use crate::testkit::chat_options::fixtures;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// What an agent told: this much of the 5 hours and of the week used, the week at a pace that runs it out before it is over where `week_over` is.
fn told_of_the_plan(five: u32, week: u32, week_over: bool) -> crate::limits::Said {
    let part = |percent: u32, pace: crate::limits::Pace| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace, resets_in: "3h 30m".into(), at: "17:00".into() };
    let week_pace = if week_over { crate::limits::Pace::Over } else { crate::limits::Pace::On };
    crate::limits::Said { pools: Vec::new(), five: Some(part(five, crate::limits::Pace::On)), week: Some(part(week, week_pace)), month: None, resets: Some("17:00".into()), old: None }
}

fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

/// The card is open when its head is drawn: the chip that opens it and the row of the model's menu that opens the same card beside it have no head of their own.
fn is_open(boxes: &Boxes) -> bool {
    boxes.contains_key("chat-plan-left-head-title")
}

/// The same for the card that the line under the field opens (`limits_strip`): its parts are named `chat-limits-card-...`.
fn line_card_is_open(boxes: &Boxes) -> bool {
    boxes.contains_key("chat-limits-card-head-title")
}

/// Something was said in the Thread: the line under the field is never in the empty one.
fn said_hello() -> Event {
    Event::User { text: "hello".into(), queued: false, files: Vec::new() }
}

#[gpui_kit::test]
fn a_press_on_the_plan_chip_opens_the_card_of_what_the_agent_told_a_block_for_each_window_within_the_height_the_window_was_told(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Claude Code", told_of_the_plan(95, 45, true));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-plan-left"), "a plan that is nearly gone is a chip of the bar: {:?}", names_with(&boxes, "chat-"));
        assert!(!is_open(&boxes), "and the card is not open before it is pressed");
        click_on(window, cx, "chat-plan-left");
    });
    step(cx, handle, |window, cx| {
        let open = drawn_again(window, cx);
        assert!(is_open(&open), "the card of the plan is open: {:?}", names_with(&open, "chat-plan-left"));
        // The first window the agent told is the first block, and the second the second, whatever the windows are.
        for at in 0..2 {
            for part in ["", "-title", "-used", "-bar", "-resets"] {
                let name = format!("chat-plan-left-{at}{part}");
                assert!(open.contains_key(&name), "{name} is drawn: {:?}", names_with(&open, "chat-plan-left"));
            }
            // MENDED to the new fact: a block said the window twice, `N% used` and `N% remaining`; it says ONE figure, and what is left is not drawn.
            assert!(!open.contains_key(&format!("chat-plan-left-{at}-left")), "a window is one figure: {:?}", names_with(&open, "chat-plan-left"));
        }
        assert!(!open.contains_key("chat-plan-left-2"), "the agent told two windows and the card has two blocks");
        let (first, second) = (open["chat-plan-left-0"], open["chat-plan-left-1"]);
        assert!(first.1 + first.3 <= second.1 + 0.5, "the blocks are one under the other: {first:?} {second:?}");
        assert!((first.2 - second.2).abs() <= 0.5, "and as wide as each other: {first:?} {second:?}");
        // The bar stands inside its section. DELETED: `the bar is six points thick` pinned the look of the bar that the thin one (four points, as thin as the ring of the same window at the foot of the tab list) replaces.
        let (bar, block) = (open["chat-plan-left-0-bar"], first);
        // DELETED with the frame: `inside the block's padding` pinned the room of the frame that each window had; a section has no frame and no padding of its own.
        assert!(bar.0 >= block.0 - 0.5 && bar.0 + bar.2 <= block.0 + block.2 + 0.5, "inside its section: {bar:?} {block:?}");
        // MENDED to the new fact: the first line of a block is its ONE figure at the left and when it resets at the right of the same line (the clock goes whole to a second line where there is no room), the bar
        // is under that line and as wide as the block, and the period is under the bar, muted; nothing stands under the period but the pace line where there is one.
        let (title, used, resets) = (open["chat-plan-left-0-title"], open["chat-plan-left-0-used"], open["chat-plan-left-0-resets"]);
        assert!(used.0 + used.2 <= resets.0 + 0.5 && (used.1 - resets.1).abs() <= 6.0, "the figure, then when it resets, on one line: {used:?} {resets:?}");
        assert!(resets.0 + resets.2 <= block.0 + block.2 + 0.5, "when it resets ends inside its block at the right: {resets:?} {block:?}");
        assert!(bar.1 >= used.1 + used.3 - 0.5 && bar.1 >= resets.1 + resets.3 - 0.5, "the figure and when it resets are over the bar: {used:?} {resets:?} {bar:?}");
        assert!(title.1 >= bar.1 + bar.3 - 0.5, "the period is under the bar: {title:?} {bar:?}");
        // The head: the agent's name above the first block, with the plan after it where the agent says one; when it told is said once at the foot and not in the head.
        let (head, note) = (open["chat-plan-left-head-title"], open.get("chat-plan-left-head-note"));
        assert!(head.1 + head.3 <= first.1, "the head is over the blocks: {head:?} {first:?}");
        assert!(note.is_none(), "an agent that says no plan has nothing beside its name: {note:?}");
        assert!(!open.contains_key("chat-plan-left-updated"), "and one whose time of telling is not known has no foot: {:?}", names_with(&open, "chat-plan-left"));
        // The height the window was told before the menu opened is never short of the card that is drawn (a menu that is told too little is put over the head of the pane).
        let (_, tall) = view.read(cx).open_menu().expect("the chip told the window how tall its menu is");
        let (top, foot) = (head.1, second.1 + second.3);
        assert!(foot - top <= tall - 10.0 + 0.5, "the plan says {tall} points with the air of the menu, the card is {} tall", foot - top);
    });
    step(cx, handle, |window, cx| {
        window.press("escape", cx);
    });
    step(cx, handle, |window, cx| {
        let shut = drawn_again(window, cx);
        assert!(!is_open(&shut) && !shut.contains_key("chat-plan-left-0"), "Escape shuts it: {:?}", names_with(&shut, "chat-plan-left"));
        assert!(shut.contains_key("chat-plan-left"), "and the chip stays");
    });
}

#[gpui_kit::test]
fn the_card_of_an_agent_that_told_one_window_has_one_block_and_the_row_of_the_plan_in_the_models_menu_opens_the_same_card_beside_it(cx: &mut TestAppContext) {
    let only_five = crate::limits::Said { week: None, ..told_of_the_plan(30, 0, false) };
    let _told = crate::testkit::limits::told_in_test("Claude Code", only_five);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("chat-plan-left"), "plenty left is no chip of the bar: {:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-setting-model");
        let first = drawn_again(window, cx);
        assert!(first.contains_key("chat-model-row-left"), "the first menu has the row of the plan");
        click_on(window, cx, "chat-plan-left");
        let open = drawn_again(window, cx);
        assert!(is_open(&open), "the row opens the card beside the menu: {:?}", names_with(&open, "chat-plan-left"));
        assert!(open.contains_key("chat-plan-left-0") && !open.contains_key("chat-plan-left-1"), "a block for the one window told: {:?}", names_with(&open, "chat-plan-left"));
    });
}

#[gpui_kit::test]
fn a_thread_with_plenty_left_has_the_plan_as_a_quiet_line_under_the_field_and_a_press_opens_the_same_card_over_it(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Claude Code", told_of_the_plan(46, 71, false));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }, said_hello()]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-limits"), "a plan with plenty left is a line under the field: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-plan-left"), "and no chip of the bar: {:?}", names_with(&boxes, "chat-plan"));
        let (line, field) = (boxes["chat-limits"], boxes["chat-field"]);
        assert!(line.1 >= field.1 + field.3 - 0.5, "the line stands under the field: {line:?} {field:?}");
        click_on(window, cx, "chat-limits");
    });
    step(cx, handle, |window, cx| {
        let open = drawn_again(window, cx);
        assert!(line_card_is_open(&open), "a press opens the card of the plan: {:?}", names_with(&open, "chat-limits"));
        assert!(open.contains_key("chat-limits-card-0") && open.contains_key("chat-limits-card-1"), "a block for each window told: {:?}", names_with(&open, "chat-limits-card"));
        assert!(!open.contains_key("chat-plan-left-0"), "the card of the line has its own names, the chip's are not drawn: {:?}", names_with(&open, "chat-plan-left"));
        let (line, last) = (open["chat-limits"], open["chat-limits-card-1"]);
        assert!(last.1 + last.3 <= line.1 + 0.5, "the card opens over the line, upwards: {last:?} {line:?}");
    });
}

#[gpui_kit::test]
fn the_line_is_not_there_where_the_chip_stands_in_the_bar_or_the_agent_told_nothing_and_is_there_in_the_empty_thread(cx: &mut TestAppContext) {
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", told_of_the_plan(95, 45, true));
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }, said_hello()]);
        step(cx, handle, |window, cx| {
            let boxes = drawn_at(window, cx, 860.0);
            assert!(boxes.contains_key("chat-plan-left"), "a plan that is nearly gone is a chip of the bar: {:?}", names_with(&boxes, "chat-"));
            assert!(!boxes.contains_key("chat-limits"), "and then the line does not say it twice: {:?}", names_with(&boxes, "chat-"));
        });
    }
    {
        // A plan with plenty left, but no word said in the Thread. MENDED to the new fact: the line comes with the Thread, the empty one too (`limits_strip::plan`), and no window crosses a number for it.
        let _told = crate::testkit::limits::told_in_test("Claude Code", told_of_the_plan(46, 71, false));
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
        step(cx, handle, |window, cx| {
            let boxes = drawn_at(window, cx, 860.0);
            assert!(boxes.contains_key("chat-limits"), "the empty Thread has the line: {:?}", names_with(&boxes, "chat-"));
        });
    }
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }, said_hello()]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("chat-limits") && !boxes.contains_key("chat-footer-bar"), "an agent that told nothing has no line: {:?}", names_with(&boxes, "chat-footer"));
    });
}

/// What Codex says when it is asked: `five` and `week` used, and the month where one is given, told `ago` seconds ago, all resetting in the future.
fn asked_of_codex(five: f32, week: f32, month: Option<f32>, ago: i64) -> crate::limits::Limits {
    let now = crate::limits::now();
    let window = |used: f32, after: i64| crate::limits::Window { used, resets_at: now + after };
    crate::limits::Limits {
        pools: Vec::new(),
        five_hour: Some(window(five, 3600)),
        week: Some(window(week, 4 * 86_400)),
        month: month.map(|used| window(used, 20 * 86_400)),
        seen_at: now - ago,
        plan: Some("plus".to_string()),
    }
}

#[gpui_kit::test]
fn the_card_of_codex_has_a_sign_that_asks_again_and_the_numbers_it_brings_are_on_the_card_at_once_and_the_card_of_claude_code_has_none(cx: &mut TestAppContext) {
    {
        let _told = crate::testkit::limits::told_in_test("Claude Code", told_of_the_plan(95, 45, true));
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
        step(cx, handle, |window, cx| {
            drawn_at(window, cx, 860.0);
            click_on(window, cx, "chat-plan-left");
        });
        step(cx, handle, |window, cx| {
            let open = drawn_again(window, cx);
            assert!(is_open(&open), "the card is open: {:?}", names_with(&open, "chat-plan-left"));
            assert!(!open.contains_key("chat-plan-left-refresh"), "Claude Code tells its limits in its status line and has nothing to ask: {:?}", names_with(&open, "chat-plan-left"));
            window.press("escape", cx);
        });
    }
    // Codex told, a while ago, that its 5 hours are nearly gone: the chip of the bar, and the card with the sign.
    let _first = crate::testkit::limits::answer_in_test(Ok(asked_of_codex(95.0, 15.0, None, 600)));
    assert!(crate::limits::ask_now("Codex"), "what the sign would have brought is what stands on the card now");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex"), Event::Settings { items: fixtures::learned(&fixtures::codex()) }]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-plan-left"), "a plan that is nearly gone is a chip of the bar: {:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-plan-left");
    });
    step(cx, handle, |window, cx| {
        let open = drawn_again(window, cx);
        assert!(is_open(&open), "the card is open: {:?}", names_with(&open, "chat-plan-left"));
        assert!(open.contains_key("chat-plan-left-refresh"), "the card of Codex has the sign: {:?}", names_with(&open, "chat-plan-left"));
        assert!(open.contains_key("chat-plan-left-head-note"), "the plan is beside the name");
        assert!(open.contains_key("chat-plan-left-updated"), "and the foot says how long ago it was told, once");
        let (foot, last) = (open["chat-plan-left-updated"], open["chat-plan-left-1"]);
        assert!(foot.1 >= last.1 + last.3 - 0.5, "the foot is under the last block: {foot:?} {last:?}");
        assert!(open.contains_key("chat-plan-left-1") && !open.contains_key("chat-plan-left-2"), "two windows were told: {:?}", names_with(&open, "chat-plan-left"));
        let (head, sign) = (open["chat-plan-left-head-title"], open["chat-plan-left-refresh"]);
        assert!((sign.1 - head.1).abs() <= 16.0 && sign.0 > head.0 + head.2, "the sign is at the head's right end, on its line: {sign:?} {head:?}");
        assert!((sign.2 - 24.0).abs() <= 0.5 && (sign.3 - 24.0).abs() <= 0.5, "an icon button of 24 points: {sign:?}");
    });
    // Asked again, Codex says a month as well: the card has a block for it as soon as the answer is in (nothing is started: the answer is the test's own).
    let _second = crate::testkit::limits::answer_in_test(Ok(asked_of_codex(97.0, 15.0, Some(8.0), 0)));
    step(cx, handle, |window, cx| {
        click_on(window, cx, "chat-plan-left-refresh");
    });
    step(cx, handle, |window, cx| {
        let after = drawn_again(window, cx);
        assert!(is_open(&after), "the card stays open while it is refreshed: {:?}", names_with(&after, "chat-plan-left"));
        assert!(after.contains_key("chat-plan-left-2"), "the month Codex said is a third block: {:?}", names_with(&after, "chat-plan-left"));
        assert_eq!(crate::testkit::limits::ask_state(), crate::limits::Ask::Idle, "and the sign is as it was");
    });
    // Asked once more, Codex is not signed in: the foot says so, in the place of the age, and the numbers stay.
    let _third = crate::testkit::limits::answer_in_test(Err(crate::testkit::limits::Failure::SignIn));
    step(cx, handle, |window, cx| {
        click_on(window, cx, "chat-plan-left-refresh");
    });
    step(cx, handle, |window, cx| {
        let failed = drawn_again(window, cx);
        assert_eq!(crate::testkit::limits::ask_state(), crate::limits::Ask::Failed("Sign in to Codex to refresh".to_string()));
        assert!(failed.contains_key("chat-plan-left-updated") && failed.contains_key("chat-plan-left-2"), "the foot says why, and what was told is still there: {:?}", names_with(&failed, "chat-plan-left"));
    });
}

/// What an agent told, for the pace line: the five hours nearly gone (the chip of the bar is there and opens the card), and the week `week` per cent used with `resets_in` to go, marked as going
/// faster than its time where `over` is (as `limits::pace` marks it).
fn told_with_a_week(week: u32, resets_in: &str, over: bool) -> crate::limits::Said {
    let part = |percent: u32, pace: crate::limits::Pace, resets_in: &str| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace, resets_in: resets_in.into(), at: "17:00".into() };
    let pace = if over { crate::limits::Pace::Over } else { crate::limits::Pace::On };
    crate::limits::Said { pools: Vec::new(), five: Some(part(95, crate::limits::Pace::On, "1h")), week: Some(part(week, pace, resets_in)), month: None, resets: Some("17:00".into()), old: None }
}

/// The boxes of the card that the chip of the bar opens for an agent that told `said`, and how tall the window told the menu to be before it opened.
fn open_card_of(cx: &mut TestAppContext, said: crate::limits::Said) -> (Boxes, f32) {
    let _told = crate::testkit::limits::told_in_test("Claude Code", said);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }]);
    step(cx, handle, |window, cx| {
        drawn_at(window, cx, 860.0);
        click_on(window, cx, "chat-plan-left");
    });
    step(cx, handle, |window, cx| {
        let open = drawn_again(window, cx);
        let (_, tall) = view.read(cx).open_menu().expect("the chip told the window how tall its menu is");
        (open, tall)
    })
}

#[gpui_kit::test]
fn a_window_that_goes_faster_than_its_time_has_a_line_of_when_it_is_full_in_its_block_and_the_height_the_window_was_told_holds_it(cx: &mut TestAppContext) {
    // The week is half gone (3d 12h are left) and 80% of it is used: it is full in 21 hours. The five hours are not marked as going faster than their time and have no such line.
    let (open, tall) = open_card_of(cx, told_with_a_week(80, "3d 12h", true));
    assert!(is_open(&open), "the card of the plan is open: {:?}", names_with(&open, "chat-plan-left"));
    assert!(open.contains_key("chat-plan-left-1-pace"), "the week's block has the line: {:?}", names_with(&open, "chat-plan-left-1"));
    assert!(!open.contains_key("chat-plan-left-0-pace"), "and the block of the five hours has none: {:?}", names_with(&open, "chat-plan-left-0"));
    // The line stands inside its own block, under the line of the period.
    let (block, title, line) = (open["chat-plan-left-1"], open["chat-plan-left-1-title"], open["chat-plan-left-1-pace"]);
    assert!(line.1 >= title.1 + title.3 - 0.5, "the line is under the period: {line:?} {title:?}");
    assert!(line.1 + line.3 <= block.1 + block.3 + 0.5, "and inside the block: {line:?} {block:?}");
    // The height that the window was told before the menu opened still holds the card that is drawn, the line of the block with it.
    let head = open["chat-plan-left-head-title"];
    let drawn = block.1 + block.3 - head.1;
    assert!(drawn <= tall - 10.0 + 0.5, "the plan says {tall} points with the air of the menu, the card is {drawn} tall");
}

#[gpui_kit::test]
fn the_block_has_no_pace_line_where_the_numbers_do_not_say_when_the_window_is_full_or_it_is_not_marked_as_going_faster(cx: &mut TestAppContext) {
    // Marked as going faster than its time, but a tenth used with half of the week gone is no pace that says when: the block has no line (the card says what it always said, once, under the blocks).
    let (marked, _) = open_card_of(cx, told_with_a_week(10, "3d 12h", true));
    assert!(marked.contains_key("chat-plan-left-1") && !marked.contains_key("chat-plan-left-1-pace"), "no line in the block: {:?}", names_with(&marked, "chat-plan-left-1"));
    // The numbers of the first test in a window that is not marked: the line follows the dot beside the figure, and says nothing where the dot is not.
    let (plain, _) = open_card_of(cx, told_with_a_week(80, "3d 12h", false));
    assert!(plain.contains_key("chat-plan-left-1") && !plain.contains_key("chat-plan-left-1-pace"), "no line in the block: {:?}", names_with(&plain, "chat-plan-left-1"));
}

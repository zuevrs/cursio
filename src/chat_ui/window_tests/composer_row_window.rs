//! The row of the card as the window draws it and a hand uses it: the mode, a row of the model's first menu whose list is three levels and the switch of the plan, the ring of the context, the door that the
//! Thread gives the head of the pane to say where it works, and the line that says the folder is on another branch than the Thread. What each is made from is data and is
//! tested with no window in `tests/composer_row_rule.rs`; these read what the window draws of it and what a press does. No agent runs: the Thread is told by hand.

use super::*;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::branch_chip::{BranchChip, BranchTone, WhereNow};
use crate::chat_ui::calm::{self, RingTone};
use std::cell::RefCell;
use std::rc::Rc;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// One step of a hand, in an update of the window of its own (a menu is gone after the update that shut it).
pub(super) fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    step(cx, handle, drawn_again)
}

pub(super) fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    step(cx, handle, |window, cx| click_on(window, cx, name));
}

fn shut(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    step(cx, handle, close_menu);
}

/// The list of the mode, opened as a hand opens it (the owner's A1399): the chip of the model, and the row `Mode` of its first menu.
fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    step(cx, handle, |window, cx| {
        open_mode_menu(window, cx);
    });
}

/// What Claude Code says of itself with the mode `mode` on, as the Thread learns it.
fn claude_in(mode: &str) -> Event {
    let mut said = fixtures::claude_code();
    let option = said["configOptions"].as_array_mut().and_then(|options| options.iter_mut().find(|option| option["id"] == "mode")).expect("Claude has a mode");
    option["currentValue"] = mode.into();
    Event::Settings { items: fixtures::learned(&said) }
}

fn row_name(option: &str, value: &str) -> String {
    format!("chat-setting-{option}-{}", crate::probe::slug(value, || "value".to_string()))
}

/// A Thread of Claude Code in a window `width` wide, with the mode `mode` on: the window, what it draws, and the Thread.
fn claude_at(cx: &mut TestAppContext, mode: &str, width: f32) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Boxes) {
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), claude_in(mode)]);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, width));
    (guard, handle, terminal, view, boxes)
}

// ---- the mode

#[gpui_kit::test]
fn the_mode_is_a_row_of_the_first_menu_for_the_usual_too_and_its_list_is_three_levels_and_a_switch_that_ask_the_agent_for_its_own_values(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, boxes) = claude_at(cx, "default", 860.0);
    // (Mended to the new fact, the owner's A1399: the mode is no chip of the card's row, and the usual leaves no mark on the chip of the model.)
    assert!(!boxes.contains_key("chat-opt-mode") && !boxes.contains_key("chat-setting-mode") && !boxes.contains_key("chat-opt-mode-mark"), "{:?}", names_with(&boxes, "chat-"));
    click(cx, handle, "chat-setting-model");
    let first = seen(cx, handle);
    assert_eq!(first["chat-opt-mode"], first["chat-model-row-mode"], "the row of the first menu is known by the name that the chip had: {:?}", names_with(&first, "chat-"));
    shut(cx, handle);
    open_list(cx, handle);
    let open = seen(cx, handle);
    let rows: Vec<_> =
        ["default", "acceptEdits", "bypassPermissions"].iter().map(|value| (*value, *open.get(&row_name("mode", value)).unwrap_or_else(|| panic!("a row of {value}: {:?}", names_with(&open, "chat-setting-mode-"))))).collect();
    assert!(rows[0].1.1 < rows[1].1.1 && rows[1].1.1 < rows[2].1.1, "from the most careful to the freest: {rows:?}");
    let plan = *open.get(&row_name("mode", "plan")).unwrap_or_else(|| panic!("the row of the plan: {:?}", names_with(&open, "chat-")));
    assert!(plan.1 - (rows[2].1.1 + rows[2].1.3) > 4.0, "a hairline before the plan: {:?} {plan:?}", rows[2].1);
    assert!(open.contains_key("chat-access-plan-track"), "the plan is a switch: {:?}", names_with(&open, "chat-access-"));
    // Mended to the new fact: the menu carries every value the agent has, so Claude's `dontAsk`, which is no level, is a row of its own under the levels (the chip had no door to it).
    assert!(
        names_with(&open, "chat-setting-mode-").len() == 5,
        "three levels, the value that is no level, and the plan: {:?}",
        names_with(&open, "chat-setting-mode-")
    );
    forget_told();
    click(cx, handle, &row_name("mode", "acceptEdits"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "acceptEdits".into() }], "the agent is asked for its own word of the level");
    let after = seen(cx, handle);
    assert!(!after.contains_key(&row_name("mode", "acceptEdits")), "a choice shuts the menu: {:?}", names_with(&after, "chat-setting-mode-"));
}

#[gpui_kit::test]
fn a_value_of_the_mode_that_is_no_level_is_a_row_under_the_levels_and_the_thread_goes_to_it_and_back_through_the_chip(cx: &mut TestAppContext) {
    // Claude Code in `dontAsk`, which the table of levels has no level for: the chip says the agent's own word, and the menu has a row for it (checked) under the three levels, before the
    // hairline of the plan. Choosing a level goes back; and from a level the row goes to it again, which was no door at all while the menu listed the levels only.
    let (_guard, handle, terminal, _view, _boxes) = claude_at(cx, "dontAsk", 860.0);
    open_list(cx, handle);
    let open = seen(cx, handle);
    let own = *open.get(&row_name("mode", "dontAsk")).unwrap_or_else(|| panic!("a row of dontAsk, the value that is on: {:?}", names_with(&open, "chat-setting-mode-")));
    let (freest, plan) = (open[&row_name("mode", "bypassPermissions")], open[&row_name("mode", "plan")]);
    assert!(own.1 > freest.1 + freest.3 - 1.0, "under the levels: {own:?} {freest:?}");
    assert!(plan.1 > own.1 + own.3, "and over the plan, which stays the last: {own:?} {plan:?}");
    assert_eq!(names_with(&open, "chat-setting-mode-").len(), 5, "three levels, the value of the agent's own, and the plan: {:?}", names_with(&open, "chat-setting-mode-"));
    forget_told();
    click(cx, handle, &row_name("mode", "default"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "default".into() }], "a level chosen takes the Thread back from it");
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_in("default")], cx));
        drawn_at(window, cx, 860.0);
    });
    forget_told();
    open_list(cx, handle);
    click(cx, handle, &row_name("mode", "dontAsk"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "dontAsk".into() }], "and the row of the value that is no level asks the agent for its own word of it");
}

#[gpui_kit::test]
fn the_plan_switch_asks_for_the_plan_and_then_goes_back_to_the_level_the_mode_was_in(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view, _boxes) = claude_at(cx, "acceptEdits", 860.0);
    forget_told();
    open_list(cx, handle);
    click(cx, handle, &row_name("mode", "plan"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "plan".into() }], "on: the agent's own plan");
    // The agent says it is in the plan now: the chip of the model carries the mark (the plan is no level) and the switch is on.
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_in("plan")], cx));
        drawn_at(window, cx, 860.0);
    });
    forget_told();
    open_list(cx, handle);
    click(cx, handle, &row_name("mode", "plan"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "acceptEdits".into() }], "off: the mode it was in before the plan, not the agent's plain way");
}

#[gpui_kit::test]
fn a_plan_that_is_switched_on_in_a_menu_that_stays_open_gives_back_the_mode_the_agent_was_in_before_it(cx: &mut TestAppContext) {
    // The first menu is open over a Thread in `default`, and the agent moves the mode while it is (a level chosen with Shift held leaves the menu so). The rows below the second hairline are the
    // agent's now, so the list of the mode that is opened next is made of `acceptEdits` and the plan remembers that, not the mode that the menu was made with.
    let (_guard, handle, terminal, view, _boxes) = claude_at(cx, "default", 860.0);
    click(cx, handle, "chat-setting-model");
    assert!(seen(cx, handle).contains_key("chat-model-row-mode"), "the first menu is open and has the row of the mode");
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_in("acceptEdits")], cx));
        view.update(cx, |_, cx| cx.notify());
        drawn_again(window, cx)
    });
    assert!(seen(cx, handle).contains_key("chat-model-row-mode"), "and the menu stays open while the agent says another mode");
    forget_told();
    click(cx, handle, "chat-opt-mode");
    seen(cx, handle);
    click(cx, handle, &row_name("mode", "plan"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "plan".into() }], "on: the agent's own plan");
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_in("plan")], cx));
        drawn_again(window, cx)
    });
    forget_told();
    open_list(cx, handle);
    click(cx, handle, &row_name("mode", "plan"));
    assert_eq!(
        said_so(),
        [chat::Input::Set { id: "mode".into(), value: "acceptEdits".into() }],
        "off: the mode that the agent was in when the plan was switched on, not the one that the menu was made with"
    );
}

#[gpui_kit::test]
fn the_plan_goes_back_to_the_plain_way_where_nothing_was_remembered_and_a_level_picked_in_the_plan_is_the_way_out(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, _boxes) = claude_at(cx, "plan", 860.0);
    forget_told();
    open_list(cx, handle);
    click(cx, handle, &row_name("mode", "plan"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "default".into() }], "nothing was remembered: the agent's plain way");
    forget_told();
    open_list(cx, handle);
    click(cx, handle, &row_name("mode", "bypassPermissions"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "bypassPermissions".into() }], "a level chosen in the plan is asked as it is");
}

#[gpui_kit::test]
fn the_newest_codex_keeps_its_plan_in_an_option_of_its_own_and_the_switch_writes_that(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex"), Event::Settings { items: fixtures::learned(&fixtures::codex_new()) }]);
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    forget_told();
    open_list(cx, handle);
    let open = seen(cx, handle);
    assert!(open.contains_key(&row_name("collaboration_mode", "plan")), "the switch is the option's own row: {:?}", names_with(&open, "chat-setting-"));
    click(cx, handle, &row_name("collaboration_mode", "plan"));
    assert_eq!(said_so(), [chat::Input::Set { id: "collaboration_mode".into(), value: "plan".into() }]);
}

#[gpui_kit::test]
fn an_agent_with_no_level_to_name_opens_its_own_list_of_modes_and_one_with_no_mode_has_no_row(cx: &mut TestAppContext) {
    // omp has Default and Plan and nothing of the three levels: its own list, with the plan as a row.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("omp"), Event::Settings { items: fixtures::learned(&fixtures::omp_reasoning()) }]);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(!boxes.contains_key("chat-opt-mode"), "the mode is no chip of the bar: {:?}", names_with(&boxes, "chat-"));
    click(cx, handle, "chat-setting-model");
    assert!(seen(cx, handle).contains_key("chat-model-row-mode"), "the row of the mode is in the first menu");
    shut(cx, handle);
    open_list(cx, handle);
    let open = seen(cx, handle);
    assert!(open.contains_key(&row_name("mode", "default")) && open.contains_key(&row_name("mode", "plan")), "its own two: {:?}", names_with(&open, "chat-setting-mode-"));
    assert!(!open.contains_key("chat-access-plan-track"), "no switch beside levels there are none of");
    shut(cx, handle);
    // The window lock is held by one window at a time.
    drop(_guard);
    // Pi has no mode at all.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Pi"), Event::Settings { items: fixtures::learned(&fixtures::pi()) }]);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(!boxes.contains_key("chat-opt-mode") && !boxes.contains_key("chat-setting-mode"), "{:?}", names_with(&boxes, "chat-"));
    click(cx, handle, "chat-setting-model");
    assert!(!seen(cx, handle).contains_key("chat-model-row-mode"), "and the first menu has no row of a mode");
}

// ---- the ring

fn usage(percent: u64) -> Event {
    Event::Usage { used: percent * 1_000, size: 100_000, cost: None }
}

#[gpui_kit::test]
fn the_ring_is_in_the_bar_at_every_fill_with_no_number_and_not_where_the_agent_says_nothing(cx: &mut TestAppContext) {
    let widths: Vec<f32> = [12, 74, 75, 89, 90, 100]
        .into_iter()
        .map(|percent| {
            let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), claude_in("default"), usage(percent)]);
            let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
            let ring = *boxes.get("chat-context-ring").unwrap_or_else(|| panic!("{percent}%: the ring is in the bar: {:?}", names_with(&boxes, "chat-")));
            let (model, field) = (boxes["chat-setting-model"], boxes["chat-field"]);
            assert!(model.0 + model.2 <= ring.0 + 0.5 && ring.1 >= field.1 - 0.5 && ring.1 + ring.3 <= field.1 + field.3 + 0.5, "{percent}%: after the model, at the end of the card's row (mended: the line under the card is gone)");
            ring.2
        })
        .collect();
    assert!(widths.iter().all(|width| (width - widths[0]).abs() < 0.5), "the same round button at every fill, with no number beside it: {widths:?}");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), claude_in("default")]);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(!boxes.contains_key("chat-context-ring"), "the agent said nothing of its context: {:?}", names_with(&boxes, "chat-"));
    // MENDED to the new fact: a window that the agent named and never counted (0%) has no ring either (`Usage::ring_words`). The window lock is held by one window at a time.
    drop(_guard);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), claude_in("default"), usage(0)]);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(!boxes.contains_key("chat-context-ring"), "a window that was never counted: {:?}", names_with(&boxes, "chat-"));
}

#[gpui_kit::test]
fn the_ring_is_calm_grey_to_75_warn_from_75_and_danger_from_90_in_both_looks(cx: &mut TestAppContext) {
    for theme in [Theme::new(Appearance::Dark), Theme::new(Appearance::Light)] {
        let ink = |percent: u64| crate::chat_ui::cursor::ring_ink(calm::ring_tone(percent), theme);
        assert_eq!(ink(0), ink(74), "the same grey from the first per cent to the last before 75");
        assert_ne!(ink(74), ink(75));
        assert_eq!(ink(75), ink(89));
        assert_ne!(ink(89), ink(90));
        assert_eq!(ink(90), ink(100));
        assert_ne!(ink(0), ink(90));
        assert_eq!(calm::ring_tone(75), RingTone::Warn);
    }
    let _ = cx;
}

// ---- the chain

pub(super) fn on_branch(now: &Rc<RefCell<WhereNow>>, branch: &str) {
    *now.borrow_mut() = WhereNow { branch: Some(branch.to_string()), worktree: false };
}

/// A Thread whose folder is on `branch` for the window, with the pull request `pull_request` if there is one; what the window says of the folder is read from `now` each time.
pub(super) fn thread_on(cx: &mut TestAppContext, branch: &str, pull_request: Option<BranchChip>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<WhereNow>>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), claude_in("default")]);
    let now = Rc::new(RefCell::new(WhereNow::default()));
    on_branch(&now, branch);
    let asked = now.clone();
    view.update(cx, |view, _| {
        view.set_where_source(Rc::new(move |_: &gpui_kit::App| Some(asked.borrow().clone())));
        if let Some(chip) = pull_request {
            view.set_branch_source(Rc::new(move |_: &gpui_kit::App| Some(chip.clone())));
        }
    });
    (guard, handle, terminal, view, now)
}

#[gpui_kit::test]
fn the_door_for_the_head_says_folder_and_branch_opens_the_branch_view_in_a_repository_and_is_a_label_where_the_folder_is_none(cx: &mut TestAppContext) {
    // Mended to the new fact (the owner's A1395): the chain was a chip of the line under the card and is the pane head's now (`ChatView::where_door`, drawn by the workspace), so what is read
    // here is what the Thread tells the head: its words, whether a press opens the Branch view, and the dot of the pull request.
    let (_guard, _handle, _terminal, view, now) = thread_on(cx, "feature/chain", Some(BranchChip { words: "#13 \u{b7} 2 checks running".into(), tone: Some(BranchTone::Waiting) }));
    let door = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).where_door(cx)).expect("the Thread has a door for the head");
    let on = door(cx);
    assert!(on.opens, "a folder on a branch opens the Branch view");
    assert_eq!(on.tone, Some(BranchTone::Waiting), "the dot is the pull request's");
    assert!(on.more.contains("feature/chain") && on.more.ends_with("#13 \u{b7} 2 checks running"), "the tip has the branch and the pull request: {}", on.more);
    // The folder is no repository: the door is a label with the folder alone and a press does nothing.
    *now.borrow_mut() = WhereNow::default();
    let label = door(cx);
    assert!(!label.opens, "a label is not pressed");
}

// ---- the line that says the folder is on another branch

fn notice_in(boxes: &Boxes) -> Option<(f32, f32, f32, f32)> {
    boxes.get("chat-where-notice").copied()
}

#[gpui_kit::test]
fn the_line_comes_when_the_folder_goes_to_another_branch_and_goes_when_the_branches_agree_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, now) = thread_on(cx, "main", None);
    let at_rest = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(notice_in(&at_rest).is_none(), "the Thread is where the folder is: {:?}", names_with(&at_rest, "chat-"));
    on_branch(&now, "feature/other");
    let drift = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    let line = notice_in(&drift).unwrap_or_else(|| panic!("somebody switched the folder: {:?}", names_with(&drift, "chat-")));
    assert!(drift.contains_key("chat-where-notice-code"), "the two names as code: {:?}", names_with(&drift, "chat-where-notice"));
    assert!(line.1 + line.3 <= drift["chat-field"].1 + 0.5, "over the field, not in it: {line:?} {:?}", drift["chat-field"]);
    // Mended to the new fact (b3288): the line has the way back in a button of its own, and where nothing stands in the way it asks nothing else (`branch_checkout.rs` has the presses).
    assert!(drift.contains_key("chat-where-checkout"), "the line has the way back as a button: {:?}", names_with(&drift, "chat-where"));
    assert!(!drift.contains_key("chat-where-stash") && !drift.contains_key("chat-where-commit") && !drift.contains_key("chat-where-discard"), "and asks nothing yet");
    on_branch(&now, "main");
    let back = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(notice_in(&back).is_none(), "the folder is on the Thread's branch again: {:?}", names_with(&back, "chat-"));
}

#[gpui_kit::test]
fn a_message_that_was_sent_moves_the_thread_so_the_line_goes_and_a_thread_that_is_over_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view, now) = thread_on(cx, "main", None);
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    on_branch(&now, "feature/other");
    assert!(notice_in(&step(cx, handle, |window, cx| drawn_at(window, cx, 860.0))).is_some());
    // The person writes: the Thread is on the other branch from now, as the line said it would be.
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }], cx));
        drawn_at(window, cx, 860.0);
    });
    let sent = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(notice_in(&sent).is_none(), "{:?}", names_with(&sent, "chat-"));
    // And one that is over says nothing, whatever the folder does.
    on_branch(&now, "main");
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    on_branch(&now, "feature/third");
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Over], cx));
        drawn_at(window, cx, 860.0);
    });
    assert!(notice_in(&step(cx, handle, |window, cx| drawn_at(window, cx, 860.0))).is_none(), "a Thread that is over has no line");
}

#[gpui_kit::test]
fn a_worktree_has_no_line_and_neither_has_a_thread_with_no_source_or_no_repository(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, now) = thread_on(cx, "cursio/fix-parser", None);
    *now.borrow_mut() = WhereNow { branch: Some("cursio/fix-parser".into()), worktree: true };
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    *now.borrow_mut() = WhereNow { branch: Some("cursio/another".into()), worktree: true };
    let tree = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(notice_in(&tree).is_none(), "a Worktree's branch is its own: {:?}", names_with(&tree, "chat-"));
    // Mended to the new fact (the owner's A1395): the chain is the head's now, and what it says to the head is read from the Thread.
    let door = cx.update(|cx| view.read(cx).where_door(cx)).expect("the Thread has a door for the head");
    assert!(door.opens && door.more.contains("Worktree"), "and the head's door says Worktree where the branch would be: {}", door.more);
    *now.borrow_mut() = WhereNow::default();
    assert!(notice_in(&step(cx, handle, |window, cx| drawn_at(window, cx, 860.0))).is_none(), "no repository, no line");
    // No source: a Thread the window never told where the folder stands has no chain and no line (the window lock is held by one window at a time).
    drop(_guard);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), claude_in("default")]);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(notice_in(&boxes).is_none() && !boxes.contains_key("chat-where") && boxes.contains_key("chat-setting-model"), "{:?}", names_with(&boxes, "chat-"));
}

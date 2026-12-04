//! The foot of the card as the window draws it and a hand uses it: the chain that says where the Thread works, the access chip with its menu of three levels and the switch of the plan,
//! the ring of the context, and the line that says the folder is on another branch than the Thread. What each is made from is data and is
//! tested with no window in `tests/composer_row_rule.rs`; these read what the window draws of it and what a press does. No agent runs: the Thread is told by hand.

use super::*;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::branch_chip::{BranchChip, BranchTone, WhereNow};
use crate::chat_ui::calm::{self, RingTone};
use std::cell::{Cell, RefCell};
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

// ---- the access chip

#[gpui_kit::test]
fn the_access_chip_is_there_for_the_usual_too_and_its_menu_is_three_levels_and_a_switch_that_ask_the_agent_for_its_own_values(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, boxes) = claude_at(cx, "default", 860.0);
    let chip = *boxes.get("chat-opt-mode").unwrap_or_else(|| panic!("the chip is there at the usual: {:?}", names_with(&boxes, "chat-")));
    assert_eq!(boxes["chat-setting-mode"], chip, "and it keeps both its names");
    assert!(boxes.contains_key("chat-access-words") && boxes.contains_key("chat-opt-mode-mark"), "the lock and the word: {:?}", names_with(&boxes, "chat-"));
    // (Mended for the foot row, A868 to A874: the access chip leads the foot row under the card, before the model; the voice is in the card.)
    let field = boxes["chat-field"];
    assert!(chip.0 < boxes["chat-setting-model"].0 && chip.1 >= field.1 + field.3, "first in the foot row, before the model and under the card: {boxes:?}");
    click(cx, handle, "chat-setting-mode");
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
    click(cx, handle, "chat-setting-mode");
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
    click(cx, handle, "chat-setting-mode");
    click(cx, handle, &row_name("mode", "dontAsk"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "dontAsk".into() }], "and the row of the value that is no level asks the agent for its own word of it");
}

#[gpui_kit::test]
fn the_plan_switch_asks_for_the_plan_and_then_goes_back_to_the_level_the_mode_was_in(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view, _boxes) = claude_at(cx, "acceptEdits", 860.0);
    forget_told();
    click(cx, handle, "chat-setting-mode");
    click(cx, handle, &row_name("mode", "plan"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "plan".into() }], "on: the agent's own plan");
    // The agent says it is in the plan now: the chip says its own word (the plan is no level) and the switch is on.
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_in("plan")], cx));
        drawn_at(window, cx, 860.0);
    });
    forget_told();
    click(cx, handle, "chat-setting-mode");
    click(cx, handle, &row_name("mode", "plan"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "acceptEdits".into() }], "off: the mode it was in before the plan, not the agent's plain way");
}

#[gpui_kit::test]
fn the_plan_goes_back_to_the_plain_way_where_nothing_was_remembered_and_a_level_picked_in_the_plan_is_the_way_out(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, _boxes) = claude_at(cx, "plan", 860.0);
    forget_told();
    click(cx, handle, "chat-setting-mode");
    click(cx, handle, &row_name("mode", "plan"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "default".into() }], "nothing was remembered: the agent's plain way");
    forget_told();
    click(cx, handle, "chat-setting-mode");
    click(cx, handle, &row_name("mode", "bypassPermissions"));
    assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "bypassPermissions".into() }], "a level chosen in the plan is asked as it is");
}

#[gpui_kit::test]
fn the_newest_codex_keeps_its_plan_in_an_option_of_its_own_and_the_switch_writes_that(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex"), Event::Settings { items: fixtures::learned(&fixtures::codex_new()) }]);
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    forget_told();
    click(cx, handle, "chat-setting-mode");
    let open = seen(cx, handle);
    assert!(open.contains_key(&row_name("collaboration_mode", "plan")), "the switch is the option's own row: {:?}", names_with(&open, "chat-setting-"));
    click(cx, handle, &row_name("collaboration_mode", "plan"));
    assert_eq!(said_so(), [chat::Input::Set { id: "collaboration_mode".into(), value: "plan".into() }]);
}

#[gpui_kit::test]
fn an_agent_with_no_level_to_name_opens_its_own_list_of_modes_and_one_with_no_mode_has_no_chip(cx: &mut TestAppContext) {
    // omp has Default and Plan and nothing of the three levels: its own list, with the plan as a row.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("omp"), Event::Settings { items: fixtures::learned(&fixtures::omp_reasoning()) }]);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(boxes.contains_key("chat-opt-mode"), "the chip is there: {:?}", names_with(&boxes, "chat-"));
    click(cx, handle, "chat-setting-mode");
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
}

// ---- the ring

fn usage(percent: u64) -> Event {
    Event::Usage { used: percent * 1_000, size: 100_000, cost: None }
}

#[gpui_kit::test]
fn the_ring_is_in_the_bar_at_every_fill_with_no_number_and_not_where_the_agent_says_nothing(cx: &mut TestAppContext) {
    let widths: Vec<f32> = [0, 12, 74, 75, 89, 90, 100]
        .into_iter()
        .map(|percent| {
            let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), claude_in("default"), usage(percent)]);
            let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
            let ring = *boxes.get("chat-context-ring").unwrap_or_else(|| panic!("{percent}%: the ring is in the bar: {:?}", names_with(&boxes, "chat-")));
            let (model, field) = (boxes["chat-setting-model"], boxes["chat-field"]);
            assert!(model.0 + model.2 <= ring.0 + 0.5 && ring.1 >= field.1 + field.3, "{percent}%: after the model, at the end of the foot row under the card");
            ring.2
        })
        .collect();
    assert!(widths.iter().all(|width| (width - widths[0]).abs() < 0.5), "the same round button at every fill, with no number beside it: {widths:?}");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), claude_in("default")]);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(!boxes.contains_key("chat-context-ring"), "the agent said nothing of its context: {:?}", names_with(&boxes, "chat-"));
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
fn the_chain_stands_after_the_plus_says_folder_and_branch_and_is_the_old_chip_one_step_wider(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, _now) = thread_on(cx, "feature/chain", Some(BranchChip { words: "#13 \u{b7} 2 checks running".into(), tone: Some(BranchTone::Waiting) }));
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    let chain = *boxes.get("chat-where").unwrap_or_else(|| panic!("the chain is drawn: {:?}", names_with(&boxes, "chat-")));
    assert_eq!(boxes["chat-above-branch"], chain, "the old name is the same box: one chip, not two");
    // (Mended for build305, the owner's A910, way C: the chain is a chip of the FOOT line under the card, after the access chip, 24 high like every chip of that line; the `+` and the
    // model's chip are the card's own controls in the row above it.)
    let (field, access, model) = (boxes["chat-field"], boxes["chat-opt-mode"], boxes["chat-setting-model"]);
    assert!(chain.1 >= field.1 + field.3 - 0.5 && access.0 + access.2 <= chain.0 + 0.5, "after the access chip, in the foot line under the card: {access:?} {chain:?} {field:?}");
    assert!(chain.0 + chain.2 <= field.0 + field.2 - field::SIDE_CONTROLS + 0.5, "inside the card's inner edge: {chain:?} {field:?}");
    assert!(model.1 + model.3 <= field.1 + field.3 + 0.5, "and the model's chip is in the card, over the line: {model:?} {field:?}");
    assert!(boxes.contains_key("chat-where-folder") && boxes.contains_key("chat-where-branch"), "{:?}", names_with(&boxes, "chat-where"));
    assert!((chain.3 - field::FOOT_CHIP).abs() < 0.5, "as high as the other chips of the foot line: {chain:?}");
    assert!(!boxes.contains_key("chat-foot-chip-branch"), "and the chip over the field is gone: {:?}", names_with(&boxes, "chat-foot-chip"));
}

#[gpui_kit::test]
fn a_press_on_the_chain_asks_for_the_branch_view_where_a_folder_that_is_no_repository_has_a_label(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, now) = thread_on(cx, "feature/chain", None);
    let pressed = Rc::new(Cell::new(0));
    let counted = pressed.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::Branch(_)) {
                counted.set(counted.get() + 1);
            }
        })
    });
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    click(cx, handle, "chat-where");
    assert_eq!(pressed.get(), 1, "one press, one ask of the window for the Branch view");
    // The folder is no repository: the chain is the folder alone and a press does nothing.
    *now.borrow_mut() = WhereNow::default();
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(boxes.contains_key("chat-where-folder") && !boxes.contains_key("chat-where-branch"), "{:?}", names_with(&boxes, "chat-where"));
    click(cx, handle, "chat-where");
    assert_eq!(pressed.get(), 1, "a label is not pressed");
}

#[gpui_kit::test]
fn the_chain_stays_at_every_width_shrinks_from_the_right_and_the_model_is_in_the_card_whatever_it_does(cx: &mut TestAppContext) {
    // (Mended for build305, the owner's A910, way C: the chain was gone under 420 points to give the model its room in the bar; the model is in the card's row now and the foot line is a
    // line of its own with the whole card's width, so the chain stays at 400, cut from the right, and the model and the send are never what it takes room from.)
    let long = "feature/".to_string() + &"x".repeat(60);
    let (_guard, handle, _terminal, view, _now) = thread_on(cx, &long, None);
    let narrow = step(cx, handle, |window, cx| drawn_at(window, cx, 400.0));
    assert!(narrow.contains_key("chat-where"), "under 420 the chain is still in the foot line: {:?}", names_with(&narrow, "chat-"));
    // (Mended to the new fact, the owner's A959, P2: with nothing written the round button in Send's place is the microphone.)
    assert!(narrow.contains_key("chat-setting-model") && narrow.contains_key("chat-voice"));
    let mut last = f32::MAX;
    for width in [1_100.0, 900.0, 700.0, 560.0, 480.0, 420.0, 400.0, 340.0, 300.0] {
        let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, width));
        assert!(boxes.contains_key("chat-setting-model") && boxes.contains_key("chat-voice"), "{width}: the model and the round button in Send's place are never given up");
        let Some(chain) = boxes.get("chat-where").copied() else { continue };
        let field = boxes["chat-field"];
        assert!(chain.0 + chain.2 <= field.0 + field.2 - field::SIDE_CONTROLS + 0.5, "{width}: the chain ends inside the card's inner edge: {chain:?} {field:?}");
        assert!(chain.2 <= last + 0.5, "{width}: it only gets narrower as the pane does: {} after {last}", chain.2);
        last = chain.2;
        // (Mended for his A994 on b1900: in a pane under 420 the chip is the branch's name alone, the narrow Thread's door to the Branch view, so there is no folder to keep its word there.)
        if view.read_with(cx, |view, _| view.narrow_class()) < crate::chat_ui::narrow::Class::Wide {
            assert!(!boxes.contains_key("chat-where-folder") && boxes.contains_key("chat-where-branch"), "{width}: the branch alone in a narrow pane: {:?}", names_with(&boxes, "chat-where"));
            continue;
        }
        let (folder, branch) = (boxes["chat-where-folder"], boxes.get("chat-where-branch").copied());
        if let Some(branch) = branch {
            assert!(branch.2 >= 0.0 && folder.2 > 0.0, "{width}: the folder keeps its word while the branch gives up its letters first: {folder:?} {branch:?}");
        }
    }
}

/// How many times the Thread asked the window for the Branch view.
fn branch_asks(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<Cell<usize>>, gpui_kit::Subscription) {
    let pressed = Rc::new(Cell::new(0));
    let counted = pressed.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::Branch(_)) {
                counted.set(counted.get() + 1);
            }
        })
    });
    (pressed, listening)
}

#[gpui_kit::test]
fn a_narrow_thread_keeps_a_door_to_the_branch_view_the_chip_is_the_branch_alone_and_a_press_opens_the_view(cx: &mut TestAppContext) {
    // His A994 on b1900: under 420 points of pane the narrow Thread keeps the chip, and the chip says the branch's name alone.
    let (_guard, handle, _terminal, view, now) = thread_on(cx, "feature/chain", None);
    let (pressed, _listening) = branch_asks(cx, &view);
    for width in [380.0f32, 300.0, 240.0] {
        let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, width));
        assert!(view.read_with(cx, |view, _| view.narrow_class()) < crate::chat_ui::narrow::Class::Wide, "{width} is a narrow pane");
        assert!(boxes.contains_key("chat-where"), "{width}: the door is there: {:?}", names_with(&boxes, "chat-"));
        assert!(boxes.contains_key("chat-where-branch"), "{width}: the branch's name is what the chip says: {:?}", names_with(&boxes, "chat-where"));
        assert!(!boxes.contains_key("chat-where-folder") && !boxes.contains_key("chat-where-computer"), "{width}: and nothing else of the chain: {:?}", names_with(&boxes, "chat-where"));
    }
    click(cx, handle, "chat-where");
    assert_eq!(pressed.get(), 1, "a press on the narrow chip asks the window for the Branch view, as the chain does");
    // A worktree has no branch of its own to say: the word that the chain says in its place.
    *now.borrow_mut() = WhereNow { branch: None, worktree: true };
    let tree = step(cx, handle, |window, cx| drawn_at(window, cx, 300.0));
    assert!(tree.contains_key("chat-where-branch") && !tree.contains_key("chat-where-folder"), "the word of a worktree, alone: {:?}", names_with(&tree, "chat-where"));
    // A wide pane has the chain, folder and branch, as it always had.
    on_branch(&now, "feature/chain");
    let wide = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(wide.contains_key("chat-where-folder") && wide.contains_key("chat-where-branch"), "{:?}", names_with(&wide, "chat-where"));
    // A folder that is on no branch has no door to keep: the narrow pane has the folder alone, and a press does nothing.
    *now.borrow_mut() = WhereNow::default();
    let label = step(cx, handle, |window, cx| drawn_at(window, cx, 300.0));
    assert!(label.contains_key("chat-where-folder") && !label.contains_key("chat-where-branch"), "{:?}", names_with(&label, "chat-where"));
    click(cx, handle, "chat-where");
    assert_eq!(pressed.get(), 1, "a label is not pressed");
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
    let (_guard, handle, _terminal, _view, now) = thread_on(cx, "cursio/fix-parser", None);
    *now.borrow_mut() = WhereNow { branch: Some("cursio/fix-parser".into()), worktree: true };
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    *now.borrow_mut() = WhereNow { branch: Some("cursio/another".into()), worktree: true };
    let tree = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(notice_in(&tree).is_none(), "a Worktree's branch is its own: {:?}", names_with(&tree, "chat-"));
    assert!(tree.contains_key("chat-where-branch"), "and the chain says Worktree where the branch would be");
    *now.borrow_mut() = WhereNow::default();
    assert!(notice_in(&step(cx, handle, |window, cx| drawn_at(window, cx, 860.0))).is_none(), "no repository, no line");
    // No source: a Thread the window never told where the folder stands has no chain and no line (the window lock is held by one window at a time).
    drop(_guard);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), claude_in("default")]);
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(notice_in(&boxes).is_none() && !boxes.contains_key("chat-where") && boxes.contains_key("chat-setting-model"), "{:?}", names_with(&boxes, "chat-"));
}

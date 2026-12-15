//! The foot of every sheet of omp at a narrow pane (`fix200` t1, his b835): in `golden_omp_resume_other_folder_410` the main button of the window of the sessions read `Ne`,
//! cut at the sheet's edge, because the scope switch, `Close` and the main button did not fit in the 346 points that a 410-point pane leaves inside the sheet and nothing gave
//! way. One walk goes over every kind of sheet there is (the sessions with a session of this folder lit and with one of another folder lit, `/session`, `/usage`, `/jobs`,
//! `/hotkeys`, `/model`, `/tree`, `/history`: every `Layout` of `picker.rs`) at the panes of 320, 360, 410, 560 and 860 points and says, for each, where a button of the foot is
//! that does not lie inside the sheet, or overlaps another, or is narrower than its own words. A second one walks the window of the sessions from wide to narrow and says the
//! order in which the foot gives things up. No agent runs and no folder of the person's own is read: omp's home is a folder of this run's.

use super::*;
use crate::testkit::acp::omp_rpc::with_test_omp_agent_dir;
use crate::chat::{ModelFact, TreeTurn};
use std::time::Duration;

type Placed = (f32, f32, f32, f32);

/// The panes that a sheet is walked at, in points.
const PANES: [f32; 5] = [320.0, 360.0, 410.0, 560.0, 860.0];

/// What a part of a foot can be called after the name of its sheet.
const PARTS: [&str; 7] = ["pick", "other", "close-button", "copy-0", "copy-1", "ask", "scope"];

/// Each kind of sheet: what it is called in a failure, the words that open it, and whether a session of another folder is lit before it is drawn.
const KINDS: [(&str, &str, bool); 9] = [
    ("sessions, a session of this folder lit", "/resume", false),
    ("sessions, a session of another folder lit", "/resume", true),
    ("session info", "/session", false),
    ("usage", "/usage", false),
    ("jobs", "/jobs", false),
    ("hotkeys", "/hotkeys", false),
    ("models", "/model", false),
    ("tree of turns", "/tree", false),
    ("history of prompts", "/history", false),
];

/// A model of the three that the Thread has in its menu.
fn model(value: &str, name: &str) -> ModelFact {
    let (provider, id) = value.split_once('/').unwrap();
    ModelFact { value: value.into(), provider: provider.into(), id: id.into(), name: name.into(), reasoning: true, ..ModelFact::default() }
}

/// The Thread of omp in the folder `/w`: one turn, three models (the first in use) and the turns of a tree, so that every sheet has what it opens on.
fn the_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let opus = "anthropic/claude-opus-4-5";
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    events.extend(one_turn());
    events.push(Event::Settings {
        items: vec![menus_and_slash::models_of(&[("anthropic", opus, "Claude Opus 4.5", ""), ("nvidia", "nvidia/glm-5.2", "GLM 5.2", ""), ("openai", "openai/gpt-5.2", "GPT-5.2", "")], opus)],
    });
    events.push(Event::ModelFacts { models: vec![model(opus, "Claude Opus 4.5"), model("nvidia/glm-5.2", "GLM 5.2"), model("openai/gpt-5.2", "GPT-5.2")], append: false });
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    let turn = |id: &str, parent: Option<&str>, text: &str| TreeTurn { id: id.into(), parent: parent.map(str::to_string), text: text.into(), at: None, on_path: true };
    let turns = vec![turn("u1", None, "first"), turn("u2", Some("u1"), "second"), turn("u3", Some("u2"), "third")];
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Tree { turns, append: false, complete: true, error: None }], cx)));
    cx.run_until_parked();
    (guard, handle, terminal, view)
}

/// An omp home for every sheet: the sessions of the window of the sessions (three of `/w` and one of `/other`), and the file of the live session for `/session`.
fn home(name: &str) -> PathBuf {
    let home = super::omp_resume_sheet::omp_home(name);
    let folder = home.join("sessions").join("--w--");
    std::fs::write(folder.join("2026-10-27T09-30-00-000Z_live-0001.jsonl"), vec![b'x'; 12 * 1024]).unwrap();
    home
}

fn report(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_report(cx).expect("the sheet is open")
    })
    .unwrap()
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, home: &Path, text: &str) {
    cx.update_window(handle, |_, window, cx| with_test_omp_agent_dir(home, || write_and_send(view, text, window, cx))).unwrap();
    cx.run_until_parked();
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The window is `width` points wide, drawn until it is at rest: the frames that the sheet needs to learn how wide its room is, and the clock run past the sheet's
/// arrival (about 200 ms of the motion clock), so that a box is read where it stands and not on its way.
fn at_rest(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(700.0)));
        window.bounds_changed(cx);
        for _ in 0..4 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
    })
    .unwrap();
    cx.run_until_parked();
    crate::widgets::advance_clock(Duration::from_millis(500));
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// What the foot's own measure says a button of `words` is wide: the one the plan is made from (`foot::button_width`).
fn button_as_planned(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) -> f32 {
    cx.update_window(handle, |_, window, _| crate::chat_ui::omp_sheets::button_width(window, words)).unwrap()
}

/// What the probe says of a button is the box of the content of the library's button, inside its 14 points of padding at each side (the library puts the children of a button, the
/// probe's canvas among them, into that content); the box of the button itself is this with the padding put back. The scope switch is a plain element, and its probe is its own box.
fn whole(part: &str, box_: Placed) -> Placed {
    if part == "scope" {
        return box_;
    }
    (box_.0 - 14.0, box_.1, box_.2 + 28.0, box_.3)
}

fn placed(name: &str) -> Option<Placed> {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h))
}

/// Whether `inner` lies inside `outer`, within a quarter of a point.
fn inside(inner: Placed, outer: Placed) -> bool {
    let slack = 0.25;
    inner.0 >= outer.0 - slack && inner.1 >= outer.1 - slack && inner.0 + inner.2 <= outer.0 + outer.2 + slack && inner.1 + inner.3 <= outer.1 + outer.3 + slack
}

/// Whether two boxes cover each other by more than a quarter of a point in both directions.
fn overlap(one: Placed, other: Placed) -> bool {
    let slack = 0.25;
    one.0 + one.2 > other.0 + slack && other.0 + other.2 > one.0 + slack && one.1 + one.3 > other.1 + slack && other.1 + other.3 > one.1 + slack
}

/// What the sheet is called in its probe names: the report's first word after `picker `.
fn sheet_name(said: &str) -> String {
    said.strip_prefix("picker ").and_then(|rest| rest.split_once(':')).map(|(name, _)| name.to_string()).expect("the report names the sheet")
}

/// What is wrong with the foot of the sheet drawn now, one line each: the sheet's name is the one that its report says.
fn faults(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, kind: &str, width: f32) -> Vec<String> {
    let sheet = sheet_name(&report(cx, handle, view));
    let main = cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_main_button(cx)).unwrap();
    let mut found = Vec::new();
    let at = format!("{kind} at {width}");
    let Some(card) = placed(&format!("{sheet}-card")) else { return vec![format!("{at}: the card of {sheet} is not drawn")] };
    let foot = placed(&format!("{sheet}-foot"));
    if foot.is_none_or(|foot| !inside(foot, card)) {
        found.push(format!("{at}: the foot {foot:?} is not inside the card {card:?}"));
    }
    let drawn: Vec<(&str, Placed)> = PARTS.iter().filter_map(|part| placed(&format!("{sheet}-{part}")).map(|box_| (*part, whole(part, box_)))).collect();
    for (part, box_) in &drawn {
        if !inside(*box_, card) {
            found.push(format!("{at}: {part} {box_:?} is not inside the card {card:?}"));
        }
        if let Some(foot) = foot
            && !inside(*box_, foot)
        {
            found.push(format!("{at}: {part} {box_:?} is not inside the foot {foot:?}"));
        }
    }
    for (one, (name, first)) in drawn.iter().enumerate() {
        for (other, second) in &drawn[one + 1..] {
            if overlap(*first, *second) {
                found.push(format!("{at}: {name} {first:?} and {other} {second:?} cover each other"));
            }
        }
    }
    if let Some((name, label)) = main {
        match placed(&name) {
            None => found.push(format!("{at}: the main button {name} ({label}) is not drawn")),
            Some(box_) => {
                let planned = button_as_planned(cx, handle, &label);
                let drawn = whole("button", box_).2;
                // Narrower than its words ask is the fault of `Ne`; wider than the plan took it is a plan made on a wrong measure, which would put the next button out of the sheet.
                if drawn + 1.0 < planned {
                    found.push(format!("{at}: the main button {name} reads {label:?} in {drawn:.1} points and its words need {planned:.1}"));
                }
                if drawn > planned + 1.5 {
                    found.push(format!("{at}: the main button {name} is {drawn:.1} points wide and the plan took it for {planned:.1}"));
                }
            }
        }
    }
    found
}

/// What the foot of the sheet drawn now looks like: the boxes of its card, its foot and every part that has one, and whether it had its keys in the middle. For the comparison of a
/// wide sheet with what it was.
fn snapshot(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (Vec<(String, Option<Placed>)>, bool) {
    let sheet = sheet_name(&report(cx, handle, view));
    let boxes = ["card", "foot"].iter().chain(PARTS.iter()).map(|part| (part.to_string(), placed(&format!("{sheet}-{part}")))).collect();
    (boxes, crate::chat_ui::omp_sheets::keys_were_drawn())
}

/// Closes the sheet that is open with Escape.
fn shut(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    press(cx, handle, "escape");
    cx.update_window(handle, |_, _, cx| assert!(view.read(cx).picker_sheet_report(cx).is_none(), "Escape shuts the sheet")).unwrap();
}

/// Opens the window of the sessions on a row of another folder: all projects, and the arrow down until the lit row is the one of `/other`.
fn on_another_folder(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    press(cx, handle, "tab");
    for _ in 0..8 {
        if report(cx, handle, view).contains("lit Work on another project") {
            return;
        }
        press(cx, handle, "down");
    }
    panic!("no row of another folder was lit: {}", report(cx, handle, view));
}

#[gpui_kit::test]
fn the_foot_of_every_sheet_lies_inside_its_sheet_and_its_main_button_reads_whole_at_every_pane(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = the_thread(cx);
    let home = home("walk");
    let mut found = Vec::new();
    for (kind, words, another) in KINDS {
        typed(cx, handle, &view, &home, words);
        report(cx, handle, &view);
        if another {
            on_another_folder(cx, handle, &view);
        }
        for width in PANES {
            at_rest(cx, handle, &view, width);
            found.extend(faults(cx, handle, &view, kind, width));
        }
        at_rest(cx, handle, &view, 860.0);
        shut(cx, handle, &view);
    }
    assert!(found.is_empty(), "{} faults of a foot:\n{}", found.len(), found.join("\n"));
}

#[gpui_kit::test]
fn the_walk_finds_what_was_wrong_with_the_foot_before_it_was_mended(cx: &mut TestAppContext) {
    // The walk must be able to fail: with the foot as it was (one row whatever the room) it finds the main button of the window of the sessions out of its sheet at
    // 410 points, and others, which is how `Ne` was drawn. This is the red of the walk above. Every kind of sheet is walked, so that the kinds that were at fault are told.
    let _clock = crate::widgets::step_clock_in_test();
    let _before = crate::chat_ui::omp_sheets::the_foot_as_it_was();
    let (_guard, handle, _terminal, view) = the_thread(cx);
    let home = home("before");
    let mut found = Vec::new();
    for (kind, words, another) in KINDS {
        typed(cx, handle, &view, &home, words);
        report(cx, handle, &view);
        if another {
            on_another_folder(cx, handle, &view);
        }
        for width in PANES {
            at_rest(cx, handle, &view, width);
            found.extend(faults(cx, handle, &view, kind, width));
        }
        at_rest(cx, handle, &view, 860.0);
        shut(cx, handle, &view);
    }
    let at_fault: Vec<&str> = KINDS.iter().map(|(kind, ..)| *kind).filter(|kind| found.iter().any(|fault| fault.starts_with(&format!("{kind} at ")))).collect();
    eprintln!("fix200 the foot as it was: {} faults, in {at_fault:?}\n{}", found.len(), found.join("\n"));
    assert!(found.iter().any(|fault| fault.contains("at 410") && fault.contains("pick")), "the walk sees the main button of the sessions at 410 out of its sheet: {found:?}");
}

#[gpui_kit::test]
fn the_window_of_the_sessions_with_a_row_of_another_folder_at_410_reads_new_tab_whole(cx: &mut TestAppContext) {
    // The picture that his b835 was about: `golden_omp_resume_other_folder_410`, where the main button read `Ne`.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = the_thread(cx);
    let home = home("new-tab-whole");
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    on_another_folder(cx, handle, &view);
    at_rest(cx, handle, &view, 410.0);
    let said = report(cx, handle, &view);
    assert!(said.contains("buttons [Scope, Close, New tab]"), "the report still says what the row has, whatever is drawn: {said}");
    let main = cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_main_button(cx)).unwrap();
    assert_eq!(main, Some(("omp-resume-pick".to_string(), "New tab".to_string())), "the main button of a session of another folder says `New tab`");
    let card = placed("omp-resume-card").expect("the card is drawn");
    let button = placed("omp-resume-pick").expect("the main button is drawn");
    let needs = button_as_planned(cx, handle, "New tab");
    let button = whole("pick", button);
    assert!(inside(button, card), "the main button {button:?} is inside the sheet {card:?}");
    assert!(button.2 + 1.0 >= needs, "its box is as wide as `New tab` needs: {:.1} of {needs:.1}", button.2);
    // The ways to shut it are all still there: Escape and a click beside the sheet close it (the button may be given up, the keys are not).
    shut(cx, handle, &view);
}

#[gpui_kit::test]
fn a_wide_sheet_has_the_foot_it_had_and_the_keys_where_they_were(cx: &mut TestAppContext) {
    // His b835 is about a narrow pane: a pane of 860 points has room for every foot, and the mend must not move one box of it. The sheet is drawn with the foot as it was and with the
    // foot as it is, and the boxes of the card, the foot and each button are compared; the keys are told (`fix200 at 860`) and compared too.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = the_thread(cx);
    let home = home("wide");
    let mut moved = Vec::new();
    for (kind, words, another) in KINDS {
        typed(cx, handle, &view, &home, words);
        report(cx, handle, &view);
        if another {
            on_another_folder(cx, handle, &view);
        }
        let before = {
            let _before = crate::chat_ui::omp_sheets::the_foot_as_it_was();
            at_rest(cx, handle, &view, 860.0);
            snapshot(cx, handle, &view)
        };
        at_rest(cx, handle, &view, 860.0);
        let now = snapshot(cx, handle, &view);
        eprintln!("fix200 at 860, {kind}: keys drawn before {}, now {}", before.1, now.1);
        if before != now {
            moved.push(format!("{kind}: before {before:?}, now {now:?}"));
        }
        shut(cx, handle, &view);
    }
    assert!(moved.is_empty(), "a wide sheet moved:\n{}", moved.join("\n"));
}

#[gpui_kit::test]
fn a_copy_button_of_the_foot_keeps_its_box_when_it_says_copied_and_so_do_the_buttons_beside_it(cx: &mut TestAppContext) {
    // The buttons of the foot stand at the right, and `Copy session ID` that became the shorter `Copied` in a box of its own width gave up room that the hints at its left took. What is read is where
    // each button was drawn, by its name; no size, colour, word or gap is pinned.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = the_thread(cx);
    let home = home("copied");
    typed(cx, handle, &view, &home, "/session");
    report(cx, handle, &view);
    at_rest(cx, handle, &view, 860.0);
    let buttons = ["omp-session-copy-0", "omp-session-copy-1", "omp-session-ask", "omp-session-close-button"];
    let rest: Vec<Option<Placed>> = buttons.iter().map(|button| placed(button)).collect();
    assert!(rest.iter().all(Option::is_some), "the sheet has its four buttons at 860 points: {rest:?}");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "omp-session-copy-0")).unwrap();
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).as_deref(), Some("live-0001"), "the press copied, so the button is on its other word");
    at_rest(cx, handle, &view, 860.0);
    let copied: Vec<Option<Placed>> = buttons.iter().map(|button| placed(button)).collect();
    let gone: Vec<String> = buttons
        .iter()
        .zip(rest.iter().zip(&copied))
        .filter_map(|(button, (was, now))| match (was, now) {
            (Some(was), Some(now)) if [was.0 - now.0, was.1 - now.1, was.2 - now.2, was.3 - now.3].iter().all(|gap| gap.abs() <= 1.5) => None,
            _ => Some(format!("{button} was {was:?} and is {now:?}")),
        })
        .collect();
    assert!(gone.is_empty(), "no button of the foot moves when `Copy session ID` says Copied:\n{}", gone.join("\n"));
}

/// What the foot of the window of the sessions is at a pane: whether `Close` is drawn, how wide the scope switch is, and whether the buttons stand in rows under it.
fn state(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32) -> (bool, f32, bool) {
    at_rest(cx, handle, view, width);
    report(cx, handle, view);
    let scope = placed("omp-resume-scope").expect("the scope switch is drawn");
    let pick = placed("omp-resume-pick").expect("the main button is drawn");
    (placed("omp-resume-close-button").is_some(), scope.2, pick.1 > scope.1 + scope.3 - 1.0)
}

#[gpui_kit::test]
fn the_foot_of_the_window_of_the_sessions_gives_up_close_then_the_words_of_the_scope_then_the_row_and_never_takes_a_step_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = the_thread(cx);
    let home = home("order");
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    let (close_whole, scope_whole, rows_whole) = state(cx, handle, &view, 1000.0);
    assert!(close_whole && !rows_whole, "a wide sheet has it all in one row");
    let (mut close_went, mut scope_went, mut rows_began) = (None, None, None);
    let mut last = (true, scope_whole, false);
    let mut width = 1000.0_f32;
    while width >= 280.0 {
        let now = state(cx, handle, &view, width);
        assert!(now.0 <= last.0, "Close came back at {width}: {last:?} then {now:?}");
        assert!(now.1 <= last.1 + 0.5, "the scope switch grew at {width}: {last:?} then {now:?}");
        assert!(now.2 >= last.2, "the row came back at {width}: {last:?} then {now:?}");
        if !now.0 && close_went.is_none() {
            close_went = Some(width);
        }
        if now.1 < scope_whole - 1.0 && scope_went.is_none() {
            scope_went = Some(width);
        }
        if now.2 && rows_began.is_none() {
            rows_began = Some(width);
        }
        last = now;
        width -= 8.0;
    }
    // His order: the keys first (they are drawn from 640 points only), then `Close`, then the words of the scope, and only then the rows.
    eprintln!(
        "fix200 foot, in the test font: Close goes at a pane of {close_went:?}, the scope shortens at {scope_went:?} (from {scope_whole} to {} points), the buttons go to rows at {rows_began:?}",
        last.1
    );
    let (close_went, scope_went) = (close_went.expect("Close goes in a narrow pane"), scope_went.expect("the scope shortens in a narrow pane"));
    assert!(close_went > scope_went, "Close goes at {close_went}, before the scope shortens at {scope_went}");
    if let Some(rows) = rows_began {
        assert!(scope_went > rows, "the scope shortens at {scope_went}, before the rows begin at {rows}");
    }
}

//! A plan that a person approved or refused, as the Thread draws it (`build215_thread_content_polish`, 3.1): ONE line in the order of the work, where
//! the card was, and no row for the call of the approval; before, an allowed plan left a row `Approve Plan` in the fold that closed with the turn.

use super::*;

/// The plan as Claude Code's `ExitPlanMode` tells it: a call of the kind `switch_mode`, and the permission that asks to approve it, paired by the id.
fn plan_turn(lines: usize, answer: (&str, bool)) -> Vec<Event> {
    let plan: Vec<String> = (1..=lines).map(|n| format!("{n}. a step of the plan")).collect();
    vec![
        Event::User { text: "plan it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "plan-1".into(), title: "Approve Plan".into(), kind: "switch_mode".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Approve Plan".into(),
            details: plan.iter().map(|line| Detail::Output(line.clone())).collect(),
            offers: vec!["Yes, and manually approve edits".into(), "No, keep planning".into()],
            shape: chat::Shape { call: Some("plan-1".into()), ways: vec!["allow_once".into(), "reject_once".into()], plan: Some(plan.join("\n")), ..Default::default() },
        },
        Event::Answered { id: 1, label: Some(answer.0.into()), ok: answer.1 },
        Event::ToolEnded { id: "plan-1".into(), title: "Approve Plan".into(), ok: answer.1, details: plan.iter().map(|line| Detail::Output(line.clone())).collect(), stopped: false },
        Event::ToolBegan { id: "edit-1".into(), title: "Edit src/lib.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "edit-1".into(), title: "Edit src/lib.rs".into(), ok: true, details: Vec::new(), stopped: false },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// The Thread of a plan that was answered so, at the two widths: the line, the work after it, and nothing of the call.
fn the_line_stands_and_the_call_goes(cx: &mut TestAppContext, answer: (&str, bool)) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, plan_turn(40, answer));
    for width in [860.0, 420.0] {
        let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
        let line = *boxes.get("chat-answered-1").unwrap_or_else(|| panic!("at {width}: the line is drawn: {:?}", names_with(&boxes, "chat-")));
        assert!(!boxes.contains_key("chat-tool-1"), "at {width}: the call of the plan has no row: {:?}", names_with(&boxes, "chat-tool-"));
        assert!(names_with(&boxes, "chat-fold-").is_empty(), "at {width}: one call after the line is a row and no fold: {:?}", names_with(&boxes, "chat-fold-"));
        let edit = *boxes.get("chat-tool-3").unwrap_or_else(|| panic!("at {width}: the work that came after is a row: {:?}", names_with(&boxes, "chat-")));
        assert!(line.1 + line.3 <= edit.1 + 0.5, "at {width}: the line stands before the work: {line:?} then {edit:?}");
        assert!(line.0 >= 0.0 && line.0 + line.2 <= width + 0.5, "at {width}: the line is in the pane: {line:?}");
        assert!(line.3 < 60.0, "at {width}: one line, not the plan: {} high", line.3);
    }
}

#[gpui_kit::test]
fn an_approved_plan_is_one_line_before_the_work_and_its_call_has_no_row(cx: &mut TestAppContext) {
    the_line_stands_and_the_call_goes(cx, ("Yes, and manually approve edits", true));
}

#[gpui_kit::test]
fn a_refused_plan_is_one_line_before_the_work_and_its_call_has_no_row_either(cx: &mut TestAppContext) {
    the_line_stands_and_the_call_goes(cx, ("No, keep planning", false));
}

#[gpui_kit::test]
fn a_plan_of_three_thousand_lines_is_no_more_to_draw_than_one_of_three(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, plan_turn(3_000, ("Yes, and manually approve edits", true)));
    let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    assert!(boxes.contains_key("chat-answered-1") && !boxes.contains_key("chat-tool-1"), "{:?}", names_with(&boxes, "chat-"));
    let height = boxes.get("chat-answered-1").map_or(0.0, |line| line.3);
    assert!(height < 60.0, "the plan is not in the line: {height} high");
}

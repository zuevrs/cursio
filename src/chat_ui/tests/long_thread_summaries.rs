//! What a Thread of a day makes again for each piece of the turn that goes on: the pills over the field (the files that the turns changed), and the summary of the Thread that each frame reads
//! (`RenderSummary`: the web address of a server, the helpers at work, the files the field offers). Each is kept for the rows before the turn that goes on, while the rows say that nothing was
//! changed among them (`Rows::first_changed_since`), and made again over the turn only. What each says is what a pass over every row says, after every piece and every change among the rows, and what
//! it counts is turns and passes, which no machine changes.

use super::*;
use crate::chat::{ChatLog, Detail, Event, How, Item, Rows, Tool, ToolState};
use crate::chat_ui::cursor::{Pills, TURNS_COUNTED, last_changes_card, session_changes, session_paths};

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "Worked".into(), secs: 3 }
}

fn edit(path: &str, added: usize, removed: usize) -> Item {
    let mut details = vec![Detail::File(path.to_string())];
    details.extend((0..added).map(|at| Detail::Added(format!("let line_{at} = {at};"))));
    details.extend((0..removed).map(|at| Detail::Removed(format!("let old_{at} = {at};"))));
    Item::Tool(Tool {
        id: format!("edit-{path}"),
        title: format!("Edit {path}"),
        kind: "edit".into(),
        state: ToolState::Done,
        details,
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn ran(at: usize) -> Item {
    Item::Tool(Tool {
        id: format!("run-{at}"),
        title: format!("Ran step {at}"),
        kind: "execute".into(),
        state: ToolState::Done,
        details: vec![Detail::Output(format!("line {at}"))],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

/// The pills, asked of the rows, and what a pass over every turn says of them: they must be the same.
fn agree(pills: &mut Pills, rows: &Rows, cwd: &str, said: &str) {
    let items: &[Item] = rows;
    let due = pills.due_in(rows, cwd);
    assert_eq!(due.unwrap_or((0, 0, 0)), session_changes(items, cwd), "the changes, {said}");
    assert_eq!(pills.card(), last_changes_card(items, cwd), "the card, {said}");
    assert_eq!(pills.paths(), session_paths(items, cwd).as_slice(), "the files, {said}");
}

#[test]
fn the_turns_that_ended_are_counted_once_each_however_many_rows_come_after_them() {
    TURNS_COUNTED.with(|turns| turns.set(0));
    let mut rows = Rows::new(Vec::new());
    let mut pills = Pills::default();
    let mut footers = 0;
    for turn in 0..60 {
        for item in [user(), ran(turn), edit(&format!("src/file_{}.rs", turn % 7), 2, 1), ran(turn + 1_000), footer()] {
            let ended = matches!(item, Item::Footer { .. });
            rows.push(item);
            footers += usize::from(ended);
            agree(&mut pills, &rows, "", &format!("turn {turn}, {} rows", rows.len()));
        }
        // Rows that come after the turn, as an answer is written.
        rows.push(Item::Said("The words of it.".into()));
        agree(&mut pills, &rows, "", &format!("turn {turn}, after its words"));
    }
    let counted = TURNS_COUNTED.with(|turns| turns.get());
    assert_eq!(counted, footers, "{} rows have {footers} turns that ended, and each was counted {} times over", rows.len(), counted as f64 / footers as f64);
    assert_eq!(pills.paths().len(), 7);
}

#[test]
fn a_row_changed_among_the_turns_that_were_counted_makes_them_counted_again() {
    let mut rows = Rows::new(Vec::new());
    let mut pills = Pills::default();
    for turn in 0..12 {
        for item in [user(), edit(&format!("src/file_{turn}.rs"), 3, 0), footer()] {
            rows.push(item);
        }
        agree(&mut pills, &rows, "", &format!("turn {turn}"));
    }
    // An old call is told again with another file and more lines, and then the Thread grows: what the pills say is what every turn says now.
    if let Some(Item::Tool(tool)) = rows.get_mut(4) {
        tool.details.push(Detail::File("src/late.rs".into()));
        tool.details.push(Detail::Added("let late = 1;".into()));
    }
    rows.push(Item::Said("More words.".into()));
    agree(&mut pills, &rows, "", "after a call of an old turn was told again");
    assert!(pills.paths().iter().any(|path| path == "src/late.rs"));
    // The rows are cut back to before most of the turns, and grow again with others.
    rows.truncate(8);
    rows.push(Item::Said("Other words.".into()));
    agree(&mut pills, &rows, "", "after the rows were cut back");
    rows.push(edit("src/after.rs", 1, 1));
    rows.push(footer());
    agree(&mut pills, &rows, "", "after a turn that came after the cut");
    // Rows that were taken out of the middle, and put in the middle.
    let _ = rows.remove(1);
    rows.insert(2, edit("src/inside.rs", 2, 0));
    rows.push(Item::Said("Words.".into()));
    agree(&mut pills, &rows, "", "after rows were taken out and put in");
    // The folder that the Thread works in is another: the agent's own files are not the same ones.
    rows.push(Item::Said("And more.".into()));
    agree(&mut pills, &rows, "/work/other", "under another folder");
    rows.push(Item::Said("And more still.".into()));
    agree(&mut pills, &rows, "/work/project", "under the first folder again");
}

#[test]
fn a_thread_that_is_replaced_by_another_is_counted_from_its_first_turn() {
    let mut pills = Pills::default();
    let mut rows = Rows::new(vec![user(), edit("src/a.rs", 1, 0), footer(), user(), edit("src/b.rs", 1, 0), footer()]);
    agree(&mut pills, &rows, "", "the first Thread");
    rows = Rows::new(vec![user(), edit("src/c.rs", 2, 0), footer(), user(), ran(1), Item::Said("Words.".into()), Item::Said("More.".into())]);
    agree(&mut pills, &rows, "", "another Thread of more rows");
    assert_eq!(pills.paths(), ["src/c.rs".to_string()]);
}

// ---- the summary of the Thread --------------------------------------------------------------------------------------------

/// The turn that is set from, as the list sets it (`ChatView::sync`).
fn turn_cut(log: &ChatLog) -> usize {
    let last = log.items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).unwrap_or(0);
    let last = super::list_slots::turn_opening(&log.items, log.history, last);
    crate::chat::first_try(&log.items, last)
}

/// What the summary that a pass over all the rows makes says, as one value to compare.
fn said(summary: &RenderSummary) -> String {
    format!(
        "told {} len {} footer {:?} plan {:?} running {} url {:?} suggestions {:?} queued {:?} ask {:?}",
        summary.told,
        summary.len,
        summary.last_footer,
        summary.last_plan,
        summary.running_subagents,
        summary.localhost_url,
        summary.derived_suggestions,
        summary.queued_rows,
        summary.open_ask,
    )
}

/// The events of a turn that is written one piece at a time: what the person said, thoughts, words, and calls that begin and end, one of which prints the address of a server, one that begins a
/// helper, and the end of the turn.
fn turn_events(turn: usize, with_server: bool) -> Vec<Event> {
    let mut events = vec![Event::User { text: format!("Turn {turn}: do the next thing"), queued: false, files: Vec::new() }, Event::Started];
    events.push(Event::Thought { text: format!("Thinking about turn {turn}.") });
    events.push(Event::Said { text: "Looking at it.".into(), fresh: true });
    for piece in 0..4 {
        events.push(Event::Said { text: format!(" And piece {piece} of the words."), fresh: false });
        let id = format!("call-{turn}-{piece}");
        let title = format!("Run step {turn}.{piece}");
        let (kind, agent) = if piece == 2 { ("execute", Some("explorer".to_string())) } else { ("execute", None) };
        events.push(Event::ToolBegan { id: id.clone(), title: title.clone(), kind: kind.into(), parent: None, agent, args: None });
        let mut printed = vec![Detail::Output(format!("line {turn} {piece}"))];
        if with_server && piece == 1 {
            printed.push(Detail::Output(format!("Local: http://localhost:51{turn:02}/")));
        }
        events.push(Event::ToolEnded { id, title, ok: true, details: printed, stopped: false });
    }
    events.push(Event::Said { text: "That is done.".into(), fresh: true });
    events.push(Event::Done { how: How::Fine, words: "Worked".into(), secs: 12 });
    events
}

#[test]
fn what_a_piece_of_the_turn_makes_of_the_summary_is_what_a_pass_over_every_row_makes() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/work/project".into(), ready: true, session: Some("s-1".into()) });
    let (mut tree, mut summary) = (crate::chat_tools::Tree::default(), RenderSummary::default());
    let mut quick = 0;
    let mut pieces = 0;
    for turn in 0..9 {
        for event in turn_events(turn, turn % 3 == 1) {
            let ends = matches!(event, Event::Done { .. });
            log.apply(event);
            let cut = turn_cut(&log);
            tree = crate::chat_tools::Tree::of_from(&log.items, cut, &tree);
            tree.carry(&log.items, &log.going_on);
            let next = RenderSummary::compute_from(&log, &tree, cut, &summary);
            let whole = RenderSummary::compute(&log, &tree);
            assert_eq!(said(&next), said(&whole), "turn {turn}, {} rows, the turn is set from {cut}", log.items.len());
            pieces += 1;
            quick += usize::from(next.prefix_cut == cut && cut > 0);
            summary = next;
            if ends {
                assert!(summary.last_footer.is_some());
            }
        }
    }
    assert!(summary.localhost_url.is_some(), "the address that a call printed is the Thread's");
    assert!(quick * 2 > pieces, "{quick} of {pieces} pieces were made over the turn alone");
}

#[test]
fn a_call_of_an_earlier_turn_that_is_told_again_is_not_taken_from_what_was_made_before() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/work/project".into(), ready: true, session: Some("s-1".into()) });
    for turn in 0..3 {
        for event in turn_events(turn, false) {
            log.apply(event);
        }
    }
    for event in [Event::User { text: "And now".into(), queued: false, files: Vec::new() }, Event::Started, Event::Said { text: "On it.".into(), fresh: true }] {
        log.apply(event);
    }
    let (mut tree, mut summary) = (crate::chat_tools::Tree::of(&log.items), RenderSummary::default());
    let look = |log: &ChatLog, tree: &mut crate::chat_tools::Tree, summary: &mut RenderSummary| {
        let cut = turn_cut(log);
        *tree = crate::chat_tools::Tree::of_from(&log.items, cut, tree);
        let next = RenderSummary::compute_from(log, tree, cut, summary);
        assert_eq!(said(&next), said(&RenderSummary::compute(log, tree)));
        *summary = next;
    };
    look(&log, &mut tree, &mut summary);
    look(&log, &mut tree, &mut summary);
    // The helper that the second turn began says an address when its end is told again (a helper's card is the one call that is looked for in the turns before), and a call begins another helper now.
    log.apply(Event::ToolEnded { id: "call-1-2".into(), title: "Run step 1.2".into(), ok: true, details: vec![Detail::Output("Local: http://localhost:4000/".into())], stopped: false });
    log.apply(Event::Said { text: " More of it.".into(), fresh: false });
    look(&log, &mut tree, &mut summary);
    assert_eq!(summary.localhost_url.as_ref().map(|found| found.1.as_str()), Some("127.0.0.1:4000"), "what an old call printed is found");
    log.apply(Event::ToolBegan { id: "new".into(), title: "Run a helper".into(), kind: "execute".into(), parent: None, agent: Some("explorer".into()), args: None });
    look(&log, &mut tree, &mut summary);
    assert!(summary.running_subagents >= 1, "a helper that begins in the turn that goes on is at work");
}

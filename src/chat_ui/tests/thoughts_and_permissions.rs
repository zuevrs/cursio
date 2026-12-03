//! The two things that leave a row out of a run of work meet in `slots_when`: a thought that is not shown (`Thoughts::Off`) and a permission
//! that was allowed (the tool it let stands for it). Two changes mended them in one round and the merge put them together by hand; these say
//! that neither undoes the other, in rows that are set from the start and in rows that are set again from the last turn.

use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn thought(text: &str) -> Item {
    Item::Thought(text.into())
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn tool(id: &str, title: &str) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: "edit".into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn allowed(title: &str) -> Item {
    Item::Ask(Box::new(Ask {
        id: 1,
        what: AskKind::Permission,
        title: title.into(),
        details: Vec::new(),
        offers: vec!["Allow".into()],
        shape: Default::default(),
        answer: Some(chat::Answer { label: Some("Allowed".into()), ok: true }),
    }))
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 7 }
}

fn set(thoughts: Thoughts, items: &[Item], from: usize, prev: &[Slot]) -> Vec<Slot> {
    slots_when(thoughts, Calls::Every, 0, items, &[], &chat_tools::Tree::of(items), from, prev, None)
}

/// A finished turn: the agent thought, edited with a permission it was given, thought, read, thought again and said what it did.
/// 0 the question, 1 a thought, 2 the edit, 3 the permission that was allowed, 4 a thought, 5 the read, 6 a thought, 7 the answer, 8 the end.
fn turn() -> Vec<Item> {
    vec![user("go"), thought("a"), tool("1", "Edit a.rs"), allowed("Edit a.rs"), thought("b"), tool("2", "Read b.rs"), thought("c"), said("Done."), footer()]
}

#[test]
fn with_the_thoughts_shown_an_allowed_permission_is_a_step_inside_the_one_run() {
    let slots = set(Thoughts::On, &turn(), 0, &[]);
    assert_eq!(slots[1].shown, Shown::Run(6), "the run begins at the first thought and takes in the whole of the work");
    assert_eq!(slots[2].shown, Shown::Inside(1));
    assert_eq!(slots[3].shown, Shown::Hidden, "the allowed permission has no row of its own");
    assert_eq!(slots[4].shown, Shown::Inside(1));
    assert_eq!(slots[5].shown, Shown::Inside(1));
    assert_eq!(slots[6].shown, Shown::Inside(1));
}

#[test]
fn with_the_thoughts_off_the_run_is_what_the_work_was_with_no_thought_and_no_permission_in_it() {
    let slots = set(Thoughts::Off, &turn(), 0, &[]);
    assert_eq!(slots[1].shown, Shown::Hidden, "a thought that is not shown has no row and no run begins at it");
    assert_eq!(slots[2].shown, Shown::Run(4), "the run is the edit to the read: the permission and the thought between them are passed over");
    assert_eq!(slots[3].shown, Shown::Hidden, "the allowed permission has no row of its own");
    assert_eq!(slots[4].shown, Shown::Hidden, "a thought that is not shown has no row inside a run either");
    assert_eq!(slots[5].shown, Shown::Inside(2));
    assert_eq!(slots[6].shown, Shown::Hidden, "a thought at the end of the work does not stay at the end of the run");
    assert!(slots[2].shut && slots[2].worked == Some(7), "the turn is over and the agent said something after the work: one shut line with its time");
}

#[test]
fn a_permission_that_ends_the_work_is_not_the_end_of_the_run_and_a_thought_after_it_is_not_either() {
    // The work ends with an edit that was let, then a thought, then what the agent said.
    let items = vec![user("go"), tool("1", "Read a.rs"), tool("2", "Edit b.rs"), allowed("Edit b.rs"), thought("last"), said("Done."), footer()];
    for thoughts in [Thoughts::On, Thoughts::Off] {
        let slots = set(thoughts, &items, 0, &[]);
        assert!(matches!(slots[1].shown, Shown::Run(_)), "{thoughts:?}: the run begins at the read");
        assert_eq!(slots[3].shown, Shown::Hidden, "{thoughts:?}: the allowed permission has no row");
        let Shown::Run(count) = slots[1].shown else { unreachable!() };
        let end = 1 + count;
        assert!(end <= 5, "{thoughts:?}: the run (to {end}) does not take in what the agent said");
        assert_eq!(slots[5].shown, Shown::Plain, "{thoughts:?}: what the agent said stays a row of its own");
        assert!(slots[4].shown == Shown::Hidden || thoughts == Thoughts::On, "{thoughts:?}: a thought that is not shown has no row");
    }
}

#[test]
fn rows_set_again_from_the_last_turn_are_the_rows_set_from_the_start() {
    let mut items = turn();
    items.push(user("next"));
    items.extend(turn().into_iter().skip(1));
    let from = 9;
    assert!(matches!(items[from], Item::User { .. }));
    for thoughts in [Thoughts::On, Thoughts::Off] {
        let full = set(thoughts, &items, 0, &[]);
        let again = set(thoughts, &items, from, &full);
        assert_eq!(again, full, "{thoughts:?}: setting the last turn again must give what setting all of it gave");
    }
}

/// The select of an extension (pi's `Extension UI`) reaches the window as a permission, with a head. It is a question: what the user picked is
/// theirs and stays as a line of its own, and the call that stands before it is not paired with the pick.
fn extension_select(title: &str, picked: &str) -> Item {
    Item::Ask(Box::new(Ask {
        id: 2,
        what: AskKind::Permission,
        title: title.into(),
        details: Vec::new(),
        offers: vec!["Rust CLI".into(), "Rust library".into(), "Cancel".into()],
        shape: chat::Shape {
            head: Some("Extension UI".into()),
            ways: vec!["allow_once".into(), "allow_once".into(), "reject_once".into()],
            ..Default::default()
        },
        answer: Some(chat::Answer { label: Some(picked.into()), ok: true }),
    }))
}

#[test]
fn the_pick_of_an_extensions_select_keeps_its_line_where_an_allowed_permission_has_none() {
    let title = "Extension Ask: Pick a template";
    let items = vec![user("go"), tool("1", title), extension_select(title, "Rust library"), said("Done."), footer()];
    let pairs = crate::chat_ui::govern::PermissionPairs::of(&items);
    assert_eq!(pairs.tool_for_ask(2), None, "a select is no permission for the call that stands before it");
    assert!(!pairs.permission_hidden(&items, 2), "what was picked is not left out");
    // Cursor's way (fix7_thread_look): no call carries the word `Allowed` any more, so the pick has nothing to be mistaken for; it has no call.
    assert_eq!(pairs.ask_for_tool(1), None, "the call has no permission of its own that a pick could stand for");
    for thoughts in [Thoughts::On, Thoughts::Off] {
        let slots = set(thoughts, &items, 0, &[]);
        assert_ne!(slots[2].shown, Shown::Hidden, "{thoughts:?}: what the user picked keeps its line");
    }
}

#[test]
fn a_select_beside_an_allowed_permission_does_not_bring_the_permission_back() {
    let title = "Extension Ask: Pick a template";
    let items = vec![user("go"), tool("1", "Edit a.rs"), allowed("Edit a.rs"), tool("2", title), extension_select(title, "Rust library"), said("Done."), footer()];
    let slots = set(Thoughts::On, &items, 0, &[]);
    assert_eq!(slots[2].shown, Shown::Hidden, "the allowed permission still has no row");
    assert_ne!(slots[4].shown, Shown::Hidden, "the pick of the select keeps its row");
}

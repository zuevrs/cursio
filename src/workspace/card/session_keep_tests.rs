//! What a search or an agent chosen in the funnel leaves in the list (b3723, his A1065a-b; Cursor's list shows a row when it is pinned, or passes the filter, or is among the rows
//! kept in view, the one just opened being one of them): a pinned session stays whatever is typed or chosen, and the agent whose tab is in front keeps its row among the agents at
//! work. The window is a real one, with the real input path.

use super::session_archive_tests::{described, key, panel, past, settle};
use super::*;
use crate::workspace::popover_kit::click;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::time::UNIX_EPOCH;

/// Words typed in the field of the head, as the person's own: the list is asked again by the frame that follows.
fn type_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, words: &str) {
    // The field is made with the first frame of the panel.
    crate::workspace::popover_kit::spots(cx, handle, "session-");
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the panel has its filter");
        field.update(cx, |field, cx| field.preset(words, window, cx));
        view.update(cx, |_, cx| cx.notify());
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// The rows of the sessions that are over, as the dump tells them.
fn rows_of(out: &str) -> Vec<&str> {
    out.lines().filter(|line| line.starts_with("session ")).collect()
}

/// A session of an agent that is not Claude Code, so that a list has a second agent to choose from.
fn past_of(product: sessions::Product, id: &str, title: &str, minutes: u64) -> sessions::Past {
    sessions::Past { product, ..past(id, title, minutes) }
}

#[gpui_kit::test]
fn a_pinned_session_stays_in_the_list_while_the_words_typed_leave_it_out(cx: &mut TestAppContext) {
    let list = vec![past("keep-1", "Fix the loader", 30), past("keep-2", "Write the changelog", 60), past("keep-3", "Tune the build", 90)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&list[0]), session_marks::Edit::Pin(true), cx)));
    settle(cx, handle);

    type_in_the_field(cx, handle, &view, "changelog");
    let out = described(cx, &view);
    let rows = rows_of(&out);
    assert_eq!(rows.len(), 2, "the session that answers and the one that is pinned: {out}");
    assert!(rows[0].contains("pinned") && rows[0].contains("Fix the loader"), "the pinned one stays, at the top: {out}");
    assert!(rows[1].contains("Write the changelog"), "{out}");
    assert!(!out.contains("Tune the build"), "a session that is not pinned and does not answer is left out: {out}");

    // Words that nothing answers: what is pinned is all that is left.
    type_in_the_field(cx, handle, &view, "zzzz");
    let out = described(cx, &view);
    assert_eq!(rows_of(&out).len(), 1, "{out}");
    assert!(rows_of(&out)[0].contains("Fix the loader"), "{out}");

    // Nothing typed: all of them, as before.
    type_in_the_field(cx, handle, &view, "");
    assert_eq!(rows_of(&described(cx, &view)).len(), 3);
}

#[gpui_kit::test]
fn a_pinned_session_stays_in_the_list_while_an_agent_chosen_in_the_funnel_leaves_it_out(cx: &mut TestAppContext) {
    let list = vec![
        past("keep-c1", "Fix the loader", 30),
        past("keep-c2", "Write the changelog", 60),
        past_of(sessions::Product::Codex, "keep-x1", "Run the tests", 45),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&list[0]), session_marks::Edit::Pin(true), cx)));
    settle(cx, handle);

    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", "sessions-filter-codex");
    settle(cx, handle);
    let out = described(cx, &view);
    let rows = rows_of(&out);
    assert_eq!(rows.len(), 2, "the agent chosen and the one that is pinned: {out}");
    assert!(rows[0].contains("pinned") && rows[0].contains("Fix the loader"), "{out}");
    assert!(rows[1].contains("Run the tests"), "{out}");
    assert!(!out.contains("Write the changelog"), "{out}");
}

// DELETED (his A1089a, rule 8): the tests of rows of the Running group of the old panel at the left (and of the walks and fields that read them): no row of the group is drawn any more, a Thread at work is a row of the list's tabs.
#[test]
fn a_pinned_session_passes_the_words_the_agents_and_the_states_that_leave_it_out_and_the_others_still_do_not() {
    let item = |agent: &str, id: &str, title: &str, secs: u64| Item {
        key: session_marks::key_of(agent, id),
        agent: agent.to_string(),
        title: title.to_string(),
        cwd: PathBuf::from("/work/api"),
        at: Some(UNIX_EPOCH + Duration::from_secs(secs)),
        untitled: false,
        pr: None,
    };
    let items = vec![item("Claude Code", "c1", "Fix the loader", 900), item("Codex", "x1", "Write the changelog", 800), item("omp", "o1", "Tune the build", 700)];
    let mut marks = Marks::default();
    marks.apply(&items[0].key, &Edit::Pin(true), 1_000_000_000);
    let titles = |out: &Arranged| -> Vec<&str> { out.pinned.iter().chain(&out.rest).map(|&at| items[at].title.as_str()).collect() };

    let by_words = arrange(&items, &marks, &Filter { text: "changelog".into(), ..Filter::default() }, None);
    assert_eq!(titles(&by_words), ["Fix the loader", "Write the changelog"], "the pinned one first, then what answers");
    assert_eq!(by_words.pinned, [0]);

    let by_agent = arrange(&items, &marks, &Filter { agents: ["codex".to_string()].into(), ..Filter::default() }, None);
    assert_eq!(titles(&by_agent), ["Fix the loader", "Write the changelog"], "the agent chosen, and the pinned one that is of another");

    let by_state = arrange(&items, &marks, &Filter { prs: [Pick::Merged].into(), ..Filter::default() }, None);
    assert_eq!(titles(&by_state), ["Fix the loader"], "no session has a merged pull request: the pinned one is all that is left");

    // The same words with nothing pinned: nothing is left, as it was.
    let unpinned = arrange(&items, &Marks::default(), &Filter { text: "zzzz".into(), ..Filter::default() }, None);
    assert!(titles(&unpinned).is_empty());
}

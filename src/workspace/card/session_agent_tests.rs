//! What a Sessions row offers from the agent that keeps the session: `Delete…` only where the agent lists a delete of its own, a question first that names the agent's own list, the
//! record of Cursio's own going with the session once the agent says it is gone, and the words `Cursio's record only` on the lines that change nothing in an agent that lists no method
//! for them. No test here starts an agent: what it answers is said by the test (`session_agent::ANSWER`).

use super::session_agent::{self, ANSWER, RECORD_ONLY};
use super::session_archive_tests::{key, mark_of, panel, past, settle};
use super::session_marks::Edit;
use super::session_rows::SessionDo;
use super::*;
use crate::acp::Kept;
use crate::vendors::session_reach;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A row of the agent `product`, as the list reads it.
fn row_of(product: sessions::Product, id: &str, title: &str) -> sessions::Past {
    sessions::Past { product, ..past(id, title, 30) }
}

/// What the agent answers to the next ask, for this thread.
fn the_agent_says(kept: Option<Kept>) {
    ANSWER.with(|slot| *slot.borrow_mut() = kept);
}

/// The lines of the menu of the first row of the list, as the probes name them.
fn menu_of_the_first_row(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    click(cx, handle, "session-", "session-menu-0");
    cx.executor().run_until_parked();
    drawn(cx, handle, "session-menu-")
}

fn asking(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| view.read(cx).files.card.agent_ask.asking_about().map(str::to_string))
}

fn asking_name(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| view.read(cx).files.card.agent_ask.asking_name().map(str::to_string))
}

fn deleting(cx: &mut TestAppContext, view: &Entity<Workspace>, session: &sessions::Past) -> bool {
    cx.update(|cx| view.read(cx).files.card.agent_ask.is_deleting(&key(session)))
}

#[test]
fn every_line_of_the_menus_of_the_sessions_list_has_a_picture_of_its_own() {
    use super::family_rows::{FamilyDo, family_icon};
    use crate::wire::WakeMode;
    use crate::workspace::handoff::Carry;
    use std::collections::HashSet;
    // `session_icon` and `family_icon` have no `_` arm, so a line that is added does not build until it has a picture; here the pictures of one menu are told apart, in each state of the row
    // (the line that undoes a pin or an archive has the picture of undoing it).
    let acts = [
        SessionDo::Chat,
        SessionDo::Resume,
        SessionDo::Rename,
        SessionDo::Pin,
        SessionDo::Archive,
        SessionDo::CopyId,
        SessionDo::CopyCommand,
        SessionDo::Reveal,
        SessionDo::Carry(Carry::Fork),
        SessionDo::Carry(Carry::Door),
        SessionDo::Note,
        SessionDo::RemoveNote,
        SessionDo::ArchiveOlder,
        SessionDo::CopyMarkdown,
        SessionDo::Move(0),
        SessionDo::MoveNew,
        SessionDo::MoveOut,
        SessionDo::CopyBranch,
        SessionDo::CopyPull,
        SessionDo::Snooze,
        SessionDo::Unsnooze,
        SessionDo::Delete,
    ];
    for (pinned, archived) in [(false, false), (true, true)] {
        let mut seen = HashSet::new();
        for what in acts {
            let icon = session_agent::session_icon(what, pinned, archived);
            assert!(seen.insert(icon), "{what:?} has the picture {icon} that another line of the menu has");
        }
    }
    assert_ne!(session_agent::session_icon(SessionDo::Pin, false, false), session_agent::session_icon(SessionDo::Pin, true, false));
    assert_ne!(session_agent::session_icon(SessionDo::Archive, false, false), session_agent::session_icon(SessionDo::Archive, false, true));
    let family = [
        FamilyDo::Open,
        FamilyDo::OpenParent,
        FamilyDo::MarkRead,
        FamilyDo::MarkUnread,
        FamilyDo::End,
        FamilyDo::Wake(WakeMode::End),
        FamilyDo::Wake(WakeMode::Stuck),
        FamilyDo::Wake(WakeMode::Off),
        FamilyDo::MoveToWindow,
        FamilyDo::Beside,
        FamilyDo::ToTab,
    ];
    let mut seen = HashSet::new();
    for what in family {
        let icon = family_icon(what);
        assert!(seen.insert(icon), "{what:?} has the picture {icon} that another line of the menu has");
    }
}

#[test]
fn a_line_that_changes_only_cursios_record_says_so_and_a_rename_says_it_where_the_agent_lists_no_title() {
    for product in sessions::Product::all() {
        let reach = session_reach::of(product.id());
        let note = |what| session_agent::line_look(what, reach).note.map(|note| note.to_string());
        assert_eq!(note(SessionDo::Rename).is_some(), !reach.title, "{}: a rename that no title of the agent's takes is Cursio's", product.name());
        assert!(note(SessionDo::Archive).is_some(), "{}: no agent lists an archive, so the fold is Cursio's record on every row, one whose agent can delete too", product.name());
        for says_nothing in [SessionDo::Pin, SessionDo::Chat, SessionDo::Resume, SessionDo::CopyId, SessionDo::Note] {
            assert_eq!(note(says_nothing), None, "{}: a line that has nothing to do with the agent's list says nothing of it", product.name());
        }
        assert!(session_agent::line_look(SessionDo::Delete, reach).destructive, "a delete is the red of a line that throws away");
        for noted in [note(SessionDo::Rename), note(SessionDo::Archive)].into_iter().flatten() {
            assert_eq!(noted, RECORD_ONLY);
        }
    }
}

#[test]
fn what_cursio_keeps_of_a_session_that_is_deleted_is_nothing_at_all() {
    let key = "claude:gone";
    let mut marks = session_marks::Marks::default();
    for edit in [Edit::Name(Some("my name".into())), Edit::Pin(true), Edit::Archive(true)] {
        marks.apply(key, &edit, 10);
    }
    assert_eq!(marks.len(), 1, "the person's own record of it");
    for (key, edit) in session_agent::forgetting(key) {
        marks.apply(&key, &edit, 20);
    }
    assert_eq!(marks.len(), 0, "a session left with no mark is forgotten, and the delete leaves none");
}

#[gpui_kit::test]
fn the_line_delete_is_in_the_menu_of_a_row_whose_agent_lists_a_delete_and_of_no_other(cx: &mut TestAppContext) {
    for (product, lists) in [(sessions::Product::Claude, true), (sessions::Product::Codex, true), (sessions::Product::Pi, true), (sessions::Product::Omp, false), (sessions::Product::Gemini, false)] {
        let (_guard, handle, _view) = panel(cx, 244.0, vec![row_of(product, &format!("menu-{}", product.name()), "Fix the loader")]);
        settle(cx, handle);
        let lines = menu_of_the_first_row(cx, handle);
        assert_eq!(lines.iter().any(|line| line == "session-menu-delete"), lists, "{}: {lines:?}", product.name());
        assert!(lines.iter().any(|line| line == "session-menu-hide"), "{}: the fold is there for every agent: {lines:?}", product.name());
        if lists {
            let at = spots(cx, handle, "session-menu-");
            let last_other = lines.iter().filter(|line| *line != "session-menu-delete").map(|line| at[line.as_str()][1]).fold(f32::MIN, f32::max);
            assert!(at["session-menu-delete"][1] > last_other, "{}: the delete stands last, apart from the lines that keep: {at:?}", product.name());
        }
    }
}

#[gpui_kit::test]
fn delete_asks_first_and_cancel_asks_the_agent_nothing_and_changes_nothing(cx: &mut TestAppContext) {
    let session = row_of(sessions::Product::Claude, "ask-cancel", "Fix the loader");
    let (_guard, handle, view) = panel(cx, 244.0, vec![session.clone()]);
    settle(cx, handle);
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&session), Edit::Pin(true), cx)));
    the_agent_says(Some(Kept::Done));
    menu_of_the_first_row(cx, handle);
    click(cx, handle, "session-menu-", "session-menu-delete");
    cx.executor().run_until_parked();
    assert_eq!(asking(cx, &view).as_deref(), Some(key(&session).as_str()), "the question is open for the row");
    let card = spots(cx, handle, "session-delete-");
    assert!(card.contains_key("session-delete-ask") && card.contains_key("session-delete-cancel") && card.contains_key("session-delete-yes"), "{card:?}");
    assert!(!deleting(cx, &view, &session), "nothing is asked of the agent before the person says yes");

    click(cx, handle, "session-delete-", "session-delete-cancel");
    cx.executor().run_until_parked();
    assert_eq!(asking(cx, &view), None, "Cancel closes the question");
    assert!(!deleting(cx, &view, &session));
    assert!(mark_of(cx, &view, &session).is_some_and(|mark| mark.pinned), "and the record is as it was");
    the_agent_says(None);
}

#[test]
fn the_name_in_the_head_of_the_question_is_one_line_and_is_cut_at_a_whole_cluster() {
    assert_eq!(session_agent::name_for_head("Fix the loader"), "Fix the loader");
    assert_eq!(session_agent::name_for_head("  Fix\n the   loader "), "Fix the loader", "a first message of several lines is one line");
    let long = "Port the importer to the new schema and then run the whole suite";
    let cut = session_agent::name_for_head(long);
    assert!(cut.ends_with('\u{2026}') && cut.chars().count() <= 33, "{cut}");
    assert!(long.starts_with(cut.trim_end_matches('\u{2026}')), "the start of the name, and nothing else: {cut}");
    // A family of emoji that the count would cut through is left out whole, not torn.
    let family = format!("{}{}", "a".repeat(31), "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} and the rest");
    assert_eq!(session_agent::name_for_head(&family), format!("{}\u{2026}", "a".repeat(31)));
}

#[gpui_kit::test]
fn the_question_names_the_session_as_its_row_does_and_the_name_the_person_gave_comes_first(cx: &mut TestAppContext) {
    let session = row_of(sessions::Product::Claude, "ask-name", "Fix the loader");
    let (_guard, handle, view) = panel(cx, 244.0, vec![session.clone()]);
    settle(cx, handle);
    menu_of_the_first_row(cx, handle);
    click(cx, handle, "session-menu-", "session-menu-delete");
    cx.executor().run_until_parked();
    assert_eq!(asking_name(cx, &view).as_deref(), Some("Fix the loader"), "the agent's own title, which is what the row shows");
    click(cx, handle, "session-delete-", "session-delete-cancel");
    cx.executor().run_until_parked();

    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&session), Edit::Name(Some("Loader, my way".into())), cx)));
    settle(cx, handle);
    menu_of_the_first_row(cx, handle);
    click(cx, handle, "session-menu-", "session-menu-delete");
    cx.executor().run_until_parked();
    assert_eq!(asking_name(cx, &view).as_deref(), Some("Loader, my way"), "the row shows the name the person gave it, and so does the question");
    click(cx, handle, "session-delete-", "session-delete-cancel");
    cx.executor().run_until_parked();
    assert_eq!(asking_name(cx, &view), None, "Cancel closes it");
}

#[gpui_kit::test]
fn escape_is_cancel_and_a_second_press_of_the_line_while_the_question_is_open_is_not_a_second_question(cx: &mut TestAppContext) {
    let session = row_of(sessions::Product::Codex, "ask-escape", "Write the changelog");
    let (_guard, handle, view) = panel(cx, 244.0, vec![session.clone()]);
    settle(cx, handle);
    menu_of_the_first_row(cx, handle);
    click(cx, handle, "session-menu-", "session-menu-delete");
    cx.executor().run_until_parked();
    assert!(asking(cx, &view).is_some());
    cx.update_window(handle, |_, window, cx| {
        gpui_kit::test::TestWindowExt::press(window, "escape", cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
    assert_eq!(asking(cx, &view), None, "Escape is Cancel");
}

#[gpui_kit::test]
fn when_the_agent_says_it_is_deleted_the_row_and_the_record_of_cursio_go_with_it(cx: &mut TestAppContext) {
    let session = row_of(sessions::Product::Claude, "ask-done", "Fix the loader");
    let (_guard, handle, view) = panel(cx, 244.0, vec![session.clone()]);
    settle(cx, handle);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.mark_session(&key(&session), Edit::Name(Some("my name".into())), cx);
            ws.write_session_note(&key(&session), Some("a note".into()), cx);
        })
    });
    assert!(mark_of(cx, &view, &session).is_some());
    the_agent_says(Some(Kept::Done));
    menu_of_the_first_row(cx, handle);
    click(cx, handle, "session-menu-", "session-menu-delete");
    cx.executor().run_until_parked();
    click(cx, handle, "session-delete-", "session-delete-yes");
    cx.executor().run_until_parked();
    assert_eq!(asking(cx, &view), None, "the question is answered");
    assert!(!deleting(cx, &view, &session), "and the agent is not being asked any more");
    assert!(mark_of(cx, &view, &session).is_none(), "the name and the pin of Cursio's record went with the session");
    assert!(cx.update(|cx| view.read(cx).session_note(&key(&session)).is_none()), "and so did its note");
    the_agent_says(None);
}

#[gpui_kit::test]
fn when_the_agent_will_not_or_does_not_offer_it_nothing_of_cursios_record_is_changed(cx: &mut TestAppContext) {
    for answer in [Kept::NotOffered, Kept::Failed("it wants you signed in".into())] {
        let session = row_of(sessions::Product::Pi, &format!("ask-refused-{answer:?}").replace([' ', '"', '(', ')'], "-"), "Tune the build");
        let (_guard, handle, view) = panel(cx, 244.0, vec![session.clone()]);
        settle(cx, handle);
        cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&session), Edit::Pin(true), cx)));
        the_agent_says(Some(answer.clone()));
        menu_of_the_first_row(cx, handle);
        click(cx, handle, "session-menu-", "session-menu-delete");
        cx.executor().run_until_parked();
        click(cx, handle, "session-delete-", "session-delete-yes");
        cx.executor().run_until_parked();
        assert!(mark_of(cx, &view, &session).is_some_and(|mark| mark.pinned), "{answer:?}: the session is still in the agent's list, so it is still in Cursio's");
        assert!(!deleting(cx, &view, &session), "{answer:?}: and the agent is not being waited for");
        the_agent_says(None);
    }
}

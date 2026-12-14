//! The page of an agent says how that agent is, in one quiet line in the frame `Cursio in <Agent>` (`build231_agents_page_health`, item 2): the worst thing that is wrong in
//! plain words and ONE button for its fix. (The six facts that `Details` opened under the old row are gone with the row.) An agent that has nothing wrong has no line, and
//! what the head or the line of hooks already says in its own word or button is not said again. What the model finds of the computer is read when the page is opened (a
//! window test reads nothing: it tells the page what the look would have found, `catalogue_told_health`).

use super::agents_update::the_page;
use super::*;
use crate::agents_health::{AdapterFound, Found, Sessions};
use crate::vendors::VendorId;
use crate::welcome::Standing as Hooks;
use std::path::PathBuf;

/// What the look at a computer found of an agent that has everything in place.
pub(super) fn fine(folder: &str) -> Found {
    Found {
        here: true,
        broken: None,
        version: Some("2.1.2".into()),
        place: None,
        signed_in: Some(true),
        no_sign_in_needed: false,
        hooks: Some(Hooks::Done),
        adapter: None,
        sessions: Some(Sessions::Counted { n: 3, more: false }),
        update: None,
        folder: Some(PathBuf::from(folder)),
    }
}

/// The page told what the look at the computer found.
pub(super) fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, found: Vec<(VendorId, Found)>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_told_health(found, cx);
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn an_agent_with_something_wrong_has_one_quiet_line_in_its_frame_with_the_one_button_and_one_with_nothing_wrong_has_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-line", &["Claude Code", "Codex"], Vec::new());
    // Until the look at the computer is back the page says nothing of how an agent is.
    told(cx, &view, Vec::new());
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  health claude-code: not read\n") && seen.contains("  health codex: not read\n"), "{seen}");
    assert!(!boxes.has("agent-page-health"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    // Claude Code has no hooks in it; Codex has all of its things in place. Cursio is set up in the test's home, so the hooks line has no `Set up` to say it with and the one
    // button of the line is the fix itself.
    told(cx, &view, vec![(VendorId::Claude, Found { hooks: Some(Hooks::Open), ..fine("/claude") }), (VendorId::Codex, fine("/codex"))]);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  health claude-code: hooks -- Hooks are not installed [Install hooks]\n"), "{seen}");
    assert!(seen.contains("  health codex: nothing to say\n"), "{seen}");
    for name in ["agent-page-health", "agents-health-fix-claude-code"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }

    // The line stands in the frame of Cursio's own part, and the button is at its right.
    let (frame, line, fix) = (boxes.at("agent-page-frame-cursio"), boxes.at("agent-page-health"), boxes.at("agents-health-fix-claude-code"));
    assert!(line.y >= frame.y - 0.5 && line.bottom() <= frame.bottom() + 0.5, "the line is in the frame: {frame:?} {line:?}");
    assert!(fix.x >= line.x + line.w / 2.0 && fix.right() <= line.right() + 0.5, "the button is at the right of the line: {line:?} {fix:?}");

    // Codex has nothing wrong: its page has no line, and no button.
    let boxes = super::agent_page::pick(cx, handle, "codex");
    for name in ["agent-page-health", "agents-health-fix-codex"] {
        assert!(!boxes.has(name), "{name} is not drawn");
    }
}

#[gpui_kit::test]
fn what_the_head_and_the_hooks_line_say_is_not_said_again_and_a_fix_that_the_heads_button_does_is_not_a_second_button(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-head", &["Claude Code", "Codex"], Vec::new());
    // Claude Code has no hooks and the head of its page has `Set up` (b5340; it was in the line of hooks): that IS the hooks, and the line of facts has nothing to add. Codex is signed out (how Check left
    // it): its head says `Needs sign-in` with its Sign in, the line does not say it again, and says what the head does not: its hooks are not in either, with the button of
    // another act (Cursio is set up in it in the test's home, so no `Set up` stands for them).
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            // MENDED to the new fact (the pack of fewer rows): the head of a page has the step of the hooks only for an agent that a Terminal tab opens (a Thread has its own way to hear the agent), so
            // Claude Code is the one that the Terminal opens here.
            view.show(&Config::parse("own_screen_agents = [\"Claude Code\"]\n").expect("a config"), ThemeChoice::Auto, cx);
            let home = view.setup_places();
            let claude = crate::welcome::Agent::Claude;
            assert!(agents_page::change(&home, claude, true).is_empty(), "Cursio is taken out of Claude Code in the test's home");
            let list = entries_of(&["Claude Code", "Codex"]).into_iter().zip([crate::catalogue::State::Ready, crate::catalogue::State::NeedsSignIn]).collect();
            view.catalogue_stand_in(list);
            cx.notify();
        })
    });
    let no_hooks = |folder: &str| Found { hooks: Some(Hooks::Open), ..fine(folder) };
    told(cx, &view, vec![(VendorId::Claude, no_hooks("/claude")), (VendorId::Codex, no_hooks("/codex"))]);
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains("  stand codex: Needs sign-in") && seen.contains("  stand claude-code: Needs setup"), "{seen}");
    assert!(seen.contains("  health claude-code: nothing to say\n"), "the step says it: {seen}");
    assert!(boxes.has("agent-page-hooks-set-up") && !boxes.has("agent-page-health") && !boxes.has("agents-health-fix-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.0.keys().any(|name| name.starts_with("agent-page-action-")), "Set up is the one door of the head and has the name that it had in the frame, so no second button is named for it: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let (head, door) = (boxes.at("agent-page-head"), boxes.at("agent-page-hooks-set-up"));
    assert!(door.y >= head.y - 0.5 && door.bottom() <= head.bottom() + 0.5, "and the one Set up is in the head, not in the frame as well: {head:?} {door:?}");
    assert!(seen.contains("  health codex: hooks -- Hooks are not installed [Install hooks]\n"), "{seen}");
    let boxes = super::agent_page::pick(cx, handle, "codex");
    assert!(boxes.has("agent-page-action-sign-in") && boxes.has("agents-health-fix-codex"), "the head's Sign in and the line's own fix: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("Signed out"), "the head says it: {}", said(cx, &view));
}

#[gpui_kit::test]
fn a_fix_that_opens_a_folder_shows_it_and_nothing_is_run(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-folder", &["Codex"], Vec::new());
    let folder = crate::testkit::scratch::fresh("agents-health-folder-of-codex");
    told(cx, &view, vec![(VendorId::Codex, Found { hooks: Some(Hooks::Trouble("hooks.json is not valid JSON".into())), ..fine(&folder.to_string_lossy()) })]);
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains("  health codex: hooks -- Its settings file cannot be read [Show folder]\n"), "{seen}");
    assert!(boxes.has("agents-health-fix-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    super::agents_calm::press_into(cx, handle, &view, "agents-health-fix-codex");
    let opened = crate::files::opened();
    assert!(opened.iter().any(|line| line.contains(folder.to_string_lossy().as_ref())), "the folder is shown in the file manager: {opened:?}");
}

#[gpui_kit::test]
fn the_line_of_an_adapter_that_is_not_the_pinned_one_has_the_button_that_moves_it_and_that_of_sessions_that_cannot_be_read_has_the_folder(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-adapter", &["Claude Code"], Vec::new());
    let adapter = AdapterFound { disk: crate::adapters::OnDisk::Installed { version: Some("0.0.1".into()), trial: false }, cached: None };
    told(cx, &view, vec![(VendorId::Claude, Found { adapter: Some(adapter), ..fine("/claude") })]);
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains("  health claude-code: adapter -- The adapter is 0.0.1, this Cursio uses "), "{seen}");
    // MENDED to the new fact (the owner's A741: the row said that the versions differ and had nothing to press; fix365 gave it `Update adapter`, which typed a line
    // into a tab, and that is gone): the line has `Move now`, which moves the adapter itself (`agents_health_fix_adapter`).
    assert!(seen.contains("[Move now]\n"), "{seen}");
    assert!(boxes.has("agent-page-health") && boxes.has("agent-move-now-claude-code") && !boxes.has("agents-health-fix-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let sessions = Sessions::Unreadable { why: "permission was denied".into(), folder: PathBuf::from("/claude-sessions") };
    told(cx, &view, vec![(VendorId::Claude, Found { sessions: Some(sessions), ..fine("/claude") })]);
    let seen = said(cx, &view);
    assert!(seen.contains("  health claude-code: sessions -- Its sessions cannot be read: permission was denied [Show folder]\n"), "{seen}");
}

/// The catalogue's entries of these agents, in this order.
fn entries_of(names: &[&str]) -> Vec<crate::catalogue::Entry> {
    super::agent_list::entries_named(names)
}

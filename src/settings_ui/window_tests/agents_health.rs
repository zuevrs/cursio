//! The Agents page says how each agent is, in one quiet line under its row (`build231_agents_page_health`, item 2): the worst thing that is wrong in plain
//! words, ONE button for its fix and `Details`, which opens the six facts under the row. An agent that has nothing wrong has no line, and what the head of
//! the row already says in its own word or button is not said again. What the model finds of the computer is read when the page is opened (a window test reads
//! nothing: it tells the page what the look would have found, `catalogue_told_health`).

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
            view.catalogue_told_health(found);
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn an_agent_with_something_wrong_has_one_quiet_line_under_its_row_with_the_one_button_and_details_and_one_with_nothing_wrong_has_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-line", &["Claude Code", "Codex"], Vec::new());
    // Until the look at the computer is back the page says nothing of how an agent is.
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  health claude-code: not read\n") && seen.contains("  health codex: not read\n"), "{seen}");
    assert!(!boxes.has("agents-health-claude-code") && !boxes.has("agents-health-details-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    // Claude Code has no hooks in it; Codex has all of its things in place. The row of Claude Code has no step left (Cursio is set up in the test's home), so the
    // one button of the line is the fix itself.
    told(cx, &view, vec![(VendorId::Claude, Found { hooks: Some(Hooks::Open), ..fine("/claude") }), (VendorId::Codex, fine("/codex"))]);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  health claude-code: hooks -- Hooks are not installed [Install hooks] (details shut)\n"), "{seen}");
    assert!(seen.contains("  health codex: nothing to say\n"), "{seen}");
    for name in ["agents-health-claude-code", "agents-health-fix-claude-code", "agents-health-details-claude-code"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    for name in ["agents-health-codex", "agents-health-fix-codex", "agents-health-details-codex", "agents-health-body-claude-code"] {
        assert!(!boxes.has(name), "{name} is not drawn");
    }

    // The line stands under the head of its row, at the left edge of the name, and the buttons are at its right, the fix before `Details`.
    let (row, name, line) = (boxes.at("catalogue-row-claude-code"), boxes.at("catalogue-name-claude-code"), boxes.at("agents-health-claude-code"));
    let (fix, details) = (boxes.at("agents-health-fix-claude-code"), boxes.at("agents-health-details-claude-code"));
    assert!(line.y >= row.bottom() - 0.5 && same(line.x, name.x), "under the head, at the name's left edge: {row:?} {name:?} {line:?}");
    assert!(line.right() <= fix.x + 0.5 && fix.right() <= details.x + 0.5, "the words, then the fix, then Details: {line:?} {fix:?} {details:?}");
    assert!(same(fix.middle(), details.middle()), "the two buttons stand on one line: {fix:?} {details:?}");
    assert!(!boxes.has("catalogue-row-codex") || boxes.at("catalogue-row-codex").y >= details.bottom() - 0.5, "the next row follows the line");

    // `Details` opens the six facts of the model under the row, one line for each, and shuts them again.
    click(cx, handle, "agents-health-details-claude-code");
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(boxes.has("agents-health-body-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    for kind in ["installed", "signed_in", "hooks", "adapter", "sessions", "update"] {
        assert!(boxes.has(&format!("agents-health-line-claude-code-{kind}")), "{kind}");
    }
    assert!(seen.contains("(details open)") && seen.contains("    health claude-code hooks: missing -- Hooks are not installed\n"), "{seen}");
    assert!(seen.contains("    health claude-code installed: ok -- 2.1.2\n") && seen.contains("    health claude-code sessions: ok -- 3 session files\n"), "{seen}");
    assert!(boxes.at("agents-health-body-claude-code").y >= boxes.at("agents-health-claude-code").bottom() - 0.5, "the six lines are under the line");
    click(cx, handle, "agents-health-details-claude-code");
    assert!(!drawn(cx, handle).has("agents-health-body-claude-code"));
}

#[gpui_kit::test]
fn what_the_head_of_a_row_says_is_not_said_again_and_a_fix_that_the_heads_button_does_is_not_a_second_button(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-head", &["Claude Code", "Codex"], Vec::new());
    // Claude Code has no hooks and its head has `Needs one step` with `Set up`: that IS the hooks, and the line has nothing to add. Codex is signed out
    // (how Check left it): the head says `Needs sign-in` with its Sign in, the line does not say it again, and says what the head does not: its hooks
    // are not in either, with the button of another act.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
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
    assert!(seen.contains("  stand codex: Needs sign-in") && seen.contains("  stand claude-code: Needs one step"), "{seen}");
    assert!(seen.contains("  health claude-code: nothing to say\n"), "the head says it: {seen}");
    assert!(boxes.has("setup-claude-code") && !boxes.has("agents-health-claude-code") && !boxes.has("agents-health-details-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(seen.contains("  health codex: hooks -- Hooks are not installed [Install hooks] (details shut)\n"), "{seen}");
    assert!(boxes.has("catalogue-signin-codex") && boxes.has("agents-health-fix-codex"), "the head's Sign in and the line's own fix: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!seen.contains("Signed out"), "the head says it: {seen}");
}

#[gpui_kit::test]
fn a_fix_that_opens_a_folder_shows_it_and_nothing_is_run(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-folder", &["Codex"], Vec::new());
    let folder = crate::testkit::scratch::fresh("agents-health-folder-of-codex");
    told(cx, &view, vec![(VendorId::Codex, Found { hooks: Some(Hooks::Trouble("hooks.json is not valid JSON".into())), ..fine(&folder.to_string_lossy()) })]);
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains("  health codex: hooks -- Its settings file cannot be read [Show folder] (details shut)\n"), "{seen}");
    assert!(boxes.has("agents-health-fix-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "agents-health-fix-codex");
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
    assert!(seen.contains("[Move now] (details shut)\n"), "{seen}");
    assert!(boxes.has("agents-health-claude-code") && boxes.has("agent-move-now-claude-code") && !boxes.has("agents-health-fix-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let sessions = Sessions::Unreadable { why: "permission was denied".into(), folder: PathBuf::from("/claude-sessions") };
    told(cx, &view, vec![(VendorId::Claude, Found { sessions: Some(sessions), ..fine("/claude") })]);
    let seen = said(cx, &view);
    assert!(seen.contains("  health claude-code: sessions -- Its sessions cannot be read: permission was denied [Show folder] (details shut)\n"), "{seen}");
}

/// The catalogue's entries of these agents, in this order.
fn entries_of(names: &[&str]) -> Vec<crate::catalogue::Entry> {
    super::agent_list::entries_named(names)
}

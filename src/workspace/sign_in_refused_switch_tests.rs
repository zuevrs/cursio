//! The way back from Gemini CLI's own screen once Google refused the account (his A1273, 2026-12-06): the person chose `Log in with Google` on the card, the browser said that the sign-in
//! succeeded, and the screen of the program printed Google's refusal. The pane goes back to its Thread with `Show Thread`, and the window reads what the screen said first (`forms.rs`), so that
//! the agent is remembered as signed out (`sign_in_memory.rs`) before any card is shown again, and the card says why (`sign_in_refused`).
//!
//! The screen is a stand-in (`testkit::gemini_screen`: the text of his picture drawn on the emulator of the pane); nothing is run.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_unwritten_tests::{Scene, folder, screen_is_up, session_of, stand_in, with};
use super::*;
use crate::sessions::Product;
use crate::testkit::gemini_screen;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;
use std::path::Path;

/// A window with one tab and one pane, `pane`: the screen of Gemini CLI, begun to go back to `session`, with `bytes` drawn on it. Nothing of it is run.
fn gemini_screen_with(cx: &mut TestAppContext, pane: PaneId, bytes: Vec<u8>, session: &str, root: &Path) -> Scene {
    let (session, root) = (session.to_string(), root.to_path_buf());
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: Product::Gemini.name().to_string(), command: stand_in(Product::Gemini) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        screen_is_up(&ws, pane, Product::Gemini.key(), &root, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, _| {
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), &bytes);
            terminal.resumes(session.clone());
        });
        ws
    })
}

#[gpui_kit::test]
fn going_back_from_the_screen_that_google_refused_marks_gemini_as_signed_out_before_any_card(cx: &mut TestAppContext) {
    let dir = folder("gemini-refused-back");
    let (root, session) = (dir.join("project"), session_of(Product::Gemini));
    let (_guard, handle, workspace) = gemini_screen_with(cx, 80, gemini_screen::screen(), &session, &root);
    cx.run_until_parked();
    with(cx, handle, &workspace, |ws, window, cx| {
        assert!(ws.switch_of(80, cx).is_some_and(|switch| switch.from == Form::Terminal && switch.product == Product::Gemini), "the pane is the screen of Gemini");
        assert!(!crate::sign_in_refused::is_refused(crate::vendors::VendorId::Gemini), "nothing was read yet");
        assert!(ws.signed_out_names(&[]).is_empty(), "and the window remembers no agent that asked");
        ws.switch_form_with(80, None, false, window, cx);
        assert_ne!(ws.tabs[0].focused, 80, "the press goes back to the Thread");
        assert!(crate::sign_in_refused::is_refused(crate::vendors::VendorId::Gemini), "the screen carried Google's sentence and the window kept it");
        assert_eq!(ws.signed_out_names(&[]), ["Gemini CLI".to_string()], "Gemini is remembered as one that asked to sign in, with no card shown yet");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn going_back_from_a_screen_that_shows_no_refusal_remembers_nothing(cx: &mut TestAppContext) {
    let dir = folder("gemini-refused-back-none");
    let (root, session) = (dir.join("project"), session_of(Product::Gemini));
    let (_guard, handle, workspace) = gemini_screen_with(cx, 81, gemini_screen::bytes_of(&gemini_screen::SIGNED_IN_LINES), &session, &root);
    cx.run_until_parked();
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(81, None, false, window, cx);
        assert_ne!(ws.tabs[0].focused, 81, "the press goes back to the Thread");
        assert!(!crate::sign_in_refused::is_refused(crate::vendors::VendorId::Gemini), "a screen that went well says nothing of a refusal");
        assert!(ws.signed_out_names(&[]).is_empty());
    });
    let _ = std::fs::remove_dir_all(&dir);
}

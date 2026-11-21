//! What a pane shows of its Thread when the Thread comes back from the agent's own screen.
//!
//! A person who goes from a Thread to the agent's own screen and back found two things that looked broken in four of the agents that were tried in a
//! real window: the tab went on saying the title that the program had set on its screen (`◇ Ready (gemini_home)`, the state of the program and its folder;
//! `devin: Reply with ...`, the program's own prefix) where the Thread has a name of its own, and the model and the mode were not in the Thread's bar.
//!
//! The tab: while the pane shows the program's screen it is called by the program's title, as it always was. The pane that takes the screen's place as a
//! Thread is called by the Thread's own name from the press on, the title that the Thread had for its session or else its agent, and not by what the
//! program set (`Switching::thread_name`). The bar: the pane that comes back holds the options that the Thread had (`Terminal::picks`), and an agent that
//! had none has none.
//!
//! Nothing here starts an agent. The Thread and the screen are the stand-ins of the other switch tests, and what the agent says is told to the pane that
//! takes the place of the old one, as the window's own pump would tell it.

use super::fork_carry::asked_in_test;
use super::limit_continue_window_tests::settle;
use super::switch_name_tests::{let_go, names, press, said};
use super::switch_picks_tests::{comes_up, option, pair};
use super::switch_unwritten_tests::{folder, homes_in, scene, screen_is_up, stand_in_wrote, with};
use super::*;
use crate::chat::{Event, Setting};
use crate::sessions::{self, Product};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::Path;

/// The pane of the Thread that goes to the screen and back.
const PANE: PaneId = 762;

/// What the program of a screen says as its title while it waits: its state and the folder it is in, as Gemini CLI's does.
const WAITING: &str = "◇ Ready (gemini_home)";
/// What the program of a screen says once the session has a name: the first words with the program's own prefix, as Devin's does.
const PREFIXED: &str = "devin: Reply with the single word ready.";
/// What the agent named the session of the Thread (the first words of the conversation).
const NAMED: &str = "Reply with the single word ready.";

/// Show Terminal on the Thread in `pane`: the screen of its agent takes the place of the Thread, the pane lets go of the card, and the program is in front
/// in `root` and says `title`. The pane of the screen is returned.
fn to_the_screen(ws: &mut Workspace, pane: PaneId, root: &Path, title: &str, window: &mut Window, cx: &mut Context<Workspace>) -> PaneId {
    let screen = press(ws, pane, window, cx);
    let_go(ws, screen);
    screen_is_up(ws, screen, "claude", root, cx);
    ws.panes[&screen].terminal.update(cx, |terminal, cx| terminal.title_is(title, cx));
    screen
}

/// The card over the Thread that took the place of a screen is gone, and the program of the Thread (`cursio acp`) is in front of the pane, as it is in the
/// first moments of a start, before the agent has said who it is.
fn card_goes(ws: &mut Workspace, thread: PaneId, root: &Path, cx: &mut Context<Workspace>) {
    let_go(ws, thread);
    ws.panes[&thread].terminal.update(cx, |terminal, cx| terminal.info_is("cursio", root.to_str(), None, cx));
}

/// What the new connection of a Thread says when it is up, before it has anything to tell of what can be changed: that the conversation begins and that
/// it is ready with this session.
fn is_up(root: &Path, session: &str) -> [Event; 2] {
    [Event::Reset, Event::Hello { who: Product::Claude.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) }]
}

#[gpui_kit::test]
fn a_thread_that_comes_back_from_the_screen_is_called_by_its_own_name_and_not_by_the_title_the_program_set(cx: &mut TestAppContext) {
    let (dir, session) = (folder("back-tab-name"), "back-tab-name-session".to_string());
    let root = dir.join("gemini_home");
    std::fs::create_dir_all(&root).unwrap();
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let _titles = crate::thread_usage::use_test_dir("back-tab-name");
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    with(cx, handle, &workspace, |ws, window, cx| {
        // The tab is named by what runs in it, as a tab is where nobody named it.
        ws.tabs[0].name = None;
        assert_eq!(names(ws, PANE, cx), said("Claude Code"), "the Thread is called by its agent");

        // The screen: the program says a title of its own that is its state and its folder, and that is what the screen is called by, as it was.
        let screen = to_the_screen(ws, PANE, &root, WAITING, window, cx);
        assert_eq!(names(ws, screen, cx), said(WAITING), "the tab of the screen is the program's title");

        // Back to the Thread, which has said no name of its own: it is called by its agent while it opens, in the first moments of its start and once it is up.
        let thread = press(ws, screen, window, cx);
        assert_eq!(names(ws, thread, cx), said("Claude Code"), "while the Thread opens it is called by its agent, not by what the screen said");
        card_goes(ws, thread, &root, cx);
        assert_eq!(names(ws, thread, cx), said("Claude Code"), "the Thread that is starting is called by its agent, not by what the screen said");
        ws.panes[&thread].terminal.update(cx, |terminal, cx| terminal.hears(&is_up(&root, &session), cx));
        assert_eq!(names(ws, thread, cx), said("Claude Code"), "the Thread that is up is called by its agent");

        // The agent names the session: its adapter says the name to the window as an event of the conversation (which keeps it with the session) and as the title
        // of the pane, both at once, so the pane hears both. The screen then says that name with the program's prefix, and the Thread that comes back is called by
        // the name itself from the press on: the title that the Thread had for its session was kept, and the pane takes it before the agent says it again.
        ws.panes[&thread].terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Titled { title: Some(NAMED.into()) }], cx);
            terminal.title_is(NAMED, cx);
        });
        assert_eq!(names(ws, thread, cx), said(NAMED), "the Thread is called by the name the agent gave the session");
        let screen = to_the_screen(ws, thread, &root, PREFIXED, window, cx);
        assert_eq!(names(ws, screen, cx), said(PREFIXED), "the tab of the screen is the program's title");
        let again = press(ws, screen, window, cx);
        assert_eq!(names(ws, again, cx), said(NAMED), "while the Thread opens it is called by the name of its session, not by the program's prefix");
        card_goes(ws, again, &root, cx);
        assert_eq!(names(ws, again, cx), said(NAMED), "the Thread that is starting is called by the name of its session, not by the program's prefix");
        ws.panes[&again].terminal.update(cx, |terminal, cx| terminal.hears(&is_up(&root, &session), cx));
        assert_eq!(names(ws, again, cx), said(NAMED), "and so is the Thread that is up");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// The options that the Thread of Claude Code had told: the model and the mode.
fn had() -> Vec<Setting> {
    vec![option("model", "model", "opus", &["sonnet", "opus"]), option("mode", "mode", "plan", &["default", "plan"])]
}

/// The Thread of Claude Code in a window, which has told `told` (what it can change) and goes to its screen and back. `then` is given the pane of the
/// Thread that came back, which has not heard its agent yet: the new connection has not answered.
fn there_and_back(cx: &mut TestAppContext, label: &str, told: Vec<Setting>, then: impl FnOnce(&mut TestAppContext, AnyWindowHandle, &Entity<Workspace>, PaneId, &Path, &str)) {
    let (dir, session) = (folder(label), format!("{label}-session"));
    let root = dir.join("project");
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    if !told.is_empty() {
        with(cx, handle, &workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: told }], cx)));
    }
    let screen = with(cx, handle, &workspace, |ws, window, cx| to_the_screen(ws, PANE, &root, WAITING, window, cx));
    asked_in_test();
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        let thread = press(ws, screen, window, cx);
        card_goes(ws, thread, &root, cx);
        thread
    });
    then(cx, handle, &workspace, thread, &root, &session);
    asked_in_test();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The names of the controls that the window has drawn. The Thread is told to draw again first: what it reads of its log is read when it draws.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            for pane in ws.panes.values() {
                if let Some(chat) = &pane.chat {
                    chat.update(cx, |_, cx| cx.notify());
                }
            }
            cx.notify();
        })
    });
    settle(cx, handle);
    crate::probe::forget();
    settle(cx, handle);
    crate::probe::all()
}

#[gpui_kit::test]
fn the_pane_that_comes_back_holds_the_options_that_the_thread_that_went_had(cx: &mut TestAppContext) {
    there_and_back(cx, "back-chips-held", had(), |cx, _, workspace, thread, _, _| {
        let held = cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&thread].terminal.read(cx);
            terminal.picks().map(|(agent, settings)| (agent.to_string(), settings.iter().map(|setting| (setting.id.clone(), setting.current.clone())).collect::<Vec<_>>()))
        });
        assert_eq!(held, Some(("claude".to_string(), vec![pair("model", "opus"), pair("mode", "plan")])), "the pane holds what the Thread had, to the last value");
    });
}

#[gpui_kit::test]
fn an_agent_that_had_no_chips_before_the_screen_has_none_after_it(cx: &mut TestAppContext) {
    there_and_back(cx, "back-chips-none", Vec::new(), |cx, handle, workspace, thread, root, session| {
        assert!(cx.update(|cx| workspace.read(cx).panes[&thread].terminal.read(cx).picks().is_none()), "nothing is held for an agent that had no options");
        comes_up(cx, workspace, handle, thread, &is_up(root, session));
        let seen = drawn(cx, handle, workspace);
        assert!(!seen.contains("chat-setting-model:") && !seen.contains("chat-setting-mode:"), "no chip is made up for an agent that had none:\n{seen}");
    });
}

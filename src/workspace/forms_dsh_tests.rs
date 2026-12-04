//! The door of a pane to dsh's screen (`fix21_dsh_no_screen2`): a Thread of dsh has one only where dsh has a screen (a `tui` profile in its
//! home), a dsh on another computer has none from here, and the doors of the other agents are as they were. The pure rule is `form_gone_to`
//! and `Switch::goes_to`; the window's part runs on GPUI's test platform with stand-in panes (a closed session, nothing is spawned), and the
//! home of dsh is a folder made for the test (`vendors::dsh::TestHome`), never the home of the person who runs it.

use super::*;
use crate::sessions::Product;

#[test]
fn a_switch_goes_to_the_terminal_only_where_the_agent_has_a_screen_and_to_the_thread_always() {
    assert_eq!(form_gone_to(Form::Chat, || true), Some(Form::Terminal));
    assert_eq!(form_gone_to(Form::Chat, || false), None, "a Thread of an agent with no screen has no door to one");
    assert_eq!(form_gone_to(Form::Terminal, || unreachable!("the Terminal goes to its Thread: no screen is looked for")), Some(Form::Chat));
}

#[test]
fn every_agent_but_dsh_has_the_door_it_had_in_every_place_and_dsh_has_it_where_it_has_a_screen() {
    let switch = |product, from| Switch { product, from, session: None, working: false, cwd: None };
    for product in Product::all().iter().copied().filter(|product| *product != Product::Dsh) {
        for local in [true, false] {
            assert_eq!(switch(product, Form::Chat).goes_to(local), Some(Form::Terminal), "{product:?} local {local}");
            assert_eq!(switch(product, Form::Terminal).goes_to(local), Some(Form::Chat), "{product:?} local {local}");
        }
    }
    // The screen of dsh goes to its Thread wherever it is; its Thread goes to no screen on another computer, whatever this one has.
    for local in [true, false] {
        assert_eq!(switch(Product::Dsh, Form::Terminal).goes_to(local), Some(Form::Chat), "local {local}");
    }
    assert_eq!(switch(Product::Dsh, Form::Chat).goes_to(false), None);
}

#[test]
fn the_words_of_a_press_with_no_terminal_to_go_to_say_why_and_what_there_is() {
    assert_eq!(no_screen_words(Product::Dsh, true), "dsh has no Terminal here: its tui profile is not made.");
    assert_eq!(no_screen_words(Product::Dsh, false), "Cursio opens only the Thread of dsh on another Computer.");
}

#[cfg(feature = "offscreen")]
mod window {
    use super::super::door_tests::{quiet_workspace, tab_of};
    use super::super::popover_kit::{drawn, window};
    use super::*;
    use crate::chat;
    use crate::palette::Choice;
    use crate::testkit::vendors::dsh::TestHome;
    use gpui_kit::{AnyWindowHandle, TestAppContext};

    type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

    /// What the program in a pane is: the Thread of an agent (what its program told when it began), or the screen of a program.
    #[derive(Clone, Copy)]
    enum Is {
        Thread(&'static str),
        Screen(&'static str),
    }

    /// What a Thread of Claude Code is configured to be in these tests: a stand-in, never `npx`, never the real agent.
    const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

    /// A window with one tab and one pane in it, `pane`, that is `is`, at `session`. Nothing of it is started.
    fn scene(cx: &mut TestAppContext, pane: PaneId, is: Is, session: &str) -> Scene {
        let session = session.to_string();
        window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig { name: "Claude Code".to_string(), command: STAND_IN.to_string() });
            tab_of(&mut ws, &[pane], "doors", window, cx);
            ws.active = 0;
            ws.panes[&pane].terminal.update(cx, |terminal, cx| match is {
                Is::Thread(who) => {
                    let told = [
                        chat::Event::Reset,
                        chat::Event::Hello { who: who.into(), cwd: "/tmp/project".into(), ready: true, session: Some(session) },
                    ];
                    terminal.hears(&told, cx);
                }
                Is::Screen(program) => {
                    terminal.process = Some(program.to_string());
                    terminal.resumes(session);
                }
            });
            ws
        })
    }

    /// The form that the switch of the pane goes to, as the head, the pane's menu and the palette are told.
    fn door(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<Form> {
        cx.update(|cx| workspace.read(cx).form_to_switch_to(pane, cx))
    }

    /// Whether the palette lists the switch of the pane in front.
    fn palette_has_the_switch(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
        cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| matches!(entry.choice, Choice::Switch { .. })))
    }

    /// The window is on another computer (its panes are over there; this Mac's `profiles/` says nothing of its dsh).
    fn is_far(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
        cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                ws.machine = Some("devbox".to_string());
                cx.notify();
            })
        });
    }

    fn tell_it_again(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
        cx.update(|cx| workspace.update(cx, |_, cx| cx.notify()));
    }

    fn with<R>(
        cx: &mut TestAppContext,
        handle: AnyWindowHandle,
        workspace: &Entity<Workspace>,
        run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
    ) -> R {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
    }

    /// What was typed into the shell of the pane when it began.
    fn command_of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> String {
        ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string()
    }

    fn note_of(ws: &Workspace, pane: PaneId) -> Option<String> {
        ws.panes[&pane].note.as_ref().map(|note| note.text.clone())
    }

    #[gpui_kit::test]
    fn a_thread_of_dsh_shows_the_switch_to_its_terminal_only_where_dsh_has_the_screen(cx: &mut TestAppContext) {
        let home = TestHome::new("head");
        let (_guard, handle, workspace) = scene(cx, 71, Is::Thread("dsh"), "dsh-door-head");
        // Five profiles and none is the screen: no switch in the head, none in the pane's menu, none in the palette.
        assert_eq!(door(cx, &workspace, 71), None);
        let names = drawn(cx, handle, "pane-");
        assert!(!names.is_empty() && !names.contains(&"pane-term-71".to_string()), "the head has no switch to a Terminal: {names:?}");
        assert!(!palette_has_the_switch(cx, &workspace), "the palette does not offer it either");
        // The profile is made: the switch is there, in the head and in the palette.
        home.make_the_screen();
        tell_it_again(cx, &workspace);
        assert_eq!(door(cx, &workspace, 71), Some(Form::Terminal));
        let names = drawn(cx, handle, "pane-");
        assert!(names.contains(&"pane-term-71".to_string()), "the head has the switch to the Terminal: {names:?}");
        assert!(palette_has_the_switch(cx, &workspace));
        // On another computer, whatever this Mac's dsh has: the Thread and no door.
        is_far(cx, &workspace);
        assert_eq!(door(cx, &workspace, 71), None);
        let names = drawn(cx, handle, "pane-");
        assert!(!names.contains(&"pane-term-71".to_string()), "no door to a screen that cannot be looked for: {names:?}");
        assert!(!palette_has_the_switch(cx, &workspace));
    }

    #[gpui_kit::test]
    fn the_screen_of_dsh_and_the_threads_of_the_other_agents_keep_their_doors(cx: &mut TestAppContext) {
        let _home = TestHome::new("others");
        // A pane that runs dsh goes to its Thread, whatever profile it was started with; Claude Code's Thread goes to its screen.
        let (guard, _handle, screen) = scene(cx, 72, Is::Screen("dsh"), "dsh-door-screen");
        assert_eq!(door(cx, &screen, 72), Some(Form::Chat));
        is_far(cx, &screen);
        assert_eq!(door(cx, &screen, 72), Some(Form::Chat), "the screen goes to its Thread on another computer too");
        // One window at a time: the lock of the test platform is let go before the next is opened.
        drop(guard);
        let (_guard, _handle, claude) = scene(cx, 73, Is::Thread("Claude Code"), "claude-door-thread");
        assert_eq!(door(cx, &claude, 73), Some(Form::Terminal), "no screen is looked for");
        is_far(cx, &claude);
        assert_eq!(door(cx, &claude, 73), Some(Form::Terminal), "and none on another computer either");
    }

    #[gpui_kit::test]
    fn pressing_open_in_terminal_on_a_dsh_thread_types_the_screen_where_it_is_and_says_so_where_it_is_not(cx: &mut TestAppContext) {
        let home = TestHome::new("press");
        let (_guard, handle, workspace) = scene(cx, 74, Is::Thread("dsh"), "dsh-press-thread");
        // No `tui` profile: a quiet note, and nothing takes the place of the pane. The command that fails at once is not typed.
        with(cx, handle, &workspace, |ws, window, cx| {
            ws.open_in_terminal(74, window, cx);
            assert_eq!(note_of(ws, 74), Some("dsh has no Terminal here: its tui profile is not made.".to_string()));
            assert_eq!(ws.tabs[0].focused, 74, "no pane took the place of the Thread");
            assert!(ws.flight_of(74, cx).is_none(), "no switch is on its way");
            assert_eq!(ws.panes.len(), 1);
        });
        // The profile is made: the press opens the screen at the session, with the profile in the words.
        home.make_the_screen();
        with(cx, handle, &workspace, |ws, window, cx| {
            ws.open_in_terminal(74, window, cx);
            let opening = ws.tabs[0].focused;
            assert_ne!(opening, 74, "the screen took the place of the Thread");
            assert_eq!(command_of(ws, opening, cx), "dsh --profile tui --resume dsh-press-thread\r");
            assert_eq!(ws.panes[&opening].terminal.read(cx).session(), Some("dsh-press-thread"));
        });
    }

    #[gpui_kit::test]
    fn pressing_open_in_terminal_on_a_dsh_thread_on_another_computer_says_so_even_where_this_one_has_the_screen(cx: &mut TestAppContext) {
        let home = TestHome::new("press-far");
        home.make_the_screen();
        let (_guard, handle, workspace) = scene(cx, 75, Is::Thread("dsh"), "dsh-press-far");
        is_far(cx, &workspace);
        with(cx, handle, &workspace, |ws, window, cx| {
            ws.open_in_terminal(75, window, cx);
            assert_eq!(note_of(ws, 75), Some("Cursio opens only the Thread of dsh on another Computer.".to_string()));
            assert_eq!(ws.tabs[0].focused, 75);
            assert!(ws.flight_of(75, cx).is_none());
        });
    }

    #[gpui_kit::test]
    fn pressing_open_in_terminal_on_a_thread_of_another_agent_opens_its_screen_as_it_did(cx: &mut TestAppContext) {
        let _home = TestHome::new("press-claude");
        let (_guard, handle, workspace) = scene(cx, 76, Is::Thread("Claude Code"), "claude-press-thread");
        with(cx, handle, &workspace, |ws, window, cx| {
            ws.open_in_terminal(76, window, cx);
            let opening = ws.tabs[0].focused;
            assert_ne!(opening, 76, "the screen took the place of the Thread, with no profile to look for");
            assert_eq!(command_of(ws, opening, cx), "claude --resume claude-press-thread\r");
            assert_eq!(note_of(ws, opening), None, "and nothing was said");
        });
    }
}

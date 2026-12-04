//! The doors to the settings of the agents other than omp, from inside a Thread: `/settings` typed and sent, the `/settings` row of the
//! list under the field (the window's own, in the place of the agent's own screen command of that name), and what a Thread on another
//! computer keeps. Each asks the window for the agent's page in Settings (`ChatEvent::AgentSettings`); the window opens it (`workspace::agent_page_doors_tests`).
//! The pane's menu and the palette are in `workspace::agent_door_tests`. A door of the window is not a message: nothing is said to an agent.
//! The two helpers at the top, a Thread of an agent in the project of a throwaway home and a window of a size, are the ones that other window tests of the Thread take from here.

use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;

/// A Thread of the agent `who`, working in the project folder of `home`.
pub(super) fn thread_of(cx: &mut TestAppContext, who: &str, home: &TestHome) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let project = home.project();
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(project.clone());
            terminal.hears(&[Event::Hello { who: who.into(), cwd: project.to_string_lossy().into_owned(), ready: true, session: Some("s-agent".into()) }], cx);
        });
    })
    .unwrap();
    (guard, handle, terminal, view)
}

/// The window is this wide and this high, and drawn again.
pub(super) fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// The seven agents that have a sheet, by the name that their Threads call themselves.
const SEVEN: [&str; 7] = ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "pi", "Gemini CLI", "dsh"];

/// A Thread with no skills to read: the folders of the agents are read from the home of whoever runs the test, which these are not about.
fn quiet_thread_of(cx: &mut TestAppContext, who: &str, home: &TestHome) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = thread_of(cx, who, home);
    view.update(cx, |view, _| {
        view.mentions.skilling = false;
        view.mentions.skills = Some(Arc::new(Vec::new()));
    });
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn typing_settings_in_a_thread_of_each_of_the_seven_asks_for_its_agents_page_and_says_nothing_to_the_agent(cx: &mut TestAppContext) {
    for who in SEVEN {
        let home = TestHome::new("doors-typed");
        let (_guard, handle, terminal, view) = quiet_thread_of(cx, who, &home);
        let (seen, _listening) = watch_events(&view, cx);
        forget_told();
        cx.update_window(handle, |_, window, cx| {
            write_and_send(&view, "/settings", window, cx);
            assert_eq!(view.read(cx).draft(cx), "", "{who}: the word is taken from the field, as a command of the window is");
        })
        .unwrap();
        cx.run_until_parked();
        // The page is the window's to open (Settings are a sheet over the whole window): the Thread asks for the page of its own agent, once, and shows no sheet of its own.
        let key = crate::vendors::by_name(who).expect("the agent has a card").spec().key;
        assert_eq!(*seen.borrow(), [format!("settings {key}")], "{who}: `/settings` asks for the page of this agent, and the terminal is not opened behind the person's back");
        assert!(said_so().is_empty(), "{who}: nothing is said to the agent: {:?}", said_so());
        let notes = cx.update(|cx| quiet_notes(&terminal, cx));
        assert!(notes.is_empty(), "{who}: the Thread does not say it is a screen of the agent's terminal: {notes:?}");
    }
}

#[gpui_kit::test]
fn the_slash_list_has_the_windows_settings_row_in_the_place_of_the_agents_own_and_choosing_it_asks_for_the_page(cx: &mut TestAppContext) {
    let home = TestHome::new("doors-list");
    let (_guard, handle, _terminal, view) = quiet_thread_of(cx, "Claude Code", &home);
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/set", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        // One `/settings`, not two: the window's row is the one, and `/setup` is a screen of Claude Code's terminal still, with the two commands of its screen that begin the same.
        assert_eq!(view.read(cx).offers().unwrap().0, ["/settings", "/setup", "/setup-bedrock", "/setup-vertex"]);
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(view.read(cx).draft(cx), "", "the word that was begun is taken away: the page opens and `/settings` is not left in the field");
        assert!(view.read(cx).offers().is_none(), "and the list that the row was chosen in is let go");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["settings claude"], "choosing the row asks for the page of Claude Code, and the terminal was not opened");
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_on_another_computer_keeps_the_agents_own_settings_command_and_has_no_door_to_a_page_that_reads_files_of_this_one(cx: &mut TestAppContext) {
    let home = TestHome::new("doors-far");
    let (_guard, handle, terminal, view) = quiet_thread_of(cx, "Claude Code", &home);
    view.update(cx, |view, _| view.local = false);
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).settings_door(cx), None, "no door: the files are on the other computer")).unwrap();

    // Typed, `/settings` is the screen of Claude Code's terminal that it was, said as it was said before the sheet.
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/settings", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(
            quiet_notes(&terminal, cx),
            ["/settings is a screen of Claude Code's terminal: type /settings and pick Open in Terminal, or use Show Terminal."]
        );
    })
    .unwrap();

    // In the list it is the agent's own row, and choosing it opens the terminal, as it did.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/set", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/settings", "/setup", "/setup-bedrock", "/setup-vertex"]);
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
    })
    .unwrap();
    assert_eq!(*seen.borrow(), ["terminal"], "the agent's own `/settings` is what the row is");
}

#[gpui_kit::test]
fn omps_door_stays_on_another_computer_because_its_sheet_asks_omp_and_reads_no_file(cx: &mut TestAppContext) {
    let home = TestHome::new("doors-far-omp");
    let (_guard, handle, _terminal, view) = quiet_thread_of(cx, "omp", &home);
    view.update(cx, |view, _| view.local = false);
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).settings_door(cx), Some("omp settings"));
        assert!(view.read(cx).is_omp_thread(cx));
    })
    .unwrap();
}

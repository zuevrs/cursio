//! Where no session server holds the panes of a window (`Holder::ThisWindow`: the server could not be reached), closing the window or quitting ends their programs with it, so the window asks
//! as `Quit and End All Panes` asks (`ends_the_panes`): the first press says what ends and the window stays, and the same press again, after the time to read it, goes on. Where a server
//! holds the panes, or the run is scripted and nobody is there, nothing is asked.

use super::*;
use crate::config::{Config, State};
use crate::remote::Build;
use crate::session::{Holder, Session};
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

#[test]
fn only_a_window_that_holds_its_panes_alone_and_has_a_person_at_it_asks() {
    for (holder, scripted, asks) in [
        (Holder::ThisWindow, false, true),
        (Holder::ThisWindow, true, false),
        (Holder::Server(Build::Same), false, false),
        (Holder::Server(Build::Other("0123abcde".to_string())), false, false),
        (Holder::Server(Build::Older), false, false),
    ] {
        assert_eq!(ends_the_panes(&holder, scripted), asks, "{holder:?}, scripted: {scripted}");
    }
}

pub(super) struct Opened {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) shell: Entity<Shell>,
}

/// A window whose panes are held by itself alone, over a session that is closed (as the test platform's windows are), run by a person: it is told so after the window is made.
pub(super) fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// A Thread that works, in a pane of the window's own: what the question of `Quit and End All Panes` counts.
fn a_session_works(cx: &mut TestAppContext, o: &Opened) {
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                let hello = crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None };
                let events = [crate::chat::Event::Reset, hello, crate::chat::Event::Started];
                shell.local().update(cx, |ws, cx| ws.thread_for_test(91, &events, window, cx));
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// Every note that a pane of the window says: what stands asked.
pub(super) fn notes(cx: &mut TestAppContext, o: &Opened) -> Vec<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notes_for_test())
}

pub(super) fn close(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.closing(window, cx))).expect("the window is open")
}

#[gpui_kit::test]
fn closing_the_window_asks_before_it_ends_a_session_that_nothing_else_holds(cx: &mut TestAppContext) {
    let o = opened(cx);
    a_session_works(cx, &o);
    // A scripted run has nobody to ask: it closes as it always did.
    assert!(close(cx, &o), "a scripted window is not asked");
    // A person is there now.
    o.shell.update(cx, |shell, _| shell.scripted = false);
    assert!(!close(cx, &o), "the first press asks and the window stays");
    assert_eq!(notes(cx, &o).len(), 1, "the question stands in the window: {:?}", notes(cx, &o));
    assert!(!close(cx, &o), "a double press is no answer");
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    assert!(close(cx, &o), "the press after the time to read it closes the window");
    assert!(notes(cx, &o).is_empty(), "and the question is not left standing: {:?}", notes(cx, &o));
}

#[gpui_kit::test]
fn closing_a_window_with_nothing_alive_in_it_asks_nothing(cx: &mut TestAppContext) {
    let o = opened(cx);
    o.shell.update(cx, |shell, _| shell.scripted = false);
    assert!(close(cx, &o), "no session would end: the window closes at once");
    assert!(notes(cx, &o).is_empty());
}

#[gpui_kit::test]
fn quit_asks_the_same_question_where_nothing_else_holds_the_panes(cx: &mut TestAppContext) {
    let o = opened(cx);
    a_session_works(cx, &o);
    o.shell.update(cx, |shell, _| shell.scripted = false);
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.quit(window, cx))).expect("the window is open");
    assert_eq!(notes(cx, &o).len(), 1, "Quit asked, and did not quit: {:?}", notes(cx, &o));
}

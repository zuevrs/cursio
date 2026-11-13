//! The jump key (`Go to the next agent that waits for you`) with no agent that waits for the person: it stays where it is and says so on the pill, in the words of
//! `rail::jump_nowhere_words` (it did nothing and said nothing, so that a person could not tell it from a broken key). The shell is GPUI's test platform over a
//! session that is closed, so no agent is on the rail; where one waits the key goes to it, which `rail::Jumped` pins beside the rail.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

fn opened(cx: &mut TestAppContext) -> Opened {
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

#[gpui_kit::test]
fn the_jump_key_with_no_agent_waiting_says_so_on_the_pill(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.voice.describe()), None, "the pill has said nothing yet");
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.go_to_next_waiting(window, cx))).expect("the window is open");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.voice.describe()), Some("notice: No agent waits for you".to_string()));
}

#[test]
fn the_words_tell_that_none_waits_from_that_what_waits_is_in_this_tab() {
    assert_eq!(rail::jump_nowhere_words(false), "No agent waits for you");
    assert_eq!(rail::jump_nowhere_words(true), "What waits for you is in this tab");
}

//! The window's door as the shell answers it (`Shell::door_answer`, build84, c2 and c3): a question of the command line goes to the window of
//! this Mac and its answer is one line; a question that is not of that kind is the rail's. The shell is GPUI's test platform over a session
//! that is closed, so nothing is spawned: what is asked here is what needs none (a folder that is not there, a tab that is not known). What
//! a folder opens as is pinned beside the window (`workspace/open_from_outside_tests.rs`), and the whole way from the command to a tab in
//! `cursio_open_gui.sh`. These run in the offscreen shape, which has the kit's test context.

use super::*;
use crate::config::{Config, State};
use crate::open_door::{self, Asked};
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

/// What the window's door answers to a line.
fn door(cx: &mut TestAppContext, o: &Opened, line: &str) -> String {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.door_answer(line, window, cx))).expect("the window is open")
}

#[gpui_kit::test]
fn a_question_of_the_command_line_is_answered_in_one_line_and_the_rails_is_left_to_the_rail(cx: &mut TestAppContext) {
    let o = opened(cx);
    // A tab that the window has not heard of is not yet; the command asks again.
    assert_eq!(door(cx, &o, &open_door::question(&Asked::Go(987_654))), "not yet\n");
    // A folder that is not there is refused in the words that go after what the person typed.
    let missing = std::env::temp_dir().join(format!("cursio-door-{}-not-there", std::process::id()));
    let said = door(cx, &o, &open_door::question(&Asked::Open(missing.clone())));
    assert!(said.starts_with("cursio: ") && said.ends_with(": it is not there\n") && said.matches('\n').count() == 1, "{said:?}");
    // What is not of this kind is the rail's, word for word.
    for line in ["status", "status json", "fly", ""] {
        let rail = o.shell.read_with(cx, |shell, _| shell.rail_answer(line));
        assert_eq!(door(cx, &o, line), rail, "{line:?}");
    }
    // A question that is cut or wrong is no question of ours, and the rail says it has no answer.
    assert!(door(cx, &o, "open %zz").contains("no answer"));
}

/// `open_door::leaving` as it was before, where an assertion ends the test.
struct Leaves;

impl Leaves {
    fn begin() -> Self {
        open_door::leaving(true);
        Leaves
    }
}

impl Drop for Leaves {
    fn drop(&mut self) {
        open_door::leaving(false);
    }
}

#[gpui_kit::test]
fn a_second_cursio_is_answered_by_the_window_coming_forward_and_not_while_it_is_leaving_for_a_new_build(cx: &mut TestAppContext) {
    let o = opened(cx);
    // The window is away, as the close button leaves it: the question brings it back, in one word (b1929).
    o.shell.update(cx, |shell, _| shell.visible = false);
    assert_eq!(door(cx, &o, &open_door::question(&Asked::Show)), "forward\n");
    assert!(o.shell.read_with(cx, |shell, _| shell.visible), "the window came forward");
    // Going for a new build that is started already, it says no in its own words and stays where it was: the new one opens.
    o.shell.update(cx, |shell, _| shell.visible = false);
    let said = {
        let _leaving = Leaves::begin();
        door(cx, &o, &open_door::question(&Asked::Show))
    };
    assert!(said.starts_with("cursio: ") && said.matches('\n').count() == 1, "{said:?}");
    assert!(!o.shell.read_with(cx, |shell, _| shell.visible), "a window that is leaving is not brought forward");
    // When the update did not start the new build after all, the window answers as it did.
    assert_eq!(door(cx, &o, "show"), "forward\n");
}

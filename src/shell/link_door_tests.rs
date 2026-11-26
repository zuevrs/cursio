//! A `cursio://` link put to the window over its door (`Asked::Link`, `Shell::link_asked`, b2578): what `cursio ADDRESS` of a shell and the launcher of a PC hand over. The shell is GPUI's test platform
//! over a session that is closed, so what is asked here is what needs no agent: a link that is refused, a folder that is not there, and a setting. What a link of a Thread and of a folder does in
//! the window is pinned beside the window (`workspace/link_open_window_tests.rs`).

use super::*;
use crate::config::{Config, State};
use crate::open_door::{self, Asked};
use crate::session::Session;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let look = crate::theme::schemes::find("nord").expect("Nord is built in");
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            cx.new(|cx| Shell::new(look, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// What the window's door answers to a link, put as a question the way the command puts it.
fn door(cx: &mut TestAppContext, o: &Opened, link: &str) -> String {
    let line = open_door::question(&Asked::Link(link.to_string()));
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.door_answer(&line, window, cx))).expect("the window is open")
}

#[gpui_kit::test]
fn a_link_that_is_refused_is_answered_in_one_line_and_never_with_what_the_stranger_wrote(cx: &mut TestAppContext) {
    let o = opened(cx);
    for link in ["cursio://run?cmd=rm-rf-everything", "cursio://prompt?text=", "cursio://prompt?agent=nobody-at-all&text=hi", "cursio://open?folder=relative-path", "https://example.com/rm-rf-everything", "not a link at all"] {
        let said = door(cx, &o, link);
        assert!(said.starts_with("cursio: ") && said.ends_with('\n') && said.matches('\n').count() == 1, "{link}: {said:?}");
        assert!(!said.contains("rm-rf-everything") && !said.contains("nobody-at-all") && !said.contains("relative-path"), "{link}: the answer repeats the link: {said:?}");
    }
}

#[gpui_kit::test]
fn a_folder_that_is_not_there_is_refused_by_the_door_and_the_window_stays_as_it_was(cx: &mut TestAppContext) {
    let o = opened(cx);
    let missing = std::env::temp_dir().join(format!("cursio-link-{}-not-there", std::process::id()));
    let escaped: String = missing.to_string_lossy().bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect();
    let tabs = |cx: &mut TestAppContext| o.shell.read_with(cx, |shell, cx| shell.local().read(cx).tab_names_report(cx).lines().count());
    let before = tabs(cx);
    let said = door(cx, &o, &format!("cursio://open?folder={escaped}"));
    assert!(said.starts_with("cursio: ") && said.matches('\n').count() == 1, "{said:?}");
    assert!(!said.contains(&format!("{}-not-there", std::process::id())), "the answer repeats the path: {said:?}");
    assert_eq!(tabs(cx), before, "nothing was opened");
}

#[gpui_kit::test]
fn a_link_to_a_setting_is_opened_by_the_door_and_the_answer_says_so(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_none()), "the settings are shut");
    assert_eq!(door(cx, &o, "cursio://settings/terminal/line-height"), "opened\n");
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_some()), "the settings are open at the row");
}

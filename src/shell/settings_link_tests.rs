//! A link to a setting that the system handed over (`Shell::open_settings_link`, b3477): the settings open at the page and the row that the link names, whether they were shut or
//! open at another page, and an address that is no link of the settings opens nothing. The shell is GPUI's test platform over a session that is closed.

use super::*;
use crate::config::{Config, State};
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

fn hand_over(cx: &mut TestAppContext, o: &Opened, link: &'static str) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_settings_link(link, window, cx))).expect("the window is open");
}

/// What the open settings say of themselves: the line of the page, or nothing when they are shut.
fn page_line(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view())?;
    let said = cx.update(|cx| settings.read(cx).describe(cx));
    said.lines().find(|line| line.trim_start().starts_with("page: ")).map(|line| line.trim().to_string())
}

#[gpui_kit::test]
fn a_link_opens_the_settings_at_its_page_and_moves_them_when_they_are_open_already(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert_eq!(page_line(cx, &o), None, "the settings are shut");
    hand_over(cx, &o, "cursio://settings/terminal/line-height");
    assert_eq!(page_line(cx, &o).as_deref(), Some("page: terminal"));
    hand_over(cx, &o, "cursio://settings/about");
    assert_eq!(page_line(cx, &o).as_deref(), Some("page: about"), "open at another page, they are taken to the one the link names");
}

#[gpui_kit::test]
fn an_address_that_is_no_link_of_the_settings_opens_nothing(cx: &mut TestAppContext) {
    let o = opened(cx);
    for link in ["https://example.com/settings/terminal", "cursio://settings/no-such-page", "cursio://open/somewhere"] {
        hand_over(cx, &o, link);
        assert_eq!(page_line(cx, &o), None, "{link}");
    }
}

/// What the shell does with a link that the system handed over, read as the system's hand-over is read: the same road as a link of the page and the row.
fn hand_over_read(cx: &mut TestAppContext, o: &Opened, link: &str) {
    let handed = crate::deeplink::parse(link).expect("a link of ours");
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.link_handed_over(handed, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_link_of_the_settings_with_no_page_opens_them_and_leaves_an_open_one_where_it_was(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert_eq!(page_line(cx, &o), None, "the settings are shut");
    hand_over_read(cx, &o, "cursio://settings");
    assert!(page_line(cx, &o).is_some(), "the settings are open");
    hand_over(cx, &o, "cursio://settings/about");
    hand_over_read(cx, &o, "cursio://settings");
    assert_eq!(page_line(cx, &o).as_deref(), Some("page: about"), "no page was asked for, so the one they were at stays");
}

#[gpui_kit::test]
fn the_diagnostics_link_opens_the_settings_at_the_diagnostics_page_whichever_page_they_were_on(cx: &mut TestAppContext) {
    let o = opened(cx);
    hand_over_read(cx, &o, "cursio://diagnostics");
    assert_eq!(page_line(cx, &o).as_deref(), Some("page: diagnostics"));
    hand_over(cx, &o, "cursio://settings/about");
    hand_over_read(cx, &o, "cursio://diagnostics");
    assert_eq!(page_line(cx, &o).as_deref(), Some("page: diagnostics"), "open at another page, they are taken to this one");
}

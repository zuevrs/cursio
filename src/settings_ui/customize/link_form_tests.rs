//! What a `cursio://mcp` link does in the sheet of Customize (`b3637`, `deeplink`): the form that adds a server is drawn and holds the three lines that the link carried, nothing is
//! added to the library, the keyboard is not left in a line of the form, and a second link while the sheet is open fills it again and does not put the sheet away. The home that the
//! sheet reads is a folder that a test made; the shell is GPUI's test platform over a session that is closed, and no agent runs.

use super::*;
use crate::config::{Config, State};
use crate::deeplink::Link;
use crate::session::Session;
use crate::settings_ui::customize::tests::Stand;
use crate::settings_ui::window_tests::{drawn, said, settings_window};
use crate::shell::Shell;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

fn server(name: &str, first: &str, second: &str) -> Link {
    Link::Server { name: name.into(), first: first.into(), second: second.into() }
}

/// The lines of the form of the library, as the page says them.
fn form_of(said: &str) -> String {
    said.lines().filter(|line| line.contains("library form:") || line.contains("library fields:")).collect::<Vec<_>>().join("\n")
}

#[gpui_kit::test]
fn a_server_link_fills_the_form_that_adds_one_and_adds_nothing_and_leaves_the_keyboard_out_of_its_lines(cx: &mut TestAppContext) {
    let stand = Stand::new("link-fills");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let fill = |cx: &mut TestAppContext, name: &str, first: &str, second: &str| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                if !view.is_sheet() {
                    view.show_customize(None, None, window, cx);
                }
                view.fill_server_form(name, first, second, window, cx);
            })
        })
        .expect("the window is open");
        cx.background_executor.run_until_parked();
        drawn(cx, handle);
    };

    fill(cx, "files", "npx -y @acme/files", "TOKEN=abc");
    let now = said(cx, &view);
    assert_eq!(form_of(&now), "  library form: server\n  library fields: name \"files\", first \"npx -y @acme/files\", second \"TOKEN=abc\"", "{now}");
    assert!(!now.contains("library server files"), "nothing was added: {now}");
    assert!(crate::probe::centre("customize-form-close").is_some(), "the form is drawn over the list");
    let in_a_line = cx.update_window(handle, |_, window, cx| view.read(cx).library_has_keyboard(window, cx)).expect("the window is open");
    assert!(!in_a_line, "a Return that was on its way must not add what the person has not read");
    assert!(cx.update_window(handle, |_, window, cx| view.read(cx).customize_has_keyboard(window, cx)).expect("the window is open"), "the keyboard is in the search of the sheet");

    // A second link fills the same form again, and nothing of the first is kept in it.
    fill(cx, "docs", "https://x.example/mcp", "");
    let now = said(cx, &view);
    assert_eq!(form_of(&now), "  library form: server\n  library fields: name \"docs\", first \"https://x.example/mcp\", second \"\"", "{now}");
}

/// The window's shell over a workspace that starts nothing (`settings_toggle_tests::opened`, which this does not reach from here).
fn shell_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Shell>) {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(crate::theme::Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    settle(cx, handle);
    (guard, handle, shell)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

#[gpui_kit::test]
fn the_window_opens_customize_for_a_server_link_and_a_second_link_fills_it_again_and_does_not_put_the_sheet_away(cx: &mut TestAppContext) {
    let _stand = Stand::new("link-shell");
    let (_guard, handle, shell) = shell_window(cx);
    let give = |cx: &mut TestAppContext, link: Link| {
        cx.update_window(handle, |_, window, cx| shell.update(cx, |shell, cx| shell.link_handed_over(Ok(link), window, cx))).expect("the window is open");
        settle(cx, handle);
    };

    assert!(shell.read_with(cx, |shell, _| shell.customize_view()).is_none(), "nothing is open to start with");
    give(cx, server("files", "npx -y @acme/files", ""));
    let view = shell.read_with(cx, |shell, _| shell.customize_view()).expect("Customize is open");
    assert!(view.read_with(cx, |view, _| view.is_sheet()), "it is the sheet of Customize, not the settings with their pages");
    let now = said(cx, &view);
    assert_eq!(form_of(&now), "  library form: server\n  library fields: name \"files\", first \"npx -y @acme/files\", second \"\"", "{now}");

    // The sheet is open and the keyboard is in it: a link is no toggle, so it neither puts the sheet away nor leaves the form as it was.
    give(cx, server("docs", "https://x.example/mcp", "Authorization=Bearer-t"));
    let view = shell.read_with(cx, |shell, _| shell.customize_view()).expect("Customize is still open");
    let now = said(cx, &view);
    assert_eq!(form_of(&now), "  library form: server\n  library fields: name \"docs\", first \"https://x.example/mcp\", second \"Authorization=Bearer-t\"", "{now}");
}

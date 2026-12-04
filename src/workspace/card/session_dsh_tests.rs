//! A click on a row of dsh and the lines of its menu: the agent's own screen is there only where dsh has one (`fix21_dsh_no_screen2`: the real
//! dsh has no terminal profile on the Mac it was found on, and `dsh --resume ID` typed there ends at once). The rule is `session_route` and
//! `own_screen`, which are given the fact of the screen, so that no test reads the dsh home of a person; the window's part is that another
//! computer is never taken to have one. Since `fix419` a click goes to the Thread wherever the agent has a chat form for the session, so the
//! screen is the menu's line and the click's way only where there is no chat form.

use super::*;
use crate::sessions::Product;

const ID: &str = "d0000001-aaaa-4bbb-8ccc-000000000001";

/// A row of what an agent said it had (dsh, Cursor Agent and OpenCode keep their sessions where only they can read them).
fn said(agent: &str, id: &str) -> Seen {
    Seen::Said(asked::Said {
        agent: agent.to_string(),
        id: id.to_string(),
        cwd: "/work/api".to_string(),
        title: Some("Fix the loader".to_string()),
        at: Some(1_000),
    })
}

/// Where a click goes, in a word and what it is given: `screen` is the agent's own screen (the agent and the id it types), `thread` the Thread
/// (the agent that said it and the id it is asked for).
fn route(go: &Go) -> (&'static str, String) {
    match go {
        Go::Past(past) => ("screen", format!("{} {}", past.product.key(), past.id)),
        Go::Chat(past) => ("thread", format!("{} {}", past.product.key(), past.id)),
        Go::Asked(told) => ("thread", format!("{} {}", told.agent, told.id)),
    }
}

/// The screens of a Mac whose dsh has no `tui` profile: every agent has its own but dsh.
fn all_but_dsh(product: Product) -> bool {
    product != Product::Dsh
}

#[test]
fn a_click_on_a_row_of_dsh_opens_the_thread_whether_or_not_it_has_a_screen() {
    let row = said("dsh", ID);
    // Mended to the new fact of fix419 (it went to the screen with the profile): the Thread is the way of a click, the screen is the menu's other line.
    assert_eq!(route(&session_route(&row, |_| true)), ("thread", format!("dsh {ID}")), "with the profile: the Thread, which asks dsh for the session");
    assert_eq!(route(&session_route(&row, all_but_dsh)), ("thread", format!("dsh {ID}")), "without it: the Thread too");
}

#[test]
fn the_rows_of_the_other_agents_go_to_the_thread_whatever_dsh_has() {
    // Cursor Agent and OpenCode keep their sessions where only they can read them: said rows. They went to their screens before fix419 (a person who
    // pressed an OpenCode session got a Terminal and had to find the way to the Thread); now they open the Thread, and the screen is the menu's line.
    for (agent, id) in [("Cursor Agent", "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44"), ("OpenCode", "ses_abc123")] {
        assert_eq!(route(&session_route(&said(agent, id), all_but_dsh)), ("thread", format!("{agent} {id}")), "{agent}");
        assert_eq!(route(&session_route(&said(agent, id), |_| true)), ("thread", format!("{agent} {id}")), "{agent}");
    }
    // An agent that is none of ours (a custom ACP server that lists sessions) has a Thread and no screen; an id that is not typed has a Thread too.
    assert_eq!(route(&session_route(&said("Aider", ID), all_but_dsh)).0, "thread");
    assert_eq!(route(&session_route(&said("Cursor Agent", "--resume"), all_but_dsh)).0, "thread");
    // A session that a file tells of goes to a Thread too, where its agent has a chat form for it (mended to the new fact of fix419: it went to the
    // screen). The screen is `Go::Past`, which a row with no chat form has.
    let file = Seen::File(sessions::Past {
        product: Product::Claude,
        id: "c1".to_string(),
        title: "Fix the loader".to_string(),
        cwd: PathBuf::from("/work/api"),
        at: SystemTime::now(),
        file: None,
        named: false,
        archived: false,
    });
    assert_eq!(route(&session_route(&file, all_but_dsh)), ("thread", "claude c1".to_string()));
}

#[test]
fn the_menu_of_a_dsh_row_has_the_screen_and_its_command_only_where_there_is_a_screen() {
    let keys = |own: Option<Product>| -> Vec<&'static str> {
        menu_lines(own.is_some(), true, own.is_some(), false, false, false).iter().map(|line| line.1).collect()
    };
    let with = own_screen(Some(Product::Dsh), ID, |_| true);
    assert_eq!(with, Some(Product::Dsh));
    assert_eq!(keys(with), ["chat", "resume", "rename", "pin", "hide", "copy-id", "copy-command"]);
    let without = own_screen(Some(Product::Dsh), ID, all_but_dsh);
    assert_eq!(without, None);
    assert_eq!(keys(without), ["chat", "rename", "pin", "hide", "copy-id"], "the Thread is the one way back, and no command is there to copy");
    // The others are as they were, and what is not an id that is typed has no screen to go to.
    assert_eq!(own_screen(Some(Product::Cursor), "ses_1", all_but_dsh), Some(Product::Cursor));
    assert_eq!(own_screen(Some(Product::Claude), "c1", all_but_dsh), Some(Product::Claude));
    assert_eq!(own_screen(None, ID, all_but_dsh), None);
    assert_eq!(own_screen(Some(Product::Dsh), "a b", |_| true), None);
}

/// What the window of the panel says for the row of dsh: where a click goes, and whether the menu has the screen's lines.
#[cfg(feature = "offscreen")]
fn dsh_row_in(cx: &mut gpui_kit::TestAppContext, view: &Entity<Workspace>) -> (&'static str, bool) {
    cx.update(|cx| {
        view.update(cx, |ws, _| (route(&ws.session_default_go(&said("dsh", ID))).0, ws.own_screen_of(Some(Product::Dsh), ID).is_some()))
    })
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_window_sends_a_click_on_a_dsh_row_to_its_screen_where_dsh_has_one_and_to_its_thread_where_it_has_none(cx: &mut gpui_kit::TestAppContext) {
    use super::session_archive_tests::panel;
    let home = crate::testkit::vendors::dsh::TestHome::new("click");
    let (_guard, _handle, view) = panel(cx, 244.0, Vec::new());
    // Five profiles and none is a screen: the Thread, and the menu has neither `Open in Terminal` nor the command to copy.
    assert_eq!(dsh_row_in(cx, &view), ("thread", false));
    // The profile is made (`dsh plugin --profile tui add <package>`): the menu has the screen's lines at once, with no restart, and the click is still the
    // Thread (fix419: it went to the screen).
    home.make_the_screen();
    assert_eq!(dsh_row_in(cx, &view), ("thread", true));
    // On another computer its `profiles/` cannot be seen from here, and a Thread is what is safe to open there: whatever this computer has.
    cx.update(|cx| view.update(cx, |ws, _| ws.machine = Some("devbox".to_string())));
    assert_eq!(dsh_row_in(cx, &view), ("thread", false));
    // The other agents' rows: OpenCode keeps its screen as a line of the menu, and its click is the Thread, here and there.
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            assert_eq!(route(&ws.session_default_go(&said("OpenCode", "ses_abc123"))).0, "thread");
            assert_eq!(ws.own_screen_of(Some(Product::OpenCode), "ses_abc123"), Some(Product::OpenCode));
        })
    });
}

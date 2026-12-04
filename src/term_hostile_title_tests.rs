//! What the title that a program sets is, by the time a pane shows it. A program says it with the bytes between `ESC ] 0 ;` and the end of
//! the command, and the pane's heading carries it to the tab strip, the pane's head, the palette and the window's own title: so what the
//! heading says is what must be fit to be read there, whatever the program put in it.

use super::*;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn attached_pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback: 100, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// The pane is told its program set this title, as the server tells a window, and says what it would be called.
fn titled(terminal: &Entity<Terminal>, title: &str, cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        terminal.update(cx, |t, cx| t.handle_events(vec![Incoming::Pty(PtyEvent::Title(title.to_string()))], cx));
        terminal.read(cx).heading()
    })
}

/// A character that makes text run the other way round, or that takes no room: what a title may not pass for something else with.
fn is_unseen(ch: char) -> bool {
    matches!(ch, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

#[gpui_kit::test]
fn a_title_that_a_program_sets_is_a_name_that_a_person_could_have_typed(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(51, cx);
    let long = "a".repeat(1 << 20);
    let cases: Vec<(&str, String)> = vec![
        ("a line feed in the middle", "build\nrm -rf /".into()),
        ("an escape", "build\x1b[31m red".into()),
        ("a NUL", "build\0done".into()),
        ("a bidi override", "\u{202e}gpj.txt".into()),
        ("a delete and a C1 control", "a\x7fb\u{9b}c".into()),
        ("a line separator", "a\u{2028}b".into()),
        ("blanks only", "   \t  ".into()),
        ("unseen characters only", "\u{200b}\u{feff}\u{2060}".into()),
        ("a megabyte", long.clone()),
        ("a megabyte of line feeds", "\n".repeat(1 << 20)),
        ("a letter with a hundred accents at the cut", format!("{}e{}", "a".repeat(198), "\u{301}".repeat(100))),
    ];
    for (name, title) in cases {
        let heading = titled(&terminal, &title, cx);
        assert!(!heading.chars().any(char::is_control), "{name}: {heading:?} has a control character in it");
        assert!(!heading.chars().any(is_unseen), "{name}: {heading:?} has a character that is not for the eye");
        assert!(heading.chars().count() <= crate::tabs::MAX_TITLE, "{name}: {} letters in the heading", heading.chars().count());
        assert!(!heading.trim().is_empty(), "{name}: the heading is empty");
    }
    assert!(titled(&terminal, &long, cx).ends_with('\u{2026}'), "a title of a megabyte is cut and says so");
    assert_eq!(titled(&terminal, "cargo test", cx), "cargo test", "an ordinary title is shown as it is");
    // A real title is not shortened: a path and a program name together are far over what a tab is given.
    let honest = "nvim ~/Projects/cursio-dev/cursio/src/workspace/card/branch_view.rs (~/Projects/cursio-dev/wt/some_long_task_name) - NVIM";
    assert!(honest.chars().count() > crate::tabs::MAX_NAME);
    assert_eq!(titled(&terminal, honest, cx), honest, "a title that is long and honest is shown whole");
    let at_the_limit = "t".repeat(crate::tabs::MAX_TITLE);
    assert_eq!(titled(&terminal, &at_the_limit, cx), at_the_limit);
    assert_eq!(titled(&terminal, &format!("{at_the_limit}t"), cx).chars().count(), crate::tabs::MAX_TITLE, "one over the limit is cut");
}

#[gpui_kit::test]
fn a_title_with_nothing_to_see_in_it_is_no_title_and_the_pane_goes_back_to_what_runs_in_it(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(52, cx);
    let none = cx.update(|cx| {
        terminal.update(cx, |t, cx| t.handle_events(vec![Incoming::Pty(PtyEvent::ResetTitle)], cx));
        terminal.read(cx).heading()
    });
    assert_eq!(titled(&terminal, "named", cx), "named");
    for nothing in ["", "   ", "\n\n", "\u{200b}", "\u{202e}\u{202c}", "\0\0", "\x1b"] {
        assert_eq!(titled(&terminal, nothing, cx), none, "{nothing:?}");
        assert_eq!(titled(&terminal, "named", cx), "named");
    }
}

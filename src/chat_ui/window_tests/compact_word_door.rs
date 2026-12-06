//! The row of the ring's tray that sums the context up presses the name that the agent compacts by: `/compact`, or `/compress` for Hermes Agent, which has that and no `/compact`
//! (`chat_offer::Talk::compact_word`). An agent that says neither has no row. No agent runs: what the window says to the agent is read from `said_so`.

use super::model_notes::{press, seen};
use super::*;

/// What a real Hermes Agent says it has over its protocol (`vendors/traces/hermes/hermes_read.jsonl`): `compress`, and no `compact`.
const HERMES_SAYS: [&str; 14] = ["help", "model", "tools", "context", "reset", "compress", "steer", "queue", "usage", "status", "version", "title", "undo", "retry"];

/// A Thread of `who` in the folder `/w` with one turn done, its context 80 per cent full (the ring stands in the bar), and the commands that the agent advertises.
fn thread(cx: &mut TestAppContext, who: &str, advertised: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let events = vec![
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) },
        Event::Commands { items: advertised.iter().map(|name| chat::Command { name: (*name).into(), about: String::new(), hint: None }).collect() },
        Event::Usage { used: 80_000, size: 100_000, cost: None },
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    (guard, handle, terminal, view)
}

fn said_text(text: &str) -> chat::Input {
    chat::Input::Say { text: text.to_string(), files: Vec::new() }
}

#[gpui_kit::test]
fn the_row_of_the_tray_that_compacts_presses_the_name_that_the_agent_compacts_by(cx: &mut TestAppContext) {
    for (who, advertised, line) in [
        ("Hermes Agent", &HERMES_SAYS[..], "/compress"),
        // Where an agent has both names, the window's own is the one that is used.
        ("Hermes Agent", &["compress", "compact"][..], "/compact"),
        ("Claude Code", &["compact"][..], "/compact"),
        // Claude Code compacts when it is told, with no command of the name advertised.
        ("Claude Code", &[][..], "/compact"),
    ] {
        let (_guard, handle, _terminal, _view) = thread(cx, who, advertised);
        press(cx, handle, "chat-usage");
        let open = seen(cx, handle);
        assert!(open.contains_key("chat-usage-compact"), "{who} with {advertised:?}: the tray has the row that sums the context up: {:?}", names_with(&open, "chat-usage"));
        forget_told();
        press(cx, handle, "chat-usage-compact");
        cx.run_until_parked();
        assert_eq!(said_so(), [said_text(line)], "{who} with {advertised:?} is told the name that it compacts by");
    }
}

#[gpui_kit::test]
fn an_agent_that_says_neither_compact_nor_compress_has_no_row_that_compacts(cx: &mut TestAppContext) {
    for (who, advertised) in [("Hermes Agent", &["help", "model", "usage"][..]), ("Gemini CLI", &[][..])] {
        let (_guard, handle, _terminal, _view) = thread(cx, who, advertised);
        press(cx, handle, "chat-usage");
        let open = seen(cx, handle);
        assert!(open.contains_key("chat-usage-used"), "{who}: the tray is open: {:?}", names_with(&open, "chat-usage"));
        assert!(!open.contains_key("chat-usage-compact"), "{who} with {advertised:?}: no row that compacts: {:?}", names_with(&open, "chat-usage"));
    }
}

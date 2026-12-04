//! What the settings give every open Thread reaches the view of an open side card too (b2958). The card makes a `ChatView` of its own to draw the rows of the side, and that view is in no pane, so the loops of
//! `Workspace::apply_config` that walked the panes never gave it a new value: a card that was open when a switch was turned drew its rows as the switch used to say until it was closed and asked for again. The table
//! has a row for each setting that the loops give a Thread; each is turned in turn with a side card open, and the card's view must hold what the Thread's own view holds after it. No agent runs: the Thread is told
//! what a program would tell it, and the side's pane is a stand-in that makes a pane the test can see.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::ChatView;
use crate::config::{Config, HideCalls, SendWith, ThreadCalls, ThreadWidth, WebLinks};
use crate::palette::Command;
use crate::vendors::VendorId;
use gpui_kit::TestAppContext;
use std::rc::Rc;

/// The pane that shows the Thread.
const THREAD: PaneId = 93;

/// One setting of the loops: the name that `ChatView::settings_held` has for it, and the way to turn it in a config.
type Turn = (&'static str, fn(Config) -> Config);

fn turns() -> Vec<Turn> {
    let mut table: Vec<Turn> = Vec::new();
    table.push(("this_mac", |config: Config| Config { this_mac_name: "Studio".into(), ..config }));
    table.push(("web_links", |mut config: Config| {
        config.terminal.web_links = WebLinks::Cursio;
        config
    }));
    table.push(("thoughts_shown", |config: Config| Config { show_thoughts: Some(false), ..config }));
    table.push(("calls_grouped", |config: Config| Config { thread_calls: Some(ThreadCalls::Grouped), ..config }));
    table.push(("hide_calls", |config: Config| Config { hide_calls: Some(HideCalls::All), ..config }));
    table.push(("new_page", |config: Config| Config { new_page: Some(false), ..config }));
    table.push(("column_look", |config: Config| Config { thread_width: Some(ThreadWidth::Wide), ..config }));
    table.push(("send_keys", |config: Config| Config { send_with: Some(SendWith::CommandReturn), ..config }));
    table.push(("draws_visuals", |config: Config| Config { draw_visuals: !config.draw_visuals, ..config }));
    table
}

/// The command that a Thread of Claude Code's card would have been started with.
fn command_of_claude() -> String {
    let card = VendorId::Claude.spec();
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", card.display_name, card.default_acp_command.unwrap_or(card.tui_binary))
}

/// What a Thread that is up, has been asked something and has answered says.
fn thread_events(folder: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: VendorId::Claude.spec().display_name.into(), cwd: folder.into(), ready: true, session: Some("side-settings-1".into()) },
        Event::Forkable { can: true },
        Event::User { text: "what does main do?".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "It starts the app.".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ]
}

/// What a view holds of one setting of the table.
fn held(cx: &mut TestAppContext, view: &Entity<ChatView>, name: &str) -> String {
    cx.update(|cx| view.read(cx).settings_held().into_iter().find(|(held, _)| *held == name).map(|(_, value)| value).expect("a setting of the table"))
}

#[gpui_kit::test]
fn every_setting_that_the_loops_give_a_thread_reaches_the_view_of_an_open_side_card(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[THREAD], "side-settings", window, cx);
        ws
    });
    let folder = crate::testkit::scratch::dir("side-settings").to_string_lossy().into_owned();
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.started_as(&command_of_claude());
            terminal.hears(&thread_events(&folder), cx);
        });
    });
    // The window makes the pane's Thread when it has heard of one.
    cx.run_until_parked();
    cx.update(|cx| {
        let session = workspace.read(cx).session.clone();
        let chat = workspace.read(cx).panes[&THREAD].chat.clone().expect("the pane has a Thread");
        let theme = workspace.read(cx).theme;
        // The window's own way to start the pane would ask the closed session for a real one: the Thread is given a stand-in that makes a pane the test can see.
        let maker: crate::chat_ui::side::Maker = Rc::new(move |cx, _start| {
            let info = crate::testkit::wire::pane_info_for_test(201);
            let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
            session.unregister(info.id);
            Some(crate::chat_ui::side::Made { terminal, mark: Rc::new(|| {}) })
        });
        chat.update(cx, |chat, _| chat.set_side_source(maker));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::AskOnTheSide, window, cx))).unwrap();
    let (own, card) = cx.update(|cx| {
        let own = workspace.read(cx).panes[&THREAD].chat.clone().expect("a Thread");
        let card = own.read(cx).side_rows_view(cx).expect("the command opened the card");
        (own, card)
    });

    let table = turns();
    let mut stale = Vec::new();
    for (name, turn) in &table {
        let before = held(cx, &own, name);
        let next = turn(cx.update(|cx| workspace.read(cx).config.clone()));
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&next, cx)));
        let (thread, side) = (held(cx, &own, name), held(cx, &card, name));
        assert_ne!(thread, before, "{name}: turning it changed the Thread's own view, so the row is a real turn");
        if side != thread {
            stale.push(format!("{name}: the card's view holds {side} where the Thread holds {thread}"));
        }
    }
    assert!(stale.is_empty(), "the view of the open side card kept the old value of {} of {} settings:\n{}", stale.len(), table.len(), stale.join("\n"));
}

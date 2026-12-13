//! What the server is told of a float that is new: `Request::Float` goes after the request that starts the pane, never before. A server that is told of a pane it was not asked to
//! start answers `no such pane`, and the pane prints the answer in red where its shell should be. GPUI's test window on a session that is closed: what the window asks of its
//! session is read where it is asked (`Session::take_said_for_test`).

use super::float_window_tests::{Scene, open, run};
use super::*;
use crate::palette::Command;
use crate::session::Session;
use crate::wire::Request;
use gpui_kit::TestAppContext;

fn new_float(cx: &mut TestAppContext, scene: &Scene) -> PaneId {
    run(cx, scene.1, &scene.2, |ws, window, cx| ws.run_command(Command::NewFloatingPane, window, cx));
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        ws.float.of(ws.tabs[0].id).last().map(|float| float.pane).expect("a float was made")
    })
}

/// Where in `said` the shell of `pane` was asked for, and where the server was told that it floats.
fn started_and_floated(said: &[Request], pane: PaneId) -> (Option<usize>, Vec<usize>) {
    let started = said.iter().position(|request| matches!(request, Request::Spawn(spawn) if spawn.pane == pane));
    let floated = said.iter().enumerate().filter(|(_, request)| matches!(request, Request::Float { pane: told, on: true } if *told == pane)).map(|(at, _)| at).collect();
    (started, floated)
}

#[gpui_kit::test]
fn a_new_floating_pane_is_told_to_the_server_once_its_shell_was_asked_for_and_never_before(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[101]]);
    Session::take_said_for_test();
    let made = new_float(cx, &scene);
    let said = Session::take_said_for_test();
    let (started, floated) = started_and_floated(&said, made);
    let started = started.unwrap_or_else(|| panic!("its shell was asked for: {said:?}"));
    assert_eq!(floated.len(), 1, "the server was told once that it floats: {said:?}");
    assert!(started < floated[0], "and after it has the pane, so that it does not answer `no such pane`: {said:?}");
    assert!(cx.update(|cx| scene.2.read(cx).float.told().contains(&made)), "the window counts it as told");
}

#[gpui_kit::test]
fn a_pane_that_pops_out_of_the_split_is_told_at_once_as_it_is_the_servers_already(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[101, 102]]);
    Session::take_said_for_test();
    run(cx, scene.1, &scene.2, |ws, window, cx| assert!(ws.pop_out(102, window, cx)));
    let said = Session::take_said_for_test();
    let (started, floated) = started_and_floated(&said, 102);
    assert_eq!(started, None, "its shell runs already: nothing starts it again");
    assert_eq!(floated.len(), 1, "it was told that it floats: {said:?}");
}

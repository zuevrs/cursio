//! Every agent that has a screen goes from its Thread to the screen and back to the Thread, in the same session (his A1132b: the owner pressed `Show Terminal` on an Antigravity Thread
//! and could not get back). The tables of the switch (`AGENTS` in `switch_matrix_tests` and `switch_fresh_screen_tests`) name six or seven agents and the registry has more, so this one is
//! `Product::all()` filtered by `Product::has_screen(true)`: an agent that joins the registry joins it, and the one that fails is named in the message with what failed.
//!
//! Nothing is run. The panes are stand-ins and what the screen and the Thread would print is told to them (`screen_is_up`, the `Hello` of `scene`). The agents that keep a file of
//! their sessions (`Product::keeps_files`) have written one by their first message, into a home that the test made; the others are asked what they have, and a session that their
//! Thread said is the one they go back to.
//!
//! The clock of a start (`switch_timeline`) is read as far as a test can: the start of the pane that took the place is on the clock with its press decided (`Stage::Decided`), and the form it
//! is going to is the one it should be (`Switching::to`; the way word that the timeline file keeps, `to_thread` or `to_terminal`, is made from the same form at the same place).

use super::super::switch_timeline::clock_has;
use super::switch_unwritten_tests::{command_of, folder, goes_back_to, homes_in, let_card_in, note_of, scene, screen_is_up, session_of, stand_in_wrote, with};
use super::*;
use crate::sessions::Product;
use crate::switch_timeline::Stage;
use gpui_kit::TestAppContext;

/// What a press that took the place of a pane left: the pane, what was typed into it, the form its card says it is going to, whether its start is on the clock, and the session it knows.
type Taken = (PaneId, String, Option<Form>, bool, Option<String>);

/// The agents of the table: every one that keeps sessions (`Product::all`) and has a screen on this computer. dsh has one only where its profile `tui` is made (`forms_dsh_tests` has its
/// trips), so it is in the table on a computer that has the profile and not on one that has none.
fn with_a_screen() -> Vec<Product> {
    Product::all().iter().copied().filter(|product| product.has_screen(true)).collect()
}

/// A press of the switch in `pane`, and what took its place; `Err` says that nothing did, with what the pane said.
fn press(ws: &mut Workspace, pane: PaneId, window: &mut Window, cx: &mut Context<Workspace>) -> Result<Taken, String> {
    ws.switch_form_with(pane, None, false, window, cx);
    let taken = ws.tabs[0].focused;
    if taken == pane {
        return Err(format!("the press changed nothing; the pane said {:?}", note_of(ws, pane)));
    }
    let to = ws.panes.get(&taken).and_then(|pane| pane.switching.as_ref()).map(|held| held.to);
    let session = ws.panes[&taken].terminal.read(cx).session().map(str::to_string);
    Ok((taken, command_of(ws, taken, cx), to, clock_has(taken, Stage::Decided), session))
}

/// `Err` with what is wrong where `ok` does not hold.
fn want(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what()) }
}

/// One trip of `product`: its Thread, a press (its screen, in the line that its card types to go back to the session), a press on the screen (its Thread, in the same session).
fn thread_screen_thread(cx: &mut TestAppContext, product: Product, pane: PaneId) -> Result<(), String> {
    let dir = folder(&format!("every-agent-{}", product.key()));
    let (root, session) = (dir.join("project"), session_of(product));
    let Some(screen_line) = product.terminal(Some(&session)).map(|line| format!("{line}\r")) else {
        return Err("its card has no line that opens its screen at a session (`session.resume_words`)".to_string());
    };
    if product.keeps_files() {
        stand_in_wrote(&homes_in(&dir), &root, product, &session, 1);
    }
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, pane, product, &session, &root);

    // The Thread goes to the screen, which comes up as the program of the agent, in the folder.
    let (screen, typed, to, decided, _) = with(cx, handle, &workspace, |ws, window, cx| {
        let taken = press(ws, pane, window, cx)?;
        screen_is_up(ws, taken.0, product.key(), &root, cx);
        let_card_in(ws, taken.0, Duration::from_millis(400));
        ws.watch_switch(taken.0, cx);
        ws.panes.get_mut(&taken.0).expect("the pane").switching = None;
        Ok::<_, String>(taken)
    })
    .map_err(|why| format!("Show Terminal on its Thread: {why}"))?;
    want(typed == screen_line, || format!("Show Terminal types {typed:?}, not its own line {screen_line:?}"))?;
    want(to == Some(Form::Terminal), || format!("Show Terminal opens a card that goes to {to:?}"))?;
    want(decided, || "Show Terminal puts no start on the clock for the screen".to_string())?;

    // The screen goes back to the Thread, in the session it was begun for.
    let (_, typed, to, decided, said) = with(cx, handle, &workspace, |ws, window, cx| press(ws, screen, window, cx))
        .map_err(|why| format!("Show Thread on its screen: {why}"))?;
    want(goes_back_to(&typed, &session), || format!("Show Thread types {typed:?}, which does not go back to {session}"))?;
    want(to == Some(Form::Chat), || format!("Show Thread opens a card that goes to {to:?}, not to a Thread"))?;
    want(decided, || "Show Thread puts no start on the clock (`to_thread`): the timeline has no line for the way back".to_string())?;
    want(said.as_deref() == Some(session.as_str()), || format!("the Thread knows its session as {said:?}, not {session}"))?;
    Ok(())
}

#[gpui_kit::test]
fn every_agent_with_a_screen_goes_to_it_and_back_to_its_thread_in_the_same_session(cx: &mut TestAppContext) {
    let products = with_a_screen();
    for product in [Product::Antigravity, Product::Claude, Product::Codex, Product::Cursor, Product::OpenCode] {
        assert!(products.contains(&product), "{product:?} is in the table: {products:?}");
    }
    let failed: Vec<String> = products
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(n, product)| thread_screen_thread(cx, product, 2000 + 10 * n as PaneId).err().map(|why| format!("{} ({product:?}): {why}", product.name())))
        .collect();
    assert!(failed.is_empty(), "these agents do not go from their Thread to their screen and back to it:\n{}", failed.join("\n"));
}

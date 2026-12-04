//! What a person has after a switch that cannot start (`build140_switch_text_and_agent_faults` t3, b850): the start line fails, the agent never says
//! hello, the agent's program is not on this Mac. The panes are stand-ins (a closed session, nothing is spawned) and the failures are told to the pane
//! as the programs would tell them (`exited` for `sh -c 'exit 3'`, a shell that stays for `command not found`, a Thread that is begun and never ready):
//! no real agent is ever run. What the person must be left with is a way to the form they came from, at the same session, in a pane that is
//! never in two agents at once, and the words they had half typed.

use super::switch_back_tests::{scene, thread_command, with};
use super::switch_unwritten_tests::{command_of, folder, homes_in, let_card_in, note_of, terminal_command};
use super::switch_words_tests::{CLAUDE_WORDS, SHORT, fit, screen_scene};
use super::*;
use crate::chat;
use crate::sessions::Product;
use gpui_kit::TestAppContext;

/// How many panes of the window are in `session`: a session is never in two agents at once.
fn panes_in(ws: &Workspace, session: &str, cx: &gpui_kit::App) -> usize {
    ws.panes.values().filter(|pane| pane.terminal.read(cx).session() == Some(session)).count()
}

/// The pane `pane` has stood with nothing moving for `by`: what the card waits for, counted from the last look that saw a change.
fn quiet_for(ws: &mut Workspace, pane: PaneId, by: Duration) {
    let long_ago = Instant::now().checked_sub(by).expect("the clock is older than that");
    let held = ws.panes.get_mut(&pane).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched");
    held.since = long_ago;
    held.moved = long_ago;
}

/// The card of the pane `pane` went out `by` ago (it gave up then): the next look that finds it so lets go of the switch. In a window that
/// moves, that takes the time of the fade, which a test does not wait for.
fn gone_for(ws: &mut Workspace, pane: PaneId, by: Duration) {
    let long_ago = Instant::now().checked_sub(by).expect("the clock is older than that");
    let held = ws.panes.get_mut(&pane).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched");
    held.left = Some(long_ago);
}

#[gpui_kit::test]
fn a_thread_that_cannot_start_leaves_the_card_with_the_way_back_the_name_of_the_pane_and_the_words_that_were_in_the_box(cx: &mut TestAppContext) {
    // Claude Code's own screen with words half typed in its box, at a session. `Show Thread` is pressed, and the line that starts the Thread
    // fails at once (what `sh -c 'exit 3'` does): the pane ends before the Thread is up.
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("failed-start-words");
    let product = Product::Claude;
    let dir = folder("failed-start-words");
    let root = dir.join("project");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = screen_scene(cx, 70, product, &root, Some("kept-words"), CLAUDE_WORDS);
    fit(cx, handle, &workspace, 70);
    let name = with(cx, handle, &workspace, |ws, window, cx| {
        let name = ws.head_name(70, cx);
        ws.switch_form_with(70, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 70);
        ws.panes[&opening].terminal.update(cx, |terminal, _| terminal.exited = Some(3));
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);

        // The card says what did not open, and the head and the tab of the pane still say what they said before the press.
        let report = ws.switching_report(opening, cx).expect("the pane is still switched");
        assert!(report.ends_with(r#"failed "The Thread did not open""#), "{report}");
        assert_eq!(ws.head_name(opening, cx), name, "the head is not left saying a shell's folder");
        // The words that were in the box of the agent's screen are in the draft of the session, where the Thread that comes next finds them.
        let state_dir = crate::scrollsave::draft_state_dir().expect("the test's own draft folder");
        let draft = crate::scrollsave::read_chat_draft_in(&state_dir, &["chat-session::kept-words".to_string()]).expect("the words are kept");
        assert_eq!(draft.text, SHORT, "the words half typed are not lost with the screen");
        // The way back is offered by the switch as by the button of the card, and it opens the screen again at the same session, in the
        // place of the pane that ended, which is let go of: the session is never in two agents at once.
        assert_eq!(ws.form_to_switch_to(opening, cx), Some(Form::Terminal));
        assert_eq!(panes_in(ws, "kept-words", cx), 1);
        ws.switch_form_with(opening, Some(Form::Terminal), false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening);
        assert_eq!(command_of(ws, back, cx), terminal_command(product, Some("kept-words")));
        assert_eq!(panes_in(ws, "kept-words", cx), 1);
        assert_eq!(ws.head_name(back, cx), name, "the screen that comes back wears the same name");
        name
    });
    assert!(!name.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_screen_that_never_comes_up_is_given_up_on_and_the_pane_keeps_a_way_back_to_the_thread_it_came_from(cx: &mut TestAppContext) {
    // Claude Code's own program is not on this Mac, and the Thread that runs on its adapter never needed it: `Show Terminal` types the line
    // into a shell, the shell says `command not found` and stays, and nothing moves for as long as the card waits. The pane is then a plain
    // shell, which has no switch of its own.
    let (_guard, handle, workspace) = scene(cx, 61, Form::Chat, "no-claude", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(61, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_eq!(command_of(ws, opening, cx), terminal_command(Product::Claude, Some("no-claude")));
        // The first look sees what there is, and the second finds that it has not moved for ten seconds.
        ws.watch_switch(opening, cx);
        quiet_for(ws, opening, Duration::from_secs(10));
        ws.watch_switch(opening, cx);
        let note = note_of(ws, opening).expect("the card gives way and says why");
        // The stand-in's folder (`/tmp/project`) is not on this Mac, and the switch knows it: the note that gives the wait up says that too, after its own words (it used to end with them).
        assert!(note.starts_with("Claude Code did not open in Terminal after "), "{note}");
        assert!(note.contains("This is the pane as it is. /tmp/project is not there any more, so this pane started somewhere else"), "{note}");
        // The card has gone out, and a look a moment later lets go of the switch.
        assert!(ws.panes[&opening].switching.is_some(), "the switch is held while the card fades");
        gone_for(ws, opening, Duration::from_secs(10));
        ws.watch_switch(opening, cx);
        assert!(ws.panes[&opening].switching.is_none());
        assert!(ws.switch_of(opening, cx).is_none(), "a shell is no agent: it has no form of its own to switch");

        // The way back to the Thread is still the pane's switch, in the head, in its menu, on the key and in the palette (they all ask this).
        assert_eq!(ws.switch_offer(opening, cx), Some(("Claude Code".to_string(), Form::Chat)));
        assert_eq!(ws.form_to_switch_to(opening, cx), Some(Form::Chat));
        // The press is the person's own choice, so it opens the Thread at the session in the place of the shell, which is let go of.
        ws.switch_form_with(opening, Some(Form::Chat), false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening);
        assert_eq!(command_of(ws, back, cx), thread_command("no-claude"));
        assert_eq!(panes_in(ws, "no-claude", cx), 1, "a session is never in two panes");
        assert!(!ws.panes.contains_key(&opening));
    });
}

#[gpui_kit::test]
fn a_given_up_pane_that_had_no_way_back_offers_none_and_a_press_on_its_switch_goes_nowhere(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 62, Form::Chat, "own-switch", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        // A form that was opened to go back has no way back of its own: given up on, it offers none either.
        ws.switch_form_with(62, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.switch_form_with(opening, None, false, window, cx);
        let again = ws.tabs[0].focused;
        assert_ne!(again, opening);
        ws.watch_switch(again, cx);
        quiet_for(ws, again, Duration::from_secs(10));
        ws.watch_switch(again, cx);
        gone_for(ws, again, Duration::from_secs(10));
        ws.watch_switch(again, cx);
        assert!(ws.panes[&again].switching.is_none());
        assert_eq!(ws.switch_offer(again, cx), None, "it was opened to undo a press: nothing to undo it with");
        let before = ws.tabs[0].focused;
        ws.switch_form_with(again, None, false, window, cx);
        assert_eq!(ws.tabs[0].focused, before, "a press goes nowhere");
    });
}

#[gpui_kit::test]
fn a_thread_that_is_begun_and_never_ready_still_has_the_switch_to_the_screen_at_the_same_session(cx: &mut TestAppContext) {
    // The Thread's program is up and told who it is, and the agent behind it never answers: nothing is ready, nothing is said. The pane has the
    // Thread's own loading state, and its switch goes to the agent's own screen, at the session the pane was asked to go back to.
    let (_guard, handle, workspace) = scene(cx, 63, Form::Terminal, "mute-agent", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(63, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        ws.panes[&opening].terminal.update(cx, |terminal, cx| {
            let told = [
                chat::Event::Reset,
                chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: false, session: None },
            ];
            terminal.hears(&told, cx);
        });
        ws.watch_switch(opening, cx);
        quiet_for(ws, opening, Duration::from_secs(60));
        ws.watch_switch(opening, cx);
        ws.watch_switch(opening, cx);
        assert_eq!(ws.switch_offer(opening, cx), Some(("Claude Code".to_string(), Form::Terminal)));
        ws.switch_form_with(opening, Some(Form::Terminal), false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening);
        assert_eq!(command_of(ws, back, cx), terminal_command(Product::Claude, Some("mute-agent")));
        assert_eq!(panes_in(ws, "mute-agent", cx), 1);
    });
}

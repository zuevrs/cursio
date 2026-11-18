//! A Thread that nobody has written to says nothing of a change of a setting (the owner's A998c, `fix474`): the chip under the field already says the value, and `Thinking: Xhigh`
//! over `Model: GLM-5.3 (z.ai)` on a first screen was noise that also said the level that was asked for where the chip said the level that the agent holds. From the first message on
//! a change from a chip, the slider or a card is a line of the Thread as it was, a command that is typed answers the person at any time, and a line never says a level that the
//! agent does not hold. No agent runs: what the engine tells after it took a change (the frame of its settings) is told to the pane by hand, in the order the engine tells it.

use super::effort_card::without_motion;
use super::model_notes::{choose_model, engine_now, engine_takes, first_menu, items_of, lines, note_rows, press, reds, seen, set, slide_to, step, used, with_current};
use super::*;

#[gpui_kit::test]
fn a_model_and_a_level_chosen_on_a_thread_that_nobody_wrote_to_leave_no_line_and_the_agent_holds_what_was_chosen(cx: &mut TestAppContext) {
    // The first screen of the owner's picture: the list of the model and the slider of a Thread with nothing said, and an effort that the agent remembered (`high`) under the field.
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    without_motion(cx, |cx| {
        forget_told();
        let had = items_of(cx, &terminal);
        choose_model(cx, handle, &terminal, &view, "opus");
        first_menu(cx, handle, &terminal, &view);
        slide_to(cx, handle, &terminal, "low");
        assert_eq!(said_so(), [set("model", "opus"), set("effort", "low")], "the agent is asked, as it always was");
        assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "and the first screen says nothing of either: the chips under the field do");
        assert_eq!(reds(cx, &terminal), Vec::<String>::new(), "no word of a refusal either");
        assert_eq!(items_of(cx, &terminal), had, "the Thread holds no row more");
        let now = engine_now(cx, &terminal);
        let held = |id: &str| now.iter().find(|setting| setting.id == id).map(|setting| setting.current.clone());
        assert_eq!((held("model").as_deref(), held("effort").as_deref()), (Some("opus"), Some("low")), "and what the Thread holds of the agent's settings is what was chosen");
        let drawn = seen(cx, handle);
        assert_eq!(note_rows(&drawn), Vec::<String>::new(), "nothing is drawn for them: {:?}", names_with(&drawn, "chat-note-"));
    });
}

#[gpui_kit::test]
fn the_same_changes_after_the_first_message_leave_their_lines(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    without_motion(cx, |cx| {
        choose_model(cx, handle, &terminal, &view, "opus");
        assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "the first screen: nothing yet");
        // The first message and its answer: from here on a change is a line of the Thread.
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&one_turn(), cx)));
        seen(cx, handle);
        choose_model(cx, handle, &terminal, &view, "haiku");
        first_menu(cx, handle, &terminal, &view);
        slide_to(cx, handle, &terminal, "low");
        assert_eq!(lines(cx, &terminal), ["Model set to Claude Haiku 4.5.", "Thinking set to Low."], "the same two changes are the two lines of the Thread");
        let after = seen(cx, handle);
        assert_eq!(note_rows(&after).len(), 2, "and the list draws them: {:?}", names_with(&after, "chat-note-"));
    });
}

#[gpui_kit::test]
fn a_typed_command_on_a_thread_that_nobody_wrote_to_still_answers(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    step(cx, handle, |window, cx| write_and_send(&view, "/thinking low", window, cx));
    assert_eq!(said_so(), [set("effort", "low")], "the agent is asked, and no word of the command is said to the model");
    assert_eq!(lines(cx, &terminal), ["Thinking set to Low."], "and the person who typed it is answered");
    step(cx, handle, |window, cx| write_and_send(&view, "/model opus", window, cx));
    assert_eq!(lines(cx, &terminal), ["Thinking set to Low.", "Model set to Claude Opus 4.1."], "so is the second command, in a line of its own");
}

#[gpui_kit::test]
fn a_level_that_the_agent_holds_at_another_value_than_the_one_typed_is_said_as_held(cx: &mut TestAppContext) {
    // The command answers on the first screen, and there nothing else says what the agent holds (the window says what the agent changed by itself from the first message on): the
    // engine tells the typed level at once, as it does, and the agent then holds another (omp holds the level that its model goes to, and says so after its answer), which is what
    // the chip reads from then on and what the line says.
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    without_motion(cx, |cx| {
        step(cx, handle, |window, cx| write_and_send(&view, "/thinking low", window, cx));
        engine_takes(cx, &terminal, "effort", "low");
        assert_eq!(lines(cx, &terminal), ["Thinking set to Low."], "until the agent says otherwise the line says what was asked");
        let rows = items_of(cx, &terminal);
        let held = Event::Settings { items: with_current(&engine_now(cx, &terminal), "effort", "medium") };
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[held], cx)));
        let now = seen(cx, handle);
        assert_eq!(lines(cx, &terminal), ["Thinking set to Medium."], "the agent holds Medium, and the line never says the level that was only asked for");
        assert_eq!(items_of(cx, &terminal), rows, "in place: the Thread is not shorter for it");
        assert_eq!(reds(cx, &terminal), Vec::<String>::new(), "it is no refusal");
        assert_eq!(note_rows(&now).len(), 1, "one row, drawn again: {:?}", names_with(&now, "chat-note-"));
    });
}

#[gpui_kit::test]
fn after_the_first_message_a_level_that_the_agent_holds_at_another_stop_leaves_the_line_as_it_was_said(cx: &mut TestAppContext) {
    // The window writes the words of what the agent moved by itself there (`model_line`: `Thinking: Low → Medium`), so the line that said what was pressed stays as the
    // first half of that pair.
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    without_motion(cx, |cx| {
        first_menu(cx, handle, &terminal, &view);
        press(cx, handle, "chat-setting-effort-low");
        engine_takes(cx, &terminal, "effort", "low");
        let held = Event::Settings { items: with_current(&engine_now(cx, &terminal), "effort", "medium") };
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[held], cx)));
        seen(cx, handle);
        assert_eq!(lines(cx, &terminal)[0], "Thinking set to Low.", "the line says what was asked, as it was said");
    });
}

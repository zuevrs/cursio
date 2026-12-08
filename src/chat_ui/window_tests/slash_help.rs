//! `/help` in a Thread (b2401): a card in the Thread that lists the commands of THIS Thread, the window's own and the agent's. Until then the word was a screen of the agent's terminal for
//! Claude Code, Cursor Agent and OpenCode, and went to the model as a question for the others.

use super::menus_and_slash::{claude_settings, one_turn, quiet_notes, slash_window, write_and_send};
use super::*;
use crate::chat::HelpCard;

fn command(name: &str, about: &str) -> chat::Command {
    chat::Command { name: name.into(), about: about.into(), hint: None }
}

/// A Thread of Claude with one finished turn, whose agent has told these commands.
fn thread_of(commands: Vec<chat::Command>) -> Vec<Event> {
    let mut said = vec![claude_settings("default"), Event::Commands { items: commands }];
    said.extend(one_turn());
    said
}

/// The cards of `/help` that the Thread holds, each with the place of its row.
fn cards(terminal: &Entity<Terminal>, cx: &App) -> Vec<(usize, HelpCard)> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().enumerate().filter_map(|(at, item)| if let Item::Help(card) = item { Some((at, (**card).clone())) } else { None }).collect()
}

fn names(rows: &[crate::chat::HelpRow]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

/// A press on the control that a script knows by this name, through the window's own input path, and what it set going.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, name)).unwrap();
    cx.run_until_parked();
}

/// How many commands of the agent's part of the card at `ix` the last frames drew, and whether the row that opens the rest was there.
fn drawn_commands(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> (usize, bool) {
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        (boxes.keys().filter(|name| name.starts_with(&format!("chat-help-{ix}-x"))).count(), boxes.contains_key(&format!("chat-help-more-{ix}")))
    })
    .unwrap()
}

#[gpui_kit::test]
fn help_draws_a_card_of_the_commands_of_this_thread_in_the_thread_and_is_not_said_to_the_agent(cx: &mut TestAppContext) {
    let commands = vec![chat::Command { name: "review".into(), about: "Review a change".into(), hint: None }];
    let mut said = vec![claude_settings("default"), Event::Commands { items: commands }];
    said.extend(one_turn());
    let (_guard, handle, terminal, view) = slash_window(cx, said);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        write_and_send(&view, "/help", window, cx);
        assert!(said_so().is_empty(), "the word is the window's: it does not reach the model, {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as it is for a message that was sent");
        let lines = terminal.read(cx).chat().expect("a conversation").describe();
        assert!(lines.iter().any(|line| line.starts_with("help")), "the Thread holds a card that lists the commands: {lines:?}");
        assert!(
            quiet_notes(&terminal, cx).iter().all(|note| !note.contains("screen of")),
            "the Thread does not send the person to a terminal for what it does itself: {:?}",
            quiet_notes(&terminal, cx)
        );
        for _ in 0..4 {
            window.render_frame(cx);
        }
        let drawn = drawn_boxes(window, cx);
        assert!(drawn.keys().any(|name| name.starts_with("chat-help-")), "the card is drawn in the Thread: {:?}", drawn.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_says_what_the_slash_menu_says_the_windows_own_commands_and_then_the_agents(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of(vec![command("review", "Review a change"), command("init", "Set up the project")]));
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/", window, cx))).unwrap();
    cx.run_until_parked();
    let menu = cx.update_window(handle, |_, _, cx| view.read(cx).offers().expect("a bare slash lists the commands").0).unwrap();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/help", window, cx);
        let (_, card) = cards(&terminal, cx).pop().expect("the card is in the Thread");
        assert_eq!(card.who, "Claude", "whose Thread it is");
        let listed: Vec<String> = names(&card.window).into_iter().chain(names(&card.agent)).map(str::to_string).collect();
        assert_eq!(listed, menu, "the same rows in the same order as the menu of a bare slash: the window's part, then the agent's");
        assert!(card.window.iter().any(|row| row.name == "/model"), "{:?}", card.window);
        assert_eq!(names(&card.window)[names(&card.window).len() - 3..], ["/copy", "/skills", "/help"], "the commands that only the window has end its part");
        assert_eq!(names(&card.agent), ["/review", "/init"], "and the agent's own are the other part, in the order that the agent told them");
        assert_eq!(card.agent[1].note, "Set up the project", "each with what the menu says of it");
        let lines = terminal.read(cx).chat().expect("a conversation").describe();
        let line = format!("help of Claude: {} of the window, 2 of the agent", card.window.len());
        assert!(lines.contains(&line), "{line:?} in {lines:?}");
        assert!(quiet_notes(&terminal, cx).is_empty(), "the card is the answer, and a line besides it would say it twice: {:?}", quiet_notes(&terminal, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_of_the_menu_puts_the_card_and_the_word_that_was_begun_leaves_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of(vec![command("review", "Review a change")]));
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/he", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().expect("the list is open").0;
        assert_eq!(rows.iter().filter(|row| *row == "/help").count(), 1, "the window's row, and not that of the agent's screen beside it: {rows:?}");
        let at = rows.iter().position(|row| row == "/help").unwrap();
        view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx));
        assert_eq!(cards(&terminal, cx).len(), 1, "the card is in the Thread");
        assert_eq!(view.read(cx).draft(cx), "", "the word that was begun is not left in the field");
        assert!(view.read(cx).offers().is_none(), "and the list is shut");
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("/he"), "and the arrow up brings back what was typed");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_whole_word_typed_closes_the_list_and_return_puts_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of(Vec::new()));
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/help", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).offers().is_none(), "what is typed is all of the one row: Return is for running it, as for the window's other commands");
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(cards(&terminal, cx).len(), 1);
        assert!(said_so().is_empty(), "{:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_second_help_over_the_same_card_is_not_put_twice_and_one_after_something_else_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of(Vec::new()));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/help", window, cx);
        write_and_send(&view, "/help", window, cx);
        assert_eq!(cards(&terminal, cx).len(), 1, "Return pressed again says the same thing once");
        // Something stands after the card now, and the commands are asked again: the card is the last thing that was said, and is put at the end.
        write_and_send(&view, "/copy", window, cx);
        write_and_send(&view, "/help", window, cx);
        let held = cards(&terminal, cx);
        assert_eq!(held.len(), 2, "{:?}", terminal.read(cx).chat().expect("a conversation").describe());
        assert_eq!(held[0].1, held[1].1, "the same commands, said again where the person is");
        assert!(said_so().is_empty(), "{:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn files_in_the_field_do_not_stop_it_and_stay_where_they_are(cx: &mut TestAppContext) {
    let note = a_file("help-note.md");
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of(Vec::new()));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&note), cx));
        write_and_send(&view, "/help", window, cx);
        assert_eq!(cards(&terminal, cx).len(), 1);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "", "the words leave the field, as they do for a command that was run");
        assert_eq!(view.read(cx).attached(), [note.to_str().unwrap()], "and the file stays, which nothing was done with");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_agent_that_has_a_help_of_its_own_is_told_it_as_it_was_typed(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of(vec![command("help", "Show the agent's help")]));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/help", window, cx);
        let said: Vec<String> = said_so().into_iter().filter_map(|input| if let chat::Input::Say { text, .. } = input { Some(text) } else { None }).collect();
        assert_eq!(said, ["/help"], "a command of the agent's own is the agent's: it is not taken from it");
        assert!(cards(&terminal, cx).is_empty(), "and the window puts no card of its own beside it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_long_list_of_the_agent_is_cut_and_the_row_under_it_opens_the_rest_in_place(cx: &mut TestAppContext) {
    let many: Vec<chat::Command> = (0..20).map(|at| command(&format!("x{at:02}"), "Something it does")).collect();
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of(many));
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/help", window, cx)).unwrap();
    let (ix, card) = cx.update_window(handle, |_, _, cx| cards(&terminal, cx).pop().expect("the card")).unwrap();
    assert_eq!(card.agent.len(), 20, "the card holds every command of the agent; it is the drawing that cuts the list");
    assert_eq!(drawn_commands(cx, handle, ix), (help_card::SHOWN, true), "the agent's part shows as many as the menu does at once, and a row under them says there are more");
    let more = format!("chat-help-more-{ix}");
    press(cx, handle, &more);
    assert_eq!(drawn_commands(cx, handle, ix), (20, true), "pressed, it opens the rest where it is, and the same row shuts them again");
    // Mended to the test's own premise: with the 20 commands open the card (its rows are 26 high) is 1022 points tall in a pane of 760, so the row that shuts them again lies below the pane (at 929) and a
    // press on it hits nothing. The reader scrolls down to it first, as a person does, and presses it there.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .unwrap();
    press(cx, handle, &more);
    assert_eq!(drawn_commands(cx, handle, ix), (help_card::SHOWN, true), "pressed again, it is as it was");
}

#[gpui_kit::test]
fn a_list_that_fits_has_no_row_that_opens_more(cx: &mut TestAppContext) {
    let few: Vec<chat::Command> = (0..help_card::SHOWN).map(|at| command(&format!("x{at:02}"), "Something it does")).collect();
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of(few));
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/help", window, cx)).unwrap();
    let ix = cx.update_window(handle, |_, _, cx| cards(&terminal, cx).pop().expect("the card").0).unwrap();
    assert_eq!(drawn_commands(cx, handle, ix), (help_card::SHOWN, false));
}

#[gpui_kit::test]
fn in_a_narrow_pane_the_words_of_a_command_are_cut_and_every_row_stays_one_line_inside_the_card(cx: &mut TestAppContext) {
    let long = "It does a great deal, and says so at length, so that its row has more words than any pane has room for: ".repeat(4);
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of(vec![command("review", &long), command("init", "Short")]));
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/help", window, cx)).unwrap();
    let ix = cx.update_window(handle, |_, _, cx| cards(&terminal, cx).pop().expect("the card").0).unwrap();
    let boxes = cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(420.0), px(760.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    })
    .unwrap();
    let card = *boxes.get(&format!("chat-help-{ix}")).unwrap_or_else(|| panic!("the card is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
    let rows: Vec<_> = boxes.iter().filter(|(name, _)| name.starts_with(&format!("chat-help-{ix}-"))).collect();
    assert!(rows.len() > 3, "the commands are drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    for (name, (x, _, width, height)) in rows {
        assert!((height - crate::chat_ui::thread_card::ROW).abs() < 0.5, "{name} is one line high, as the other rows of the card are: {height}");
        assert!(*x >= card.0 - 0.5 && x + width <= card.0 + card.2 + 0.5, "{name} stays inside the card: {x} + {width} against {} + {}", card.0, card.2);
    }
}

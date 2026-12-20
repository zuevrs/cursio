//! What a pane out of sight tells its window and its program when the console of Windows paints the screen of the pane again between the question that its program asked and the end of the command
//! that the question belongs to (`os_pty::advance`): the end of the command is told once, as it is for a pane that the console never painted again; the loss of the window's keyboard goes to the
//! program that asked to hear of it (`Terminal::focus_changed`); and the prompt of the command keeps the folder that it was run in. The panes are the stand-ins of `hidden_tests`: no console, shell
//! or program is started, and the painting is what a console makes of the rows that the grid holds after its size was changed.

use super::*;
use crate::term_stream_replay_tests::{FOLDER, prompt};

/// What a console paints of a screen that was made taller: the cursor hidden, the first row gone to, each row written and cleared to its end, and the cursor put back where it was and shown.
fn painting_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<u8> {
    cx.update(|cx| {
        let term = terminal.read(cx).term.lock();
        let rows: Vec<String> = (0..term.screen_lines() as i32).map(|line| crate::snapshot::row_text_of(term.grid(), line)).collect();
        let cursor = term.grid().cursor.point;
        format!("\x1b[?25l\x1b[H{}\x1b[K\x1b[{};{}H\x1b[?25h", rows.join("\x1b[K\r\n"), cursor.line.0 + 1, cursor.column.0 + 1).into_bytes()
    })
}

/// The rows that the prompts of the pane are on, with the folder that each says.
fn prompts_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<(i32, Option<String>)> {
    cx.update(|cx| {
        let term = terminal.read(cx).term.lock();
        crate::marks::marks(&term).into_iter().map(|mark| (mark.line.0, mark.cwd)).collect()
    })
}

/// What a program was told of the window's keyboard: the reports of focus that the pane wrote to it, in order.
fn focus_told(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<Vec<u8>> {
    cx.update(|cx| terminal.read(cx).written_bytes()).into_iter().filter(|bytes| matches!(bytes.as_slice(), b"\x1b[O" | b"\x1b[I")).collect()
}

#[gpui_kit::test]
fn a_command_that_ends_after_the_console_painted_the_screen_again_is_told_as_one_that_the_console_never_painted_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_painted_session, painted, told_painted) = pane(171, true, cx);
    let (_plain_session, plain, told_plain) = pane(172, true, cx);
    for each in [&painted, &plain] {
        // The console asks to hear of the focus, the shell shows a prompt in a folder that has Cyrillic in its name, and a command typed at it prints three lines.
        print(cx, each, b"\x1b[?1004h");
        print(cx, each, prompt(FOLDER).as_bytes());
        print(cx, each, b"make\r\n\x1b]133;C\x07");
        print(cx, each, &numbered(0, 3));
        // The tab goes behind another and the window loses the keyboard. The command asks its question.
        cx.update(|cx| each.update(cx, |terminal, cx| terminal.set_in_front(false, cx)));
        cx.update(|cx| each.read(cx).focus_changed(false));
        say(cx, each, Says::Question);
    }

    // The window is made taller. The console of the first pane paints its screen again, in two reads that end in the middle of it.
    cx.update(|cx| {
        let mut term = painted.read(cx).term.lock();
        let was = term.columns();
        crate::os_pty::resize_grid(&mut term, 80, 30);
        crate::marks::resized(&mut term, was);
    });
    let painting = painting_of(cx, &painted);
    let cut = painting.len() / 2;
    print(cx, &painted, &painting[..cut]);
    print(cx, &painted, &painting[cut..]);

    for each in [&painted, &plain] {
        // The command ends, the server says where the shell is, and the tab and the keyboard come back.
        print(cx, each, b"\x1b]133;D;0\x07");
        hear(cx, each, vec![info("pwsh", FOLDER)]);
        cx.update(|cx| each.update(cx, |terminal, cx| terminal.set_in_front(true, cx)));
        cx.update(|cx| each.read(cx).focus_changed(true));
    }
    cx.run_until_parked();

    let (events, events_plain) = (told_painted.events(), told_plain.events());
    assert_eq!(events, events_plain, "the pane that the console painted over told its window what the pane that it never painted over told");
    assert_eq!(events.iter().filter(|name| **name == "command ended").count(), 1, "the end of the command was told once: {events:?}");
    assert_eq!(events.iter().filter(|name| **name == "command done").count(), 1, "and so was the news of it: {events:?}");
    assert!(events.contains(&"asked"), "the question was told: {events:?}");

    let told_to_the_program = [b"\x1b[O".to_vec(), b"\x1b[I".to_vec()];
    assert_eq!(focus_told(cx, &painted), told_to_the_program, "the program was told that the window lost the keyboard and that it has it back, each once");
    assert_eq!(focus_told(cx, &plain), told_to_the_program, "and so was the program of the pane that was never painted over");

    let (marks, marks_plain) = (prompts_of(cx, &painted), prompts_of(cx, &plain));
    assert_eq!(marks.len(), 1, "the prompt is still there: {marks:?}");
    assert!(marks[0].1.is_some(), "and it says the folder that the command was run in: {marks:?}");
    assert_eq!(marks, marks_plain, "on its own row, with its folder, as in the pane that was never painted over");
    assert_eq!(
        cx.update(|cx| painted.read(cx).cwd.clone()),
        cx.update(|cx| plain.read(cx).cwd.clone()),
        "and the folder that the server said is the pane's in both"
    );
}

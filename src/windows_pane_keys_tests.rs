//! What a pane on a PC does with the keys of a hand and with the line that starts an agent in it. Control-C in a Terminal pane (a window of GPUI's test platform with the keys that
//! Windows binds, and the pane's own path to the program: what it was asked to send is read from its `Terminal`), and the prompt of an agent that the server types, in the
//! words of the shell that the pane has.

use crate::os_shell::{Dialect, start_line_in};

/// Control-C in a Terminal pane on Windows, which the pane reads by hand (`TerminalView::key_down_read`, `keymap::windows::press`): it copies what is selected, and where nothing
/// is it is the interrupt that goes to the program in the pane.
#[cfg(windows)]
mod in_a_window {
    use crate::keymap::explain::{Place, Reads};
    use crate::keymap::windows::as_a_pc;
    use crate::workspace::float_window_tests::{open, run};
    use crate::workspace::*;
    use alacritty_terminal::index::{Column, Line, Point, Side};
    use alacritty_terminal::selection::SelectionType;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    use gpui_kit::{AnyWindowHandle, TestAppContext};

    /// The keyboard is in the pane `id`, as it is in use, so that a key goes by the pane's path to the window's keys.
    fn give_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
        run(cx, handle, workspace, move |ws, window, cx| ws.focus_pane(id, window, cx));
    }

    /// What the pane `id` was asked to send since the window opened.
    fn sent_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<Vec<u8>> {
        cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).written_bytes())
    }

    /// What a program printed in the pane `id`, as the pane's screen holds it.
    fn print(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, text: &str) {
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&id].terminal.clone();
            terminal.update(cx, |terminal, _| Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), text.as_bytes()));
        });
    }

    /// The whole of the pane `id`'s screen is selected.
    fn select_all(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) {
        cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).select_all());
    }

    /// A few cells of one row of the pane `id` are selected (a row below where a shell puts its prompt, and a short selection, which is read for words where a long one is taken to have them).
    fn select_a_few_cells(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) {
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&id].terminal.read(cx);
            terminal.begin_selection(SelectionType::Simple, Point::new(Line(10), Column(0)), Side::Left);
            terminal.update_selection(Point::new(Line(10), Column(5)), Side::Right);
        });
    }

    /// The text on the clipboard of the window, none while nothing was put there.
    fn clipboard(cx: &mut TestAppContext) -> Option<String> {
        cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
    }

    /// What the pane `id` says it does with the press `keys` by itself, as `Explain a shortcut` asks it (`TerminalView::reads_by_itself`), before the press is made.
    fn reads(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, keys: &str) -> Option<Reads> {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        cx.update(|cx| workspace.read(cx).panes[&id].view.read(cx).reads_by_itself(&keystroke, cx))
    }

    /// What the pane says of a press that it keeps for itself as a command of its own, in the words of the window.
    fn command(words: &str) -> Option<Reads> {
        Some(Reads::Command(words.to_string(), Place::Terminal))
    }

    #[gpui_kit::test]
    fn control_c_in_a_terminal_pane_with_nothing_selected_is_the_interrupt_that_goes_to_the_program(cx: &mut TestAppContext) {
        as_a_pc(|| {
            let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
            give_the_keyboard(cx, handle, &workspace, 1);
            assert!(sent_to(cx, &workspace, 1).is_empty(), "nothing is sent before a key is pressed");
            assert_eq!(reads(cx, &workspace, 1, "ctrl-c"), None, "Explain a shortcut says the same: nothing is selected, so the program gets the key");
            cx.simulate_keystrokes(handle, "ctrl-c");
            assert_eq!(sent_to(cx, &workspace, 1), [vec![3u8]], "Control-C is the byte 3, which the pane writes to the program (a pseudo-console stops it with that byte)");
            assert!(sent_to(cx, &workspace, 2).is_empty(), "the pane beside heard nothing");
            assert_eq!(clipboard(cx), None, "and nothing was copied");
        });
    }

    #[gpui_kit::test]
    fn control_c_with_a_selection_copies_it_and_sends_the_program_nothing(cx: &mut TestAppContext) {
        as_a_pc(|| {
            let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
            print(cx, &workspace, 1, "hello world");
            select_all(cx, &workspace, 1);
            give_the_keyboard(cx, handle, &workspace, 1);
            assert_eq!(reads(cx, &workspace, 1, "ctrl-c"), command("Copy"), "Explain a shortcut says that the pane copies what is selected");
            cx.simulate_keystrokes(handle, "ctrl-c");
            assert!(sent_to(cx, &workspace, 1).is_empty(), "a copy is no key of the program's: it was sent nothing");
            assert!(clipboard(cx).is_some_and(|text| text.contains("hello world")), "what was selected is on the clipboard");
        });
    }

    #[gpui_kit::test]
    fn control_c_with_only_blanks_selected_is_the_interrupt_as_with_no_selection(cx: &mut TestAppContext) {
        as_a_pc(|| {
            let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
            // A screen with nothing on it (the display and the history erased, the cursor at home), a few cells of it selected.
            print(cx, &workspace, 1, "\x1b[3J\x1b[2J\x1b[H");
            select_a_few_cells(cx, &workspace, 1);
            let rows = cx.update(|cx| workspace.read(cx).panes[&1].terminal.read(cx).selection_rows());
            assert_eq!(rows, None, "the selection has only blanks in it, and so no rows to copy");
            give_the_keyboard(cx, handle, &workspace, 1);
            assert_eq!(reads(cx, &workspace, 1, "ctrl-c"), None, "Explain a shortcut says the same: a selection of blanks is none, and the program gets the key");
            cx.simulate_keystrokes(handle, "ctrl-c");
            assert_eq!(sent_to(cx, &workspace, 1), [vec![3u8]], "a selection that has nothing to copy is none: the key is the program's");
            assert_eq!(clipboard(cx), None);
        });
    }

    /// Control and a letter is the program's, whatever a library binds in the root of the window to that chord (it binds Control-C to a copy of the words that are selected in the window, and a
    /// pane's own copy took the action and ended the key): each letter but V (a paste, below) arrives at the pane as its control byte.
    #[gpui_kit::test]
    fn every_control_letter_but_v_reaches_the_program_as_its_control_byte_whatever_the_window_binds_it_to(cx: &mut TestAppContext) {
        as_a_pc(|| {
            let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
            give_the_keyboard(cx, handle, &workspace, 1);
            let (mut missed, mut told_wrongly) = (Vec::new(), Vec::new());
            for letter in ('a'..='z').filter(|letter| *letter != 'v') {
                let (keys, before) = (format!("ctrl-{letter}"), sent_to(cx, &workspace, 1).len());
                if let Some(said) = reads(cx, &workspace, 1, &keys) {
                    told_wrongly.push(format!("{keys}: {said:?}"));
                }
                cx.simulate_keystrokes(handle, &keys);
                let byte = letter as u8 - b'a' + 1;
                let sent = sent_to(cx, &workspace, 1).split_off(before);
                if sent != [vec![byte]] {
                    missed.push(format!("{keys}: {sent:?}"));
                }
            }
            assert!(missed.is_empty(), "the pane was not sent the byte of these chords: {missed:?}");
            assert!(told_wrongly.is_empty(), "Explain a shortcut says that the pane keeps these for itself, and it does not: {told_wrongly:?}");
            assert!(sent_to(cx, &workspace, 2).is_empty(), "the pane beside heard none");
        });
    }

    #[gpui_kit::test]
    fn control_c_stops_an_agent_that_asks_and_a_selection_is_copied_before_anything_is_stopped(cx: &mut TestAppContext) {
        as_a_pc(|| {
            let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
            give_the_keyboard(cx, handle, &workspace, 1);
            let ask = |cx: &mut TestAppContext| {
                cx.update(|cx| {
                    let terminal = workspace.read(cx).panes[&1].terminal.clone();
                    terminal.update(cx, |terminal, _| terminal.ask = Some(crate::tsp::Ask { id: Some("question".to_string()), ..Default::default() }));
                })
            };
            let asked = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).panes[&1].terminal.read(cx).ask.is_some());
            // An agent asks and waits: Control-C stops it, and the answer says so before the press does.
            ask(cx);
            assert_eq!(reads(cx, &workspace, 1, "ctrl-c"), command("Stop the agent that works in this pane"), "Explain a shortcut says that the pane stops the agent");
            cx.simulate_keystrokes(handle, "ctrl-c");
            assert!(!asked(cx), "the press stopped it: the question is gone");
            assert_eq!(reads(cx, &workspace, 1, "ctrl-c"), None, "and with nothing at work the key is the program's again");
            assert_eq!(clipboard(cx), None, "nothing was copied");
            // What is selected is copied first: the stop waits for a press with nothing selected.
            print(cx, &workspace, 1, "hello world");
            select_all(cx, &workspace, 1);
            ask(cx);
            assert_eq!(reads(cx, &workspace, 1, "ctrl-c"), command("Copy"), "a selection is copied before anything is stopped, and the answer says the same");
            cx.simulate_keystrokes(handle, "ctrl-c");
            assert!(asked(cx), "the agent was not stopped by the copy");
            assert!(clipboard(cx).is_some_and(|text| text.contains("hello world")), "what was selected is on the clipboard");
        });
    }

    #[gpui_kit::test]
    fn control_v_pastes_what_is_on_the_clipboard_and_is_the_byte_of_the_program_where_it_has_the_screen(cx: &mut TestAppContext) {
        as_a_pc(|| {
            let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
            give_the_keyboard(cx, handle, &workspace, 1);
            cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("pasted".to_string())));
            assert_eq!(reads(cx, &workspace, 1, "ctrl-v"), command("Paste"), "Explain a shortcut says that the pane pastes");
            cx.simulate_keystrokes(handle, "ctrl-v");
            assert_eq!(sent_to(cx, &workspace, 1), [b"pasted".to_vec()], "the words on the clipboard are the paste");
            // An editor or a pager has the screen to itself (the alternate screen) and reads the key itself.
            print(cx, &workspace, 1, "\x1b[?1049h");
            assert_eq!(reads(cx, &workspace, 1, "ctrl-v"), None, "and that the program has the key where it has the screen");
            cx.simulate_keystrokes(handle, "ctrl-v");
            assert_eq!(sent_to(cx, &workspace, 1), [b"pasted".to_vec(), vec![22u8]], "the program that has the screen is typed the byte 22 and nothing is pasted into it");
        });
    }
}

#[test]
fn the_prompt_of_a_start_is_one_word_of_the_line_in_the_words_of_the_shell_that_types_it() {
    // PowerShell writes a quote inside a word twice, and reads `'it'\''s'` as the end of the word and more words after it.
    assert_eq!(start_line_in(Dialect::PowerShell, "claude", Some("it's \"x\" $HOME")).as_deref(), Some("claude 'it''s \"x\" $HOME'\n"));
    assert_eq!(start_line_in(Dialect::PowerShell, "claude", Some("fix the build")).as_deref(), Some("claude 'fix the build'\n"));
    assert_eq!(start_line_in(Dialect::PowerShell, "claude", Some("-x")).as_deref(), Some("claude '-x'\n"), "a word that begins with a dash is not read as an option");
    assert_eq!(start_line_in(Dialect::PowerShell, "claude", Some("\u{2019}quoted\u{2019}")).as_deref(), Some("claude '\u{2019}\u{2019}quoted\u{2019}\u{2019}'\n"), "a typographic quote is a quote to it");
    // `cmd` has the double quote only, and a single quote is a letter there.
    assert_eq!(start_line_in(Dialect::Cmd, "claude", Some("it's here")).as_deref(), Some("claude \"it's here\"\n"));
    assert_eq!(start_line_in(Dialect::Cmd, "claude", Some("fix")).as_deref(), Some("claude fix\n"), "a plain word needs no quote");
    // No spelling of a line break, any other control character, or (for `cmd`) a double quote: nothing is typed, and the caller says why.
    for prompt in ["two\nlines", "tab\there", "bell\u{7}"] {
        assert_eq!(start_line_in(Dialect::PowerShell, "claude", Some(prompt)), None, "{prompt:?}");
        assert_eq!(start_line_in(Dialect::Cmd, "claude", Some(prompt)), None, "{prompt:?}");
    }
    assert_eq!(start_line_in(Dialect::Cmd, "claude", Some("say \"hi\"")), None);
    assert!(start_line_in(Dialect::PowerShell, "claude", Some("say \"hi\"")).is_some(), "PowerShell 7 has a spelling for a double quote (`start_line` leaves it out for Windows PowerShell, which the dialect does not tell)");
    // No prompt, or one of blanks, is a line of the command alone, in every shell.
    for dialect in [Dialect::Posix, Dialect::PowerShell, Dialect::Cmd] {
        assert_eq!(start_line_in(dialect, "claude --resume", None).as_deref(), Some("claude --resume\n"));
        assert_eq!(start_line_in(dialect, "claude --resume", Some(" \t ")).as_deref(), Some("claude --resume\n"));
    }
}

#[test]
fn the_prompt_of_a_start_is_typed_into_a_posix_shell_as_it_always_was() {
    // What the server typed before the shells were told apart: the prompt trimmed, in single quotes, each quote inside it written as `'\''`, a line break kept.
    let before = |command: &str, prompt: &str| format!("{command} '{}'\n", prompt.trim().replace('\'', "'\\''"));
    for prompt in ["fix the build", "it's \"x\" $HOME `date`", "two\nlines\twith a tab", "  padded  ", "\u{43a}\u{43e}\u{434}", "'", "''", "a'b'c", "100%", "~/work"] {
        assert_eq!(start_line_in(Dialect::Posix, "claude", Some(prompt)), Some(before("claude", prompt)), "{prompt:?}");
    }
    #[cfg(not(windows))]
    {
        for shell in ["/bin/zsh", "/usr/bin/pwsh", r"C:\Windows\System32\cmd.exe", "bash"] {
            assert_eq!(
                crate::os_shell::start_line("claude", Some("it's"), std::path::Path::new(shell)),
                Some("claude 'it'\\''s'\n".to_string()),
                "a Unix types into the POSIX shell always, {shell} included"
            );
        }
    }
}

#[cfg(windows)]
#[test]
fn on_windows_the_prompt_is_spelt_for_the_shell_that_the_pane_starts_with() {
    use crate::os_shell::start_line;
    use std::path::Path;
    let prompt = Some("it's \"x\"");
    for (shell, line) in [
        (r"C:\Program Files\PowerShell\7\pwsh.exe", Some("claude 'it''s \"x\"'\n")),
        // Windows PowerShell hands a program a word with a `"` in it changed (`os_shell::windows_powershell_tests`), so there is no line for it there; PowerShell 7 writes it right.
        (r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", None),
        (r"C:\Windows\System32\cmd.exe", None),
        (r"C:\Program Files\Git\usr\bin\bash.exe", Some("claude 'it'\\''s \"x\"'\n")),
    ] {
        assert_eq!(start_line("claude", prompt, Path::new(shell)).as_deref(), line, "{shell}");
    }
    assert_eq!(start_line("claude", Some("it's"), Path::new(r"C:\Windows\System32\cmd.exe")).as_deref(), Some("claude \"it's\"\n"));
    assert_eq!(start_line("claude", Some("it's"), Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")).as_deref(), Some("claude 'it''s'\n"));
}

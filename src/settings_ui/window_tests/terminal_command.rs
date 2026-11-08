//! Settings, Terminal: the block `Terminal command` (build104, t5; the key `terminal_command`): a field, `Use` and `Reset`, and one line that says what a new
//! Terminal pane does with the text. What is typed is written trimmed and empty is the login shell; Return in the field is `Use`; the line tells the
//! login shell, the program that runs, or why it cannot and what starts instead.

use super::keyboard_page::touch;
use super::*;

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_terminal_command(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn line(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).terminal_command_words())
}

fn is_set(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    let config = Config { terminal_command: text.to_string(), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_block_is_on_the_terminal_page_with_a_field_and_two_buttons_and_says_the_login_shell_while_it_is_empty(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    touch(cx, handle, &view, "terminal-command-field");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("terminal-command-field") && boxes.has("terminal-command-use") && boxes.has("terminal-command-clear"));
    let (field, used, reset) = (boxes.at("terminal-command-field"), boxes.at("terminal-command-use"), boxes.at("terminal-command-clear"));
    assert!(field.x < used.x && used.x < reset.x && same(field.y, used.y) && same(used.y, reset.y), "the field, then Use, then Reset, on one line: {field:?} {used:?} {reset:?}");
    assert_eq!(line(cx, &view), "Empty: a new Terminal pane runs your login shell.");
    assert!(said(cx, &view).contains("terminal command: \"\""), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn use_picks_what_was_typed_trimmed_and_return_in_the_field_does_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, "  fish -l  ");
    touch(cx, handle, &view, "terminal-command-use");
    assert_eq!(*picks.borrow(), [Pick::TerminalCommand("fish -l".to_string())]);
    // Return, with the keyboard in the field.
    type_in(cx, handle, &view, "tmux new -A -s main");
    touch(cx, handle, &view, "terminal-command-field");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(picks.borrow().last(), Some(&Pick::TerminalCommand("tmux new -A -s main".to_string())));
    assert_eq!(picks.borrow().len(), 2);
    // Only spaces is the login shell: the text is empty once trimmed.
    type_in(cx, handle, &view, "     ");
    touch(cx, handle, &view, "terminal-command-use");
    assert_eq!(picks.borrow().last(), Some(&Pick::TerminalCommand(String::new())));
}

#[gpui_kit::test]
fn reset_puts_the_login_shell_back_and_empties_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config { terminal_command: "fish".to_string(), ..Config::default() });
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "terminal-command-clear");
    assert_eq!(*picks.borrow(), [Pick::TerminalCommand(String::new())]);
    let typed = cx.update(|cx| view.read(cx).terminal_command.read(cx).text().to_string());
    assert_eq!(typed, "", "the field is empty");
}

#[gpui_kit::test]
fn the_field_starts_with_what_the_file_says(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config { terminal_command: "nu --login".to_string(), ..Config::default() });
    let typed = cx.update(|cx| view.read(cx).terminal_command.read(cx).text().to_string());
    assert_eq!(typed, "nu --login");
}

#[gpui_kit::test]
fn the_line_says_what_a_new_terminal_pane_does_with_the_text(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // A program that is there: `/bin/sh` of a Unix, and on Windows (which has none such, and shells in folders that differ by machine) this very test program, told
    // with `/` and in quotes, as the backslash and a space would not be the path.
    let program = if cfg!(windows) { std::env::current_exe().unwrap().to_string_lossy().replace('\\', "/") } else { "/bin/sh".to_string() };
    let name = std::path::Path::new(&program).file_name().unwrap().to_string_lossy().into_owned();
    let program = if cfg!(windows) { format!("'{program}'") } else { program };
    is_set(cx, handle, &view, &format!("{program} -l 'two words'"));
    assert_eq!(line(cx, &view), format!("A new Terminal pane runs {name} -l two words."));
    is_set(cx, handle, &view, "/nonexistent/folder/prog");
    assert_eq!(line(cx, &view), "Terminal command /nonexistent/folder/prog was not found, so your login shell started.");
    is_set(cx, handle, &view, "fish 'never closed");
    assert_eq!(line(cx, &view), "The terminal command has a quote that is never closed, so your login shell started.");
    is_set(cx, handle, &view, "   ");
    assert_eq!(line(cx, &view), "Empty: a new Terminal pane runs your login shell.");
    // A very long text is told, and the line stays one short line.
    is_set(cx, handle, &view, &"x ".repeat(3000));
    assert_eq!(line(cx, &view), "The terminal command is too long, so your login shell started.");
    let long = format!("{program} {}", "\u{1f1e8}\u{1f1ed}".repeat(100));
    is_set(cx, handle, &view, &long);
    let shown = line(cx, &view);
    assert!(shown.starts_with(&format!("A new Terminal pane runs {name} ")) && shown.contains('\u{2026}') && shown.chars().count() < 120, "{shown}");
}

#[gpui_kit::test]
fn the_block_can_be_found_by_the_search_and_stands_after_what_the_page_had(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["terminal command", "login shell", "program", "fish"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Terminal && *title == "Terminal command"), "{query:?}: {found:?}");
    }
}

//! The menu of a call's row in the Thread, where the right button is let go on the row (b3271, b3272; Cursor keeps these in the options of a command's row and of a tool's call): a command has `Open in Terminal Pane`,
//! `Copy Command` and, where it printed words, `Copy output`; a call of a tool of a server has `Copy output` and `Hide input` or `Show input`. A row of another kind has no menu of its own, and the press goes on to what it did
//! before (the menu of the pane). What the lines are is `entries`, which reads the call and nothing else; the menu is made when the button is let go, from the call as the Thread holds it then, so a row that is drawn each
//! frame pays for a closure and no more.

use super::small_menu::Line;
use super::*;
use crate::chat_tools as tools;
use std::rc::Rc;

/// What a line of the menu does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    /// A new Terminal tab in the folder of the Thread, with this typed into its shell and no Return after it: the person reads the command and runs it, or does not.
    OpenInTerminal(String),
    /// The command line, as the agent worded it, on the clipboard.
    CopyCommand(String),
    /// What the call printed, on the clipboard.
    CopyOutput(String),
    /// The words that tell what the call was given leave its row.
    HideInput,
    /// They are on its row again.
    ShowInput,
}

/// The key under which the view keeps that the row `ix` has its words of what the call was given taken off (`ChatView::flipped`, as every row's own opening is kept).
pub(super) fn input_key(ix: usize) -> String {
    format!("input-hidden-{ix}")
}

/// What the call printed, as text: the whole of it where the Thread holds the whole, and else the lines that it shows. None where it printed nothing, and where what it printed was bytes and no text
/// (its row says so in one line and prints none). A line that is a picture is drawn as one and is no words of it. The blank lines before the first printed line and the room after the last go, and
/// nothing else: the way in of the first line is a part of what was printed, as the way in of the lines under it is (` M a.rs` of `git status --short` is not `M a.rs`, and the first number of a
/// column that was set right stays in its column).
fn output_of(tool: &Tool) -> Option<String> {
    let shown = if tool.whole.is_empty() { rows::lines_of(&tool.details) } else { &tool.whole };
    if tools::binary_words(shown).is_some() {
        return None;
    }
    let (lines, _) = if pictures::carries(shown) { tools::printed(&pictures::split_pictures(shown).1) } else { tools::printed(shown) };
    let first = lines.iter().position(|line| !line.trim().is_empty())?;
    Some(lines[first..].join("\n").trim_end().to_string())
}

/// The lines of the menu of a call, in the order they stand in. `input_hidden` is whether its row has the words of what it was given taken off.
pub(super) fn entries(tool: &Tool, input_hidden: bool) -> Vec<Entry> {
    if tool.kind == "execute" {
        let command = tools::written(tool).trim();
        if command.is_empty() {
            return Vec::new();
        }
        // A command of more than one line is not typed: a Return between its lines would run the first of them before the person has read the rest.
        let mut found: Vec<Entry> = run_block::typed_command(command).map(Entry::OpenInTerminal).into_iter().collect();
        found.push(Entry::CopyCommand(command.to_string()));
        // What it printed is copied as its box prints it, as the output of a call of a tool of a server is.
        found.extend(output_of(tool).map(Entry::CopyOutput));
        return found;
    }
    if !rich::is_server_row(tool) {
        return Vec::new();
    }
    let mut found: Vec<Entry> = output_of(tool).map(Entry::CopyOutput).into_iter().collect();
    // Cursio's own question has no words of what it was given on its row (its names are the first line of what it opens to).
    let asks = matches!(rich::server_row(&tool.title, tool.args.as_deref(), tool.state), rich::ServerRow::Question { .. });
    if !asks && tool.args.as_deref().is_some_and(|args| !args.trim().is_empty()) {
        found.push(if input_hidden { Entry::ShowInput } else { Entry::HideInput });
    }
    found
}

/// What a press of the right button does on a row: opens the menu where the button was let go.
pub(super) type Press = Rc<dyn Fn(gpui_kit::Point<gpui_kit::Pixels>, &mut Window, &mut App)>;

/// Whether a row of this call can have a menu at all, by what is cheap to know of it at every frame; `entries` says which lines it has when the button is let go.
fn may_have(tool: &Tool) -> bool {
    match tool.kind.as_str() {
        "execute" => !tools::written(tool).trim().is_empty(),
        _ => rich::is_server_row(tool) && (tool.args.is_some() || !tool.details.is_empty()),
    }
}

/// What a press of the right button on the row `at` (its place among the items, and the row of the list that is measured again when something of it changes) does, for a row that can have a menu.
pub(super) fn of(tool: &Tool, at: (usize, usize), view: &WeakEntity<ChatView>) -> Option<Press> {
    if !may_have(tool) {
        return None;
    }
    let (ix, root) = at;
    let door = view.clone();
    Some(Rc::new(move |place, window, cx| {
        door.update(cx, |this, cx| this.open_row_menu(ix, root, place, window, cx)).ok();
    }))
}

/// The line of the menu that an entry is.
fn line_of(entry: Entry, (ix, root): (usize, usize), door: &WeakEntity<ChatView>) -> Line {
    let door = door.clone();
    match entry {
        Entry::OpenInTerminal(typed) => Line::new(tr!("Open in Terminal Pane"), "terminal", move |_, cx| {
            door.update(cx, |_, cx| cx.emit(ChatEvent::RunInTerminal(typed.clone()))).ok();
        }),
        Entry::CopyCommand(command) => Line::new(tr!("Copy Command"), "command", move |_, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(command.clone()))),
        Entry::CopyOutput(text) => Line::new(tr!("Copy output"), "output", move |_, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone()))),
        Entry::HideInput => Line::new(tr!("Hide input"), "hide", move |_, cx| {
            door.update(cx, |this, cx| this.toggle(&input_key(ix), root, cx)).ok();
        }),
        Entry::ShowInput => Line::new(tr!("Show input"), "show", move |_, cx| {
            door.update(cx, |this, cx| this.toggle(&input_key(ix), root, cx)).ok();
        }),
    }
}

impl ChatView {
    /// The menu of the row `ix` (`chat-row-menu`), where the right button is let go on it: its lines are those of `entries`, for the call as it is now. Nothing opens for a call that has none.
    pub(super) fn open_row_menu(&mut self, ix: usize, root: usize, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let hidden = self.is_open(&input_key(ix), false);
        let found = self
            .terminal
            .read(cx)
            .chat()
            .and_then(|log| match log.items.get(ix) {
                Some(Item::Tool(tool)) => Some(entries(tool, hidden)),
                _ => None,
            })
            .unwrap_or_default();
        let door = cx.weak_entity();
        let lines = found.into_iter().map(|entry| line_of(entry, (ix, root), &door)).collect();
        self.open_small_menu("chat-row-menu", at, lines, window, cx);
    }
}

#[cfg(test)]
mod shapes_tests;

#[cfg(test)]
mod command_output_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Detail;

    fn call(kind: &str, title: &str, args: Option<&str>, printed: &[&str]) -> Tool {
        Tool {
            id: "c1".into(),
            title: title.into(),
            kind: kind.into(),
            state: ToolState::Done,
            details: printed.iter().map(|line| Detail::Output((*line).to_string())).collect(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: args.map(str::to_string),
            purpose: None,
        }
    }

    #[test]
    fn a_command_has_the_line_typed_without_return_and_the_line_copied() {
        let tool = call("execute", "cargo test --lib", None, &["ok"]);
        // Mended to the new fact: a command that printed words has the line that copies them after these two (`command_output_tests`).
        assert_eq!(entries(&tool, false), [Entry::OpenInTerminal("cargo test --lib".into()), Entry::CopyCommand("cargo test --lib".into()), Entry::CopyOutput("ok".into())]);
        // A verb that an adapter puts before the command is not a part of it.
        let said = call("execute", "Run git status --short", None, &[]);
        assert_eq!(entries(&said, false), [Entry::OpenInTerminal("git status --short".into()), Entry::CopyCommand("git status --short".into())]);
    }

    #[test]
    fn a_command_of_more_lines_than_one_is_copied_whole_and_not_typed() {
        let tool = call("execute", "echo one\necho two", None, &[]);
        assert_eq!(entries(&tool, false), [Entry::CopyCommand("echo one\necho two".into())]);
    }

    #[test]
    fn a_command_with_a_key_in_it_is_copied_and_never_typed() {
        for hostile in ["ls \u{1b}[A", "echo a\u{4}", "echo \u{202e}hidden"] {
            let tool = call("execute", hostile, None, &[]);
            let found = entries(&tool, false);
            assert!(found.iter().all(|entry| !matches!(entry, Entry::OpenInTerminal(_))), "{hostile:?}: {found:?}");
        }
    }

    #[test]
    fn a_title_that_says_no_command_has_no_menu() {
        for title in ["Terminal", "Checking git status", ""] {
            assert_eq!(entries(&call("execute", title, None, &["x"]), false), Vec::<Entry>::new(), "{title:?}");
        }
    }

    #[test]
    fn a_call_of_a_tool_of_a_server_has_its_output_and_the_words_it_was_given_to_take_off() {
        let tool = call("other", "Tool: docs/search", Some("query: layout"), &["three results", "second line"]);
        assert_eq!(entries(&tool, false), [Entry::CopyOutput("three results\nsecond line".into()), Entry::HideInput]);
        assert_eq!(entries(&tool, true), [Entry::CopyOutput("three results\nsecond line".into()), Entry::ShowInput], "with them taken off the line offers to put them back");
    }

    #[test]
    fn a_call_that_printed_nothing_or_was_given_nothing_has_only_the_line_it_can_have() {
        assert_eq!(entries(&call("other", "Tool: docs/search", Some("query: layout"), &[]), false), [Entry::HideInput]);
        assert_eq!(entries(&call("other", "Tool: docs/search", None, &["found"]), false), [Entry::CopyOutput("found".into())]);
        assert_eq!(entries(&call("other", "Tool: docs/search", Some("  "), &["  ", ""]), false), Vec::<Entry>::new(), "blank words and blank lines are nothing");
        assert_eq!(entries(&call("other", "Tool: docs/search", None, &[]), false), Vec::<Entry>::new());
    }

    #[test]
    fn the_output_that_is_copied_has_no_escapes_of_the_terminal() {
        let tool = call("other", "Tool: docs/search", None, &["\u{1b}[32mgreen\u{1b}[0m"]);
        assert_eq!(entries(&tool, false), [Entry::CopyOutput("green".into())]);
    }

    #[test]
    fn the_output_that_is_copied_is_the_whole_of_it_where_the_thread_holds_the_whole() {
        let mut tool = call("other", "Tool: docs/search", None, &["first"]);
        tool.whole = vec![Detail::Output("first".into()), Detail::Output("second".into())];
        assert_eq!(entries(&tool, false), [Entry::CopyOutput("first\nsecond".into())]);
    }

    #[test]
    fn the_question_of_the_window_has_no_input_to_take_off_and_the_other_kinds_have_no_menu() {
        let asked = call("other", "mcp__cursio__ask_user_question", Some("which one"), &["the first"]);
        assert_eq!(entries(&asked, false), [Entry::CopyOutput("the first".into())]);
        for kind in ["read", "edit", "search", "fetch", "think"] {
            assert_eq!(entries(&call(kind, "src/lib.rs", Some("x"), &["y"]), false), Vec::<Entry>::new(), "{kind}");
        }
    }

    #[test]
    fn what_has_a_menu_is_what_may_have_one() {
        for tool in [
            call("execute", "ls", None, &[]),
            call("execute", "echo a\necho b", None, &[]),
            call("other", "Tool: docs/search", Some("q"), &[]),
            call("other", "Tool: docs/search", None, &["found"]),
        ] {
            assert!(may_have(&tool), "{tool:?}");
        }
        for tool in [call("read", "src/lib.rs", None, &["x"]), call("execute", "Terminal", None, &[]), call("other", "Tool: docs/search", None, &[])] {
            assert!(!may_have(&tool), "{tool:?}");
        }
    }
}

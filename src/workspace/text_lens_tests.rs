//! The palette's `Format JSON output` and `Show stack trace` in a window of GPUI's test platform: each is listed while the pane that has the keyboard has a block
//! that printed JSON or a stack trace, whatever program ran, runs on the block that the pointer is on or else the last one that has it, and says so, quietly, in the
//! pane's corner when there is none. The switch of each (`terminal.lens_json`, `terminal.lens_stacktrace`) hides its command as it hides the lens, and a lens that is
//! at work keeps the way back. Which block a command takes is pinned in `cmdblocks::text_lens_tests`, and how the tree and the table are asked for in `shaped_lens_tests`.

use super::shaped_lens_tests::{ask, at_work, corner, listed, open, print};
use super::*;
use gpui_kit::TestAppContext;

const JSON: &str = "{\"status\":\"error\",\"code\":500,\"details\":{\"retry\":true,\"items\":[1,2,3]}}\n";
const TRACE: &str = "\
TypeError: Cannot read properties of undefined (reading 'id')
    at renderUser (/app/src/user.js:42:13)
    at processTicksAndRejections (node:internal/process/task_queues:95:5)
    at Layer.handle (/app/node_modules/express/lib/router/layer.js:95:5)
";
const TREE: &str = "cursio v0.1.0\n├── anyhow v1.0.80\n└── serde v1.0.200\n    └── serde_derive v1.0.200\n";
const LISTING: &str = "total 8\ndrwxr-xr-x   5 me  staff   160 Oct 30 12:01 src\n-rw-r--r--@  1 me  staff  1234 Oct  3  2025 Cargo.toml\n";

/// What the settings say of the two switches, as the window takes them up.
fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, lens_json: bool, lens_stacktrace: bool) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            config.terminal.lens_json = lens_json;
            config.terminal.lens_stacktrace = lens_stacktrace;
            ws.apply_config(&config, cx);
        })
    });
}

#[gpui_kit::test]
fn the_palette_lists_the_json_and_the_stack_trace_only_while_the_pane_has_a_block_that_has_them(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    assert!(!listed(cx, handle, &workspace, Command::JsonLens), "a pane that has printed nothing has no JSON");
    assert!(!listed(cx, handle, &workspace, Command::StacktraceLens), "and no stack trace");

    cx.update(|cx| print(&terminal, "curl -s https://example.test/api", JSON, 9_930_001, cx));
    assert!(listed(cx, handle, &workspace, Command::JsonLens), "a block that printed JSON has the lens");
    assert!(!listed(cx, handle, &workspace, Command::StacktraceLens), "and not the other");

    cx.update(|cx| print(&terminal, "node app.js", TRACE, 9_930_101, cx));
    assert!(listed(cx, handle, &workspace, Command::JsonLens), "the block before it still has it");
    assert!(listed(cx, handle, &workspace, Command::StacktraceLens), "and the stack trace has its own");

    cx.update(|cx| print(&terminal, "echo done", "done\n", 9_930_201, cx));
    assert!(listed(cx, handle, &workspace, Command::JsonLens) && listed(cx, handle, &workspace, Command::StacktraceLens), "a later block with neither takes nothing away");
}

#[gpui_kit::test]
fn it_is_what_the_block_printed_that_gives_it_the_lens_and_not_the_program_that_ran(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    cx.update(|cx| print(&terminal, "cat data.json", JSON, 9_930_301, cx));
    assert!(listed(cx, handle, &workspace, Command::JsonLens), "`cat` of a file of JSON has it as `curl` has");
    cx.update(|cx| print(&terminal, "cat tree.txt", TREE, 9_930_401, cx));
    assert!(!listed(cx, handle, &workspace, Command::StacktraceLens), "a tree is no stack trace");
}

#[gpui_kit::test]
fn the_four_lenses_are_listed_together_in_one_place_in_the_order_of_the_commands(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    cx.update(|cx| print(&terminal, "cargo tree", TREE, 9_930_501, cx));
    cx.update(|cx| print(&terminal, "ls -l", LISTING, 9_930_601, cx));
    cx.update(|cx| print(&terminal, "curl -s https://example.test/api", JSON, 9_930_701, cx));
    cx.update(|cx| print(&terminal, "node app.js", TRACE, 9_930_801, cx));
    let entries = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
    let at = |command: Command| entries.iter().position(|entry| matches!(entry.choice, Choice::Command(found) if found == command)).expect("listed");
    assert_eq!(at(Command::ListingLens), at(Command::TreeLens) + 1);
    assert_eq!(at(Command::JsonLens), at(Command::ListingLens) + 1, "the JSON stands right after the table");
    assert_eq!(at(Command::StacktraceLens), at(Command::JsonLens) + 1);
}

#[gpui_kit::test]
fn the_json_command_puts_the_formatting_to_work_on_the_last_block_that_has_it_and_the_same_command_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    cx.update(|cx| print(&terminal, "curl -s https://example.test/api", JSON, 9_931_001, cx));
    cx.update(|cx| print(&terminal, "echo done", "done\n", 9_931_101, cx));
    assert_eq!(at_work(cx, &workspace), 0);
    ask(cx, handle, &workspace, Command::JsonLens);
    assert_eq!(corner(cx, &workspace), None, "it had JSON to show, so it says nothing");
    assert_eq!(at_work(cx, &workspace), 1, "the formatting is at work on the block before the last one");
    ask(cx, handle, &workspace, Command::JsonLens);
    assert_eq!(at_work(cx, &workspace), 0, "the same command puts the text back");
    assert_eq!(corner(cx, &workspace), None);
}

#[gpui_kit::test]
fn the_stack_trace_command_puts_the_folding_to_work_on_the_last_block_that_has_it_and_the_same_command_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    cx.update(|cx| print(&terminal, "node app.js", TRACE, 9_932_001, cx));
    cx.update(|cx| print(&terminal, "curl -s https://example.test/api", JSON, 9_932_101, cx));
    ask(cx, handle, &workspace, Command::StacktraceLens);
    assert_eq!(corner(cx, &workspace), None);
    assert_eq!(at_work(cx, &workspace), 1, "the trace is at work, and the JSON after it is not");
    ask(cx, handle, &workspace, Command::StacktraceLens);
    assert_eq!(at_work(cx, &workspace), 0);
}

#[gpui_kit::test]
fn a_pane_with_no_such_block_says_so_quietly_and_a_block_of_the_other_kind_is_not_taken(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    // Run by a key or by name with no block that has the lens: a note and not a trouble, and nothing is at work.
    ask(cx, handle, &workspace, Command::JsonLens);
    let json = corner(cx, &workspace).expect("the pane says so");
    assert!(!json.1 && !json.0.is_empty(), "a note, not a trouble: {json:?}");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&91).expect("the pane").note = None));
    ask(cx, handle, &workspace, Command::StacktraceLens);
    let trace = corner(cx, &workspace).expect("the pane says so");
    assert!(!trace.1 && !trace.0.is_empty() && trace.0 != json.0, "its own note: {trace:?} and {json:?}");
    assert_eq!(at_work(cx, &workspace), 0);

    // A block that printed JSON has no stack trace to fold: the other command is not given it.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&91).expect("the pane").note = None));
    cx.update(|cx| print(&terminal, "curl -s https://example.test/api", JSON, 9_933_001, cx));
    ask(cx, handle, &workspace, Command::StacktraceLens);
    assert_eq!(corner(cx, &workspace).map(|note| note.0), Some(trace.0));
    assert_eq!(at_work(cx, &workspace), 0);
}

#[gpui_kit::test]
fn the_switch_of_a_lens_hides_its_command_and_only_its_own_and_a_lens_at_work_keeps_the_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    cx.update(|cx| print(&terminal, "curl -s https://example.test/api", JSON, 9_934_001, cx));
    cx.update(|cx| print(&terminal, "node app.js", TRACE, 9_934_101, cx));
    let both = |cx: &mut TestAppContext| (listed(cx, handle, &workspace, Command::JsonLens), listed(cx, handle, &workspace, Command::StacktraceLens));
    assert_eq!(both(cx), (true, true), "both switches are on at the start, as they always were");
    say(cx, &workspace, false, true);
    assert_eq!(both(cx), (false, true), "with the switch of the JSON off its command is not in the palette, and the other stays");
    say(cx, &workspace, true, false);
    assert_eq!(both(cx), (true, false), "and the other way round");
    say(cx, &workspace, true, true);
    assert_eq!(both(cx), (true, true), "on again, both are back");

    // A lens that is at work keeps the way back when its switch goes off, as the door of the lens always did, and then it is gone.
    ask(cx, handle, &workspace, Command::JsonLens);
    assert_eq!(at_work(cx, &workspace), 1);
    say(cx, &workspace, false, true);
    assert!(listed(cx, handle, &workspace, Command::JsonLens), "the formatting is at work, so the command that puts the text back is listed");
    ask(cx, handle, &workspace, Command::JsonLens);
    assert_eq!(at_work(cx, &workspace), 0);
    assert!(!listed(cx, handle, &workspace, Command::JsonLens), "the text is back and the switch is off: nothing is offered");
}

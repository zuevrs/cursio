//! How many bytes the lists of tools that `cursio mcp` serves may hold (I02, C96). On 2026-11-05 a real Claude Code started with `--tools all` took
//! the whole list of 56 tools, 51,765 bytes of `tools/list`, into its first turn with no tool search, and `panes` (19 tools, 20,227 bytes) and
//! `read` (18 tools, 14,423) are the lists that most helpers get. A list is paid for in every turn of every agent that holds it, and an agent that
//! defers an MCP server's tools behind a tool search finds a tool late when the list is long. So each level has a line that its list may not pass; the
//! lines stand a little above what the lists were, so that a few words may be added and a whole tool may not, without somebody saying so.
//! After b855 (one sentence of where a tool works, on every tool that takes `project`) and b860 (the longer words of `agent_list`) the three lists
//! measure 52,875, 20,293 and 15,065 bytes, against the 51,765, 20,227 and 14,423 of 2026-11-05: they are inside the lines, so no line was moved.
//!
//! A NEW Thread is none of these three. The level that the settings start with is `panes`, and `panes` of the window is `cursio mcp` with no words after it, which serves every
//! group (the pane tools, the browser, the project and the tasks, the plugins' tools of a person who has some): 44 tools in 42,105 bytes of `tools/list`, and 4,345 bytes of
//! `instructions` that `initialize` sends once, measured on 2026-11-13 with no plugin. The `--tools panes` of the command line is the pane tools alone, so it is not what a Thread
//! pays for in every request, and until b1412 nothing pinned what it does pay.
//!
//! The count itself is the product's (`mcp::cost::served_by`, since b1413): the Tools page says it to a person as `Cursio adds N tools, about X tokens`, and this test holds the
//! same numbers to their lines.

use super::*;
use crate::mcp::cost::{Served, served_by};

/// What the list of `--tools all` may hold, in the bytes of the JSON of its tools (51,765 when it was measured, 52,875 after b855 and b860; 56 tools).
/// MOVED from 56,000 to 56,500 in r191, on purpose: fix209 (`prompt` is the first turn of `agent_start`, and several helpers are waited for by ONE `pane_wait`) and
/// build150 (`agent_start` takes a `profile`) each stayed inside the old line alone, and together they are 56,191 bytes in 58 tools. The 500 buys those words, which
/// say how an agent that runs the calls of one message one after another (omp) is to hand work to helpers; it is no room for a tool.
/// MOVED from 56,500 to 57,000, on purpose: `helpers` of `agent_start` (one call that starts several Threads at the same time, 424 bytes of its schema and words)
/// made the list 56,656 bytes in 58 tools; the line stands 344 above it, as it stood above the list before.
/// MOVED from 57,000 to 63,100, on purpose: the seven tools that arrange the panes of a window (`pane_split`, `pane_focus`, `pane_zoom`, `pane_move`, `pane_swap`, `pane_resize` and
/// `tab_rename`: the same verbs as `cursio pane` and `cursio tab rename`, for a Manager and its workers) are 6,046 bytes of the JSON of the list, counted from their own texts with the commas
/// between them. The 6,100 is those tools and the 54 over them, which is no room for another tool or a sentence. None of them takes a `machine`: another computer's server does not know the pane
/// an agent runs in, so it would refuse what an agent asks of it there.
/// MOVED from 63,100 to 66,300, on purpose: the three tools with which an agent asks the person for an Automation (`automation_add`, `automation_edit`, `automation_remove`: the same
/// verbs as `cursio automation`, each one a card that the person says yes to) are 3,141 bytes of the JSON of the list, counted from their own texts with the commas between them. The 59
/// over them is no room for another tool or a sentence. None of them takes a `machine`: the card is drawn by a window of this computer. They are pane tools (they ask for a run that
/// Cursio starts, as `agent_start` does now), so `PANES` and `NEW_THREAD` move by the same bytes.
/// MOVED from 66,300 to 66,400, on purpose: the answer of `pane_split` is a document, and its text says where the new pane works (`folder`, `worktree`, `shares_folder`, `why`), 74 bytes
/// more in one pane tool. The 100 buys those words and is no room for another sentence, and `PANES` and `NEW_THREAD` move by the same 100.
/// MOVED from 66,400 to 69,724, on purpose: the six tools for the arranging verbs that came after the first seven (`pane_equalize`, `pane_park`, `pane_float`, `tab_move`, `tab_pin` and `tab_unpin`: the same
/// verbs as `cursio pane` and `cursio tab`, for a Manager and its workers) are 3,324 bytes of the JSON of the list, counted from their own texts with the commas between them (the same count gives the 3,141 of
/// the three Automation tools above). The line moves by exactly those bytes, so the room above the list is what it was: no room for another tool or a sentence. The sizes of the lists themselves were not read by a
/// run when this was done (the tests cannot be built where it was written), so no line was tightened. `pane focus` with a way and `tab reopen` are a person's own commands and have no tool, and none of the six takes
/// a `machine`. They are pane tools, so `PANES` and `NEW_THREAD` move by the same bytes.
/// MOVED from 69,724 to 69,562, DOWN, on purpose: every line above was counted from the texts of the tools that were added, and none was ever read from a run (the 69,724 stood 262 above the list). A run on
/// 2026-12-09 gave 69,462 bytes in 75 tools, and the line stands the 100 above that, which buys a few words and no tool.
/// MOVED from 69,562 to 69,815, on purpose: `anywhere` of `agent_start` (the word that lets the work go to the first Computer that fits of the ones the person allowed) is 253 bytes of the JSON
/// of the list, counted from its own text with its comma. The line moves by exactly those bytes, so the room above the list is what it was; it is a pane tool, so `PANES` and `NEW_THREAD` move by the same 253.
const ALL: usize = 69_815;
/// What the list of `--tools panes` may hold (20,227 when it was measured, 20,293 after b855 and b860; 19 tools, and 36,997 in 38 tools on 2026-12-09).
/// MOVED from 24,000 to 24,500, on purpose, for the same 424 bytes of `helpers`: the list was 23,749 bytes and is 24,173 in 21 tools.
/// MOVED from 24,500 to 30,600, on purpose, for the same seven tools that arrange the panes of a window, 6,046 bytes (all of them are pane tools).
/// MOVED from 30,600 to 33,800, on purpose, for the three tools that ask for an Automation, 3,141 bytes (they are pane tools).
/// MOVED from 33,800 to 33,900, on purpose, for the 74 bytes of the answer of `pane_split` (a pane tool).
/// MOVED from 33,900 to 37,224, on purpose, for the six tools for the later arranging verbs, 3,324 bytes (they are pane tools).
/// MOVED from 37,224 to 37,097, DOWN, on purpose, as `ALL` was: a run on 2026-12-09 gave 36,997 bytes in 38 tools (the 37,224 stood 227 above it), and the line stands the 100 above that.
/// MOVED from 37,097 to 37,350, on purpose, for the 253 bytes of `anywhere` of `agent_start` (a pane tool).
const PANES: usize = 37_350;
/// What the list of `--tools read` may hold (14,423 when it was measured, 15,065 after b855 and b860; 18 tools, and 16,424 in 19 tools on 2026-12-09).
/// MOVED from 17,000 to 16,524, DOWN, on purpose, as `ALL` was: a run on 2026-12-09 gave 16,424 bytes in 19 tools (the 17,000 stood 576 above it), and the line stands the 100 above that.
const READ: usize = 16_524;

/// What the list of the tools that a NEW Thread starts with may hold, in the bytes of the JSON of its tools (42,105 when it was measured, with no plugin; 44 tools). The 395 above
/// buy a few words in a text, not a tool.
/// MOVED from 42,500 to 42,900, on purpose, for the 424 bytes of `helpers` of `agent_start`: the list is 42,529 bytes in 44 tools, and the 371 above it buy a few words, not a tool.
/// MOVED from 42,900 to 49,000, on purpose, for the same seven tools that arrange the panes of a window, 6,046 bytes (a new Thread starts with every group of the usual ones).
/// MOVED from 49,000 to 52,200, on purpose, for the same three tools that ask for an Automation, 3,141 bytes (a new Thread starts with every group of the usual ones).
/// MOVED from 52,200 to 52,300, on purpose, for the 74 bytes of the answer of `pane_split` (a new Thread starts with every group of the usual ones).
/// MOVED from 52,300 to 55,624, on purpose, for the same six tools, 3,324 bytes (a new Thread starts with every group of the usual ones).
/// Read by a run on 2026-12-09: 55,335 bytes in 61 tools, 289 under the line. The line is as it was.
/// MOVED from 55,624 to 55,877, on purpose, for the 253 bytes of `anywhere` of `agent_start` (a new Thread starts with every group of the usual ones).
const NEW_THREAD: usize = 55_877;
/// What `initialize` may hand a client of a NEW Thread as its `instructions`, in bytes (4,345 when it was measured). The 155 above buy a sentence, not a paragraph.
/// MOVED from 4,500 to 4,900, on purpose, for the 316 bytes that tell an agent that a short job is for its own helpers, that a worker started through Cursio is for work that should show in the
/// person's window, outlive the turn or need another agent's strength, and that closing a pane ends the workers it started. Fewer words were tried first: what the text says again that the list of
/// tools already says is two asides of the project paragraph, about 120 bytes, and 305 were over the old line.
/// Read by a run on 2026-12-13: 4,805 bytes, 95 under the line.
const INSTRUCTIONS: usize = 4_900;

/// What a level of `--tools` serves (`served_by` the options that the level words make).
fn served(level: &str) -> Served {
    served_by(&Options::parse(&["--tools".to_string(), level.to_string()]).expect("a level of --tools"))
}

/// The options that the window starts `cursio mcp` with for a NEW Thread: the level that the settings start with (`ToolsSet::default()`) is `panes`, and `panes` is `cursio mcp` and NO
/// words after it (`acp::tools`, where `each_level_is_cursio_mcp_with_the_words_of_that_level_and_none_is_no_server` pins it). That is every group, and it is not the `--tools panes` of
/// this command's own line, whose list is the pane tools alone.
fn new_thread() -> Options {
    assert_eq!(crate::config::ChatTools::of(crate::config::ToolsSet::default()), crate::config::ChatTools::Panes, "a new Thread no longer starts with `panes`: this test follows it");
    Options::parse(&[]).expect("`cursio mcp` with no words")
}

/// The list that `what` names is no bigger than `most`, in the bytes of its tools' JSON, in words that say what the line protects and where it is moved.
fn within_list(what: &str, served: Served, most: usize) {
    let Served { tools, list_bytes: bytes, .. } = served;
    assert!(tools >= 10, "{what} served {tools} tools: the test is not looking at a list");
    assert!(
        bytes <= most,
        "{what} serves {tools} tools in {bytes} bytes, past the {most} that this test allows. The line protects the agents that hold \
         the whole list in every turn (Claude Code did, with no tool search first) and the ones that put the tools behind a tool search and so find \
         them late: a tool or a long text added to the list costs each of them. First make the words of the tools shorter. A line is moved HERE, in \
         `{}` (`ALL`, `PANES`, `READ`, `NEW_THREAD`), on purpose and with a line in the commit that says what the new bytes buy; never to make a red go away.",
        file!()
    );
}

/// The list of `level` is no bigger than `most`.
fn within(level: &str, most: usize) {
    within_list(&format!("`cursio mcp --tools {level}`"), served(level), most);
}

#[test]
fn the_list_of_every_tool_is_not_more_than_69815_bytes() {
    within("all", ALL);
}

#[test]
fn the_list_of_the_pane_tools_is_not_more_than_37350_bytes() {
    within("panes", PANES);
}

#[test]
fn the_list_of_the_tools_that_only_read_is_not_more_than_16524_bytes() {
    within("read", READ);
}

#[test]
fn the_list_that_a_new_thread_starts_with_is_not_more_than_55877_bytes() {
    within_list("`cursio mcp`, as a new Thread starts it,", served_by(&new_thread()), NEW_THREAD);
}

#[test]
fn the_instructions_that_a_new_thread_is_sent_are_not_more_than_4900_bytes() {
    let bytes = served_by(&new_thread()).instructions_bytes;
    assert!(bytes > 500, "the instructions are {bytes} bytes: the test is not looking at them");
    assert!(
        bytes <= INSTRUCTIONS,
        "the instructions of `cursio mcp`, as a new Thread starts it, are {bytes} bytes, past the {INSTRUCTIONS} that this test allows. They are sent to every client at the start of every \
         session, before its first turn, and the client keeps them in every request after: a sentence added to them is paid for as the list of tools is. A line is moved HERE, in \
         `{}` (`INSTRUCTIONS`), on purpose and with a line in the commit that says what the new bytes buy; never to make a red go away.",
        file!()
    );
}

#[test]
fn a_shorter_level_is_never_the_bigger_list() {
    let (every, panes, read) = (served("all"), served("panes"), served("read"));
    assert!(every.tools > panes.tools && every.tools > read.tools, "`all` has the most tools: {every:?} {panes:?} {read:?}");
    assert!(every.list_bytes > panes.list_bytes && every.list_bytes > read.list_bytes, "`all` is the biggest list: {every:?} {panes:?} {read:?}");
}

/// b1413: the Tools page says what a level costs by `ToolsSet::options`, and the Threads of that level are started with the words of `ChatTools::serve`. They are one list, or
/// the page would say the cost of a list that no Thread has, and the budget above would hold a list that the page does not say.
#[test]
fn each_level_of_the_tools_page_is_the_list_that_the_threads_of_that_level_start_with() {
    use crate::config::{ChatTools, ToolsSet};
    for set in [ToolsSet::Panes, ToolsSet::Look, ToolsSet::Screen] {
        let words: Vec<String> = ChatTools::of(set).serve().expect("a level of the page has tools").iter().map(|word| word.to_string()).collect();
        let thread = Options::parse(&words).expect("the words that a Thread starts `cursio mcp` with");
        assert_eq!(served_by(&set.options()), served_by(&thread), "{set:?}: the level of the page and the Threads' list are not one");
    }
}

/// b881: one tool's text may not pass `MOST_ABOUT`, and three stood AT it (`tab_open` 697, `thread_read` 695, `worktree_new` 695), so the next clause that any of them
/// needed failed that pin and the quick mend was to loosen it. A sentence that only explains ONE argument now stands in that argument's own text, where an agent reads
/// it as it fills the argument in, and the three have room for a clause again. `agent_start` alone stands at the line, on purpose (`MOST_ABOUT` says why).
#[test]
fn the_tools_that_stood_at_the_line_have_room_for_a_clause_and_say_what_moved_in_the_argument_it_explains() {
    // About the size of the sentence that a change of a tool's text adds: `Changes nothing.` and a few words more.
    const ROOM: usize = 40;
    let tools = all_tools(&Options::default());
    for (name, arg, moved) in [("tab_open", "focus", "agents_may_focus"), ("thread_read", "tail", "40 at most"), ("worktree_new", "setup", ".cursio/worktree.toml")] {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is a tool"));
        let spare = MOST_ABOUT.saturating_sub(tool.about.len());
        assert!(spare >= ROOM, "{name} is {} bytes: {spare} of the {MOST_ABOUT} to spare, and a clause needs {ROOM}. Move the sentence that explains one argument into that argument's text", tool.about.len());
        let schema = tool.listed();
        let words = schema["inputSchema"]["properties"][arg]["description"].as_str().unwrap_or_default();
        assert!(words.contains(moved), "`{arg}` of {name} does not say `{moved}`, which the tool's text no longer does: {words}");
    }
}

/// b5039: `agent_start` stood at the line (698 of 700) because each of its sentences is held by a test of its own, so any clause that it needed failed the pin of the line, and
/// the quick mend was to loosen the pin. The clause that only said where its answer is read is gone from it (`pane_read`, in the same group of tools, says it: "A helper's answer is
/// read here once `pane_wait` says it is done"), and it has room for a clause as the three tools above have.
#[test]
fn agent_start_has_room_for_a_clause_too() {
    const ROOM: usize = 40;
    let tools = all_tools(&Options::default());
    let tool = tools.iter().find(|tool| tool.name == "agent_start").expect("agent_start is a tool");
    let spare = MOST_ABOUT.saturating_sub(tool.about.len());
    assert!(spare >= ROOM, "agent_start is {} bytes: {spare} of the {MOST_ABOUT} to spare, and a clause needs {ROOM}. Drop a sentence that a pin holds only by habit, and mend the pin to say so", tool.about.len());
}

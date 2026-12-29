//! The lenses of a text (`OutputLens::Json`, `OutputLens::Stacktrace`) as the palette's `Format JSON output` and `Show stack trace` take them: a block has the lens
//! by what it printed, whatever program ran, and the command takes the block under the pointer when that one has the lens, else the last block of the pane that has
//! it, as `Show output as tree` does (`shaped_tests` holds the lenses that the command line names).
//!
//! Each test begins its commands at a time of its own: what is kept of a block's pane is kept by when the block began, for the whole run.

use super::command_lens::pick;
use super::shaped_tests::Pane;
use super::*;

const JSON: &str = "{\"status\":\"error\",\"code\":500,\"details\":{\"retry\":true,\"items\":[1,2,3]}}\n";
const TRACE: &str = "\
TypeError: Cannot read properties of undefined (reading 'id')
    at renderUser (/app/src/user.js:42:13)
    at processTicksAndRejections (node:internal/process/task_queues:95:5)
    at Layer.handle (/app/node_modules/express/lib/router/layer.js:95:5)
";

#[test]
fn what_a_block_printed_and_not_the_program_that_ran_gives_it_the_json_or_the_stack_trace_lens() {
    let mut pane = Pane::new(100, 40);
    pane.run("curl -s https://example.test/api", JSON, 7_100_001, 0);
    pane.run("cat data.json", JSON, 7_100_101, 0);
    pane.run("node app.js", TRACE, 7_100_201, 1);
    pane.run("echo done", "done\n", 7_100_301, 0);
    pane.prompt("");
    assert_eq!(pane.lenses(), vec![Some(OutputLens::Json), Some(OutputLens::Json), Some(OutputLens::Stacktrace), None]);
}

#[test]
fn the_palette_takes_the_block_under_the_pointer_when_it_has_the_json_or_the_trace_and_else_the_last_one_that_has_it() {
    let mut pane = Pane::new(100, 40);
    pane.run("curl -s one", JSON, 7_110_001, 0);
    pane.run("node one.js", TRACE, 7_110_101, 1);
    pane.run("curl -s two", JSON, 7_110_201, 0);
    pane.run("node two.js", TRACE, 7_110_301, 1);
    pane.run("echo done", "done\n", 7_110_401, 0);
    pane.prompt("");
    let found = pane.ticks();
    assert_eq!(found.len(), 5);
    let started = |tick: Option<&Tick>| tick.and_then(|tick| tick.started);
    assert_eq!(started(pick(&found, OutputLens::Json, None)), Some(7_110_201), "the last JSON");
    assert_eq!(started(pick(&found, OutputLens::Stacktrace, None)), Some(7_110_301), "the last stack trace");
    assert_eq!(started(pick(&found, OutputLens::Json, Some(found[0].line))), Some(7_110_001), "the pointer is on the first JSON");
    assert_eq!(started(pick(&found, OutputLens::Stacktrace, Some(found[1].line))), Some(7_110_101), "and on the first stack trace");
    assert_eq!(started(pick(&found, OutputLens::Json, Some(found[1].line))), Some(7_110_201), "on a block that has no JSON: the last JSON");
    assert_eq!(started(pick(&found, OutputLens::Stacktrace, Some(found[4].line))), Some(7_110_301), "on a block that has none at all: the last trace");
    assert_eq!(started(pick(&found[4..], OutputLens::Json, None)), None, "a pane with no such block has none to take");
}

#[test]
fn asked_for_as_text_the_json_is_laid_out_and_the_trace_has_its_runtime_frames_folded() {
    let formatted = apply_lens(JSON.trim(), OutputLens::Json);
    assert!(formatted.contains("  \"status\": \"error\"") && formatted.contains("    \"retry\": true"), "{formatted}");
    let folded = apply_lens(TRACE.trim(), OutputLens::Stacktrace);
    assert!(folded.contains("renderUser (/app/src/user.js:42:13)") && folded.contains("runtime/library frames folded"), "{folded}");
    assert!(!folded.contains("node:internal/process/task_queues"), "{folded}");
}

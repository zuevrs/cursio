//! The audit of the other frames of omp's RPC mode: the events and notifications that omp writes on its own, the requests it makes of the host, the
//! response to a command and what a host writes back. `omp_surface.rs` is the audit of the COMMANDS; this is the same for the rest, held against
//! omp's own published list of frames (`rpc-wire.schema.json`, kept in `src/vendors/fixtures/omp_wire_frames.txt` as one frame a line; nothing was
//! run to get it). The table says, for each frame of the list, whether the bridge names it (`RpcEvent` and `parse_stdout_frame` read it, or a reply
//! of the bridge writes it) and, for each one it does not, what becomes of a line of it. What a test here can say is that the table and the code say
//! the same thing: a frame that the list has and the table lacks, or a variant that is added to `RpcEvent` with no row, fails. It cannot say that a
//! frame is read WELL.
//!
//! The list on disk is the one of omp 19.4.8 (the audit began with 18.6.1's, which had 117 of its 142 frames; the header of the fixture says which 25 came since and in which
//! release). When a newer list is written into the fixture, the canary `every_frame_of_omps_published_list_has_a_row` names each frame that the table has not heard of yet.

use super::omp_surface::{NOT_SPOKEN, SPOKEN};
use crate::acp::omp_rpc::parse_stdout_frame;
use crate::vendors::omp::UNWORDED_EVENTS;
use std::collections::BTreeSet;

/// Omp's published list: `GROUP NAME` a line, `#` for a note. The groups are `command`, `event` (a session event), `notification` (any other frame that
/// omp writes on its own), `host_request` (omp asks the host to do something), `response` and `inbound` (what a host writes besides commands).
const PUBLISHED: &str = include_str!("../../vendors/fixtures/omp_wire_frames.txt");

/// What the bridge does with a frame that it does not name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum How {
    /// The card of omp lists it as an event with no words (`UNWORDED_EVENTS`), so a failed run does not show a line of it.
    Unworded,
    /// Nothing names it. A line that omp writes is read as talk, which the engine keeps (the last eight) and shows only at the end of a run that
    /// went wrong; a frame that a host writes is one that the bridge never writes.
    Left,
}

/// The frames of the list that the bridge names, 52 of 64 that are not commands: 31 of the 33 events, 13 of the 22 notifications, the 4 requests of
/// omp to the host, the response, and 3 of the 4 replies of a host. An event or a notification is named by a variant of `RpcEvent` (or by an arm of
/// `parse_stdout_frame`, which hands the helpers' frames over as they are), a reply by the writer that sends it. A frame goes here with that variant.
const NAMED: [(&str, &str); 52] = [
    ("event", "agent_start"), ("event", "agent_end"), ("event", "turn_start"), ("event", "turn_end"), ("event", "message_start"),
    ("event", "message_update"), ("event", "message_end"), ("event", "tool_execution_start"), ("event", "tool_execution_update"),
    ("event", "tool_execution_end"), ("event", "auto_compaction_start"), ("event", "auto_compaction_end"), ("event", "auto_retry_start"),
    ("event", "auto_retry_end"), ("event", "cache_warming_start"), ("event", "cache_warming_end"), ("event", "retry_fallback_applied"),
    ("event", "retry_fallback_succeeded"), ("event", "model_changed"), ("event", "config_warnings_changed"), ("event", "advisor_yielded"),
    ("event", "ttsr_triggered"), ("event", "todo_reminder"), ("event", "todo_auto_clear"), ("event", "irc_message"), ("event", "notice"),
    ("event", "thinking_level_changed"), ("event", "goal_updated"), ("event", "queue_update"), ("event", "manual_compaction_start"),
    ("event", "manual_compaction_end"),
    ("notification", "ready"), ("notification", "prompt_result"), ("notification", "session_settled"), ("notification", "extension_ui_request"),
    ("notification", "available_commands_update"), ("notification", "subagent_lifecycle"), ("notification", "subagent_progress"),
    ("notification", "subagent_event"), ("notification", "command_output"), ("notification", "session_info_update"), ("notification", "config_update"),
    ("notification", "btw_delta"), ("notification", "btw_record"),
    ("host_request", "host_tool_call"), ("host_request", "host_tool_cancel"), ("host_request", "host_uri_request"), ("host_request", "host_uri_cancel"),
    ("response", "response"),
    ("inbound", "extension_ui_response"), ("inbound", "host_tool_result"), ("inbound", "host_uri_result"),
];

/// The frames of the list that the bridge does not name, 12 of 64, each with what becomes of a line of it and why. Three of them are the ones that a
/// person would notice in the Thread: `rpc_frame_error` (a part of a turn is gone), `extension_error` (an extension failed) and `tool_stream_update`.
const UNNAMED: [(&str, &str, How, &str); 12] = [
    ("event", "tool_stream_update", How::Left,
     "a running tool's streamed update (`toolCallId`, `toolName` and an `update` of no declared shape); the Thread has the tool's partial and final result \
      from `tool_execution_update` and `tool_execution_end`, and what `update` adds is not looked at"),
    ("event", "advisor_cost_changed", How::Unworded,
     "seen on the recorded wire of 18.13.3 (line 9 of `omp-18.13.3-rpc-pong`) and named by the card of omp, so that a failed run does not show it as talk"),
    ("notification", "extension_error", How::Left,
     "an extension of omp failed in one of its handlers (`extensionPath`, `event`, `error`); omp says it in its own words and the Thread says nothing"),
    ("notification", "rpc_frame_error", How::Left,
     "omp dropped an event that was over its frame limit and wrote this in its place (`originalType`, `error`; its own doc: an event could not fit \
      within the transport limits and was dropped); the Thread loses that part of the turn without a word. The way round is protocol 2, which the bridge asks for \
      (`negotiate_protocol`, spoken since b1524): a frame over 1 MiB then comes in pieces (`rpc_chunk`) that the bridge puts together, so this one is left only for a frame \
      over 64 MiB"),
    ("notification", "live_phase", How::Left,
     "a live (voice) session of omp, which only `live_start` begins; the bridge never sends it (`omp_surface.rs`: voice and live sessions, not built)"),
    ("notification", "live_levels", How::Left, "the same: the levels of the microphone and the speaker of a live session"),
    ("notification", "live_transcript", How::Left, "the same: the text of one turn of a live session"),
    ("notification", "live_end", How::Left, "the same: the end of a live session"),
    // The three frames of a dictation of omp's own (omp 18.13.2: `captureId` and, for each, `state` of `starting`, `recording` or `transcribing`, the `text` heard so far, or the end with the
    // whole `text` and an `error` where it failed). The two commands that begin and end one, `dictation_start` and `dictation_stop`, are among the commands that the bridge does not speak.
    ("notification", "dictation_state", How::Left, "the state of a dictation that omp's own microphone began; the bridge never sends `dictation_start` (Cursio has a dictation of its own), so omp has none to report"),
    ("notification", "dictation_transcript", How::Left, "the same: the text heard so far in that dictation"),
    ("notification", "dictation_end", How::Left, "the same: the end of that dictation, with the whole text or an error"),
    ("inbound", "host_tool_update", How::Left,
     "a partial result of a host tool, written back to omp while the tool runs; the host tools of the bridge answer once, with `host_tool_result`"),
];

/// Frames that the decoder names and the published list does not have: the bare `subagent` that `parse_stdout_frame` also takes for a helper's frame, and the `rpc_chunk` that
/// protocol 2 cuts a frame over 1 MiB into (a line of the transport and no frame of its own: the bridge puts the pieces together and reads the frame that they make). The four
/// that stood here for the list of 18.6.1 (the two of a side question and the two of a manual compaction) are frames of the list since it was read again at 19.4.8: they are rows of `NAMED`.
const NEWER: [&str; 2] = ["subagent", "rpc_chunk"];

/// The frames of a list, as `(group, name)`.
fn frames(list: &str) -> Vec<(&str, &str)> {
    list.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).filter_map(|line| line.split_once(' ')).collect()
}

/// Whether the audit has a row for a frame: a command is in the table of `omp_surface.rs`, any other frame is in `NAMED` or `UNNAMED`.
fn has_a_row(group: &str, name: &str) -> bool {
    if group == "command" {
        return SPOKEN.contains(&name) || NOT_SPOKEN.iter().any(|(command, _)| *command == name);
    }
    NAMED.contains(&(group, name)) || UNNAMED.iter().any(|(g, n, ..)| (*g, *n) == (group, name))
}

/// The frames of a list that the audit has no row for, each as `GROUP NAME`.
fn lacking(list: &str) -> Vec<String> {
    frames(list).into_iter().filter(|(group, name)| !has_a_row(group, name)).map(|(group, name)| format!("{group} {name}")).collect()
}

/// The part of `omp_rpc.rs` that is the bridge and not its tests.
fn bridge() -> &'static str {
    let source = crate::testkit::tree::read("core/src/acp/omp_rpc.rs");
    source.split("\n#[cfg(test)]").next().expect("split gives a first part")
}

/// The `type` of every frame that the decoder names: the rename of each variant of `RpcEvent` (at the variant's own indentation, a field's is deeper)
/// and each name that an arm of `parse_stdout_frame_within` (what `parse_stdout_frame` is, for a line) sends somewhere of its own.
fn read_by_the_decoder() -> BTreeSet<String> {
    let source = bridge();
    let start = source.find("pub enum RpcEvent {").expect("RpcEvent is in omp_rpc.rs");
    let events = &source[start..];
    let events = &events[..events.find("\npub struct RpcResponseFrame").expect("RpcResponseFrame follows RpcEvent")];
    let mut names: BTreeSet<String> = events
        .lines()
        .filter_map(|line| line.strip_prefix("    #[serde(rename = \""))
        .filter_map(|rest| rest.split_once('"'))
        .map(|(name, _)| name.to_string())
        .collect();
    let start = source.find("fn parse_stdout_frame_within(").expect("parse_stdout_frame_within is in omp_rpc.rs");
    let parse = &source[start..];
    let parse = &parse[..parse.find("\n}\n").expect("the function ends")];
    for line in parse.lines().filter(|line| line.contains("=>")) {
        let arms = line.split("=>").next().unwrap_or("");
        names.extend(arms.split('"').skip(1).step_by(2).map(str::to_string));
    }
    names
}

/// The `type` of every frame that the bridge writes back to omp besides commands: the `kind` of its replies.
fn written_by_the_bridge() -> BTreeSet<String> {
    bridge().lines().filter_map(|line| line.split_once("kind: \"")).filter_map(|(_, rest)| rest.split_once('"')).map(|(name, _)| name.to_string()).collect()
}

#[test]
fn every_frame_of_omps_published_list_has_a_row() {
    let missing = lacking(PUBLISHED);
    assert!(
        missing.is_empty(),
        "omp's published list has frames that the audit has no row for: {missing:?}. Say what the bridge does with each (a command in `omp_surface.rs`, \
         any other frame in `NAMED` or `UNNAMED` above), and the counts of the audit follow"
    );
}

#[test]
fn the_canary_names_a_frame_that_a_newer_list_has_and_the_table_lacks() {
    let newer = "# a newer list\ncommand prompt\nevent tool_stream_update\nevent a_frame_of_a_newer_omp\ncommand a_command_of_a_newer_omp\nnotification rpc_frame_error\n";
    assert_eq!(lacking(newer), ["event a_frame_of_a_newer_omp", "command a_command_of_a_newer_omp"]);
    assert_eq!(lacking("event notice\nevent tool_stream_update\n"), Vec::<String>::new(), "a frame that has a row is not named, said or not");
}

#[test]
fn the_list_holds_the_frames_the_audit_counts() {
    let list = frames(PUBLISHED);
    let count = |group: &str| list.iter().filter(|(g, _)| *g == group).count();
    assert_eq!(
        [count("command"), count("event"), count("notification"), count("host_request"), count("response"), count("inbound")],
        [78, 33, 22, 4, 1, 4],
        "the published list of omp 19.4.8 (18.6.1 had 60, 31, 17, 4, 1, 4): 78 commands, 33 session events, 22 other frames that omp writes, 4 requests to the host, the response, \
         and 4 frames that a host writes besides commands"
    );
    assert_eq!(list.len(), 142);
    let unique: BTreeSet<&(&str, &str)> = list.iter().collect();
    assert_eq!(unique.len(), list.len(), "no frame is listed twice");
    assert_eq!(NAMED.len() + UNNAMED.len(), 64, "every frame of the list that is no command has one row, and the table says 64");
    let commands: Vec<&str> = list.iter().filter(|(group, _)| *group == "command").map(|(_, name)| *name).collect();
    let spoken = commands.iter().filter(|name| SPOKEN.contains(name)).count();
    let not_spoken = commands.iter().filter(|name| NOT_SPOKEN.iter().any(|(command, _)| command == *name)).count();
    // MENDED to the new fact: `get_subagent_messages` (a helper's Transcript chip reads its file), `set_event_filter` (the bridge asks for the
    // increment of an update at ready), and `login` and `get_login_providers` (the window of `/login`) are all spoken now, so 44 and 16 were 40 and 20. b1524 made `negotiate_protocol`
    // and `get_messages_page` spoken: 46 and 14 of the 60 of omp 18.6.1. The list of 19.4.8 has the 17 commands that came after it, among them the nine that the bridge speaks (`btw`,
    // `logout`, `navigate_tree` and so on) and `clear_context` of 19.3.0, which it does not: 55 and 23, which are the two tables of `omp_surface.rs` whole.
    assert_eq!((spoken, not_spoken), (55, 23), "the 78 commands of the list are 55 that the bridge speaks and 23 that it does not (`omp_surface.rs`)");
}

#[test]
fn a_row_is_a_frame_of_the_list_and_is_in_it_once() {
    let list: BTreeSet<(&str, &str)> = frames(PUBLISHED).into_iter().collect();
    let rows: Vec<(&str, &str)> = NAMED.iter().copied().chain(UNNAMED.iter().map(|(group, name, ..)| (*group, *name))).collect();
    let once: BTreeSet<(&str, &str)> = rows.iter().copied().collect();
    assert_eq!(once.len(), rows.len(), "a frame has one row");
    assert_eq!(once, list.iter().copied().filter(|(group, _)| *group != "command").collect::<BTreeSet<_>>(), "the rows are the frames of the list, no more");
    assert!(UNNAMED.iter().all(|(_, _, _, why)| !why.trim().is_empty()), "each frame that is not named says what becomes of it and why");
}

#[test]
fn the_rows_say_what_the_decoder_does_with_each_frame() {
    let read = read_by_the_decoder();
    let written = written_by_the_bridge();
    for (group, name) in NAMED {
        let seen = if group == "inbound" { &written } else { &read };
        assert!(seen.contains(name), "`{name}` is a row of the frames that the bridge names, and omp_rpc.rs does not name it");
    }
    for (group, name, _, _) in UNNAMED {
        if group == "inbound" {
            assert!(!written.contains(name), "`{name}` is written by the bridge now: it has a row among the named frames");
        } else {
            assert!(!read.contains(name), "`{name}` is read by the decoder now: it has a row among the named frames");
            assert!(parse_stdout_frame(&format!(r#"{{"type":"{name}"}}"#)).is_none(), "a line of `{name}` is read as a frame now");
        }
    }
    // The other way: a frame that the decoder names has a row, here or among the newer ones, so a variant that is added with no row fails.
    let rows: BTreeSet<&str> = NAMED.iter().map(|(_, name)| *name).chain(NEWER).collect();
    let no_row: Vec<&String> = read.iter().filter(|name| !rows.contains(name.as_str())).collect();
    assert!(no_row.is_empty(), "the decoder names frames that the audit has no row for: {no_row:?}");
    let list: BTreeSet<&str> = frames(PUBLISHED).into_iter().map(|(_, name)| name).collect();
    for name in NEWER {
        assert!(!list.contains(name), "`{name}` is in the published list now: it belongs among the named frames");
        assert!(read.contains(name), "`{name}` is no longer read by the decoder");
    }
}

#[test]
fn the_cards_list_of_events_with_no_words_is_the_rows_that_say_so() {
    let rows: BTreeSet<&str> = UNNAMED.iter().filter(|(_, _, how, _)| *how == How::Unworded).map(|(_, name, ..)| *name).collect();
    let card: BTreeSet<&str> = UNWORDED_EVENTS.iter().copied().collect();
    assert_eq!(rows, card, "the card of omp and this table name the same events as having no words (`omp_unworded_events.rs` ties the card to the recorded wire)");
}

#[test]
fn the_header_of_the_bridge_says_the_numbers_of_this_audit() {
    let source = crate::testkit::tree::read("core/src/acp/omp_rpc.rs");
    let header: String = source.lines().take_while(|line| line.starts_with("//!")).collect::<Vec<_>>().join("\n");
    for part in ["142 frame types", "35 of them", "core/src/acp/tests/omp_frames.rs"] {
        assert!(header.contains(part), "the header of omp_rpc.rs says `{part}`");
    }
}

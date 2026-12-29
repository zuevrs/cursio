//! A server that cannot read a request hangs up on it, and an update leaves the server and its panes running, so a window meets the server of the build
//! before it. A request that came after the first release is sent only once the welcome allows it: a flag (`Request::is_plugin`, `needs_manager`,
//! `needs_park`) or a word of `Welcome::reads` (`Request::needs_read`, `wire::reads()`). This puts every kind of request against those gates, so a request
//! that is added with none of them fails here, by its name.

use super::*;
use std::collections::BTreeMap;

/// The requests of the first release: every server that a window can meet reads them, so they wait at no gate. The list is closed, a new request is never added.
const FIRST: &[&str] = &[
    "Hello", "Spawn", "Launch", "Read", "Rename", "Say", "Keys", "Attach", "Detach", "Resize", "Close", "Palette", "List", "Status", "Shutdown", "Outside",
    "RunSchedule", "Runs", "ReadRuns", "Explain", "CloseSubtree", "OpenTab", "ShowTab", "ReplacePane",
];

/// The gate a request waits at in this build: a flag of the welcome, a word of its `reads`, or `none`.
fn gate_of(request: &Request) -> &'static str {
    if request.is_plugin() {
        "plugins"
    } else if request.needs_manager() {
        "manager"
    } else if request.needs_park() {
        "park"
    } else {
        request.needs_read().unwrap_or("none")
    }
}

/// A request of each kind that came after the first release, with the gate it must wait at. The words are spelled out and not taken from the constants: a server that is
/// out already says them, so changing one breaks it. `Ran` waits at none on purpose: only `cursio hook` sends it, and a hook does not mind being refused. So does
/// `TurnRelease` (b1508): a window sends it only for a hold that the server told it (`Reply::TurnHold`), so a server that cannot read it never has one to release.
fn later() -> Vec<(Request, &'static str)> {
    let mut later: Vec<_> = tests::plugin_requests().into_iter().map(|request| (request, "plugins")).collect();
    later.extend([
        (Request::Manager { pane: 1, on: true }, "manager"),
        (Request::Feed { pane: 1 }, "manager"),
        (Request::Adopt { pane: 1, parent: 2 }, "manager"),
        (Request::Park { pane: 1, on: true }, "park"),
        (Request::Float { pane: 1, on: true }, "float"),
        (Request::Restart { pane: 1 }, "restart"),
        (Request::Notify { text: "t".into(), title: None, pane: None }, "notify"),
        (Request::WakeMode { pane: 1, mode: WakeMode::default() }, "wake_mode"),
        (Request::Ran { pane: 1, level: None }, "none"),
        (Request::TurnRelease { pane: 1 }, "none"),
        // b3716: a window says it is away only to a server that said `away`, and by saying it once says that it reads `Reply::Attached`.
        (Request::Away { away: true }, "away"),
        // b1704: `cursio read PANE --at 10m` asks a server that said `read_at`, which is the one that keeps a tape.
        (Request::ReadAt { pane: 1, ago_ms: 600_000 }, "read_at"),
        // b2778: `cursio workflow` and the window that says `Watch` send it only to a server that said `workflow`, which an older one would hang up on.
        (Request::Workflow { verb: WorkflowVerb::Watch, pane: None }, "workflow"),
        // b1703: the bar under an agent's pane that goes back asks the same server for the reach of the tape and for a time as a picture.
        (Request::TapeAt { pane: 1, ago_ms: Some(60_000) }, "tape_at"),
        // `cursio events` listens only to a server that said `events`, which an older one would hang up on.
        (Request::Events { panes: Vec::new(), kinds: Vec::new() }, "events"),
        // Panes arranged from a command line (`cursio pane split`, `cursio tab rename`): the ask, the window's word that it can carry the work out and its answer all wait at the one word `arrange`.
        (Request::Arrange { what: Arrange::Focus { pane: 1 }, from: None, agent: false }, "arrange"),
        (Request::Arranges, "arrange"),
        (Request::ArrangeDone { ticket: 1, outcome: Outcome::Absent }, "arrange"),
        // A window says that it also carries out the verbs that came after the first seven (`cursio pane park`, `cursio tab pin` ...) at the word that those verbs wait at, so that a server offers them only to a window that said it.
        (Request::ArrangesMore, "arrange_more"),
        // A closed tab keeps its programs alive for a while: a window asks it only of a server that said `keep`, which an older one would hang up on.
        (Request::Keep { pane: 1, secs: 600 }, "keep"),
        // An agent's ask for an Automation (`cursio automation add|edit|remove`): the server puts it to the person as a card, and one that cannot read it hangs up.
        (Request::Automation { what: Automation::Remove { name: "nightly".into() }, from: None, agent: false }, "automation"),
        // A command line that wants a start held while every place for helpers is taken says so only to a server that said `queued`, which an older one would hang up on.
        (Request::Queues { patience_secs: 60 }, "queued"),
        // A window that wants its own starts held while every place for helpers is taken says so only to a server that said `queued_apart`, which an older one would hang up on.
        (Request::QueuesApart { patience_secs: 60 }, "queued_apart"),
        // A window that asks a server of another build to turn into its own (`Upgrade`) and one that wants to hear how the turn goes (`UpgradeNews`) ask only a server that said `upgrade`, which an older one would hang up on.
        (Request::UpgradeNews, "upgrade"),
        (Request::Upgrade { binary: "/Applications/Cursio.app/Contents/MacOS/cursio".into() }, "upgrade"),
        // A command that holds typed words, or the keys of an answer, to the status that the agent had (`cursio send --said`, `cursio answer --said`) sends them only to a server that said `input_if`, which an older one would hang up on.
        (Request::SayIf { pane: 1, text: "yes".into(), enter: true, said: 1, from: None, force: false, intent: None }, "input_if"),
        (Request::KeysIf { pane: 1, keys: vec!["1".into()], said: 1, from: None, force: false, intent: None }, "input_if"),
        // The same two with an intent that the server is to carry them out once for (`cursio send --intent`, `cursio answer --intent`): a server that says only `input_if` reads the request and drops the intent, so they wait at a word of their own.
        (Request::SayIf { pane: 1, text: "yes".into(), enter: true, said: 1, from: None, force: false, intent: Some(7) }, "input_once"),
        (Request::KeysIf { pane: 1, keys: vec!["1".into()], said: 1, from: None, force: false, intent: Some(7) }, "input_once"),
    ]);
    later
}

/// The name of a request's kind as it is on the wire: the one key of its object, or the whole string of a kind with no fields.
fn kind_of(request: &Request) -> String {
    match serde_json::to_value(request).unwrap() {
        serde_json::Value::String(kind) => kind,
        serde_json::Value::Object(object) => object.keys().next().cloned().unwrap(),
        other => panic!("a request that is written as {other}"),
    }
}

/// Every kind of request: what serde says of a kind it does not know lists the kinds that it does.
fn kinds() -> Vec<String> {
    let said = serde_json::from_str::<Request>("\"NoSuchRequest\"").unwrap_err().to_string();
    let kinds: Vec<String> = said.split('`').skip(3).step_by(2).map(str::to_string).collect();
    assert!(kinds.len() >= FIRST.len(), "the kinds of request were not read out of serde's message: {said}");
    kinds
}

#[test]
fn a_request_of_no_gate_that_the_first_release_did_not_read_fails_by_its_name() {
    let gated: BTreeMap<String, &str> = later().iter().map(|(request, gate)| (kind_of(request), *gate)).collect();
    let known = kinds();
    for kind in &known {
        let first = FIRST.contains(&kind.as_str());
        assert!(first || gated.contains_key(kind), "`Request::{kind}` waits at no gate: give it a flag or a word in the welcome (`needs_read`, `wire::reads()`) and list it in `later()`, or, if every server reads it, in `FIRST`");
        assert!(!(first && gated.contains_key(kind)), "`Request::{kind}` is listed as read by the first release and as waiting at a gate");
    }
    for kind in gated.keys().map(String::as_str).chain(FIRST.iter().copied()) {
        assert!(known.iter().any(|known| known == kind), "`{kind}` is listed but is no request");
    }
}

#[test]
fn each_request_waits_at_its_listed_gate_and_the_welcome_says_each_word_and_no_other() {
    for (request, gate) in later() {
        assert_eq!(gate_of(&request), gate, "`Request::{}` waits at another gate than the one listed for it", kind_of(&request));
    }
    let mut words: Vec<&str> = later().into_iter().map(|(_, gate)| gate).filter(|gate| !["plugins", "manager", "park", "none"].contains(gate)).collect();
    // `PluginRemove` is a plugin request, listed above at `plugins`, that ALSO asks for a word of its own (`needs_read`), so the welcome says `plugin_remove` too:
    // a request can wait at a flag and at a word. Spelled out as the others are (a server that is out says it already); `plugin_cmd_remove_tests.rs` pins the request's word.
    words.push("plugin_remove");
    // `PluginPrompts` and `PluginPromptAnswer` (b2918, the questions that plugins ask) are the same: plugin requests, listed above at `plugins`, that also ask for a word of their own, `plugin_prompts`. The list
    // of words that a server says was a pin of the words that the table above gives; a new request that asks for a word as well as a flag adds its word here, as `plugin_remove` did.
    words.push("plugin_prompts");
    // Mended to the NEW fact: `events_more` is a word of the welcome that no kind of request waits at by itself. `Events` waits at `events`, and the kinds that came after the first seven (`EventKind::MORE`) are told
    // only by a server that also says `events_more`. (`arrange_more` is waited at by `ArrangesMore`, which `later()` lists, so it needs no line here.) The words themselves are pinned in `arrange_more_tests.rs`.
    words.push("events_more");
    // `upgrade` is a word that only the server of a Unix says: one of a Windows cannot put another program over itself, so its welcome never has the word, though the two requests that wait at it are there.
    #[cfg(not(unix))]
    words.retain(|word| *word != "upgrade");
    words.sort_unstable();
    // Mended to the NEW fact: three requests (`Arrange`, `Arranges`, `ArrangeDone`) wait at the one word `arrange`, so a word may be listed more than once above; the welcome says it once.
    words.dedup();
    let mut said = reads();
    said.sort_unstable();
    assert_eq!(said, words, "`wire::reads()` is what a server says in its welcome: one word for each request that asks for one, and no other");
    let none: Vec<String> = later().iter().filter(|(_, gate)| *gate == "none").map(|(request, _)| kind_of(request)).collect();
    assert_eq!(none, ["Ran", "TurnRelease"], "only `Ran` and `TurnRelease` wait at no gate, each for a reason that is written over `later()`");
}

//! The first phrase that is said after the person said Go to lend a window to a Thread, over the real loop of the server of the agent's tools (`mcp::Server`, read through the pipes of a stand-in client)
//! and an ordinary window that is lent under a yes (`Stand::lent`). The agent is not ready for words while the window is lent and its client was not offered the tool under that very yes: the phrase is kept
//! as words that did not go, nothing sends it by itself, and the client's own list, which the server tells the window, is what lets the person send it. A Stop or another Go ends what was told, and a window
//! that is not lent holds nothing. Run with no client of a real agent and no clock but the test's own.

use super::super::*;
use super::fixtures::*;
use super::next_phrase::waiting;
use crate::mcp::window::{Lent as _, Under};
use crate::mcp::{Options, Server};
use crate::screen::attended_host::station::tool_awaited;
use crate::testkit::mcp_stand::{Agent as Client, Quiet, Stand};
use crate::vendors::ToolsDoor;
use serde_json::json;
use std::sync::Arc;

/// What `waiting` has said in full.
const PHRASE: &str = "Open the settings.";
/// The names of two yes of the person's, as the window's process gives them.
const FIRST: &str = "0123456789abcdef";
const SECOND: &str = "fedcba9876543210";

/// A stand-in client of a server of the agent's tools over `stand`, which has said that it is ready for requests.
fn client_of(stand: &Arc<Stand>) -> Client {
    let client = Client::start(Server::new(&Options { attended: true, ..Options::default() }, Box::new(Quiet)).with_window(Some(stand.window())));
    client.asks(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    client.says(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    client
}

/// The server reads and answers its requests in order, so that once it has answered this one it has done all that it does after the answer to the one before it: the window was told of a list that was
/// written. `id` is the request's own, and is not used twice.
fn settled(client: &Client, id: u32) {
    client.asks(&json!({ "jsonrpc": "2.0", "id": id, "method": "ping" }));
}

/// What the window tells the conversation at a look of the Thread of an agent that starts its tool servers (`ToolsDoor::Stdio`): ready for words unless the window is lent and the client was not told, by
/// the server, that it listed the tool under the yes that the window is lent under now (`ChatView::voice_facts_for`, with the window's own note in place of the station's).
fn looks(stand: &Stand) -> Input {
    let lent = stand.is_lent();
    let offered = match stand.lent_under() {
        Under::Named(now) => stand.listed().contains(&now),
        _ => false,
    };
    let awaited = tool_awaited(ToolsDoor::Stdio, lent, offered);
    Input::Look(Look { binding: Some(binding(Agent::Claude)), facts: Facts { ready: !awaited, awaits_tool: awaited, ..Facts::open() } })
}

/// Whether a look says that the agent is ready for words.
fn is_ready(look: Input) -> bool {
    matches!(look, Input::Look(Look { facts: Facts { ready: true, .. }, .. }))
}

#[test]
fn the_first_phrase_after_go_and_a_client_that_has_not_refreshed_yet() {
    // The window is not lent, and the client of the agent has no tool: it asked for its list and was given none.
    let stand = Stand::lent();
    stand.lend(false);
    let client = client_of(&stand);
    let client_has_tool = client.lists(2);
    assert!(!client_has_tool, "no window is lent: the client has no tool");
    assert!(stand.listed().is_empty(), "and nothing was told to the window");

    // The person says Go while the phrase waits to go: the window is lent under a yes, as the window's process names it, and the client has not asked for its list since.
    let (mut b, _, _) = waiting();
    stand.is_lent_under(Under::Named(FIRST.into()));
    stand.lend(true);
    b.at(1700, looks(&stand));
    let fx = b.at(4000, Input::Tick);
    let sent = fx.iter().filter(|effect| matches!(effect, Effect::Submit { text, .. } if text == PHRASE)).count();
    assert_eq!(b.snap(4000).kept, Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::NotReady) }), "the first phrase after Go is kept as words that did not go");
    assert!(stand.listed().is_empty(), "nothing was told: the list that the server could give is no word of the client's, and no time went by");
    let fx = b.at(5000, Input::Resend);
    assert!(b.submitted().is_empty(), "a press before the client has the tool sends nothing: {fx:?}");

    // The client asks for its list, and is given the tool: the server tells the window the yes that the list was of, once, and the person's press sends the words once.
    let refreshed = client.lists(3);
    settled(&client, 93);
    assert!(refreshed, "the client was given the tool");
    assert!(client_has_tool || sent == 0, "the phrase went before the client had the tool: submissions={sent}, and after the client's own list the tool is there={refreshed}");
    assert_eq!(stand.listed(), [FIRST], "told once, under the yes that the window is lent under");
    b.at(6000, looks(&stand));
    let fx = b.at(6100, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(6200, Input::Resend).is_empty(), "a second press sends nothing");
    assert_eq!(b.submitted().len(), 1, "once, by the person's press, and not by a retry");
    client.ends();
}

#[test]
fn a_stop_or_another_go_ends_what_was_told_and_a_window_that_is_not_lent_holds_nothing() {
    let stand = Stand::lent();
    stand.is_lent_under(Under::Named(FIRST.into()));
    let client = client_of(&stand);
    assert!(!is_ready(looks(&stand)), "lent, and the client has not listed the tool yet");
    assert!(client.lists(2));
    settled(&client, 92);
    assert_eq!(stand.listed(), [FIRST]);
    assert!(is_ready(looks(&stand)), "the client was offered the tool under the yes that the window is lent under");

    // The person stops: nothing is lent, and what is said goes as it always did.
    stand.lend(false);
    assert!(is_ready(looks(&stand)), "a window that is not lent holds nothing");

    // The person says Go again, and the window is lent under another yes: what was told of the first says nothing of this one, until the client lists the tool again under it.
    stand.is_lent_under(Under::Named(SECOND.into()));
    stand.lend(true);
    assert!(!is_ready(looks(&stand)), "the client was not offered the tool under the second yes");
    assert!(client.lists(3));
    settled(&client, 93);
    assert_eq!(stand.listed(), [FIRST, SECOND]);
    assert!(is_ready(looks(&stand)));
    client.ends();
}

#[test]
fn a_window_whose_process_names_no_yes_is_told_nothing_of_a_list() {
    let stand = Stand::lent();
    let client = client_of(&stand);
    assert!(client.lists(2), "the tool is listed");
    stand.is_lent_under(Under::Unknown);
    assert!(client.lists(3), "the tool is listed");
    settled(&client, 94);
    assert!(stand.listed().is_empty(), "a yes that is not named is not told of: nothing is offered under it");
    client.ends();
}

#[test]
fn a_live_tool_server_is_waited_for_and_only_while_the_window_is_lent_and_the_tool_was_not_offered() {
    assert!(tool_awaited(ToolsDoor::Stdio, true, false), "lent, and the client was not offered the tool");
    assert!(!tool_awaited(ToolsDoor::Stdio, true, true), "offered");
    assert!(!tool_awaited(ToolsDoor::Stdio, false, false), "not lent: nothing is waited for, as after a Stop");
    // HTTP now confirms the write of the list under the active grant, just as stdio does.
    assert!(tool_awaited(ToolsDoor::Http, true, false));
    assert!(!tool_awaited(ToolsDoor::Http, false, false));
    assert!(!tool_awaited(ToolsDoor::File, true, false));
    assert_eq!(crate::vendors::by_key("claude").map(|agent| agent.spec().tools_door), Some(ToolsDoor::Stdio));
    assert_eq!(crate::vendors::by_key("codex").map(|agent| agent.spec().tools_door), Some(ToolsDoor::Http));
}

#[test]
fn the_codex_http_turn_does_not_send_on_an_old_list_or_after_a_grant_change() {
    let stand = Stand::lent();
    stand.lend(false);
    let list = crate::testkit::mcp_stand::listing_probe(&stand);
    assert!(!list());
    let mut b = Bench::with(Agent::Codex, hands_free_config());
    b.at(0, Input::Listen);
    let id = b.id();
    let look = || {
        let offered = match stand.lent_under() {
            Under::Named(now) => stand.listed().contains(&now),
            _ => false,
        };
        let held = tool_awaited(ToolsDoor::Http, stand.is_lent(), offered);
        Input::Look(Look { binding: Some(binding(Agent::Codex)), facts: Facts { ready: !held, awaits_tool: held, ..Facts::open() } })
    };
    stand.is_lent_under(Under::Named(FIRST.into()));
    stand.lend(true);
    b.at(450, look());
    b.at(500, words(id, "open the settings"));
    b.at(1500, said(id, PHRASE));
    b.at(1600, look());
    b.at(4100, Input::Tick);
    let early = b.submitted().len();
    stand.lend(false);
    b.at(4200, look());
    stand.is_lent_under(Under::Named(SECOND.into()));
    stand.lend(true);
    assert!(list());
    assert!(stand.listed().contains(&SECOND.to_string()));
    b.at(4300, look());
    b.at(7500, Input::Tick);
    assert_eq!((early, b.submitted().len()), (0, 0), "delayed HTTP refresh followed by grant replacement");
    b.at(7600, Input::Resend);
    b.at(7700, Input::Resend);
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn stopping_before_the_final_transcript_keeps_the_phrase_for_an_explicit_resend() {
    let mut b = Bench::with(Agent::Codex, hands_free_config());
    b.at(0, Input::Listen);
    let id = b.id();
    let look = |held: bool| Input::Look(Look {
        binding: Some(binding(Agent::Codex)),
        facts: Facts { ready: !held, awaits_tool: held, ..Facts::open() },
    });
    b.at(450, look(true));
    b.at(500, words(id, "open the settings"));
    b.at(800, look(false));
    b.at(1500, said(id, PHRASE));
    b.at(4100, Input::Tick);
    assert!(b.submitted().is_empty(), "the window was taken back during the phrase");
    assert_eq!(b.snap(4100).kept.map(|kept| kept.text), Some(PHRASE.into()));
    b.at(4200, Input::Resend);
    b.at(4300, Input::Resend);
    assert_eq!(b.submitted().len(), 1);
}

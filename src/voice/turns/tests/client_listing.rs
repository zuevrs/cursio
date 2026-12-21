//! The first phrase that is said after the person said Go to lend a window to a Thread, over the real loop of the server of the agent's tools (`mcp::Server`, read through the pipes of a stand-in client),
//! the real door of an agent whose tools come by an address (`mcp_http::listing_probe`), and an ordinary window that is lent under a yes (`Stand::lent`). The agent is not ready for words while the window is
//! lent and its client was not offered the tool under that very yes: the phrase is kept as words that did not go, and the client's own list, which the server tells the window, is what lets it go. Inside
//! the Go that the words were said in it goes by itself, once, with no press; a Stop, another Go, another Thread or a pause of the call end that, and the words then wait for the person's press. A window that
//! is not lent holds nothing. Run with no client of a real agent and no clock but the test's own.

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
    // The yes that the window is lent under is told at every look, as the window tells it (`Facts::lent_under`): it is none where nothing is lent.
    let lent_under = match stand.lent_under() {
        Under::Named(now) if lent => Some(now),
        _ => None,
    };
    let offered = lent_under.as_ref().is_some_and(|now| stand.listed().contains(now));
    let awaited = tool_awaited(ToolsDoor::Stdio, lent, offered);
    Input::Look(Look { binding: Some(binding(Agent::Claude)), facts: Facts { ready: !awaited, awaits_tool: awaited, lent_under, ..Facts::open() } })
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
    // MENDED TO THE NEW FACT: this pin said that the person's press sends the words after the list. The words were said inside the Go that the list is of, so the next look sends them, once, with no
    // press; the press that is left has nothing to send.
    let fx = b.at(6000, looks(&stand));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(6100, Input::Resend).is_empty(), "nothing is left for a press to send");
    assert!(b.at(6200, looks(&stand)).is_empty(), "and no later look sends it a second time");
    assert_eq!(b.submitted().len(), 1, "once, by the look that found the client offered, and not by a retry");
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

// An agent whose tools come by an address (`ToolsDoor::Http`, Codex): the real door that the window lends its tool through, asked for its list by a stand-in client late and when the test says
// (`listing_probe`), under a window that the person lends and takes back (`Stand`). The call is hands-free, and the first phrase is said at once after the Go.

/// The look of the Thread of Codex as the window tells it at the stand's present (`ChatView::voice_facts_for`): ready for words unless the window is lent and its client was not offered the tool under
/// the yes that it is lent under now, and that yes, which is none where nothing is lent.
fn http_look(stand: &Stand) -> Input {
    let lent = stand.is_lent();
    let lent_under = match stand.lent_under() {
        Under::Named(now) if lent => Some(now),
        _ => None,
    };
    let offered = lent_under.as_ref().is_some_and(|now| stand.listed().contains(now));
    let held = tool_awaited(ToolsDoor::Http, lent, offered);
    Input::Look(Look { binding: Some(binding(Agent::Codex)), facts: Facts { ready: !held, awaits_tool: held, lent_under, ..Facts::open() } })
}

/// A hands-free call with Codex over a window that is not lent yet, the stand-in for the client of Codex, which has asked for its list and was given no tool, and the talk that the call listens with.
/// `list` is a list that the client asks for: it says whether the tool was in it, and by then the server has told the window the yes that it listed it under.
fn codex_call() -> (Arc<Stand>, impl Fn() -> bool, Bench, CaptureId) {
    let stand = Stand::lent();
    stand.lend(false);
    let list = crate::testkit::mcp_stand::listing_probe(&stand);
    assert!(!list(), "no window is lent: the client has no tool");
    let mut b = Bench::with(Agent::Codex, hands_free_config());
    b.at(0, Input::Listen);
    let id = b.id();
    (stand, list, b, id)
}

/// The person says Go (the window is lent under the yes `under`) and says a phrase at once, and the client has not asked for its list since: the phrase is held as words that did not go, with the
/// reason that the strip says, and nothing went.
fn go_and_say_at_once(stand: &Stand, b: &mut Bench, id: CaptureId, under: &str) {
    stand.is_lent_under(Under::Named(under.into()));
    stand.lend(true);
    b.at(450, http_look(stand));
    b.at(500, words(id, "open the settings"));
    b.at(1500, said(id, PHRASE));
    b.at(1600, http_look(stand));
    b.at(4100, Input::Tick);
    assert!(b.submitted().is_empty(), "the client has not the tool: nothing went");
    assert_eq!(b.snap(4100).kept, Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::NotReady) }), "held, as words that did not go");
}

#[test]
fn the_first_phrase_after_go_goes_once_by_itself_when_the_http_client_lists_the_tool_late() {
    let (stand, list, mut b, id) = codex_call();
    go_and_say_at_once(&stand, &mut b, id, FIRST);
    // A press before the client's list is refused for the same reason, and the words still go by themselves when it comes: the Go that they were said inside is not over.
    b.at(4200, Input::Resend);
    assert!(b.submitted().is_empty(), "a press before the client has the tool sends nothing");
    // The client's own list comes late and is written to it under the yes of the Go: the next look finds the agent ready under that yes, and the phrase goes, once, with no press.
    assert!(list());
    assert_eq!(stand.listed(), [FIRST], "told once, under the yes that the window is lent under");
    let fx = b.at(4300, http_look(&stand));
    let [Effect::Submit { turn, text }] = &fx[..] else { panic!("the phrase went by itself, once: {fx:?}") };
    assert_eq!(text, PHRASE);
    let turn = *turn;
    let shown = b.snap(4300);
    assert_eq!((shown.kept, shown.armed), (None, true), "the words went, and the call listens again after the answer, as it was before the phrase was held");
    // Not twice: a second list, later looks, and a press that has nothing to send.
    assert!(list());
    assert!(b.at(4310, http_look(&stand)).is_empty() && b.at(4320, http_look(&stand)).is_empty());
    assert!(b.at(4330, Input::Resend).is_empty());
    assert_eq!(b.submitted().len(), 1, "once, with no press and no retry");
    // The Thread takes it and answers, and the answer is voiced once, as the answer to any phrase of the call is.
    b.at(4400, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(4500, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = b.at(6000, Input::Saw(Seen::Replied { turn, text: "The settings are open.".into() }));
    let voiced = fx.iter().filter(|effect| matches!(effect, Effect::Speak { text, .. } if text == "The settings are open.")).count();
    assert_eq!((voiced, b.submitted().len()), (1, 1), "{fx:?}");
}

#[test]
fn the_codex_http_turn_does_not_send_on_an_old_list_or_after_a_grant_change() {
    // MENDED TO THE NEW FACT: the looks now say the yes that the window is lent under (`Facts::lent_under`), so a Stop and another Go end what was said inside the first yes, and the list of the second yes is
    // no list of it. Before, nothing told a list of the same Go from a list of another, and the words waited for a press whatever the list was of; they still do, here, because the Go was another.
    let (stand, list, mut b, id) = codex_call();
    go_and_say_at_once(&stand, &mut b, id, FIRST);
    let early = b.submitted().len();
    stand.lend(false);
    b.at(4200, http_look(&stand));
    stand.is_lent_under(Under::Named(SECOND.into()));
    stand.lend(true);
    assert!(list());
    assert!(stand.listed().contains(&SECOND.to_string()));
    b.at(4300, http_look(&stand));
    b.at(7500, Input::Tick);
    assert_eq!((early, b.submitted().len()), (0, 0), "delayed HTTP refresh followed by grant replacement");
    b.at(7600, Input::Resend);
    b.at(7700, Input::Resend);
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_stop_before_the_late_http_list_leaves_the_phrase_for_the_persons_press() {
    let (stand, list, mut b, id) = codex_call();
    go_and_say_at_once(&stand, &mut b, id, FIRST);
    // The person stops: nothing is lent, the agent is ready as it always is, and nothing of what was said inside the Go that ended goes by itself.
    stand.lend(false);
    b.at(4200, http_look(&stand));
    assert!(!list(), "nothing is lent, so the client is given no tool");
    b.at(7500, Input::Tick);
    assert!(b.submitted().is_empty(), "a Stop that made the agent ready sends nothing");
    assert_eq!(b.snap(7500).kept, Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::NotReady) }), "the words wait, and are not lost");
    let fx = b.at(7600, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(7700, Input::Resend).is_empty(), "once");
}

#[test]
fn a_phrase_held_for_the_late_http_list_goes_to_no_other_thread_and_not_when_its_own_comes_back() {
    let (stand, list, mut b, id) = codex_call();
    go_and_say_at_once(&stand, &mut b, id, FIRST);
    // The window shows another Thread, whose agent began again: what was said belongs to the Thread that it was said to.
    let Input::Look(look) = http_look(&stand) else { unreachable!("a look") };
    b.at(4200, Input::Look(Look { binding: Some(Binding { generation: 2, ..binding(Agent::Codex) }), ..look }));
    assert!(list());
    b.at(4300, http_look(&stand));
    b.at(4400, Input::Resume);
    b.at(7500, Input::Tick);
    assert!(b.submitted().is_empty(), "its own Thread is back and the client has the tool, and nothing went by itself");
    let fx = b.at(7600, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_phrase_begun_under_one_go_and_held_under_another_is_never_sent_by_itself() {
    let (stand, list, mut b, id) = codex_call();
    stand.is_lent_under(Under::Named(FIRST.into()));
    stand.lend(true);
    b.at(450, http_look(&stand));
    b.at(500, words(id, "open the settings"));
    // The person says Go again while the phrase is being said: the window is lent under another yes, and the phrase is held under a yes that it was not begun under.
    stand.is_lent_under(Under::Named(SECOND.into()));
    b.at(900, http_look(&stand));
    b.at(1500, said(id, PHRASE));
    b.at(1600, http_look(&stand));
    b.at(4100, Input::Tick);
    assert!(list());
    assert!(stand.listed().contains(&SECOND.to_string()));
    b.at(4300, http_look(&stand));
    b.at(7500, Input::Tick);
    assert!(b.submitted().is_empty(), "a talk that was heard under two yes is no talk of either: it waits for the person's press");
    assert_eq!(b.snap(7500).kept, Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::NotReady) }));
    let fx = b.at(7600, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn words_that_the_person_writes_over_are_not_sent_by_the_late_http_list() {
    let (stand, list, mut b, id) = codex_call();
    go_and_say_at_once(&stand, &mut b, id, FIRST);
    b.at(4150, Input::Edit);
    assert!(list());
    b.at(4300, http_look(&stand));
    b.at(7500, Input::Tick);
    assert!(b.submitted().is_empty(), "words that are being written over never go by themselves");
}

#[test]
fn a_pause_of_the_call_before_the_late_http_list_leaves_the_phrase_for_the_persons_press() {
    let (stand, list, mut b, id) = codex_call();
    go_and_say_at_once(&stand, &mut b, id, FIRST);
    b.at(4150, Input::Pause);
    assert!(list());
    b.at(4300, http_look(&stand));
    b.at(4400, Input::Resume);
    b.at(4500, http_look(&stand));
    b.at(7500, Input::Tick);
    assert!(b.submitted().is_empty(), "a call that stood still sends nothing by itself when it goes on");
    let fx = b.at(7600, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_late_http_list_that_finds_the_agent_at_work_gives_the_reason_and_nothing_is_tried_again() {
    let (stand, list, mut b, id) = codex_call();
    go_and_say_at_once(&stand, &mut b, id, FIRST);
    assert!(list());
    let Input::Look(mut look) = http_look(&stand) else { unreachable!("a look") };
    look.facts.working = true;
    let fx = b.at(4300, Input::Look(look));
    assert!(fx.iter().all(|effect| !matches!(effect, Effect::Submit { .. })), "{fx:?}");
    let shown = b.snap(4300);
    assert_eq!((shown.notice, shown.kept), (Some(Notice::NotSent(Refusal::Busy)), Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::Busy) })), "the Thread's own reason is told");
    b.at(4400, http_look(&stand));
    b.at(7500, Input::Tick);
    assert!(b.submitted().is_empty(), "it was refused once, and told, and is not tried again by itself");
}

#[test]
fn a_phrase_that_the_late_http_list_overtakes_while_it_is_said_goes_once_with_no_press() {
    // The client's list comes while the person is still saying the phrase: when it is said in full the client has the tool, under the Go that the talk was begun in.
    let (stand, list, mut b, id) = codex_call();
    stand.is_lent_under(Under::Named(FIRST.into()));
    stand.lend(true);
    b.at(450, http_look(&stand));
    b.at(500, words(id, "open the settings"));
    assert!(list());
    b.at(900, http_look(&stand));
    b.at(1500, said(id, PHRASE));
    let fx = b.at(4100, Input::Tick);
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Submit { text, .. } if text == PHRASE)), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_stop_while_the_phrase_is_said_keeps_it_for_the_persons_press_though_the_late_http_list_came() {
    let (stand, list, mut b, id) = codex_call();
    stand.is_lent_under(Under::Named(FIRST.into()));
    stand.lend(true);
    b.at(450, http_look(&stand));
    b.at(500, words(id, "open the settings"));
    assert!(list());
    stand.lend(false);
    b.at(900, http_look(&stand));
    b.at(1500, said(id, PHRASE));
    b.at(4100, Input::Tick);
    assert!(b.submitted().is_empty(), "what was begun inside a Go that ended is not sent by itself");
    assert_eq!(b.snap(4100).kept, Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::NotReady) }));
    let fx = b.at(4200, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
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

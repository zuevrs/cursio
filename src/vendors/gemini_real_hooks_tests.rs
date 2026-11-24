//! What the hooks of Gemini CLI did in a REAL 0.68.0 (npm, run on 2026-11-21 in a private home with a local router for the model and nobody's account): the payloads that it handed to a
//! hook on its own screen and over ACP, and the verdict that the card gives each of them. Every payload below was typed from what that run wrote down; the paths are spelled for a test
//! machine, and the keys, the shape and the ids are the real ones. Nothing runs here. What the Thread of it does over ACP is `acp::tests::gemini_real_wires`'s.

use super::*;
use crate::hooks::{Told, Verdict, session_of, with_session};
use crate::sessions::Product;
use crate::wire::AgentState;
use serde_json::{Value, json};

const SESSION: &str = "fda0ecbc-7289-4d45-b403-31a5dd646c66";
const PROMPT: &str = "Read the file notes.txt in the current folder with your read tool and tell me its first word.";

/// A payload as 0.68.0 gave it to a hook: the five fields that every one has, and what the event adds. The paths are spelled for a test machine.
fn seen(event: &str, more: Value) -> Value {
    let mut report = json!({
        "session_id": SESSION,
        "transcript_path": "/home/ann/.gemini/tmp/gemini-tui/chats/session-2026-11-21T10-05-fda0ecbc.jsonl",
        "cwd": "/private/tmp/gemini_tui",
        "hook_event_name": event,
        "timestamp": "2026-11-21T10:05:35.185Z",
    });
    for (key, value) in more.as_object().expect("an object") {
        report[key] = value.clone();
    }
    report
}

fn working(activity: Option<&str>) -> Verdict {
    Verdict::Say(Told { state: Some(AgentState::Working), activity: activity.map(str::to_string), ..Told::default() })
}

/// The events that fired on a run of its own screen, and over ACP with a read tool and with a shell tool (the two turns fired the same ones).
const ON_THE_SCREEN: [&str; 10] =
    ["SessionStart", "BeforeAgent", "PreCompress", "BeforeModel", "BeforeToolSelection", "AfterModel", "BeforeTool", "AfterTool", "AfterAgent", "SessionEnd"];
const OVER_ACP: [&str; 7] = ["BeforeAgent", "PreCompress", "BeforeModel", "BeforeToolSelection", "AfterModel", "AfterAgent", "SessionEnd"];

#[test]
fn of_the_six_events_that_cursio_installs_five_fired_on_a_real_screen_and_three_over_acp_and_one_has_not_been_seen_at_all() {
    // The run had hooks written for all eleven events of its page, in the shape that the card writes (`gemini_settings`), and the program ran them: the names of those it fired are above.
    let installed: Vec<&str> = super::gemini::GEMINI_EVENTS.to_vec();
    let fired = |seen: &[&str]| installed.iter().copied().filter(|event| seen.contains(event)).collect::<Vec<_>>();
    assert_eq!(fired(&ON_THE_SCREEN), ["SessionStart", "BeforeAgent", "AfterTool", "AfterAgent", "SessionEnd"], "`Notification` had no ask to fire for on the run of the screen");
    // Over ACP it is the fault of github.com/google-gemini/gemini-cli/issues/30129 that is still there: no `SessionStart`, and (new) no `BeforeTool` and no `AfterTool` either.
    assert_eq!(fired(&OVER_ACP), ["BeforeAgent", "AfterAgent", "SessionEnd"]);
    for never in ["SessionStart", "BeforeTool", "AfterTool", "Notification"] {
        assert!(!OVER_ACP.contains(&never), "{never} was not seen over ACP");
    }
    // The settings that were written for the run are the card's own shape: an event, one entry with a `matcher` of `*`, and in it a command hook with a name, a type and a timeout.
    let written: Value = serde_json::from_str(&super::gemini::gemini_settings()).expect("JSON");
    // What the line ends with where nothing of Cursio's is there to run it: the object that Gemini CLI wants, in the words of a shell (`echo '{}'`) or, on Windows, of the one PowerShell line that every shell reads (`os_shell::hook_line`).
    let object = if cfg!(windows) { "else { Write-Output '{}' }\"" } else { "echo '{}'; fi" };
    for event in installed {
        let entry = &written["hooks"][event][0];
        assert_eq!(entry["matcher"], "*", "{event}");
        let hook = &entry["hooks"][0];
        assert_eq!((hook["name"].as_str(), hook["type"].as_str(), hook["timeout"].as_u64()), (Some("cursio"), Some("command"), Some(super::gemini::GEMINI_TIMEOUT)), "{event}");
        assert!(hook["command"].as_str().is_some_and(|line| line.contains("hook gemini") && line.ends_with(object)), "{event}: the command ends with the `{{}}` that was accepted");
    }
}

#[test]
fn each_payload_of_a_real_screen_run_has_the_verdict_that_the_card_gives_it() {
    let said = |event: &str, more: Value| super::gemini::gemini(&seen(event, more));
    assert_eq!(said("SessionStart", json!({"source": "startup"})), Verdict::Clear);
    assert_eq!(
        said("BeforeAgent", json!({"prompt": PROMPT})),
        Verdict::Say(Told { state: Some(AgentState::Working), task: Some(PROMPT.into()), ..Told::default() })
    );
    // The four that fire at every model call, twice or more in a turn (nine `AfterModel` for one short answer), tell nothing.
    let request = json!({"model": "gemini-2.5-flash", "messages": [{"role": "user", "content": PROMPT}], "config": {"temperature": 1, "topP": 0.95, "topK": 64}});
    assert_eq!(said("PreCompress", json!({"trigger": "auto"})), Verdict::Nothing);
    assert_eq!(said("BeforeModel", json!({"llm_request": request})), Verdict::Nothing);
    assert_eq!(said("BeforeToolSelection", json!({"llm_request": request})), Verdict::Nothing);
    let chunk = json!({"text": "The", "candidates": [{"content": {"role": "model", "parts": ["The"]}, "index": 0, "safetyRatings": []}]});
    assert_eq!(said("AfterModel", json!({"llm_request": request, "llm_response": chunk})), Verdict::Nothing);
    // The tool: `BeforeTool` is only work, and `AfterTool` says what was done with the file that the tool was given.
    let input = json!({"file_path": "/private/tmp/gemini_tui/notes.txt"});
    assert_eq!(said("BeforeTool", json!({"tool_name": "read_file", "tool_input": input})), working(None));
    let response = json!({"llmContent": "alpha beta gamma\n", "returnDisplay": ""});
    assert_eq!(said("AfterTool", json!({"tool_name": "read_file", "tool_input": input, "tool_response": response})), working(Some("Read notes.txt")));
    // The end of the turn is `Done` with the words that Gemini put in `prompt_response`. Of an answer that came in several chunks it holds the text and then the chunks again, joined by two
    // blanks (three real payloads, `an_answer_that_came_in_chunks_is_told_once_...` below): the card keeps the first copy, so the line of a pane reads the answer once.
    // Mended to the new fact (2026-11-22): this said "PINNED AS IT IS, not as it should be (Seen, not mended)" and pinned the doubled text in the verdict.
    let twice = "The first word is **alpha**.  first  word  is  ** alpha**.";
    assert_eq!(
        said("AfterAgent", json!({"prompt": PROMPT, "prompt_response": twice, "stop_hook_active": false})),
        Verdict::state(AgentState::Done, Some("The first word is **alpha**.".to_string()))
    );
    // The program ended: said twice on the same session by the screen run, and a `Clear` is as good the second time.
    for _ in 0..2 {
        assert_eq!(said("SessionEnd", json!({"reason": "exit"})), Verdict::Clear);
    }
}

#[test]
fn each_payload_of_a_real_acp_run_has_the_verdict_that_the_card_gives_it_and_its_session_end_is_another_session() {
    // Over ACP the process has a session of its own, which only `SessionEnd` names (another id, the real path of the folder), and the one that `session/new` made, which every
    // other event names. Both of these are `Clear` or a state with its own session, and the card takes the id of whichever report says it (`hooks::session_of`).
    let turn = |event: &str, more: Value| {
        let mut report = seen(event, more);
        report["session_id"] = json!("d01f2ce3-e2fe-4063-bd29-c5d47d829bbf");
        report["cwd"] = json!("/tmp/orb_agents_work/gemini_acp_hooks");
        report["transcript_path"] = json!("/home/ann/.gemini/tmp/gemini-acp-hooks-1/chats/session-2026-11-21T10-03-d01f2ce3.jsonl");
        report
    };
    let begun = turn("BeforeAgent", json!({"prompt": PROMPT}));
    assert_eq!(super::gemini::gemini(&begun), Verdict::Say(Told { state: Some(AgentState::Working), task: Some(PROMPT.into()), ..Told::default() }));
    assert_eq!(session_of(&begun).as_deref(), Some("d01f2ce3-e2fe-4063-bd29-c5d47d829bbf"));
    let ended = turn("AfterAgent", json!({"prompt": PROMPT, "prompt_response": "The first word is **alpha**.  first  word  is  ** alpha ** .", "stop_hook_active": false}));
    assert!(matches!(super::gemini::gemini(&ended), Verdict::Say(Told { state: Some(AgentState::Done), .. })));
    let mut last = seen("SessionEnd", json!({"reason": "exit"}));
    last["session_id"] = json!("e327fcfe-46a8-4ab4-ae1f-60929cf379ae");
    assert_eq!(with_session(super::gemini::gemini(&last), &last), Verdict::Clear, "a `Clear` has no session to carry");
}

#[test]
fn the_session_of_a_real_payload_is_the_id_that_the_line_to_go_back_by_takes() {
    let begun = seen("BeforeAgent", json!({"prompt": PROMPT}));
    assert_eq!(session_of(&begun).as_deref(), Some(SESSION));
    let Verdict::Say(told) = with_session(super::gemini::gemini(&begun), &begun) else { panic!("a turn that begins is told") };
    assert_eq!(told.session.as_deref(), Some(SESSION));
    // The line that the switch types is the card's `resume_words` and the id. A trial window of 2026-11-21 started the screen with it and the screen showed the Thread's own words and
    // answer, so an id works for `--resume` although the help names only `latest` and an index (a second session file of the same history was written, which is not read).
    assert_eq!(Product::Gemini.resume(SESSION), Some(format!("gemini --resume {SESSION}")));
}

#[test]
fn the_answer_of_every_hook_is_an_empty_object_and_the_one_that_carries_a_hint_is_the_cards_shape_and_not_seen_taken() {
    assert_eq!(super::gemini::HOOKS.reply_of(None), Some("{}"));
    assert_eq!(super::gemini::HOOKS.reply_of(Some(&seen("AfterAgent", json!({})))), Some("{}"));
    // The reply of a `SessionStart` that Cursio's hint goes in is the shape of the page (`hookSpecificOutput.additionalContext`). The real runs answered `{}` to every event, so
    // that 0.68.0 takes the hint from it is NOT seen; this pins the shape that is written, as it was.
    let hint = super::gemini::HOOKS.session_start_reply(&seen("SessionStart", json!({"source": "startup"})), "A HINT").expect("a reply for the start of a session");
    let reply: Value = serde_json::from_str(&hint).expect("JSON");
    assert_eq!(reply["hookSpecificOutput"], json!({"hookEventName": "SessionStart", "additionalContext": "A HINT"}));
    assert_eq!(super::gemini::HOOKS.session_start_reply(&seen("BeforeAgent", json!({"prompt": PROMPT})), "A HINT"), None);
    // What it names its start event, and that it wants an object where Cursio is not there to say one: both as the real payloads and runs have them.
    let words = VendorId::Gemini.spec().hook_words;
    assert_eq!(words.session_start, ["SessionStart"]);
    assert!(words.runs_hook_command && words.wants_object);
}

/// The `prompt_response` of the `AfterAgent` that three real turns of a 0.68.0 gave (2026-11-21, a private home; typed from the payloads that the run wrote down): the read turn on the
/// screen, the read turn over ACP and the shell turn over ACP. Each is the whole answer and then the chunks of it again, without the first chunk and spaced as the model's pieces were
/// (so the blank between the copies is one or two). What the card keeps is the first copy.
const DOUBLED: [(&str, &str); 3] = [
    ("The first word is **alpha**.  first  word  is  ** alpha**.", "The first word is **alpha**."),
    ("The first word is **alpha**.  first  word  is  ** alpha ** .", "The first word is **alpha**."),
    ("`17` \u{2014} that's the byte count of `notes.txt`. 17 `  \u{2014}  that 's  the  byte  count  of  ` notes .txt `.", "`17` \u{2014} that's the byte count of `notes.txt`."),
];

#[test]
fn an_answer_that_came_in_chunks_is_told_once_and_one_that_did_not_is_told_as_it_is() {
    let said = |event: &str, more: Value| super::gemini::gemini(&seen(event, more));
    for (doubled, answer) in DOUBLED {
        let told = said("AfterAgent", json!({"prompt": PROMPT, "prompt_response": doubled, "stop_hook_active": false}));
        assert_eq!(told, Verdict::state(AgentState::Done, Some(answer.to_string())), "{doubled}");
    }
    // What came whole is told whole: also with two blanks in it, with a sentence that repeats (a second copy is a SHORTER tail of the first) and with a short tail.
    for whole in ["PONG", "alpha", "Done.  All green.", "Yes.  Yes.", "Sure.  Thanks.", "Hi.  hi.", "line one  \nline two", "one  two  one  two"] {
        let told = said("AfterAgent", json!({"prompt": "q", "prompt_response": whole, "stop_hook_active": false}));
        assert_eq!(told, Verdict::state(AgentState::Done, Some(whole.to_string())), "{whole:?}");
    }
    // Nothing in it is nothing said.
    for empty in ["", "  "] {
        let told = said("AfterAgent", json!({"prompt": "q", "prompt_response": empty, "stop_hook_active": false}));
        assert_eq!(told, Verdict::state(AgentState::Done, None), "{empty:?}");
    }
    // An answer that is too long to be looked through for a second copy is left as it came (the text is the program's, and the look is the square of its length).
    let long = format!("{}  {}", "word ".repeat(5_000), "word ".repeat(4_000));
    let told = said("AfterAgent", json!({"prompt": "q", "prompt_response": long, "stop_hook_active": false}));
    assert_eq!(told, Verdict::state(AgentState::Done, Some(long.clone())));
}

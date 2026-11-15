//! A plugin's No at a helper's permission ask (`agents.answer` with `deny`, `Server::plugin_deny`). What a helper asks to be allowed is the user's to
//! allow, and a plugin can be written by an agent in one turn, so its text at a permission ask is refused whatever it says
//! (`server_plugin_doors_tests.rs`); the one answer it may give is the agent's own No. What says No is the agent's to say: the card gives the first
//! word of its refusing offer (`vendors::refusal`), the server reads the helper's screen, takes the one offer that begins with it and presses the keys
//! that `cursio answer` presses for it, so a number is never typed (the third offer of Claude Code 2.1.289 is `Yes, and switch to auto mode`).
//!
//! The panes are the server's test panes. The helper is sent what the server presses, and every key is in its channel when the call returns, so what
//! was pressed is read with `try_iter` and a refusal is read by there being nothing in it.

use super::*;
use crate::menu::{Menu, PICKED};
use crate::plugin_proto::{ERR_BAD_PARAMS, ERR_BUSY_TYPING, ERR_REFUSED, HostCall};
use crate::waiting::{offer_allows, offer_refuses};
use serde_json::json;

/// The helper whose ask is on its screen. The number is unusual: a pane's number is the key of stores that every test of the binary shares.
const HELPER: u32 = 3540;

const PERMISSION_WORDS: &str = "Claude needs your permission to use Bash";

/// Claude Code 2.1.289 asking to run a command (the capture `menu`'s tests keep): four offers, and the third is a Yes.
const CLAUDE_FOUR: &str = "\
 Bash command
 Write hi to perm-test2.txt
 echo hi > /tmp/work/perm-test2.txt
 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and always allow access to /tmp/work from this project
   3. Yes, and switch to auto mode · auto mode handles these prompts for you
   4. No

 Esc to cancel · Tab to amend
";

/// Claude Code before the fourth offer: three, the No last.
const CLAUDE_THREE: &str = "\
 Bash command

   cargo test --release
   Run the unit tests

 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again for: cargo test:*
   3. No, and tell Claude what to do differently (esc)

 Esc to cancel
";

/// Codex 0.160.1 asking to run a command outside its sandbox.
const CODEX: &str = "\
  Would you like to run the following command?

  Reason: Do you approve running this exact command outside the read-only sandbox?

  $ echo hi > approval-test.txt

› 1. Yes, proceed (y)
  2. Yes, and don't ask again for commands that start with `echo hi > approval-test.txt` (p)
  3. No, and tell Codex what to do differently (esc)

  Press enter to confirm or esc to cancel
";

/// omp 18.6.1 asking to run a command: no numbers, the cursor on Approve.
const OMP: &str = "\
 Run the shell command: echo cursio-asks

\u{256d}\u{2500} Allow tool: bash \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{256e}
\u{2502}                                                  \u{2502}
\u{2502} Command: echo cursio-asks                        \u{2502}
\u{2502}                                                  \u{2502}
\u{2502}  \u{f054} Approve                                     \u{2502}
\u{2502}    Deny                                          \u{2502}
\u{2502}                                                  \u{2502}
\u{2502} \u{2191}/\u{2193} navigate  \u{f0311} select  \u{f12b7} cancel               \u{2502}
\u{2502}                                                  \u{2502}
\u{2570}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{256f}
";

/// OpenCode 1.2.20 asking to run a command: the answers are buttons side by side, and the picked one is the one with another colour behind it
/// (here `Allow once`, in orange, where the others are grey).
const OPENCODE: &str = "
  \u{2503}
  \u{2503}  \u{25b3} Permission required
  \u{2503}    # Runs the command
  \u{2503}
  \u{2503}  $ echo cursio-asks
  \u{2503}
  \u{2503}
  \u{2503}   \x1b[48;5;208mAllow once\x1b[0m   \x1b[48;5;238mAllow always\x1b[0m   \x1b[48;5;238mReject\x1b[0m                       ctrl+f fullscreen  \u{21c6} select  enter confirm
  \u{2503}
";

/// A list in which the first offer is a No and the third a Yes: what Claude's `down, down, enter` for its No would press here.
const ALLOW_LAST: &str = "\
 Run `rm -r build`?

 ❯ 1. No
   2. Not now
   3. Yes
";

/// Two offers that say No: a plugin does not say which it means.
const TWO_NOS: &str = "\
 Do you want to proceed?
 ❯ 1. Yes
   2. No
   3. No, and don't ask again
";

/// A Thread's own list for an ask, as `ttyio::Choice` draws it: `Reject` is the protocol's word for it, not Claude Code's.
const THREAD_LIST: &str = "\
 Allow \u{201c}cargo test\u{201d}?

 ❯ 1. Allow once
   2. Reject
";

/// A question with nothing in it to allow or refuse.
const QUESTION: &str = "\
 Which database should the schema target?

 ❯ 1. Postgres
   2. SQLite
   3. Something else
";

const QUIET: &str = "$ cargo test\n   Finished\n$ ";

/// What `down` and `enter` are as bytes on a pane whose program has not asked for the application cursor.
const DOWN: &str = "\x1b[B";
const RIGHT: &str = "\x1b[C";
const ENTER: &str = "\r";

/// A server with the helper that runs `process`, and what it is sent coming back on the second end.
fn seat(process: &str) -> (Arc<Server>, mpsc::Receiver<Vec<u8>>) {
    let server = Server::new_test_server();
    let heard = server.add_test_pane(HELPER, None, process, None);
    (server, heard)
}

/// The helper waits at `screen`, with `words` as its hooks said them and `agent` as the agent they named.
fn waits_at(server: &Server, screen: &str, agent: &str, words: &str) {
    server.feed_test_pane(HELPER, &format!("\x1b[2J\x1b[H{}", screen.replace('\n', "\r\n")));
    server.say_test_pane(HELPER, AgentState::Waiting, Some(agent), Some(words));
}

/// What a plugin's `agents.answer { pane, deny: true }` comes to.
fn deny(server: &Arc<Server>) -> Result<serde_json::Value, (String, String)> {
    let call = HostCall::from_rpc("agents.answer", &json!({ "pane": HELPER, "deny": true })).expect("a deny is a call");
    server.handle_plugin_call("demo", call)
}

/// Everything that the helper was sent, as text: the keys of one press, one write each.
fn pressed(heard: &mpsc::Receiver<Vec<u8>>) -> String {
    heard.try_iter().map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).collect()
}

/// The names of the keys that `bytes` are, as `cursio keys` says them: what a menu would be pressed with.
fn key_names(bytes: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let (name, len) = if rest.starts_with(DOWN) {
            ("down", DOWN.len())
        } else if rest.starts_with(RIGHT) {
            ("right", RIGHT.len())
        } else if rest.starts_with(ENTER) {
            ("enter", ENTER.len())
        } else {
            panic!("{rest:?} is no key that these menus take");
        };
        names.push(name.to_string());
        rest = &rest[len..];
    }
    names
}

/// The menu the helper shows now, as the server reads it.
fn menu_on(server: &Server) -> Menu {
    let screen = server.read(HELPER, 0, true).expect("the helper's screen");
    menu::find(&screen).unwrap_or_else(|| panic!("a menu on\n{screen}"))
}

/// The offer that the pressed keys choose on `menu` (as a real list moves under them), which must be a refusal and never one that allows.
fn lands_on_a_no(menu: &Menu, bytes: &str) -> String {
    let at = control::chosen_by(menu, &key_names(bytes)).unwrap_or_else(|| panic!("{bytes:?} choose none of {:?}", menu.options));
    let offer = &menu.options[at];
    assert!(offer_refuses(offer) && !offer_allows(offer), "the keys {bytes:?} land on {offer:?}, which is not a No");
    offer.clone()
}

/// The words of a refusal that names where the user does it.
fn is_a_refusal_to_the_user(words: &str) -> bool {
    words.starts_with("refused: ") && words.contains("tell the user") && words.contains("the Board") && words.contains(&format!("pane {HELPER}"))
}

#[test]
fn the_screens_of_these_tests_are_read_as_the_menus_they_are_meant_to_be() {
    let (server, _heard) = seat("claude");
    for (screen, options, cursor) in [(CLAUDE_FOUR, 4, 0), (CLAUDE_THREE, 3, 0), (CODEX, 3, 0), (OMP, 2, 0), (OPENCODE, 3, 0), (ALLOW_LAST, 3, 0), (TWO_NOS, 3, 0), (THREAD_LIST, 2, 0)] {
        waits_at(&server, screen, "claude", PERMISSION_WORDS);
        let menu = menu_on(&server);
        assert_eq!((menu.options.len(), menu.cursor), (options, Some(cursor)), "{menu:?}");
    }
    // The picked button of OpenCode is told by its colour: the mark that `text_marked` puts is what the pick reads.
    waits_at(&server, OPENCODE, "opencode", "Permission required");
    assert!(server.read(HELPER, 0, true).unwrap().contains(PICKED.0), "the colour of Allow once is read as the picked button");
}

#[test]
fn a_plugins_deny_presses_the_keys_of_the_agents_own_no_and_never_a_number() {
    // (the program in the pane, what it draws, the offer it presses, the keys: the helper is sent them one write each).
    let cases: [(&str, &str, &str, &str); 5] = [
        ("claude", CLAUDE_FOUR, "No", "\x1b[B\x1b[B\x1b[B\r"),
        ("claude", CLAUDE_THREE, "No, and tell Claude what to do differently (esc)", "\x1b[B\x1b[B\r"),
        ("codex", CODEX, "No, and tell Codex what to do differently (esc)", "\x1b[B\x1b[B\r"),
        ("omp", OMP, "Deny", "\x1b[B\r"),
        ("opencode", OPENCODE, "Reject", "\x1b[C\x1b[C\r"),
    ];
    for (process, screen, offer, keys) in cases {
        let (server, heard) = seat(process);
        waits_at(&server, screen, process, PERMISSION_WORDS);
        let said = deny(&server).unwrap_or_else(|error| panic!("{process}: refused: {error:?}"));
        assert_eq!(said, json!({ "ok": true, "chosen": offer }), "{process}");
        let bytes = pressed(&heard);
        assert_eq!(bytes, keys, "{process}");
        // Only keys of the menu were pressed (`key_names` takes nothing else): no number and no word was typed.
        assert!(!key_names(&bytes).is_empty(), "{process}");
        // Where those keys land on the menu that was drawn: on the offer that says No.
        assert_eq!(lands_on_a_no(&menu_on(&server), &bytes), offer, "{process}");
    }
}

#[test]
fn the_same_number_is_a_yes_on_one_screen_and_a_no_on_the_other_and_the_deny_never_lands_on_the_yes() {
    // Claude Code 2.1.289: the keys that reach the third offer (the No of the older screen) are `Yes, and switch to auto mode` here.
    let (server, heard) = seat("claude");
    waits_at(&server, CLAUDE_FOUR, "claude", PERMISSION_WORDS);
    let menu = menu_on(&server);
    assert!(offer_allows(&menu.options[2]), "{}", menu.options[2]);
    assert_eq!(control::chosen_by(&menu, &key_names("\x1b[B\x1b[B\r")), Some(2), "the older screen's keys would be a Yes here");
    deny(&server).expect("the No is pressed");
    assert_eq!(control::chosen_by(&menu, &key_names(&pressed(&heard))), Some(3), "the deny goes to the fourth offer");
}

#[test]
fn the_cursor_may_stand_anywhere_and_a_no_that_is_not_where_the_card_would_expect_it_is_found_on_the_screen() {
    // The cursor is on the last offer already: `up, up, enter`, and the same for a list that has its No first.
    let (server, heard) = seat("claude");
    let on_the_no = CLAUDE_FOUR.replace(" ❯ 1. Yes", "   1. Yes").replace("   4. No", " ❯ 4. No");
    waits_at(&server, &on_the_no, "claude", PERMISSION_WORDS);
    deny(&server).expect("pressed");
    assert_eq!(pressed(&heard), ENTER, "the cursor is on the No: Return alone");
    // A list whose first offer is the No and whose third is a Yes: the word finds the first, `Not now` is another word, and `Yes` is never reached.
    let (server, heard) = seat("claude");
    waits_at(&server, ALLOW_LAST, "claude", PERMISSION_WORDS);
    let said = deny(&server).expect("pressed");
    assert_eq!(said, json!({ "ok": true, "chosen": "No" }));
    assert_eq!(lands_on_a_no(&menu_on(&server), &pressed(&heard)), "No");
}

#[test]
fn a_deny_at_an_agent_whose_card_says_nothing_of_its_no_is_refused_whole_and_nothing_is_pressed() {
    // The screens are the ones that have a plain `No` on them: a card that knows no word does not guess one.
    for process in ["gemini", "cursor-agent", "grok", "dsh", "pi", "zsh"] {
        let (server, heard) = seat(process);
        waits_at(&server, CLAUDE_THREE, process, PERMISSION_WORDS);
        let (code, words) = deny(&server).expect_err(process);
        assert_eq!(code, ERR_REFUSED, "{process}");
        assert!(is_a_refusal_to_the_user(&words) && words.contains("does not know how this agent says No"), "{process}: {words}");
        assert_eq!(pressed(&heard), "", "{process}: not a key reached the helper");
    }
}

#[test]
fn a_deny_where_the_screen_has_no_offer_that_says_no_or_two_of_them_is_refused_and_nothing_is_pressed() {
    let cases = [
        ("a list with nothing to refuse", QUESTION, "claude"),
        ("two offers that say No", TWO_NOS, "claude"),
        // A Thread's list words its refusal as the protocol does (`Reject`), which Claude Code's own card does not name.
        ("a Thread's own list", THREAD_LIST, "claude"),
        // OpenCode's card names `Reject`, and the screen of Claude Code has none.
        ("the card of another agent", CLAUDE_THREE, "opencode"),
        // Waiting for a person, with no list to read yet: the status says a permission is asked and the screen shows nothing.
        ("no list drawn yet", QUIET, "claude"),
    ];
    for (what, screen, process) in cases {
        let (server, heard) = seat(process);
        waits_at(&server, screen, process, PERMISSION_WORDS);
        let (code, words) = deny(&server).expect_err(what);
        assert_eq!(code, ERR_REFUSED, "{what}");
        assert!(is_a_refusal_to_the_user(&words) && words.contains("says No in this agent's words"), "{what}: {words}");
        assert_eq!(pressed(&heard), "", "{what}: not a key reached the helper");
    }
}

#[test]
fn a_deny_at_a_pane_that_asks_nothing_has_nothing_to_refuse() {
    let (server, heard) = seat("claude");
    server.feed_test_pane(HELPER, QUIET);
    let (code, words) = deny(&server).expect_err("nothing is asked");
    assert_eq!((code.as_str(), words.as_str()), (ERR_REFUSED, plugin_deny::nothing_asked(HELPER).as_str()));
    assert!(words.starts_with("refused: ") && words.contains("wait until it asks"), "{words}");
    assert_eq!(pressed(&heard), "");
    // A pane that is not there, and one whose program has ended.
    let call = HostCall::from_rpc("agents.answer", &json!({ "pane": 9999, "deny": true })).unwrap();
    assert_eq!(server.handle_plugin_call("demo", call).expect_err("no such pane"), (ERR_BAD_PARAMS.to_string(), "no such pane".to_string()));
    waits_at(&server, CLAUDE_THREE, "claude", PERMISSION_WORDS);
    lock(&server.pane(HELPER).unwrap().inner).exited = Some(0);
    let (code, words) = deny(&server).expect_err("ended");
    assert_eq!((code.as_str(), words.as_str()), (ERR_BAD_PARAMS, "the program in that pane has ended"));
    assert_eq!(pressed(&heard), "");
}

#[test]
fn a_deny_waits_for_a_person_who_is_typing_in_that_pane() {
    let (server, heard) = seat("claude");
    waits_at(&server, CLAUDE_THREE, "claude", PERMISSION_WORDS);
    lock(&server.pane(HELPER).unwrap().inner).last_human_key_at = Some(Instant::now());
    let said = deny(&server).expect_err("the user is answering it at the keyboard");
    assert_eq!(said, (ERR_BUSY_TYPING.to_string(), "refused: the user is typing in that pane; pass --when idle to queue until idle".to_string()));
    assert_eq!(pressed(&heard), "");
}

#[test]
fn the_text_of_a_plugin_is_still_refused_at_the_ask_where_the_number_would_be_a_yes() {
    // `agents.answer` with a number or words, at the screen whose third offer is `Yes, and switch to auto mode`: refused as before, nothing typed.
    let (server, heard) = seat("claude");
    waits_at(&server, CLAUDE_FOUR, "claude", PERMISSION_WORDS);
    for params in [json!({ "pane": HELPER, "option": 3 }), json!({ "pane": HELPER, "option": "4" }), json!({ "pane": HELPER, "label": "No" }), json!({ "pane": HELPER, "deny": false, "option": "4" })] {
        let call = HostCall::from_rpc("agents.answer", &params).expect("a call");
        let said = server.handle_plugin_call("demo", call).expect_err("a text at a permission ask is refused");
        assert_eq!((said.0.as_str(), is_a_refusal_to_the_user(&said.1)), (ERR_REFUSED, true), "{params}: {said:?}");
    }
    assert_eq!(pressed(&heard), "");
}

#[test]
fn a_deny_is_a_call_of_its_own_and_goes_alone() {
    let parsed = |params: serde_json::Value| HostCall::from_rpc("agents.answer", &params);
    assert_eq!(parsed(json!({ "pane": 7, "deny": true })), Ok(HostCall::AgentsDeny { pane: 7 }));
    // No text beside it: a text beside a No is not a No.
    for params in [json!({ "pane": 7, "deny": true, "option": 1 }), json!({ "pane": 7, "deny": true, "label": "Yes" }), json!({ "pane": 7, "deny": true, "option": "" })] {
        let (code, words) = parsed(params.clone()).expect_err(&params.to_string());
        assert_eq!((code.as_str(), words.as_str()), (ERR_BAD_PARAMS, "`deny` goes alone: give no `option` or `label` with it"), "{params}");
    }
    // Not a yes or a no is a bad call, and `false` or none is an answer by its text as ever.
    let (code, words) = parsed(json!({ "pane": 7, "deny": "yes" })).expect_err("not a boolean");
    assert_eq!((code.as_str(), words.as_str()), (ERR_BAD_PARAMS, "`deny` must be true or false"));
    assert!(parsed(json!({ "pane": 7, "deny": 1 })).is_err());
    let text = HostCall::AgentsAnswer { pane: 7, option: Some("2".into()), label: None };
    assert_eq!(parsed(json!({ "pane": 7, "option": 2 })), Ok(text.clone()));
    assert_eq!(parsed(json!({ "pane": 7, "option": 2, "deny": false })), Ok(text.clone()));
    assert_eq!(parsed(json!({ "pane": 7, "option": 2, "deny": null })), Ok(text));
    assert!(parsed(json!({ "deny": true })).is_err(), "a pane is needed");
}

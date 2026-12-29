//! What a Thread of omp over its own protocol (`omp --mode rpc`) had of its access, which is the approval mode of omp's config and no option of its session: the window reads it and tells the program
//! (`Input::Approval`), and the program keeps it for the session as it keeps any access (`engine/scope.rs`). A reconnect that finds omp wider than the Thread was, or a value that the card does not name, or
//! hears no word of it at all, holds what waits until the person presses Send now or picks an access, and every later reconnect is judged by what they let go on in. What omp holds is never written over what the
//! Thread had, an approval that could not be read is never taken for one, and nothing here writes omp's config. `omp_reconnect.rs` holds the same for `omp acp`, which lists its modes itself. The window is a
//! stand-in that tells what its read would, one word at a time: no agent runs, and nothing is kept outside the folders that each test makes.

use super::*;
use std::time::Duration;

/// The Thread of omp over its own protocol (`omp --mode rpc`, with `omp_rpc` set) in `folder`.
fn rpc_in(folder: &Path) -> Options {
    Options { cwd: folder.to_path_buf(), omp_rpc: true, ..thread_of(VendorId::Omp) }
}

/// What omp over its own protocol says of its session: no mode, so the session lists no access.
fn rpc_said() -> Value {
    json!({"sessionId": "s1", "configOptions": []})
}

/// What the window tells the program of the value that it read from omp's config, with the words that it gives the value (`chat_ui::omp_approval::title_of`); `picked` for the person's pick that omp's config took.
fn said_approval(value: &str, picked: bool) -> chat::Input {
    let name = match value {
        "always-ask" => "Supervised",
        "write" => "Auto-accept edits",
        "yolo" => "Full access",
        other => other,
    };
    chat::Input::Approval { value: Some(value.into()), name: name.into(), picked }
}

/// What the window tells when the read did not come.
fn unread() -> chat::Input {
    chat::Input::Approval { value: None, name: String::new(), picked: false }
}

/// What omp's Thread last said its access was for the session `s1` in `folder`, as a window asks for it.
fn kept(state: &Scratch, folder: &Path) -> Option<String> {
    crate::acp::engine::kept_access_in(state.path(), folder, "s1", VendorId::Omp.spec().display_name)
}

/// The Thread of omp over its own protocol that came up in `folder` and was told by its window that omp holds `access`, the folder `state` keeping what a Thread keeps for a session.
fn open_rpc(state: &Scratch, folder: &Path, access: &str) -> Talk {
    let mut talk = Talk::new(rpc_in(folder));
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, comes_back());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": rpc_said()}));
    talk.says(said_approval(access, false));
    talk
}

/// The Thread of omp over its own protocol that came up in `folder`, was told by its window that omp holds `access`, and is closed with `behind` waiting after its turn, the folder `state` keeping what a Thread
/// keeps for a session.
fn closed_rpc(state: &Scratch, folder: &Path, access: &str, behind: &[&str]) {
    let mut talk = open_rpc(state, folder, access);
    if !behind.is_empty() {
        say(&mut talk, "the turn");
        for words in behind {
            say(&mut talk, words);
        }
    }
}

#[test]
fn an_omp_thread_over_its_own_protocol_that_comes_back_wider_is_held_until_the_person_says_so_and_the_next_reconnect_is_judged_by_what_they_said() {
    let state = Scratch::new("omp-rpc-reconnect-wider");
    let folder = std::env::temp_dir();
    closed_rpc(&state, &folder, "always-ask", &["then this"]);
    assert_eq!(kept(&state, &folder).as_deref(), Some("always-ask"), "what omp's config held when the window read it is what the Thread had, kept for the folder and the session");
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    let told = talk.heard();
    assert!(access_notes(&told).is_empty(), "the window has not told what omp holds yet, and nothing is said of it: {told:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf while the window reads: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["then this"], "the message that waited waits still");
    talk.says(said_approval("yolo", false));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1, "it holds, and says so: {said:?}");
    assert!(said[0].0.contains("now works in Full access") && said[0].0.contains("it had Supervised"), "it names what omp holds and what the Thread had: {said:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    assert_eq!(kept(&state, &folder).as_deref(), Some("always-ask"), "what omp holds is not written over what the Thread had");
    // The person's word: the message goes once, and the access that omp holds is the one that the Thread has.
    talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
    assert_eq!(prompts_sent(&talk), ["then this"], "the message that the person pressed goes, once");
    assert_eq!(kept(&state, &folder).as_deref(), Some("yolo"), "and the access that they let it go on in is what the Thread has");
    drop(talk);
    // A second reconnect in the same approval holds nothing, says nothing, and what went is not sent again; the first message that is said after it goes.
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    talk.says(said_approval("yolo", false));
    let told = talk.heard();
    assert!(access_notes(&told).is_empty(), "the approval that the person let it go on in is what it had: {told:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing that was sent is sent again: {:?}", talk.sent_methods());
    say(&mut talk, "next");
    assert_eq!(prompts_sent(&talk), ["next"], "and the first message after it goes at once");
    drop(talk);
    // A third reconnect finds it narrower than what they let it go on in: it only tells, holds nothing, and what the Thread has is the narrower approval.
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    talk.says(said_approval("always-ask", false));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(!said[0].1 && said[0].0.contains("now works in Supervised") && said[0].0.contains("it had Full access"), "known to be narrower: it only tells: {said:?}");
    say(&mut talk, "and then");
    assert_eq!(prompts_sent(&talk), ["and then"], "a narrower approval holds nothing");
    assert_eq!(kept(&state, &folder).as_deref(), Some("always-ask"));
}

#[test]
fn an_omp_thread_whose_approval_cannot_be_read_is_held_as_one_that_says_no_access_and_none_is_made_up_for_it() {
    let state = Scratch::new("omp-rpc-reconnect-unread");
    let folder = std::env::temp_dir();
    closed_rpc(&state, &folder, "always-ask", &[]);
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    // The first message that the person sends after the reconnect, before the window has told what omp holds: it waits, and nothing is said yet.
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "nothing goes before the window has said what omp holds: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["go"], "the message waits");
    assert!(access_notes(&talk.heard()).is_empty(), "and nothing is said while the window reads");
    talk.says(unread());
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("does not say what access it has now") && said[0].0.contains("Supervised"), "no word of the approval holds what waits, as no word of an access does: {said:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    // The person's word: the message goes once, and what the Thread had stays what it had, for nothing was said of what omp holds.
    talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
    assert_eq!(prompts_sent(&talk), ["go"], "the message that the person pressed goes, once");
    assert_eq!(kept(&state, &folder).as_deref(), Some("always-ask"), "an approval that was not read is not one that the Thread had");
    drop(talk);
    // The next reconnect finds omp wider: it is held to what the Thread had still, and not to what it was let go in without a word of it.
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    say(&mut talk, "again");
    talk.says(said_approval("yolo", false));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("now works in Full access") && said[0].0.contains("it had Supervised"), "{said:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
}

/// A value that the card does not name is not known to be as narrow as anything, and the card ranks the three that it names: a step down between those only tells, a value of a newer omp is held and named as omp words it.
#[test]
fn a_narrower_approval_only_tells_and_a_value_that_the_card_does_not_name_is_held_as_not_known_to_be_as_narrow() {
    let folder = std::env::temp_dir();
    let state = Scratch::new("omp-rpc-reconnect-narrower");
    closed_rpc(&state, &folder, "yolo", &[]);
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "it waits for the window to say what omp holds: {:?}", talk.sent_methods());
    talk.says(said_approval("write", false));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(!said[0].1 && said[0].0.contains("now works in Auto-accept edits") && said[0].0.contains("it had Full access"), "known to be narrower: it only tells: {said:?}");
    assert_eq!(prompts_sent(&talk), ["go"], "and what waited goes, for nothing is held");
    assert_eq!(kept(&state, &folder).as_deref(), Some("write"));

    let state = Scratch::new("omp-rpc-reconnect-unnamed");
    closed_rpc(&state, &folder, "always-ask", &[]);
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    say(&mut talk, "go");
    talk.says(chat::Input::Approval { value: Some("some-newer-mode".into()), name: String::new(), picked: false });
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("now works in some-newer-mode") && said[0].0.contains("it had Supervised"), "a value that no row names is held: {said:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    assert_eq!(kept(&state, &folder).as_deref(), Some("always-ask"), "what omp holds is not written over what the Thread had");
}

/// The line that holds what waits says that the person may pick an access: a pick in the chip that omp's config took, whatever it is (the one that is on included), is their word for the Thread.
#[test]
fn a_pick_that_omps_config_took_is_the_persons_word_for_the_thread_and_lets_what_waits_go() {
    let folder = std::env::temp_dir();
    for pick in ["always-ask", "write", "yolo"] {
        let state = Scratch::new(&format!("omp-rpc-reconnect-picked-{pick}"));
        closed_rpc(&state, &folder, "always-ask", &[]);
        let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
        say(&mut talk, "go");
        talk.says(said_approval("yolo", false));
        assert_eq!(access_notes(&talk.heard()).len(), 1, "{pick}: omp holds the widest, and the message waits");
        assert!(prompts_sent(&talk).is_empty(), "{pick}: {:?}", talk.sent_methods());
        talk.says(said_approval(pick, true));
        assert_eq!(prompts_sent(&talk), ["go"], "{pick}: the person picked an approval, and what waited goes once");
        assert_eq!(kept(&state, &folder).as_deref(), Some(pick), "{pick}: what they picked is what the Thread has");
    }
}

/// A window that is not there, or does not read, leaves nothing to wait for forever: after a moment the Thread is held as one whose agent says no access, with what it had, and a word that comes late lets it go.
#[test]
fn an_omp_thread_whose_window_never_tells_what_omp_holds_is_held_after_a_moment_and_a_word_that_comes_late_lets_it_go() {
    let state = Scratch::new("omp-rpc-reconnect-silent");
    let folder = std::env::temp_dir();
    closed_rpc(&state, &folder, "always-ask", &[]);
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    say(&mut talk, "go");
    assert!(access_notes(&talk.heard()).is_empty(), "it waits for the window, silently");
    talk.later(Duration::from_secs(5));
    talk.ev(Ev::Tick);
    assert!(access_notes(&talk.heard()).is_empty(), "the moment is not up: nothing is said");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    talk.later(Duration::from_secs(6));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("does not say what access it has now") && said[0].0.contains("Supervised"), "{said:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    assert_eq!(kept(&state, &folder).as_deref(), Some("always-ask"));
    // The window's word comes late, and it is what the Thread had: what waits goes, and nothing more is said.
    talk.says(said_approval("always-ask", false));
    assert_eq!(prompts_sent(&talk), ["go"], "what waited goes once");
    assert!(access_notes(&talk.heard()).is_empty(), "a word that is what the Thread had says nothing");
}

/// A start line that sets the mode itself is a Thread that the window reads nothing for: it does not wait for a word that never comes, and is held at once as a Thread whose agent says no access.
#[test]
fn an_omp_thread_started_with_a_flag_that_sets_the_mode_is_not_waited_for_and_is_held_at_once() {
    let state = Scratch::new("omp-rpc-reconnect-pinned");
    let folder = std::env::temp_dir();
    closed_rpc(&state, &folder, "always-ask", &[]);
    let pinned = Options { command: ["omp", "--mode", "rpc", "--approval-mode", "always-ask"].map(String::from).to_vec(), ..rpc_in(&folder) };
    let mut talk = reopened(&state, pinned, rpc_said());
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("does not say what access it has now"), "{said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
}

/// What the window tells is for omp's own protocol alone: a Thread of omp over `omp acp` lists its modes itself, and a word of the approval is none of its access.
#[test]
fn omp_over_acp_takes_no_word_of_the_approval_and_is_held_as_it_was() {
    let state = Scratch::new("omp-rpc-reconnect-acp");
    let folder = std::env::temp_dir();
    let acp = || Options { cwd: folder.clone(), ..thread_of(VendorId::Omp) };
    closed(&state, acp(), modes_said("plan", &["default", "plan"]), &["then this"]);
    let mut talk = reopened(&state, acp(), modes_said("default", &["default", "plan"]));
    assert_eq!(access_notes(&talk.heard()).len(), 1, "it is not known to be as narrow as `plan`, and it holds");
    talk.says(said_approval("always-ask", true));
    assert!(access_notes(&talk.heard()).is_empty(), "the word of the approval says nothing more");
    assert!(prompts_sent(&talk).is_empty(), "and lets nothing go: {:?}", talk.sent_methods());
    assert_eq!(kept(&state, &folder).as_deref(), Some("plan"), "what the Thread had is what it had");
}

/// A press on Send now that comes before the window has said what omp holds is a press on a message that nothing lets go of yet: it is no word on an access that the person was not told of, and it must not use up
/// the press that follows the line that holds the message, or nothing would ever begin it. That second press lets it go, once, whatever the window said in the end: a wider approval, or none.
#[test]
fn a_send_now_pressed_before_the_window_tells_what_omp_holds_does_not_use_up_the_press_that_follows_the_hold() {
    let folder = std::env::temp_dir();
    // What the window says in the end, how the line that holds says it, and what the Thread has once the person let the message go: the wider approval, or the one that it had where none was read.
    let cases: [(&str, chat::Input, &str, &str); 2] = [
        ("wider", said_approval("yolo", false), "now works in Full access", "yolo"),
        ("unread", unread(), "does not say what access it has now", "always-ask"),
    ];
    for (what, window_says, line, kept_after) in cases {
        let state = Scratch::new(&format!("omp-rpc-reconnect-early-press-{what}"));
        closed_rpc(&state, &folder, "always-ask", &["then this"]);
        let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
        talk.heard();
        // The press comes while the window reads: nothing goes, nothing is said, and the message waits where it was.
        talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
        assert!(prompts_sent(&talk).is_empty(), "{what}: nothing goes before the window has said what omp holds: {:?}", talk.sent_methods());
        assert!(access_notes(&talk.heard()).is_empty(), "{what}: and nothing is said of it");
        assert_eq!(talk.engine.queued_words(), ["then this"], "{what}: the message waits");
        // The window tells: the line that holds comes, and the message waits still.
        talk.says(window_says);
        let told = talk.heard();
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "{what}: {told:?}");
        assert!(said[0].1 && said[0].0.contains(line) && said[0].0.contains("Supervised"), "{what}: it holds, and says what the Thread had: {said:?}");
        assert!(prompts_sent(&talk).is_empty(), "{what}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        // The press that follows the line is their word on it: the message goes, once.
        talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
        assert_eq!(prompts_sent(&talk), ["then this"], "{what}: the press that follows the line lets the message go: {:?}", talk.sent_methods());
        assert!(talk.engine.queued_words().is_empty(), "{what}: and it waits no more");
        assert_eq!(kept(&state, &folder).as_deref(), Some(kept_after), "{what}");
        // A press that comes again, as a second click does, sends nothing more and says nothing.
        talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
        assert_eq!(prompts_sent(&talk), ["then this"], "{what}: it went once");
        assert!(access_notes(&talk.heard()).is_empty(), "{what}: what the person accepted is not said again");
    }
}

/// What omp says that it holds behind its turn (`queue_update`, as the bridge makes it of omp's frame): the follow-ups that this Thread gave it and that it has not taken up.
fn omp_holds(talk: &mut Talk, follow_up: &[&str]) {
    talk.update(json!({"sessionUpdate": "queue_update", "steering": [], "followUp": follow_up}));
}

/// The rows of the person's words that the window draws of what it was told, in order: the words, and `(waits)` after the rows that still wait for their turn.
fn drawn(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<String> {
    for event in talk.heard() {
        log.apply(event);
    }
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued, .. } => Some(if *queued { format!("{text} (waits)") } else { text.clone() }),
            _ => None,
        })
        .collect()
}

/// Two messages came back from the file with a Thread of omp over its own protocol, and a reconnect that finds omp wider holds them. The person presses Send now on the first: its turn is at work, and the
/// second waits for the turn after it. The second is the Thread's own message: it was never given to omp, which holds no copy of it, whatever omp lists from here on.
fn first_of_two_let_go(state: &Scratch, folder: &Path) -> (Talk, chat::ChatLog) {
    closed_rpc(state, folder, "always-ask", &["first", "second"]);
    let mut talk = reopened(state, rpc_in(folder), rpc_said());
    let mut log = chat::ChatLog::default();
    talk.says(said_approval("yolo", false));
    let told = talk.heard();
    assert_eq!(access_notes(&told).len(), 1, "omp comes back wider, and what waits is held: {told:?}");
    for event in told {
        log.apply(event);
    }
    assert_eq!(talk.engine.queued_words(), ["first", "second"]);
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    talk.says(chat::Input::SendNow { at: 0, text: "first".into() });
    assert_eq!(prompts_sent(&talk), ["first"], "the message that the person pressed goes, once: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["second"]);
    assert_eq!(drawn(&mut talk, &mut log), ["first", "second (waits)"]);
    (talk, log)
}

/// What omp lists behind its turn is the follow-ups that it was given, and no list of it, a list of none among them, is a word on a message that waits here for a turn of its own: that message stays, in the
/// queue and in its row, and goes once when the turn ends. What omp took up of what it was given is told as begun in the place where it stood, though it stood behind the message that waits.
#[test]
fn a_message_that_waits_here_stays_when_omp_lists_none_and_goes_once_when_the_turn_ends_though_omp_took_up_one_said_after_it() {
    let state = Scratch::new("omp-rpc-two-held");
    let folder = std::env::temp_dir();
    let (mut talk, mut log) = first_of_two_let_go(&state, &folder);
    // omp lists nothing behind its turn: the second was never in its queue, so it is not what omp says it took up.
    omp_holds(&mut talk, &[]);
    assert_eq!(talk.engine.queued_words(), ["second"], "a list of none takes away only what omp was given");
    assert_eq!(drawn(&mut talk, &mut log), ["first", "second (waits)"], "and its row waits still");
    // A message said while the turn goes on is given to omp, once, and stands behind the one that waits here.
    say(&mut talk, "fresh");
    let given = talk.sent.iter().filter(|line| line["method"] == "omp/follow_up").count();
    assert_eq!(given, 1, "omp is given the new message once: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["second", "fresh"]);
    assert_eq!(drawn(&mut talk, &mut log), ["first", "second (waits)", "fresh (waits)"]);
    // omp lists the one that it was given: nothing of what waits is taken up.
    omp_holds(&mut talk, &["fresh"]);
    assert_eq!(talk.engine.queued_words(), ["second", "fresh"], "omp holds one of the two, and it is the second that is the Thread's own");
    assert_eq!(drawn(&mut talk, &mut log), ["first", "second (waits)", "fresh (waits)"]);
    // omp takes it up: the new message is told as begun, in the place where it stood, and the one that waits here is the one that waits.
    omp_holds(&mut talk, &[]);
    assert_eq!(talk.engine.queued_words(), ["second"], "only what omp took up leaves the queue");
    assert_eq!(drawn(&mut talk, &mut log), ["first", "fresh", "second (waits)"], "the row that begins is the one that omp took up");
    // The turn ends: the one that waited here goes, once, and the one that omp took up is not sent by this Thread.
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["first", "second"], "{:?}", talk.sent_methods());
    assert_eq!(drawn(&mut talk, &mut log), ["first", "fresh", "second"]);
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["first", "second"], "nothing goes twice: {:?}", talk.sent_methods());
    assert!(talk.engine.queued_words().is_empty());
    assert_eq!(kept(&state, &folder).as_deref(), Some("yolo"), "and the access that the person let it go on in is what the Thread has");
}

/// What is kept for the next reconnect is what waits here and nothing that omp took up: the file says it when omp takes a message up, so that a Thread closed in the middle of the turn gets the one message
/// back, waiting for the person (it goes by no word of its own), and it goes once.
#[test]
fn what_waits_here_after_omp_took_up_a_message_comes_back_from_the_file_alone_and_goes_once() {
    let state = Scratch::new("omp-rpc-two-held-restored");
    let folder = std::env::temp_dir();
    let (mut talk, mut log) = first_of_two_let_go(&state, &folder);
    say(&mut talk, "fresh");
    omp_holds(&mut talk, &["fresh"]);
    omp_holds(&mut talk, &[]);
    assert_eq!(drawn(&mut talk, &mut log), ["first", "fresh", "second (waits)"]);
    drop(talk);
    // The Thread is opened again in the same session while the turn that omp is at work on has not ended.
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    assert_eq!(talk.engine.queued_words(), ["second"], "what comes back is what waited here: omp took up the other");
    talk.says(said_approval("yolo", false));
    assert!(access_notes(&talk.heard()).is_empty(), "the approval that the person let it go on in is what it had");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent by itself: {:?}", talk.sent_methods());
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    assert_eq!(prompts_sent(&talk), ["second"], "the person's word sends it, once: {:?}", talk.sent_methods());
    assert!(talk.engine.queued_words().is_empty());
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["second"], "and nothing goes after it: {:?}", talk.sent_methods());
    drop(talk);
    let talk = reopened(&state, rpc_in(&folder), rpc_said());
    assert!(talk.engine.queued_words().is_empty(), "what went is not kept to go again");
}

/// A list of omp that was made before the message was given to it names none of it, and omp lists the message only after that. Nothing of the first is a word that the message began: it stays in the queue and in the
/// file that a Thread that is closed in the middle of the turn is brought back from, and it comes back once and goes once on the person's word, as a message that waits does.
#[test]
fn a_list_of_omp_older_than_the_hand_over_leaves_the_message_in_the_file_and_it_comes_back_and_goes_once() {
    let state = Scratch::new("omp-rpc-older-list-closed");
    let folder = std::env::temp_dir();
    let mut talk = open_rpc(&state, &folder, "always-ask");
    say(&mut talk, "the turn");
    say(&mut talk, "then this");
    omp_holds(&mut talk, &[]);
    assert_eq!(talk.engine.queued_words(), ["then this"], "a list of none that omp made before it was given the message takes nothing away");
    omp_holds(&mut talk, &["then this"]);
    assert_eq!(talk.engine.queued_words(), ["then this"], "and the list that names it shows it once: no second message waits");
    drop(talk);
    // The Thread is opened again in the same session while the turn that omp is at work on has not ended.
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    assert_eq!(talk.engine.queued_words(), ["then this"], "the message comes back from the file, once");
    talk.says(said_approval("always-ask", false));
    assert!(access_notes(&talk.heard()).is_empty(), "the approval that the Thread had is what omp holds");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent by itself: {:?}", talk.sent_methods());
    talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
    assert_eq!(prompts_sent(&talk), ["then this"], "the person's word sends it, once: {:?}", talk.sent_methods());
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["then this"], "and nothing goes after it: {:?}", talk.sent_methods());
    assert!(talk.engine.queued_words().is_empty());
}

/// Two messages come back from the file, and the person says a third: that word lets the first go, and the other two wait behind its turn. omp has no copy of any of them, and a list of it that is older than the word,
/// whatever it names, is no word on what waits: nothing is taken away, nothing is shown twice, and each goes once, in the order it was said.
#[test]
fn a_list_of_omp_older_than_a_fresh_message_takes_none_of_the_restored_ones_and_each_goes_once() {
    let state = Scratch::new("omp-rpc-restored-older-list");
    let folder = std::env::temp_dir();
    closed_rpc(&state, &folder, "always-ask", &["first", "second"]);
    let mut talk = reopened(&state, rpc_in(&folder), rpc_said());
    let mut log = chat::ChatLog::default();
    talk.says(said_approval("always-ask", false));
    assert_eq!(drawn(&mut talk, &mut log), ["first (waits)", "second (waits)"], "what came back waits for the person");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent by itself: {:?}", talk.sent_methods());
    say(&mut talk, "fresh");
    assert_eq!(prompts_sent(&talk), ["first"], "the word lets the first go, once: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["second", "fresh"]);
    assert_eq!(drawn(&mut talk, &mut log), ["first", "second (waits)", "fresh (waits)"]);
    // The lists that omp made before the word: what it held of them, and then none.
    omp_holds(&mut talk, &["first", "second"]);
    omp_holds(&mut talk, &[]);
    assert_eq!(talk.engine.queued_words(), ["second", "fresh"], "no list of the agent's takes away what waits here");
    assert_eq!(drawn(&mut talk, &mut log), ["first", "second (waits)", "fresh (waits)"], "and no row is shown twice");
    ends_turn(&mut talk, "end_turn");
    ends_turn(&mut talk, "end_turn");
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["first", "second", "fresh"], "each went once, in order: {:?}", talk.sent_methods());
    assert!(talk.engine.queued_words().is_empty());
}

/// What a person meets after an omp that was started before side questions comes back wider, in one Thread: the first of two messages that waited was let go, omp lists part of what it holds, a side question
/// is refused for good, and the person asks it again. The parts are told where they belong (`omp_btw.rs`, `omp_stale_list.rs` and above); here they share one Thread, for the message that waits is the engine's
/// and a side question is the panel's: no list of omp's takes the message away or makes a second of it, no refusal moves or sends it, the question is no row and no prompt, and it is asked again by the
/// person alone. What the log of the window holds of the refusal is what its panel goes by (`btw::Log::refused`).
#[test]
fn a_side_question_that_an_old_omp_refuses_between_two_lists_of_its_queue_leaves_what_waits_as_it_was_and_is_asked_again_only_by_the_person() {
    let state = Scratch::new("omp-rpc-side-between-lists");
    let folder = std::env::temp_dir();
    let (mut talk, mut log) = first_of_two_let_go(&state, &folder);
    let asked = |talk: &Talk| talk.sent.iter().filter(|line| line["method"] == "omp/btw").count();
    // omp lists none of what it was given, and the side question goes while it does.
    omp_holds(&mut talk, &[]);
    talk.says(chat::Input::Btw { question: "why was it slow?".into(), topic: None });
    assert_eq!(asked(&talk), 1, "the side question went to omp, once: {:?}", talk.sent_methods());
    omp_holds(&mut talk, &[]);
    assert_eq!(talk.engine.queued_words(), ["second"], "a list of none takes away only what omp was given");
    assert_eq!(drawn(&mut talk, &mut log), ["first", "second (waits)"], "and the side question is no row of the Thread");
    // This omp has no side questions: it refuses for good, and the log of the window holds what the panel goes by.
    talk.update(json!({"sessionUpdate": "omp_btw_refused", "recordId": null, "error": "Unknown command: btw"}));
    for event in talk.heard() {
        log.apply(event);
    }
    let refused = log.btw.refused.clone().expect("the window was told that the question was refused");
    assert_eq!((refused.seq, refused.topic, refused.lasting), (1, None, true));
    assert_eq!(talk.engine.queued_words(), ["second"], "the refusal moves nothing");
    assert_eq!(asked(&talk), 1, "and asks nothing: asking again is the person's");
    // A list that names the message that waits here shows it once, and the person asks again.
    omp_holds(&mut talk, &["second"]);
    assert_eq!(talk.engine.queued_words(), ["second"], "omp holds none of it: it is the Thread's own");
    assert_eq!(drawn(&mut talk, &mut log), ["first", "second (waits)"], "and no second row of it is made");
    talk.says(chat::Input::Btw { question: "why was it slow?".into(), topic: None });
    assert_eq!(asked(&talk), 2, "asked of omp once more, by the person: {:?}", talk.sent_methods());
    talk.update(json!({"sessionUpdate": "omp_btw_refused", "recordId": null, "error": "Unknown command: btw"}));
    for event in talk.heard() {
        log.apply(event);
    }
    assert_eq!(log.btw.refused.as_ref().map(|refused| (refused.seq, refused.lasting)), Some((2, true)), "refused the same way, and told as a second refusal");
    // The turn ends: what waited here goes once, and nothing of the side question went to the model.
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["first", "second"], "{:?}", talk.sent_methods());
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["first", "second"], "nothing goes twice: {:?}", talk.sent_methods());
    assert!(talk.engine.queued_words().is_empty());
    assert_eq!(drawn(&mut talk, &mut log), ["first", "second"]);
}

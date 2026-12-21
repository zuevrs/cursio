//! What a Thread of omp had of its access is kept through a reconnect and is the person's to give away: what omp says is not written over what the Thread had, so every reconnect is held to it again, and
//! only the message that the person presses lets one go, after which what omp has is what the Thread has and a reconnect in the same mode holds nothing. omp's card calls `plan` read-only and has no
//! statement for `default` (the start words decide), so a step between the two is never KNOWN to be narrower, whichever way it goes, and it is held as anything is that cannot be ranked. Only a card that
//! ranks both modes lets a step down pass with a word, which one test sets beside it with the card of Codex. These are Threads of omp over `omp acp`, which lists the two modes; over its RPC way omp lists
//! none (the card says so), and what its Thread has is the approval mode that the window reads from omp's config (`omp_rpc_reconnect.rs`). The agent is a stand-in that says what `omp acp` lists, and it ranks
//! nothing: what a mode allows is the card's to say. No agent runs, and nothing is kept outside the folders that each test makes.

use super::*;

/// The Thread of omp over `omp acp` (the card's line for ACP, and not `--omp-rpc`) in `folder`.
fn omp_in(folder: &Path) -> Options {
    Options { cwd: folder.to_path_buf(), ..thread_of(VendorId::Omp) }
}

/// What omp says of its modes when it is in `mode`, in the older list of modes alone.
fn omp_said(mode: &str) -> Value {
    modes_said(mode, &["default", "plan"])
}

/// What `omp acp` was recorded to say of its session, in the mode `mode`: its `mode` option and its older list of modes both name `default` and `plan`, as the card does. The model and thinking options
/// of the recording are left out: they say nothing of access.
fn omp_frame(mode: &str) -> Value {
    let mut said = fixtures::omp_non_reasoning();
    let mut option = said["configOptions"][0].clone();
    option["currentValue"] = json!(mode);
    said["sessionId"] = json!("s1");
    said["configOptions"] = json!([option]);
    said["modes"]["currentModeId"] = json!(mode);
    said
}

/// What omp's Thread last said its access was for the session `s1` in `folder`, as a window asks for it.
fn kept(state: &Scratch, folder: &Path) -> Option<String> {
    crate::acp::engine::kept_access_in(state.path(), folder, "s1", VendorId::Omp.spec().display_name)
}

#[test]
fn an_omp_thread_that_comes_back_wider_is_held_to_what_it_had_at_every_reconnect_until_the_person_says_so() {
    let state = Scratch::new("omp-reconnect-held");
    let folder = std::env::temp_dir();
    closed(&state, omp_in(&folder), omp_said("plan"), &["then this"]);
    assert_eq!(kept(&state, &folder).as_deref(), Some("plan"), "what it had is kept for the folder and the session");
    // Each reconnect finds omp in `default`, which the card has no statement for: it is not known to be as narrow as `plan`. What omp says is no word of the person's, so what the Thread had is not
    // written over, and each reconnect holds what waited.
    for round in 1..=2 {
        let mut talk = reopened(&state, omp_in(&folder), omp_said("default"));
        let told = talk.heard();
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "reconnect {round}: {told:?}");
        assert!(said[0].1, "reconnect {round}: it holds, and says so: {said:?}");
        assert!(prompts_sent(&talk).is_empty(), "reconnect {round}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(kept(&state, &folder).as_deref(), Some("plan"), "reconnect {round}: the access that omp said is not the one that the Thread had");
    }
}

#[test]
fn an_omp_thread_whose_message_the_person_let_go_in_the_wider_access_has_that_access_at_the_next_reconnect_and_nothing_is_held_or_sent() {
    let state = Scratch::new("omp-reconnect-sent");
    let folder = std::env::temp_dir();
    closed(&state, omp_in(&folder), omp_said("plan"), &["then this"]);
    let mut talk = reopened(&state, omp_in(&folder), omp_said("default"));
    let told = talk.heard();
    assert_eq!(access_notes(&told).len(), 1, "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "then this")), "what waited is shown waiting: {told:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    // The person's word: the message goes once, and the access that omp has is the one that the Thread has.
    talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
    assert_eq!(prompts_sent(&talk), ["then this"], "the message that the person pressed goes, once");
    assert_eq!(kept(&state, &folder).as_deref(), Some("default"), "and the access that they let it go on in is what the Thread has");
    drop(talk);
    // A second reconnect in the same access holds nothing, says nothing and sends nothing that went.
    let mut talk = reopened(&state, omp_in(&folder), omp_said("default"));
    let told = talk.heard();
    assert!(access_notes(&told).is_empty(), "the access that the person let it go on in is what it had: {told:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing that was sent is sent again: {:?}", talk.sent_methods());
    assert_eq!(kept(&state, &folder).as_deref(), Some("default"));
}

/// `plan` is read-only, but the card of omp has no statement for `default` (the start words decide), so a Thread that had `default` and comes up in `plan` is not known to have got narrower. What is not known
/// is held, as the step the other way round is, and the person's word is what lets a message go.
#[test]
fn an_omp_thread_that_comes_up_in_plan_after_default_is_not_known_to_be_narrower_so_it_is_held_until_the_person_lets_the_message_go() {
    let state = Scratch::new("omp-reconnect-plan-after-default");
    let folder = std::env::temp_dir();
    closed(&state, omp_in(&folder), omp_said("default"), &["then this"]);
    assert_eq!(kept(&state, &folder).as_deref(), Some("default"), "what it had is kept for the folder and the session");
    let mut talk = reopened(&state, omp_in(&folder), omp_said("plan"));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1, "it holds, and says so, though `plan` is read-only: {said:?}");
    assert!(said[0].0.contains("now works in plan") && said[0].0.contains("it had default"), "it names what it has and what it had: {said:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "then this")), "what waited is shown waiting: {told:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    assert_eq!(kept(&state, &folder).as_deref(), Some("default"), "what omp says is not written over what the Thread had");
    // The person's word: the message goes once, and the access that omp has is the one that the Thread has.
    talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
    assert_eq!(prompts_sent(&talk), ["then this"], "the message that the person pressed goes, once");
    assert_eq!(kept(&state, &folder).as_deref(), Some("plan"), "and the access that they let it go on in is what the Thread has");
    drop(talk);
    // A reconnect in `plan` again is the same access: nothing is held or said, and what went is not sent again.
    let mut talk = reopened(&state, omp_in(&folder), omp_said("plan"));
    let told = talk.heard();
    assert!(access_notes(&told).is_empty(), "the access that the person let it go on in is what it had: {told:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing that was sent is sent again: {:?}", talk.sent_methods());
    assert_eq!(kept(&state, &folder).as_deref(), Some("plan"));
}

/// The same step down for a card that ranks both of its modes and for one that cannot. Codex puts `agent-full-access` above `read-only`, so the step is known to be narrower: the Thread says so, holds
/// nothing, and its first message goes. omp has no statement for `default`, so neither step between it and `plan` is known to be narrower: each is held, the message waits, and the record stays as it was.
#[test]
fn a_step_down_that_the_card_ranks_only_tells_and_one_that_it_cannot_rank_is_held_whichever_way_it_goes() {
    let state = Scratch::new("omp-reconnect-ranked");
    let (mut talk, told) = reopens(&state, ("agent-full-access", &[]), said_in("read-only", &[]));
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "ranked: {told:?}");
    assert!(!said[0].1, "ranked: it is known to be narrower, so it only tells: {said:?}");
    say(&mut talk, "go");
    assert_eq!(prompts_sent(&talk), ["go"], "ranked: the first message goes");
    let folder = std::env::temp_dir();
    for (had, now) in [("default", "plan"), ("plan", "default")] {
        let state = Scratch::new(&format!("omp-reconnect-unranked-{had}"));
        closed(&state, omp_in(&folder), omp_said(had), &[]);
        let mut talk = reopened(&state, omp_in(&folder), omp_said(now));
        let told = talk.heard();
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "{had} to {now}: {told:?}");
        assert!(said[0].1, "{had} to {now}: it is not known to be narrower, so it holds and says so: {said:?}");
        say(&mut talk, "go");
        assert!(prompts_sent(&talk).is_empty(), "{had} to {now}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["go"], "{had} to {now}: the message waits for the person");
        assert_eq!(kept(&state, &folder).as_deref(), Some(had), "{had} to {now}: what omp says is not written over what the Thread had");
    }
}

/// What `omp acp` was recorded to say, `Default` and `Plan` as its `mode` option and its list of modes both word them, is held the same way as the stand-in's: the card rates the two by their ids, and the
/// ids are what the recording and the stand-in share.
#[test]
fn the_recorded_listing_of_omp_acp_is_held_between_default_and_plan_whichever_way_it_goes() {
    let folder = std::env::temp_dir();
    let named = |mode: &str| if mode == "plan" { "Plan" } else { "Default" };
    for (had, now) in [("default", "plan"), ("plan", "default")] {
        let state = Scratch::new(&format!("omp-reconnect-recorded-{had}"));
        closed(&state, omp_in(&folder), omp_frame(had), &["then this"]);
        assert_eq!(kept(&state, &folder).as_deref(), Some(had), "{had} to {now}: what it had is kept for the folder and the session");
        let mut talk = reopened(&state, omp_in(&folder), omp_frame(now));
        let told = talk.heard();
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "{had} to {now}: {told:?}");
        assert!(said[0].1, "{had} to {now}: it is not known to be narrower, so it holds and says so: {said:?}");
        assert!(said[0].0.contains(&format!("now works in {}; it had {}", named(now), named(had))), "{had} to {now}: it names the modes as omp words them: {said:?}");
        assert!(prompts_sent(&talk).is_empty(), "{had} to {now}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(kept(&state, &folder).as_deref(), Some(had), "{had} to {now}: what omp says is not written over what the Thread had");
    }
}

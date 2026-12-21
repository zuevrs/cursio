//! What a Thread of omp had of its access is kept through a reconnect that comes up wider, and is the person's to give away: what omp says is not written over what the Thread had, so a second
//! reconnect is held to it again, and only the message that the person presses lets one go, after which the wider access is what the Thread has and a reconnect in it holds nothing. omp's modes are
//! `plan` and `default`, and its card rates the first as the narrower. The agent is a stand-in that says what omp's protocol lists; no agent runs, and nothing is kept outside the folders that each test makes.

use super::*;

/// The Thread of omp in `folder`.
fn omp_in(folder: &Path) -> Options {
    Options { cwd: folder.to_path_buf(), ..thread_of(VendorId::Omp) }
}

/// What omp says of its modes when it is in `mode`.
fn omp_said(mode: &str) -> Value {
    modes_said(mode, &["default", "plan"])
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
    // Each reconnect finds omp in `default`, which is wider. What omp says is no word of the person's: what the Thread had is not written over, so each reconnect holds what waited.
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
    drop(talk);
    // One that comes up narrower says only what got narrower, and holds nothing: no word of the person's is asked for a safer access.
    let mut talk = reopened(&state, omp_in(&folder), omp_said("plan"));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(!said[0].1, "it only tells: {said:?}");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    assert_eq!(kept(&state, &folder).as_deref(), Some("plan"));
}

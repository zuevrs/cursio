//! Speaking over the voice, typed and spoken turns in one Thread, and the difference between finishing a reply and ending a conversation: each as the window runs them, with the stand-ins of
//! the devices. Nothing is heard, said aloud or sent to an agent.

use super::*;

/// A spoken turn with the agent, whole, up to the answer that is being said: the voice has it, and the person's turn has not come.
fn up_to_the_answer(cx: &mut TestAppContext, who: &str, agent: Agent) -> Scene {
    let s = scene(cx, who, true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    s.a_turn(cx, agent, WORDS, REPLY);
    s.at(cx, 3000);
    assert_eq!(s.phase(cx), Phase::Speaking, "{who}");
    s
}

/// Speaking over the voice: it is cut at the press, the microphone opens in the same breath, a late word about the cut voice changes nothing, and the next phrase is heard from its first word.
fn speaking_over_the_voice(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let s = up_to_the_answer(cx, who, agent);
    let voice = s.voice.borrow().last();
    s.key(cx, 3500, true);
    assert!(s.voice.borrow().stopped.contains(&voice), "{who}: the voice was cut at the press");
    assert_eq!(s.phase(cx), Phase::Listening, "{who}: and the microphone is open in the same breath");
    assert_eq!(s.mic.borrow().opened.len(), 2, "{who}");
    assert_eq!(s.stops_told(), 0, "{who}: speaking over the voice does not stop the agent's work");
    // The system tells, late, that the voice was cut: it is no news to the talk that began over it.
    s.voice.borrow_mut().ended.push((voice, Spoke::Cut));
    s.at(cx, 3550);
    assert_eq!(s.phase(cx), Phase::Listening, "{who}");
    let capture = s.mic.borrow().last();
    s.hears("and then the lint");
    s.at(cx, 3900);
    s.key(cx, 4400, false);
    s.said("and then the lint");
    s.at(cx, 4500);
    assert_eq!(spoken(), vec![WORDS.to_string(), "and then the lint".to_string()], "{who}: the whole of the second phrase went, from its first word, as a message of its own");
    assert!(!s.mic.borrow().cancelled.contains(&capture), "{who}");
}

#[gpui_kit::test]
fn speaking_over_the_voice_of_claude_code_cuts_it_and_hears_the_next_words_whole(cx: &mut TestAppContext) {
    speaking_over_the_voice(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn speaking_over_the_voice_of_codex_cuts_it_and_hears_the_next_words_whole(cx: &mut TestAppContext) {
    speaking_over_the_voice(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn speaking_over_the_voice_of_omp_cuts_it_and_hears_the_next_words_whole(cx: &mut TestAppContext) {
    speaking_over_the_voice(cx, AGENTS[2].0, AGENTS[2].1);
}

#[gpui_kit::test]
fn a_hands_free_voice_that_was_cut_gives_the_microphone_back_after_a_moment_and_the_next_phrase_is_whole(cx: &mut TestAppContext) {
    let s = a_phrase_that_waits(cx, "Codex");
    s.at(cx, 4900);
    s.said(WORDS);
    s.at(cx, 5000);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 5200);
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 5500);
    assert_eq!(s.phase(cx), Phase::Speaking);
    let voice = s.voice.borrow().last();
    s.press(cx, 6000, CallPanelEvent::StopSpeaking);
    assert!(s.voice.borrow().stopped.contains(&voice), "the voice was cut");
    assert_eq!(s.stops_told(), 0, "the agent was not asked to stop");
    assert_eq!(s.mic.borrow().opened.len(), 1, "the microphone waits for a moment: the room still rings");
    // The voice never says that it was cut: the microphone opens when its moment has come all the same.
    let after_cut = crate::voice::turns::Config::default().timing.after_cut.as_millis() as u64;
    s.at(cx, 6000 + after_cut + 50);
    assert_eq!(s.mic.borrow().opened.len(), 2, "it listens again, as it was asked to");
    assert_eq!(s.phase(cx), Phase::Listening);
    s.hears("do the second one");
    s.at(cx, 6000 + after_cut + 550);
    s.at(cx, 6000 + after_cut + 1850);
    let shown = s.snapshot(cx);
    assert_eq!((shown.phase, shown.words.as_str()), (Phase::Pending, "do the second one"), "the phrase that waits to go is the whole of what was said");
}

#[gpui_kit::test]
fn a_voice_that_never_says_it_is_done_is_let_go_of_and_the_person_can_talk_again(cx: &mut TestAppContext) {
    let s = up_to_the_answer(cx, "Claude Code", Agent::Claude);
    let voice = s.voice.borrow().last();
    s.at(cx, 80_000);
    assert!(s.voice.borrow().stopped.contains(&voice), "a voice that is quiet for too long is let go of");
    assert_eq!(s.phase(cx), Phase::Idle);
    s.talk(cx, 81_000, 82_500, "next one");
    assert_eq!(spoken(), vec![WORDS.to_string(), "next one".to_string()]);
}

// ---- typed and spoken turns ---------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_message_typed_between_spoken_turns_is_neither_read_aloud_nor_sent_again(cx: &mut TestAppContext) {
    let s = up_to_the_answer(cx, "Claude Code", Agent::Claude);
    s.voice_ends(cx, 9000);
    assert_eq!(s.phase(cx), Phase::Idle);
    // The person types a message in the Thread and the agent answers it: the conversation has no part in either.
    s.agent_says(cx, PANE, fixtures::turn_of(Agent::Claude, "what about the docs", "The docs are fine."));
    s.at(cx, 12_000);
    assert_eq!(s.voice.borrow().said.len(), 1, "an answer to a typed message is not read aloud by the conversation");
    assert_eq!(spoken().len(), 1, "and nothing of it was sent again");
    assert_eq!(s.phase(cx), Phase::Idle);
    // The next spoken turn is the conversation's again, and its answer is the one that is read.
    s.talk(cx, 13_000, 14_500, "and the lint");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 14_700);
    s.a_turn(cx, Agent::Claude, "and the lint", "Lint is clean.");
    s.at(cx, 15_000);
    assert_eq!(s.voice.borrow().said.len(), 2);
    assert_eq!(s.voice.borrow().said[1].1, "Lint is clean.");
    assert_eq!(spoken(), vec![WORDS.to_string(), "and the lint".to_string()]);
}

// ---- finishing a reply, pausing and ending ------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn finishing_a_reply_is_not_ending_the_conversation_and_ending_it_lets_go_of_the_microphone_and_leaves_the_agent_alone(cx: &mut TestAppContext) {
    let s = up_to_the_answer(cx, "Codex", Agent::Codex);
    // Stopping the voice leaves the conversation on.
    s.press(cx, 3200, CallPanelEvent::StopSpeaking);
    assert!(s.seat_is(cx).is_some(), "the conversation goes on");
    assert_eq!(s.phase(cx), Phase::Idle);
    assert!(s.strip_in(cx, PANE).is_some(), "and its strip stays");
    s.key(cx, 4000, true);
    let capture = s.mic.borrow().last();
    s.press(cx, 4500, CallPanelEvent::End);
    assert!(s.mic.borrow().cancelled.contains(&capture), "ending lets go of the microphone");
    assert_eq!(s.seat_is(cx), None);
    assert!(s.strip_in(cx, PANE).is_none());
    assert_eq!(s.stops_told(), 0, "ending a conversation does not stop the agent's work either");
}

#[gpui_kit::test]
fn pausing_lets_go_of_the_microphone_and_resuming_listens_again(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    let id = s.mic.borrow().last();
    s.press(cx, 1500, CallPanelEvent::Pause);
    assert!(s.mic.borrow().cancelled.contains(&id), "pausing lets go of the microphone");
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Person)));
    s.at(cx, 9000);
    assert_eq!(s.mic.borrow().opened.len(), 1, "nothing is heard while it stands still");
    s.press(cx, 9500, CallPanelEvent::Resume);
    s.at(cx, 9700);
    assert_eq!(s.mic.borrow().opened.len(), 2, "a hands-free conversation listens again when it is resumed");
    assert_eq!(s.phase(cx), Phase::Listening);
}

#[gpui_kit::test]
fn a_microphone_that_the_system_refuses_says_why_and_the_press_after_it_is_allowed_goes_through(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.mic.borrow_mut().access = crate::speech::Access::Refused("the microphone is off".into());
    s.key(cx, 1000, true);
    s.at(cx, 1100);
    assert!(s.mic.borrow().opened.is_empty(), "nothing opens while the system says no");
    assert!(matches!(s.snapshot(cx).notice, Some(crate::voice::turns::Notice::Failed(_))), "the person is told why: {:?}", s.snapshot(cx).notice);
    assert!(spoken().is_empty(), "and nothing is sent");
    s.key(cx, 1200, false);
    // MENDED TO THE NEW FACT: a refused microphone used to leave the conversation ready to be held again at once, so that the next press went through. It stands still now (`Paused`, with the way
    // to the system's settings and the way that goes on), and a key that is pressed over a conversation that stands still does nothing. Allowed in System Settings, the person goes on with the
    // button that the strip gives (`Resume`), and then the next press goes through, and nothing that was typed or kept was touched on the way.
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Permission)), "it stands still, and says so: {:?}", s.phase(cx));
    s.mic.borrow_mut().access = crate::speech::Access::Ready;
    s.press(cx, 5000, CallPanelEvent::Resume);
    assert!(matches!(s.phase(cx), Phase::Idle), "it goes on: {:?}", s.phase(cx));
    s.talk(cx, 6000, 7500, WORDS);
    assert_eq!(spoken(), vec![WORDS.to_string()]);
}

// ---- a conversation that nothing can go on with is not in the way of another Thread -----------------------------------------------------------------

/// The person goes to the Thread of `pane` and asks at its microphone for a conversation.
fn begin_in(s: &Scene, cx: &mut TestAppContext, pane: PaneId) {
    s.go_to(cx, pane);
    ask(cx, &s.o, move |shell, window, cx| {
        let workspace = shell.local();
        shell.begin_call(&workspace, pane, false, window, cx);
    });
}

#[gpui_kit::test]
fn a_conversation_whose_thread_was_closed_does_not_keep_another_thread_from_beginning_its_own(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    ask(cx, &s.o, |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(PANE, window, cx));
    });
    s.at(cx, 800);
    assert!(matches!(s.phase(cx), Phase::Ended(End::ThreadClosed)), "{:?}", s.phase(cx));
    // The strip that could have dismissed it stood in the Thread that is gone: it is not left to tell the next Thread that a call is on.
    begin_in(&s, cx, OTHER);
    assert_eq!(s.seat_is(cx), Some(OTHER), "the other Thread has a conversation of its own");
    assert!(s.strip_in(cx, OTHER).is_some(), "and its strip");
}

#[gpui_kit::test]
fn a_conversation_that_stands_still_is_kept_for_its_thread_and_another_thread_is_told_so(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    s.press(cx, 400, CallPanelEvent::Pause);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Person)));
    // One that stands still can be resumed where it is: it is not taken from its Thread.
    begin_in(&s, cx, OTHER);
    assert_eq!(s.seat_is(cx), Some(PANE));
    assert_eq!(s.strip_in(cx, OTHER), None);
    let said = s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notice_text_for_test());
    assert!(said.is_some_and(|text| text.contains("Codex")), "the person is told which agent the call is with");
}

#[gpui_kit::test]
fn an_explanation_that_nobody_answered_does_not_keep_another_thread_from_beginning_a_conversation(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    assert!(matches!(s.model(cx).what, What::Intro { .. }), "the explanation is up");
    begin_in(&s, cx, OTHER);
    assert_eq!(s.seat_is(cx), Some(OTHER), "the Thread that was asked for now has it");
    assert_eq!(s.strip_in(cx, PANE), None, "and nothing of the explanation that was left is still shown");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0, "no microphone was asked for on the way");
}

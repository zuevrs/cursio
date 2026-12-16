//! Dictation, a text conversation and a native call are three things. Only the third needs a word of the agent, and nothing that is not that word makes it.

use super::*;

#[test]
fn the_three_kinds_stand_on_three_different_things() {
    let view = view_of(&claude_said(), &Live::idle());
    assert_eq!(view.dictation, Ability::Confirmed(Evidence::Ours));
    assert_eq!(view.conversation, Ability::Confirmed(Evidence::Ours));
    assert!(!view.native_call.is_confirmed());
    // Each kind has its own action and its own answer: one is never read for another.
    let kinds = [Action::Dictation, Action::Conversation, Action::NativeCall];
    assert_eq!(kinds.map(|action| view.get(action)), [view.dictation, view.conversation, view.native_call]);
}

#[test]
fn dictation_needs_no_agent_up_and_a_conversation_needs_the_thread_to_take_text() {
    // Dictation puts words in a field and sends nothing: an agent that is starting or a line that is down does not stop it.
    let down = view_of(&claude_said(), &Live { line: false, ..Live::idle() });
    assert_eq!(down.dictation, Ability::Confirmed(Evidence::Ours));
    assert_eq!(down.conversation.blocked_by(), Some(Block::Line));
    let starting = view_of(&claude_said(), &Live { ready: false, ..Live::idle() });
    assert_eq!(starting.dictation, Ability::Confirmed(Evidence::Ours));
    assert_eq!(starting.conversation.blocked_by(), Some(Block::Starting));
    // With no agent, or a program that ended, there is nothing to put words to.
    assert_eq!(view_of(&claude_said(), &Live { over: true, ..Live::idle() }).dictation.blocked_by(), Some(Block::Over));
    assert_eq!(view_of(&claude_said(), &Live { agentless: true, ..Live::idle() }).dictation.blocked_by(), Some(Block::NoAgent));
}

#[test]
fn a_text_conversation_is_for_the_agents_whose_reply_is_told_apart_and_for_no_other() {
    for id in VendorId::ALL {
        let view = view_of(&silent(id.spec().key), &Live::idle());
        if tells_its_reply_apart(id) {
            assert_eq!(view.conversation, Ability::Confirmed(Evidence::Ours), "{id:?}");
        } else {
            assert_eq!(view.conversation, Ability::Unsupported(Evidence::Ours), "{id:?}");
        }
    }
    assert_eq!(view_of(&Said::default(), &Live::idle()).conversation, Ability::Unknown);
}

#[test]
fn an_audio_block_that_the_agent_takes_in_a_message_is_a_file_and_not_a_call() {
    for id in VendorId::ALL {
        let key = id.spec().key;
        let with = view_of(&Said { audio: true, ..silent(key) }, &Live::idle());
        let without = view_of(&silent(key), &Live::idle());
        assert_eq!(with.native_call, without.native_call, "{key}: the audio block changed the answer");
        assert!(!with.native_call.is_confirmed(), "{key}");
    }
}

#[test]
fn no_brand_no_protocol_name_and_nothing_an_agent_says_of_its_surface_makes_a_call() {
    // Whatever an agent calls itself, however it is reached and whatever it declares at the start, no native call is there to be placed.
    for id in VendorId::ALL {
        for route in [Route::Acp, Route::OmpRpc, Route::Bridge] {
            let everything = Said {
                name: "realtime audio voice call".into(),
                version: "live".into(),
                route,
                load: true,
                resume: true,
                fork: Fork::Session,
                image: true,
                audio: true,
                embedded: true,
                steering: true,
                prompt_in_turn: true,
                whole_in_turn: true,
                ..silent(id.spec().key)
            };
            let call = view_of(&everything, &Live::idle()).native_call;
            assert!(!call.is_confirmed() && !call.confirmed_in_principle(), "{id:?} over {route:?}: {call:?}");
        }
    }
}

#[test]
fn the_three_agents_that_were_looked_at_have_no_native_call_by_record_and_the_rest_by_not_knowing() {
    for id in [VendorId::Claude, VendorId::Codex, VendorId::Omp] {
        assert_eq!(view_of(&silent(id.spec().key), &Live::idle()).native_call, Ability::Unsupported(Evidence::Recorded), "{id:?}");
    }
    for id in VendorId::ALL.into_iter().filter(|id| !matches!(id, VendorId::Claude | VendorId::Codex | VendorId::Omp)) {
        assert_eq!(view_of(&silent(id.spec().key), &Live::idle()).native_call, Ability::Unknown, "{id:?}");
    }
}

#[test]
fn an_unknown_native_call_is_no_call_for_a_reader_that_places_calls_only_on_a_confirmed_one() {
    let unknown = view_of(&Said { run: 1, ..Said::default() }, &Live::idle()).native_call;
    assert_eq!(unknown, Ability::Unknown);
    assert!(!unknown.is_confirmed(), "only a confirmed answer places a call");
}

//! A hands-free call, from its first moment to the person's own word that ends it, in a Thread that was lent a window before the call began: the first phrase goes once and the agent works the window
//! with it, its reply is said once, a second phrase that the recognizer shows and does not finish is kept in sight and sent by nothing, the window is held back from nobody for it, and the person's
//! request to hang up is no message for the agent: the call ends, the words that waited are the Thread's to keep over its field, the note in the field is as it was, and what is told after the end is
//! nobody's. The engine is the real one with stand-ins for the microphone, the voice and the clock, and the controller of the window is the rig's (`attended::rig::ALONE`). Not run here: a real
//! recognizer that ends a talk empty, a real voice, the station that tells whether the client of the agent has the tool (the stand has none, so the wait for it never begins), a native window.

use super::first_words_left::comes_out_empty;
use super::gear::ScratchConfig;
use super::joinflow::messages_told;
use super::screen_words::{Installed, named};
use super::*;
use crate::screen::attended::Authority;
use crate::testkit::screen::attended::{ALONE, Rig as Screen};
use crate::unpoisoned::Locked as _;
use crate::voice::turns::{KeptWhy, Mode};

/// What the recognizer tells of the first phrase as it goes: the time since the person began, and the words so far.
const ORDER_AS_HEARD: [(u64, &str); 2] = [(200, "run the"), (700, WORDS)];
/// The words that the recognizer shows of the second phrase, and shows still until it is asked for its last, which it does not give.
const SECOND: &str = "now the docs please";
/// What the person says to end the call.
const HANG_UP: &str = "End the call.";
/// What a person types in the field of the Thread before the call and leaves there.
const DRAFT: &str = "a note of my own";

#[gpui_kit::test]
fn a_hands_free_call_whose_second_phrase_comes_out_empty_ends_by_the_persons_voice_with_no_further_prompt(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let thread = named(&s, cx, PANE);
    // The window is lent to the Thread before the call, and the field of the Thread holds a note that the call never touches.
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    s.writes(cx, PANE, DRAFT);
    let draft = s.draft_in(cx, PANE);

    // 1. The call is hands-free: it listens from its first moment, with no key held.
    s.begin(cx, true);
    assert_eq!((s.snapshot(cx).mode, s.phase(cx), s.mic.borrow().opened.len()), (Mode::HandsFree, Phase::Listening, 1), "it listens at once, with a microphone of its own");

    // 2. The first phrase goes once, to the Thread of the call, and the agent takes it up and works the window that was lent: nothing the person said holds it back.
    let went = s.speaks_free(cx, 500, &ORDER_AS_HEARD, WORDS, 40_000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the first phrase went once");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, went + 400);
    assert_eq!(s.phase(cx), Phase::Waiting, "the agent is at work");
    let seen = screen.look(&thread, &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    let saved = screen.click(&thread, &grant, &seen["frame"], "Save");
    assert_eq!(saved["ok"], true, "the agent works the window that was lent before the call: {saved}");
    assert_eq!(screen.fake.pauses(), 0, "nothing told the window to hold back");

    // 3. The agent answers, the reply is said once and whole, and when the voice has said it the call listens again.
    s.a_turn(cx, AGENTS[1].1, WORDS, REPLY);
    s.at(cx, went + 700);
    assert_eq!(s.phase(cx), Phase::Speaking, "the reply is being said");
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()], "the reply of the agent, all of it, once");
    s.voice_ends(cx, went + 5000);
    s.beats_until(cx, went + 5100, went + 7000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, 2), "the microphone is open again for the person's turn");

    // 4. The second phrase: the recognizer shows its words and shows them still, and when it is asked for its last words it says none. Nothing is sent for it, the words stay in sight as text and are
    // not a phrase that was said, the window is held back from nobody, and the call listens again.
    let second = s.mic.borrow().last();
    s.hears(SECOND);
    s.at(cx, went + 7100);
    let ended = comes_out_empty(&s, cx, second, went + 7100);
    let kept = s.snapshot(cx).kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((SECOND.to_string(), KeptWhy::Partial)), "what was heard is kept as text to write over");
    assert_eq!(spoken(), vec![WORDS.to_string()], "nothing was sent for the second phrase: {:?}", spoken());
    let looked = screen.look(&thread, &grant);
    assert_eq!(looked["ok"], true, "a talk that came to nothing holds the window back from nobody: {looked}");
    assert_eq!(screen.fake.pauses(), 0);
    s.beats_until(cx, ended + 100, ended + 400);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, 3), "the call listens again, and the words stay in sight");

    // 5. The person says that the call is to end. It is no message for the agent, whatever waits in sight: the call is over, and what waited is the Thread's to keep over its field.
    let third = s.mic.borrow().last();
    let over = s.speaks_free(cx, ended + 500, &[(200, "end the call")], HANG_UP, ended + 12_000);
    assert_eq!(s.seat_is(cx), None, "the call is over");
    assert_eq!(spoken(), vec![WORDS.to_string()], "no further prompt went to the agent: {:?}", spoken());
    let mine = Some(synthetic_session(&s.who, s.number * 10 + PANE));
    assert_eq!(messages_told(), vec![(mine, WORDS.to_string())], "one message in all, to the Thread of the call, once");
    assert_eq!(s.held_over(cx, PANE).as_deref(), Some(SECOND), "the words that waited are kept over the field for the person to put in or let go of");
    assert_eq!(s.draft_in(cx, PANE), draft, "and the note in the field is as it was");
    assert_eq!(s.strip_in(cx, PANE), None, "the strip went with the call");
    assert_eq!(s.ended_in(cx, PANE).iter().map(|line| line.messages).collect::<Vec<_>>(), vec![1], "the line that the call left counts its one message");
    assert_eq!(screen.fake.pauses(), 0, "and the window was held back from nobody by any of it");

    // 6. A call that is over listens to nothing and says nothing: what the recognizer is late with and what the agent goes on to tell are nobody's.
    let (mics, said) = (s.mic.borrow().opened.len(), s.voice.borrow().said.len());
    s.mic.borrow_mut().events.push(MicEvent::Heard(third, Heard::Said("and one more thing".into())));
    s.agent_says(cx, PANE, fixtures::turn_of(AGENTS[1].1, WORDS, "Late."));
    s.beats_until(cx, over + 100, over + 400);
    assert_eq!((spoken().len(), s.voice.borrow().said.len(), s.mic.borrow().opened.len()), (1, said, mics), "a call that is over sends nothing, says nothing and listens to nothing");
    assert_eq!((s.stops_told(), s.answers_told()), (0, 0), "the agent was never stopped or answered by the call");
}

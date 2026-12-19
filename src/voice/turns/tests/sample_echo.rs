//! What a hands-free microphone makes of the sentence that the voice was asked to say (`Turns::sample`) when the room gives it back. That sentence is short in most languages, three or four
//! words, and the comparison that tells a reply's echo needs six (`echo::is_echo`), so a sentence that came back was taken for the person's words and sent to the agent. The conversation here is the
//! real one, over stand-ins for the microphone and the voice, with the words of every sentence that the product has (`sample.tsv`): what a real room, recognizer or voice gives back is not in them.

use super::super::*;
use super::fixtures::*;
use crate::speech::Heard;

/// The sentences that a voice is tried by, one to a language, as the product has them: a language code and the sentence.
const SENTENCES: &str = include_str!("../../sample.tsv");

/// What a person may say, and mean, soon after the voice was tried. Russian is written as a source must write it (no Cyrillic in a source): "yes", "run the tests", "so, go on", and a question
/// that differs from the sentence of the voice in its first word alone ("how will the answers sound", for "so will the answers sound").
const RU_YES: &str = "\u{414}\u{430}";
const RU_RUN_THE_TESTS: &str = "\u{417}\u{430}\u{43f}\u{443}\u{441}\u{442}\u{438} \u{442}\u{435}\u{441}\u{442}\u{44b}";
const RU_SO_GO_ON: &str = "\u{422}\u{430}\u{43a}, \u{43f}\u{440}\u{43e}\u{434}\u{43e}\u{43b}\u{436}\u{430}\u{439}";
const RU_HOW_WILL_THEY_SOUND: &str = "\u{41a}\u{430}\u{43a} \u{431}\u{443}\u{434}\u{443}\u{442} \u{437}\u{432}\u{443}\u{447}\u{430}\u{442}\u{44c} \u{43e}\u{442}\u{432}\u{435}\u{442}\u{44b}";

fn shipped() -> Vec<(&'static str, &'static str)> {
    SENTENCES.lines().filter_map(|line| line.split_once('\t')).collect()
}

fn sentence(language: &str) -> &'static str {
    shipped().into_iter().find(|(code, _)| *code == language).map(|(_, words)| words).expect("the product has a sentence for the language")
}

fn words_of(sentence: &str) -> Vec<&str> {
    sentence.split_whitespace().collect()
}

/// A hands-free call that listens, has the sentence said to it with the microphone shut, and listens again after it: the moment that the microphone is open again.
fn after_the_sentence(sentence: &str) -> (Rig, u64) {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    assert!(rig.turns.listen(rig.at(0)).is_none());
    assert!(rig.turns.sample(sentence, rig.at(200)), "the call says it");
    rig.voice_done(1500, Spoke::Finished);
    assert!(rig.turns.tick(rig.at(2300)).is_none());
    assert_eq!(rig.snap(2300).phase, Phase::Listening, "the room has had its moment, and the call listens again");
    (rig, 2300)
}

/// What the call does with a phrase that is said to it from the moment `from` that its microphone is open: the words as they come, the pause that ends it, and the last words of the
/// recognizer, which are what goes. The phrase is what the call hands to the Thread, or nothing where it was let go of.
fn said_at(rig: &mut Rig, from: u64, words: &str) -> Option<Submission> {
    assert!(rig.hear(from + 500, Heard::Words(words.into())).is_none());
    assert!(rig.turns.tick(rig.at(from + 1700)).is_none(), "the pause that ends it has begun");
    assert!(rig.turns.tick(rig.at(from + 3700)).is_none(), "and nothing goes before the last words come");
    rig.hear(from + 3800, Heard::Said(words.into()))
}

/// Whether the phrase was taken for the voice's own, as it should be: nothing went, the person is told so, and the call listens on. What is wrong with it, where something is.
fn dropped(rig: &Rig, sent: &Option<Submission>, at: u64) -> Result<(), String> {
    if let Some(sent) = sent {
        return Err(format!("went to the agent as {:?}", sent.text));
    }
    let shown = rig.snap(at);
    if shown.notice != Some(Notice::Echo) {
        return Err(format!("was let go of with {:?} and not as the voice's own", shown.notice));
    }
    if !shown.armed {
        return Err("was the voice's own, and the call stopped listening".to_string());
    }
    Ok(())
}

#[test]
fn a_sentence_that_the_open_microphone_hears_back_whole_is_the_voice_and_never_sent() {
    let mut wrong = Vec::new();
    for (language, sentence) in shipped() {
        let (mut rig, from) = after_the_sentence(sentence);
        let sent = said_at(&mut rig, from, sentence);
        if let Err(why) = dropped(&rig, &sent, from + 3800) {
            wrong.push(format!("{language} {sentence:?} {why}"));
        }
    }
    assert!(wrong.is_empty(), "the voice's own words were taken for the person's in {} of {} languages: {wrong:#?}", wrong.len(), shipped().len());
}

#[test]
fn a_sentence_that_comes_back_with_its_first_or_last_word_lost_is_the_voice_too() {
    let mut wrong = Vec::new();
    for (language, sentence) in shipped() {
        let words = words_of(sentence);
        if words.len() < 4 {
            continue;
        }
        for (what, kept) in [("first word lost", &words[1..]), ("last word lost", &words[..words.len() - 1])] {
            let (mut rig, from) = after_the_sentence(sentence);
            let heard = kept.join(" ");
            let sent = said_at(&mut rig, from, &heard);
            if let Err(why) = dropped(&rig, &sent, from + 3800) {
                wrong.push(format!("{language}, {what}, {heard:?} {why}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_sentence_that_comes_back_is_the_voice_for_as_long_as_a_reply_would_be_and_no_longer() {
    let russian = sentence("ru");
    // The voice was done at 1500 and a reply's own words are looked for for ten seconds after it: a phrase that goes by 11 000 is in them.
    let (mut rig, from) = after_the_sentence(russian);
    assert_eq!(from, 2300);
    let sent = said_at(&mut rig, 7200, russian);
    assert_eq!(dropped(&rig, &sent, 11_000), Ok(()), "inside the time that its own words are looked for");
    // The same words that go after that time are the person's: a person who says them again means them.
    let (mut rig, _) = after_the_sentence(russian);
    let sent = said_at(&mut rig, 8200, russian).expect("outside that time they go");
    assert_eq!(sent.text, russian);
    assert_ne!(rig.snap(12_000).notice, Some(Notice::Echo));
}

#[test]
fn the_sentence_said_again_is_looked_for_again_from_the_end_of_that_one_and_no_further() {
    let russian = sentence("ru");
    let again = |rig: &mut Rig| {
        assert!(rig.turns.sample(russian, rig.at(3000)), "the person asks again while the microphone only waits");
        rig.voice_done(4300, Spoke::Finished);
        assert!(rig.turns.tick(rig.at(5100)).is_none());
        assert_eq!(rig.snap(5100).phase, Phase::Listening);
    };
    // The first time was done at 1500, and a phrase that goes at 12 000 is past ten seconds from it and not from the second, which was done at 4300.
    let (mut rig, _) = after_the_sentence(russian);
    again(&mut rig);
    let sent = said_at(&mut rig, 8200, russian);
    assert_eq!(dropped(&rig, &sent, 12_000), Ok(()), "it is the last time that counts");
    // Past ten seconds from the second, the same words are the person's.
    let (mut rig, _) = after_the_sentence(russian);
    again(&mut rig);
    let sent = said_at(&mut rig, 11_000, russian).expect("outside that time they go");
    assert_eq!(sent.text, russian);
}

#[test]
fn a_sentence_that_the_person_cut_short_is_not_given_back_to_the_agent_and_what_they_say_next_goes() {
    let russian = sentence("ru");
    let cut = || {
        let mut rig = Rig::new(Agent::Claude, hands_free_config());
        assert!(rig.turns.listen(rig.at(0)).is_none());
        assert!(rig.turns.sample(russian, rig.at(200)));
        let said = rig.voice.borrow().last();
        assert!(rig.turns.interrupt(rig.at(600)).is_none());
        assert_eq!(rig.voice.borrow().stopped, vec![said], "the voice is stopped, as it always is");
        assert!(rig.turns.tick(rig.at(1000)).is_none());
        assert_eq!(rig.snap(1000).phase, Phase::Listening, "and the call listens again after the moment that a cut gives the room");
        rig
    };
    // What came of it that is a copy of what was said is the voice's, for as long as it is for a sentence that was said to its end.
    let mut rig = cut();
    let beginning = words_of(russian)[..3].join(" ");
    let sent = said_at(&mut rig, 1000, &beginning);
    assert_eq!(dropped(&rig, &sent, 4800), Ok(()), "{beginning:?}");
    // What the person says is theirs.
    let mut rig = cut();
    let sent = said_at(&mut rig, 1000, RU_RUN_THE_TESTS).expect("what they say goes");
    assert_eq!(sent.text, RU_RUN_THE_TESTS);
}

#[test]
fn short_phrases_of_the_person_right_after_the_sentence_still_go() {
    let cases: [(&str, &[&str]); 2] = [
        (sentence("ru"), &[RU_YES, RU_RUN_THE_TESTS, RU_SO_GO_ON, RU_HOW_WILL_THEY_SOUND]),
        (sentence("en"), &["Yes please", "Run the tests", "This is fine", "How will replies sound"]),
    ];
    for (tried, phrases) in cases {
        for phrase in phrases {
            let (mut rig, from) = after_the_sentence(tried);
            let sent = said_at(&mut rig, from, phrase).unwrap_or_else(|| panic!("{phrase:?} was let go of after {tried:?}: {:?}", rig.snap(from + 3800).notice));
            assert_eq!(sent.text, *phrase, "it goes as it was said");
            assert_ne!(rig.snap(from + 3800).notice, Some(Notice::Echo), "{phrase:?}");
        }
    }
}

#[test]
fn a_phrase_that_has_the_sentence_in_it_and_more_of_the_persons_own_goes() {
    let russian = sentence("ru");
    let (mut rig, from) = after_the_sentence(russian);
    let own = format!("{} {RU_RUN_THE_TESTS}", russian.trim_end_matches('.'));
    let sent = said_at(&mut rig, from, &own).expect("the person said something besides the sentence");
    assert_eq!(sent.text, own);
}

#[test]
fn the_sentence_said_by_the_person_when_the_voice_was_not_tried_is_theirs() {
    for (language, sentence) in shipped() {
        let mut rig = Rig::new(Agent::Claude, hands_free_config());
        assert!(rig.turns.listen(rig.at(0)).is_none());
        let sent = said_at(&mut rig, 0, sentence).unwrap_or_else(|| panic!("{language}: nothing was played, and what was said was let go of"));
        assert_eq!(sent.text, sentence, "{language}");
    }
}

#[test]
fn a_sentence_that_the_voice_could_not_say_is_not_waited_for_to_come_back() {
    // The ones that a reply's comparison cannot tell (fewer than six words) are the ones that this is about.
    for (language, sentence) in shipped().into_iter().filter(|(_, sentence)| words_of(sentence).len() < 6) {
        let mut rig = Rig::new(Agent::Claude, hands_free_config());
        assert!(rig.turns.listen(rig.at(0)).is_none());
        rig.voice.borrow_mut().refuse = Some(NoVoice::Unavailable);
        rig.turns.sample(sentence, rig.at(200));
        assert_eq!(rig.snap(200).notice, Some(Notice::NoVoice(NoVoice::Unavailable)), "{language}");
        assert!(rig.voice.borrow().said.is_empty(), "{language}: nothing was said");
        assert!(rig.turns.tick(rig.at(1000)).is_none());
        assert_eq!(rig.snap(1000).phase, Phase::Listening, "{language}");
        let sent = said_at(&mut rig, 1000, sentence).unwrap_or_else(|| panic!("{language}: nothing was played, and what was said was let go of"));
        assert_eq!(sent.text, sentence, "{language}");
    }
}

#[test]
fn a_key_that_is_held_is_the_person_whatever_it_says() {
    let russian = sentence("ru");
    let mut rig = Rig::new(Agent::Claude, Config::default());
    assert!(rig.turns.sample(russian, rig.at(0)));
    rig.voice_done(1500, Spoke::Finished);
    assert!(rig.turns.key_down(false, false, rig.at(2000)).is_none());
    assert_eq!(rig.snap(2000).phase, Phase::Listening);
    rig.hear(2300, Heard::Words(russian.into()));
    assert!(rig.turns.key_up(rig.at(2900)).is_none());
    let sent = rig.hear(3000, Heard::Said(russian.into())).expect("what a held key says goes");
    assert_eq!(sent.text, russian);
}

#[test]
fn the_words_of_a_reply_that_was_read_are_judged_as_they_were_and_not_as_a_sentence_of_the_voice() {
    const REPLY: &str = "The suite is green.";
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    assert!(rig.turns.listen(rig.at(0)).is_none());
    assert!(rig.hear(500, Heard::Words("fix the parser".into())).is_none());
    rig.turns.tick(rig.at(1700));
    rig.turns.tick(rig.at(3700));
    let first = rig.hear(3800, Heard::Said("Fix the parser.".into())).expect("the phrase goes");
    rig.deliver(3900, &first, &claude_turn("Fix the parser.", REPLY));
    assert_eq!(rig.snap(4000).phase, Phase::Speaking);
    rig.voice_done(5000, Spoke::Finished);
    assert!(rig.turns.tick(rig.at(5800)).is_none());
    assert_eq!(rig.snap(5800).phase, Phase::Listening);
    // Four words are too few to say that a reply was heard back (`echo::is_echo`), and nothing here makes them more: only the sentence that the person asked to hear the voice by is looked at so.
    let sent = said_at(&mut rig, 5800, "the suite is green").expect("what is no sentence of the voice is judged as it was");
    assert_eq!(sent.text, "the suite is green");
}

#[test]
fn a_message_that_is_put_together_does_not_take_in_the_sentence_that_the_room_gave_back() {
    let russian = sentence("ru");
    let (mut rig, from) = after_the_sentence(russian);
    assert!(rig.hear(from + 500, Heard::Words(russian.into())).is_none());
    assert!(rig.turns.edit(rig.at(from + 700)).is_none());
    assert_eq!(rig.snap(from + 700).phase, Phase::Editing);
    assert!(rig.hear(from + 1200, Heard::Said(russian.into())).is_none());
    let shown = rig.snap(from + 1200);
    assert_eq!(shown.notice, Some(Notice::Echo), "the person is told that it was the voice");
    assert_eq!(shown.message.as_deref(), Some(""), "and none of it is in their message: {:?}", shown.message);
}

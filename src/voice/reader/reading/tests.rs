use super::*;
use crate::voice::reader::fake::Script;

fn reading(reply: &str) -> Reading {
    Reading::new(&Passage::of(reply, ""), 0).expect("something to read")
}

const THREE: &str = "The first sentence is here.\n\nThe second sentence follows it.\n\nThe third sentence ends the reply.";

#[test]
fn the_pieces_are_said_one_after_the_other_and_only_when_the_one_before_is_over() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = reading(THREE);
    reading.begin(&mut voice);
    assert_eq!(script.said(), ["The first sentence is here."]);
    assert_eq!(script.prepared(), 1);
    // Nothing ended: asking again says nothing more.
    assert!(!reading.tick(&mut voice));
    assert_eq!(script.said().len(), 1);
    script.finish();
    assert!(reading.tick(&mut voice));
    assert_eq!(script.said(), ["The first sentence is here.", "The second sentence follows it."]);
    script.finish();
    reading.tick(&mut voice);
    script.finish();
    reading.tick(&mut voice);
    assert_eq!(script.said().len(), 3);
    assert_eq!(reading.stage(), &Stage::Over(End::Done { skipped: Vec::new() }));
    assert!(!reading.is_reading());
}

#[test]
fn reading_from_a_later_unit_says_nothing_of_what_stands_before_it() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = Reading::new(&Passage::of(THREE, ""), 1).expect("something to read");
    reading.begin(&mut voice);
    assert_eq!(script.said(), ["The second sentence follows it."]);
}

#[test]
fn a_pause_keeps_the_place_and_a_continue_says_the_cut_piece_again_and_goes_on() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = reading(THREE);
    reading.begin(&mut voice);
    script.finish();
    reading.tick(&mut voice);
    // The second piece is being said.
    reading.pause(&mut voice);
    assert_eq!(reading.stage(), &Stage::Paused);
    assert_eq!(script.live(), None, "the voice was stopped");
    assert_eq!(reading.piece(), Some("The second sentence follows it."));
    assert!(!reading.tick(&mut voice), "a pause is not ticked");
    reading.resume(&mut voice);
    assert_eq!(script.said(), ["The first sentence is here.", "The second sentence follows it.", "The second sentence follows it."], "the cut piece again, and not the first");
    script.finish();
    reading.tick(&mut voice);
    assert_eq!(script.said().last().map(String::as_str), Some("The third sentence ends the reply."));
    assert_eq!(reading.progress(), (2, 3));
}

#[test]
fn what_the_voice_tells_late_of_a_piece_that_was_cut_is_nothing() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = reading(THREE);
    reading.begin(&mut voice);
    let first = script.live().expect("being said");
    reading.pause(&mut voice);
    reading.resume(&mut voice);
    let again = script.live().expect("being said again");
    assert_ne!(first, again, "every speech has its own number");
    // The old piece's end arrives now, from the system's own thread.
    script.tell_late(first, Spoke::Finished);
    assert!(!reading.tick(&mut voice), "a late word about an old speech changes nothing");
    assert_eq!(script.said().len(), 2, "and nothing was said for it");
    assert_eq!(reading.progress().0, 0);
}

#[test]
fn a_piece_that_ended_as_the_pause_came_is_not_said_again() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = reading(THREE);
    reading.begin(&mut voice);
    // It ended, and the reading has not been asked yet when the person pauses.
    script.finish();
    reading.pause(&mut voice);
    assert_eq!(reading.piece(), Some("The second sentence follows it."), "the next piece is the place that is kept");
    reading.resume(&mut voice);
    assert_eq!(script.said(), ["The first sentence is here.", "The second sentence follows it."]);
}

#[test]
fn a_pause_at_the_very_end_is_the_end() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = reading("Only one sentence.");
    reading.begin(&mut voice);
    script.finish();
    reading.pause(&mut voice);
    assert_eq!(reading.stage(), &Stage::Over(End::Done { skipped: Vec::new() }));
}

#[test]
fn a_stop_silences_at_once_and_ends_the_reading_for_good() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = reading(THREE);
    reading.begin(&mut voice);
    let live = script.live().expect("being said");
    reading.stop(&mut voice);
    assert_eq!(script.stopped(), [live]);
    assert_eq!(reading.stage(), &Stage::Over(End::Stopped));
    script.tell_late(live, Spoke::Finished);
    assert!(!reading.tick(&mut voice));
    reading.resume(&mut voice);
    assert_eq!(script.said().len(), 1, "nothing is said after a stop, whatever is asked");
    // Ended twice, it is told once.
    reading.end(End::Closed, &mut voice);
    assert_eq!(reading.stage(), &Stage::Over(End::Stopped));
}

#[test]
fn something_else_cutting_the_voice_ends_the_reading_and_it_does_not_talk_over_it() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = reading(THREE);
    reading.begin(&mut voice);
    script.cut_from_outside();
    assert!(reading.tick(&mut voice));
    assert_eq!(reading.stage(), &Stage::Over(End::Taken));
    assert_eq!(script.said().len(), 1);
}

#[test]
fn a_language_with_no_voice_installed_is_told_and_nothing_is_said_when_it_is_all_there_is() {
    let script = Script::default();
    script.lacks("ru");
    let mut voice = script.voice();
    let mut reading = reading("Сборка зелёная. Все тесты прошли.");
    reading.begin(&mut voice);
    assert_eq!(reading.stage(), &Stage::Over(End::Failed(Why::Voice(NoVoice::Language("ru".into())))));
    assert!(script.said().is_empty());
}

#[test]
fn a_computer_with_no_voice_says_so_at_once() {
    let script = Script::default();
    script.has_no_voice();
    let mut voice = script.voice();
    let mut reading = reading(THREE);
    reading.begin(&mut voice);
    assert_eq!(reading.stage(), &Stage::Over(End::Failed(Why::Voice(NoVoice::Unavailable))));
}

#[test]
fn a_paragraph_in_a_language_with_no_voice_is_passed_over_and_the_rest_is_read() {
    let script = Script::default();
    script.lacks("ru");
    let mut voice = script.voice();
    let mut reading = reading("The first sentence is here.\n\nАбзац на русском языке.\n\nThe last sentence is here.");
    reading.begin(&mut voice);
    script.finish();
    reading.tick(&mut voice);
    assert_eq!(script.said(), ["The first sentence is here.", "The last sentence is here."]);
    script.finish();
    reading.tick(&mut voice);
    assert_eq!(reading.stage(), &Stage::Over(End::Done { skipped: vec!["ru".to_string()] }));
}

#[test]
fn a_reply_with_nothing_to_read_from_the_chosen_place_is_refused_and_says_what_was_left_out() {
    let passage = Passage::of("Intro words here.\n\n```\nlet a = 1;\n```", "");
    let Err(Why::NothingToRead(left_out)) = Reading::new(&passage, 1) else { panic!("nothing is read after the code") };
    assert!(left_out.code);
    assert!(Reading::new(&passage, 0).is_ok());
    assert!(matches!(Reading::new(&Passage::of("", ""), 0), Err(Why::NothingToRead(_))));
}

#[test]
fn words_in_cyrillic_go_to_the_voice_whole_with_their_language() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = reading("Привет, мир. Это проверка голоса.");
    reading.begin(&mut voice);
    assert_eq!(script.said(), ["Привет, мир. Это проверка голоса."]);
    assert!(script.languages()[0].starts_with("ru"), "{:?}", script.languages());
}

#[test]
fn the_unit_and_the_place_tell_where_a_reading_is() {
    let script = Script::default();
    let mut voice = script.voice();
    let mut reading = reading(THREE);
    assert_eq!(reading.unit(), Some(0));
    reading.begin(&mut voice);
    script.finish();
    reading.tick(&mut voice);
    assert_eq!(reading.unit(), Some(1));
    assert_eq!(reading.progress(), (1, 3));
}

#[test]
fn a_pending_failure_or_external_cut_wins_over_pause_and_resume() {
    for (event, end) in [
        (Spoke::Cut, End::Taken),
        (Spoke::Failed(NoVoice::Unavailable), End::Failed(Why::Voice(NoVoice::Unavailable))),
    ] {
        let script = Script::default();
        let mut voice = script.voice();
        let mut passage = reading(THREE);
        passage.begin(&mut voice);
        script.tell_late(script.live().unwrap(), event);
        passage.pause(&mut voice);
        passage.resume(&mut voice);
        assert_eq!(passage.stage(), &Stage::Over(end));
        assert_eq!(script.said().len(), 1);
    }
}

#[test]
fn an_accepted_piece_that_never_sounded_is_not_a_success() {
    for pause in [false, true] {
        let script = Script::default();
        let mut voice = script.voice();
        let mut passage = reading("Will the device speak?");
        passage.begin(&mut voice);
        let missing = NoVoice::Language("fr-CA".into());
        script.tell_late(script.live().unwrap(), Spoke::Failed(missing.clone()));
        if pause {
            passage.pause(&mut voice);
        } else {
            assert!(passage.tick(&mut voice));
        }
        assert_eq!(passage.stage(), &Stage::Over(End::Failed(Why::Voice(missing))));
    }
}

#[test]
fn a_missing_voice_inside_a_paragraph_skips_only_its_sentence() {
    let script = Script::default();
    script.lacks("ru");
    let mut voice = script.voice();
    let mut passage = reading("Ready? Готово! The next step is to review the changes.");
    passage.begin(&mut voice);
    assert_eq!(script.said(), ["Ready?"]);
    script.finish();
    passage.tick(&mut voice);
    assert_eq!(script.said(), ["Ready?", "The next step is to review the changes."]);
    script.finish();
    passage.tick(&mut voice);
    assert_eq!(passage.stage(), &Stage::Over(End::Done { skipped: vec!["ru".into()] }));

    let restored = Script::default();
    let mut retry = reading("Ready? Готово!");
    let mut device = restored.voice();
    retry.begin(&mut device);
    restored.finish();
    retry.tick(&mut device);
    assert_eq!(restored.languages(), ["en", "ru"]);
}

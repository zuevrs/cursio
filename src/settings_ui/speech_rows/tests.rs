use super::*;
use crate::voice::turns::Grade;

fn voice(id: &str, name: &str, language: &str) -> Voice {
    Voice { id: id.into(), name: name.into(), language: language.into(), grade: Grade::Compact, skip: false, preferred: false }
}

#[test]
fn the_list_has_the_macs_own_voice_first_and_then_the_installed_ones_with_the_language_of_the_window_first() {
    let voices = [voice("a.de", "Anna", "de-DE"), voice("a.ru", "Milena", "ru-RU"), voice("a.en", "Samantha", "en-US")];
    let options = options_of(&voices, "");
    let ids: Vec<&str> = options.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(ids, ["", "a.en", "a.de", "a.ru"], "the Mac's own, the window's language, then the order the list came in");
    assert_eq!(options[1].0.as_ref(), "Samantha (en-US)", "a voice is told by its name and its language");
}

#[test]
fn a_voice_made_for_fun_is_not_offered() {
    let mut robot = voice("a.robot", "Zarvox", "en-US");
    robot.skip = true;
    let options = options_of(&[robot, voice("a.en", "Samantha", "en-US")], "");
    assert!(options.iter().all(|(_, id)| id != "a.robot"), "{options:?}");
}

#[test]
fn a_voice_that_the_file_names_and_the_mac_does_not_have_stays_in_the_list_as_what_it_is() {
    let voices = [voice("com.apple.voice.compact.en-US.Samantha", "Samantha", "en-US")];
    let gone = "com.apple.voice.premium.en-US.Zoe";
    let options = options_of(&voices, gone);
    let last = options.last().expect("an option");
    assert_eq!((last.0.as_ref(), last.1.as_str()), ("Zoe (not installed)", gone));
    assert!(is_gone(Some(&voices), gone));
    assert!(!is_gone(Some(&voices), "com.apple.voice.compact.en-US.Samantha"));
    assert!(!is_gone(Some(&voices), ""), "the Mac's own choice is never gone");
    assert!(!is_gone(None, gone), "while the voices are not known nothing is claimed of them");
}

#[test]
fn the_short_name_of_a_voice_is_the_last_piece_of_its_id() {
    assert_eq!(short_name("com.apple.voice.compact.en-US.Samantha"), "Samantha");
    assert_eq!(short_name("plain"), "plain");
    assert_eq!(short_name("ends."), "ends.");
}

#[test]
fn what_a_try_could_not_do_is_said_in_words() {
    assert!(refused_words(&Wrong::Busy).contains("call"));
    assert!(refused_words(&Wrong::Voice(NoVoice::Language("th".into()))).contains("th"));
    assert!(refused_words(&Wrong::Voice(NoVoice::Unavailable)).contains("no voice"));
}

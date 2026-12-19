//! A correction that a person made by hand, found in the range that dictation typed into (`terms::learn`), and the offer to remember it: only whole words put in place of
//! whole words, in a place an entry finds them again, and never from text outside the range that was handed over. Logic only: no look, no draft and no window.

use super::learn::*;
use super::*;
use crate::testkit::atomic_file::kit;
use crate::testkit::config::TermEdit;

fn everywhere(heard: &str, text: &str) -> VoiceTerm {
    VoiceTerm { heard: heard.to_string(), text: text.to_string(), project: None, machine: None }
}

fn in_project(heard: &str, text: &str, folder: &str) -> VoiceTerm {
    VoiceTerm { project: Some(folder.to_string()), ..everywhere(heard, text) }
}

fn at<'a>(project: &'a str) -> Here<'a> {
    Here { project: Some(project), ..Here::default() }
}

/// What was typed when no entry changed anything: the phrase as it was heard.
fn as_heard(phrase: &str) -> Corrected {
    Corrected { text: phrase.to_string(), swapped: Vec::new() }
}

/// The pair that a hand-made change to `phrase` leads to, with no send word set.
fn fixed(phrase: &str, now: &str) -> Option<(String, String)> {
    found(phrase, &as_heard(phrase), now, &[]).map(|one| (one.heard, one.text))
}

fn pair(heard: &str, text: &str) -> Option<(String, String)> {
    Some((heard.to_string(), text.to_string()))
}

fn correction(heard: &str, text: &str) -> Correction {
    Correction { heard: heard.to_string(), text: text.to_string() }
}

#[test]
fn a_name_that_was_put_right_by_hand_is_found_with_the_words_as_they_were_heard() {
    assert_eq!(fixed("открой курсио код", "открой Cursio код"), pair("курсио", "Cursio"));
    assert_eq!(fixed("курсио", "Cursio"), pair("курсио", "Cursio"));
    assert_eq!(fixed("Курсио дев", "Cursio Dev"), pair("Курсио дев", "Cursio Dev"), "two words are one name");
    assert_eq!(fixed("open ai", "OpenAI"), pair("open ai", "OpenAI"), "two words that became one");
    assert_eq!(fixed("a b курсио d e", "a b Cursio d e"), pair("курсио", "Cursio"));
    assert_eq!(fixed("запусти cursio", "запусти Cursio"), pair("cursio", "Cursio"), "a change of case is a change");
    // The marks round the words are the person's, not the name's.
    assert_eq!(fixed("привет, курсио.", "привет, Cursio!"), pair("курсио", "Cursio"));
}

#[test]
fn words_that_were_joined_or_taken_apart_are_one_name() {
    assert_eq!(fixed("check in", "check-in"), pair("check in", "check-in"));
    assert_eq!(fixed("now check in later", "now check-in later"), pair("check in", "check-in"));
    assert_eq!(fixed("node js", "Node.js"), pair("node js", "Node.js"), "the word that stayed is a part of the name when the change joins it");
    assert_eq!(fixed("a b c", "a-b-c"), pair("a b c", "a-b-c"));
    assert_eq!(fixed("use snake case here", "use snake_case here"), pair("snake case", "snake_case"));
    // A comma is no joiner, and a punctuation that rides along with a joined name is more than one thing changed: nothing is offered.
    assert_eq!(fixed("check in now", "check in, now"), None);
    assert_eq!(fixed("check in now", "check-in, now"), None);
}

#[test]
fn only_words_put_in_place_of_words_are_a_correction() {
    assert_eq!(fixed("курсио", "курсио"), None, "no change");
    assert_eq!(fixed("курсио", "курсио код"), None, "words were added");
    assert_eq!(fixed("курсио код", "курсио"), None, "words were taken away");
    assert_eq!(fixed("a курсио b", "a Cursio курсио b"), None, "words were added in the middle");
    assert_eq!(fixed("привет мир", "привет, мир"), None, "only a mark was added");
    assert_eq!(fixed("привет мир", "  привет мир  "), None, "only blanks were added");
    assert_eq!(fixed("привет мир", ""), None, "everything was taken away");
    assert_eq!(fixed("", "привет"), None, "nothing was typed");
}

#[test]
fn a_sentence_that_was_written_again_is_no_correction() {
    assert_eq!(fixed("the quick brown fox jumps", "a slow red dog sits"), None);
    assert_eq!(fixed("one two three four five", "one a b c d"), None, "four words, and one stayed: a sentence that was written again");
    // A name of up to three words is put right whole; a longer change needs two words that stayed.
    assert_eq!(fixed("one two three four five six", "one a b c d six"), pair("two three four five", "a b c d"));
    assert_eq!(fixed("open курсио код in the editor today", "open Cursio Dev Tools in the editor today"), pair("курсио код", "Cursio Dev Tools"));
    assert_eq!(fixed("one two three four five six seven", "one a b c d e seven"), pair("two three four five six", "a b c d e"));
    assert_eq!(fixed("one two three four five six seven", "x a b c d e y"), None, "no word stayed");
    // The most words of an entry.
    let long = (1..=9).map(|n| format!("w{n}")).collect::<Vec<_>>().join(" ");
    assert_eq!(fixed(&format!("a b {long} c d"), &format!("a b {} c d", long.to_uppercase())), None);
}

#[test]
fn words_that_no_entry_could_find_again_are_no_correction() {
    // In a path, an address, a flag, a variable or code the words are not a name; no entry would change them there, so none is offered.
    assert_eq!(fixed("открой /usr/bin/курсио сейчас", "открой /usr/bin/Cursio сейчас"), None);
    assert_eq!(fixed("открой https://курсио.рф сейчас", "открой https://Cursio.рф сейчас"), None);
    assert_eq!(fixed("запусти --курсио сейчас", "запусти --Cursio сейчас"), None);
    assert_eq!(fixed("в $курсио тут", "в $Cursio тут"), None);
    assert_eq!(fixed("в `курсио` тут", "в `Cursio` тут"), None);
    // A mark between the words heard breaks a phrase of two words: an entry could not find those two words again.
    assert_eq!(fixed("a курсио, код b", "a Cursio Dev b"), None);
    // Words that an entry would refuse.
    assert_eq!(fixed("курсио", "Cur\u{200b}sio"), None, "a character that cannot be seen");
    assert_eq!(fixed("... ?!", "Cursio"), None);
}

#[test]
fn a_correction_is_not_taken_for_a_phrase_that_ends_with_a_word_that_sends() {
    let send = vec!["send it".to_string()];
    let said = as_heard("tell bob send it now");
    assert_eq!(found("tell bob send it now", &said, "tell bob ship now", &send), None);
    assert_eq!(found("tell bob send it now", &said, "tell bob ship now", &[]).map(|one| one.heard), Some("send it".to_string()));
}

#[test]
fn the_words_heard_are_found_through_what_an_entry_typed_before_them() {
    let terms = [everywhere("курсио", "Cursio Dev")];
    let phrase = "курсио эй мир";
    let typed = apply(&terms, Here::default(), Kind::Prose, phrase);
    assert_eq!(typed.text, "Cursio Dev эй мир");
    let pair_of = |now: &str| found(phrase, &typed, now, &[]).map(|one| (one.heard, one.text));
    // After the change that an entry made the bytes are not the bytes of what was heard: the words are told as they were heard.
    assert_eq!(pair_of("Cursio Dev эй Мир"), pair("мир", "Мир"));
    // The words that an entry typed, put right by hand, are the entry's words as they were heard: a change inside what it typed, or one that reaches into it, is a change of all of it.
    assert_eq!(pair_of("Cursor эй мир"), pair("курсио", "Cursor"));
    assert_eq!(pair_of("Cursio Pro эй мир"), pair("курсио", "Cursio Pro"));
    assert_eq!(pair_of("Cursio Dev Pro эй мир"), None, "a word was added after what an entry typed");
    assert_eq!(pair_of("Cursio Dev эй мир и ещё"), None);
    let greeting = apply(&[everywhere("привет мир", "Hello, World")], Here::default(), Kind::Prose, "привет мир");
    assert_eq!(found("привет мир", &greeting, "Hello, There", &[]).map(|one| (one.heard, one.text)), pair("привет мир", "Hello, There"));
    // What an entry typed that does not begin and end with its words cannot be cut at a word: no part of it is told as a part of the words heard.
    let marked = apply(&[everywhere("курсио", "(Cursio)")], Here::default(), Kind::Prose, "курсио");
    assert_eq!(marked.text, "(Cursio)");
    assert_eq!(found("курсио", &marked, "(Cursor)", &[]), None);
}

#[test]
fn the_offer_opens_in_the_project_where_there_is_one_and_in_all_projects_where_there_is_none() {
    assert_eq!(default_scope(at("/work/app")), Scope::Project);
    assert_eq!(default_scope(Here::default()), Scope::AllProjects);
    assert_eq!(default_scope(Here { project_removed: true, ..at("/work/app") }), Scope::AllProjects, "a project that is taken out of the list has no entries of its own");
    let one = correction("курсио", "Cursio");
    let offered = offer(&one, default_scope(at("/work/app")), &[], at("/work/app"), &[]).unwrap();
    assert_eq!((offered.scope, offered.standing.clone(), offered.overridden.clone()), (Scope::Project, Standing::New, None));
    assert_eq!(offered.saving(&[], at("/work/app")), TermEdit::Add(in_project("курсио", "Cursio", "/work/app")));
    let far = Here { machine: Some("box"), ..at("/srv/app") };
    let saved = offer(&one, Scope::Project, &[], far, &[]).unwrap().saving(&[], far);
    assert_eq!(saved, TermEdit::Add(VoiceTerm { machine: Some("box".to_string()), ..in_project("курсио", "Cursio", "/srv/app") }));
    // There is no project to keep it for: that offer is not made, and the one for all projects is.
    assert_eq!(offer(&one, Scope::Project, &[], Here::default(), &[]), None);
    assert_eq!(offer(&one, Scope::Project, &[], Here { project_removed: true, ..at("/work/app") }, &[]), None);
    let all = offer(&one, Scope::AllProjects, &[], Here::default(), &[]).unwrap();
    assert_eq!(all.saving(&[], Here::default()), TermEdit::Add(everywhere("курсио", "Cursio")));
}

#[test]
fn what_is_kept_already_is_told_in_the_offer_and_changed_by_saving_it() {
    let one = correction("курсио", "Cursor");
    let kept = [everywhere("курсио", "Cursio")];
    let offered = offer(&one, Scope::AllProjects, &kept, at("/work/app"), &[]).unwrap();
    assert_eq!(offered.standing, Standing::Changes("Cursio".to_string()));
    assert_eq!(offered.saving(&kept, at("/work/app")), TermEdit::Replace { was: everywhere("курсио", "Cursio"), now: everywhere("курсио", "Cursor") });
    // The same entry in the same place is kept: nothing to offer.
    assert_eq!(offer(&correction("курсио", "Cursio"), Scope::AllProjects, &kept, at("/work/app"), &[]), None);
    assert_eq!(offer(&correction("Курсио!", "Cursio"), Scope::AllProjects, &kept, at("/work/app"), &[]), None, "the same words in another case and with a mark");
    // For the project the entry for all of them is no entry of its own: a new one is offered, and it is used first.
    let for_project = offer(&one, Scope::Project, &kept, at("/work/app"), &[]).unwrap();
    assert_eq!(for_project.standing, Standing::New);
    // Another project's entry is not this one's.
    let other = [in_project("курсио", "Cursio", "/work/other")];
    assert_eq!(offer(&correction("курсио", "Cursio"), Scope::Project, &other, at("/work/app"), &[]).map(|made| made.standing), Some(Standing::New));
}

#[test]
fn an_offer_for_all_projects_says_when_the_project_keeps_other_words_that_are_used_first() {
    let kept = [in_project("курсио", "Cursio Dev", "/work/app")];
    let all = offer(&correction("курсио", "Cursor"), Scope::AllProjects, &kept, at("/work/app"), &[]).unwrap();
    assert_eq!((all.standing.clone(), all.overridden.clone()), (Standing::New, Some("Cursio Dev".to_string())));
    // Another project has no such entry, and the project's own words are the ones offered when they are the same.
    assert_eq!(offer(&correction("курсио", "Cursor"), Scope::AllProjects, &kept, at("/work/other"), &[]).unwrap().overridden, None);
    assert_eq!(offer(&correction("курсио", "Cursio Dev"), Scope::AllProjects, &kept, at("/work/app"), &[]).unwrap().overridden, None);
    // In the project it is the entry of the project that is changed.
    let own = offer(&correction("курсио", "Cursor"), Scope::Project, &kept, at("/work/app"), &[]).unwrap();
    assert_eq!(own.standing, Standing::Changes("Cursio Dev".to_string()));
}

#[test]
fn an_entry_that_would_be_refused_is_not_offered() {
    let send = vec!["send it".to_string()];
    assert_eq!(offer(&correction("do it send it", "Do it"), Scope::AllProjects, &[], Here::default(), &send), None);
    assert_eq!(offer(&correction("run", "/run"), Scope::AllProjects, &[], Here::default(), &[]), None);
    let full: Vec<VoiceTerm> = (0..crate::config::voice_terms::MOST_TERMS).map(|n| everywhere(&format!("word{n}x"), "x")).collect();
    assert_eq!(offer(&correction("курсио", "Cursio"), Scope::AllProjects, &full, Here::default(), &[]), None, "the list is full");
}

#[test]
fn every_change_to_the_list_has_the_change_that_puts_it_back() {
    let (one, two) = (everywhere("курсио", "Cursio"), everywhere("курсио", "Cursor"));
    assert_eq!(TermEdit::Add(one.clone()).undone(), TermEdit::Remove(one.clone()));
    assert_eq!(TermEdit::Remove(one.clone()).undone(), TermEdit::Add(one.clone()));
    let change = TermEdit::Replace { was: one.clone(), now: two.clone() };
    assert_eq!(change.undone(), TermEdit::Replace { was: two, now: one });
    assert_eq!(change.undone().undone(), change);
}

#[test]
fn a_correction_is_saved_for_one_project_used_once_and_taken_back_after_a_restart() {
    use crate::config::Config;
    use crate::config_edit::{save_in, Change};
    let dir = kit::folder("terms-from-a-correction");
    let path = dir.join("config.toml");
    std::fs::write(&path, "# my settings\n[voice]\nsend_words = [\"send it\"]\n").unwrap();
    let read = |path: &std::path::Path| Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let say = |config: &Config, here: Here| typed("открой курсио код send it", false, &config.voice.send_words, &config.voice_terms, here, Kind::Prose);
    let config = read(&path);
    assert_eq!(say(&config, at("/work/app")).0.text, "открой курсио код", "nothing is changed before an entry is kept");
    // The person puts the name right by hand: the pair is found, offered for the project, and saved.
    let phrase = "открой курсио код";
    let one = found(phrase, &as_heard(phrase), "открой Cursio код", &config.voice.send_words).unwrap();
    let offered = offer(&one, default_scope(at("/work/app")), &config.voice_terms, at("/work/app"), &config.voice.send_words).unwrap();
    let edit = offered.saving(&config.voice_terms, at("/work/app"));
    save_in(&path, &[Change::VoiceTerm(edit.clone())]).unwrap();
    // After a restart: the project has it, once for each phrase; another project and a Terminal have not; the send word still sends.
    let config = read(&path);
    let (typing, told) = say(&config, at("/work/app"));
    assert_eq!((typing.text.as_str(), typing.send, told.len()), ("открой Cursio код", true, 1));
    assert_eq!(say(&config, at("/work/other")).0.text, "открой курсио код");
    assert_eq!(typed("курсио", false, &[], &config.voice_terms, at("/work/app"), Kind::Command).0.text, "курсио");
    assert!(std::fs::read_to_string(&path).unwrap().starts_with("# my settings\n"), "what the person wrote stays");
    // A second offer for the same pair has nothing to say; taking the entry back puts the list as it was.
    assert_eq!(offer(&one, Scope::Project, &config.voice_terms, at("/work/app"), &config.voice.send_words), None);
    save_in(&path, &[Change::VoiceTerm(edit.undone())]).unwrap();
    let config = read(&path);
    assert!(config.voice_terms.is_empty());
    assert_eq!(say(&config, at("/work/app")).0.text, "открой курсио код");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_press_on_an_offer_writes_what_it_says_only_while_the_entries_are_as_they_were_and_says_why_when_it_writes_nothing() {
    let one = correction("курсио", "Cursio");
    let (here, nowhere) = (at("/work/app"), Here::default());
    let for_project = offer(&one, Scope::Project, &[], here, &[]).unwrap();
    let for_all = offer(&one, Scope::AllProjects, &[], nowhere, &[]).unwrap();
    // Nothing changed since the offer was made: the change is the one the offer says.
    assert_eq!(weigh(&for_project, &[], here, &[]), Ok(TermEdit::Add(in_project("курсио", "Cursio", "/work/app"))));
    assert_eq!(weigh(&for_all, &[], nowhere, &[]), Ok(TermEdit::Add(everywhere("курсио", "Cursio"))));
    // The very same entry was kept meanwhile (by another Thread, in Settings or by hand): it is so, and a second one is not written beside it.
    assert_eq!(weigh(&for_project, &[in_project("курсио", "Cursio", "/work/app")], here, &[]), Err(Unwritten::Kept));
    assert_eq!(weigh(&for_all, &[everywhere("курсио", "Cursio")], nowhere, &[]), Err(Unwritten::Kept));
    // Other words were kept for the same words in the same place meanwhile: the offer no longer says what saving it does.
    assert_eq!(weigh(&for_project, &[in_project("курсио", "Cursor", "/work/app")], here, &[]), Err(Unwritten::Changed));
    // The project is not the one the offer was made in, or has gone from the list: there is no entry of its own to write.
    assert_eq!(weigh(&for_project, &[], Here { project_removed: true, ..here }, &[]), Err(Unwritten::Changed));
    assert_eq!(weigh(&for_project, &[], nowhere, &[]), Err(Unwritten::Changed));
}

#[test]
fn a_press_on_an_offer_that_changes_an_entry_changes_it_while_it_is_there_as_it_was() {
    let one = correction("курсио", "Cursio");
    let kept = [everywhere("курсио", "Cursor")];
    let changes = offer(&one, Scope::AllProjects, &kept, Here::default(), &[]).unwrap();
    assert_eq!(changes.standing, Standing::Changes("Cursor".to_string()));
    assert_eq!(weigh(&changes, &kept, Here::default(), &[]), Ok(TermEdit::Replace { was: everywhere("курсио", "Cursor"), now: everywhere("курсио", "Cursio") }));
    // The entry it was to change went meanwhile: pressing the offer would put back what the person took out, and it says so instead.
    assert_eq!(weigh(&changes, &[], Here::default(), &[]), Err(Unwritten::Changed));
    // It says other words now: the offer is not for them.
    assert_eq!(weigh(&changes, &[everywhere("курсио", "Курсор")], Here::default(), &[]), Err(Unwritten::Changed));
    // It says the words of the offer: that is kept.
    assert_eq!(weigh(&changes, &[everywhere("курсио", "Cursio")], Here::default(), &[]), Err(Unwritten::Kept));
}

#[test]
fn a_press_on_an_offer_that_the_list_refuses_now_is_not_written_and_can_be_pressed_again_when_the_reason_is_gone() {
    use crate::config::voice_terms::{MOST_TERMS, Refusal};
    let one = correction("do it send it", "Do it");
    let for_all = offer(&one, Scope::AllProjects, &[], Here::default(), &[]).unwrap();
    assert_eq!(weigh(&for_all, &[], Here::default(), &[]), Ok(TermEdit::Add(everywhere("do it send it", "Do it"))));
    // A send word was set after the offer was made, and the words heard end with it.
    let send = vec!["send it".to_string()];
    assert_eq!(weigh(&for_all, &[], Here::default(), &send), Err(Unwritten::Refused(Refusal::SendWord)));
    // The list filled up since: the reason is gone when room is made, and the same offer is written then.
    let mut full: Vec<VoiceTerm> = (0..MOST_TERMS).map(|n| everywhere(&format!("word{n}x"), "x")).collect();
    assert_eq!(weigh(&for_all, &full, Here::default(), &[]), Err(Unwritten::Refused(Refusal::Full)));
    full.pop();
    assert_eq!(weigh(&for_all, &full, Here::default(), &[]), Ok(TermEdit::Add(everywhere("do it send it", "Do it"))));
}

#[test]
fn every_refusal_has_words_for_the_window_to_say() {
    use crate::config::voice_terms::Refusal;
    for why in [Refusal::Empty, Refusal::Hidden, Refusal::TooLong, Refusal::Command, Refusal::Same, Refusal::SendWord, Refusal::Conflict, Refusal::Full] {
        assert!(!refusal_words(why).is_empty(), "{why:?}");
    }
}

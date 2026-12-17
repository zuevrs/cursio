//! What an entry of corrected words must be to be kept (`voice_terms::admit`), and how the list of a file is brought to what is kept (`settle`).
//! They hold logic only: no look, no word of the window.

use super::voice_terms::*;

fn everywhere(heard: &str, text: &str) -> VoiceTerm {
    VoiceTerm { heard: heard.to_string(), text: text.to_string(), project: None, machine: None }
}

fn in_project(heard: &str, text: &str, folder: &str) -> VoiceTerm {
    VoiceTerm { project: Some(folder.to_string()), ..everywhere(heard, text) }
}

fn on_computer(heard: &str, text: &str, machine: &str, folder: &str) -> VoiceTerm {
    VoiceTerm { machine: Some(machine.to_string()), ..in_project(heard, text, folder) }
}

fn kept(term: VoiceTerm) -> VoiceTerm {
    match admit(&[], term, &[]) {
        Ok(Admitted::New(term)) => term,
        other => panic!("kept as it is: {other:?}"),
    }
}

fn why(held: &[VoiceTerm], term: VoiceTerm) -> Refusal {
    admit(held, term, &[]).expect_err("refused")
}

#[test]
fn blanks_are_made_one_and_the_ends_are_trimmed() {
    let one = kept(everywhere("  кур сио\t\n", "  Cur  sio "));
    assert_eq!((one.heard.as_str(), one.text.as_str()), ("кур сио", "Cur sio"));
    let one = kept(VoiceTerm { project: Some("  /work/app  ".to_string()), machine: Some(" box ".to_string()), ..everywhere("a b", "A B") });
    assert_eq!((one.project.as_deref(), one.machine.as_deref()), (Some("/work/app"), Some("box")));
}

#[test]
fn a_blank_project_is_every_project_and_a_computer_without_a_project_says_nothing() {
    let one = kept(VoiceTerm { project: Some("   ".to_string()), machine: Some("box".to_string()), ..everywhere("курсио", "Cursio") });
    assert_eq!((one.project, one.machine), (None, None));
    let one = kept(VoiceTerm { machine: Some("".to_string()), ..in_project("курсио", "Cursio", "/work/app") });
    assert_eq!((one.project.as_deref(), one.machine), (Some("/work/app"), None));
}

#[test]
fn an_entry_without_words_to_find_or_to_type_is_refused() {
    assert_eq!(why(&[], everywhere("", "Cursio")), Refusal::Empty);
    assert_eq!(why(&[], everywhere("курсио", "")), Refusal::Empty);
    assert_eq!(why(&[], everywhere("  \t ", "Cursio")), Refusal::Empty);
    assert_eq!(why(&[], everywhere("курсио", "\n  ")), Refusal::Empty);
    // Nothing in it that could be found in a phrase: no letter and no digit.
    assert_eq!(why(&[], everywhere("... - !?", "Cursio")), Refusal::Empty);
}

#[test]
fn what_nobody_sees_is_refused_where_it_would_hide_in_a_draft() {
    for hidden in ["a\u{200b}b", "a\u{202e}b", "a\u{2066}b", "a\u{feff}b", "a\u{7}b", "a\u{e0041}b", "a\u{61c}b"] {
        assert_eq!(why(&[], everywhere("курсио", hidden)), Refusal::Hidden, "{hidden:?} in the words to type");
        assert_eq!(why(&[], everywhere(hidden, "Cursio")), Refusal::Hidden, "{hidden:?} in the words heard");
        assert_eq!(why(&[], in_project("курсио", "Cursio", hidden)), Refusal::Hidden, "{hidden:?} in a folder");
        assert_eq!(why(&[], on_computer("курсио", "Cursio", hidden, "/w")), Refusal::Hidden, "{hidden:?} in a computer");
    }
    // A line end in a folder is no folder; in the words it is a blank.
    assert_eq!(why(&[], in_project("курсио", "Cursio", "/work\n/app")), Refusal::Hidden);
    assert_eq!(kept(everywhere("кур\nсио", "Cur\nsio")).text, "Cur sio");
    // The joiner that holds the letters of one script apart, and one that makes one emoji of three, are kept.
    assert_eq!(kept(everywhere("می\u{200c}خواهم", "I want")).heard, "می\u{200c}خواهم");
}

#[test]
fn an_entry_longer_than_a_name_or_a_term_is_refused() {
    let letters = |count: usize| "я".repeat(count);
    assert!(admit(&[], everywhere(&letters(MOST_HEARD), "x"), &[]).is_ok());
    assert_eq!(why(&[], everywhere(&letters(MOST_HEARD + 1), "x")), Refusal::TooLong);
    assert!(admit(&[], everywhere("x", &letters(MOST_TEXT)), &[]).is_ok());
    assert_eq!(why(&[], everywhere("x", &letters(MOST_TEXT + 1))), Refusal::TooLong);
    let words = |count: usize| vec!["ab"; count].join(" ");
    assert!(admit(&[], everywhere(&words(MOST_HEARD_WORDS), "x"), &[]).is_ok());
    assert_eq!(why(&[], everywhere(&words(MOST_HEARD_WORDS + 1), "x")), Refusal::TooLong);
    assert_eq!(why(&[], in_project("x", "y", &"d".repeat(MOST_FOLDER + 1))), Refusal::TooLong);
    assert_eq!(why(&[], on_computer("x", "y", &"c".repeat(MOST_MACHINE + 1), "/w")), Refusal::TooLong);
}

#[test]
fn words_to_type_never_begin_as_a_command_of_a_thread_does() {
    for text in ["/clear", "!ls", "#note", " /clear", "\u{a0}!ls"] {
        assert_eq!(why(&[], everywhere("clear", text)), Refusal::Command, "{text:?}");
    }
    // Inside or at the end of the words the marks are words like any: a path, a language, a bang.
    for text in ["a/b", "C#", "wow!", "Cursio #1", "@cursio", "~/code"] {
        assert!(admit(&[], everywhere("something", text), &[]).is_ok(), "{text:?}");
    }
}

#[test]
fn an_entry_that_changes_nothing_is_refused_but_a_change_of_case_or_of_punctuation_is_kept() {
    assert_eq!(why(&[], everywhere("cursio", "cursio")), Refusal::Same);
    assert_eq!(why(&[], everywhere("cursio  ", " cursio")), Refusal::Same);
    assert!(admit(&[], everywhere("cursio", "Cursio"), &[]).is_ok());
    assert!(admit(&[], everywhere("check in", "check-in"), &[]).is_ok());
    assert!(admit(&[], everywhere("gpt five", "GPT-5"), &[]).is_ok());
}

#[test]
fn a_phrase_that_ends_with_a_word_that_sends_a_thread_is_refused() {
    let send = vec!["send it".to_string(), "Отправить!".to_string()];
    let refused = |heard: &str| admit(&[], everywhere(heard, "Cursio"), &send).expect_err(heard);
    assert_eq!(refused("send it"), Refusal::SendWord);
    assert_eq!(refused("run the tests, Send  it"), Refusal::SendWord);
    assert_eq!(refused("отправить"), Refusal::SendWord);
    assert_eq!(refused("всё готово ОТПРАВИТЬ"), Refusal::SendWord);
    // A send word in the middle is a word like any other, and part of a word is no send word.
    assert!(admit(&[], everywhere("send it later", "Cursio"), &send).is_ok());
    assert!(admit(&[], everywhere("resend it", "Cursio"), &send).is_ok());
    assert!(admit(&[], everywhere("отправитель", "Cursio"), &send).is_ok());
    // No send word is no refusal.
    assert!(admit(&[], everywhere("send it", "Cursio"), &[]).is_ok());
    // `send it` and `sendit` are one send word, as the words that were said are held against it when they are typed.
    assert_eq!(refused("sendit"), Refusal::SendWord);
    let joined = vec!["sendit".to_string()];
    assert_eq!(admit(&[], everywhere("now send it", "Cursio"), &joined), Err(Refusal::SendWord));
    assert!(admit(&[], everywhere("now send", "Cursio"), &joined).is_ok());
}

#[test]
fn cursio_and_the_same_name_in_cyrillic_are_two_phrases_that_never_meet() {
    let held = vec![everywhere("Cursio", "Cursor")];
    // The Cyrillic spelling is another phrase and may say another thing.
    assert!(matches!(admit(&held, everywhere("курсио", "Cursio"), &[]), Ok(Admitted::New(_))));
    // A letter that looks the same in another script is another letter: no entry takes the place of the other.
    let latin_c = everywhere("cursio", "Cursor");
    let cyrillic_es = everywhere("\u{441}ursio", "Cursio");
    assert!(!same_words(&latin_c, &cyrillic_es));
    assert!(matches!(admit(&[latin_c], cyrillic_es, &[]), Ok(Admitted::New(_))));
}

#[test]
fn case_spacing_and_punctuation_do_not_tell_the_words_heard_apart() {
    let held = vec![everywhere("Check-in", "check-in")];
    assert_eq!(why(&held, everywhere("check  in!", "Check In")), Refusal::Conflict);
    assert_eq!(why(&held, everywhere("CHECK IN", "checkin")), Refusal::Conflict);
    assert_eq!(why(&[everywhere("Курсио", "Cursio")], everywhere("курсио,", "CURSIO")), Refusal::Conflict);
    // A letter and its mark apart are the letter in one piece.
    assert!(same_words(&everywhere("e\u{301}cole", "x"), &everywhere("\u{e9}cole", "y")));
    assert!(same_words(&everywhere("\u{438}\u{306}", "x"), &everywhere("\u{439}", "y")));
}

#[test]
fn the_same_pair_twice_is_kept_once_and_another_text_for_the_same_place_is_a_conflict() {
    let held = vec![in_project("курсио", "Cursio", "/work/app")];
    assert_eq!(admit(&held, in_project("Курсио.", "Cursio", "/work/app/"), &[]), Ok(Admitted::Held));
    assert_eq!(why(&held, in_project("курсио", "Cursor", "/work/app")), Refusal::Conflict);
    assert_eq!(why(&held, in_project("курсио", "cursio", "/work/./app")), Refusal::Conflict);
}

#[test]
fn one_phrase_may_be_kept_for_every_project_and_for_each_project_on_each_computer() {
    let held = vec![everywhere("курсио", "Cursio"), in_project("курсио", "Cursio Dev", "/work/app")];
    // Another project, with another word for the same phrase.
    assert!(matches!(admit(&held, in_project("курсио", "Cursor", "/work/other"), &[]), Ok(Admitted::New(_))));
    // The same folder on another computer is another project; so is a folder of this computer with the same name.
    let held = vec![on_computer("курсио", "Cursio", "build-box", "/home/me/app")];
    assert!(matches!(admit(&held, in_project("курсио", "Cursor", "/home/me/app"), &[]), Ok(Admitted::New(_))));
    assert!(matches!(admit(&held, on_computer("курсио", "Cursor", "lab-box", "/home/me/app"), &[]), Ok(Admitted::New(_))));
    // The same computer called in other letters or with a space for a dash is the same one.
    assert_eq!(why(&held, on_computer("курсио", "Cursor", "Build Box", "/home/me/app")), Refusal::Conflict);
    assert_eq!(why(&held, on_computer("курсио", "Cursor", "BUILD-BOX", "/home/me/app/")), Refusal::Conflict);
    // On another computer the case of a folder tells two folders apart.
    assert!(matches!(admit(&held, on_computer("курсио", "Cursor", "build-box", "/home/me/App"), &[]), Ok(Admitted::New(_))));
}

#[test]
fn a_list_holds_the_most_that_a_list_may_and_no_more() {
    let held: Vec<VoiceTerm> = (0..MOST_TERMS).map(|number| everywhere(&format!("phrase {number}"), "Phrase")).collect();
    assert_eq!(why(&held, everywhere("one more", "More")), Refusal::Full);
    // The pair that is there is there, and another text for it is a conflict, whatever the length of the list.
    assert_eq!(admit(&held, everywhere("phrase 3", "Phrase"), &[]), Ok(Admitted::Held));
    assert_eq!(why(&held, everywhere("phrase 3", "Other")), Refusal::Conflict);
    let mut file = held.clone();
    file.push(everywhere("one more", "More"));
    settle(&mut file, &[]);
    assert_eq!(file.len(), MOST_TERMS, "what a file holds over the most is left out");
}

#[test]
fn the_list_of_a_file_is_read_in_its_order_and_the_first_of_two_that_disagree_stays() {
    let send = vec!["send".to_string()];
    let mut file = vec![
        everywhere("  курсио ", " Cursio "),
        everywhere("", "nothing heard"),
        everywhere("Курсио", "Cursor"),
        everywhere("курсио", "Cursio"),
        everywhere("say send", "Say Send"),
        in_project("курсио", "Cursio Dev", "/work/app"),
        everywhere("clear", "/clear"),
        everywhere("tests", "tests"),
        on_computer("курсио", "Cursio Box", "box", "/work/app"),
    ];
    settle(&mut file, &send);
    let words: Vec<(&str, &str)> = file.iter().map(|term| (term.heard.as_str(), term.text.as_str())).collect();
    assert_eq!(words, [("курсио", "Cursio"), ("курсио", "Cursio Dev"), ("курсио", "Cursio Box")]);
    assert_eq!(file[0].project, None);
    assert_eq!(file[1].project.as_deref(), Some("/work/app"));
    assert_eq!(file[2].machine.as_deref(), Some("box"));
}

#[test]
fn the_words_of_a_phrase_are_the_runs_of_letters_and_digits_in_one_small_form() {
    assert_eq!(words_of("Check-in, Курсио!"), ["check", "in", "курсио"]);
    assert_eq!(words_of("GPT-5.1 (beta)"), ["gpt", "5", "1", "beta"]);
    assert_eq!(words_of("don't"), ["don", "t"]);
    assert!(words_of("... - ?!").is_empty());
    let text = "ab, \u{43a}\u{443}\u{440}-\u{441}\u{438}\u{43e}.";
    let spans = spans_of(text);
    assert_eq!(spans.iter().map(|(from, to)| &text[*from..*to]).collect::<Vec<_>>(), ["ab", "\u{43a}\u{443}\u{440}", "\u{441}\u{438}\u{43e}"]);
}

#[test]
fn a_folder_of_this_computer_is_compared_as_the_system_compares_one_and_another_computers_by_its_words() {
    assert!(same_folder(true, "/work/app", "/work/app/"));
    assert!(!same_folder(true, "/work/app", "/work/apps"));
    assert!(same_folder(false, "/work/app", "/work//app/./"));
    assert!(!same_folder(false, "/work/app", "/work/App"));
    assert!(!same_folder(false, "/work/app", "/work/app/src"));
}

#[test]
fn a_folder_of_this_computer_may_be_written_from_the_home_folder_and_with_dots_as_the_projects_of_the_file_are() {
    let home = std::env::temp_dir();
    let there = home.join("code").join("cursio");
    let there = there.to_string_lossy();
    assert!(same_folder_at(Some(&home), true, "~/code/cursio", &there));
    assert!(same_folder_at(Some(&home), true, &format!("{there}/./"), "~/code/app/../cursio"));
    assert!(!same_folder_at(Some(&home), true, "~/code/cursio", &format!("{there}2")));
    // Where the home folder is not known a tilde is nothing but a tilde, and on another computer it is not ours to say.
    assert!(!same_folder_at(None, true, "~/code/cursio", &there));
    assert!(!same_folder_at(Some(&home), false, "~/code/cursio", &there));
}

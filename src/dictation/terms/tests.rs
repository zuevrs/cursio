//! What the corrected words do to a phrase that was heard (`dictation::terms`): whole words, in a place, in an order, and never in a path, an address, code, a Terminal or a
//! command. Logic only: no look, no draft and no window, so nothing here pins a word of the screen.

use super::*;

fn everywhere(heard: &str, text: &str) -> VoiceTerm {
    VoiceTerm { heard: heard.to_string(), text: text.to_string(), project: None, machine: None }
}

fn in_project(heard: &str, text: &str, folder: &str) -> VoiceTerm {
    VoiceTerm { project: Some(folder.to_string()), ..everywhere(heard, text) }
}

fn on_computer(heard: &str, text: &str, machine: &str, folder: &str) -> VoiceTerm {
    VoiceTerm { machine: Some(machine.to_string()), ..in_project(heard, text, folder) }
}

fn in_prose(terms: &[VoiceTerm], phrase: &str) -> String {
    apply(terms, Here::default(), Kind::Prose, phrase).text
}

fn at<'a>(project: &'a str) -> Here<'a> {
    Here { project: Some(project), ..Here::default() }
}

#[test]
fn a_name_is_put_right_in_whatever_case_the_recognizer_wrote_it_and_the_marks_round_it_stay() {
    let terms = [everywhere("курсио", "Cursio")];
    assert_eq!(in_prose(&terms, "Курсио, это КУРСИО! (курсио) «курсио» курсио."), "Cursio, это Cursio! (Cursio) «Cursio» Cursio.");
    assert_eq!(in_prose(&terms, "  открой   курсио  "), "  открой   Cursio  ", "the blanks round a change are the phrase's own");
}

#[test]
fn the_two_spellings_of_a_name_are_two_phrases_and_each_is_changed_by_its_own_entry_only() {
    let only_cyrillic = [everywhere("курсио", "Cursio")];
    assert_eq!(in_prose(&only_cyrillic, "open cursio and курсио"), "open cursio and Cursio");
    let only_latin = [everywhere("cursio", "Cursio")];
    assert_eq!(in_prose(&only_latin, "open cursio and курсио"), "open Cursio and курсио");
    // A Cyrillic `с` in a Latin word is another letter: the entry of the Latin word does not take it for its own.
    assert_eq!(in_prose(&only_latin, "open \u{441}ursio"), "open \u{441}ursio");
    let both = [everywhere("курсио", "Cursio"), everywhere("cursio", "Cursio Pro")];
    assert_eq!(in_prose(&both, "курсио cursio"), "Cursio Cursio Pro");
}

#[test]
fn only_whole_words_are_changed_and_the_boundaries_of_cyrillic_are_boundaries() {
    let terms = [everywhere("кот", "Cat")];
    assert_eq!(in_prose(&terms, "котлета кот скот котик кот-учёный коту"), "котлета Cat скот котик кот-учёный коту");
    let terms = [everywhere("курсио", "Cursio")];
    assert_eq!(in_prose(&terms, "курсиология курсио-дев курсио's курсиоt"), "курсиология курсио-дев курсио's курсиоt");
    // A word of two scripts at once is one word, and it is not the entry's.
    assert_eq!(in_prose(&terms, "запусти курсио в терминале, потом cursio"), "запусти Cursio в терминале, потом cursio");
    let terms = [everywhere("check in", "check-in"), everywhere("gpt five", "GPT-5")];
    assert_eq!(in_prose(&terms, "Check-in and GPT five."), "check-in and GPT-5.");
    assert_eq!(in_prose(&terms, "check-in"), "check-in");
}

#[test]
fn a_phrase_of_several_words_wins_over_a_shorter_one_and_a_mark_between_words_breaks_it() {
    let terms = [everywhere("курсио", "Cursio"), everywhere("курсио код", "Cursio Code")];
    assert_eq!(in_prose(&terms, "открой курсио код и курсио"), "открой Cursio Code и Cursio");
    assert_eq!(in_prose(&terms, "открой курсио, код"), "открой Cursio, код");
    assert_eq!(in_prose(&terms, "открой курсио коду"), "открой Cursio коду");
    assert_eq!(in_prose(&terms, "открой (курсио) код"), "открой (Cursio) код");
    // Where two overlap, the one that begins first is used, and the words it took are not used again.
    let terms = [everywhere("a b", "AB"), everywhere("b c", "BC")];
    assert_eq!(in_prose(&terms, "a b c"), "AB c");
    assert_eq!(in_prose(&terms, "x b c"), "x BC");
}

#[test]
fn what_an_entry_puts_in_is_never_read_again() {
    let terms = [everywhere("a", "b b"), everywhere("b", "c"), everywhere("курсио", "курсио код"), everywhere("курсио код", "X"), everywhere("cursio", "Cursio Cursio")];
    assert_eq!(in_prose(&terms, "a"), "b b");
    assert_eq!(in_prose(&terms, "курсио"), "курсио код");
    assert_eq!(in_prose(&terms, "cursio"), "Cursio Cursio");
    assert_eq!(in_prose(&terms, "a b"), "b b c");
}

#[test]
fn the_entries_of_the_project_come_before_those_for_all_projects_and_only_for_its_own_folder() {
    let terms = [everywhere("курсио", "Cursio"), in_project("курсио", "Cursio Dev", "/work/app"), on_computer("курсио", "Cursio Far", "box", "/work/app")];
    let said = |here: Here| apply(&terms, here, Kind::Prose, "открой курсио").text;
    assert_eq!(said(at("/work/app")), "открой Cursio Dev");
    assert_eq!(said(at("/work/app/")), "открой Cursio Dev", "a slash at the end is the same folder");
    assert_eq!(said(at("/work/other")), "открой Cursio");
    assert_eq!(said(Here::default()), "открой Cursio", "a Thread with no project has the entries for all of them");
    assert_eq!(said(Here { machine: Some("box"), project: Some("/work/app"), project_removed: false }), "открой Cursio Far");
    assert_eq!(said(Here { machine: Some("Box"), project: Some("/work/app/"), project_removed: false }), "открой Cursio Far", "the computer is called as the file calls it");
    assert_eq!(said(Here { machine: Some("lab"), project: Some("/work/app"), project_removed: false }), "открой Cursio", "the same folder on another computer is another project");
    // A project that was taken out of the list has its entries kept in the file and does not use them.
    assert_eq!(said(Here { project: Some("/work/app"), project_removed: true, ..Here::default() }), "открой Cursio");
}

#[test]
fn a_word_of_the_project_is_found_before_a_longer_entry_for_all_projects_can_take_it() {
    let terms = [everywhere("курсио код", "Cursio Code"), in_project("курсио", "Cursio Dev", "/work/app")];
    assert_eq!(apply(&terms, at("/work/app"), Kind::Prose, "курсио код").text, "Cursio Dev код");
    assert_eq!(apply(&terms, at("/work/other"), Kind::Prose, "курсио код").text, "Cursio Code");
    let told = apply(&terms, at("/work/app"), Kind::Prose, "курсио");
    // Mended to the new fact that a change says where it stands (`at`): this one is the first word.
    assert_eq!(told.swapped, [Swapped { heard: "курсио".to_string(), text: "Cursio Dev".to_string(), at: 0, of_project: true }]);
    // Where a change stands is told in the corrected text, so a later change is told after the words that the one before it made longer.
    let two = apply(&terms, at("/work/app"), Kind::Prose, "эй курсио и курсио");
    assert_eq!(two.text, "эй Cursio Dev и Cursio Dev");
    assert_eq!(two.swapped.iter().map(|swap| swap.at).collect::<Vec<_>>(), [5, 19]);
    assert!(two.swapped.iter().all(|swap| two.text[swap.at..].starts_with(&swap.text)));
}

#[test]
fn a_path_an_address_a_flag_a_variable_code_or_a_mention_is_left_as_it_is_and_the_word_beside_it_is_not() {
    let terms = [everywhere("курсио", "Cursio")];
    for guarded in [
        "~/курсио/src",
        "/Users/me/курсио",
        "./курсио",
        "курсио/src",
        "C:\\курсио\\x",
        "https://курсио.dev/x",
        "www.курсио.dev",
        "курсио.dev",
        "main.курсио",
        "me@курсио.com",
        "@курсио",
        "#курсио",
        "--курсио",
        "-курсио",
        "$курсио",
        "${курсио}",
        "%курсио%",
        "курсио_dev",
        "курсио=1",
        "foo(курсио)",
        "курсио::new",
        "key:курсио",
        "<курсио>",
        "{курсио}",
        "[курсио]",
        "курсио|less",
        "a&курсио",
        "`курсио`",
        "*курсио*",
    ] {
        assert_eq!(in_prose(&terms, &format!("открой {guarded} курсио")), format!("открой {guarded} Cursio"), "{guarded}");
        assert_eq!(in_prose(&terms, &format!("курсио {guarded}")), format!("Cursio {guarded}"), "{guarded}");
    }
    // Between two backticks everything is code, whatever it looks like; after them it is prose again.
    assert_eq!(in_prose(&terms, "run `cargo курсио now` курсио"), "run `cargo курсио now` Cursio");
    assert_eq!(in_prose(&terms, "курсио `a b` курсио"), "Cursio `a b` Cursio");
}

#[test]
fn words_inserted_into_a_path_already_in_the_field_stay_literal() {
    for (before, after) in [("look in src/", ""), ("open C:\\code\\", ".rs"), ("see ", "/main.rs")] {
        let draft = format!("{before}old{after}");
        assert_eq!(kind_at(&draft, before.len()..before.len() + 3, "курсио"), Kind::Command);
    }
    let before = "look in src/ and ";
    assert_eq!(kind_at(before, before.len()..before.len(), "курсио"), Kind::Prose);
}

#[test]
fn the_dictionary_preserves_fenced_and_inline_code_and_resumes_after_the_closing_mark() {
    let terms = [everywhere("курсио", "Cursio")];
    for (open, close) in [
        ("~~~rust\nlet name = ", "\n~~~\n"),
        ("  ~~~~sh\n~~~\n```\n", "\n~~~~~\n"),
        ("````md\r\n```\r\n", "\r\n````\r\n"),
        ("run ``show `a` ", "`` "),
    ] {
        let put = |draft: &str| kind_at(draft, draft.len()..draft.len(), "курсио");
        assert_eq!(put(open), Kind::Command, "{open:?}");
        let draft = format!("{open}курсио{close}");
        assert_eq!(put(&draft), Kind::Prose, "{draft:?}");
        assert_eq!(in_prose(&terms, &format!("{draft}курсио")), format!("{draft}Cursio"));
    }
}

#[test]
fn a_match_does_not_reach_across_a_guarded_piece() {
    let terms = [everywhere("курсио код", "Cursio Code")];
    assert_eq!(in_prose(&terms, "курсио ~/x код"), "курсио ~/x код");
    assert_eq!(in_prose(&terms, "курсио код ~/x"), "Cursio Code ~/x");
    assert_eq!(in_prose(&terms, "курсио `код`"), "курсио `код`");
}

#[test]
fn words_that_go_to_a_terminal_or_a_line_that_a_program_runs_are_never_changed() {
    let terms = [everywhere("курсио", "Cursio"), in_project("курсио", "Cursio Dev", "/work/app")];
    assert_eq!(apply(&terms, at("/work/app"), Kind::Command, "курсио").text, "курсио");
    assert!(apply(&terms, at("/work/app"), Kind::Command, "курсио").swapped.is_empty());
    assert_eq!(apply(&terms, at("/work/app"), Kind::Prose, "курсио").text, "Cursio Dev");
}

#[test]
fn what_the_words_mean_is_decided_before_anything_is_changed_and_a_change_never_presses_return() {
    let send = ["send".to_string(), "отправь".to_string()];
    let here = Here::default();
    let say = |terms: &[VoiceTerm], words: &str, send_all: bool| {
        let (typing, _) = typed(words, send_all, &send, terms, here, Kind::Prose);
        (typing.text, typing.send)
    };
    let terms = [everywhere("курсио", "Cursio")];
    // The send word that ends the words is taken off first and asks for Return; the change is made in what is typed.
    assert_eq!(say(&terms, "открой курсио send", false), ("открой Cursio".to_string(), true));
    assert_eq!(say(&terms, "открой курсио отправь", false), ("открой Cursio".to_string(), true));
    assert_eq!(say(&terms, "открой курсио", false), ("открой Cursio".to_string(), false));
    assert_eq!(say(&terms, "открой курсио", true), ("открой Cursio".to_string(), true), "sending after every dictation is the setting's");
    assert_eq!(say(&terms, "send", false), (String::new(), true), "only the send word was said");
    // Words that end like a send word, put in by an entry, press nothing and are typed as they are written.
    let ends_like_a_send_word = [everywhere("курсио", "Cursio send")];
    assert_eq!(say(&ends_like_a_send_word, "открой курсио", false), ("открой Cursio send".to_string(), false));
    // And an entry for the words that were said last, which is a send word, is never what is typed in their place.
    let for_the_send_word = [everywhere("send", "Submit")];
    assert_eq!(say(&for_the_send_word, "открой курсио send", false), ("открой курсио".to_string(), true));
}

#[test]
fn a_replacement_that_would_begin_a_command_or_hide_in_the_draft_is_not_used() {
    // A list that did not come through the reader (`settle`) is held to the rule of the entries all the same.
    let terms = [
        everywhere("очисти", "/clear"),
        everywhere("список", "!ls"),
        everywhere("заметка", "#note"),
        everywhere("скрыто", "a\u{200b}b"),
        everywhere("две", "строки\nвторая"),
        everywhere("пусто", ""),
        everywhere("", "ничего"),
        everywhere("тот же", "тот же"),
    ];
    for phrase in ["очисти", "список", "заметка", "скрыто", "пусто", "тот же", "открой очисти список заметка"] {
        assert_eq!(in_prose(&terms, phrase), phrase);
    }
    // One that is held to it and was written with blanks is used as the reader keeps it.
    assert_eq!(in_prose(&terms, "две"), "строки вторая");
}

#[test]
fn a_phrase_with_no_match_is_the_phrase_and_the_words_around_a_match_are_kept() {
    let terms = [everywhere("курсио", "Cursio")];
    assert_eq!(in_prose(&terms, " a  b\tc "), " a  b\tc ");
    assert_eq!(in_prose(&terms, ""), "");
    assert_eq!(in_prose(&[], "курсио"), "курсио");
    // An entry that spells the words as they were heard changes nothing and is not told as a change.
    assert!(apply(&terms, Here::default(), Kind::Prose, "Cursio").swapped.is_empty());
    let cased = [everywhere("cursio", "Cursio")];
    assert!(apply(&cased, Here::default(), Kind::Prose, "Cursio").swapped.is_empty());
    assert_eq!(apply(&cased, Here::default(), Kind::Prose, "cursio").swapped.len(), 1);
}

#[test]
fn speech_that_is_heard_two_ways_is_changed_only_where_it_was_heard_as_the_entry_says() {
    let terms = [everywhere("курсор", "Cursor"), everywhere("курсио", "Cursio"), everywhere("код", "Code")];
    assert_eq!(in_prose(&terms, "курсор курсио курсы"), "Cursor Cursio курсы");
    // A common word that is an entry is changed wherever it stands as a whole word: nothing tells it from the name.
    assert_eq!(in_prose(&terms, "напиши код кода кодом"), "напиши Code кода кодом");
    // The first of two entries for the same words in the same place wins, when a list was not read through the rules (the file never keeps both).
    let two = [everywhere("курсио", "First"), everywhere("курсио", "Second")];
    assert_eq!(in_prose(&two, "курсио"), "First");
}

#[test]
fn the_entries_of_a_file_are_the_same_after_a_restart() {
    let file = "[voice]\nsend_words = [\"send\"]\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio Dev\"\nproject = \"/work/app\"\n\n[[voice_term]]\nheard = \"hello world\"\ntext = \"Hello, World\"\n";
    for _ in 0..2 {
        let config = crate::config::Config::parse(file).unwrap();
        let (here, other) = (at("/work/app"), at("/work/other"));
        let say = |here: Here| typed("скажи hello world курсио send", false, &config.voice.send_words, &config.voice_terms, here, Kind::Prose);
        let (typing, told) = say(here);
        assert_eq!((typing.text.as_str(), typing.send), ("скажи Hello, World Cursio Dev", true));
        assert_eq!(told.len(), 2);
        assert_eq!(say(other).0.text, "скажи Hello, World Cursio");
    }
}

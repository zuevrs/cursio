//! The files that go with the answer to a question of `cursor/ask_question` (`Input::Attach`, build51 p3): the program keeps them for the
//! answer, looks at each once more where it keeps it, and puts their paths in the words of the answer ONCE, as `Attached file: PATH` lines;
//! the label that the window is told says how many and never where. A question that is not asked now keeps none, and what is not a question
//! takes none; the questions of a set that is paged through keep theirs as a question asked alone does (fix120, d3: `answer_files_set.rs`).

use super::*;

/// Files in a folder of this test's own: `(name, size)`, each made of that many bytes.
fn files_of(names: &[(&str, u64)]) -> Vec<String> {
    let dir = crate::testkit::scratch::fresh("answer-files");
    names
        .iter()
        .map(|(name, size)| {
            let path = dir.join(name);
            let file = std::fs::File::create(&path).expect("a file");
            file.set_len(*size).expect("its size");
            path.to_string_lossy().into_owned()
        })
        .collect()
}

/// What the agent was answered to its request `rpc`.
fn the_answer(talk: &Talk, rpc: u64) -> Option<&Value> {
    talk.sent.iter().rev().find(|value| value["id"] == rpc && value.get("result").is_some())
}

/// A question asked alone, with two rows, as request `rpc`: the talk, and the ask's number.
fn which_asked(rpc: u64) -> (Talk, u64) {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(rpc, json!([{"id": "which", "prompt": "Which screenshot?", "options": [{"id": "a", "label": "Left"}, {"id": "b", "label": "Right"}]}])));
    let told = talk.heard();
    let (id, _, _, _) = ask_of(&told);
    (talk, id)
}

/// The notes that the window was told, in order.
fn notes_of(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_files_of_an_answer_are_in_its_words_once_and_the_label_says_how_many_and_not_where() {
    let (mut talk, id) = which_asked(91);
    let paths = files_of(&[("shot-left.png", 12), ("notes.txt", 5)]);
    talk.says(chat::Input::Attach { ask: id, files: paths.clone() });
    assert!(the_answer(&talk, 91).is_none(), "nothing goes to the agent before the answer");
    assert!(talk.heard().is_empty(), "and the window is told nothing of files that are fine");
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some("  the left one  ".into()) });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id, label: Some("Left, the left one \u{b7} 2 files".into()), ok: true }), "{told:?}");
    let words = format!("the left one\n\nAttached file: {}\nAttached file: {}", paths[0], paths[1]);
    assert_eq!(
        the_answer(&talk, 91).unwrap()["result"]["outcome"]["answers"],
        json!([{"questionId": "which", "selectedOptionIds": ["a"], "freeformText": words}])
    );
    // They went once: the next question that is asked has none of them.
    talk.hears(cursor_asks(92, json!([{"id": "which", "prompt": "And now?", "options": [{"id": "a", "label": "Left"}]}])));
    let (next, _, _, _) = ask_of(&talk.heard());
    talk.says(chat::Input::Pick { ask: next, chosen: vec![0], text: Some("again".into()) });
    assert_eq!(
        the_answer(&talk, 92).unwrap()["result"]["outcome"]["answers"],
        json!([{"questionId": "which", "selectedOptionIds": ["a"], "freeformText": "again"}])
    );
}

#[test]
fn a_row_that_answers_by_itself_takes_the_files_with_it_and_one_file_is_said_in_the_singular() {
    let (mut talk, id) = which_asked(93);
    let paths = files_of(&[("trace.log", 40)]);
    talk.says(chat::Input::Attach { ask: id, files: paths.clone() });
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id, label: Some("Right \u{b7} 1 file".into()), ok: true }), "{told:?}");
    assert_eq!(
        the_answer(&talk, 93).unwrap()["result"]["outcome"]["answers"],
        json!([{"questionId": "which", "selectedOptionIds": ["b"], "freeformText": format!("Attached file: {}", paths[0])}])
    );
}

#[test]
fn the_files_are_the_last_that_were_said_and_a_question_let_go_of_takes_them_with_it() {
    let (mut talk, id) = which_asked(94);
    let first = files_of(&[("one.txt", 1), ("two.txt", 2)]);
    let second = files_of(&[("three.txt", 3)]);
    talk.says(chat::Input::Attach { ask: id, files: first });
    talk.says(chat::Input::Attach { ask: id, files: second.clone() });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some("x".into()) });
    assert_eq!(
        the_answer(&talk, 94).unwrap()["result"]["outcome"]["answers"][0]["freeformText"],
        json!(format!("x\n\nAttached file: {}", second[0])),
        "what was said last replaces what was said before"
    );
    // A question that is let go of drops its files: the next one is not given them.
    let (mut talk, id) = which_asked(95);
    talk.says(chat::Input::Attach { ask: id, files: files_of(&[("gone.txt", 1)]) });
    talk.says(chat::Input::Answer { ask: id, choice: None });
    assert_eq!(the_answer(&talk, 95).unwrap()["result"]["outcome"]["outcome"], "skipped");
    talk.hears(cursor_asks(96, json!([{"id": "which", "prompt": "Again?", "options": [{"id": "a", "label": "Yes"}]}])));
    let (next, _, _, _) = ask_of(&talk.heard());
    talk.says(chat::Input::Pick { ask: next, chosen: vec![0], text: Some("yes".into()) });
    assert_eq!(the_answer(&talk, 96).unwrap()["result"]["outcome"]["answers"][0]["freeformText"], json!("yes"));
}

#[cfg_attr(windows, ignore = "the note for a file that is too large names it by its path cut short with an ellipsis, not by the name the test looks for")]
#[test]
fn a_file_that_is_gone_or_too_large_or_one_too_many_is_not_kept_and_a_note_says_why() {
    let (mut talk, id) = which_asked(97);
    let mut paths = files_of(&[("ok.txt", 10), ("huge.bin", crate::answer_files::MOST_BYTES + 1)]);
    paths.push("/nonexistent-cursio-folder/missing.txt".into());
    paths.extend(files_of(&[("b1.txt", 1), ("b2.txt", 1), ("b3.txt", 1), ("b4.txt", 1), ("b5.txt", 1), ("b6.txt", 1)]));
    talk.says(chat::Input::Attach { ask: id, files: paths.clone() });
    let notes = notes_of(&talk.heard());
    assert_eq!(notes.len(), 1, "one note for all of them: {notes:?}");
    assert!(notes[0].contains("huge.bin is not attached: it is larger than 10 MB"), "{}", notes[0]);
    assert!(notes[0].contains("more are not attached"), "the rest are counted: {}", notes[0]);
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some("see".into()) });
    let words = the_answer(&talk, 97).unwrap()["result"]["outcome"]["answers"][0]["freeformText"].as_str().unwrap().to_string();
    let kept: Vec<&str> = words.lines().filter(|line| line.starts_with("Attached file: ")).collect();
    assert_eq!(kept.len(), crate::answer_files::MOST_FILES, "{words}");
    assert!(kept[0].ends_with("ok.txt"), "the files that fit stay in the order they were given: {words}");
    assert!(!words.contains("huge.bin") && !words.contains("missing.txt") && !words.contains("b5.txt"), "{words}");
}

#[test]
fn a_permission_or_a_question_that_is_not_asked_now_keeps_no_files() {
    // Mended to the new fact (fix120, d3): the questions of a set that is paged through DO keep files now (`answer_files_set.rs`); what keeps
    // none is an ask that is no question, which is told why in a note, and the words of a note have changed with it.
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(permission_request(98, "call-98", &ALLOW_OR_NOT));
    let (id, _, _, _) = ask_of(&talk.heard());
    talk.says(chat::Input::Attach { ask: id, files: files_of(&[("a.txt", 1)]) });
    let notes = notes_of(&talk.heard());
    assert_eq!(notes.len(), 1, "a window that sends them anyway is told why: {notes:?}");
    assert!(notes[0].contains("only with the answer to a question"), "{}", notes[0]);
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    let answer = the_answer(&talk, 98).unwrap()["result"].to_string();
    assert!(!answer.contains("Attached file"), "{answer}");
    // Files for an ask that does not wait are nobody's, and nothing is said of them.
    let (mut talk, id) = which_asked(99);
    talk.says(chat::Input::Attach { ask: id + 50, files: files_of(&[("b.txt", 1)]) });
    assert!(talk.heard().is_empty());
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some("plain".into()) });
    assert_eq!(the_answer(&talk, 99).unwrap()["result"]["outcome"]["answers"][0]["freeformText"], json!("plain"));
}

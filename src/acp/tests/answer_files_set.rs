//! The files of an answer in a SET of questions that is paged through (`Input::Attach`, fix120 d3, b307): each question of the set keeps the
//! files that were attached to ITS answer, a step back and on gives them back to the window (`Shape::files`), and the agent is told all the
//! answers at the end, each with its own files ONCE, as `Attached file: PATH` lines in its words (`answer_files::fold`). A question that is
//! asked alone keeps them as it did (`answer_files.rs`).

use super::*;

/// Files in a folder of this test's own: `(name, size)`, each made of that many bytes.
fn files_of(names: &[(&str, u64)]) -> Vec<String> {
    let dir = crate::testkit::scratch::fresh("answer-files-set");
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

/// A set of two questions (`mode`: Agent or Plan, `tests`: Yes or No, in which several may be chosen) asked as request `rpc`: the talk and the
/// ask's number.
fn set_asked(rpc: u64) -> (Talk, u64) {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(rpc, two_questions()));
    let told = talk.heard();
    let (id, _, _, _) = ask_of(&told);
    (talk, id)
}

/// The question that the window was last told of: its words and its shape.
fn told_question(told: &[chat::Event]) -> (String, chat::Shape) {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { title, shape, .. } => Some((title.clone(), shape.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question in {told:?}"))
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
fn each_question_of_a_set_takes_its_own_files_and_the_agent_is_told_all_of_them_once_at_the_end() {
    let (mut talk, id) = set_asked(61);
    let first = files_of(&[("shot.png", 12), ("trace.log", 5)]);
    let second = files_of(&[("notes.md", 7)]);
    talk.says(chat::Input::Attach { ask: id, files: first.clone() });
    assert!(talk.heard().is_empty(), "files that are fine are not told back");
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: None });
    let (title, shape) = told_question(&talk.heard());
    assert_eq!((title.as_str(), shape.step), ("Run the tests?", Some((1, 2))));
    assert!(shape.files.is_empty(), "the files of the first question are not on the second: {shape:?}");
    assert!(the_answer(&talk, 61).is_none(), "nothing goes to the agent before the last question is answered");
    talk.says(chat::Input::Attach { ask: id, files: second.clone() });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![1], text: Some("  quick  ".into()) });
    let told = talk.heard();
    let label = "Agent \u{b7} 2 files \u{b7} No, quick \u{b7} 1 file";
    assert!(told.contains(&chat::Event::Answered { id, label: Some(label.into()), ok: true }), "{told:?}");
    assert_eq!(
        the_answer(&talk, 61).unwrap()["result"]["outcome"]["answers"],
        json!([
            {"questionId": "mode", "selectedOptionIds": ["agent"], "freeformText": format!("Attached file: {}\nAttached file: {}", first[0], first[1])},
            {"questionId": "tests", "selectedOptionIds": ["no"], "freeformText": format!("quick\n\nAttached file: {}", second[0])},
        ])
    );
    assert!(talk.asks_is_empty());
}

#[test]
fn the_files_of_one_question_are_not_given_to_the_next_and_a_question_with_none_has_no_words_of_files() {
    let (mut talk, id) = set_asked(62);
    let first = files_of(&[("one.txt", 1)]);
    talk.says(chat::Input::Attach { ask: id, files: first.clone() });
    // A row that is the whole answer is said by its offer (`Input::Answer`), as the window says it for a question of a set too.
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    assert_eq!(
        the_answer(&talk, 62).unwrap()["result"]["outcome"]["answers"],
        json!([
            {"questionId": "mode", "selectedOptionIds": ["plan"], "freeformText": format!("Attached file: {}", first[0])},
            {"questionId": "tests", "selectedOptionIds": ["yes"]},
        ]),
        "the second question was told no files and says none"
    );
}

#[test]
fn going_back_gives_the_window_the_files_of_the_question_and_what_it_says_again_takes_their_place() {
    let (mut talk, id) = set_asked(63);
    let first = files_of(&[("one.txt", 1), ("two.txt", 2)]);
    talk.says(chat::Input::Attach { ask: id, files: first.clone() });
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![1], text: None });
    let (title, shape) = told_question(&talk.heard());
    assert_eq!((title.as_str(), shape.step, shape.files.is_empty()), ("Run the tests?", Some((1, 2)), true));
    // Back to the first: it comes as it was left, with its two files.
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![], text: None });
    let (title, shape) = told_question(&talk.heard());
    assert_eq!((title.as_str(), shape.picked.as_slice(), shape.files.as_slice()), ("Which mode?", &[1][..], first.as_slice()));
    // The window took one off and says the one that is left: it takes the place of both, and a step says nothing to the agent.
    talk.says(chat::Input::Attach { ask: id, files: first[..1].to_vec() });
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![1], text: None });
    talk.heard();
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![], text: None });
    let (_, shape) = told_question(&talk.heard());
    assert_eq!(shape.files, first[..1].to_vec());
    // A window that has none left says nothing: what was kept for the question is no more, and its pick is.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![1], text: None });
    talk.heard();
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![], text: None });
    let (_, shape) = told_question(&talk.heard());
    assert!(shape.files.is_empty() && shape.picked == [1], "{shape:?}");
    assert!(the_answer(&talk, 63).is_none(), "no step said anything to the agent");
}

#[test]
fn files_that_were_left_with_no_answer_are_kept_for_the_question_and_are_no_answer() {
    let (mut talk, id) = set_asked(64);
    let first = files_of(&[("only.txt", 3)]);
    // On from the first with files and nothing picked (a window does not offer it, but it may say it): the files are kept for the question.
    talk.says(chat::Input::Attach { ask: id, files: first.clone() });
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![], text: None });
    talk.heard();
    // The last is answered, and the first, which was never answered, is asked first, with its file on it.
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: None });
    let (title, shape) = told_question(&talk.heard());
    assert_eq!((title.as_str(), shape.step, shape.picked.is_empty(), shape.files.as_slice()), ("Which mode?", Some((0, 2)), true, first.as_slice()));
    assert!(the_answer(&talk, 64).is_none(), "a question that has files and no answer is not answered");
    // It is answered (the window says its files again), the second is asked again with what was kept of it, and then both go to the agent.
    talk.says(chat::Input::Attach { ask: id, files: first.clone() });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![1], text: None });
    let (title, shape) = told_question(&talk.heard());
    assert_eq!((title.as_str(), shape.picked.as_slice()), ("Run the tests?", &[0][..]));
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: None });
    assert_eq!(
        the_answer(&talk, 64).unwrap()["result"]["outcome"]["answers"],
        json!([
            {"questionId": "mode", "selectedOptionIds": ["plan"], "freeformText": format!("Attached file: {}", first[0])},
            {"questionId": "tests", "selectedOptionIds": ["yes"]},
        ])
    );
}

#[test]
fn a_file_that_is_too_large_is_refused_in_a_note_in_a_set_too_and_a_set_let_go_of_takes_its_files_with_it() {
    let (mut talk, id) = set_asked(65);
    let paths = files_of(&[("huge.bin", crate::answer_files::MOST_BYTES + 1), ("ok.txt", 1)]);
    talk.says(chat::Input::Attach { ask: id, files: paths.clone() });
    let notes = notes_of(&talk.heard());
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("huge.bin is not attached: it is larger than 10 MB"), "{}", notes[0]);
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: None });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: None });
    assert_eq!(
        the_answer(&talk, 65).unwrap()["result"]["outcome"]["answers"][0]["freeformText"],
        json!(format!("Attached file: {}", paths[1])),
        "the file that fits goes, the one that does not does not"
    );
    // A set that is let go of is skipped whole, and what was attached to it is gone: the next one is not given it.
    let (mut talk, id) = set_asked(66);
    talk.says(chat::Input::Attach { ask: id, files: files_of(&[("gone.txt", 1)]) });
    talk.says(chat::Input::Answer { ask: id, choice: None });
    assert_eq!(the_answer(&talk, 66).unwrap()["result"]["outcome"]["outcome"], "skipped");
    talk.hears(cursor_asks(67, json!([{"id": "which", "prompt": "Again?", "options": [{"id": "a", "label": "Yes"}]}])));
    let (next, _, _, _) = ask_of(&talk.heard());
    talk.says(chat::Input::Pick { ask: next, chosen: vec![0], text: Some("yes".into()) });
    assert_eq!(the_answer(&talk, 67).unwrap()["result"]["outcome"]["answers"][0]["freeformText"], json!("yes"));
}

#[test]
fn what_is_not_a_question_takes_no_files_and_a_window_that_says_them_anyway_is_told_why() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(permission_request(68, "call-1", &ALLOW_OR_NOT));
    let (id, _, _, _) = ask_of(&talk.heard());
    talk.says(chat::Input::Attach { ask: id, files: files_of(&[("a.txt", 1)]) });
    let notes = notes_of(&talk.heard());
    assert_eq!(notes, ["files go only with the answer to a question".to_string()], "{notes:?}");
}

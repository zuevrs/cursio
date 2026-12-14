//! What a Thread's own choice of a scene keeps (`thread_scene`): the rules of the table (the newest last, the oldest beyond 200 forgotten, an id that is no id refused) and the file (whole, read
//! again, a file that does not read set aside, a row that does not read left out, a second Cursio's choice not lost).

use super::*;
use crate::testkit::scratch::Scratch;
use std::fs;

fn scene(key: &str) -> ThreadBackground {
    ThreadBackground::Scene(key.to_string())
}

#[test]
fn a_thread_that_chose_has_its_scene_and_one_that_did_not_has_none() {
    let mut kept = Kept::default();
    assert_eq!(kept.of("a"), None);
    assert!(kept.choose("a", &scene("open-scenes/night-reef")));
    assert!(kept.choose("b", &scene("open-scenes/dusk")));
    assert_eq!(kept.of("a"), Some(scene("open-scenes/night-reef")));
    assert_eq!(kept.of("b"), Some(scene("open-scenes/dusk")));
    assert_eq!(kept.of("c"), None);
}

#[test]
fn a_thread_that_chooses_again_has_one_row_and_it_is_the_newest() {
    let mut kept = Kept::default();
    kept.choose("a", &scene("open-scenes/dots"));
    kept.choose("b", &scene("open-scenes/dusk"));
    kept.choose("a", &scene("open-scenes/aurora"));
    assert_eq!(kept.len(), 2);
    assert_eq!(kept.rows.last().map(|row| row.thread.as_str()), Some("a"));
    assert_eq!(kept.of("a"), Some(scene("open-scenes/aurora")));
}

#[test]
fn the_oldest_choices_beyond_two_hundred_are_forgotten_and_a_thread_that_chose_again_is_not_the_oldest() {
    let mut kept = Kept::default();
    for n in 0..MOST {
        kept.choose(&format!("t{n}"), &scene("open-scenes/dots"));
    }
    assert_eq!(kept.len(), MOST, "two hundred Threads fit");
    kept.choose("t0", &scene("open-scenes/dusk"));
    kept.choose("new", &scene("open-scenes/aurora"));
    assert_eq!(kept.len(), MOST, "one more forgot one");
    assert_eq!(kept.of("t1"), None, "the oldest is the one that went");
    assert_eq!(kept.of("t0"), Some(scene("open-scenes/dusk")), "a Thread that chose again is the newest, not the oldest");
    assert_eq!(kept.of("new"), Some(scene("open-scenes/aurora")));
    for n in 0..300 {
        kept.choose(&format!("x{n}"), &scene("open-scenes/dots"));
    }
    assert_eq!(kept.len(), MOST, "however many choose, the table stays at two hundred");
    assert!(kept.of("x99").is_none() && kept.of("x100").is_some() && kept.of("x299").is_some(), "the last two hundred are the ones kept");
    assert_eq!(kept.of("t0"), None);
}

#[test]
fn an_id_that_is_no_id_is_not_kept() {
    let mut kept = Kept::default();
    let too_long = "a".repeat(LONGEST_ID + 1);
    for id in ["", too_long.as_str(), "a\nb", "a\u{0}b", "tab\there"] {
        assert!(!valid(id), "{id:?}");
        assert!(!kept.choose(id, &scene("open-scenes/dots")), "{id:?}");
    }
    assert!(kept.is_empty());
    assert!(kept.choose(&"a".repeat(LONGEST_ID), &scene("open-scenes/dots")), "the longest id that is kept");
    assert!(valid("019a77c1-4e0a-4f0c-8f0c-0123456789ab"), "a session id of an agent");
}

#[test]
fn a_thread_that_follows_its_project_again_has_its_row_taken_out() {
    let mut kept = Kept::default();
    kept.choose("a", &scene("open-scenes/dots"));
    kept.choose("b", &scene("open-scenes/dusk"));
    assert!(kept.forget("a"));
    assert_eq!(kept.of("a"), None);
    assert_eq!(kept.of("b"), Some(scene("open-scenes/dusk")), "the others stay");
    assert!(!kept.forget("a"), "a Thread that had none had nothing taken out");
}

#[test]
fn a_row_whose_word_names_no_setting_is_no_choice() {
    let kept: Kept = serde_json::from_str(r#"{"rows":[{"thread":"a","scene":"not a key"},{"thread":"b","scene":"open-scenes/dusk"}]}"#).expect("a file that reads");
    assert_eq!(kept.of("a"), None, "the Thread follows its project, as it does with no row");
    assert_eq!(kept.of("b"), Some(scene("open-scenes/dusk")));
}

/// A folder of its own for the table, and the file in it; the table is read afresh from it.
fn in_folder(label: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(label);
    let folder = scratch.create().to_path_buf();
    use_folder(Some(&folder));
    let file = folder.join(FILE_NAME);
    (scratch, file)
}

#[test]
fn a_choice_is_written_whole_and_is_there_after_the_table_is_read_again() {
    let (_scratch, file) = in_folder("thread-scene-file");
    assert!(!any(), "a person who chose nothing has an empty table");
    assert!(!file.exists(), "and no file is made until a choice is");
    choose("session-1", &scene("open-scenes/night-reef")).expect("it is written");
    assert!(any());
    assert_eq!(of("session-1"), Some(scene("open-scenes/night-reef")));
    let text = fs::read_to_string(&file).expect("the file");
    assert!(text.contains("session-1") && text.contains("open-scenes/night-reef"), "{text}");
    use_folder(file.parent());
    assert_eq!(of("session-1"), Some(scene("open-scenes/night-reef")), "read from the file by a window that starts afresh");
    forget("session-1").expect("it is written");
    use_folder(file.parent());
    assert!(!any(), "the Thread follows its project again, and the file says so");
}

#[test]
fn a_file_that_does_not_read_is_set_aside_before_a_choice_takes_its_place() {
    let (_scratch, file) = in_folder("thread-scene-bad");
    fs::write(&file, "{ this was cut half way").expect("a file that a crash cut");
    assert!(!any(), "it reads as nothing");
    choose("a", &scene("open-scenes/dots")).expect("it is written");
    assert_eq!(fs::read_to_string(file.with_extension("json.bad")).expect("kept aside"), "{ this was cut half way");
    use_folder(file.parent());
    assert_eq!(of("a"), Some(scene("open-scenes/dots")));
}

#[test]
fn a_row_that_this_build_cannot_read_is_left_out_and_the_rows_round_it_stay() {
    let (_scratch, file) = in_folder("thread-scene-rows");
    fs::write(&file, r#"{"rows":[{"thread":"a","scene":"open-scenes/dusk"},{"thread":7},{"thread":"c","scene":"open-scenes/dots"}]}"#).expect("a file of a newer build");
    assert_eq!(of("a"), Some(scene("open-scenes/dusk")));
    assert_eq!(of("c"), Some(scene("open-scenes/dots")));
    assert!(!file.with_extension("json.bad").exists(), "a file that reads is not set aside for the row that does not");
}

#[test]
fn a_second_window_that_chose_meanwhile_is_not_lost() {
    let (_scratch, file) = in_folder("thread-scene-two");
    choose("mine", &scene("open-scenes/dots")).expect("written");
    // The other Cursio keeps a choice in the same file while this one holds its table.
    fs::write(&file, r#"{"rows":[{"thread":"mine","scene":"open-scenes/dots"},{"thread":"theirs","scene":"open-scenes/aurora"}]}"#).expect("the other's write");
    choose("again", &scene("open-scenes/dusk")).expect("written");
    use_folder(file.parent());
    assert_eq!((of("mine"), of("theirs"), of("again")), (Some(scene("open-scenes/dots")), Some(scene("open-scenes/aurora")), Some(scene("open-scenes/dusk"))));
}

/// The folder that does not answer is a question that is out for it (`stuck_disk::hold_out`), and the file in it is a real one that could be read at once: a press that reads it all the same is the one
/// that fails, by the table it shows and by the file it writes over. What is chosen meanwhile is worn at once and is done to the file, whole, when the folder answers.
#[test]
fn a_choice_while_the_state_folder_does_not_answer_comes_back_at_once_and_is_done_to_the_file_when_it_answers() {
    let (_scratch, file) = in_folder("thread-scene-held-out");
    let before = r#"{"rows":[{"thread":"older","scene":"open-scenes/dusk"},{"thread":"other","scene":"open-scenes/dots"}]}"#;
    fs::write(&file, before).expect("a file that holds two choices");
    let place = crate::stuck_disk::place_of("thread_scene", file.parent().expect("its folder"));
    let release = crate::testkit::stuck_disk::hold_out(&place);
    let began = std::time::Instant::now();
    let chosen = choose("mine", &scene("open-scenes/aurora"));
    let took = began.elapsed();
    assert!(took < crate::testkit::slack_for(std::time::Duration::from_secs(2)), "the press waited {took:?} for a folder that does not answer");
    assert!(chosen.is_ok(), "{chosen:?}");
    assert_eq!(of("mine"), Some(scene("open-scenes/aurora")), "the Thread wears it at once");
    assert_eq!(of("other"), None, "what the file says is not known while it has not answered");
    forget("older").expect("worn");
    assert_eq!(fs::read_to_string(&file).expect("the file"), before, "nothing is written over a file that was not read");
    release.send(()).expect("the question ends");
    crate::testkit::stuck_disk::until_back(&place);
    let worn = (of("mine"), of("older"), of("other"));
    assert_eq!(worn, (Some(scene("open-scenes/aurora")), None, Some(scene("open-scenes/dots"))), "the file's table is worn once it answers, with what was chosen meanwhile done to it");
    let kept = read(&file);
    assert_eq!((kept.of("mine"), kept.of("older"), kept.of("other")), worn, "and the file has it too");
}

#[test]
fn a_choice_that_cannot_be_written_is_worn_until_the_window_is_closed_and_says_why() {
    let (scratch, file) = in_folder("thread-scene-blocked");
    // A folder where the file should be: nothing can be written there.
    fs::create_dir_all(&file).expect("a folder in the file's place");
    assert!(choose("a", &scene("open-scenes/dots")).is_err(), "the failure is told");
    assert_eq!(of("a"), Some(scene("open-scenes/dots")), "the window wears it all the same");
    drop(scratch);
}

//! What a frame of a Thread reads of the window's own files is bounded: the table of the scenes that Threads chose (`thread_scene`) and the choices about a scene's sound (`scene_sound::prefs`) are read the first time a
//! frame asks, and a state folder that does not answer holds that frame for a blink and no frame after it. What was not read is nobody's choice for now, is not kept as such, and is read when the disk comes back; a
//! press that changes a choice while the folder does not answer writes nothing over what could not be read. The folder that does not answer is a question that is out for it (`stuck_disk::hold_out`).

use super::backdrops::thread_scene;
use super::scene_paint::sound::prefs;
use crate::stuck_disk::place_of;
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::time::{Duration, Instant};

#[test]
fn the_first_frame_of_a_thread_is_not_held_by_a_state_folder_that_does_not_answer_and_the_table_is_read_when_it_has_come_back() {
    let folder = Scratch::new("bounded-presses-thread-scene");
    folder.create();
    std::fs::write(folder.path().join("thread-scenes.json"), r#"{"rows":[{"thread":"bounded-presses-thread","scene":"open-scenes/dusk"}]}"#).unwrap();
    thread_scene::use_folder(Some(folder.path()));
    let place = place_of("thread_scene", folder.path());
    let release = hold_out(&place);
    let began = Instant::now();
    let seen: Vec<bool> = (0..20).map(|_| thread_scene::any()).collect();
    let took = began.elapsed();
    assert!(took < slack_for(Duration::from_secs(2)), "twenty frames waited {took:?} for a folder that does not answer");
    assert!(seen.iter().all(|any| !*any), "nobody is known to have chosen a scene while the file has not been read");
    release.send(()).unwrap();
    until_back(&place);
    assert!(thread_scene::any(), "the table is read when the folder answers: what was not read before was not kept as empty");
}

#[test]
fn the_speaker_in_the_head_of_a_thread_is_not_held_by_a_state_folder_that_does_not_answer_and_the_choice_is_read_when_it_has_come_back() {
    let folder = Scratch::new("bounded-presses-scene-sound");
    folder.create();
    std::fs::write(folder.path().join("scene-prefs.json"), r#"{"sound": true}"#).unwrap();
    prefs::use_folder(Some(folder.path().to_path_buf()));
    let place = place_of("scene_sound", folder.path());
    let release = hold_out(&place);
    let began = Instant::now();
    let said: Vec<bool> = (0..20).map(|_| prefs::get().on).collect();
    let took = began.elapsed();
    assert!(took < slack_for(Duration::from_secs(2)), "twenty looks waited {took:?} for a folder that does not answer");
    assert!(said.iter().all(|on| !*on), "sound is off while the file has not been read");
    release.send(()).unwrap();
    until_back(&place);
    assert!(prefs::get().on, "the choice is read when the folder answers: what was not read before was not kept as the defaults");
}

#[test]
fn a_press_on_the_speaker_while_the_folder_does_not_answer_is_for_this_run_and_writes_nothing_over_what_was_not_read() {
    let folder = Scratch::new("bounded-presses-scene-sound-press");
    folder.create();
    let file = folder.path().join("scene-prefs.json");
    let before = r#"{"sound": true, "volume": "loud"}"#;
    std::fs::write(&file, before).unwrap();
    prefs::use_folder(Some(folder.path().to_path_buf()));
    let place = place_of("scene_sound", folder.path());
    let _release = hold_out(&place);
    let pressed = prefs::change(|choice| choice.ambience = false);
    assert!(!pressed.ambience, "the choice is the window's for this run");
    assert!(!prefs::get().ambience, "and it stands as it was pressed");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "nothing is written over a file that was not read");
}

#[test]
fn a_second_press_while_the_folder_does_not_answer_writes_nothing_over_what_was_not_read_either() {
    let folder = Scratch::new("bounded-presses-scene-sound-second-press");
    folder.create();
    let file = folder.path().join("scene-prefs.json");
    let before = r#"{"sound": true, "volume": "loud"}"#;
    std::fs::write(&file, before).unwrap();
    prefs::use_folder(Some(folder.path().to_path_buf()));
    let place = place_of("scene_sound", folder.path());
    let release = hold_out(&place);
    prefs::change(|choice| choice.ambience = false);
    let second = prefs::change(|choice| choice.fireworks_auto = false);
    assert!(!second.ambience && !second.fireworks_auto, "both presses stand for this run");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "the second press writes nothing over a file that was not read, as the first did not");
    release.send(()).unwrap();
    until_back(&place);
    let heard = prefs::get();
    assert!(heard.on && heard.volume == crate::config::SoundVolume::Loud, "what the file says is the person's when it answers: {heard:?}");
}

//! What the person chose about a scene's sound and the show of fireworks, as logic: nothing chosen is sound off, a file that says something else is the choice of nobody, every choice is written whole and read
//! back, and a folder that cannot be written does not lose the choice for the run.

use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-scene-prefs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn nothing_chosen_is_sound_off_at_the_middle_volume_with_the_ambience_and_the_show_on() {
    assert_eq!(Prefs::default(), Prefs { on: false, volume: SoundVolume::Normal, ambience: true, fireworks_auto: true });
    use_folder(None);
    assert_eq!(get(), Prefs::default(), "no folder, no choice");
}

#[test]
fn a_file_that_is_none_or_says_something_else_is_the_choice_of_nobody_and_what_it_leaves_out_is_too() {
    for text in ["", "not json", "[]", "null", "42", "{\"sound\": \"yes\"}", "{\"volume\": \"deafening\"}", "{\"sound\": 1, \"ambience\": \"no\"}", "{\"fireworks_auto\": null}"] {
        assert_eq!(Prefs::read(text), Prefs::default(), "{text:?}");
    }
    assert_eq!(Prefs::read("{\"sound\": true}"), Prefs { on: true, ..Prefs::default() });
    assert_eq!(Prefs::read("{\"ambience\": false, \"volume\": \"loud\", \"fireworks_auto\": false}"), Prefs { on: false, volume: SoundVolume::Loud, ambience: false, fireworks_auto: false });
}

#[test]
fn every_choice_is_written_whole_and_read_back_and_the_words_of_the_volume_are_the_settings_own() {
    for on in [false, true] {
        for volume in SoundVolume::ALL {
            for ambience in [false, true] {
                for fireworks_auto in [false, true] {
                    let prefs = Prefs { on, volume, ambience, fireworks_auto };
                    assert_eq!(Prefs::read(&prefs.text()), prefs);
                }
            }
        }
    }
    for volume in SoundVolume::ALL {
        assert_eq!(volume_of(volume.word()), Some(volume));
    }
    assert!(Prefs::default().text().ends_with('\n'), "a file ends in a new line");
}

#[test]
fn a_change_is_kept_in_the_file_for_the_next_run_and_the_file_is_the_person_s_own() {
    let dir = folder("change");
    use_folder(Some(dir.clone()));
    assert!(!get().on);
    let changed = change(|prefs| {
        prefs.on = true;
        prefs.volume = SoundVolume::Loud;
    });
    assert!(changed.on && get().on);
    forget();
    let again = get();
    assert!(again.on && again.volume == SoundVolume::Loud && again.ambience, "the next run finds what was chosen, and what was not is as it was");
    let file = dir.join(FILE);
    assert!(std::fs::read_to_string(&file).unwrap().contains("\"sound\": true"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600, "nobody else's");
    }
    change(|prefs| prefs.on = false);
    forget();
    assert!(!get().on, "and it turns off the same way");
    use_folder(None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_folder_that_cannot_be_written_does_not_lose_the_choice_for_this_run() {
    let dir = folder("unwritable");
    let file = dir.join("a-file-and-no-folder");
    std::fs::write(&file, "x").unwrap();
    use_folder(Some(file));
    assert!(!change(|prefs| prefs.fireworks_auto = false).fireworks_auto);
    assert!(!get().fireworks_auto, "the run goes on with what was chosen");
    use_folder(None);
    let _ = std::fs::remove_dir_all(dir);
}

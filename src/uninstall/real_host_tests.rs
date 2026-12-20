//! Tests only: which folders a run on this computer names as what stays (`Host::real`) where a safe start has moved the folders that Cursio reads from its environment: a command typed in a pane of the window
//! of a safe start has `CURSIO_HOME` at the empty folder of that window, and the card must name the folders of the person. Every folder is one that the test makes in a folder of its own; no variable of the
//! environment is read or set here, and no folder of a person is asked (`persons_data_dir` is not called: the test gives the folder).

use super::window_steps_tests::host;
use super::*;
use std::ffi::OsString;

#[test]
fn a_pane_of_a_safe_start_has_the_persons_own_state_folder_and_no_home_of_the_windows_for_the_pictures_and_any_other_program_has_what_its_environment_says() {
    let scratch = PathBuf::from("/tmp/cursio-safe-4242-1797552543");
    let persons = PathBuf::from("/home/me/.local/state/cursio");
    let home = Some(OsString::from(&scratch));
    // In a pane of a safe start the environment is the window's: the folder that it says is the empty one, and the person's own is the one that is asked for.
    assert_eq!(persons_folders(home.clone(), scratch.clone(), true, None, || persons.clone()), (persons.clone(), None));
    // Anywhere else it is what the environment says, and the folder of the person is not asked at all.
    let asked = || -> PathBuf { panic!("the folder of the person is asked of a program that is not in a safe start") };
    assert_eq!(persons_folders(home.clone(), scratch.clone(), false, None, asked), (scratch, home));
    assert_eq!(persons_folders(None, persons.clone(), false, None, asked), (persons, None));
}

#[test]
fn a_pane_of_a_safe_start_that_was_told_of_the_home_of_the_persons_own_cursio_has_the_state_and_the_pictures_there_and_no_other_program_takes_one_from_a_word() {
    let scratch = PathBuf::from("/tmp/cursio-safe-4242-1797552543");
    let told = Some(OsString::from("/data/ann"));
    let home = Some(OsString::from(&scratch));
    // The state is in the home that the person gave their Cursio, and the pictures are found from it too. The usual folder is not looked at.
    let asked = || -> PathBuf { panic!("the usual folder is asked of a safe start that was told of the home of the person's Cursio") };
    assert_eq!(persons_folders(home.clone(), scratch.clone(), true, told.clone(), asked), (PathBuf::from("/data/ann"), told.clone()));
    // A program that is not in a safe start is not moved by what it happens to be told of.
    assert_eq!(persons_folders(home.clone(), scratch.clone(), false, told, asked), (scratch, home));
}

#[test]
fn the_card_of_a_pane_of_a_safe_start_names_the_state_of_the_person_and_not_the_empty_folder_of_the_window() {
    let root = crate::testkit::scratch::fresh("real-host-safe");
    // The folder of the person's state, with what a person has in it, and the folder of the window of a safe start, which is empty but for what it made when it began.
    let persons = root.join("Users").join("Ann").join("AppData").join("Local").join("cursio");
    let scratch = root.join("cursio-safe-4242-1797552543");
    std::fs::create_dir_all(&persons).unwrap();
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::write(persons.join("history.json"), b"{\"threads\":[1,2,3]}").unwrap();
    std::fs::write(persons.join("layout.json"), b"{}").unwrap();
    std::fs::write(scratch.join("log"), b"x").unwrap();

    let (data, _) = persons_folders(Some(OsString::from(&scratch)), scratch.clone(), true, None, || persons.clone());
    let host = Host { data, ..host() };
    let state = PLACES.iter().find(|row| row.key == "state").expect("the state is a row of the table").what;
    let card = stays(&host);
    let place = card.iter().find(|place| place.what == state).unwrap_or_else(|| panic!("the state is not on the card: {card:?}"));
    assert_eq!(place.shown, Some(command_link::shown(&persons, Some(host.home()))), "it says where the history, the layout and the drafts of the person are");
    assert_eq!(place.away, take_folder_away(&persons), "and the line that takes away that folder, and no other");
    assert_eq!(place.size, Some(crate::figures::size_words(19 + 2)), "with what the folder holds: the person's files, and none of the window's own");
    let named = format!("{card:?}");
    assert!(!named.contains("cursio-safe-"), "no row of the card names the folder of the window: {named}");
}

#[test]
fn the_card_of_a_pane_of_a_safe_start_names_the_home_that_the_person_gave_their_cursio_and_not_the_usual_folder() {
    let root = crate::testkit::scratch::fresh("real-host-safe-home");
    // The person keeps the state of their Cursio in a folder of their own choosing. The usual folder is there as well, with what another Cursio left in it, and the folder of the window is the empty one.
    let given = root.join("Elsewhere").join("ann-cursio");
    let usual = root.join("usual-of-ann").join("cursio");
    let scratch = root.join("cursio-safe-4242-1797552543");
    for folder in [&given, &usual, &scratch] {
        std::fs::create_dir_all(folder).unwrap();
    }
    std::fs::write(given.join("history.json"), b"{\"threads\":[]}").unwrap();
    std::fs::write(usual.join("history.json"), b"{\"threads\":[1,2,3]}").unwrap();
    std::fs::write(usual.join("layout.json"), b"{}").unwrap();
    std::fs::write(scratch.join("log"), b"x").unwrap();

    let asked = || -> PathBuf { panic!("the usual folder is asked of a safe start that was told of the home of the person's Cursio") };
    let (data, pictures_home) = persons_folders(Some(OsString::from(&scratch)), scratch.clone(), true, Some(OsString::from(&given)), asked);
    let host = Host { data, ..host() };
    let state = PLACES.iter().find(|row| row.key == "state").expect("the state is a row of the table").what;
    let card = stays(&host);
    let place = card.iter().find(|place| place.what == state).unwrap_or_else(|| panic!("the state is not on the card: {card:?}"));
    assert_eq!(place.shown, Some(command_link::shown(&given, Some(host.home()))), "it says where the state of the person is: in the home that they gave");
    assert_eq!(place.away, take_folder_away(&given), "and the line that takes away that folder, and no other");
    assert_eq!(place.size, Some(crate::figures::size_words(14)), "with what that folder holds, and nothing of the usual folder's or the window's");
    let named = format!("{card:?}");
    assert!(!named.contains("cursio-safe-") && !named.contains("usual-of-ann"), "no row of the card names the folder of the window or the usual one: {named}");
    // The pictures of Point at the screen are found from the same home.
    assert_eq!(pictures_home, Some(OsString::from(&given)));
    #[cfg(feature = "gui")]
    assert_eq!(crate::region::directory_in(pictures_home), given.join("points"));
}

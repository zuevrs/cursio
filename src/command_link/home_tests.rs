//! A process that does not know its home (`HOME` is not set) must not look for the link in the folder it happens to run in: the places are written under the home, and under an empty one they are
//! the relative `.local/bin` and `bin`.

use super::*;

#[test]
fn a_process_that_does_not_know_its_home_is_given_the_folder_of_its_account_and_its_places_are_whole_paths() {
    let gathered = Gathered::from_process(None, None);
    assert!(gathered.home.is_absolute(), "the home is a whole path: {}", gathered.home.display());
    for place in places(&gathered.home) {
        assert!(place.is_absolute(), "a place of the link is a whole path, not a folder of wherever the program runs: {}", place.display());
    }
}

#[test]
fn a_home_that_the_process_knows_is_kept_as_it_is() {
    let gathered = Gathered::from_process(Some(PathBuf::from("/some/home")), None);
    assert_eq!(gathered.home, Path::new("/some/home"));
    assert!(gathered.binary.is_none() && gathered.path.is_none());
}

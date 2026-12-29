//! A clone rooted in the person's home (the dotfiles are kept so) is asked what changed in what it tracks and not in all that the person keeps beside it: the look at it is not a walk of the Mail, the
//! Photos and the caches of every program (`disk::untracked_asked`). A project is asked for what is new in it as it always was.

use super::tests::Place;
use super::*;

#[test]
fn a_clone_rooted_in_the_home_says_what_it_tracks_and_not_what_the_person_keeps_beside_it() {
    let Some(place) = Place::new("home-top") else { return };
    let home = place.repo("dotfiles");
    std::fs::write(home.join("zshrc"), "one\n").unwrap();
    place.git(&home, &["add", "zshrc"]);
    place.git(&home, &["commit", "-q", "-m", "first"]);
    std::fs::write(home.join("zshrc"), "two\n").unwrap();
    for number in 0..30 {
        std::fs::write(home.join(format!("keep{number}.dat")), "x").unwrap();
    }

    let at_home = status_under(&home, &home).unwrap();
    assert_eq!(at_home.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["zshrc"], "only what git tracks: {:?}", at_home.files);
    let in_a_project = status_under(&home, Path::new("/nonexistent/home")).unwrap();
    assert_eq!(in_a_project.files.len(), 31, "a project is asked for what is new in it, as it always was: {:?}", in_a_project.files);
}

//! What a row of the one search calls the folder of a hit when it is the folder that Cursio made for an assistant that works in no Project (`Sources::project_name`): the name that assistant has now, which the
//! window gives as `Sources::homes` by id, and not the last part of the path, which is the name it had when the folder was made. A name that was given to a project wins, and any other folder is as it was.

use super::*;

fn id(digit: char) -> String {
    format!("asst-{}", digit.to_string().repeat(32))
}

fn home(id: &str, leaf: &str) -> PathBuf {
    PathBuf::from("/data/assistant-homes").join(id).join(leaf)
}

fn sources(homes: &[(String, &str)]) -> Sources {
    Sources { homes: Arc::new(homes.iter().map(|(id, name)| (id.clone(), name.to_string())).collect()), ..Sources::default() }
}

#[test]
fn a_hit_in_the_folder_of_an_assistant_is_called_by_its_name_now_and_two_folders_that_end_alike_by_their_own() {
    let (first, second) = (id('a'), id('b'));
    let sources = sources(&[(first.clone(), "Ada"), (second.clone(), "Mira")]);
    assert_eq!(sources.project_name(&home(&first, "Mira")), "Ada", "the folder was made when it was called Mira, and it is not moved when it is renamed");
    assert_eq!(sources.project_name(&home(&second, "Mira")), "Mira", "the other is called Mira now");
    assert_eq!(sources.project_name(&home(&first, "Mira")), sources.project_name(&home(&first, "Other")), "whatever the last part of the path is");
}

#[test]
fn a_folder_of_an_assistant_that_is_not_known_a_given_name_and_any_other_folder_are_what_they_were() {
    let id = id('a');
    let folder = home(&id, "Mira");
    assert_eq!(Sources::default().project_name(&folder), "Mira", "the window knows no such assistant (it was let go): the last part of the path");
    let known = sources(&[(id.clone(), "Ada")]);
    assert_eq!(known.project_name(&folder.join("notes")), "notes", "a folder in the folder of an assistant is its own");
    assert_eq!(known.project_name(Path::new("/work/api")), "api", "any other folder is its last part");
    let given = Sources { labels: Arc::new(vec![(folder.clone(), "Notes".to_string())]), homes: known.homes.clone(), ..Sources::default() };
    assert_eq!(given.project_name(&folder), "Notes", "the words that were given to a project are what its row says");
}

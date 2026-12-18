//! A folder that the person gave with the system's dialog, on the page of folders: it is ticked at the top where the newest is, a second one given by hand takes the place of the first, one that
//! the history has already is ticked where it stands, and none is on the page twice.
use super::*;
use crate::testkit::whole;

/// A row of the history: the agent that worked in the folder is its mark.
fn from_history(name: &str) -> Folder {
    let path = PathBuf::from(whole(&format!("/work/{name}")));
    Folder { shown: path.to_string_lossy().into_owned(), path, name: name.to_string(), agent: Some(Product::Claude), ago: "1h ago".to_string(), editor: None }
}

fn by_hand(name: &str) -> Folder {
    Folder::by_hand(&PathBuf::from(whole(&format!("/other/{name}"))), None)
}

fn names(page: &Pick) -> Vec<&str> {
    page.rows().iter().map(|row| row.name.as_str()).collect()
}

#[test]
fn a_folder_given_by_hand_is_ticked_at_the_top_and_the_history_stays_below_it() {
    let page = Pick::new(vec![from_history("alpha"), from_history("beta")]);
    let chosen = by_hand("gamma");
    let page = Pick::with_chosen(page, chosen.clone());
    assert_eq!(names(&page), ["gamma", "alpha", "beta"]);
    assert_eq!(page.ticked(), 0);
    assert_eq!(page.folder().path, chosen.path);
    assert_eq!(page.rows()[0].agent, None, "no agent worked there: the row has no mark");
}

#[test]
fn a_second_folder_given_by_hand_takes_the_place_of_the_first_and_the_history_is_kept() {
    let page = Pick::with_chosen(Pick::new(vec![from_history("alpha")]), by_hand("one"));
    let page = Pick::with_chosen(Some(page), by_hand("two"));
    assert_eq!(names(&page), ["two", "alpha"]);
    assert_eq!(page.ticked(), 0);
}

#[test]
fn a_folder_that_the_history_has_is_ticked_where_it_stands_and_is_not_added() {
    let page = Pick::new(vec![from_history("alpha"), from_history("beta"), from_history("gamma")]);
    let again = Folder::by_hand(&PathBuf::from(whole("/work/beta")), None);
    let page = Pick::with_chosen(page, again);
    assert_eq!(names(&page), ["alpha", "beta", "gamma"]);
    assert_eq!(page.ticked(), 1);
    assert!(page.rows()[1].agent.is_some(), "the row keeps what the history says of it");
}

#[test]
fn with_no_history_the_folder_given_by_hand_is_the_page() {
    let page = Pick::with_chosen(None, by_hand("only"));
    assert_eq!(names(&page), ["only"]);
    assert_eq!(page.ticked(), 0);
}

#[test]
fn the_same_folder_given_twice_by_hand_is_one_row() {
    let page = Pick::with_chosen(None, by_hand("only"));
    let page = Pick::with_chosen(Some(page), by_hand("only"));
    assert_eq!(names(&page), ["only"]);
}

#[test]
fn what_a_screen_reader_says_of_a_folder_given_by_hand_has_no_agent_and_no_age() {
    let said = by_hand("gamma").spoken();
    assert!(said.starts_with("gamma, "), "{said}");
    assert!(!said.contains("ago") && !said.ends_with(", "), "{said}");
}

/// Windows does not tell the spellings of a folder apart: the history of an agent has it as the shell that the agent ran in was told (`c:/work/Beta`), the dialog gives it as the disk keeps it
/// (`C:\work\beta`), and a path that was made whole has `\\?\` in front. It is one folder, so it is ticked where the history has it and is not put on the page a second time.
#[cfg(windows)]
#[test]
fn a_folder_that_the_history_has_is_ticked_where_it_stands_in_every_spelling_that_windows_takes_for_one() {
    // Why the paths are not just compared: `Path` itself tells these two spellings of `beta` apart (the letters of a name, the `\\?\` in front), so a page that compared them would show the folder twice.
    for told_apart in [r"C:\WORK\Beta", r"\\?\C:\work\beta"] {
        assert_ne!(PathBuf::from(told_apart), from_history("beta").path, "{told_apart}");
    }
    for given in [r"C:\work\beta", r"c:\work\beta", r"C:\WORK\Beta", "C:/work/beta", r"C:\work\beta\", r"\\?\C:\work\beta"] {
        let page = Pick::new(vec![from_history("alpha"), from_history("beta"), from_history("gamma")]);
        let page = Pick::with_chosen(page, Folder::by_hand(Path::new(given), None));
        assert_eq!(names(&page), ["alpha", "beta", "gamma"], "{given}: the folder is on the page once");
        assert_eq!(page.ticked(), 1, "{given}");
        assert!(page.rows()[1].agent.is_some(), "{given}: the row keeps what the history says of it");
    }
}

/// A person whose own name, and whose folders, are Russian: the folder that the dialog gives is said whole under `~`, and the same folder in capitals or in small letters (which is one folder on the
/// disk, `Работа` and `РАБОТА`) is the row that the history has, not another.
#[cfg(windows)]
#[test]
fn a_folder_with_russian_names_is_said_whole_and_is_the_row_of_the_history_in_capitals_and_in_small_letters() {
    let home = Path::new(r"C:\Users\Роман");
    let given = Folder::by_hand(Path::new(r"C:\Users\Роман\Проекты\Тест"), Some(home));
    assert_eq!((given.name.as_str(), given.shown.as_str()), ("Тест", "~/Проекты/Тест"));
    assert!(given.spoken().starts_with("Тест, ~/Проекты/Тест, "), "{}", given.spoken());
    let history = Folder { path: given.path.clone(), agent: Some(Product::Codex), ago: "1h ago".to_string(), ..given };
    for again in [r"C:\Users\Роман\Проекты\Тест", r"C:\Users\РОМАН\ПРОЕКТЫ\ТЕСТ", r"c:\users\роман\проекты\тест"] {
        let page = Pick::with_chosen(Pick::new(vec![from_history("alpha"), history.clone()]), Folder::by_hand(Path::new(again), Some(home)));
        assert_eq!(names(&page), ["alpha", "Тест"], "{again}");
        assert_eq!(page.ticked(), 1, "{again}");
    }
}

/// A path that the system made whole is given with `\\?\` in front: the row says it as a person writes it, and the name of the folder is the folder's.
#[cfg(windows)]
#[test]
fn a_folder_given_with_the_long_prefix_is_said_without_it() {
    let given = Folder::by_hand(Path::new(r"\\?\C:\work\gamma"), None);
    assert_eq!((given.name.as_str(), given.shown.as_str()), ("gamma", r"C:\work\gamma"));
    assert_eq!(given.path, PathBuf::from(r"\\?\C:\work\gamma"), "the folder is opened where the dialog said it is");
}

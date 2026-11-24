//! Quick Look of the links on the screen (`quicklook.rs`, b3544): which of a screen's words are files that are there, in what order, how many a press shows, what is left out
//! (a web address, a folder, a path of another place) and what a press hands to the panel. No program is started: a test's `show` keeps what it was given.

use super::*;
use crate::testkit::scratch::Scratch;

fn lines(texts: &[&str]) -> Vec<Vec<char>> {
    texts.iter().map(|text| text.chars().collect()).collect()
}

/// A project with a few files in it: `out/a.png`, `out/b.pdf`, `notes.md`, `My Notes/idea.txt`, and a folder `out/dir`.
fn project(name: &str) -> Scratch {
    let root = Scratch::new(name);
    root.create();
    for file in ["out/a.png", "out/b.pdf", "notes.md", "My Notes/idea.txt"] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).unwrap();
        std::fs::write(path, b"x").unwrap();
    }
    std::fs::create_dir_all(root.join("out/dir")).unwrap();
    root
}

/// The files of a screen as these tests write them: with a `/` between the folders, whichever separator the system puts between them (a Windows path has `\`).
fn files(seen: Seen) -> Vec<String> {
    match seen {
        Seen::Files(files) => files.iter().map(|file| file.to_string_lossy().replace('\\', "/")).collect(),
        other => panic!("files were expected, and it was {other:?}"),
    }
}

#[test]
fn the_files_that_are_there_come_in_the_order_the_screen_names_them_each_once() {
    let root = project("ql-order");
    let seen = found_in(&lines(&["wrote out/b.pdf and out/a.png", "again out/b.pdf", "and ./notes.md:3:1 in the end"]), Some(root.path()), None);
    let root_text = root.to_str().unwrap().replace('\\', "/");
    let names: Vec<String> = files(seen).iter().map(|file| file.trim_start_matches(root_text.as_str()).to_string()).collect();
    assert_eq!(names, ["/out/b.pdf", "/out/a.png", "/notes.md"]);
}

#[test]
fn a_path_with_a_space_is_found_in_its_quotes() {
    let root = project("ql-quoted");
    let seen = found_in(&lines(&["saved \"My Notes/idea.txt\" for later"]), Some(root.path()), None);
    assert!(files(seen).iter().any(|file| file.ends_with("My Notes/idea.txt")));
}

#[test]
fn a_word_that_is_no_file_here_is_left_out_a_folder_a_missing_file_a_path_that_leaves_the_project() {
    let root = project("ql-left-out");
    let outside = Scratch::new("ql-outside");
    outside.create();
    std::fs::write(outside.join("secret.txt"), b"x").unwrap();
    let screen = lines(&[
        "folder out/dir and out/ and out",
        "missing out/gone.png and nothing.md",
        "../secret.txt and /etc/hosts and ~/notes.md",
        &format!("another place {}/secret.txt", outside.display()),
    ]);
    assert_eq!(found_in(&screen, Some(root.path()), None), Seen::Nothing { web: 0 });
}

#[test]
fn a_web_address_is_counted_and_not_fetched_and_a_file_beside_it_is_shown() {
    let root = project("ql-web");
    let only_web = lines(&["see https://example.com/pic.png and http://localhost:3000/a.png", "mail me@example.com"]);
    assert_eq!(found_in(&only_web, Some(root.path()), None), Seen::Nothing { web: 2 }, "two web addresses, and a mail address is not one");
    let both = lines(&["see https://example.com/pic.png and out/a.png"]);
    assert_eq!(files(found_in(&both, Some(root.path()), None)).len(), 1, "the file is shown; the address is left to the click");
}

#[test]
fn a_blank_screen_names_nothing() {
    let root = project("ql-blank");
    assert_eq!(found_in(&[], Some(root.path()), None), Seen::Nothing { web: 0 });
    assert_eq!(found_in(&lines(&["", "   ", "$ "]), Some(root.path()), None), Seen::Nothing { web: 0 });
}

#[test]
fn a_screen_of_many_files_shows_no_more_than_the_most() {
    let root = Scratch::new("ql-many");
    root.create();
    let mut texts = Vec::new();
    for number in 0..MOST + 8 {
        std::fs::write(root.join(format!("f{number:02}.txt")), b"x").unwrap();
        texts.push(format!("f{number:02}.txt"));
    }
    let screen: Vec<Vec<char>> = texts.iter().map(|text| text.chars().collect()).collect();
    let shown = files(found_in(&screen, Some(root.path()), None));
    assert_eq!(shown.len(), MOST);
    assert!(shown[0].ends_with("f00.txt") && shown[MOST - 1].ends_with(&format!("f{:02}.txt", MOST - 1)), "the first ones, in order: {shown:?}");
}

#[test]
fn a_relative_path_is_looked_for_in_the_pane_folder_first_and_then_in_the_project() {
    let root = project("ql-folder");
    let folder = root.join("out");
    let seen = found_in(&lines(&["a.png and notes.md and ./b.pdf"]), Some(folder.as_path()), Some(root.path()));
    let shown = files(seen);
    assert_eq!(shown.len(), 3, "the folder's own two and the project's one: {shown:?}");
    assert!(shown[0].ends_with("out/a.png") && shown[1].ends_with("notes.md") && shown[2].ends_with("out/b.pdf"));
}

#[test]
fn a_press_hands_the_files_to_the_panel_and_nothing_hands_it_nothing() {
    let root = project("ql-show");
    let shown = files(found_in(&lines(&["out/a.png out/b.pdf"]), Some(root.path()), None));
    let paths: Vec<PathBuf> = shown.iter().map(PathBuf::from).collect();
    shown_in_test();
    assert!(show(&paths), "a panel is up for two files");
    assert!(!show(&[]), "there is nothing to show");
    assert_eq!(shown_in_test(), vec![paths], "the panel was given the two files once, and nothing for the empty one");
}

//! Names that a Windows machine makes hostile, through the code that takes a folder or a name: where a task goes, whether a folder is in a
//! project, where a session or an agent's pane says it is, and what a long name is cut to. A company laptop has a space and Cyrillic in the home
//! folder, `\\?\` in front of a path that was made whole, a case that the person never typed, a path that goes past 260, and file names that
//! the system keeps for itself (`CON`). Windows does not tell `C:\Proj` from `c:\proj` or from `\\?\C:\proj`, and `Path::starts_with` does.

use super::*;

/// The folders of one person whose home folder has a space in it and whose project and its name are Cyrillic.
#[cfg(windows)]
const PROJECT: &str = r"C:\Users\Иван Петров\Проекты\Мой проект";

/// Where `PROJECT` is as an agent, a shell or the system may say it, and what only looks like it.
#[cfg(windows)]
const SAME_PLACE: [&str; 6] = [
    r"C:\Users\Иван Петров\Проекты\Мой проект",
    r"C:\Users\Иван Петров\Проекты\Мой проект\src\ui",
    r"c:\users\иван петров\проекты\мой проект\src",
    "C:/Users/Иван Петров/Проекты/Мой проект/src",
    r"\\?\C:\Users\Иван Петров\Проекты\Мой проект\src",
    r"C:\Users\Иван Петров\Проекты\Мой проект\",
];
#[cfg(windows)]
const ANOTHER_PLACE: [&str; 4] = [
    r"C:\Users\Иван Петров\Проекты\Мой проект2",
    r"C:\Users\Иван Петров\Проекты",
    r"D:\Users\Иван Петров\Проекты\Мой проект",
    r"\\?\C:\Users\Иван Петров\Проекты\Мой проект2\src",
];

#[test]
#[cfg(windows)]
fn a_session_that_says_its_folder_in_another_spelling_is_in_the_project_and_one_beside_it_is_not() {
    let roots = vec![PathBuf::from(PROJECT)];
    for said in SAME_PLACE {
        assert!(crate::sessions::within(&roots, Path::new(said)), "{said} is the project's or in it");
    }
    for said in ANOTHER_PLACE {
        assert!(!crate::sessions::within(&roots, Path::new(said)), "{said} is not in the project");
    }
}

#[test]
#[cfg(windows)]
fn a_folder_in_another_spelling_is_in_the_project_and_one_beside_it_is_not() {
    for said in SAME_PLACE {
        assert!(crate::projects::contains(Path::new(PROJECT), Path::new(said)), "{said} is the project's or in it");
    }
    for said in ANOTHER_PLACE {
        assert!(!crate::projects::contains(Path::new(PROJECT), Path::new(said)), "{said} is not in the project");
    }
}

/// A pane as the session server says it: a program in a folder, whose agent works.
#[cfg(windows)]
fn pane_in(cwd: &str) -> crate::wire::PaneInfo {
    crate::wire::PaneInfo {
        process: "claude".into(),
        cwd: Some(cwd.into()),
        status: Some(serde_json::from_value(serde_json::json!({ "state": "working" })).expect("a status that says only that the agent works")),
        ..crate::wire::pane_info_for_test(3)
    }
}

#[test]
#[cfg(windows)]
fn an_agent_in_the_folder_of_a_task_is_found_however_its_shell_spells_the_folder() {
    // Archiving a task takes its folder away: an agent at work in it has to be seen, and a shell that was typed `cd c:\w\fix` says it in lower case.
    let root = Path::new(r"C:\Users\Иван Петров\Проекты\Мой проект-worktrees\fix");
    for said in [
        r"C:\Users\Иван Петров\Проекты\Мой проект-worktrees\fix",
        r"c:\users\иван петров\проекты\мой проект-worktrees\fix\src",
        r"\\?\C:\Users\Иван Петров\Проекты\Мой проект-worktrees\fix\src",
        "C:/Users/Иван Петров/Проекты/Мой проект-worktrees/fix",
    ] {
        assert_eq!(agent_at_work_in(root, &[pane_in(said)]).as_deref(), Some("claude (pane 3)"), "{said} is in the task");
    }
    for said in [r"C:\Users\Иван Петров\Проекты\Мой проект-worktrees\fix2", r"C:\Users\Иван Петров\Проекты\Мой проект"] {
        assert_eq!(agent_at_work_in(root, &[pane_in(said)]), None, "{said} is not in the task");
    }
}

#[test]
fn a_task_goes_next_to_the_project_whatever_there_is_in_the_names_of_the_folders() {
    let home = if cfg!(windows) { PathBuf::from(r"C:\Users\Иван Петров") } else { PathBuf::from("/home/Иван Петров") };
    let main = home.join("Проекты").join("Мой проект");
    assert_eq!(place(&main, "fix", None), Some(home.join("Проекты").join("Мой проект-worktrees").join("fix")));
    assert_eq!(place(&main, "fix", Some(&home.join("tasks dir"))), Some(home.join("tasks dir").join("Мой проект").join("fix")));
    // A project with a dot or a space at the end of its name is taken as it is: the folder is the one that the person has, and git is asked for it.
    let odd = home.join("app v2.");
    assert_eq!(place(&odd, "fix", None), Some(home.join("app v2.-worktrees").join("fix")));
}

#[test]
#[cfg(windows)]
fn the_root_of_a_disk_has_no_place_for_a_task_and_is_called_by_its_drive() {
    assert_eq!(place(Path::new(r"C:\"), "fix", None), None);
    assert_eq!(crate::projects::name_of(Path::new(r"C:\")), r"C:\");
    assert_eq!(crate::projects::name_of(Path::new(PROJECT)), "Мой проект");
    assert_eq!(crate::projects::name_of(Path::new(r"\\?\C:\Users\Иван Петров\Проекты\Мой проект")), "Мой проект");
    assert_eq!(crate::projects::name_of(Path::new(r"C:\Users\Иван Петров\Проекты\Мой проект.git")), "Мой проект");
}

#[test]
fn a_folder_with_a_path_of_248_characters_or_more_is_refused_in_words_and_a_shorter_one_is_not() {
    // A letter that takes two bytes in UTF-8 is one place for Windows, which counts the 16-bit units of its own spelling, and a letter out of the
    // first plane takes two of them. The stem is five.
    let of = |letter: &str, times: usize| PathBuf::from(format!(r"C:\w\{}", letter.repeat(times)));
    assert_eq!(too_long_for_windows(&of("я", 242)), None, "247 units are the most that Windows makes");
    let words = too_long_for_windows(&of("я", 243)).expect("248 units are one too many");
    assert_eq!(words, words_for(248));
    assert!(words.contains("a shorter name for the task, or a shorter worktree_dir"), "what to do about it is said: {words}");
    assert_eq!(too_long_for_windows(&of("😀", 121)), None, "247 units, which are 126 letters");
    assert_eq!(too_long_for_windows(&of("😀", 122)), Some(words_for(249)), "a letter of two units counts twice");
    // A path that goes past 260 is told in the same words, with how long it is and not what it is, which is as long.
    let past = too_long_for_windows(&of("я", 295)).expect("300 is too many");
    assert_eq!(past, words_for(300));
    assert!(past.len() < 300, "{past}");
}

/// What `too_long_for_windows` says of a path of this many units.
fn words_for(units: usize) -> String {
    format!(
        "the folder for the task would be {units} characters long, and Windows cannot make a folder with more than 247: \
         a shorter name for the task, or a shorter worktree_dir"
    )
}

#[test]
fn a_name_that_windows_keeps_for_itself_or_that_is_far_too_long_is_cut_between_whole_clusters() {
    let deep = format!(r"\\?\C:\Users\Иван Петров\{}Мой отчёт за год.docx", "Проекты и ещё проекты\\".repeat(30));
    let names = ["CON", "nul.txt", "COM1.", "aux ", "Мой отчёт за год (финал) — копия.docx", "e\u{301}\u{301}\u{301}.txt", "👨\u{200d}👩\u{200d}👧.docx", deep.as_str()];
    for name in names {
        for most in [0, 1, 2, 5, 14, 59] {
            let head = crate::graphemes::head(name, most);
            assert!(head.chars().count() <= most, "{name:?} cut to {most}: {head:?}");
            assert!(name.starts_with(head) && crate::graphemes::is_edge(name, head.len()), "{name:?} is cut at the edge of a cluster: {head:?}");
            let middle = crate::graphemes::middle(name, most);
            assert!(middle.chars().count() <= most, "{name:?} with its middle taken out to {most}: {middle:?}");
            if most >= 14 && name.chars().count() > most {
                assert!(middle.contains('\u{2026}'), "{name:?} to {most} says it was cut: {middle:?}");
            }
        }
    }
    let kept = crate::graphemes::middle(&deep, 30);
    assert!(kept.ends_with(".docx") && kept.starts_with(r"\\?\C:"), "the start and the type are what stays: {kept:?}");
}

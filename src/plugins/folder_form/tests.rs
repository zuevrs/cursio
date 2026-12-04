//! The folder form of OpenCode's plugin: which form is put in for which line of the program, what a form that is left over does, and what is never touched.
//! Every test gives the line it is for (`forced`), so that no program is asked and no folder of a person's is read; the folders are scratch ones.

use super::*;
use crate::vendors::opencode::{Line, forced};

fn agent_folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(name)
}

fn index_in(folder: &Path) -> PathBuf {
    folder.join("plugins").join("cursio").join("index.js")
}

fn tui_in(folder: &Path) -> PathBuf {
    folder.join("plugins").join("cursio").join("tui.js")
}

fn one_file_in(folder: &Path) -> PathBuf {
    Which::OpenCode.file_in(folder)
}

fn the_form_files() -> &'static [(&'static str, &'static str)] {
    Which::OpenCode.folder_form().expect("OpenCode has a folder form").files
}

#[test]
fn only_opencode_has_a_folder_form_and_only_the_2_line_reads_it() {
    assert!(Which::OpenCode.has_a_folder_form());
    assert!(!Which::Pi.has_a_folder_form());
    {
        let _one = forced(Line::One);
        assert!(!Which::OpenCode.in_a_folder());
    }
    let _two = forced(Line::Two);
    assert!(Which::OpenCode.in_a_folder());
    assert!(!Which::Pi.in_a_folder(), "a card that has one form is never read as a folder");
}

#[test]
fn the_folder_holds_the_part_for_the_server_and_the_part_for_the_screen_and_both_are_cursios() {
    let files = the_form_files();
    assert_eq!(files.iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["index.js", "tui.js"]);
    assert_eq!(files[0].1, Which::OpenCode.source(), "the server part is the file of the 1 line as it stands");
    for (name, text) in files {
        assert!(is_ours(text), "{name} does not say on its first lines that it is Cursio's");
        assert!(text.contains("WARP_CLI_AGENT_PROTOCOL_VERSION"), "{name} would tell a pane that did not say it hears");
        assert!(text.contains("warp://cli-agent"), "{name}");
    }
    // The screen is another program than the server, and a plugin there names itself.
    assert!(files[1].1.contains("cursio.tui"));
}

#[test]
fn the_2_line_gets_the_folder_and_no_one_file_and_the_1_line_the_one_file_and_no_folder() {
    let two = agent_folder("form-two");
    {
        let _two = forced(Line::Two);
        let (said, problem) = command_in("install", Which::OpenCode, &two, false);
        assert_eq!(problem, None);
        assert!(said[0].contains("put Cursio's extension in"), "{said:?}");
        assert!(said.iter().any(|line| line.contains("it counts from its next session")), "{said:?}");
        assert_eq!(std::fs::read_to_string(index_in(&two)).unwrap(), the_form_files()[0].1);
        assert_eq!(std::fs::read_to_string(tui_in(&two)).unwrap(), the_form_files()[1].1);
        assert!(!one_file_in(&two).exists(), "the file of the 1 line is not put in for the 2 line");
        assert_eq!(hooked_in(Which::OpenCode, &two).0, Hooked::Yes);
        assert_eq!(command_in("status", Which::OpenCode, &two, false).0[0], format!("installed in {}", shown(&two.join("plugins").join("cursio"))));
    }
    let one = agent_folder("form-one");
    let _one = forced(Line::One);
    let (_, problem) = command_in("install", Which::OpenCode, &one, false);
    assert_eq!(problem, None);
    assert_eq!(std::fs::read_to_string(one_file_in(&one)).unwrap(), Which::OpenCode.source());
    assert!(!one.join("plugins").join("cursio").exists(), "no folder for the 1 line, which reads none");
    assert_eq!(hooked_in(Which::OpenCode, &one).0, Hooked::Yes);
}

#[test]
fn the_file_of_the_1_line_that_is_left_is_an_old_form_and_the_folder_takes_its_place() {
    let folder = agent_folder("form-migrate");
    std::fs::create_dir_all(folder.join("plugins")).unwrap();
    std::fs::write(one_file_in(&folder), Which::OpenCode.source()).unwrap();
    let _two = forced(Line::Two);
    // Cursio's own file of the 1 line, which this program reads for its server and never for its screen, is what an upgrade leaves.
    assert_eq!(hooked_in(Which::OpenCode, &folder).0, Hooked::Old);
    let status = command_in("status", Which::OpenCode, &folder, false).0.remove(0);
    assert!(status.contains("an older Cursio's extension is in"), "{status}");
    assert!(status.contains("cursio hooks install opencode"), "{status}");
    let (said, problem) = command_in("install", Which::OpenCode, &folder, false);
    assert_eq!(problem, None);
    assert!(said.iter().any(|line| line.contains("took the one-file form out of")), "{said:?}");
    assert!(!one_file_in(&folder).exists());
    assert!(index_in(&folder).exists() && tui_in(&folder).exists());
    assert_eq!(hooked_in(Which::OpenCode, &folder).0, Hooked::Yes);
    // And nothing is said or done twice.
    assert_eq!(command_in("install", Which::OpenCode, &folder, false).0, vec![format!("{} already has Cursio's extension", shown(&folder.join("plugins").join("cursio")))]);
}

#[test]
fn a_folder_with_one_part_missing_or_older_is_an_older_extension_that_install_completes() {
    let folder = agent_folder("form-half");
    let _two = forced(Line::Two);
    command_in("install", Which::OpenCode, &folder, false);
    std::fs::remove_file(tui_in(&folder)).unwrap();
    assert_eq!(hooked_in(Which::OpenCode, &folder).0, Hooked::Old);
    let (said, problem) = command_in("install", Which::OpenCode, &folder, false);
    assert_eq!(problem, None);
    assert!(said[0].contains("replaced an older Cursio's extension in"), "{said:?}");
    assert_eq!(std::fs::read_to_string(tui_in(&folder)).unwrap(), the_form_files()[1].1);
    // A part that an older Cursio wrote is Cursio's and is written again.
    std::fs::write(index_in(&folder), "// cursio-extension: 1\nexport default {};\n").unwrap();
    assert_eq!(hooked_in(Which::OpenCode, &folder).0, Hooked::Old);
    command_in("install", Which::OpenCode, &folder, false);
    assert_eq!(std::fs::read_to_string(index_in(&folder)).unwrap(), the_form_files()[0].1);
}

#[test]
fn a_file_of_the_persons_own_in_the_folder_is_left_where_it_is_and_nothing_else_is_written() {
    let folder = agent_folder("form-foreign");
    std::fs::create_dir_all(index_in(&folder).parent().unwrap()).unwrap();
    std::fs::write(index_in(&folder), "export default { id: \"mine\" };\n").unwrap();
    let _two = forced(Line::Two);
    assert!(matches!(hooked_in(Which::OpenCode, &folder).0, Hooked::Unreadable(_)));
    let (said, problem) = command_in("install", Which::OpenCode, &folder, false);
    assert!(said.is_empty());
    assert!(problem.as_deref().is_some_and(|text| text.contains("somebody else's file") && text.contains("left as it is")), "{problem:?}");
    assert_eq!(std::fs::read_to_string(index_in(&folder)).unwrap(), "export default { id: \"mine\" };\n");
    assert!(!tui_in(&folder).exists(), "no part is written beside a file that is somebody else's");
    let (said, problem) = command_in("uninstall", Which::OpenCode, &folder, false);
    assert!(said.is_empty() && problem.is_some());
    assert!(index_in(&folder).exists());
}

#[test]
fn a_dry_run_says_what_it_would_do_and_does_nothing() {
    let folder = agent_folder("form-dry");
    std::fs::create_dir_all(folder.join("plugins")).unwrap();
    std::fs::write(one_file_in(&folder), Which::OpenCode.source()).unwrap();
    let _two = forced(Line::Two);
    let (said, problem) = command_in("install", Which::OpenCode, &folder, true);
    assert_eq!(problem, None);
    assert!(said[0].starts_with("would write ") && said[0].contains("2 files"), "{said:?}");
    assert!(said[1].starts_with("would remove "), "{said:?}");
    assert!(one_file_in(&folder).exists() && !index_in(&folder).exists());
}

#[test]
fn taking_the_extension_out_takes_out_both_forms_and_leaves_the_persons_own_files() {
    let folder = agent_folder("form-out");
    let _two = forced(Line::Two);
    command_in("install", Which::OpenCode, &folder, false);
    // The file of the 1 line beside the folder, as a person who changed their OpenCode back and forth has.
    std::fs::write(one_file_in(&folder), Which::OpenCode.source()).unwrap();
    let notes = folder.join("plugins").join("cursio").join("notes.txt");
    std::fs::write(&notes, "mine").unwrap();
    let (said, problem) = command_in("uninstall", Which::OpenCode, &folder, false);
    assert_eq!(problem, None);
    assert!(said.iter().any(|line| line.contains("took Cursio's extension out of")), "{said:?}");
    assert!(!said.iter().any(|line| line.contains("has none of Cursio's")), "{said:?}");
    assert!(!one_file_in(&folder).exists() && !index_in(&folder).exists() && !tui_in(&folder).exists());
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "mine", "a file of the person's own keeps the folder");
    // With nothing else in it the folder goes too.
    let other = agent_folder("form-out-empty");
    command_in("install", Which::OpenCode, &other, false);
    command_in("uninstall", Which::OpenCode, &other, false);
    assert!(!other.join("plugins").join("cursio").exists());
    // Taking out what is not there says so, whichever line is on the computer.
    let (said, problem) = command_in("uninstall", Which::OpenCode, &other, false);
    assert_eq!(problem, None);
    assert!(said[0].contains("has none of Cursio's"), "{said:?}");
}

#[test]
fn the_command_of_a_person_picks_the_form_from_the_version_it_asked_and_a_window_from_the_line_it_knows() {
    let folder = agent_folder("form-given");
    // `cursio hooks install` has asked the program: the line it gives is what decides, whatever a window knows.
    let _one = forced(Line::One);
    let (_, problem) = command_in_form("install", Which::OpenCode, &folder, false, true);
    assert_eq!(problem, None);
    assert!(index_in(&folder).exists() && !one_file_in(&folder).exists());
    assert_eq!(hooked_in_form(Which::OpenCode, &folder, true).0, Hooked::Yes);
    // A card with one form ignores the question: pi never has a folder.
    let pi = agent_folder("form-given-pi");
    command_in_form("install", Which::Pi, &pi, false, true);
    assert!(Which::Pi.file_in(&pi).exists());
}

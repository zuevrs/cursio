//! Where the corrected words of a project are used when its folder is written as Windows writes one (`config::voice_terms::same_folder`, which `dictation::terms::apply` asks): on this
//! computer the drive letter and the case of a name are not told apart, `/` and `\` are one mark, the long spelling (`\\?\`) is the same folder, and a share is compared as the text
//! it is written in, with no question to the disk or the network; the folder of another computer is compared by its words as they are. Logic only: no window, no draft, no recognizer
//! and no device, and every path here is made up.

use super::*;

fn everywhere(heard: &str, text: &str) -> VoiceTerm {
    VoiceTerm { heard: heard.to_string(), text: text.to_string(), project: None, machine: None }
}

fn in_project(heard: &str, text: &str, folder: &str) -> VoiceTerm {
    VoiceTerm { project: Some(folder.to_string()), ..everywhere(heard, text) }
}

fn on_computer(heard: &str, text: &str, machine: &str, folder: &str) -> VoiceTerm {
    VoiceTerm { machine: Some(machine.to_string()), ..in_project(heard, text, folder) }
}

#[cfg(windows)]
fn at<'a>(project: &'a str) -> Here<'a> {
    Here { project: Some(project), ..Here::default() }
}

#[cfg(windows)]
#[test]
fn the_entries_of_a_project_are_used_in_it_whatever_the_drive_case_marks_and_end_its_folder_is_written_with() {
    let terms = [everywhere("курсио", "Cursio"), in_project("курсио", "Cursio Dev", r"C:\Work\App")];
    let said = |folder: &str| apply(&terms, at(folder), Kind::Prose, "открой курсио").text;
    for same in [
        r"C:\Work\App",
        r"c:\work\app",
        r"C:\WORK\APP\",
        "C:/Work/App",
        "c:/work/app/",
        r"C:\Work\.\App",
        r"C:\Work\Other\..\App",
        r"\\?\C:\Work\App",
        r"\\?\c:\work\app\",
    ] {
        assert_eq!(said(same), "открой Cursio Dev", "{same}: the one folder");
    }
    for other in [r"C:\Work\Apps", r"C:\Work", r"C:\Work\App\src", r"D:\Work\App", r"C:\Other\Work\App", r"\\?\D:\Work\App"] {
        assert_eq!(said(other), "открой Cursio", "{other}: another folder has the entries for all projects only");
    }
}

#[cfg(windows)]
#[test]
fn a_folder_with_cyrillic_letters_and_blanks_is_one_project_in_any_case_and_its_drive_is_part_of_it() {
    let terms = [in_project("курсио", "Cursio", r"C:\Users\Анна Петрова\Проект №1")];
    let said = |folder: &str| apply(&terms, at(folder), Kind::Prose, "открой курсио").text;
    for same in [r"c:\users\анна петрова\проект №1", r"C:\USERS\АННА ПЕТРОВА\ПРОЕКТ №1\", "C:/Users/Анна Петрова/Проект №1", r"\\?\C:\Users\Анна Петрова\Проект №1"] {
        assert_eq!(said(same), "открой Cursio", "{same}");
    }
    for other in [r"D:\Users\Анна Петрова\Проект №1", r"C:\Users\Анна Петрова\Проект №2", r"C:\Users\Анна\Проект №1"] {
        assert_eq!(said(other), "открой курсио", "{other}");
    }
}

#[cfg(windows)]
#[test]
fn a_share_is_one_project_by_the_text_it_is_written_in_and_neither_the_disk_nor_the_network_is_asked() {
    use crate::testkit::disk_watch::Watch;
    let host = format!("probe-scope-{}", std::process::id());
    let share = std::path::PathBuf::from(format!(r"\\{host}\share"));
    // The computer in this test is made up, and a share under a watch is answered "not found" at once, so that this test is never what goes to the network.
    let watch = Watch::on(&share);
    let terms = [in_project("курсио", "Cursio Dev", &format!(r"\\{host}\Share\App"))];
    let said = |folder: &str| apply(&terms, at(folder), Kind::Prose, "открой курсио").text;
    for same in [
        format!(r"\\{host}\share\app"),
        format!(r"\\{}\SHARE\APP\", host.to_uppercase()),
        format!("//{host}/share/app"),
        format!(r"\\?\UNC\{host}\share\app"),
    ] {
        assert_eq!(said(&same), "открой Cursio Dev", "{same}");
    }
    for other in [format!(r"\\{host}\other\app"), format!(r"\\other-{host}\share\app"), format!(r"\\{host}\share\app\src"), format!(r"\\{host}\share")] {
        assert_eq!(said(&other), "открой курсио", "{other}");
    }
    assert!(watch.take().is_empty(), "the words were compared and no path of the share was given to the disk, in any of its spellings");
    // The watch is live in this test: a question about the share would have been written down.
    let _ = crate::os_fs::canonical(format!(r"\\{host}\share\app"));
    assert_eq!(watch.take().len(), 1, "so that the empty list above says something");
}

#[cfg(windows)]
#[test]
fn a_second_entry_for_a_folder_that_is_written_another_way_is_the_same_place_and_is_held_or_refused_as_one() {
    use crate::config::voice_terms::Refusal;
    let held = [in_project("курсио", "Cursio", r"C:\Work\App")];
    let admitted = |term: VoiceTerm| admit(&held, term, &[]);
    assert_eq!(admitted(in_project("Курсио", "Cursio", r"c:/work/app/")), Ok(Admitted::Held), "the same words, the same folder, written another way: there already");
    assert_eq!(admitted(in_project("курсио", "Cursor", r"\\?\C:\Work\App")), Err(Refusal::Conflict), "other words for the same folder are a conflict, in whatever spelling");
    assert!(matches!(admitted(in_project("курсио", "Cursor", r"C:\Work\Apps")), Ok(Admitted::New(_))), "another folder is another place");
    assert!(matches!(admitted(in_project("курсио", "Cursor", r"D:\Work\App")), Ok(Admitted::New(_))), "and so is the same folder of another drive");
    assert!(matches!(admitted(everywhere("курсио", "Cursor")), Ok(Admitted::New(_))), "and all projects");
}

#[test]
fn the_folder_of_another_computer_is_told_by_its_words_and_a_spelling_of_windows_there_is_never_folded() {
    let terms = [on_computer("курсио", "Cursio Far", "box", "C:/Work/App")];
    let said = |folder: &str| apply(&terms, Here { machine: Some("box"), project: Some(folder), project_removed: false }, Kind::Prose, "открой курсио").text;
    for same in ["C:/Work/App", "C:/Work/App/", "C:/Work/./App", "C://Work//App"] {
        assert_eq!(said(same), "открой Cursio Far", "{same}");
    }
    for other in ["c:/work/app", "C:/Work/Apps", "D:/Work/App", "C:/Work"] {
        assert_eq!(said(other), "открой курсио", "{other}: the words are not the same, and a case is never folded there");
    }
}

#[test]
fn words_that_stand_for_a_path_are_kept_and_typed_as_they_are_written() {
    let terms = [everywhere("мой проект", r"C:\Работа\App"), everywhere("общая папка", r"\\files\team")];
    for entry in &terms {
        assert!(matches!(admit(&[], entry.clone(), &[]), Ok(Admitted::New(_))), "{}", entry.text);
    }
    assert_eq!(apply(&terms, Here::default(), Kind::Prose, "открой мой проект и общая папка").text, r"открой C:\Работа\App и \\files\team");
    // What an entry puts in is never read again, so a path that holds the words of another entry stays as it was put.
    let terms = [everywhere("мой проект", r"C:\мой проект"), everywhere("проект", "Project")];
    assert_eq!(apply(&terms, Here::default(), Kind::Prose, "мой проект").text, r"C:\мой проект");
}

#[test]
fn a_phrase_of_two_languages_with_a_path_in_it_is_changed_around_the_path_and_the_send_word_still_sends() {
    let terms = [everywhere("курсио", "Cursio"), everywhere("билд", "build")];
    let send = vec!["send it".to_string(), "отправь".to_string()];
    for (said, typed_words, sends) in [
        (r"открой C:\Работа\курсио и запусти билд send it", r"открой C:\Работа\курсио и запусти build", true),
        (r"look at \\files\team\курсио курсио отправь", r"look at \\files\team\курсио Cursio", true),
        (r"read C:\Users\me\курсио.log then курсио", r"read C:\Users\me\курсио.log then Cursio", false),
        ("курсио build and билд", "Cursio build and build", false),
    ] {
        let (typing, told) = typed(said, false, &send, &terms, Here::default(), Kind::Prose);
        assert_eq!((typing.text.as_str(), typing.send), (typed_words, sends), "{said}");
        assert!(told.iter().all(|swap| typing.text[swap.at..].starts_with(&swap.text)), "{said}: where a change stands is told in the corrected text");
    }
    // Into a Terminal nothing is changed, and what the words mean is the same.
    let (typing, told) = typed(r"открой C:\Работа курсио send it", false, &send, &terms, Here::default(), Kind::Command);
    assert_eq!((typing.text.as_str(), typing.send, told.len()), (r"открой C:\Работа курсио", true, 0));
}

#[cfg(windows)]
#[test]
fn a_correction_kept_for_a_folder_of_a_drive_is_found_after_a_restart_whichever_way_the_folder_is_written_then() {
    use crate::config::Config;
    use crate::config_edit::{Change, save_in};
    use crate::testkit::atomic_file::kit;
    use crate::testkit::config::TermEdit;
    let dir = kit::folder("terms-windows-folder");
    let path = dir.join("config.toml");
    std::fs::write(&path, "# my settings\n[voice]\nsend_words = [\"send it\"]\n").unwrap();
    let read = |path: &std::path::Path| Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let say = |config: &Config, here: Here| typed("открой курсио код send it", false, &config.voice.send_words, &config.voice_terms, here, Kind::Prose);
    let folder = r"C:\Работа\App";
    let entry = in_project("курсио", "Cursio", folder);
    assert_eq!(say(&read(&path), at(folder)).0.text, "открой курсио код", "nothing is changed before an entry is kept");
    save_in(&path, &[Change::VoiceTerm(TermEdit::Add(entry.clone()))]).unwrap();
    // After a restart: the file gives the folder back as it was written, backslashes and letters of another script whole.
    let config = read(&path);
    assert_eq!(config.voice_terms, std::slice::from_ref(&entry), "the entry is what was saved");
    for same in [folder, r"c:\работа\app", r"C:/Работа/App/", r"\\?\C:\Работа\App", r"C:\Работа\.\App"] {
        let (typing, told) = say(&config, at(same));
        assert_eq!((typing.text.as_str(), typing.send, told.len()), ("открой Cursio код", true, 1), "{same}: the send word still sends");
    }
    for other in [r"D:\Работа\App", r"C:\Работа\App2", r"C:\Работа"] {
        assert_eq!(say(&config, at(other)).0.text, "открой курсио код", "{other}");
    }
    assert!(std::fs::read_to_string(&path).unwrap().starts_with("# my settings\n"), "what the person wrote stays");
    // The same entry saved again, with the folder written another way, is no second entry; taking the entry back puts the list as it was.
    save_in(&path, &[Change::VoiceTerm(TermEdit::Add(in_project("курсио", "Cursio", r"c:/работа/app/")))]).unwrap();
    assert_eq!(read(&path).voice_terms.len(), 1, "one place, one entry");
    save_in(&path, &[Change::VoiceTerm(TermEdit::Remove(in_project("курсио", "Cursio", r"C:\РАБОТА\APP")))]).unwrap();
    assert!(read(&path).voice_terms.is_empty(), "and it is taken away by whichever spelling names it");
    assert_eq!(say(&read(&path), at(folder)).0.text, "открой курсио код");
    let _ = std::fs::remove_dir_all(&dir);
}

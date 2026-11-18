//! The diffs of a turn put back on disk (`Revert` on one hunk of a Thread's diff, and `Undo All` where the turn has no checkpoint) in a folder that has the names of a PC: Cyrillic letters and a
//! space in the folder, the marks of a shell in a file's name, a path of more than 259 letters, a file that is marked read-only or that another program holds. What is asked: the file that the
//! hunk names is the file that is written, whether the hunk writes the path from the folder or whole; and a file that cannot be written is refused in the person's words and is as it was.

use super::*;
use crate::testkit::odd::{AWKWARD, Odd};

/// A file of two lines of which the agent added the second: the hunk that takes it out, for the file named `name` in the hunk.
fn added_second_line(name: &str) -> ToolHunk {
    hunks_from_details(Some(name), &[Detail::Same("first line".into()), Detail::Added("second line, the agent's".into())]).remove(0)
}

const AS_WRITTEN: &str = "first line\nsecond line, the agent's\n";
const AS_BEFORE: &str = "first line\n";

#[test]
fn a_hunk_is_taken_out_of_a_file_whose_name_has_the_marks_of_a_shell_in_a_folder_of_cyrillic_letters_and_a_space() {
    let odd = Odd::new("hunk-names");
    let project = crate::os_fs::canonical(odd.project()).unwrap();
    let folder = project.join("папка с пробелом");
    std::fs::create_dir_all(&folder).unwrap();
    for (name, file) in [("файл.rs", project.join("файл.rs")), (AWKWARD, project.join(AWKWARD)), ("папка с пробелом/вложенный [1].txt", folder.join("вложенный [1].txt"))] {
        std::fs::write(&file, AS_WRITTEN).unwrap();
        let said = revert_hunk(&project, None, &added_second_line(name)).unwrap_or_else(|why| panic!("{name}: {why}"));
        assert_eq!(said, project.join(name), "{name}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), AS_BEFORE, "{name}");
        // The same file named whole, as an agent that writes the path in full names it.
        std::fs::write(&file, AS_WRITTEN).unwrap();
        revert_hunk(&project, None, &added_second_line(&file.to_string_lossy())).unwrap_or_else(|why| panic!("{name} by its whole path: {why}"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), AS_BEFORE, "{name} by its whole path");
    }
}

#[test]
fn a_hunk_is_taken_out_of_a_file_at_a_path_of_more_than_259_letters_named_from_the_folder_or_whole() {
    let odd = Odd::new("hunk-long");
    let project = crate::os_fs::canonical(odd.project()).unwrap();
    let deep = odd.deep_in(&project, 290);
    let file = deep.join("deep.txt");
    assert!(file.to_string_lossy().chars().count() > 259, "{file:?}");
    let relative = file.strip_prefix(&project).unwrap().to_string_lossy().replace('\\', "/");
    for (how, name) in [("from the folder", relative), ("whole", file.to_string_lossy().into_owned())] {
        std::fs::write(&file, AS_WRITTEN).unwrap();
        revert_hunk(&project, None, &added_second_line(&name)).unwrap_or_else(|why| panic!("a file of the folder, named {how}: {why}"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), AS_BEFORE, "named {how}");
    }
}

#[cfg(windows)]
#[test]
fn a_hunk_that_comes_to_a_file_that_is_read_only_or_is_held_by_another_program_is_refused_in_words_and_the_file_is_as_it_was() {
    let odd = Odd::new("hunk-held");
    let project = crate::os_fs::canonical(odd.project()).unwrap();
    let read_only = odd.read_only(&project, "только чтение.txt", AS_WRITTEN);
    let held = odd.file(&project, "занят [1].txt", AS_WRITTEN);
    let keeper = crate::testkit::odd::hold(&held);
    for (what, name, file) in [("read-only", "только чтение.txt", &read_only), ("held", "занят [1].txt", &held)] {
        let why = revert_hunk(&project, None, &added_second_line(name)).expect_err("a file that cannot be written is refused");
        println!("a hunk for a file that is {what}: {why}");
        assert!(why.contains(name) && !why.contains("os error"), "{what}: {why}");
        assert_eq!(std::fs::read_to_string(file).unwrap(), AS_WRITTEN, "{what}: the file is as it was");
    }
    drop(keeper);
    let pieces: Vec<String> = std::fs::read_dir(&project).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.ends_with(".part")).collect();
    assert!(pieces.is_empty(), "no piece of the write is left: {pieces:?}");
}

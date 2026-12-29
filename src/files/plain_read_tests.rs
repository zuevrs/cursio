//! The modules that look at the files of a person's project read none of them with a plain `File::open`, `fs::read` or `fs::read_to_string`: those wait for ever on a pipe that stands in the place of a
//! note and never end on a link to a device. The reader that is used instead looks at what the file is first (`os_fs::read_note`, `os_fs::read_plain`, `disk::open_nowait`). A file of the program's own,
//! which no person's folder holds, is read by the module that owns it, and is not one of these.

const MODULES: [&str; 4] = ["core/src/disk.rs", "src/files.rs", "src/table_file.rs", "src/workspace/card/preview.rs"];

#[test]
fn the_modules_that_look_at_the_files_of_a_project_read_none_of_them_with_a_plain_open() {
    let code = crate::inbound_doors_tests::code();
    for name in MODULES {
        let (_, lines) = code.iter().find(|(file, _)| file == name).unwrap_or_else(|| panic!("{name} is a file of the program"));
        for call in ["File::open(", "fs::read(", "fs::read_to_string("] {
            if let Some(line) = lines.iter().find(|line| line.contains(call)) {
                panic!(
                    "{name} reads a file with `{call}`: {}\nA pipe in a project waits for ever and a link to a device never ends: use `os_fs::read_note`, `os_fs::read_plain` or `disk::open_nowait`, which look at what the file is first",
                    line.trim()
                );
            }
        }
    }
}

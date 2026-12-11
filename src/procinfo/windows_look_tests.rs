//! What Windows is asked of the programs of a pane (`build263`): the tables of the sockets that wait to be connected to (`GetExtendedTcpTable`), which say for each the program that holds it,
//! and the memory that a program holds. A pane showed no port and no memory on Windows until then (the two said "until M4"). The tables are laid out as Windows lays them out, so that they
//! are read the same on every system; what the system itself says is asked of this program, which holds a socket and some memory.

use super::*;

/// A table of IPv4 listeners as Windows lays it out: the count, then rows of six numbers of four bytes (the state, the address and the port, the address and the port that it is connected to,
/// the program). The port is in the low two bytes of its number, the first of the two being its high half.
fn table_v4(rows: &[(u16, u32)]) -> Vec<u8> {
    let mut bytes = u32::try_from(rows.len()).unwrap().to_le_bytes().to_vec();
    for (port, owner) in rows {
        for word in [2_u32, 0x0100_007f, u32::from(port.to_be()), 0, 0, *owner] {
            bytes.extend(word.to_le_bytes());
        }
    }
    bytes
}

/// The same for IPv6: rows of 56 bytes (the address of 16, its scope, the port, the address of 16 that it is connected to, its scope and port, the state, the program).
fn table_v6(rows: &[(u16, u32)]) -> Vec<u8> {
    let mut bytes = u32::try_from(rows.len()).unwrap().to_le_bytes().to_vec();
    for (port, owner) in rows {
        bytes.extend([0_u8; 16]);
        bytes.extend(0_u32.to_le_bytes());
        bytes.extend(u32::from(port.to_be()).to_le_bytes());
        bytes.extend([0_u8; 16]);
        bytes.extend(0_u32.to_le_bytes());
        bytes.extend(0_u32.to_le_bytes());
        bytes.extend(2_u32.to_le_bytes());
        bytes.extend(owner.to_le_bytes());
    }
    bytes
}

#[test]
fn the_ports_of_a_table_of_listeners_are_read_with_the_program_that_holds_each() {
    let v4 = table_v4(&[(3000, 100), (8080, 200), (443, 300)]);
    assert_eq!(listeners_v4(&v4), vec![(3000, 100), (8080, 200), (443, 300)]);
    let v6 = table_v6(&[(5173, 100), (65535, 400), (1, 500)]);
    assert_eq!(listeners_v6(&v6), vec![(5173, 100), (65535, 400), (1, 500)]);
}

#[test]
fn a_table_that_is_empty_or_cut_or_wrong_about_its_count_says_what_is_there_and_no_more() {
    assert!(listeners_v4(&[]).is_empty());
    assert!(listeners_v4(&[1, 0]).is_empty(), "a count that is cut");
    assert!(listeners_v4(&0_u32.to_le_bytes()).is_empty(), "a count of none");
    let mut cut = table_v4(&[(3000, 100), (8080, 200)]);
    cut.truncate(cut.len() - 4);
    assert_eq!(listeners_v4(&cut), vec![(3000, 100)], "the last row lacks its program, and is not read");
    let mut boast = table_v4(&[(3000, 100)]);
    boast[..4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(listeners_v4(&boast), vec![(3000, 100)], "a count that says more rows than there are is not believed");
    assert!(listeners_v6(&boast).is_empty(), "a table of the other family has no row of this size");
}

#[test]
fn the_ports_of_a_pane_are_those_of_the_programs_in_its_tree_and_each_once() {
    let listeners = [(3000, 100), (8080, 200), (3000, 101), (22, 300)];
    assert_eq!(ports_held_by(&listeners, &[100, 101]), vec![3000, 3000]);
    assert_eq!(crate::facts::tidy_ports(ports_held_by(&listeners, &[100, 101, 200])), vec![3000, 8080]);
    assert!(ports_held_by(&listeners, &[]).is_empty());
    assert!(ports_held_by(&listeners, &[-1, 0, 999]).is_empty(), "a number that no program of the tree has holds nothing of it");
}

#[cfg(windows)]
#[test]
fn the_memory_that_this_program_holds_is_told_and_that_of_a_number_that_is_nobodys_is_not() {
    let held = process_rss_bytes(std::process::id() as Pid).expect("the memory of this program is told");
    assert!(held > 1024 * 1024, "{held} bytes is less than a program that runs the tests holds");
    assert_eq!(process_rss_bytes(0x7fff_fff0), None);
    assert_eq!(process_rss_bytes(0), None);
}

#[cfg(windows)]
#[test]
fn the_time_and_the_memory_of_this_program_are_what_the_pane_lists_of_it() {
    let (held, ms) = program_usage(std::process::id()).expect("this program can ask after itself");
    assert!(held > 1024 * 1024, "{held}");
    // The tests have run for a moment already: some processor time has been used, and it is told in milliseconds and not in the ticks of the system's clock (a tenth of a microsecond).
    assert!(ms > 0 && ms < 24 * 3600 * 1000, "{ms}");
}

#[cfg(windows)]
#[test]
fn the_letters_of_a_current_directory_are_a_folder_as_it_is_written_everywhere_else() {
    let folder = |text: &str| windows_cwd::folder_of(&text.encode_utf16().collect::<Vec<u16>>()).map(|path| path.to_string_lossy().into_owned());
    // The block keeps a `\` at the end of the folder: a folder has none, and a root keeps the one that makes it a place.
    assert_eq!(folder(r"C:\Users\me\").as_deref(), Some(r"C:\Users\me"));
    assert_eq!(folder(r"C:\Users\me").as_deref(), Some(r"C:\Users\me"));
    assert_eq!(folder(r"C:\").as_deref(), Some(r"C:\"));
    assert_eq!(folder(r"d:\").as_deref(), Some(r"d:\"));
    assert_eq!(folder("D:\\a b\\c d\\").as_deref(), Some("D:\\a b\\c d"));
    assert_eq!(folder("C:\\\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}\\").as_deref(), Some("C:\\\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}"), "letters that are not of the first 128");
    assert_eq!(folder(r"\\host\share\dir\").as_deref(), Some(r"\\host\share\dir"));
    // What is no place of a drive or of a share is no folder.
    for letters in ["", r"C:", r"\", "dir\\", "1:\\x", "/tmp/x"] {
        assert_eq!(folder(letters), None, "{letters:?}");
    }
    assert_eq!(windows_cwd::folder_of(&[0xd800, u16::from(b':')]), None, "letters that are no text");
}

#[cfg(windows)]
#[test]
fn the_folder_that_a_process_block_says_for_this_program_is_the_one_it_is_in() {
    let before = std::env::current_dir().expect("a folder this test runs in");
    let said = windows_cwd::of(std::process::id()).expect("the block of this program is read");
    let after = std::env::current_dir().expect("a folder this test runs in");
    // A test of this binary may move the folder of the whole program for a moment, so it is one of the two that were there around the question; the system writes the letters that it was
    // given, and a person's `C:\x` is not told `c:\x\`.
    let same = |one: &std::path::Path, other: &std::path::Path| one.to_string_lossy().trim_end_matches('\\').eq_ignore_ascii_case(other.to_string_lossy().trim_end_matches('\\'));
    assert!(same(&said, &before) || same(&said, &after), "the block said {said:?}; the program was in {before:?} and then in {after:?}");
    assert_eq!(windows_cwd::of(0), None);
}

#[cfg(windows)]
#[test]
fn the_command_line_that_a_process_block_says_for_this_program_is_the_one_that_it_was_started_with() {
    let line = windows_cwd::command_line_of(std::process::id()).expect("the block of this program is read");
    let file = std::env::current_exe().expect("the file of this program");
    let stem = file.file_stem().expect("a name").to_string_lossy().to_lowercase();
    assert!(line.to_lowercase().contains(&stem), "the line {line:?} names the file {stem:?} that this program was started from");
    assert_eq!(windows_cwd::command_line_of(0), None);
    assert_eq!(windows_cwd::command_line_of(0x7fff_fff0), None, "a number that is nobody's");
    let lines = command_lines().expect("the programs of this computer are listed");
    assert!(lines.contains(&line), "the line of this program is one of the lines of the programs that run");
}

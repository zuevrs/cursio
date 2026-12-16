//! The distributions of WSL as rows of the list of shells for a new tab: the names that `wsl.exe -l -q` printed (in each coding it writes, and not what a PC with no WSL prints in its place), the
//! rows made of them, when the list is asked (once, and again only when it is opened a minute later), and how the tab that opens in one starts: in the folder of the project and with the marks.
use super::list::{ListedShell, linux_path_in};
use super::wsl::{Ask, Known, Marked, distributions, marked_in, rows};
use super::{INTEGRATION_DIR, WSL_START};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn utf16(text: &str, mark: bool) -> Vec<u8> {
    let mut bytes = if mark { vec![0xFF, 0xFE] } else { Vec::new() };
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

fn names(printed: &[u8]) -> Vec<String> {
    distributions(printed)
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

#[test]
fn the_names_are_read_in_each_coding_that_wsl_writes_and_each_is_listed_once_in_the_order_it_was_printed() {
    let expected = ["Ubuntu", "Debian", "openSUSE-Leap-15.5"];
    let text = "Ubuntu\r\nDebian\r\nopenSUSE-Leap-15.5\r\n";
    // UTF-16 with its mark, and as the program writes it with none.
    assert_eq!(names(&utf16(text, true)), expected);
    assert_eq!(names(&utf16(text, false)), expected);
    // UTF-8, where it is asked for (`WSL_UTF8=1`), with a mark and without.
    assert_eq!(names(text.as_bytes()), expected);
    assert_eq!(names(&[&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat()), expected);
    // Bare line feeds, no end to the last line, a line with nothing on it, and NULs left at the end (a buffer that was cut short of its end).
    assert_eq!(names(&utf16("Ubuntu\nDebian\n\nopenSUSE-Leap-15.5", false)), expected);
    assert_eq!(names(&utf16("\r\n\r\nUbuntu\r\n\r\nDebian\r\nopenSUSE-Leap-15.5\r\n\r\n", true)), expected);
    let mut with_nuls = utf16(text, false);
    with_nuls.extend([0, 0, 0, 0]);
    assert_eq!(names(&with_nuls), expected);
    // A byte of the last unit that never came is dropped and takes no letter of the name with it.
    let mut cut = utf16("Ubuntu\r\nDebian", false);
    cut.push(b'x');
    assert_eq!(names(&cut), ["Ubuntu", "Debian"]);
    // The mark of the one that starts with no name is no part of its name, and a name that is printed twice is one.
    assert_eq!(names(&utf16("Ubuntu-22.04 (Default)\r\nDebian\r\nUbuntu-22.04\r\n", false)), ["Ubuntu-22.04", "Debian"]);
    // A name in other letters, and the ones that people give to a distribution that they import.
    assert_eq!(names(&utf16("\u{424}\u{435}\u{434}\u{43e}\u{440}\u{430}\r\nmy_distro.2\r\nc++\r\n", true)), ["\u{424}\u{435}\u{434}\u{43e}\u{440}\u{430}", "my_distro.2", "c++"]);
    // Nothing printed, and a mark with nothing after it.
    for printed in [Vec::new(), utf16("", true), utf16("\r\n\r\n", false), vec![0xFF, 0xFE], vec![0xFF, 0xFE, b'U'], vec![0, 0, 0], b"\r\n  \r\n".to_vec()] {
        assert!(names(&printed).is_empty(), "{printed:?}");
    }
}

#[test]
fn a_list_that_has_no_mark_keeps_every_name_when_the_first_one_is_in_other_letters() {
    // The program writes UTF-16 with no mark, and the default distribution stands first: a name that was imported may begin in any alphabet, and its first unit has no zero byte in it.
    let fedora = "\u{424}\u{435}\u{434}\u{43e}\u{440}\u{430}";
    assert_eq!(names(&utf16(&format!("{fedora}\r\nUbuntu\r\nDebian\r\n"), false)), [fedora, "Ubuntu", "Debian"]);
    assert_eq!(names(&utf16("\u{65e5}\u{672c}\u{8a9e}\r\nopenSUSE-Leap-15.5\r\n", false)), ["\u{65e5}\u{672c}\u{8a9e}", "openSUSE-Leap-15.5"]);
    assert_eq!(names(&utf16(&format!("{fedora} (Default)\r\nUbuntu\r\n"), false)), [fedora, "Ubuntu"], "with the mark of the default");
    assert_eq!(names(&utf16(&format!("{fedora}\r\n"), false)), [fedora], "one name, and nothing else listed");
    // What is read as UTF-8 stays UTF-8: a name in other letters has no zero byte in it, and neither has a line end, though a buffer may be padded with zeros after the last one.
    assert_eq!(names(format!("{fedora}\r\nUbuntu\r\n").as_bytes()), [fedora, "Ubuntu"]);
    let mut padded = format!("{fedora}\r\nUbuntu\r\n").into_bytes();
    padded.extend([0, 0, 0]);
    assert_eq!(names(&padded), [fedora, "Ubuntu"]);
    // And the message of a PC with no list, in other letters and with no mark, is still no list.
    assert!(names(&utf16("\u{41f}\u{43e}\u{434}\u{441}\u{438}\u{441}\u{442}\u{435}\u{43c}\u{430} Windows \u{434}\u{43b}\u{44f} Linux \u{43d}\u{435} \u{43d}\u{430}\u{439}\u{434}\u{435}\u{43d}\u{430}.\r\n", false)).is_empty());
}

#[test]
fn what_a_pc_with_no_wsl_prints_in_place_of_a_list_is_no_list_in_any_language_and_a_line_that_is_no_name_is_dropped() {
    for message in [
        "Windows Subsystem for Linux has no installed distributions.\r\nYou can resolve this by installing a distribution with the instructions below:\r\n\r\nUse 'wsl.exe --list --online' to list available distributions\r\nand 'wsl.exe --install <Distro>' to install.\r\n",
        "The Windows Subsystem for Linux optional component is not enabled. Please enable it and try again.\r\nSee https://aka.ms/wslinstall for details.\r\n",
        "\u{412} \u{43f}\u{43e}\u{434}\u{441}\u{438}\u{441}\u{442}\u{435}\u{43c}\u{435} Windows \u{434}\u{43b}\u{44f} Linux \u{43d}\u{435}\u{442} \u{443}\u{441}\u{442}\u{430}\u{43d}\u{43e}\u{432}\u{43b}\u{435}\u{43d}\u{43d}\u{44b}\u{445} \u{434}\u{438}\u{441}\u{442}\u{440}\u{438}\u{431}\u{443}\u{442}\u{438}\u{432}\u{43e}\u{432}.\r\n",
        "Das Windows-Subsystem f\u{fc}r Linux hat keine installierten Distributionen.\r\n",
        // A message in a language that puts no space between its words is one line with a full stop at its end, and a code that stands alone is no name either (it has a slash in it).
        "Windows\u{30b5}\u{30d6}\u{30b7}\u{30b9}\u{30c6}\u{30e0}\u{306b}\u{306f}\u{30a4}\u{30f3}\u{30b9}\u{30c8}\u{30fc}\u{30eb}\u{3055}\u{308c}\u{3066}\u{3044}\u{307e}\u{305b}\u{3093}\u{3002}\r\nWsl/WSL_E_DEFAULT_DISTRO_NOT_FOUND\r\n",
        "https://aka.ms/wslinstall\r\n",
    ] {
        assert!(names(&utf16(message, false)).is_empty(), "UTF-16 as the program writes it: {message:?}");
        assert!(names(&utf16(message, true)).is_empty(), "with a mark: {message:?}");
        assert!(names(message.as_bytes()).is_empty(), "UTF-8: {message:?}");
    }
    // A line that is no name goes and the names around it stay.
    let mixed = "Ubuntu\r\nWindows Subsystem for Linux has no more to say.\r\nDebian\r\n";
    assert_eq!(names(&utf16(mixed, false)), ["Ubuntu", "Debian"]);
    // A name that is longer than anybody types is no name.
    let long = "a".repeat(65);
    assert!(names(&utf16(&format!("{long}\r\n"), false)).is_empty());
    assert_eq!(names(&utf16(&format!("{}\r\n", "a".repeat(64)), false)).len(), 1);
}

#[test]
fn a_distribution_is_a_row_that_starts_wsl_with_its_name_and_a_pc_with_none_has_no_row() {
    let wsl = Path::new(r"C:\Windows\System32\wsl.exe");
    let list = rows(wsl, &words(&["Ubuntu", "Debian"]));
    assert_eq!(list.len(), 2);
    for (row, name) in list.iter().zip(["Ubuntu", "Debian"]) {
        assert!(row.name.contains(name) && row.name.contains("WSL"), "{}", row.name);
        assert_eq!(row.program, wsl);
        assert_eq!(row.words(), [wsl.to_string_lossy().into_owned(), "-d".to_string(), name.to_string()]);
        assert!(!row.default && row.distribution.as_deref() == Some(name), "{row:?}");
        assert!(row.detail().contains(name), "the line under the name tells two distributions apart: {}", row.detail());
    }
    assert_ne!(list[0].name, list[1].name);
    assert!(rows(wsl, &[]).is_empty());
    // The ones that tools which run containers keep for themselves are no place to open a tab in.
    let own = words(&["docker-desktop", "docker-desktop-data", "Docker-Desktop", "rancher-desktop", "rancher-desktop-data", "Ubuntu", "docker-desktop-ubuntu", "podman-machine-default", "Podman-Machine-work", "wsl-vpnkit"]);
    let kept: Vec<String> = rows(wsl, &own).into_iter().filter_map(|row| row.distribution).collect();
    assert_eq!(kept, ["Ubuntu", "docker-desktop-ubuntu"]);
}

#[test]
fn the_list_is_asked_once_and_again_only_when_it_is_opened_a_minute_after_and_never_while_an_ask_is_out() {
    let start = Instant::now();
    let after = |seconds: u64| start + Duration::from_secs(seconds);
    let mut known = Known::new();
    // The first list that is opened asks; one that is opened while the answer is out asks nothing.
    assert_eq!(known.opened(start), Ask::First);
    assert_eq!(known.opened(after(1)), Ask::No);
    assert_eq!(known.opened(after(50)), Ask::No, "an ask that is out is not asked twice");
    known.heard(Some(words(&["Ubuntu"])));
    assert_eq!(known.names(), ["Ubuntu"]);
    // Within the minute after the ask the list shows what was heard and asks nothing.
    assert_eq!(known.opened(after(51)), Ask::No);
    assert_eq!(known.opened(after(59)), Ask::No);
    assert_eq!(known.names(), ["Ubuntu"]);
    // A minute after the ask, a list that is opened asks again and shows what it has while the answer is out.
    assert_eq!(known.opened(after(60)), Ask::Again);
    assert_eq!(known.names(), ["Ubuntu"]);
    assert_eq!(known.opened(after(61)), Ask::No);
    // A program that could not be started or did not answer leaves what was known, and the next minute asks again.
    known.heard(None);
    assert_eq!(known.names(), ["Ubuntu"]);
    assert_eq!(known.opened(after(119)), Ask::No);
    assert_eq!(known.opened(after(120)), Ask::Again);
    // A distribution that was taken away is gone with the next answer, and a PC that has none then has no row.
    known.heard(Some(Vec::new()));
    assert!(known.names().is_empty());
}

#[test]
fn a_tab_in_a_distribution_is_told_the_folder_of_the_project_and_no_other_shell_is() {
    let scratch = crate::testkit::scratch::Scratch::new("os-shell-wsl-folder");
    let project = scratch.create().to_path_buf();
    let wsl = PathBuf::from(r"C:\Windows\System32\wsl.exe");
    let ubuntu = rows(&wsl, &words(&["Ubuntu"])).remove(0);
    let folder = project.to_string_lossy().into_owned();
    // The folder is written as the system writes it, after the name of the distribution (`wsl.exe -d Ubuntu --cd FOLDER`).
    assert_eq!(ubuntu.words_in(Some(&project)), [wsl.to_string_lossy().into_owned(), "-d".to_string(), "Ubuntu".to_string(), "--cd".to_string(), folder.clone()]);
    // A folder that is not there, or none, is not asked for.
    assert_eq!(ubuntu.words_in(Some(&project.join("gone"))), ubuntu.words());
    assert_eq!(ubuntu.words_in(None), ubuntu.words());
    // Any other shell is started in the folder it is given and is told nothing.
    let cmd = ListedShell { name: "Command Prompt".to_string(), program: PathBuf::from(r"C:\Windows\System32\cmd.exe"), args: Vec::new(), default: false, distribution: None };
    assert_eq!(cmd.words_in(Some(&project)), cmd.words());
    assert!(!folder.is_empty());
}

#[test]
fn a_tab_in_a_distribution_does_not_wait_for_a_folder_that_does_not_answer() {
    use crate::stuck_disk::place_of;
    use crate::testkit::stuck_disk::{hold_out, until_back};
    let project = crate::testkit::scratch::fresh_project("os-shell-wsl-stuck");
    let wsl = PathBuf::from(r"C:\Windows\System32\wsl.exe");
    let ubuntu = rows(&wsl, &words(&["Ubuntu"])).remove(0);
    let folder = project.to_string_lossy().into_owned();
    let asked_of = place_of("shell_folder", project.parent().expect("a folder of its own"));
    // A look that is out for the folder that holds the project stands in for a share that does not answer (a distribution that is stopped, a server that is gone): the project is there and
    // could be read at once, so a press that reads it all the same is the one that fails. The press is made on the thread that draws the window, which must not wait for a folder.
    let release = hold_out(&asked_of);
    assert_eq!(ubuntu.words_in(Some(&project)), ubuntu.words(), "a folder that does not answer is not asked for, and the tab opens in the home folder of the distribution");
    release.send(()).unwrap();
    until_back(&asked_of);
    assert_eq!(
        ubuntu.words_in(Some(&project)),
        [wsl.to_string_lossy().into_owned(), "-d".to_string(), "Ubuntu".to_string(), "--cd".to_string(), folder],
        "asked again once it has come back"
    );
}

#[test]
fn the_start_of_a_distribution_says_its_marks_and_a_program_that_is_anything_else_is_left_as_it_was_said() {
    let wsl = r"C:\Windows\System32\wsl.exe";
    let dir = r"C:\Users\me\AppData\Local\cursio\shell-integration\0123456789abcdef";
    for start in [&[wsl][..], &[wsl, "-d", "Ubuntu"], &[wsl, "-d", "Ubuntu", "--cd", r"C:\Users\me\project"], &[wsl, "--distribution", "Debian", "-u", "me", "--cd", "~"]] {
        let given = words(start);
        let Some(Marked { words: started, env }) = marked_in(&given, dir, Some("PATH/l")) else {
            panic!("{start:?} was not given its marks");
        };
        // What was said stays, and the start of the shell with the marks follows it (`wsl.exe ... -e sh -c START`).
        assert_eq!(started[..given.len()], given[..]);
        assert_eq!(started[given.len()..], ["-e", "sh", "-c", WSL_START]);
        assert_eq!(env[0], (INTEGRATION_DIR.to_string(), dir.to_string()));
        assert_eq!(env[1], ("WSLENV".to_string(), format!("PATH/l:{INTEGRATION_DIR}/p")));
    }
    // A program to run in it, a shell that is not WSL, and a word that this does not know to leave alone: as they were said.
    for start in [
        &[wsl, "-d", "Ubuntu", "-e", "htop"][..],
        &[wsl, "-d", "Ubuntu", "--exec", "htop"],
        &[wsl, "--", "ls"],
        &[wsl, "ls"],
        &[wsl, "-d"],
        &[wsl, "-d", "-e"],
        &[wsl, "--cd", "~", "-d"],
        &[r"C:\Program Files\Git\bin\bash.exe"],
        &[r"C:\Windows\System32\cmd.exe", "-d", "Ubuntu"],
        &[],
    ] {
        assert_eq!(marked_in(&words(start), dir, None), None, "{start:?}");
    }
}

#[test]
fn a_project_that_stands_in_the_distribution_is_entered_by_the_path_the_distribution_has_for_it_and_any_other_folder_is_left_as_it_is() {
    for (folder, linux) in [
        (r"\\wsl.localhost\Ubuntu\home\me\project", "/home/me/project"),
        (r"\\wsl$\ubuntu\home\me\project\", "/home/me/project"),
        (r"\\WSL.LOCALHOST\Ubuntu\home", "/home"),
        (r"\\wsl.localhost\Ubuntu", "/"),
        (r"\\wsl.localhost\Ubuntu\", "/"),
    ] {
        assert_eq!(linux_path_in(Path::new(folder), "Ubuntu").as_deref(), Some(linux), "{folder}");
    }
    // The share of another distribution, a name that only begins like this one's, a share of a server and a folder of Windows are not paths that this distribution has.
    for folder in [r"\\wsl.localhost\Debian\home\me", r"\\wsl$\Ubuntu-22.04\home\me", r"\\server\share\project", r"C:\Users\me\project", ""] {
        assert_eq!(linux_path_in(Path::new(folder), "Ubuntu"), None, "{folder}");
    }
}

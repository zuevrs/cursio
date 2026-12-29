//! The `prefix` of npm that the person's own `~/.npmrc` says, as a PC has the file (`node_dirs`): it may come from PowerShell, with the mark of UTF-8 at its start and `CR LF` at the end of each line; from a
//! Notepad that saves in the code page of the system, where a comment in Cyrillic is no UTF-8 text; or name a folder that has a space and Cyrillic letters in it. The folder that holds the programs that npm
//! installs for a prefix is the prefix itself on Windows and its `bin` on every other system. Every folder here is the test's own and every variable is handed in.

use super::*;
use crate::testkit::scratch::Scratch;

/// A folder named from the root of a disk on this system (`C:\` on Windows, `/` elsewhere), with `names` below it.
pub(super) fn from_the_root(names: &[&str]) -> PathBuf {
    let root = if cfg!(windows) { PathBuf::from(r"C:\") } else { PathBuf::from("/") };
    names.iter().fold(root, |path, name| path.join(name))
}

/// Where npm puts the programs that it installs for `prefix`: the prefix itself on Windows, its `bin` on every other system.
pub(super) fn programs_of(prefix: &Path) -> PathBuf {
    if cfg!(windows) { prefix.to_path_buf() } else { prefix.join("bin") }
}

/// The folders that `node_tool_dirs` names for a home whose `.npmrc` is read from the disk, with no variable set.
fn dirs_of(home: &Path) -> Vec<PathBuf> {
    node_dirs::node_tool_dirs(home, &|_| None, true)
}

#[test]
fn the_mark_of_utf8_at_the_start_of_the_file_and_the_line_ends_of_a_pc_are_no_part_of_what_is_said() {
    let home = from_the_root(&["Users", "Ann"]);
    let prefix = from_the_root(&["Tools", "npm global"]);
    let line = format!("prefix={}", prefix.display());
    let quoted = format!("prefix=\"{}\"", prefix.display());
    for text in [
        format!("{line}\n"),
        format!("{line}\r\n"),
        format!("\u{feff}{line}\r\n"),
        format!("\u{feff}{line}"),
        format!("\u{feff}  {line}  \r\n"),
        format!("\u{feff}{quoted}\r\n"),
        format!("\u{feff}; the folder of the global programs\r\n{line}\r\n"),
        format!("\u{feff}registry=https://registry.npmjs.org/\r\n{line}\r\n"),
    ] {
        assert_eq!(node_dirs::prefix_in(&text, &home), Some(prefix.clone()), "{text:?}");
    }
    // The mark is blank to npm's reader and to this one, and a comment that it stands before is still a comment.
    assert_eq!(node_dirs::prefix_in(&format!("\u{feff}; {line}\r\n"), &home), None);
    assert_eq!(node_dirs::prefix_in(&format!("\u{feff}# {line}\r\n"), &home), None);
}

#[test]
fn what_the_prefix_was_before_is_still_what_it_is_in_a_home_with_cyrillic_letters_and_a_space() {
    let home = from_the_root(&["Users", "Иван Петров"]);
    let tools = from_the_root(&["Tools", "npm global"]);
    let old = from_the_root(&["old", "npm"]);
    let say = |text: &str| node_dirs::prefix_in(text, &home);
    assert_eq!(say(&format!("prefix={}", tools.display())), Some(tools.clone()));
    assert_eq!(say(&format!("  prefix = {}  ", tools.display())), Some(tools.clone()), "blanks round the key and the value are no part of them");
    assert_eq!(say(&format!("prefix='{}'", tools.display())), Some(tools.clone()), "single quotes");
    // The last line that says it wins; a comment says nothing; a key that only ends or begins like it is no prefix.
    assert_eq!(say(&format!("prefix={}\n; prefix=/elsewhere\n# prefix=/other\nprefix={}\n", old.display(), tools.display())), Some(tools.clone()));
    assert_eq!(say(&format!("global-prefix={}\nprefixes={}\n", tools.display(), tools.display())), None);
    assert_eq!(say("registry=https://registry.npmjs.org/\n"), None);
    assert_eq!(say(""), None);
    // The person's home is `~`, `$HOME` and `${HOME}`, and a `~` that is not followed by a separator is no home.
    for word in ["~", "$HOME", "${HOME}"] {
        assert_eq!(say(&format!("prefix={word}/npm-global")), Some(home.join("npm-global")), "{word}");
        assert_eq!(say(&format!("prefix={word}")), Some(home.clone()), "{word} alone is the home");
    }
    assert_eq!(say("prefix=~npm"), None);
    // A folder that is not named from the root is no answer: npm would take it from the folder that a command runs in.
    for relative in ["npm-global", "./npm-global", "bin"] {
        assert_eq!(say(&format!("prefix={relative}")), None, "{relative}");
    }
}

#[cfg(windows)]
#[test]
fn on_windows_the_mark_of_the_home_may_be_followed_by_a_backslash_and_a_variable_of_cmd_is_no_home() {
    let home = from_the_root(&["Users", "Иван Петров"]);
    assert_eq!(node_dirs::prefix_in("\u{feff}prefix=~\\npm-global\r\n", &home), Some(home.join("npm-global")));
    assert_eq!(node_dirs::prefix_in("prefix=%USERPROFILE%\\npm-global\r\n", &home), None, "a variable of cmd is not one that npm reads: the folder is no folder from the root");
    assert_eq!(node_dirs::prefix_in(r#"prefix="D:\Программы\npm global""#, &home), Some(PathBuf::from(r"D:\Программы\npm global")));
}

#[test]
fn a_file_with_the_mark_of_utf8_and_a_folder_in_cyrillic_with_a_space_names_the_folder_of_the_programs() {
    let scratch = Scratch::new("npmrc-mark");
    let home = scratch.create().to_path_buf();
    let prefix = home.join("Иван Петров").join("npm global");
    // What `Out-File -Encoding utf8` of Windows PowerShell writes: the mark, then the lines with `CR LF`.
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(format!("; Папка\r\nprefix={}\r\n", prefix.display()).as_bytes());
    std::fs::write(home.join(".npmrc"), bytes).unwrap();
    let dirs = dirs_of(&home);
    assert!(dirs.contains(&programs_of(&prefix)), "{dirs:?}");
}

#[test]
fn a_file_that_is_no_utf8_text_still_says_its_prefix() {
    let scratch = Scratch::new("npmrc-code-page");
    let home = scratch.create().to_path_buf();
    let prefix = home.join("npm global");
    // `; Папка` in Windows-1251, the code page of a PC whose language is Russian, and then the plain line of the prefix.
    let mut bytes = b"; ".to_vec();
    bytes.extend_from_slice(&[0xCF, 0xE0, 0xEF, 0xEA, 0xE0]);
    bytes.extend_from_slice(format!("\r\nprefix={}\r\n", prefix.display()).as_bytes());
    assert!(String::from_utf8(bytes.clone()).is_err(), "what is written is no UTF-8 text");
    std::fs::write(home.join(".npmrc"), bytes).unwrap();
    let dirs = dirs_of(&home);
    assert!(dirs.contains(&programs_of(&prefix)), "{dirs:?}");
}

#[test]
fn a_file_in_plain_utf8_and_a_home_with_no_file_are_read_as_they_were() {
    let scratch = Scratch::new("npmrc-plain");
    let home = scratch.create().to_path_buf();
    let prefix = home.join("Иван Петров").join("npm global");
    assert!(!dirs_of(&home).contains(&programs_of(&prefix)), "no file says it");
    std::fs::write(home.join(".npmrc"), format!("; Папка для программ\nprefix={}\n", prefix.display())).unwrap();
    let dirs = dirs_of(&home);
    assert!(dirs.contains(&programs_of(&prefix)), "{dirs:?}");
    // A file that names no folder from the root says nothing, and the folders that are named without a look are the same either way.
    std::fs::write(home.join(".npmrc"), "prefix=npm-global\n").unwrap();
    let relative = dirs_of(&home);
    assert!(relative.iter().all(|dir| dir.is_absolute()), "{relative:?}");
    assert_eq!(relative, node_dirs::node_tool_dirs(&home, &|_| None, false));
}

#[test]
fn the_prefix_that_the_environment_says_is_the_folder_of_the_programs_on_windows_and_its_bin_elsewhere() {
    let home = from_the_root(&["Users", "Иван Петров"]);
    let prefix = from_the_root(&["Данные", "npm global"]);
    for name in ["NPM_CONFIG_PREFIX", "npm_config_prefix"] {
        let var = |asked: &str| (asked == name).then(|| prefix.clone().into_os_string());
        let dirs = node_dirs::node_tool_dirs(&home, &var, false);
        assert!(dirs.contains(&programs_of(&prefix)), "{name}: {dirs:?}");
        let other = if cfg!(windows) { prefix.join("bin") } else { prefix.clone() };
        assert!(!dirs.contains(&other), "{name}: {other:?} is no folder of the programs: {dirs:?}");
    }
    // A prefix that is not named from the root, and one that says nothing, name no folder.
    for value in ["npm-global", ""] {
        let var = |asked: &str| (asked == "NPM_CONFIG_PREFIX").then(|| std::ffi::OsString::from(value));
        let dirs = node_dirs::node_tool_dirs(&home, &var, false);
        assert!(dirs.iter().all(|dir| dir.is_absolute()), "{value:?}: {dirs:?}");
    }
}

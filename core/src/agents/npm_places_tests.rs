//! What npm leaves for an agent on a PC, and the places that it is looked for in, for an account whose folders have names in Cyrillic and a space in them (a profile `Иван Петров`, folders of app data
//! `Роуминг` and `Локальные данные`): the three files that npm writes for one program (the script that has no ending, `NAME.cmd` and `NAME.ps1`) and which of them is the program, the order of the
//! places (the PATH, the folders of the usual installers, npm's prefix, the folders that the cards name, and `npm` in the roaming folder), an ending in capitals, and an entry that is gone or is
//! not what it was. Nothing is started and no variable is read: every folder is the test's own and the PATH is handed in.

use super::npm_prefix_tests::{from_the_root, programs_of};
use super::*;
#[cfg(windows)]
use crate::testkit::scratch::Scratch;

/// Notes a row that is wrong and goes on, so that every wrong row is told at the end of a test that goes over the cards.
#[cfg(windows)]
fn wrong_unless(wrong: &mut Vec<String>, ok: bool, what: impl FnOnce() -> String) {
    if !ok {
        wrong.push(what());
    }
}

/// An account whose folders have names in Cyrillic, some with a space in them, made on the disk: the profile, the two folders of app data, one folder that the PATH names, and npm's own folder under the
/// roaming one.
#[cfg(windows)]
struct Account {
    _scratch: Scratch,
    home: PathBuf,
    roaming: PathBuf,
    local: PathBuf,
    bin: PathBuf,
    npm: PathBuf,
}

#[cfg(windows)]
impl Account {
    fn new(name: &str) -> Account {
        let scratch = Scratch::new(name);
        let base = scratch.create().to_path_buf();
        let home = base.join("Пользователи").join("Иван Петров");
        let roaming = home.join("AppData").join("Роуминг");
        let local = home.join("AppData").join("Локальные данные");
        let bin = base.join("Программы").join("Инструменты");
        let npm = roaming.join("npm");
        for dir in [&home, &roaming, &local, &bin, &npm] {
            std::fs::create_dir_all(dir).unwrap();
        }
        Account { _scratch: scratch, home, roaming, local, bin, npm }
    }

    /// The places of a process of this account, as `search_dirs` names them on a PC: its PATH (one folder), the profile, the folders that the cards name and npm's own, and none of this PC's.
    fn places(&self) -> Vec<PathBuf> {
        let path = std::env::join_paths([&self.bin]).unwrap();
        let cards: Vec<_> = crate::vendors::VendorId::ALL.iter().map(|id| id.spec()).collect();
        let mut dirs = places_for(Some(path.as_os_str()), Some(&self.home), &|_| None, &[]);
        add_new(&mut dirs, windows_dirs(Some(&self.home), &self.roaming, &self.local, &cards));
        dirs
    }
}

#[test]
fn the_places_of_an_account_come_in_the_order_the_path_the_usual_folders_the_prefix_the_cards_and_npms_own() {
    let home = from_the_root(&["Пользователи", "Иван Петров"]);
    let roaming = from_the_root(&["Данные", "Роуминг"]);
    let local = from_the_root(&["Данные", "Локальные данные"]);
    let bin = from_the_root(&["Программы", "Инструменты"]);
    let prefix = from_the_root(&["Данные", "npm global"]);
    let cards: Vec<_> = crate::vendors::VendorId::ALL.iter().map(|id| id.spec()).collect();
    let path = std::env::join_paths([&bin]).unwrap();
    let var = |name: &str| (name == "NPM_CONFIG_PREFIX").then(|| prefix.clone().into_os_string());
    let mut dirs = places_for(Some(path.as_os_str()), Some(&home), &var, &[]);
    add_new(&mut dirs, windows_dirs(Some(&home), &roaming, &local, &cards));
    let at = |dir: &Path| dirs.iter().position(|place| place == dir).unwrap_or_else(|| panic!("{dir:?} is a place of the account: {dirs:?}"));
    let order = [bin, home.join(".local").join("bin"), programs_of(&prefix), local.join("cursor-agent"), roaming.join("npm")];
    for pair in order.windows(2) {
        assert!(at(&pair[0]) < at(&pair[1]), "{:?} comes before {:?}: {dirs:?}", pair[0], pair[1]);
    }
    // Each is one place: `.local\bin` is named by the usual folders and by the card of Claude Code, and the list has it once.
    for dir in &order {
        assert_eq!(dirs.iter().filter(|place| *place == dir).count(), 1, "{dir:?} is named once: {dirs:?}");
    }
}

#[test]
fn a_folder_that_is_not_named_from_the_root_is_no_place_of_an_account_whether_the_path_or_app_data_says_it() {
    let home = from_the_root(&["Пользователи", "Иван Петров"]);
    let bin = from_the_root(&["Программы", "Инструменты"]);
    let local = from_the_root(&["Данные", "Локальные данные"]);
    let cards: Vec<_> = crate::vendors::VendorId::ALL.iter().map(|id| id.spec()).collect();
    // What a project's own files add to a PATH is relative to the folder that a command runs in.
    let path = std::env::join_paths([PathBuf::from("npm"), bin.clone(), PathBuf::from("."), PathBuf::from("node_modules").join(".bin"), PathBuf::new()]).unwrap();
    let dirs = places_for(Some(path.as_os_str()), Some(&home), &|_| None, &[]);
    assert!(dirs.iter().all(|dir| dir.is_absolute()), "{dirs:?}");
    assert_eq!(dirs.first(), Some(&bin), "the one folder of the PATH that is named from the root is the first place");
    // `%APPDATA%` that says a folder that is not from the root gives no folder of npm's, with or without a profile.
    assert!(windows_dirs(None, Path::new("Roaming"), &local, &cards).is_empty());
    assert!(!windows_dirs(Some(&home), Path::new("Roaming"), &local, &cards).iter().any(|dir| dir.ends_with("npm")));
}

#[cfg(windows)]
#[test]
fn every_card_s_program_that_npm_left_in_the_roaming_folder_of_an_account_in_cyrillic_is_its_cmd_and_a_program_of_the_path_comes_first() {
    let account = Account::new("npm-places-cyrillic");
    let dirs = account.places();
    assert!(dirs.contains(&account.npm), "npm's own folder is a place of the account: {dirs:?}");
    let mut wrong = Vec::new();
    let mut seen = 0;
    for id in crate::vendors::VendorId::ALL {
        let program = id.spec().tui_binary;
        let named = |form: &str| account.npm.join(format!("{program}{form}"));
        let shim = named(".cmd");
        // What npm leaves for one program: the script that has no ending, the `.cmd` and the `.ps1`.
        for form in ["", ".cmd", ".ps1"] {
            std::fs::write(named(form), "").unwrap();
        }
        let (found, all, listed) = (find(program, &dirs), find_all(program, &dirs), installed(&[program], &dirs));
        wrong_unless(&mut wrong, found.as_ref() == Some(&shim), || format!("{id:?}: found {found:?}, wanted {shim:?}"));
        wrong_unless(&mut wrong, all == [shim.clone()], || format!("{id:?}: the copies are {all:?}, wanted {shim:?} alone"));
        wrong_unless(&mut wrong, listed.contains(program), || format!("{id:?}: not among the programs that are there: {listed:?}"));
        // A program of the PATH is the first copy, and npm's is the second.
        let exe = account.bin.join(format!("{program}.exe"));
        std::fs::write(&exe, "").unwrap();
        let (first, both) = (find(program, &dirs), find_all(program, &dirs));
        wrong_unless(&mut wrong, first.as_ref() == Some(&exe), || format!("{id:?}: with an .exe on the PATH found {first:?}, wanted {exe:?}"));
        wrong_unless(&mut wrong, both == [exe.clone(), shim.clone()], || format!("{id:?}: the copies are {both:?}, wanted {exe:?} then {shim:?}"));
        std::fs::remove_file(&exe).unwrap();
        // Without the `.cmd` what is left is no program of a PC: not the script that has no ending, not the one for PowerShell.
        std::fs::remove_file(&shim).unwrap();
        let left = find(program, &dirs);
        wrong_unless(&mut wrong, left.is_none(), || format!("{id:?}: with no .cmd found {left:?}"));
        for form in ["", ".ps1"] {
            std::fs::remove_file(named(form)).unwrap();
        }
        seen += 1;
    }
    assert!(wrong.is_empty(), "{} of {seen} cards are wrong:\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!(seen, crate::vendors::VendorId::ALL.len(), "every card");
}

#[cfg(windows)]
#[test]
fn the_folders_that_the_cards_name_keep_their_place_before_npm_s_in_the_same_account() {
    let account = Account::new("npm-places-installers");
    let dirs = account.places();
    let mut wrong = Vec::new();
    let mut folders = 0;
    for id in crate::vendors::VendorId::ALL {
        let card = id.spec();
        for folder in crate::vendors::windows::program_dirs_under(&account.home, &account.local, &[card]) {
            std::fs::create_dir_all(&folder).unwrap();
            // The installer's own program, and the one that npm left of the same name.
            let (own, npms) = (folder.join(format!("{}.cmd", card.tui_binary)), account.npm.join(format!("{}.cmd", card.tui_binary)));
            std::fs::write(&own, "").unwrap();
            std::fs::write(&npms, "").unwrap();
            let (found, all) = (find(card.tui_binary, &dirs), find_all(card.tui_binary, &dirs));
            wrong_unless(&mut wrong, found.as_ref() == Some(&own), || format!("{id:?}: found {found:?}, wanted the installer's {own:?}"));
            wrong_unless(&mut wrong, all == [own.clone(), npms.clone()], || format!("{id:?}: the copies are {all:?}, wanted {own:?} then {npms:?}"));
            std::fs::remove_file(&own).unwrap();
            let after = find(card.tui_binary, &dirs);
            wrong_unless(&mut wrong, after.as_ref() == Some(&npms), || format!("{id:?}: without the installer's program found {after:?}, wanted {npms:?}"));
            std::fs::remove_file(&npms).unwrap();
            folders += 1;
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(folders > 0, "the cards name a folder of an installer: {folders}");
}

#[cfg(windows)]
#[test]
fn an_ending_in_capitals_or_mixed_case_is_the_ending_of_a_program_for_every_way_that_a_name_is_looked_for() {
    let account = Account::new("npm-places-case");
    let dirs = account.places();
    for ending in ["cmd", "CMD", "Cmd", "cMd", "exe", "EXE", "Exe", "bat", "BAT"] {
        let file = account.npm.join(format!("agent.{ending}"));
        std::fs::write(&file, "").unwrap();
        let found = find("agent", &dirs).unwrap_or_else(|| panic!("agent.{ending} is a program: {dirs:?}"));
        assert!(found.is_file(), "{ending}: {found:?}");
        assert_eq!(find_all("agent", &dirs).len(), 1, "{ending}: one copy");
        assert!(installed(&["agent"], &dirs).contains("agent"), "{ending}");
        assert!(!crate::os_exec::way_is_no_program(&file.to_string_lossy()), "{ending}: the file by its way");
        // A name that says its ending, in capitals, is that file by the name that was given.
        let shouted = format!("AGENT.{}", ending.to_ascii_uppercase());
        assert_eq!(find(&shouted, &dirs), Some(account.npm.join(&shouted)), "{ending}: {shouted}");
        std::fs::remove_file(&file).unwrap();
        assert_eq!(find("agent", &dirs), None, "{ending}: taken away");
    }
}

#[cfg(windows)]
#[test]
fn an_entry_that_is_gone_a_file_in_the_place_of_a_folder_and_a_folder_named_like_a_shim_are_passed_by() {
    let account = Account::new("npm-places-stale");
    let base = account.bin.parent().unwrap().to_path_buf();
    let (gone, not_a_folder, double, relative) = (base.join("Удалено"), base.join("файл"), base.join("Двойник"), PathBuf::from("npm"));
    std::fs::write(&not_a_folder, "").unwrap();
    // A folder that has the name of a shim, which is no program.
    std::fs::create_dir_all(double.join("codex.cmd")).unwrap();
    let shim = account.npm.join("codex.cmd");
    std::fs::write(&shim, "").unwrap();
    let path = std::env::join_paths([&gone, &not_a_folder, &double, &relative, &account.bin]).unwrap();
    let mut dirs = places_for(Some(path.as_os_str()), Some(&account.home), &|_| None, &[]);
    let cards: Vec<_> = crate::vendors::VendorId::ALL.iter().map(|id| id.spec()).collect();
    add_new(&mut dirs, windows_dirs(Some(&account.home), &account.roaming, &account.local, &cards));
    for stale in [&gone, &not_a_folder, &double] {
        assert!(dirs.contains(stale), "{stale:?} is named as the PATH said it: {dirs:?}");
    }
    assert!(!dirs.contains(&relative), "a relative entry is no place: {dirs:?}");
    assert_eq!(find("codex", &dirs), Some(shim.clone()), "what is passed by is passed by, and the shim of npm is behind them");
    assert_eq!(find_all("codex", &dirs), std::slice::from_ref(&shim));
    assert!(installed(&["codex"], &dirs).contains("codex"));
    std::fs::remove_file(&shim).unwrap();
    assert_eq!(find("codex", &dirs), None, "an entry that is gone and the folder that is named like a shim are no program");
    assert!(installed(&["codex"], &dirs).is_empty());
    assert!(find_all("codex", &dirs).is_empty());
}

#[cfg(windows)]
#[test]
fn a_shim_whose_package_was_taken_away_by_hand_is_still_the_file_that_the_lookup_finds() {
    let account = Account::new("npm-places-stale-shim");
    let shim = account.npm.join("codex.cmd");
    // The text that npm writes names `node_modules\@openai\codex\bin\codex.js`, which is not there: the lookup is of files and never reads one (what the package says is read by the version read).
    std::fs::write(&shim, "@ECHO off\r\n\"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n").unwrap();
    let dirs = account.places();
    assert_eq!(find("codex", &dirs), Some(shim));
    assert!(!account.npm.join("node_modules").exists());
}

#[cfg(windows)]
#[test]
fn one_folder_that_the_path_spells_in_two_cases_is_one_copy_of_a_program() {
    let account = Account::new("npm-places-two-spellings");
    std::fs::write(account.npm.join("codex.cmd"), "").unwrap();
    let shouted = PathBuf::from(account.npm.to_string_lossy().to_uppercase());
    assert_ne!(shouted, account.npm, "the same folder, spelled in capitals");
    let dirs = [account.npm.clone(), shouted];
    assert_eq!(find_all("codex", &dirs), [account.npm.join("codex.cmd")], "the folder that comes first tells the copy, and the other spelling is no second copy");
    assert_eq!(find("codex", &dirs), Some(account.npm.join("codex.cmd")));
}

#[cfg(windows)]
#[test]
fn the_prefix_that_the_npmrc_of_an_account_says_is_a_place_and_the_programs_in_it_are_found_with_the_mark_of_utf8_and_cr_lf() {
    let account = Account::new("npm-places-prefix");
    let prefix = account.bin.parent().unwrap().join("Мои программы").join("npm global");
    std::fs::create_dir_all(&prefix).unwrap();
    for file in ["codex", "codex.cmd", "codex.ps1"] {
        std::fs::write(prefix.join(file), "").unwrap();
    }
    // What `Out-File -Encoding utf8` of Windows PowerShell writes.
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(format!("registry=https://registry.npmjs.org/\r\nprefix={}\r\n", prefix.display()).as_bytes());
    std::fs::write(account.home.join(".npmrc"), bytes).unwrap();
    let dirs = account.places();
    assert!(dirs.contains(&prefix), "the prefix of npm is the folder of the programs on Windows: {dirs:?}");
    assert_eq!(find("codex", &dirs), Some(prefix.join("codex.cmd")));
    // Without the file, the programs there are not found (the folder is no place of an account that is not told it).
    std::fs::remove_file(account.home.join(".npmrc")).unwrap();
    assert_eq!(find("codex", &account.places()), None);
}

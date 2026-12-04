//! Taking a custom look away (the bin on a look's row and ⌘⌫ in the picker, build118 t1). A look of the folder (`schemes/NAME.toml`, written by hand or brought along
//! by `cursio import`) is one file; to delete the look is to take that file away. `plan` says what is going to happen before it does, so that
//! the window can ask once with the right words, and `run` does it:
//!
//! - the file goes into the system's bin when there is one that this program may put a file in (`~/.Trash` on a Mac, where it stays as it was; the
//!   Recycle Bin on Windows, which the shell takes the file into and from where the person can put it back: `os_recycle`);
//! - with no bin it is removed for good, and the question said so, with the file's path;
//! - a look that is one of Cursio's own is never taken, nor a word that is no look of the folder (a path, `../x`, a name with a slash or capitals),
//!   nor anything that is not a plain file of the folder itself;
//! - a file that is already gone is no failure: another window took it, or the person did, and the folder is only read again.
//!
//! Nothing here reads or writes the window's list of looks: the caller reads the folder again (`theme::custom::reload`) after a deletion.

use super::builtin;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Where a file goes that is taken away and is not removed for good.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bin {
    /// A folder that the file is moved into, as it is, under a name that is free there: `~/.Trash` of a Mac.
    Folder(PathBuf),
    /// The Recycle Bin of Windows, which has no folder that a file is moved into: the shell takes the file in (`os_recycle`), and the person can put it back.
    Recycle,
}

impl Bin {
    /// What the bin is called in a line that the window says: the bin of a Mac, and the Recycle Bin of Windows.
    pub fn name(&self) -> &'static str {
        match self {
            Bin::Folder(_) => tr!("bin"),
            Bin::Recycle => tr!("Recycle Bin"),
        }
    }
}

/// What taking a look away is going to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    /// The file goes into the system's bin: moved into its folder, or taken in by the shell (see `Bin`).
    Bin { file: PathBuf, bin: Bin },
    /// The file is removed for good: there is no bin to put it in, or the bin did not take it and the person said to remove it all the same.
    Removed { file: PathBuf },
    /// The file is not there any more: nothing is to be done but to read the folder again.
    Gone { file: PathBuf },
}

impl Fate {
    /// The question that is asked once before the file goes: what the look is called and what becomes of its file.
    pub fn question(&self, name: &str) -> String {
        match self {
            Fate::Bin { bin: Bin::Folder(_), .. } => tr_f!("Delete the look {name}? The file stays in the bin. Enter deletes it, Esc keeps it.", name = name),
            Fate::Bin { bin: Bin::Recycle, .. } => {
                tr_f!("Delete the look {name}? The file goes to the Recycle Bin, where it can be put back. Enter deletes it, Esc keeps it.", name = name)
            }
            Fate::Removed { file } => tr_f!(
                "Delete the look {name}? Its file, {}, is removed for good and cannot be undone. Enter deletes it, Esc keeps it.",
                file.display(), name = name
            ),
            Fate::Gone { .. } => tr_f!("The file of the look {name} is already gone.", name = name),
        }
    }
}

/// Why a look is not taken away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The look is one of Cursio's own: it has no file and is never taken.
    BuiltIn,
    /// What was named is no look of the folder: no word, a path, a name with a slash, a dot or capitals in it.
    NotALook,
    /// Something stands at the file's place that is not a plain file (a folder): it is left alone.
    NotAFile(PathBuf),
}

impl Refused {
    /// What the window says, in a line.
    pub fn words(&self) -> String {
        match self {
            Refused::BuiltIn => tr!("A look of Cursio's own is not deleted.").to_string(),
            Refused::NotALook => tr!("That is no look of the folder of looks.").to_string(),
            Refused::NotAFile(path) => tr_f!("{} is not a file, and is left as it is.", path.display()),
        }
    }
}

/// Whether a word can be the name of a file of the folder of looks: lower-case letters, digits and dashes, not many, and not a dash first. A path,
/// `..`, a slash, a dot, a space and the empty word are not.
fn is_a_word(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && !id.starts_with('-') && id.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
}

/// What is going to happen when the look `id` of the folder `dir` is deleted. `bin` is the system's bin when this program may put a file in it
/// (`system_bin`); none says that the file will be removed for good.
pub fn plan(dir: &Path, id: &str, bin: Option<&Bin>) -> Result<Fate, Refused> {
    if builtin::find(id).is_some() {
        return Err(Refused::BuiltIn);
    }
    if !is_a_word(id) {
        return Err(Refused::NotALook);
    }
    let file = dir.join(format!("{id}.toml"));
    // The link itself is looked at and not what it points to: a link in the folder is taken away as a link and its target is never touched.
    match std::fs::symlink_metadata(&file) {
        Ok(meta) if meta.is_file() || meta.file_type().is_symlink() => {}
        Ok(_) => return Err(Refused::NotAFile(file)),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Fate::Gone { file }),
        // The folder cannot be looked into: the file is there to be told of and the deletion says why it did not work.
        Err(_) => {}
    }
    Ok(match bin {
        Some(bin) => Fate::Bin { file, bin: bin.clone() },
        None => Fate::Removed { file },
    })
}

#[cfg(test)]
thread_local! {
    /// The bin that a test says the machine has (none: it has no bin). A test never reaches the person's real bin.
    static TEST_BIN: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// A test's own bin, for the thread it runs on: `None` is a machine with no bin.
#[cfg(test)]
pub(crate) fn set_test_bin(bin: Option<PathBuf>) {
    TEST_BIN.with(|own| *own.borrow_mut() = bin);
}

/// The system's bin, where there is one this program may put a file in: `~/.Trash` on a Mac, when it is a folder, and the Recycle Bin on Windows. None
/// elsewhere. A test has the bin it set (`set_test_bin`, a folder) or none, so that no test ever puts a file in the real one.
pub fn system_bin() -> Option<Bin> {
    #[cfg(test)]
    return TEST_BIN.with(|own| own.borrow().clone()).map(Bin::Folder);
    #[cfg(not(test))]
    real_bin().map(Bin::Folder).or_else(recycle_bin)
}

/// The Recycle Bin, which every person on Windows has. None on any other system.
fn recycle_bin() -> Option<Bin> {
    cfg!(windows).then_some(Bin::Recycle)
}

/// `~/.Trash` of a Mac, when it is a folder. A build that is not a test asks for it in `system_bin`; a test asks for it itself, to pin what it is.
fn real_bin() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let bin = PathBuf::from(std::env::var_os("HOME")?).join(".Trash");
    bin.is_dir().then_some(bin)
}

/// The file is gone, or a line of why it is not.
pub fn run(fate: &Fate) -> Result<(), String> {
    run_with(fate, &system_recycle)
}

/// What puts a file in the Recycle Bin: the shell of Windows (`os_recycle`). A build of the tests has no such call, so that no test can reach the real
/// bin of the person who runs it, and this refuses; so does every system that has no such bin, which `system_bin` never offers.
#[cfg(all(windows, not(test)))]
fn system_recycle(file: &Path) -> Result<(), String> {
    crate::os_recycle::recycle(file)
}

#[cfg(not(all(windows, not(test))))]
fn system_recycle(file: &Path) -> Result<(), String> {
    Err(tr_f!("could not put {} in the Recycle Bin: there is none to ask", file.display()))
}

/// `run` with what puts a file in the Recycle Bin given, so that a test says what it is and the shell is never asked from a test.
fn run_with(fate: &Fate, recycle: &dyn Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    match fate {
        Fate::Gone { .. } => Ok(()),
        Fate::Removed { file } => match std::fs::remove_file(file) {
            Ok(()) => Ok(()),
            // Another window got there first: it is what was wanted.
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(tr_f!("could not delete {}: {}", file.display(), crate::io_words::why(&error))),
        },
        Fate::Bin { file, bin: Bin::Recycle } => match recycle(file) {
            Ok(()) => Ok(()),
            // Another window got there first (it is what was wanted), or the shell did not find it: the file is not there to be kept.
            Err(_) if std::fs::symlink_metadata(file).is_err() => Ok(()),
            Err(why) => Err(why),
        },
        Fate::Bin { file, bin: Bin::Folder(bin) } => {
            let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
                return Err(tr_f!("could not put {} in the bin: it has no name", file.display()));
            };
            let to = free_name_in(bin, name);
            match std::fs::rename(file, &to) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == ErrorKind::NotFound && !file.exists() => Ok(()),
                Err(error) => Err(tr_f!("could not put {} in the bin: {}", file.display(), crate::io_words::why(&error))),
            }
        }
    }
}

/// A name for `name` in `bin` that nothing has: the name itself, else `NAME 2.toml`, `NAME 3.toml` and so on, as the Finder numbers them.
fn free_name_in(bin: &Path, name: &str) -> PathBuf {
    let first = bin.join(name);
    if std::fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) => (stem, format!(".{extension}")),
        None => (name, String::new()),
    };
    (2..10_000)
        .map(|number| bin.join(format!("{stem} {number}{extension}")))
        .find(|candidate| std::fs::symlink_metadata(candidate).is_err())
        .unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        crate::testkit::import::tests_folder(&format!("delete-look-{name}"))
    }

    fn write(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, "name = \"Mine\"\n").unwrap();
        path
    }

    /// A folder as the bin, as the Mac has `~/.Trash`.
    fn folder_bin(bin: &Path) -> Bin {
        Bin::Folder(bin.to_path_buf())
    }

    #[test]
    fn a_look_of_the_folder_goes_into_the_bin_whole_and_stays_there() {
        let (dir, bin) = (folder("bin"), folder("bin-bin"));
        let file = write(&dir, "imported-ghostty-nord.toml");
        let fate = plan(&dir, "imported-ghostty-nord", Some(&folder_bin(&bin))).unwrap();
        assert_eq!(fate, Fate::Bin { file: file.clone(), bin: folder_bin(&bin) });
        assert!(fate.question("Nord").contains("stays in the bin"), "{}", fate.question("Nord"));
        run(&fate).unwrap();
        assert!(!file.exists(), "the file is not in the folder any more");
        assert_eq!(std::fs::read_to_string(bin.join("imported-ghostty-nord.toml")).unwrap(), "name = \"Mine\"\n");
    }

    #[test]
    fn a_name_that_is_in_the_bin_already_gets_a_number_and_nothing_in_the_bin_is_written_over() {
        let (dir, bin) = (folder("twice"), folder("twice-bin"));
        std::fs::write(bin.join("midnight.toml"), "older").unwrap();
        write(&dir, "midnight.toml");
        run(&plan(&dir, "midnight", Some(&folder_bin(&bin))).unwrap()).unwrap();
        assert_eq!(std::fs::read_to_string(bin.join("midnight.toml")).unwrap(), "older");
        assert!(bin.join("midnight 2.toml").exists());
        write(&dir, "midnight.toml");
        run(&plan(&dir, "midnight", Some(&folder_bin(&bin))).unwrap()).unwrap();
        assert!(bin.join("midnight 3.toml").exists());
    }

    #[test]
    fn with_no_bin_the_question_says_where_the_file_is_and_that_it_cannot_be_undone() {
        let dir = folder("nobin");
        let file = write(&dir, "midnight.toml");
        let fate = plan(&dir, "midnight", None).unwrap();
        assert_eq!(fate, Fate::Removed { file: file.clone() });
        let asked = fate.question("Midnight");
        assert!(asked.contains(&file.display().to_string()) && asked.contains("cannot be undone"), "{asked}");
        run(&fate).unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn a_look_of_cursios_own_is_never_taken_whatever_file_stands_by_its_name() {
        let dir = folder("builtin");
        let file = write(&dir, "nord.toml");
        for id in ["nord", "dark", "light", "cursio-dark", "Nord", " nord"] {
            let said = plan(&dir, id, None);
            assert!(matches!(said, Err(Refused::BuiltIn) | Err(Refused::NotALook)), "{id}: {said:?}");
        }
        assert!(file.exists(), "a file called as a look of Cursio's is left where it is");
        assert!(Refused::BuiltIn.words().contains("Cursio's own"));
    }

    #[test]
    fn a_name_that_is_a_path_is_no_look_and_nothing_outside_the_folder_is_touched() {
        let dir = folder("path");
        let outside = write(dir.parent().unwrap(), "delete-look-outside.toml");
        for id in ["../delete-look-outside", "..", ".", "", "a/b", "a\\b", "a b", "A", "x.toml", "/etc/passwd", "-x", &"x".repeat(200), "x\0y"] {
            assert_eq!(plan(&dir, id, None), Err(Refused::NotALook), "{id:?}");
        }
        assert!(outside.exists());
        std::fs::remove_file(outside).ok();
    }

    #[test]
    fn a_file_that_is_already_gone_is_no_failure() {
        let dir = folder("gone");
        let fate = plan(&dir, "midnight", Some(&folder_bin(&folder("gone-bin")))).unwrap();
        assert_eq!(fate, Fate::Gone { file: dir.join("midnight.toml") });
        assert_eq!(run(&fate), Ok(()));
        assert!(fate.question("Midnight").contains("already gone"));
        // The file went between the question and the answer (another window): the answer finds nothing and says nothing wrong.
        let file = write(&dir, "later.toml");
        let (asked, bin) = (plan(&dir, "later", None).unwrap(), folder("gone-bin-2"));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(run(&asked), Ok(()));
        let asked = plan(&dir, "later", Some(&folder_bin(&bin)));
        assert_eq!(asked, Ok(Fate::Gone { file: dir.join("later.toml") }));
    }

    #[test]
    fn a_folder_where_a_file_should_be_is_left_alone() {
        let dir = folder("dir");
        std::fs::create_dir_all(dir.join("midnight.toml")).unwrap();
        assert_eq!(plan(&dir, "midnight", None), Err(Refused::NotAFile(dir.join("midnight.toml"))));
        assert!(dir.join("midnight.toml").is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_folder_goes_as_a_link_and_what_it_points_to_is_never_touched() {
        let (dir, target_dir) = (folder("link"), folder("link-target"));
        let target = write(&target_dir, "real.toml");
        let link = dir.join("midnight.toml");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        run(&plan(&dir, "midnight", None).unwrap()).unwrap();
        assert!(std::fs::symlink_metadata(&link).is_err(), "the link is gone");
        assert!(target.exists(), "the file it pointed to is where it was");
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_folder_keeps_the_file_and_says_why_in_the_words_of_the_system() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("readonly");
        let file = write(&dir, "midnight.toml");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        // A program that may write anywhere (root) is not stopped by the mode: the test says so and stands aside.
        let blocked = std::fs::write(dir.join("probe"), "x").is_err();
        let said = run(&plan(&dir, "midnight", None).unwrap());
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        if blocked {
            let said = said.unwrap_err();
            assert!(said.contains("permission was denied") && said.contains("midnight.toml"), "{said}");
            assert!(!said.contains("os error"), "{said}");
            assert!(file.exists(), "the file stays when the folder cannot be written");
        }
        std::fs::remove_file(dir.join("probe")).ok();
    }

    #[test]
    fn a_bin_that_cannot_be_found_is_a_failure_that_leaves_the_file() {
        let dir = folder("nobin-folder");
        let file = write(&dir, "midnight.toml");
        let missing = dir.join("no-such-bin");
        let said = run(&plan(&dir, "midnight", Some(&folder_bin(&missing))).unwrap()).unwrap_err();
        assert!(said.contains("could not put") && said.contains("in the bin"), "{said}");
        assert!(file.exists(), "a failed move leaves the file: nothing is removed for good unless the person said so");
    }

    #[test]
    fn the_system_bin_is_the_trash_of_a_mac_and_nothing_elsewhere_and_a_test_never_has_the_real_one() {
        let bin = real_bin();
        if cfg!(target_os = "macos") {
            if let Some(bin) = bin {
                assert!(bin.ends_with(".Trash") && bin.is_dir(), "{bin:?}");
            }
        } else {
            assert_eq!(bin, None);
        }
        assert_eq!(system_bin(), None, "a test that said nothing has no bin, so a deletion in a test removes the file it made and no other");
        let own = folder("own-bin");
        set_test_bin(Some(own.clone()));
        assert_eq!(system_bin(), Some(Bin::Folder(own)));
        set_test_bin(None);
    }

    /// The Recycle Bin has no folder, so the shell is asked for the file (`os_recycle`) and the program neither moves nor removes it: what the test
    /// gives in the shell's place is asked once, with the file, and nothing else happens to the file.
    #[test]
    fn a_look_goes_to_the_recycle_bin_by_what_the_shell_does_and_the_program_does_nothing_else_to_it() {
        let dir = folder("recycle");
        let file = write(&dir, "midnight.toml");
        let fate = plan(&dir, "midnight", Some(&Bin::Recycle)).unwrap();
        assert_eq!(fate, Fate::Bin { file: file.clone(), bin: Bin::Recycle });
        let asked = std::cell::RefCell::new(Vec::new());
        run_with(&fate, &|path| {
            asked.borrow_mut().push(path.to_path_buf());
            Ok(())
        })
        .unwrap();
        assert_eq!(*asked.borrow(), std::slice::from_ref(&file), "the shell is asked once, for the file");
        assert!(file.exists(), "the stand-in of the shell took nothing, and the program did not touch the file itself");
    }

    #[test]
    fn a_recycle_bin_that_says_no_is_a_failure_that_leaves_the_file_and_a_file_that_went_meanwhile_is_none() {
        let dir = folder("recycle-no");
        let file = write(&dir, "midnight.toml");
        let fate = plan(&dir, "midnight", Some(&Bin::Recycle)).unwrap();
        let said = run_with(&fate, &|file| Err(format!("could not put {} in the Recycle Bin: it is full", file.display()))).unwrap_err();
        assert!(said.contains("Recycle Bin") && said.ends_with("it is full"), "{said}");
        assert!(file.exists(), "nothing is removed for good unless the person said so");
        // The file went between the question and the answer, and the shell did not find it: that is what was wanted.
        std::fs::remove_file(&file).unwrap();
        assert_eq!(run_with(&fate, &|_| Err("not there".to_string())), Ok(()));
    }

    #[test]
    fn the_question_names_the_recycle_bin_on_windows_and_says_what_it_said_for_the_bin_of_a_mac() {
        let (dir, bin) = (folder("words"), folder("words-bin"));
        write(&dir, "midnight.toml");
        let mac = plan(&dir, "midnight", Some(&folder_bin(&bin))).unwrap().question("Midnight");
        assert_eq!(mac, "Delete the look Midnight? The file stays in the bin. Enter deletes it, Esc keeps it.");
        let windows = plan(&dir, "midnight", Some(&Bin::Recycle)).unwrap().question("Midnight");
        assert_eq!(windows, "Delete the look Midnight? The file goes to the Recycle Bin, where it can be put back. Enter deletes it, Esc keeps it.");
        assert!(!windows.contains("Trash") && !windows.contains("Finder"), "{windows}: no word of the Mac's");
        // What the window calls the bin in the line that follows a refusal of it.
        assert_eq!((Bin::Folder(bin).name(), Bin::Recycle.name()), ("bin", "Recycle Bin"));
    }

    #[test]
    fn the_recycle_bin_is_the_bin_of_windows_alone_and_a_test_cannot_reach_the_real_one() {
        assert_eq!(recycle_bin(), cfg!(windows).then_some(Bin::Recycle));
        // A test that said nothing has no bin, and the call of the shell is not built into a test: what stands in its place refuses.
        assert_eq!(system_bin(), None);
        let (dir, file) = (folder("real-recycle"), Path::new(r"C:\Users\me\AppData\midnight.toml"));
        let refused = system_recycle(file).unwrap_err();
        assert!(refused.contains("Recycle Bin") && refused.contains("midnight.toml"), "{refused}");
        let kept = write(&dir, "midnight.toml");
        let fate = plan(&dir, "midnight", Some(&Bin::Recycle)).unwrap();
        assert!(run(&fate).is_err() && kept.exists(), "`run` in a test finds no bin to put a file in, and the file stays");
    }
}

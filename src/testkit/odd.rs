//! Tests only: the odd inputs that a person's PC has and a developer's has not, built by the test inside a folder of its own: a project with a space and Cyrillic
//! letters in its name, a home with an apostrophe, an ampersand and a space in it, a path of more than 259 letters (nested folders of 20 letters), a file whose name has the
//! marks that a shell reads (brackets, `#`, `%`, `&`, `^`, `!`, `$` and a backtick), a file that is marked read-only, a file that another program holds open without
//! letting it be deleted or renamed, and on Windows a junction that leads outside the folder and one that leads back to its own parent.
//!
//! The folder is `cursio-NAME-PID-N` in `C:\cp\t\odd` where that place is on the disk (the one that a Windows test machine keeps for such folders), and under the temporary
//! folder where it is not. Everything in it goes away when the guard is dropped, a pass or a panic alike: the junctions first, by the call that takes away a link and what
//! is inside the folder it leads to is never touched, then the read-only marks, then the folder (`Scratch`).

use super::scratch::Scratch;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// A project that a Russian reader opens: Cyrillic letters and spaces.
pub const PROJECT: &str = "Тест проект с пробелом";

/// A home folder with an apostrophe, an ampersand, a space and Cyrillic letters in its name (a person's own name and the firm's).
pub const HOME: &str = "Роман O'Neil & Co";

/// A file name that Windows allows and that every shell reads as something else: brackets, `#`, `%`, `&`, `^`, `!`, `$` and a backtick.
pub const AWKWARD: &str = "a [1] #2 %3 & ^4 !5 $6 `7.txt";

/// What a stand-in program says first (`stand_in`), then the words it was given.
#[cfg(windows)]
pub const WORD: &str = "cursio-odd-ok";

/// Where the odd folders are made: `C:\cp\t\odd` where `C:\cp\t` is a folder, else the temporary folder.
pub fn base() -> PathBuf {
    let shared = Path::new(r"C:\cp\t");
    if cfg!(windows) && shared.is_dir() {
        let base = shared.join("odd");
        let _ = std::fs::create_dir_all(&base);
        return base;
    }
    std::env::temp_dir()
}

/// The folder of one test, with what it made, and the guard that takes it all away.
pub struct Odd {
    folder: Scratch,
    links: RefCell<Vec<PathBuf>>,
    marked: RefCell<Vec<PathBuf>>,
}

impl Odd {
    /// An empty folder `cursio-NAME-PID-N` in `base()`.
    pub fn new(name: &str) -> Odd {
        let folder = Scratch::new_in(&base(), name);
        folder.create();
        Odd { folder, links: RefCell::new(Vec::new()), marked: RefCell::new(Vec::new()) }
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    /// `PROJECT`, made, in the folder.
    pub fn project(&self) -> PathBuf {
        self.folder_named(PROJECT)
    }

    /// `HOME`, made, in the folder.
    pub fn home(&self) -> PathBuf {
        self.folder_named(HOME)
    }

    fn folder_named(&self, name: &str) -> PathBuf {
        let path = self.path().join(name);
        std::fs::create_dir_all(&path).expect("an odd folder");
        path
    }

    /// The deepest of nested folders, made, whose whole path is `letters` letters long: each folder below this one has a name of 20 letters, and the last has what is left.
    /// The path is spelled as a person writes it (`C:\...`); `verbatim` is the same with the `\\?\` in front.
    pub fn deep(&self, letters: usize) -> PathBuf {
        self.deep_in(self.path(), letters)
    }

    /// The same below `base`: nested folders of 20 letters (the last has what is left) until the whole path is `letters` letters long.
    pub fn deep_in(&self, base: &Path, letters: usize) -> PathBuf {
        let mut path = base.to_path_buf();
        let mut number = 0;
        loop {
            let room = letters.saturating_sub(path.to_string_lossy().chars().count() + 1);
            if room == 0 {
                break;
            }
            let size = room.min(20);
            let name = if size > 3 { format!("n{number:02}{}", "x".repeat(size - 3)) } else { "x".repeat(size) };
            path.push(name);
            number += 1;
        }
        std::fs::create_dir_all(&path).expect("nested folders");
        path
    }

    /// A file in `folder` under `name` with `text` in it.
    pub fn file(&self, folder: &Path, name: &str, text: &str) -> PathBuf {
        let path = folder.join(name);
        std::fs::write(&path, text).expect("a file");
        path
    }

    /// A file in `folder` under the name `AWKWARD`, with `text` in it.
    pub fn awkward(&self, folder: &Path, text: &str) -> PathBuf {
        self.file(folder, AWKWARD, text)
    }

    /// A file in `folder` that is marked read-only, with `text` in it; the mark is taken off when this is dropped.
    pub fn read_only(&self, folder: &Path, name: &str, text: &str) -> PathBuf {
        let path = self.file(folder, name, text);
        self.mark(&path);
        path
    }

    /// The read-only mark put on a file that is there already, and taken off when this is dropped.
    pub fn mark(&self, path: &Path) {
        mark_read_only(path, true).expect("a read-only mark");
        self.marked.borrow_mut().push(path.to_path_buf());
    }

    /// A folder outside `folder` (a sibling of the project, with a file `outside.txt` in it) and a link in `folder` that leads to it: `(link, outside)`. A junction on
    /// Windows where the account may not make a symbolic link (`os_fs::link_folder`), a symbolic link where it may. None where no link can be made, which a test says.
    pub fn link_to_outside(&self, folder: &Path) -> Option<(PathBuf, PathBuf)> {
        let outside = self.path().join("outside-the-project");
        std::fs::create_dir_all(&outside).expect("a folder outside");
        std::fs::write(outside.join("outside.txt"), "outside\n").expect("a file outside");
        let link = folder.join("to-outside");
        self.link(&outside, &link).then_some((link, outside))
    }

    /// A link in `folder` that leads to `folder`'s own parent, so that a walk that follows links goes round for ever: the link.
    pub fn link_to_parent(&self, folder: &Path) -> Option<PathBuf> {
        let parent = folder.parent()?;
        let link = folder.join("to-parent");
        self.link(parent, &link).then_some(link)
    }

    /// A link at `link` that leads to the folder `original`, taken away with the rest: whether it was made.
    pub fn link(&self, original: &Path, link: &Path) -> bool {
        match crate::os_fs::link_folder(original, link) {
            Ok(()) => {
                self.links.borrow_mut().push(link.to_path_buf());
                true
            }
            Err(refused) => {
                println!("SKIPPED: no link can be made here: {refused}");
                false
            }
        }
    }
}

impl Drop for Odd {
    fn drop(&mut self) {
        for link in self.links.borrow().iter().rev() {
            let _ = crate::os_fs::remove_link(link);
        }
        for path in self.marked.borrow().iter() {
            let _ = mark_read_only(path, false);
        }
    }
}

/// The read-only mark of a file, on or off.
pub fn mark_read_only(path: &Path, on: bool) -> std::io::Result<()> {
    let mut mode = std::fs::metadata(path)?.permissions();
    mode.set_readonly(on);
    std::fs::set_permissions(path, mode)
}

/// `path` with the `\\?\` that tells Windows to read it as it is, with no limit of 259 letters and no change of its spelling.
#[cfg(windows)]
pub fn verbatim(path: &Path) -> PathBuf {
    PathBuf::from(format!(r"\\?\{}", path.display()))
}

/// The file held open as an editor holds one: others may read it and write to it, and none may delete it, rename it or put another in its place (no `FILE_SHARE_DELETE`).
/// It is let go of when the file that is returned is dropped.
#[cfg(windows)]
pub fn hold(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    std::fs::OpenOptions::new().read(true).write(true).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE).open(path).expect("a file that is held")
}

/// A program in `folder` under `name` that says `WORD` and the words it was given, one line, and nothing else. It is built once in a process by the compiler that builds the
/// tests (a program that is written out by the test in the language of the test) and copied. None where there is no compiler to ask, which a test says.
#[cfg(windows)]
pub fn stand_in(folder: &Path, name: &str) -> Option<PathBuf> {
    use std::process::Command;
    static BUILT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    let built = BUILT.get_or_init(|| {
        let dir = super::scratch::process_dir("odd-stand-in");
        std::fs::create_dir_all(&dir).ok()?;
        let source = dir.join("stand_in.rs");
        std::fs::write(&source, format!("fn main() {{ let said: Vec<String> = std::env::args().skip(1).collect(); println!(\"{WORD} {{}}\", said.join(\" \")); }}\n")).ok()?;
        let program = dir.join("stand_in.exe");
        let beside_cargo = std::env::var_os("CARGO").map(|cargo| PathBuf::from(cargo).with_file_name("rustc.exe")).filter(|path| path.is_file());
        let done = Command::new(beside_cargo.unwrap_or_else(|| PathBuf::from("rustc")))
            .args(["--edition", "2021", "-C", "opt-level=0", "-C", "debuginfo=0", "-o"])
            .arg(&program)
            .arg(&source)
            .output()
            .ok()?;
        done.status.success().then_some(program)
    });
    let Some(built) = built else {
        println!("SKIPPED: there is no compiler here to build a stand-in program");
        return None;
    };
    let placed = folder.join(name);
    std::fs::copy(built, &placed).expect("a copy of the stand-in program");
    Some(placed)
}

/// What git said to `args` run in `dir` as a person's own git would, with an identity, no signing, no hooks and nothing of the settings of whoever runs the tests; none where
/// there is no git.
pub fn git(dir: &Path, args: &[&str]) -> Option<std::process::Output> {
    let program = crate::disk::git()?;
    let mut command = std::process::Command::new(program);
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(["-c", "core.hooksPath=/dev/null", "-c", "protocol.file.allow=always"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    super::git::hermetic(&mut command).output().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_odd_folder_makes_each_odd_input_and_takes_all_of_them_away_with_it() {
        let (root, project) = {
            let odd = Odd::new("odd-kit");
            let project = odd.project();
            assert!(project.is_dir() && project.ends_with(PROJECT) && odd.home().ends_with(HOME), "{project:?}");
            // A path of 280 letters, in folders of 20.
            let deep = odd.deep(280);
            assert_eq!(deep.to_string_lossy().chars().count(), 280, "{deep:?}");
            assert!(deep.is_dir());
            let parts: Vec<_> = deep.strip_prefix(odd.path()).unwrap().components().collect();
            assert!(parts[..parts.len() - 1].iter().all(|part| part.as_os_str().len() == 20), "{parts:?}");
            // The awkward name and the read-only file.
            let awkward = odd.awkward(&project, "awkward\n");
            assert_eq!(std::fs::read_to_string(&awkward).unwrap(), "awkward\n");
            let fixed = odd.read_only(&project, "fixed.txt", "fixed\n");
            assert!(std::fs::metadata(&fixed).unwrap().permissions().readonly());
            assert!(std::fs::write(&fixed, "changed").is_err(), "a read-only file is not written");
            // The links, where this account can make one.
            if let Some((link, outside)) = odd.link_to_outside(&project) {
                assert!(link.join("outside.txt").is_file() && outside.is_dir());
                assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "a junction is told as a link");
            }
            if let Some(link) = odd.link_to_parent(&project) {
                assert!(link.join(PROJECT).is_dir(), "the parent holds the project, so the link holds it too");
            }
            (odd.path().to_path_buf(), project)
        };
        assert!(!root.exists() && !project.exists(), "the folder and all in it are gone with the guard: {root:?}");
    }

    #[test]
    #[cfg(windows)]
    fn a_held_file_cannot_be_renamed_or_deleted_and_the_verbatim_spelling_names_the_same_place() {
        let odd = Odd::new("odd-kit-held");
        let file = odd.file(odd.path(), "held.txt", "held\n");
        {
            let _held = hold(&file);
            assert!(std::fs::rename(&file, odd.path().join("other.txt")).is_err(), "a held file is not renamed");
            assert!(std::fs::remove_file(&file).is_err(), "a held file is not deleted");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "held\n", "and it is read");
        }
        assert!(std::fs::remove_file(&file).is_ok(), "a file that is let go of is deleted");
        let deep = odd.deep(280);
        let plain = odd.file(&deep, "a.txt", "deep\n");
        assert_eq!(std::fs::read_to_string(verbatim(&plain)).unwrap(), "deep\n");
        assert!(verbatim(&plain).to_string_lossy().starts_with(r"\\?\C:") || !plain.to_string_lossy().starts_with("C:"));
    }

    #[test]
    #[cfg(windows)]
    fn a_stand_in_program_says_its_word_and_the_words_it_was_given() {
        let odd = Odd::new("odd-kit-program");
        let Some(program) = stand_in(&odd.home(), "stand in.exe") else { return };
        let said = std::process::Command::new(&program).args(["hook", "claude"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&said.stdout).trim(), format!("{WORD} hook claude"));
    }
}

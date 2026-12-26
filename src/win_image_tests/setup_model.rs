//! A disposable PC for the setup program of Windows (`release/windows/cursio.iss`): the files of one person's profile and the registry of that person, both in memory, a setup that is run over them
//! from the text of the script, and the uninstaller that comes after. Nothing here starts a program, writes a value of the registry or touches a disk (`write_under` makes a copy of a folder for the
//! code that reads a real one), so a story of a setup that is run again, that stops half way, that is followed by a first start and then by the removal can be told on every system, and the same
//! story can be told of an older text of the script. The rows of `[Files]`, `[Icons]`, `[Registry]` and `[UninstallRun]` are read with the reader of the other tests of the script
//! (`installer::params`), and the `[Code]` section is run by `pascal_script`, so what is judged is the script and not a copy of it.
//!
//! What this model takes from Inno Setup's manual and cannot check here (the compiler is on no computer that runs these tests; `SETUP_TEST.md` is the pass that owes the real answers):
//! - the files of `[Files]` are installed in the order of the script, a wildcard in the order of the names; `CurStepChanged(ssInstall)` runs before the first of them and `ssPostInstall` after the
//!   icons and the registry; a `BeforeInstall` procedure runs right before the file of its row is written, and the file is written whole or not at all;
//! - a setup that is killed (or stops with an error) is not rolled back: what it did stays. A person's Cancel, which Inno answers with a roll-back, is not told here;
//! - the uninstall log (what Setup made, which the uninstaller takes away) is kept when the uninstaller is written, which is after the registry rows (`Uninstaller::AfterRegistry`) or at the start
//!   (`Uninstaller::First`); a setup that stops before has no uninstaller and no log. Which of the two is true is not known here, so the stories that depend on it are told of both;
//! - a file that a program holds is neither written nor deleted; the uninstaller goes on to what is left when a file cannot be deleted;
//! - the uninstaller asks `InitializeUninstall` first, before it runs or changes anything, and one that is answered `False` ends there with the PC as it was (`Removal::Refused`); then come the entries of
//!   `[UninstallRun]`, `CurUninstallStepChanged(usUninstall)` right before the log is taken, the log (the files, then the folders, then the keys) and `CurUninstallStepChanged(usPostUninstall)` after it;
//! - the log takes a shortcut by its name (whoever wrote the file that stands under the name), and so does the log of every earlier setup that this one updated (`UninstallLogMode=append`, the default: a setup
//!   is added to the log that is there), but an icon that has `uninsneveruninstall` is not put in the log at all;
//! - the `Check` of a row of `[Icons]` or of `[Registry]` is asked right before the icon or the value is written, and it is not written where the function says no;
//! - `FindFirst(Folder + '\*', Found)` gives `.` and `..` first and then what is directly in the folder, `FindNext` the next name and false after the last, and `RegDeleteKeyIfEmpty` takes a key that holds no
//!   value and no key and leaves any other as it is;
//! - `WScript.Shell` reads where a shortcut leads and the arguments that it has, as they were written into it, and raises an error for a file that is no shortcut, which a `try ... except` of the script takes;
//! - in the other direction, `and` and `or` read both of their sides (the manual does not say that the right one is left unread): a script that reads a letter of a string on the right of an `and` stops
//!   in the model where the left side was meant to keep it from being read, and the script is written so that it is right either way.

use super::installer::{param, params, section};
use super::pascal_script::{Script, Val, World, constant};
use crate::launch_record::{self, Record, Step};
use crate::os_process::Pid;
use crate::uninstall::pc as uninstall_pc;
use crate::uninstall::pc::{Entry, Leaving};
use crate::win_install::{self, CURRENT, EXE, LAUNCHER, STUB};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The `Run` key of the person, where the switch in the Settings of Cursio writes the login item.
pub(super) const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
/// The environment of the person, which holds their `Path`.
pub(super) const ENVIRONMENT: &str = r"HKCU\Environment";

// ---- the PC ----------------------------------------------------------------------------------------------------------------------------

/// A path as Windows compares it: with `\` and not `/`, without the `\` at its end (but for the root of a drive) and with no regard to the case of a letter.
fn key(path: &str) -> String {
    let mut text = path.replace('/', "\\").to_lowercase();
    while text.len() > 3 && text.ends_with('\\') {
        text.pop();
    }
    text
}

/// The folder that holds `path`, as it was written; none for what stands at the root of a drive.
fn parent(path: &str) -> Option<String> {
    let (folder, _) = path.trim_end_matches('\\').rsplit_once('\\')?;
    (!folder.is_empty() && !folder.ends_with(':')).then(|| folder.to_string())
}

/// A value of the registry: its text, and whether Windows writes the `%VARIABLES%` in it out when it is read (`REG_EXPAND_SZ`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Value {
    pub(super) text: String,
    pub(super) expandable: bool,
}

/// What a setup made, as its uninstaller knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Logged {
    File(String),
    Folder(String),
    /// A key of the registry that goes with all that is under it (`uninsdeletekey`).
    Key(String),
}

/// One PC: files and folders by the key of their path (with the path as it was written), values of the registry (the keys are written with their root, `HKCU\...`), what runs and holds a file,
/// what the uninstall logs know, and what the programs of the setup said that is neither a file nor a value.
#[derive(Clone, Debug, Default)]
pub(super) struct Machine {
    profile: String,
    files: BTreeMap<String, (String, Vec<u8>)>,
    folders: BTreeMap<String, String>,
    keys: BTreeMap<String, String>,
    values: BTreeMap<(String, String), (String, Value)>,
    held: BTreeSet<String>,
    logs: BTreeMap<String, Vec<Logged>>,
    /// What the programs of the setup did that is no file and no value: a box that was shown, the end of the session server.
    pub(super) said: Vec<String>,
    /// The `PATH` that a program of the person starts with, as `GetEnv('PATH')` says it.
    pub(super) path_of_programs: String,
}

impl Machine {
    pub(super) fn of(profile: &str) -> Machine {
        Machine { profile: profile.to_string(), ..Machine::default() }
    }

    /// A PC with a person on it and nothing of Cursio's, with what the passes of `SETUP_TEST.md` (section 3) make up to see what a setup and an uninstaller leave alone: a project, a folder that is
    /// called Cursio and is somebody's own, a copy that was unpacked from the zip, the folders of settings, a hook of the person's own for an agent, another program's entries, and a `Path` with a
    /// name that has a variable in it.
    pub(super) fn person(profile: &str) -> Machine {
        let mut pc = Machine::of(profile);
        let (local, roaming, menu) = (pc.local(), pc.roaming(), pc.menu());
        let own = [
            (format!(r"{profile}\Projects\demo\notes.txt"), "my work"),
            (format!(r"{profile}\Work\Cursio\project.txt"), "my work"),
            (format!(r"{profile}\.claude\settings.json"), r#"{"hooks":{"PreToolUse":[{"command":"my-own-hook"}]}}"#),
            (format!(r"{roaming}\cursio\a.txt"), "a setting"),
            (format!(r"{local}\cursio\b.txt"), "a setting"),
            (format!(r"{local}\Programs\Other\other.exe"), "another program"),
            (format!(r"{menu}\Other.lnk"), "the entry of another program"),
        ];
        for (path, text) in own {
            pc.put(&path, text).expect("nothing is held on a new PC");
        }
        for (path, bytes) in stage("0.1.0-alpha.1") {
            pc.put(&format!(r"{profile}\Cursio-zip\{path}"), bytes).expect("nothing is held on a new PC");
        }
        pc.set(ENVIRONMENT, "Path", r"%USERPROFILE%\bin;C:\Tools", true);
        pc.set(RUN_KEY, "OneDrive", r#""C:\Program Files\OneDrive\OneDrive.exe" /background"#, false);
        pc.path_of_programs = r"C:\Windows\system32;C:\Tools".to_string();
        pc
    }

    pub(super) fn profile(&self) -> &str {
        &self.profile
    }

    /// `%LOCALAPPDATA%` of the person.
    pub(super) fn local(&self) -> String {
        format!(r"{}\AppData\Local", self.profile)
    }

    /// `%APPDATA%` of the person.
    pub(super) fn roaming(&self) -> String {
        format!(r"{}\AppData\Roaming", self.profile)
    }

    /// The folder that the setup chooses for itself: where `win_install` keeps the builds.
    pub(super) fn app(&self) -> String {
        format!(r"{}\{}", self.local(), crate::testkit::win_install::UNDER_LOCAL)
    }

    /// The Start menu of the person (`{autoprograms}` of a setup that asks for no administrator).
    pub(super) fn menu(&self) -> String {
        format!(r"{}\Microsoft\Windows\Start Menu\Programs", self.roaming())
    }

    fn places(&self, app: &str) -> Places {
        Places { app: app.to_string(), local: self.local(), menu: self.menu(), profile: self.profile.clone() }
    }

    // files

    /// Writes a file, and the folders above it that are not there. A file that a program holds is not written.
    pub(super) fn put(&mut self, path: &str, bytes: impl Into<Vec<u8>>) -> Result<(), String> {
        if self.held.contains(&key(path)) {
            return Err(format!("{path} is in use by a program, and Windows does not write it"));
        }
        let mut above = parent(path);
        while let Some(folder) = above {
            self.folders.entry(key(&folder)).or_insert_with(|| folder.clone());
            above = parent(&folder);
        }
        let shown = self.files.get(&key(path)).map_or_else(|| path.to_string(), |(shown, _)| shown.clone());
        self.files.insert(key(path), (shown, bytes.into()));
        Ok(())
    }

    pub(super) fn bytes(&self, path: &str) -> Option<&[u8]> {
        self.files.get(&key(path)).map(|(_, bytes)| bytes.as_slice())
    }

    pub(super) fn text(&self, path: &str) -> Option<String> {
        self.bytes(path).map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    }

    pub(super) fn has(&self, path: &str) -> bool {
        self.files.contains_key(&key(path))
    }

    pub(super) fn is_folder(&self, path: &str) -> bool {
        self.folders.contains_key(&key(path))
    }

    /// The names of what is directly in a folder, files and folders, as they were written.
    pub(super) fn names_in(&self, folder: &str) -> Vec<String> {
        let under = format!("{}\\", key(folder));
        let here = |found: &String| found.strip_prefix(&under).is_some_and(|rest| !rest.is_empty() && !rest.contains('\\'));
        let files = self.files.iter().filter(|(found, _)| here(found)).map(|(_, (shown, _))| shown);
        let folders = self.folders.iter().filter(|(found, _)| here(found)).map(|(_, shown)| shown);
        files.chain(folders).map(|shown| shown.rsplit('\\').next().unwrap_or_default().to_string()).collect()
    }

    /// A program starts to hold a file (a program that runs holds its own file): from now on it is neither written nor deleted.
    pub(super) fn hold(&mut self, path: &str) {
        self.held.insert(key(path));
    }

    /// The program lets go of a file that it held: it is written and deleted again.
    pub(super) fn release(&mut self, path: &str) {
        self.held.remove(&key(path));
    }

    /// A file taken away; nothing is done to one that a program holds, and that says false.
    pub(super) fn delete(&mut self, path: &str) -> bool {
        if self.held.contains(&key(path)) {
            return false;
        }
        self.files.remove(&key(path));
        true
    }

    /// The lines of the shortcut at `file` as the model keeps one: what it runs, the folder it runs in, the file of its icon and the id of its program (`Setup::actions` writes these four from the row of
    /// `[Icons]`), and a fifth, the arguments after the program, in a shortcut that has some (the row has none, so only a shortcut that a person made does). A file of any other shape is one that Windows
    /// cannot open as a shortcut, and a file that is not there has nothing to open.
    fn shortcut_lines(&self, file: &str) -> Result<Vec<String>, String> {
        let text = self.text(file).ok_or_else(|| format!("{file} is not there"))?;
        let lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        if lines.len() == 4 || lines.len() == 5 { Ok(lines) } else { Err(format!("{file} is no shortcut that Windows can open")) }
    }

    /// Where the shortcut at `file` leads, as Windows reads it (`CreateShortcut(file).TargetPath`): the first line, which is nothing where the entry leads nowhere.
    pub(super) fn shortcut_target(&self, file: &str) -> Result<String, String> {
        Ok(self.shortcut_lines(file)?.swap_remove(0))
    }

    /// The arguments of the shortcut at `file` (`CreateShortcut(file).Arguments`): the fifth line, and nothing for a shortcut that has none.
    pub(super) fn shortcut_arguments(&self, file: &str) -> Result<String, String> {
        Ok(self.shortcut_lines(file)?.get(4).cloned().unwrap_or_default())
    }

    /// A folder taken away when nothing is in it.
    pub(super) fn remove_folder(&mut self, path: &str) -> bool {
        let under = format!("{}\\", key(path));
        if self.files.keys().chain(self.folders.keys()).any(|found| found.starts_with(&under)) {
            return false;
        }
        self.folders.remove(&key(path));
        true
    }

    /// `DelTree`: the files of the folder (`files`) and the folders below it with theirs (`subfolders`), and the folder itself (`itself`) when nothing is left in it. Whether it is all gone.
    pub(super) fn delete_tree(&mut self, folder: &str, files: bool, subfolders: bool, itself: bool) -> bool {
        let under = format!("{}\\", key(folder));
        if !self.is_folder(folder) {
            return false;
        }
        let mut whole = true;
        let names: Vec<String> = self.files.keys().filter(|found| found.starts_with(&under)).cloned().collect();
        for name in names {
            let direct = !name[under.len()..].contains('\\');
            if (direct && files) || (!direct && subfolders) {
                if self.held.contains(&name) {
                    whole = false;
                } else {
                    self.files.remove(&name);
                }
            }
        }
        if subfolders {
            let mut below: Vec<String> = self.folders.keys().filter(|found| found.starts_with(&under)).cloned().collect();
            below.sort_by_key(|found| std::cmp::Reverse(found.len()));
            for name in below {
                whole &= self.remove_folder(&name);
            }
        }
        if itself {
            whole &= self.remove_folder(folder);
        }
        whole
    }

    /// Copies the files that are in `folder` and that `wanted` says yes to (it is given the path below the folder) into `into`, a folder of a real disk, with the same names below it: for the code that
    /// reads a folder of a real disk (`win_install::Install`).
    pub(super) fn write_under(&self, folder: &str, into: &Path, wanted: impl Fn(&str) -> bool) {
        let under = format!("{}\\", key(folder));
        for (found, (shown, bytes)) in &self.files {
            if found.starts_with(&under) {
                let relative: String = shown.chars().skip(under.chars().count()).collect();
                if wanted(&relative) {
                    let target = relative.split('\\').fold(into.to_path_buf(), |path, part| path.join(part));
                    std::fs::create_dir_all(target.parent().expect("a file has a folder")).expect("a folder of the copy");
                    std::fs::write(&target, bytes).expect("a file of the copy");
                }
            }
        }
    }

    // the registry

    pub(super) fn set(&mut self, key_path: &str, name: &str, text: &str, expandable: bool) {
        self.keys.entry(key(key_path)).or_insert_with(|| key_path.to_string());
        self.values.insert((key(key_path), name.to_lowercase()), (name.to_string(), Value { text: text.to_string(), expandable }));
    }

    pub(super) fn value(&self, key_path: &str, name: &str) -> Option<&Value> {
        self.values.get(&(key(key_path), name.to_lowercase())).map(|(_, value)| value)
    }

    pub(super) fn unset(&mut self, key_path: &str, name: &str) -> bool {
        self.values.remove(&(key(key_path), name.to_lowercase())).is_some()
    }

    /// A key of the registry taken away when it holds no value and no key (`RegDeleteKeyIfEmpty`). A key that is not there is not taken, and that says false, and so does one that has something in it.
    pub(super) fn drop_key_if_empty(&mut self, key_path: &str) -> bool {
        let (whole, under) = (key(key_path), format!("{}\\", key(key_path)));
        let busy = self.keys.keys().any(|found| found.starts_with(&under)) || self.values.keys().any(|(found, _)| *found == whole || found.starts_with(&under));
        !busy && self.keys.remove(&whole).is_some()
    }

    /// A key of the registry with all that is under it.
    pub(super) fn drop_key(&mut self, key_path: &str) {
        let (whole, under) = (key(key_path), format!("{}\\", key(key_path)));
        self.keys.retain(|found, _| *found != whole && !found.starts_with(&under));
        self.values.retain(|(found, _), _| *found != whole && !found.starts_with(&under));
    }

    pub(super) fn has_key(&self, key_path: &str) -> bool {
        self.keys.contains_key(&key(key_path))
    }

    /// Every folder, file and value, one line each and sorted: what two PCs are compared by.
    pub(super) fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        lines.extend(self.folders.values().map(|shown| format!("folder {shown}")));
        lines.extend(self.files.values().map(|(shown, bytes)| format!("file {shown} = {:?}", String::from_utf8_lossy(bytes))));
        lines.extend(self.keys.values().map(|shown| format!("key {shown}")));
        for ((found, _), (name, value)) in &self.values {
            let shown = self.keys.get(found).map_or(found.as_str(), String::as_str);
            lines.push(format!("value {shown} | {name} = {:?} ({})", value.text, if value.expandable { "expandable" } else { "plain" }));
        }
        lines.sort();
        lines
    }

    fn remember(&mut self, app: &str, item: Logged) {
        let log = self.logs.entry(key(app)).or_default();
        if !log.contains(&item) {
            log.push(item);
        }
    }

    /// What the log of the uninstaller of the setup of the folder `app` holds, in the order in which it was written.
    pub(super) fn logged(&self, app: &str) -> Vec<Logged> {
        self.logs.get(&key(app)).cloned().unwrap_or_default()
    }
}

/// The constants of Inno Setup that the script uses, with the values that this PC gives them for the setup of the folder `app`.
#[derive(Clone, Debug)]
struct Places {
    app: String,
    local: String,
    menu: String,
    profile: String,
}

impl Places {
    fn expand(&self, text: &str) -> Result<String, String> {
        let mut out = text.to_string();
        for (name, value) in [("{app}", &self.app), ("{localappdata}", &self.local), ("{autoprograms}", &self.menu), ("{%USERPROFILE}", &self.profile)] {
            out = out.replace(name, value);
        }
        match out.find('{') {
            Some(at) => Err(format!("{text:?} has a constant at {at} that the model does not know")),
            None => Ok(out),
        }
    }
}

// ---- what the setup is given -----------------------------------------------------------------------------------------------------------

/// What `package.ps1` makes (its stage folder, the tree that the zip holds) for one build: the folder of the build with its program and a licence in a folder of its own, the read-me, the launcher,
/// the small program that starts the window, and the pointer; as paths below the stage, in the order of their names.
pub(super) fn stage(version: &str) -> Vec<(String, Vec<u8>)> {
    let mut files = vec![
        (format!(r"{version}\{EXE}"), format!("the program of build {version}").into_bytes()),
        (format!(r"{version}\licenses\NOTICE.txt"), b"the licences".to_vec()),
        ("Read me first.txt".to_string(), b"read me first".to_vec()),
        (LAUNCHER.to_string(), crate::testkit::win_install::launcher_text().into_bytes()),
        (STUB.to_string(), b"the small program that starts the window".to_vec()),
        (CURRENT.to_string(), win_install::pointer_text(version).expect("a build of the test is a name for a folder").into_bytes()),
    ];
    files.sort_by_key(|(path, _)| path.to_lowercase());
    files
}

/// When a setup writes its uninstaller and the log that the uninstaller reads (see the head of this file: it is not known here which is true).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Uninstaller {
    /// At the start of the setup: everything that follows is in the log as it is made.
    First,
    /// After the registry rows and before `ssPostInstall`: the log is whole or none.
    AfterRegistry,
}

/// How a run of a setup ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ended {
    Whole,
    /// Killed (or cut off) after this many of its steps.
    Killed(usize),
    /// Stopped with an error by its step number `after`, which did not happen.
    Failed { after: usize, why: String },
}

/// How a run of an uninstaller ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Removal {
    /// It ran to its end.
    Done,
    /// `InitializeUninstall` said no: nothing was run, taken or changed.
    Refused,
}

/// One thing that a setup does, which a kill can come after and not inside.
#[derive(Clone, Debug)]
enum Action {
    /// `CurStepChanged(ssInstall)` or `ssPostInstall`.
    Step(&'static str),
    /// A `BeforeInstall` procedure, on its own: only when the model is asked to tell the call and the write of a file apart.
    Hook(String),
    File {
        to: String,
        bytes: Vec<u8>,
        hook: Option<String>,
        logged: bool,
    },
    Icon {
        to: String,
        text: String,
        /// The `Check` function of the row: the icon is written when it says yes.
        check: Option<String>,
        /// Whether the log of the uninstaller takes the icon: not where the row has `uninsneveruninstall`.
        logged: bool,
    },
    Value {
        key: String,
        name: String,
        text: String,
        takes_the_key: bool,
        /// The `Check` function of the row: the value is written when it says yes.
        check: Option<String>,
    },
    Uninstaller,
}

/// What a run keeps for the log until the uninstaller is written.
#[derive(Default)]
struct Pending {
    items: Vec<Logged>,
    written: bool,
}

/// The `[Code]` of the script over a PC, for the routines that ask the PC something.
struct Session<'a> {
    pc: &'a mut Machine,
    places: Places,
    tasks: &'a BTreeSet<String>,
}

impl World for Session<'_> {
    fn expand(&self, text: &str) -> Result<String, String> {
        self.places.expand(text)
    }

    fn contents(&self, file: &str) -> Option<String> {
        self.pc.text(file)
    }

    fn lines_of(&self, file: &str) -> Option<Vec<String>> {
        self.pc.text(file).map(|text| text.lines().map(str::to_string).collect())
    }

    fn save(&mut self, file: &str, text: &str, append: bool) -> bool {
        let mut bytes = if append { self.pc.bytes(file).map(<[u8]>::to_vec).unwrap_or_default() } else { Vec::new() };
        bytes.extend_from_slice(text.as_bytes());
        self.pc.put(file, bytes).is_ok()
    }

    fn read_value(&self, root: &str, key_path: &str, name: &str) -> Option<String> {
        self.pc.value(&format!(r"{root}\{key_path}"), name).map(|value| value.text.clone())
    }

    fn write_expandable(&mut self, root: &str, key_path: &str, name: &str, text: &str) {
        self.pc.set(&format!(r"{root}\{key_path}"), name, text, true);
    }

    fn delete_value(&mut self, root: &str, key_path: &str, name: &str) -> bool {
        self.pc.unset(&format!(r"{root}\{key_path}"), name)
    }

    fn search(&self, file: &str, folders: &str) -> String {
        folders.split(';').filter(|folder| !folder.is_empty()).map(|folder| format!(r"{}\{file}", folder.trim_end_matches('\\'))).find(|path| self.pc.has(path)).unwrap_or_default()
    }

    fn variable(&self, name: &str) -> String {
        if name.eq_ignore_ascii_case("PATH") { self.pc.path_of_programs.clone() } else { String::new() }
    }

    fn task_is_on(&self, name: &str) -> bool {
        self.tasks.contains(&name.to_lowercase())
    }

    fn box_says(&mut self, text: &str) {
        self.pc.said.push(format!("box: {text}"));
    }

    fn delete_tree(&mut self, folder: &str, files: bool, subfolders: bool, itself: bool) -> bool {
        self.pc.delete_tree(folder, files, subfolders, itself)
    }

    fn file_exists(&self, file: &str) -> bool {
        self.pc.has(file)
    }

    fn folder_exists(&self, folder: &str) -> bool {
        self.pc.is_folder(folder)
    }

    fn names_in(&self, folder: &str) -> Vec<String> {
        self.pc.names_in(folder)
    }

    fn delete_key_if_empty(&mut self, root: &str, key_path: &str) -> bool {
        self.pc.drop_key_if_empty(&format!(r"{root}\{key_path}"))
    }

    fn delete_file(&mut self, file: &str) -> bool {
        self.pc.has(file) && self.pc.delete(file)
    }

    fn log(&mut self, text: &str) {
        self.pc.said.push(format!("log: {text}"));
    }

    fn shortcut_target(&self, file: &str) -> Result<String, String> {
        self.pc.shortcut_target(file)
    }

    fn shortcut_arguments(&self, file: &str) -> Result<String, String> {
        self.pc.shortcut_arguments(file)
    }
}

// ---- the script ------------------------------------------------------------------------------------------------------------------------

/// The script of the setup, read for one version: its rows and its code.
pub(super) struct Iss {
    version: String,
    setup: Vec<String>,
    files: Vec<Vec<(String, String)>>,
    icons: Vec<Vec<(String, String)>>,
    registry: Vec<Vec<(String, String)>>,
    tasks: Vec<Vec<(String, String)>>,
    uninstall_run: Vec<Vec<(String, String)>>,
    code: Script,
}

impl Iss {
    /// The script `text` as the compiler reads it with `/DVersion=version` (the preprocessor's two names are put in, and `Source` is the stage folder, which the model writes as nothing).
    pub(super) fn read(text: &str, version: &str) -> Iss {
        let text = text.replace("{#Version}", version).replace("{#Source}", "");
        let rows = |name: &str| -> Vec<Vec<(String, String)>> { section(&text, name).iter().map(|line| line.trim()).filter(|line| !line.is_empty() && !line.starts_with(';')).map(params).collect() };
        // Model the native same-volume replace as one disk write. Interpret
        // KeepPrevious from the script, including both branches and retries.
        let pascal = section(&text, "Code").join("\n").replace("#include \"setup_commit.inc\"", "");
        let code = Script::parse(&pascal).unwrap_or_else(|why| panic!("the code of the script does not read: {why}"));
        Iss {
            version: version.to_string(),
            setup: section(&text, "Setup"),
            files: rows("Files"),
            icons: rows("Icons"),
            registry: rows("Registry"),
            tasks: rows("Tasks"),
            uninstall_run: rows("UninstallRun"),
            code,
        }
    }

    /// What a line `Name=value` of `[Setup]` says.
    pub(super) fn setup_value(&self, name: &str) -> Option<&str> {
        self.setup.iter().find_map(|line| line.strip_prefix(&format!("{name}=")))
    }

    /// What the reading of the code finds wrong that a compiler would refuse (`Script::unknown_words`).
    pub(super) fn unknown_words(&self) -> Vec<String> {
        self.code.unknown_words()
    }

    pub(super) fn has_routine(&self, name: &str) -> bool {
        self.code.has(name)
    }

    /// Runs a routine of the code over the PC as the setup or the uninstaller of the folder `app` would, with no task chosen; the script failing is the test failing.
    pub(super) fn call(&self, pc: &mut Machine, app: &str, name: &str, args: Vec<Val>) -> Val {
        self.try_call(pc, app, name, args).unwrap_or_else(|why| panic!("the script stops in {name}: {why}"))
    }

    /// The same, with the words of the stop given back, for a story in which the script is meant to stop.
    pub(super) fn try_call(&self, pc: &mut Machine, app: &str, name: &str, args: Vec<Val>) -> Result<Val, String> {
        let places = pc.places(app);
        let tasks = BTreeSet::new();
        let mut session = Session { pc, places, tasks: &tasks };
        self.code.call(name, args, &mut session)
    }

    fn call_with(&self, pc: &mut Machine, places: &Places, tasks: &BTreeSet<String>, name: &str, args: Vec<Val>) -> Val {
        let mut session = Session { pc, places: places.clone(), tasks };
        self.code.call(name, args, &mut session).unwrap_or_else(|why| panic!("the script stops in {name}: {why}"))
    }

    /// The uninstaller of the setup that was made in `app`: `InitializeUninstall` (a script that has it and is answered no by it ends here, with nothing run, taken or changed), the entries of `[UninstallRun]`,
    /// the code at `usUninstall`, the log (files, then folders that are empty, the keys), the code at `usPostUninstall`, and then the uninstaller itself. A setup that left no log has nothing of the setup to
    /// take away: only the code runs.
    pub(super) fn uninstall(&self, pc: &mut Machine, app: &str) -> Removal {
        let places = pc.places(app);
        if self.code.has("InitializeUninstall") && self.call_with(pc, &places, &BTreeSet::new(), "InitializeUninstall", Vec::new()) == Val::Flag(false) {
            return Removal::Refused;
        }
        for row in &self.uninstall_run {
            let file = places.expand(param(row, "Filename").expect("a file to run")).expect("a constant that the model knows");
            if pc.has(&file) || !param(row, "Flags").is_some_and(|flags| flags.contains("skipifdoesntexist")) {
                pc.said.push(format!("ran {file} {}", param(row, "Parameters").unwrap_or_default()));
            }
        }
        self.call_with(pc, &places, &BTreeSet::new(), "CurUninstallStepChanged", vec![constant("usuninstall").expect("a step of the uninstaller")]);
        let log = pc.logs.get(&key(app)).cloned().unwrap_or_default();
        for item in &log {
            match item {
                Logged::File(path) => {
                    pc.delete(path);
                }
                Logged::Key(key_path) => pc.drop_key(key_path),
                Logged::Folder(_) => {}
            }
        }
        let mut folders: Vec<&String> = log.iter().filter_map(|item| if let Logged::Folder(folder) = item { Some(folder) } else { None }).collect();
        folders.sort_by_key(|folder| std::cmp::Reverse(folder.len()));
        for folder in folders {
            pc.remove_folder(folder);
        }
        self.call_with(pc, &places, &BTreeSet::new(), "CurUninstallStepChanged", vec![constant("uspostuninstall").expect("a step of the uninstaller")]);
        pc.delete(&format!(r"{app}\unins000.exe"));
        pc.delete(&format!(r"{app}\unins000.dat"));
        if log.contains(&Logged::Folder(app.to_string())) {
            pc.remove_folder(app);
        }
        pc.logs.remove(&key(app));
        Removal::Done
    }

    /// The uninstaller as the list of apps starts it: the folder is the one that the entry of this setup in the registry says.
    pub(super) fn uninstall_from_the_list_of_apps(&self, pc: &mut Machine) -> Removal {
        let app = pc.value(&self.uninstall_key(), "Inno Setup: App Path").map(|value| value.text.clone()).expect("the list of apps names one Cursio");
        self.uninstall(pc, &app)
    }

    /// The key that the list of apps keeps for this setup (the one id of `AppId`, which makes a later setup an update of this one).
    pub(super) fn uninstall_key(&self) -> String {
        let id = self.setup_value("AppId").expect("an id").replacen("{{", "{", 1);
        format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{id}_is1")
    }
}

// ---- the setup -------------------------------------------------------------------------------------------------------------------------

/// A setup program run with its switches over a PC.
pub(super) struct Setup<'a> {
    iss: &'a Iss,
    places: Places,
    tasks: BTreeSet<String>,
    uninstaller: Uninstaller,
    apart: bool,
    stage: Vec<(String, Vec<u8>)>,
}

impl<'a> Setup<'a> {
    /// The setup of `iss` as it is started with no switch: into the folder that the script chooses, with the tasks that are on until they are taken off.
    pub(super) fn new(iss: &'a Iss, pc: &Machine) -> Setup<'a> {
        let default = iss.setup_value("DefaultDirName").expect("a folder that the setup chooses");
        let app = pc.places("").expand(default).expect("a constant that the model knows");
        let tasks = iss.tasks.iter().filter(|row| !param(row, "Flags").is_some_and(|flags| flags.contains("unchecked"))).filter_map(|row| param(row, "Name")).map(str::to_lowercase).collect();
        Setup { iss, places: pc.places(&app), tasks, uninstaller: Uninstaller::AfterRegistry, apart: false, stage: stage(&iss.version) }
    }

    /// `/DIR="folder"`.
    pub(super) fn in_folder(mut self, folder: &str) -> Setup<'a> {
        self.places.app = folder.to_string();
        self
    }

    /// `/TASKS="!name"`.
    pub(super) fn without(mut self, task: &str) -> Setup<'a> {
        self.tasks.remove(&task.to_lowercase());
        self
    }

    pub(super) fn writing_the_uninstaller(mut self, when: Uninstaller) -> Setup<'a> {
        self.uninstaller = when;
        self
    }

    /// Tells the call of a `BeforeInstall` procedure and the write of its file apart, as two steps that a kill can come between.
    pub(super) fn with_the_calls_apart(mut self) -> Setup<'a> {
        self.apart = true;
        self
    }

    /// The folder this setup installs in.
    pub(super) fn app(&self) -> &str {
        &self.places.app
    }

    /// The files of the stage that a row of `[Files]` takes: the paths below the folder that the row's destination names, and their bytes.
    fn sources(&self, source: &str, flags: &str) -> Vec<(String, Vec<u8>)> {
        let source = source.trim_start_matches('\\');
        match source.strip_suffix(r"\*") {
            Some(folder) => {
                let under = format!("{}\\", folder.to_lowercase());
                self.stage
                    .iter()
                    .filter_map(|(path, bytes)| path.to_lowercase().strip_prefix(&under).map(|rest| (path[under.len()..].to_string(), rest.contains('\\'), bytes.clone())))
                    .filter(|(_, deeper, _)| !*deeper || flags.contains("recursesubdirs"))
                    .map(|(relative, _, bytes)| (relative, bytes))
                    .collect()
            }
            None => {
                let (path, bytes) = self.stage.iter().find(|(path, _)| path.eq_ignore_ascii_case(source)).unwrap_or_else(|| panic!("the stage has no {source}"));
                vec![(path.clone(), bytes.clone())]
            }
        }
    }

    fn actions(&self) -> Vec<Action> {
        let expand = |text: &str| self.places.expand(text).expect("a constant that the model knows");
        let mut actions = vec![Action::Step("ssinstall")];
        if self.uninstaller == Uninstaller::First {
            actions.push(Action::Uninstaller);
        }
        for row in &self.iss.files {
            let (source, dest) = (param(row, "Source").expect("a source"), expand(param(row, "DestDir").expect("a destination")));
            let hook = param(row, "BeforeInstall").map(str::to_string);
            let flags = param(row, "Flags").unwrap_or_default();
            let logged = !flags.split_whitespace().any(|flag| flag == "uninsneveruninstall");
            for (relative, bytes) in self.sources(source, flags) {
                // Collapse the stage and its native AfterInstall rename into one atomic publication.
                if relative == CURRENT {
                    assert_eq!(param(row, "DestName"), Some("{code:PointerStage}"));
                    assert_eq!(param(row, "AfterInstall"), Some("CommitCurrent"));
                    assert!(!logged, "only the script can remove the published pointer");
                }
                let to = format!(r"{dest}\{relative}");
                match &hook {
                    Some(name) if self.apart => {
                        actions.push(Action::Hook(name.clone()));
                        actions.push(Action::File { to, bytes, logged, hook: None });
                    }
                    _ => actions.push(Action::File { to, bytes, logged, hook: hook.clone() }),
                }
            }
        }
        for row in &self.iss.icons {
            let text = ["Filename", "WorkingDir", "IconFilename", "AppUserModelID"].map(|name| expand(param(row, name).unwrap_or_default())).join("\n");
            actions.push(Action::Icon {
                to: format!("{}.lnk", expand(param(row, "Name").expect("a name"))),
                text,
                check: param(row, "Check").map(str::to_string),
                logged: !param(row, "Flags").is_some_and(|flags| flags.split_whitespace().any(|flag| flag == "uninsneveruninstall")),
            });
        }
        for row in &self.iss.registry {
            assert_eq!(param(row, "Root"), Some("HKCU"), "a setup for one person writes the registry of that person: {row:?}");
            assert_eq!(param(row, "ValueType"), Some("string"), "the rows are strings: {row:?}");
            actions.push(Action::Value {
                key: format!(r"HKCU\{}", expand(param(row, "Subkey").expect("a key"))),
                name: param(row, "ValueName").unwrap_or_default().to_string(),
                text: expand(param(row, "ValueData").unwrap_or_default()),
                takes_the_key: param(row, "Flags").is_some_and(|flags| flags.contains("uninsdeletekey")),
                check: param(row, "Check").map(str::to_string),
            });
        }
        if self.uninstaller == Uninstaller::AfterRegistry {
            actions.push(Action::Uninstaller);
        }
        actions.push(Action::Step("sspostinstall"));
        actions
    }

    /// How many steps the setup has, which is how many places a kill can come at (after the first one, after the second, ..., and after the last, which is the whole setup).
    pub(super) fn steps(&self) -> usize {
        self.actions().len()
    }

    /// What each step is, in the words of a test that says at which place a kill came.
    pub(super) fn labels(&self) -> Vec<String> {
        let label = |action: &Action| match action {
            Action::Step(name) => format!("CurStepChanged({name})"),
            Action::Hook(name) => format!("call {name}"),
            Action::File { to, hook: Some(name), .. } => format!("call {name}, write {to}"),
            Action::File { to, hook: None, .. } | Action::Icon { to, .. } => format!("write {to}"),
            Action::Value { key, name, .. } => format!("set {key} | {name}"),
            Action::Uninstaller => "write the uninstaller".to_string(),
        };
        self.actions().iter().map(label).collect()
    }

    /// The paths of the files of `[Files]` in the order in which they are written.
    pub(super) fn order_of_files(&self) -> Vec<String> {
        self.actions().into_iter().filter_map(|action| if let Action::File { to, .. } = action { Some(to) } else { None }).collect()
    }

    /// Runs the setup over the PC, cut off after `stop_after` of its steps where that is given.
    pub(super) fn run(&self, pc: &mut Machine, stop_after: Option<usize>) -> Ended {
        let mut pending = Pending::default();
        for (done, action) in self.actions().iter().enumerate() {
            if stop_after == Some(done) {
                return Ended::Killed(done);
            }
            if let Err(why) = self.apply(pc, action, &mut pending) {
                return Ended::Failed { after: done, why };
            }
        }
        Ended::Whole
    }

    fn call(&self, pc: &mut Machine, name: &str, args: Vec<Val>) {
        self.iss.call_with(pc, &self.places, &self.tasks, name, args);
    }

    /// What a function of the code (the `Check` of a row) answers.
    fn ask(&self, pc: &mut Machine, name: &str) -> Val {
        self.iss.call_with(pc, &self.places, &self.tasks, name, Vec::new())
    }

    fn log(&self, pc: &mut Machine, pending: &mut Pending, item: Logged) {
        if pending.written {
            pc.remember(&self.places.app, item);
        } else if !pending.items.contains(&item) {
            pending.items.push(item);
        }
    }

    /// Writes a file and logs it with the folders that it made.
    fn write(&self, pc: &mut Machine, pending: &mut Pending, to: &str, bytes: Vec<u8>) -> Result<(), String> {
        let mut made = Vec::new();
        let mut above = parent(to);
        while let Some(folder) = above {
            if !pc.is_folder(&folder) {
                made.push(folder.clone());
            }
            above = parent(&folder);
        }
        pc.put(to, bytes)?;
        for folder in made.into_iter().rev() {
            self.log(pc, pending, Logged::Folder(folder));
        }
        self.log(pc, pending, Logged::File(to.to_string()));
        Ok(())
    }

    fn apply(&self, pc: &mut Machine, action: &Action, pending: &mut Pending) -> Result<(), String> {
        let step = |name: &str| constant(name).expect("a step of the setup");
        match action {
            Action::Step(name) => {
                self.call(pc, "CurStepChanged", vec![step(name)]);
                Ok(())
            }
            Action::Hook(name) => {
                self.iss.try_call(pc, self.app(), name, Vec::new()).map(|_| ())
            }
            Action::File { to, bytes, logged, hook } => {
                if let Some(name) = hook {
                    self.iss.try_call(pc, self.app(), name, Vec::new())?;
                }
                if *logged {
                    self.write(pc, pending, to, bytes.clone())
                } else {
                    pc.put(to, bytes.clone())
                }
            }
            Action::Icon { to, text, check, logged } => {
                // The `Check` is asked right before the icon is written; an icon that it says no to is not written, not logged and not an error.
                let wanted = match check {
                    Some(name) => self.ask(pc, name) == Val::Flag(true),
                    None => true,
                };
                if !wanted {
                    return Ok(());
                }
                if *logged {
                    self.write(pc, pending, to, text.clone().into_bytes())
                } else {
                    pc.put(to, text.clone().into_bytes())
                }
            }
            Action::Value { key: key_path, name, text, takes_the_key, check } => {
                // The `Check` is asked right before the value is written; a value that it says no to is not written, not logged and not an error.
                let wanted = match check {
                    Some(function) => self.ask(pc, function) == Val::Flag(true),
                    None => true,
                };
                if !wanted {
                    return Ok(());
                }
                pc.set(key_path, name, text, false);
                if *takes_the_key {
                    self.log(pc, pending, Logged::Key(key_path.clone()));
                }
                Ok(())
            }
            Action::Uninstaller => {
                let app = self.places.app.clone();
                let mut above = parent(&format!(r"{app}\unins000.exe"));
                let mut made = Vec::new();
                while let Some(folder) = above {
                    if !pc.is_folder(&folder) {
                        made.push(folder.clone());
                    }
                    above = parent(&folder);
                }
                pc.put(&format!(r"{app}\unins000.exe"), "the uninstaller of the setup")?;
                pc.put(&format!(r"{app}\unins000.dat"), "the log of the uninstaller")?;
                for folder in made.into_iter().rev() {
                    pc.remember(&app, Logged::Folder(folder));
                }
                for item in std::mem::take(&mut pending.items) {
                    pc.remember(&app, item);
                }
                pending.written = true;
                let list = self.iss.uninstall_key();
                pc.set(&list, "DisplayName", self.iss.setup_value("UninstallDisplayName").unwrap_or_default(), false);
                pc.set(&list, "DisplayVersion", &self.iss.version, false);
                pc.set(&list, "UninstallString", &format!(r#""{app}\unins000.exe""#), false);
                pc.set(&list, "Inno Setup: App Path", &app, false);
                pc.remember(&app, Logged::Key(list));
                Ok(())
            }
        }
    }
}

// ---- the programs that the setup leaves --------------------------------------------------------------------------------------------------

/// What the uninstall button of the window does for the folder `root` of this PC (`uninstall::pc::leaving`, which is given the names in the folder as the folder shows them).
pub(super) fn leaving(pc: &Machine, root: &str) -> Leaving {
    let entries: Vec<Entry> = pc
        .names_in(root)
        .into_iter()
        .map(|name| {
            let build = win_install::is_version(&name) && pc.has(&format!(r"{root}\{name}\{EXE}"));
            let plain = pc.has(&format!(r"{root}\{name}"));
            Entry { name, build, plain }
        })
        .collect();
    uninstall_pc::leaving(Some(Path::new(root)), &entries)
}

/// The build that a pointer of the install in `app` names, and none where it names none that is there: `win_install::Install::current`, read in the model, and the first line of `previous` (what an older build
/// of Cursio reads; the second line, which the window reads where a cut left both pointers on the build that is current, is read by `win_install::Install::previous`, as the tests of the way back ask it).
pub(super) fn named_by(pc: &Machine, app: &str, pointer: &str) -> Option<String> {
    let version = win_install::read_pointer(pc.bytes(&format!(r"{app}\{pointer}"))?)?;
    pc.has(&format!(r"{app}\{version}\{EXE}")).then_some(version)
}

/// The record of starts in the data folder of the person, as the window writes it.
fn record_file(pc: &Machine) -> String {
    format!(r"{}\cursio\launches", pc.local())
}

/// The record of starts as the window of the person has left it.
pub(super) fn record_of(pc: &Machine) -> Record {
    pc.text(&record_file(pc)).map(|text| Record::parse(&text)).unwrap_or_default()
}

/// A start of the window of the build `build`, by the process `own`, which found no other window of that build: what the start does to the record (`launch_record::begin_step`), which is the
/// real rule, written into the data folder of the person; and the first start makes the data folders (the person's settings are made by the window at its first start, not by the setup).
pub(super) fn start(pc: &mut Machine, build: &str, own: Pid) -> Step {
    let step = launch_record::begin_step(&record_of(pc), &launch_record::token(build), own, |_| false);
    if let Step::Count(next) = &step {
        let file = record_file(pc);
        pc.put(&file, next.text()).expect("the data folder of the person is not held");
    }
    let (local, roaming) = (pc.local(), pc.roaming());
    for path in [format!(r"{local}\cursio\window.log"), format!(r"{roaming}\cursio\config.toml")] {
        if !pc.has(&path) {
            pc.put(&path, "made by the window at its first start").expect("the data folders of the person are not held");
        }
    }
    step
}

/// The window of `build` has stood long enough: the record names the build as one that works.
pub(super) fn works(pc: &mut Machine, build: &str) {
    if let Some(next) = launch_record::healthy_step(&record_of(pc), &launch_record::token(build)) {
        let file = record_file(pc);
        pc.put(&file, next.text()).expect("the data folder of the person is not held");
    }
}

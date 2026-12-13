//! Open the project's folder, or a file at a line, in the editor the person works in: Cursor, VS Code, Zed and twenty-two more (the
//! table of what each is called, where it lives and how it is asked is `editor/table.rs`), on this Mac or on another computer that
//! Cursio reaches over ssh.
//!
//! Everything here is a function of its arguments: what is installed is read from the folders it is given (`Roots`),
//! what to run is a list of arguments (`launch_args`: no shell is ever asked, so a space, a quote or a letter that is not
//! ASCII is only part of one argument), and the one thing that starts a program is `start`, which a test replaces
//! (`catching`) so that no test can start a real editor. The window side (`workspace/editor_door.rs`) only gathers where
//! the thing is and says what this module returns.
//!
//! Which editor "the chosen one" is: the one the config names (`editor = "zed"`); and with the key left out, blank or `auto`, Auto
//! (`auto`): the editor a door started last, else the one `$VISUAL` or `$EDITOR` names, else the first that is installed, in the order
//! of the table. The key is never written for Auto, and the last editor is kept in `state.json`, not in the config.

use crate::config::MachineConfig;
use crate::os_fs::OsStrExt as _;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

mod table;
use table::{Asks, Spec, TABLE};

/// The editors a folder or a file can be opened in, in the order Auto takes the first one that is installed (`ALL`; the rows of
/// `table.rs` are in the same order, and the row of an editor is `TABLE[editor as usize]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Editor {
    Cursor,
    VsCode,
    VsCodeInsiders,
    Windsurf,
    Zed,
    ZedPreview,
    Kiro,
    Antigravity,
    VsCodium,
    Trae,
    Positron,
    Void,
    SublimeText,
    IntelliJIdea,
    WebStorm,
    PyCharm,
    GoLand,
    RustRover,
    CLion,
    AndroidStudio,
    Nova,
    Lapce,
    BbEdit,
    TextMate,
    Xcode,
}

impl Editor {
    pub const ALL: [Editor; 25] = [
        Editor::Cursor,
        Editor::VsCode,
        Editor::VsCodeInsiders,
        Editor::Windsurf,
        Editor::Zed,
        Editor::ZedPreview,
        Editor::Kiro,
        Editor::Antigravity,
        Editor::VsCodium,
        Editor::Trae,
        Editor::Positron,
        Editor::Void,
        Editor::SublimeText,
        Editor::IntelliJIdea,
        Editor::WebStorm,
        Editor::PyCharm,
        Editor::GoLand,
        Editor::RustRover,
        Editor::CLion,
        Editor::AndroidStudio,
        Editor::Nova,
        Editor::Lapce,
        Editor::BbEdit,
        Editor::TextMate,
        Editor::Xcode,
    ];

    fn spec(self) -> &'static Spec {
        &TABLE[self as usize]
    }

    /// What the window calls it.
    pub fn name(self) -> &'static str {
        self.spec().name
    }

    /// The word of the config (`editor = "vscode"`) and of `state.json`.
    pub fn word(self) -> &'static str {
        self.spec().word
    }

    /// The editor a word names: the config's own words, the names an app goes by, and what its command is called (`code`, `subl`).
    pub fn from_word(word: &str) -> Option<Editor> {
        let word = word.trim().to_ascii_lowercase();
        TABLE.iter().find(|spec| spec.word == word || spec.name.eq_ignore_ascii_case(&word) || spec.also.contains(&word.as_str())).map(|spec| spec.editor)
    }

    /// The page to get it from.
    pub fn download(self) -> &'static str {
        self.spec().url
    }

    /// Whether it can open a folder of another computer over ssh (`launch_args`): the VS Code family whose Remote - SSH takes the address,
    /// and Zed. The others open only what is on this Mac.
    pub fn opens_remote(self) -> bool {
        matches!(self.spec().asks, Asks::Code | Asks::Zed)
    }
}

/// The folders an editor is looked for in: those that hold apps (`/Applications`), those that hold programs (Windows: `%LOCALAPPDATA%\Programs`,
/// `%ProgramFiles%`), and those on the `PATH`.
#[derive(Clone, Debug, Default)]
pub struct Roots {
    pub apps: Vec<PathBuf>,
    pub programs: Vec<PathBuf>,
    pub path: Vec<PathBuf>,
}

impl Roots {
    /// Where this computer keeps them. A scripted run (the offscreen build) looks only at its own `PATH`: what it finds is
    /// what the script put there, and an editor of the Mac that runs it is never started by it.
    pub fn system() -> Roots {
        let path = std::env::var_os("PATH").map(|path| crate::agents::path_dirs(&path)).unwrap_or_default();
        #[cfg(feature = "offscreen")]
        let (apps, programs) = (Vec::new(), Vec::new());
        #[cfg(not(feature = "offscreen"))]
        let (apps, programs) = {
            let mut apps = vec![PathBuf::from("/Applications")];
            if let Some(home) = crate::os_paths::home_var() {
                apps.push(PathBuf::from(home).join("Applications"));
            }
            // The variables are Windows's own: where they are not set (a Mac, Linux) there is no folder of programs.
            let mut programs: Vec<PathBuf> = Vec::new();
            let mut add = |folder: PathBuf| {
                if !programs.contains(&folder) {
                    programs.push(folder);
                }
            };
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                add(PathBuf::from(local).join("Programs"));
            }
            for name in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
                if let Some(folder) = std::env::var_os(name) {
                    add(PathBuf::from(folder));
                }
            }
            (apps, programs)
        };
        Roots { apps, programs, path }
    }
}

/// An editor that is installed, and the program that starts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub editor: Editor,
    /// The program (the app's own launcher, or a command of the `PATH`); for an editor whose command is not in its app (Nova) the folder
    /// of the app, which `plan` has `open -a` start.
    pub launcher: PathBuf,
}

/// The editors that are installed, in the order of `Editor::ALL`; the app's own launcher before the one on the `PATH`.
pub fn detect(roots: &Roots) -> Vec<Found> {
    let mut dirs = Dirs::default();
    Editor::ALL.iter().filter_map(|&editor| find(editor, roots, &mut dirs).map(|launcher| Found { editor, launcher })).collect()
}

/// The launcher of one editor: below a folder of apps, then below a folder of programs, then on the `PATH`.
fn find(editor: Editor, roots: &Roots, dirs: &mut Dirs) -> Option<PathBuf> {
    let spec = editor.spec();
    for (folders, patterns) in [(&roots.apps, spec.mac), (&roots.programs, spec.windows)] {
        for folder in folders {
            for pattern in patterns {
                let there = dirs.expand(folder, pattern).into_iter().find(|launcher| if spec.app { launcher.is_dir() } else { runs(launcher) });
                if there.is_some() {
                    return there;
                }
            }
        }
    }
    // A folder of the `PATH` that is not absolute is the folder the window happens to be in: nothing is run from there.
    // Its command has the ending that the system runs programs by (`code.cmd` on Windows, where `code` alone is none).
    for dir in roots.path.iter().filter(|dir| dir.is_absolute()) {
        for command in spec.commands {
            for file in crate::os_exec::program_names(command) {
                let launcher = dir.join(file);
                if runs(&launcher) && !impostor(editor, &launcher) {
                    return Some(launcher);
                }
            }
        }
    }
    None
}

/// The editors this computer has. A test says its own (`pretend`): which editors a machine has is whose machine it is.
pub fn found() -> Vec<Found> {
    #[cfg(test)]
    if let Some(found) = PRETEND_FOUND.with(|slot| slot.borrow().clone()) {
        return found;
    }
    detect(&Roots::system())
}

#[cfg(test)]
thread_local! {
    static PRETEND_FOUND: std::cell::RefCell<Option<Vec<Found>>> = const { std::cell::RefCell::new(None) };
    static PRETEND_ENV: std::cell::Cell<Option<Environment>> = const { std::cell::Cell::new(None) };
}

/// What a test says the machine has and what its environment names, for as long as this lives: `found` and `environment` answer with these on
/// this thread, and a test that says none gets none (a runner has no editor on its `PATH`, and the shell that runs a test is whose it is).
#[cfg(test)]
pub struct Pretend;

#[cfg(test)]
pub fn pretend(found: Vec<Found>, environment: Environment) -> Pretend {
    PRETEND_FOUND.with(|slot| *slot.borrow_mut() = Some(found));
    PRETEND_ENV.with(|slot| slot.set(Some(environment)));
    Pretend
}

/// `pretend` for a machine that has these editors (programs that are never run) and an environment that names none.
#[cfg(test)]
pub fn pretend_has(editors: &[Editor]) -> Pretend {
    pretend(editors.iter().map(|&editor| Found { editor, launcher: PathBuf::from("/usr/bin/true") }).collect(), Environment::Unset)
}

#[cfg(test)]
impl Drop for Pretend {
    fn drop(&mut self) {
        PRETEND_FOUND.with(|slot| *slot.borrow_mut() = None);
        PRETEND_ENV.with(|slot| slot.set(None));
    }
}

/// A file that can be run: a folder of the name is not one, nor a file that nobody may run (`os_fs::is_executable`: the exec bit, or on
/// Windows the extension of a program).
fn runs(path: &Path) -> bool {
    crate::os_fs::is_executable(path)
}

/// A program on the `PATH` that has an editor's name and is not the editor. Cursor Agent's installer puts a `cursor` in `~/.local/bin`
/// that without the Cursor app answers anything but `cursor agent` with "No Cursor IDE installation found" and ends (the agent
/// CLI's own text, which other products that open editors skip on too): a Mac with the agent and no Cursor was told it had Cursor, and took it
/// as its default. OpenZFS's event daemon is also called `zed` and lives in an `sbin` folder (T3 Code looks for the app first for it).
fn impostor(editor: Editor, launcher: &Path) -> bool {
    match editor {
        Editor::Cursor => reads(launcher, b"No Cursor IDE installation found"),
        Editor::Zed => launcher.parent().and_then(Path::file_name).is_some_and(|folder| folder == "sbin"),
        _ => false,
    }
}

/// Whether the first 8 KiB of a file hold `words`: a launcher that is a script is short, and a program that is not one holds no such line.
fn reads(path: &Path, words: &[u8]) -> bool {
    use std::io::Read as _;
    let mut head = Vec::new();
    let Ok(file) = std::fs::File::open(path) else { return false };
    file.take(8192).read_to_end(&mut head).is_ok() && head.windows(words.len()).any(|window| window == words)
}

/// The names in the folders that a search looks into, read once for as long as it lasts: several editors are looked for by the start of
/// a name in the same folder (`IntelliJ IDEA*.app` in `/Applications`).
#[derive(Default)]
struct Dirs(std::collections::HashMap<PathBuf, Vec<String>>);

impl Dirs {
    /// The files that `pattern` names below `base`: `/` between the names, and a name with a `*` in it stands for the folders it fits (the
    /// text before the `*` at its start and the text after it at its end), the last of them in the order of the names first, which is the
    /// newest version of a folder that is named with one (`PyCharm 2025.2.app` before `PyCharm 2025.1.app`).
    fn expand(&mut self, base: &Path, pattern: &str) -> Vec<PathBuf> {
        let mut paths = vec![base.to_path_buf()];
        for part in pattern.split('/') {
            let mut next = Vec::new();
            for dir in paths {
                match part.split_once('*') {
                    None => next.push(dir.join(part)),
                    Some((start, end)) => {
                        let names = self.0.entry(dir.clone()).or_insert_with(|| names_in(&dir));
                        let fits = |name: &&String| name.len() >= start.len() + end.len() && name.starts_with(start) && name.ends_with(end);
                        next.extend(names.iter().filter(fits).map(|name| dir.join(name)));
                    }
                }
            }
            paths = next;
        }
        paths
    }
}

/// What a folder holds, by name, the last name first; none for a folder that cannot be read.
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().filter_map(|entry| entry.ok()?.file_name().into_string().ok()).collect();
    names.sort_by(|first, second| second.cmp(first));
    names
}

/// What is to be opened, and where it is. A line says it is a file; none says it is a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// On this Mac. `project` is the folder of the project that a file is in, when the window knows it: a JetBrains launcher is told it before
    /// the file, so that the file opens in its project (`launch_args`); no other editor reads it.
    Local { path: PathBuf, line: Option<u32>, project: Option<PathBuf> },
    /// On a computer reached over ssh: how to dial it, and the path ON that computer.
    Remote { host: String, port: Option<u16>, user: Option<String>, path: PathBuf, line: Option<u32> },
}

impl Target {
    /// A path of a computer of the config. Its user and port are what `ssh` would take from `host` and `ssh_args`.
    pub fn remote(machine: &MachineConfig, path: PathBuf, line: Option<u32>) -> Target {
        let (user, host, port) = dial(machine);
        Target::Remote { host, port, user, path, line }
    }
}

/// The user, host and port that `ssh` would dial for a computer of the config: `user@host` or an `ssh://` address in
/// `host`, then `-l`, `-p` and `-o User=` and `-o Port=` among `ssh_args`, with the precedence `ssh` gives them (a flag
/// before an option before the address; the last `-p` and `-l` win, the first of the `-o`). Any other flag is passed over.
pub fn dial(machine: &MachineConfig) -> (Option<String>, String, Option<u16>) {
    let (user, host, port) = destination(machine.host.trim());
    let (mut flag_user, mut option_user, mut flag_port, mut option_port) = (None, None, None, None);
    let mut rest = machine.ssh_args.iter().map(String::as_str);
    while let Some(arg) = rest.next() {
        let Some(flag) = arg.strip_prefix('-').filter(|flag| !flag.starts_with('-')) else { continue };
        let mut letters = flag.chars();
        let Some(letter @ ('p' | 'l' | 'o')) = letters.next() else { continue };
        let attached = letters.as_str();
        let value = if attached.is_empty() {
            match rest.next() {
                Some(value) => value,
                None => break,
            }
        } else {
            attached
        };
        match letter {
            'p' => flag_port = port_of(value).or(flag_port),
            'l' if !value.is_empty() => flag_user = Some(value.to_string()),
            'o' => {
                let value = value.trim();
                let Some(at) = value.find(|c: char| c == '=' || c.is_whitespace()) else { continue };
                let (key, setting) = value.split_at(at);
                let setting = setting.trim_start_matches(|c: char| c == '=' || c.is_whitespace()).trim_matches('"');
                if key.eq_ignore_ascii_case("port") && option_port.is_none() {
                    option_port = port_of(setting);
                } else if key.eq_ignore_ascii_case("user") && option_user.is_none() && !setting.is_empty() {
                    option_user = Some(setting.to_string());
                }
            }
            _ => {}
        }
    }
    (flag_user.or(option_user).or(user), host, flag_port.or(option_port).or(port))
}

/// What a destination says: `[user@]host`, or `ssh://[user@]host[:port][/path]`. The user is what is before the last `@`,
/// as ssh reads it; a colon is a port only in the address form (a bare IPv6 address has colons of its own).
fn destination(text: &str) -> (Option<String>, String, Option<u16>) {
    let (text, address) = match text.strip_prefix("ssh://") {
        Some(rest) => (rest.split('/').next().unwrap_or(""), true),
        None => (text, false),
    };
    let (user, host) = match text.rsplit_once('@') {
        Some((user, host)) if !user.is_empty() => (Some(user.to_string()), host),
        Some((_, host)) => (None, host),
        None => (None, text),
    };
    if !address {
        return (user, host.to_string(), None);
    }
    if let Some((inside, after)) = host.strip_prefix('[').and_then(|bracketed| bracketed.split_once(']')) {
        return (user, inside.to_string(), after.strip_prefix(':').and_then(port_of));
    }
    match host.rsplit_once(':') {
        Some((name, port)) if !name.contains(':') => (user, name.to_string(), port_of(port)),
        _ => (user, host.to_string(), None),
    }
}

fn port_of(text: &str) -> Option<u16> {
    text.trim().parse::<u16>().ok().filter(|port| *port != 0)
}

/// The arguments that make `editor` open `target`, in the way its own command takes them (`table.rs`: `Asks`). The first is never a bare word:
/// Cursor's launcher takes `agent` and `editor` there as words of its own, so a path that is not absolute begins with `./`. None for a folder
/// of another computer that the editor cannot open (`Editor::opens_remote`; `plan` says so before it asks).
pub fn launch_args(editor: Editor, target: &Target) -> Vec<OsString> {
    let asks = editor.spec().asks;
    match target {
        Target::Local { path, line, project } => {
            // The folder of the project goes first, and only before a file that is inside it: a file of another place is opened alone, as it was.
            let folder = project.as_deref().filter(|folder| line.is_some() && path.starts_with(folder)).map(guarded);
            let path = guarded(path);
            match (asks, line) {
                (_, None) | (Asks::PathOnly, Some(_)) => vec![path],
                (Asks::Zed | Asks::PathLine, Some(line)) => vec![with_line(path, *line)],
                (Asks::Code | Asks::CodeLocal, Some(line)) => vec!["--goto".into(), with_line(path, *line)],
                (Asks::LineFlag, Some(line)) => vec!["--line".into(), line.to_string().into(), path],
                (Asks::JetBrains, Some(line)) => folder.into_iter().chain(["--line".into(), line.to_string().into(), path]).collect(),
            }
        }
        Target::Remote { host, port, user, path, line } => match asks {
            Asks::Zed => {
                let host = if host.contains(':') { format!("[{host}]") } else { encode(host.as_bytes(), false) };
                let user = user.as_ref().map(|user| format!("{}@", encode(user.as_bytes(), false))).unwrap_or_default();
                let port = port.map(|port| format!(":{port}")).unwrap_or_default();
                let line = line.map(|line| format!(":{line}")).unwrap_or_default();
                vec![format!("ssh://{user}{host}{port}{}{line}", url_path(path)).into()]
            }
            Asks::Code => {
                let uri = format!("vscode-remote://ssh-remote+{}{}", vscode_authority(host, user.as_deref(), *port), url_path(path));
                match line {
                    None => vec!["--folder-uri".into(), uri.into()],
                    Some(line) => vec!["--goto".into(), "--file-uri".into(), format!("{uri}:{line}").into()],
                }
            }
            Asks::CodeLocal | Asks::PathLine | Asks::LineFlag | Asks::JetBrains | Asks::PathOnly => Vec::new(),
        },
    }
}

/// A path of this Mac as one argument: as it is, except that one that is not absolute starts with `./`.
fn guarded(path: &Path) -> OsString {
    if path.is_absolute() {
        return path.as_os_str().to_os_string();
    }
    let mut guarded = OsString::from("./");
    guarded.push(path.as_os_str());
    guarded
}

fn with_line(mut path: OsString, line: u32) -> OsString {
    path.push(format!(":{line}"));
    path
}

/// A path as the path of a URL: everything but the letters, digits and `-._~` is `%XX`, a slash stays one.
fn url_path(path: &Path) -> String {
    let bytes = path.as_os_str().as_bytes();
    let encoded = encode(bytes, true);
    if bytes.first() == Some(&b'/') {
        encoded
    } else {
        format!("/{encoded}")
    }
}

fn encode(bytes: &[u8], keep_slash: bool) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &byte in bytes {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(byte as char),
            b'/' if keep_slash => out.push('/'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// What follows `ssh-remote+` in the address of a remote folder or file: the host as it is when that is all there is and
/// VS Code would read it back as it was (it takes a plain one in lower case, and a colon in it is a port), otherwise the
/// hex of a JSON object that names the host, the user and the port, which is the form the extension reads them from.
fn vscode_authority(host: &str, user: Option<&str>, port: Option<u16>) -> String {
    let plain = user.is_none()
        && port.is_none()
        && !host.is_empty()
        && host.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'_'));
    if plain {
        return host.to_string();
    }
    let mut json = format!("{{\"hostName\":{}", json_string(host));
    if let Some(user) = user {
        json.push_str(&format!(",\"user\":{}", json_string(user)));
    }
    if let Some(port) = port {
        json.push_str(&format!(",\"port\":{port}"));
    }
    json.push('}');
    json.bytes().map(|byte| format!("{byte:02x}")).collect()
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            letter if (letter as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", letter as u32)),
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

/// Which editor a door means: the one that is chosen, or its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Chosen,
    Is(Editor),
}

/// What `Which` comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    Is(Found),
    /// A door's own editor (`Which::Is`) that is not installed.
    Absent(Editor),
    /// None is installed.
    Nobody,
}

/// What the config's `editor` key says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// Not said, blank, or `auto`: Cursio takes one (`auto`).
    Auto,
    /// One of the editors' words (`zed`, `vscode`, `code` ...).
    Named(Editor),
    /// Another word: an app or a program of a terminal. The doors take it as Auto; what the head of a file does with it is its own (`wants_door`).
    Other,
}

/// The word `auto` as the config and the settings write it.
pub const AUTO: &str = crate::config::EDITOR_AUTO;

pub fn word_of(word: Option<&str>) -> Word {
    match word.map(str::trim).filter(|word| !word.is_empty()) {
        None => Word::Auto,
        Some(word) if word.eq_ignore_ascii_case(AUTO) => Word::Auto,
        Some(word) => Editor::from_word(word).map_or(Word::Other, Word::Named),
    }
}

/// What `$VISUAL`, and where it is not set `$EDITOR`, name: an editor of the table (`code --wait`, `/usr/local/bin/zed`), another program
/// (`nvim`), or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Unset,
    /// An editor of the table, and the variable that names it.
    Is(Editor, &'static str),
    Other,
}

/// The program of a command line: its first word, or where that opens with a quote, what is inside the quotes (`"C:\Program Files\Microsoft VS Code\bin\code.cmd" --wait`:
/// a folder with a space in its name is how Windows and a Mac keep their programs). A quote that is never closed makes no program of what follows it.
fn program_of(line: &str) -> &str {
    let line = line.trim_start();
    if let Some(quote) = line.chars().next().filter(|first| matches!(first, '"' | '\''))
        && let Some((inside, _)) = line[1..].split_once(quote)
    {
        return inside;
    }
    line.split_whitespace().next().unwrap_or("")
}

/// `environment`, with the variables given: the first of the two that is not blank says.
pub fn environment_in(var: impl Fn(&str) -> Option<String>) -> Environment {
    for name in ["VISUAL", "EDITOR"] {
        let Some(text) = var(name).filter(|text| !text.trim().is_empty()) else { continue };
        let program = crate::os_paths::last_part(program_of(&text)).to_ascii_lowercase();
        let program = program.strip_suffix(".exe").or_else(|| program.strip_suffix(".cmd")).unwrap_or(&program);
        return Editor::from_word(program).map_or(Environment::Other, |editor| Environment::Is(editor, name));
    }
    Environment::Unset
}

/// What the environment of this process says. A test says its own (`pretend`): the shell that runs it is whose it is.
#[cfg(not(test))]
pub fn environment() -> Environment {
    environment_in(|name| std::env::var(name).ok())
}

#[cfg(test)]
pub fn environment() -> Environment {
    PRETEND_ENV.with(|slot| slot.get()).unwrap_or(Environment::Unset)
}

/// What decides which editor "the chosen one" is: the config's word, and what Auto goes by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ask<'a> {
    /// The config's `editor` key as it was read.
    pub word: Option<&'a str>,
    /// The editor a door started last (`state.json`).
    pub last: Option<Editor>,
    /// What `$VISUAL` or `$EDITOR` name, when that is an editor of the table (`environment`).
    pub env: Option<(Editor, &'static str)>,
    /// The kind of the file that is to be opened (`FileKind::of`): none for a folder and for a file that is of none of the kinds, and for a door that opens no file.
    pub kind: Option<FileKind>,
    /// The config's `[editor_kinds]` as it was read: the editor that each kind opens in. Left out, every file opens in the one editor, as every file did.
    pub kinds: Option<&'a crate::config::EditorKinds>,
}

impl<'a> Ask<'a> {
    /// The word of the editor that the config names for the kind of the file, when it names one.
    fn kind_word(&self) -> Option<&'a str> {
        self.kinds.zip(self.kind).and_then(|(kinds, kind)| kind.word_in(kinds))
    }

    /// The editor of the table that the config names for the kind of the file and that is installed: the file's own editor. An editor that is not installed, and a word that is
    /// no editor of the table, name none: the file opens in the one editor.
    fn kind_editor<'f>(&self, found: &'f [Found]) -> Option<&'f Found> {
        match word_of(self.kind_word()) {
            Word::Named(editor) => found.iter().find(|have| have.editor == editor),
            Word::Auto | Word::Other => None,
        }
    }
}

/// An ask that says only the config's word: Auto then has neither a last editor nor an environment to go by.
impl<'a> From<Option<&'a str>> for Ask<'a> {
    fn from(word: Option<&'a str>) -> Ask<'a> {
        Ask { word, ..Ask::default() }
    }
}

/// Why Auto took the editor it took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A door started it last.
    Last,
    /// `$VISUAL` or `$EDITOR`, the variable's name, names it.
    Env(&'static str),
    /// It is the first found, in the order of the table.
    First,
}

/// What Auto takes among the editors found (in the order of the table): the one a door started last, else the one the environment
/// names, else the first. Only an editor that is found can be taken: a last or an environment editor that is gone is passed over.
pub fn auto(ask: &Ask, found: &[Found]) -> Option<(Found, Why)> {
    let have = |editor: Editor| found.iter().find(|have| have.editor == editor);
    if let Some(have) = ask.last.and_then(have) {
        return Some((have.clone(), Why::Last));
    }
    if let Some((have, name)) = ask.env.and_then(|(editor, name)| have(editor).map(|have| (have, name))) {
        return Some((have.clone(), Why::Env(name)));
    }
    found.first().map(|have| (have.clone(), Why::First))
}

/// What the row of the settings says Auto does: `Auto: Cursor, the one you opened last`.
pub fn auto_line(editor: Editor, why: Why) -> String {
    match why {
        Why::Last => tr_f!("Auto: {}, the one you opened last", editor.name()),
        Why::Env(name) => tr_f!("Auto: {}, the one ${name} names", editor.name(), name = name),
        Why::First => tr_f!("Auto: {}, the first found", editor.name()),
    }
}

/// The editor a door means: the one it names; or that the config names; or else what Auto takes (`auto`). A config that names an editor
/// that is not installed (it was taken off, or the file came from another Mac) is Auto's: the settings say so once, and the file is
/// left as it is.
pub fn choose<'a>(which: Which, ask: impl Into<Ask<'a>>, found: &[Found]) -> Chosen {
    let ask = ask.into();
    let have = |editor: Editor| found.iter().find(|have| have.editor == editor);
    match which {
        Which::Is(editor) => have(editor).map_or(Chosen::Absent(editor), |have| Chosen::Is(have.clone())),
        Which::Chosen => {
            // The editor that the config names for the kind of the file comes first; every other file, and a kind whose editor is not here, go to the one editor.
            let named = ask.kind_editor(found).or_else(|| match word_of(ask.word) {
                Word::Named(editor) => have(editor),
                Word::Auto | Word::Other => None,
            });
            match named {
                Some(have) => Chosen::Is(have.clone()),
                None => auto(&ask, found).map_or(Chosen::Nobody, |(have, _)| Chosen::Is(have)),
            }
        }
    }
}

/// Whether the preview's button goes through the doors here: the config names an editor of the table; or names nothing (or says `auto`),
/// the environment (`$VISUAL`, `$EDITOR`) names no program that is not one of the table (`env_names_another`: `nvim`), and one is installed.
/// Another word (an app, a program for a terminal) keeps what that word did before the doors.
pub fn wants_door(word: Option<&str>, env_names_another: bool, found: &[Found]) -> bool {
    match word_of(word) {
        Word::Named(_) => true,
        Word::Other => false,
        Word::Auto => !env_names_another && !found.is_empty(),
    }
}

/// `wants_door` for the file that `ask` is about: a file whose kind names an editor of the table that is installed goes through the doors, whatever the one editor's word is
/// (an app of the Mac, a program of a terminal); every other file is as `wants_door` says of the config's word.
pub fn wants_door_for(ask: &Ask, env_names_another: bool, found: &[Found]) -> bool {
    ask.kind_editor(found).is_some() || wants_door(ask.word, env_names_another, found)
}

/// Whether the palette lists a command of `which`: an installed editor's own, or the chosen one when something is installed.
pub fn listed<'a>(which: Which, ask: impl Into<Ask<'a>>, found: &[Found]) -> bool {
    matches!(choose(which, ask, found), Chosen::Is(_))
}

/// Where the thing to open is, as the window knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub path: PathBuf,
    pub line: Option<u32>,
    /// The computer it is on, when that is not this one.
    pub there: Option<There>,
    /// The folder of the project that a file of this Mac is in: only a JetBrains editor is told it (`launch_args`).
    pub project: Option<PathBuf>,
}

/// Whether `folder` may be told to an editor as the project that a file is in: not the person's home folder and not the root of a disk, which hold many projects and which an IDE
/// would read whole (a Thread that works in the home folder has no project of its own).
pub fn is_a_project(folder: &Path, home: &Path) -> bool {
    folder != home && folder.parent().is_some()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct There {
    /// Its entry in the config: the only place a host is ever taken from.
    pub machine: MachineConfig,
    /// Whether the window is connected to it now.
    pub up: bool,
}

/// A program and its arguments, ready to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub editor: Editor,
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

/// What starts an app of this Mac that has no command of its own, with the app and then what it is to open.
const OPEN: &str = "/usr/bin/open";

/// What to start for `place`, or the one plain line that says why nothing can be. A path of this Mac must be there; a path
/// of another computer is not looked for here, and the computer must be connected, and the editor one that can open it.
pub fn plan<'a>(which: Which, ask: impl Into<Ask<'a>>, found: &[Found], place: &Place) -> Result<Launch, String> {
    let ask = ask.into();
    // For a folder of another computer Auto goes by the editors that can open one: the one that was opened last may be a Sublime that cannot.
    // An editor the config names, and is there, is the person's word and stands.
    let capable: Vec<Found> = found.iter().filter(|have| have.editor.opens_remote()).cloned().collect();
    let named_and_there = ask.kind_editor(found).is_some() || matches!(word_of(ask.word), Word::Named(named) if found.iter().any(|have| have.editor == named));
    let found = if place.there.is_some() && matches!(which, Which::Chosen) && !named_and_there && !capable.is_empty() { &capable[..] } else { found };
    let have = match choose(which, ask, found) {
        Chosen::Is(have) => have,
        Chosen::Absent(editor) => return Err(absent(editor)),
        Chosen::Nobody => return Err(nobody()),
    };
    let target = match &place.there {
        Some(_) if !have.editor.opens_remote() => return Err(not_remote(have.editor)),
        Some(there) if !there.up => return Err(not_connected(&there.machine.name)),
        Some(there) => Target::remote(&there.machine, place.path.clone(), place.line),
        None if !place.path.exists() => {
            // Two whole sentences and no noun put into one: a language that inflects the noun needs both.
            let gone = if place.line.is_some() { tr!("That file is not there any more") } else { tr!("That folder is not there any more") };
            return Err(gone.to_string());
        }
        None => Target::Local { path: place.path.clone(), line: place.line, project: place.project.clone() },
    };
    let args = launch_args(have.editor, &target);
    if have.editor.spec().app {
        let through = [OsString::from("-a"), have.launcher.into_os_string()];
        return Ok(Launch { editor: have.editor, program: PathBuf::from(OPEN), args: through.into_iter().chain(args).collect() });
    }
    Ok(Launch { editor: have.editor, program: have.launcher, args })
}

/// Plans `place` and starts what is planned: the editor that was started, or the line that says why none could be.
pub fn started<'a>(which: Which, ask: impl Into<Ask<'a>>, found: &[Found], place: &Place) -> Result<Editor, String> {
    let launch = plan(which, ask, found, place)?;
    start(&launch.program, &launch.args).map(|()| launch.editor).map_err(|error| failed(launch.editor, &error))
}

/// `started`, for what only needs the line to say: nothing when an editor was started.
pub fn go<'a>(which: Which, ask: impl Into<Ask<'a>>, found: &[Found], place: &Place) -> Option<String> {
    started(which, ask, found, place).err()
}

/// The editor that was asked for is not installed: it says so and what a person does, which is to install it or to choose one that is here (the
/// Editor row of the Projects page lists the ones that are).
pub fn absent(editor: Editor) -> String {
    crate::io_words::with_next(&tr_f!("{} was not found", editor.name()), tr!("Install it, or choose another editor in Settings, Projects"))
}

pub fn not_remote(editor: Editor) -> String {
    tr_f!("{} cannot open a folder of another computer: Cursor, VS Code and Zed can", editor.name())
}

/// None of the three is installed: the line names them and says that one of them is the way on. `Open scrollback in editor` is greyed with the same words.
pub fn nobody() -> String {
    crate::io_words::with_next(tr!("No editor was found: Cursor, Zed or VS Code"), tr!("Install one of them, then try again"))
}

/// The editor was found and did not start: why, and that it can be tried by hand or another can be chosen.
pub fn failed(editor: Editor, error: &std::io::Error) -> String {
    let said = tr_f!("{} did not start: {}", editor.name(), crate::io_words::why(error));
    crate::io_words::with_next(&said, tr!("Try opening it yourself, or choose another editor in Settings, Projects"))
}

/// A project of another computer is asked for while the window is not connected to that computer.
pub fn not_connected(machine: &str) -> String {
    crate::io_words::with_next(&tr_f!("{machine} is not connected", machine = machine), tr!("Try again when it is back; Settings, Computers says how it stands"))
}

/// What a door is called: "Open in Zed", and "Open in Zed on devbox" for a project of another computer.
pub fn door_title(editor: Editor, machine: Option<&str>) -> String {
    match machine {
        Some(machine) => tr_f!("Open in {} on {machine}", editor.name(), machine = machine),
        None => tr_f!("Open in {}", editor.name()),
    }
}

/// The line under it.
pub fn door_hint(editor: Editor, machine: Option<&str>) -> String {
    match machine {
        Some(machine) => tr_f!("{} reaches {machine} over ssh and opens it there", editor.name(), machine = machine),
        None => crate::os_words::by_system(|| tr_f!("Opens it in {} on this Mac", editor.name()), || tr_f!("Opens it in {} on this PC", editor.name())),
    }
}

/// What the settings say about a project of another computer, in one sentence.
pub const REMOTE_LINE: &str =
    tr_const!("A project on another computer opens over ssh.");

/// Starts a program, and does not wait for it. A test cannot start one: it catches (`catching`) what would have been started.
pub fn start(program: &Path, args: &[OsString]) -> std::io::Result<()> {
    #[cfg(test)]
    {
        if let Some(done) = caught(program, args) {
            return done;
        }
    }
    spawn(program, args)
}

/// What `start` was asked to start while a test ran under `catching`: the program and what it was given, one entry each.
#[cfg(test)]
pub type Started = Vec<(PathBuf, Vec<OsString>)>;

#[cfg(test)]
thread_local! {
    static CAUGHT: std::cell::RefCell<Option<Started>> = const { std::cell::RefCell::new(None) };
}

/// What a test that runs under `catching` gets in place of a process. Without it a test that gets here is wrong.
#[cfg(test)]
fn caught(program: &Path, args: &[OsString]) -> Option<std::io::Result<()>> {
    CAUGHT.with(|caught| match caught.borrow_mut().as_mut() {
        Some(list) => {
            list.push((program.to_path_buf(), args.to_vec()));
            Some(Ok(()))
        }
        None => panic!("a test started a real editor ({}): wrap the call in editor::catching", program.display()),
    })
}

/// Runs `run`, and returns with its result what `start` was asked to start meanwhile (on this thread).
#[cfg(test)]
pub fn catching<R>(run: impl FnOnce() -> R) -> (R, Started) {
    CAUGHT.with(|caught| *caught.borrow_mut() = Some(Vec::new()));
    let result = run();
    let list = CAUGHT.with(|caught| caught.borrow_mut().take()).unwrap_or_default();
    (result, list)
}

/// The launchers of the three hand the work to the app that runs (or start it) and end. A thread waits for that end, so that
/// no window waits for it and no process is left behind it; an end that is not a success is only logged: the editor says
/// what went wrong in its own window.
fn spawn(program: &Path, args: &[OsString]) -> std::io::Result<()> {
    let mut child = crate::os_exec::command(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let name = program.display().to_string();
    let reaper = std::thread::Builder::new().name("editor-reaper".to_string()).spawn(move || match child.wait() {
        Ok(status) if !status.success() => log::warn!("{name} ended with {status}"),
        _ => {}
    });
    if let Err(error) = reaper {
        log::warn!("could not wait for the editor: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod auto_tests;
#[cfg(test)]
mod environment_tests;
#[cfg(all(test, unix))]
mod find_tests;
#[cfg(test)]
mod language_tests;
#[cfg(all(test, windows))]
mod windows_run_tests;
#[cfg(test)]
mod table_tests;
// The kinds of file that an editor can be named for (`[editor_kinds]`).
mod kinds;
pub use kinds::FileKind;
#[cfg(test)]
mod kinds_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    fn local(path: &str, line: Option<u32>) -> Target {
        Target::Local { path: PathBuf::from(path), line, project: None }
    }

    fn remote(host: &str, port: Option<u16>, user: Option<&str>, path: &str, line: Option<u32>) -> Target {
        Target::Remote { host: host.to_string(), port, user: user.map(str::to_string), path: PathBuf::from(path), line }
    }

    fn machine(host: &str, ssh_args: &[&str]) -> MachineConfig {
        MachineConfig { name: "devbox".to_string(), host: host.to_string(), command: None, ssh_args: ssh_args.iter().map(|arg| arg.to_string()).collect(), watch: false }
    }

    fn scratch(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("cursio-editor-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A file where a launcher would be: it is never run.
    #[cfg(unix)]
    fn stand_in(path: &Path, mode: u32) -> PathBuf {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        crate::testkit::stage::with_mode(path, "#!/bin/sh\n", mode)
    }

    fn have(list: &[Editor]) -> Vec<Found> {
        list.iter().map(|editor| Found { editor: *editor, launcher: PathBuf::from(format!("/launch/{}", editor.word())) }).collect()
    }

    // ---- the words ------------------------------------------------------------------------------------------------------

    #[test]
    fn the_editors_have_a_name_for_the_window_and_a_word_for_the_config_that_names_them_back() {
        // The list of every name in the order of the table stood here: it pinned the words of the window, and went when seven editors came into the table. What a row must hold is `table_tests`.
        assert_eq!(Editor::ALL.len(), TABLE.len(), "a row for each editor");
        // The words of the first three are the ones the config has always had; the rest are new and, once written anywhere, stay.
        assert_eq!(Editor::ALL.map(Editor::word)[..5], ["cursor", "vscode", "vscode-insiders", "windsurf", "zed"]);
        for editor in Editor::ALL {
            assert_eq!(Editor::from_word(editor.word()), Some(editor));
            assert_eq!(Editor::from_word(editor.name()), Some(editor));
        }
    }

    #[test]
    fn a_word_is_taken_in_any_case_and_with_the_names_the_apps_go_by_and_another_word_is_none() {
        for word in ["Cursor", " CURSOR "] {
            assert_eq!(Editor::from_word(word), Some(Editor::Cursor), "{word}");
        }
        for word in ["Zed", "zed"] {
            assert_eq!(Editor::from_word(word), Some(Editor::Zed), "{word}");
        }
        for word in ["vscode", "VSCode", "vs code", "VS Code", "vs-code", "code", "Visual Studio Code"] {
            assert_eq!(Editor::from_word(word), Some(Editor::VsCode), "{word}");
        }
        // Mended: `Sublime Text` and `zed preview` are editors of the table now, and name them (`table_tests`).
        for word in ["", "nvim", "TextEdit", "CotEditor", "cursor-agent"] {
            assert_eq!(Editor::from_word(word), None, "{word}");
        }
    }

    // ---- where a computer is dialled -------------------------------------------------------------------------------------

    #[test]
    fn the_user_and_the_port_are_taken_from_the_host_and_from_the_arguments_ssh_is_given() {
        let dialled = |host: &str, ssh_args: &[&str]| dial(&machine(host, ssh_args));
        let some = |text: &str| Some(text.to_string());
        assert_eq!(dialled("devbox", &[]), (None, "devbox".to_string(), None));
        assert_eq!(dialled("me@devbox", &[]), (some("me"), "devbox".to_string(), None));
        assert_eq!(dialled("  me@devbox  ", &[]), (some("me"), "devbox".to_string(), None));
        // The user is what is before the last "@", as ssh reads it.
        assert_eq!(dialled("a@b@host", &[]), (some("a@b"), "host".to_string(), None));
        // A name of `~/.ssh/config` is passed as it is.
        assert_eq!(dialled("work-box", &[]), (None, "work-box".to_string(), None));
        for ssh_args in [&["-p", "2222"][..], &["-p2222"], &["-o", "Port=2222"], &["-oPort=2222"], &["-o", "port 2222"], &["-o", "PORT=2222"]] {
            assert_eq!(dialled("me@devbox", ssh_args), (some("me"), "devbox".to_string(), Some(2222)), "{ssh_args:?}");
        }
        for ssh_args in [&["-l", "bob"][..], &["-lbob"], &["-o", "User=bob"], &["-oUser=bob"], &["-o", "user bob"]] {
            assert_eq!(dialled("devbox", ssh_args), (some("bob"), "devbox".to_string(), None), "{ssh_args:?}");
        }
    }

    #[test]
    fn what_ssh_would_do_with_two_answers_is_done_here_the_flag_before_the_option_and_the_option_before_the_host() {
        let dialled = |host: &str, ssh_args: &[&str]| dial(&machine(host, ssh_args));
        // `-l` and `-p` beat `user@` and the port of an ssh:// host, and `-p` beats `-o Port`; the last `-p` wins, the first `-o` wins.
        assert_eq!(dialled("alice@devbox", &["-l", "bob"]).0, Some("bob".to_string()));
        assert_eq!(dialled("alice@devbox", &["-o", "User=carol", "-l", "bob"]).0, Some("bob".to_string()));
        assert_eq!(dialled("alice@devbox", &["-o", "User=carol"]).0, Some("carol".to_string()));
        assert_eq!(dialled("devbox", &["-o", "Port=1", "-p", "2"]).2, Some(2));
        assert_eq!(dialled("devbox", &["-p", "2", "-o", "Port=1"]).2, Some(2));
        assert_eq!(dialled("devbox", &["-p", "1", "-p", "2"]).2, Some(2));
        assert_eq!(dialled("devbox", &["-o", "Port=1", "-o", "Port=2"]).2, Some(1));
        assert_eq!(dialled("ssh://me@devbox:2200", &["-p", "2222"]).2, Some(2222));
    }

    #[test]
    fn an_ssh_uri_for_a_host_is_taken_apart_and_the_other_flags_and_their_values_are_passed_over() {
        let some = |text: &str| Some(text.to_string());
        assert_eq!(dial(&machine("ssh://me@devbox:2200", &[])), (some("me"), "devbox".to_string(), Some(2200)));
        assert_eq!(dial(&machine("ssh://devbox/home/me", &[])), (None, "devbox".to_string(), None));
        assert_eq!(dial(&machine("ssh://[2001:db8::1]:22", &[])), (None, "2001:db8::1".to_string(), Some(22)));
        // A bare IPv6 address is a host: its colons are not a port.
        assert_eq!(dial(&machine("2001:db8::1", &[])), (None, "2001:db8::1".to_string(), None));
        let flags = ["-J", "jump", "-i", "/keys/id", "-F", "/cfg", "-p", "22", "-v", "-o", "StrictHostKeyChecking=no"];
        assert_eq!(dial(&machine("me@devbox", &flags)), (some("me"), "devbox".to_string(), Some(22)));
    }

    #[test]
    fn a_port_that_is_not_one_is_none_and_a_flag_with_nothing_after_it_is_passed_over() {
        for ssh_args in [&["-p", "nope"][..], &["-p", "0"], &["-p", "70000"], &["-p", "-1"], &["-p"], &["-o"], &["-o", "Port="], &["-l"], &[""]] {
            assert_eq!(dial(&machine("devbox", ssh_args)), (None, "devbox".to_string(), None), "{ssh_args:?}");
        }
    }

    #[test]
    fn a_remote_target_is_built_from_the_entry_of_the_config_and_nothing_else() {
        let there = Target::remote(&machine("me@devbox", &["-p", "2222"]), PathBuf::from("/home/me/proj"), Some(7));
        assert_eq!(there, remote("devbox", Some(2222), Some("me"), "/home/me/proj", Some(7)));
        let plain = Target::remote(&machine("work-box", &[]), PathBuf::from("/srv"), None);
        assert_eq!(plain, remote("work-box", None, None, "/srv", None));
    }

    // ---- what each editor is given on this Mac ------------------------------------------------------------------------

    #[test]
    fn a_folder_of_this_mac_is_the_path_alone_for_every_editor() {
        // The folder is written from the root of the disk of the system that runs the test, which a path has to be to be whole (`whole`).
        let folder = crate::testkit::whole("/Users/me/my project");
        for editor in Editor::ALL {
            assert_eq!(launch_args(editor, &local(&folder, None)), args(&[folder.as_str()]), "{editor:?}");
        }
    }

    #[test]
    fn a_file_of_this_mac_at_a_line_is_goto_for_cursor_and_vs_code_and_path_colon_line_for_zed() {
        let file = crate::testkit::whole("/Users/me/my project/src/a b.rs");
        let target = local(&file, Some(12));
        for editor in [Editor::Cursor, Editor::VsCode] {
            assert_eq!(launch_args(editor, &target), args(&["--goto", &format!("{file}:12")]), "{editor:?}");
        }
        assert_eq!(launch_args(Editor::Zed, &target), args(&[&format!("{file}:12")]));
    }

    #[test]
    fn spaces_quotes_and_letters_that_are_not_ascii_stay_in_one_argument_exactly_as_they_are() {
        let path = crate::testkit::whole("/tmp/it's \"ok\" $HOME `x` ; rm -rf — café/ü.rs");
        assert_eq!(launch_args(Editor::Zed, &local(&path, Some(3))), args(&[&format!("{path}:3")]));
        assert_eq!(launch_args(Editor::Cursor, &local(&path, None)), args(&[path.as_str()]));
        assert_eq!(launch_args(Editor::VsCode, &local(&path, Some(1))), args(&["--goto", &format!("{path}:1")]));
    }

    #[test]
    fn a_path_that_is_not_absolute_begins_with_dot_slash_so_that_it_is_neither_a_flag_nor_a_word_of_the_launcher() {
        for path in ["agent", "editor", "-n", "--help", "src/a.rs"] {
            for editor in Editor::ALL {
                assert_eq!(launch_args(editor, &local(path, None)), args(&[&format!("./{path}")]), "{editor:?} {path}");
            }
        }
        assert_eq!(launch_args(Editor::Cursor, &local("agent", Some(3))), args(&["--goto", "./agent:3"]));
        assert_eq!(launch_args(Editor::Zed, &local("-n", Some(3))), args(&["./-n:3"]));
    }

    #[test]
    fn the_first_argument_is_always_a_flag_an_absolute_path_a_dot_path_or_a_url_and_never_a_bare_word() {
        let targets = [
            local("agent", None),
            local("editor", Some(2)),
            local("/a/b", None),
            local("", None),
            remote("devbox", None, None, "agent", None),
            remote("devbox", Some(22), Some("me"), "editor", Some(2)),
        ];
        for editor in Editor::ALL {
            for target in &targets {
                // Mended: an editor that cannot open a folder of another computer is given no arguments for one (`plan` says so first).
                if matches!(target, Target::Remote { .. }) && !editor.opens_remote() {
                    continue;
                }
                let first = launch_args(editor, target).remove(0);
                let first = first.to_string_lossy();
                assert!(
                    first.starts_with('-') || first.starts_with('/') || first.starts_with("./") || first.starts_with("ssh://"),
                    "{editor:?} {target:?}: {first}"
                );
            }
        }
    }

    // ---- what each editor is given for another computer ---------------------------------------------------------------

    #[test]
    fn zed_is_given_an_ssh_url_for_a_folder_and_for_a_file_with_its_line() {
        let zed = |target: Target| launch_args(Editor::Zed, &target);
        assert_eq!(zed(remote("devbox", None, None, "/home/me/proj", None)), args(&["ssh://devbox/home/me/proj"]));
        assert_eq!(
            zed(remote("devbox", Some(2222), Some("me"), "/home/me/my proj/a.rs", Some(12))),
            args(&["ssh://me@devbox:2222/home/me/my%20proj/a.rs:12"])
        );
        assert_eq!(zed(remote("2001:db8::1", None, None, "/srv", None)), args(&["ssh://[2001:db8::1]/srv"]));
        assert_eq!(zed(remote("devbox", None, None, "/home/me/café/ü.rs", Some(1))), args(&["ssh://devbox/home/me/caf%C3%A9/%C3%BC.rs:1"]));
        assert_eq!(zed(remote("devbox", None, Some("a@b"), "/x", None)), args(&["ssh://a%40b@devbox/x"]));
        assert_eq!(zed(remote("devbox", None, None, "/home/me/it's \"q\"/a b.rs", Some(2))), args(&["ssh://devbox/home/me/it%27s%20%22q%22/a%20b.rs:2"]));
    }

    #[test]
    fn cursor_and_vs_code_are_given_a_remote_folder_uri_for_a_folder() {
        for editor in [Editor::Cursor, Editor::VsCode] {
            let given = |target: Target| launch_args(editor, &target);
            assert_eq!(
                given(remote("devbox", None, None, "/home/me/proj", None)),
                args(&["--folder-uri", "vscode-remote://ssh-remote+devbox/home/me/proj"]),
                "{editor:?}"
            );
            assert_eq!(
                given(remote("devbox", None, None, "/home/me/my proj/café", None)),
                args(&["--folder-uri", "vscode-remote://ssh-remote+devbox/home/me/my%20proj/caf%C3%A9"]),
                "{editor:?}"
            );
        }
    }

    #[test]
    fn cursor_and_vs_code_are_given_goto_and_a_remote_file_uri_that_ends_in_the_line_for_a_file() {
        for editor in [Editor::Cursor, Editor::VsCode] {
            assert_eq!(
                launch_args(editor, &remote("devbox", None, None, "/home/me/my proj/a.rs", Some(12))),
                args(&["--goto", "--file-uri", "vscode-remote://ssh-remote+devbox/home/me/my%20proj/a.rs:12"]),
                "{editor:?}"
            );
        }
    }

    #[test]
    fn a_user_or_a_port_or_a_name_that_is_not_lower_case_goes_in_the_authority_as_the_hex_of_json() {
        let folder = |host: &str, port: Option<u16>, user: Option<&str>| launch_args(Editor::Cursor, &remote(host, port, user, "/srv", None));
        let uri = |hex: &str| args(&["--folder-uri", &format!("vscode-remote://ssh-remote+{hex}/srv")]);
        // {"hostName":"devbox","user":"me"}
        assert_eq!(folder("devbox", None, Some("me")), uri("7b22686f73744e616d65223a22646576626f78222c2275736572223a226d65227d"));
        // {"hostName":"devbox","user":"me","port":2222}
        assert_eq!(folder("devbox", Some(2222), Some("me")), uri("7b22686f73744e616d65223a22646576626f78222c2275736572223a226d65222c22706f7274223a323232327d"));
        // {"hostName":"devbox","port":2222}
        assert_eq!(folder("devbox", Some(2222), None), uri("7b22686f73744e616d65223a22646576626f78222c22706f7274223a323232327d"));
        // {"hostName":"Devbox"}: VS Code reads a plain authority in lower case, and a name of ssh's config may not be.
        assert_eq!(folder("Devbox", None, None), uri("7b22686f73744e616d65223a22446576626f78227d"));
        // {"hostName":"2001:db8::1"}: a colon in a plain authority is a port.
        assert_eq!(folder("2001:db8::1", None, None), uri("7b22686f73744e616d65223a22323030313a6462383a3a31227d"));
        // {"hostName":"dev box","user":"o\"q\\"}: quotes and backslashes are escaped in the JSON.
        assert_eq!(folder("dev box", None, Some("o\"q\\")), uri("7b22686f73744e616d65223a2264657620626f78222c2275736572223a226f5c22715c5c227d"));
    }

    // ---- what is installed -----------------------------------------------------------------------------------------------

    #[cfg(unix)]
    #[test]
    fn an_editor_is_found_by_the_launcher_in_its_app_or_on_the_path_and_they_come_in_the_order_cursor_vs_code_zed() {
        let root = scratch("detect");
        let apps = root.join("Applications");
        let bin = root.join("bin");
        let cursor = stand_in(&apps.join("Cursor.app/Contents/Resources/app/bin/cursor"), 0o755);
        let zed = stand_in(&bin.join("zed"), 0o755);
        let roots = Roots { apps: vec![apps.clone()], path: vec![bin.clone()], ..Roots::default() };
        assert_eq!(detect(&roots), vec![Found { editor: Editor::Cursor, launcher: cursor.clone() }, Found { editor: Editor::Zed, launcher: zed.clone() }]);
        let code = stand_in(&apps.join("Visual Studio Code.app/Contents/Resources/app/bin/code"), 0o755);
        let all = detect(&roots);
        // Mended: VS Code comes before Zed now (it was Cursor, Zed, VS Code).
        assert_eq!(all.iter().map(|found| found.editor).collect::<Vec<_>>(), vec![Editor::Cursor, Editor::VsCode, Editor::Zed]);
        assert_eq!(all[1].launcher, code);
        std::fs::remove_dir_all(&root).ok();
    }

    #[cfg(unix)]
    #[test]
    fn the_app_s_launcher_comes_before_the_one_on_the_path_and_the_first_folder_of_the_path_before_the_next() {
        let root = scratch("order");
        let apps = root.join("Applications");
        let app_zed = stand_in(&apps.join("Zed.app/Contents/MacOS/cli"), 0o755);
        let (one, two) = (root.join("one"), root.join("two"));
        stand_in(&one.join("zed"), 0o755);
        stand_in(&two.join("zed"), 0o755);
        stand_in(&two.join("code"), 0o755);
        let roots = Roots { apps: vec![apps], path: vec![one.clone(), two.clone()], ..Roots::default() };
        let all = detect(&roots);
        // Mended: VS Code comes before Zed now.
        assert_eq!(all, vec![Found { editor: Editor::VsCode, launcher: two.join("code") }, Found { editor: Editor::Zed, launcher: app_zed }]);
        let by_path = detect(&Roots { apps: vec![], path: vec![one.clone(), two], ..Roots::default() });
        let by_path: Vec<Found> = by_path.into_iter().filter(|found| found.editor == Editor::Zed).collect();
        assert_eq!(by_path[0], Found { editor: Editor::Zed, launcher: one.join("zed") });
        std::fs::remove_dir_all(&root).ok();
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_the_launcher_on_the_path_has_the_ending_that_programs_are_run_by() {
        let root = scratch("windows-ending");
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("code.cmd"), "@echo off\r\n").unwrap();
        std::fs::write(bin.join("zed.txt"), "text").unwrap();
        assert_eq!(detect(&Roots { apps: vec![], path: vec![bin.clone()], ..Roots::default() }), vec![Found { editor: Editor::VsCode, launcher: bin.join("code.cmd") }]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[cfg(unix)]
    #[test]
    fn cursor_s_code_launcher_serves_when_its_cursor_launcher_is_not_there() {
        let root = scratch("cursorcode");
        let apps = root.join("Applications");
        let code = stand_in(&apps.join("Cursor.app/Contents/Resources/app/bin/code"), 0o755);
        assert_eq!(detect(&Roots { apps: vec![apps], ..Roots::default() }), vec![Found { editor: Editor::Cursor, launcher: code }]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_run_and_a_folder_of_the_name_are_not_a_launcher_and_nothing_is_nothing() {
        let root = scratch("notrun");
        let bin = root.join("bin");
        stand_in(&bin.join("zed"), 0o644);
        std::fs::create_dir_all(bin.join("cursor")).unwrap();
        std::fs::create_dir_all(bin.join("code")).unwrap();
        assert_eq!(detect(&Roots { apps: vec![root.join("Applications")], path: vec![bin, root.join("not-there")], ..Roots::default() }), vec![]);
        assert_eq!(detect(&Roots::default()), vec![]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_system_roots_have_the_path_and_a_scripted_run_has_nothing_else() {
        let roots = Roots::system();
        // Only the folders named from the root are on the roots' path (`agents::path_dirs`, s7): the rest is no place to look for a program.
        let on_path = std::env::var_os("PATH").map(|path| crate::agents::path_dirs(&path)).unwrap_or_default();
        assert_eq!(roots.path, on_path);
        if cfg!(feature = "offscreen") {
            // The offscreen build is the one that scripts run on.
            assert!(roots.apps.is_empty() && roots.programs.is_empty(), "{:?} {:?}", roots.apps, roots.programs);
        } else {
            assert!(roots.apps.contains(&PathBuf::from("/Applications")), "{:?}", roots.apps);
        }
    }

    // ---- which one ---------------------------------------------------------------------------------------------------------

    #[test]
    fn the_chosen_editor_is_the_one_the_config_names_and_without_it_the_first_that_is_installed() {
        let first = |list: &[Editor]| have(list).remove(0);
        assert_eq!(choose(Which::Chosen, None, &have(&[Editor::Zed, Editor::VsCode])), Chosen::Is(first(&[Editor::Zed])));
        assert_eq!(choose(Which::Chosen, Some("vscode"), &have(&[Editor::Cursor, Editor::Zed, Editor::VsCode])), Chosen::Is(have(&[Editor::VsCode]).remove(0)));
        assert_eq!(choose(Which::Chosen, Some("Zed"), &have(&[Editor::Cursor, Editor::Zed])), Chosen::Is(have(&[Editor::Zed]).remove(0)));
        // Another word is not one of the three: it is as if none were named.
        assert_eq!(choose(Which::Chosen, Some("nvim"), &have(&[Editor::Zed])), Chosen::Is(first(&[Editor::Zed])));
        // Mended: named and not installed is Auto's now (`auto_tests`: the settings say so once), and not an error; it was `Absent`.
        assert_eq!(choose(Which::Chosen, Some("zed"), &have(&[Editor::Cursor])), Chosen::Is(first(&[Editor::Cursor])));
        assert_eq!(choose(Which::Chosen, None, &[]), Chosen::Nobody);
    }

    #[test]
    fn a_door_of_its_own_editor_is_that_editor_whatever_the_config_says() {
        assert_eq!(choose(Which::Is(Editor::Cursor), Some("zed"), &have(&[Editor::Cursor, Editor::Zed])), Chosen::Is(have(&[Editor::Cursor]).remove(0)));
        assert_eq!(choose(Which::Is(Editor::Cursor), None, &have(&[Editor::Zed])), Chosen::Absent(Editor::Cursor));
        assert_eq!(choose(Which::Is(Editor::VsCode), None, &[]), Chosen::Absent(Editor::VsCode));
    }

    #[test]
    fn the_preview_goes_through_the_doors_for_a_word_of_the_three_or_for_none_when_the_environment_names_none_and_one_is_installed() {
        let some = have(&[Editor::Zed]);
        assert!(wants_door(Some("zed"), false, &[]));
        assert!(wants_door(Some("Visual Studio Code"), true, &some));
        // An app or a program that the config names is left to what it did before the doors.
        assert!(!wants_door(Some("nvim"), false, &some));
        // Mended: Sublime Text is an editor of the table now; an app that is not one stays what it was.
        assert!(!wants_door(Some("CotEditor"), false, &some));
        assert!(wants_door(Some("Sublime Text"), false, &some));
        assert!(wants_door(None, false, &some));
        assert!(!wants_door(None, true, &some));
        assert!(!wants_door(None, false, &[]));
    }

    #[test]
    fn the_palette_lists_the_editors_that_are_installed_and_the_chosen_one_when_it_is_installed_or_named() {
        let some = have(&[Editor::Cursor, Editor::VsCode]);
        assert!(listed(Which::Is(Editor::Cursor), None, &some));
        assert!(!listed(Which::Is(Editor::Zed), None, &some));
        assert!(listed(Which::Is(Editor::VsCode), None, &some));
        // Whatever the config names does not list one that is not there.
        assert!(!listed(Which::Is(Editor::Zed), Some("zed"), &some));
        assert!(listed(Which::Chosen, None, &some));
        // Named and not installed: it is Auto's, and something is installed, so the row is there (it said that the editor was not found).
        assert!(listed(Which::Chosen, Some("zed"), &some));
        assert!(!listed(Which::Chosen, None, &[]));
    }

    // ---- what to start, or why not -------------------------------------------------------------------------------------

    #[test]
    fn a_folder_of_this_mac_is_planned_and_one_that_is_gone_is_said_to_be() {
        let dir = scratch("plan");
        let some = have(&[Editor::Zed]);
        let here = Place { path: dir.clone(), line: None, there: None, project: None };
        assert_eq!(
            plan(Which::Is(Editor::Zed), None, &some, &here),
            Ok(Launch { editor: Editor::Zed, program: PathBuf::from("/launch/zed"), args: vec![dir.clone().into_os_string()] })
        );
        let gone = Place { path: dir.join("gone"), line: None, there: None, project: None };
        assert_eq!(plan(Which::Is(Editor::Zed), None, &some, &gone), Err("That folder is not there any more".to_string()));
        let file = Place { path: dir.join("gone.rs"), line: Some(1), there: None, project: None };
        assert_eq!(plan(Which::Is(Editor::Zed), None, &some, &file), Err("That file is not there any more".to_string()));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_editor_that_is_not_there_and_no_editor_at_all_are_said_in_one_line() {
        let dir = scratch("plansay");
        let here = Place { path: dir.clone(), line: None, there: None, project: None };
        assert_eq!(plan(Which::Is(Editor::Zed), None, &have(&[Editor::Cursor]), &here), Err(absent(Editor::Zed)));
        // Mended: a named editor that is not installed is Auto's, so the plan is Cursor's (it was "VS Code was not found").
        let auto = plan(Which::Chosen, Some("vscode"), &have(&[Editor::Cursor]), &here).expect("Auto has Cursor");
        assert_eq!((auto.editor, auto.program), (Editor::Cursor, PathBuf::from("/launch/cursor")));
        assert_eq!(plan(Which::Chosen, None, &[], &here), Err(nobody()));
        assert!(absent(Editor::VsCode).starts_with("VS Code was not found. "), "the first half is the old line, the way on follows it");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_project_of_another_computer_builds_the_remote_form_from_its_entry_and_is_not_looked_for_on_this_mac() {
        let some = have(&[Editor::Zed, Editor::Cursor]);
        let there = |up: bool| Some(There { machine: machine("me@devbox", &["-p", "2222"]), up });
        let place = |up: bool, line: Option<u32>| Place { path: PathBuf::from("/home/me/proj/a b.rs"), line, there: there(up), project: None };
        // The path is on the other computer: nothing is asked of this one's disk.
        assert_eq!(
            plan(Which::Is(Editor::Zed), None, &some, &place(true, Some(5))),
            Ok(Launch { editor: Editor::Zed, program: PathBuf::from("/launch/zed"), args: args(&["ssh://me@devbox:2222/home/me/proj/a%20b.rs:5"]) })
        );
        let cursor = plan(Which::Is(Editor::Cursor), None, &some, &place(true, None)).unwrap();
        assert_eq!(cursor.program, PathBuf::from("/launch/cursor"));
        assert_eq!(cursor.args[0], OsString::from("--folder-uri"));
        assert_eq!(cursor.args.len(), 2);
        // A computer that is not connected is said with the way on after it (what to do next), as every first-hour "no" is.
        assert_eq!(
            plan(Which::Is(Editor::Zed), None, &some, &place(false, None)),
            Err("devbox is not connected. Try again when it is back; Settings, Computers says how it stands".to_string())
        );
    }

    #[test]
    fn going_to_a_project_of_another_computer_starts_the_remote_form_and_a_refusal_starts_nothing() {
        let some = have(&[Editor::Zed, Editor::VsCode]);
        let there = |up: bool| Some(There { machine: machine("me@devbox", &["-p", "2222"]), up });
        let place = |up: bool| Place { path: PathBuf::from("/home/me/my proj"), line: None, there: there(up), project: None };
        let (told, caught) = catching(|| go(Which::Is(Editor::VsCode), None, &some, &place(true)));
        assert_eq!(told, None);
        let hex = "7b22686f73744e616d65223a22646576626f78222c2275736572223a226d65222c22706f7274223a323232327d";
        assert_eq!(caught, vec![(PathBuf::from("/launch/vscode"), args(&["--folder-uri", &format!("vscode-remote://ssh-remote+{hex}/home/me/my%20proj")]))]);
        // Not connected, not installed, nobody: a line each, and no start.
        let (told, caught) = catching(|| go(Which::Is(Editor::VsCode), None, &some, &place(false)));
        assert_eq!((told.as_deref(), caught.len()), (Some(not_connected("devbox").as_str()), 0));
        let (told, caught) = catching(|| go(Which::Is(Editor::Cursor), None, &some, &place(true)));
        assert_eq!((told.as_deref(), caught.len()), (Some(absent(Editor::Cursor).as_str()), 0));
        let (told, caught) = catching(|| go(Which::Chosen, None, &[], &place(true)));
        assert_eq!((told.as_deref(), caught.len()), (Some(nobody().as_str()), 0));
    }

    #[test]
    fn going_to_a_file_of_this_mac_starts_the_editor_with_the_line_and_the_name_as_one_argument() {
        let dir = scratch("go");
        let file = dir.join("my file.rs");
        std::fs::write(&file, "fn main() {}\n").unwrap();
        let here = Place { path: file.clone(), line: Some(1), there: None, project: None };
        let (told, caught) = catching(|| go(Which::Chosen, Some("zed"), &have(&[Editor::Cursor, Editor::Zed]), &here));
        assert_eq!(told, None);
        assert_eq!(caught, vec![(PathBuf::from("/launch/zed"), vec![OsString::from(format!("{}:1", file.display()))])]);
        std::fs::remove_dir_all(&dir).ok();
    }

    // ---- the words the window says ------------------------------------------------------------------------------------

    #[test]
    fn the_lines_the_window_says_are_plain_and_name_the_editor_and_the_computer() {
        // Each says what happened and then the way on (build262: a no with no next step was a dead end; the facts of the first half are as they were).
        assert_eq!(absent(Editor::Zed), "Zed was not found. Install it, or choose another editor in Settings, Projects");
        assert_eq!(nobody(), "No editor was found: Cursor, Zed or VS Code. Install one of them, then try again");
        assert_eq!(
            failed(Editor::Cursor, &std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied")),
            "Cursor did not start: denied. Try opening it yourself, or choose another editor in Settings, Projects"
        );
        assert_eq!(not_connected("devbox"), "devbox is not connected. Try again when it is back; Settings, Computers says how it stands");
        assert_eq!(door_title(Editor::Zed, None), "Open in Zed");
        assert_eq!(door_title(Editor::VsCode, Some("devbox")), "Open in VS Code on devbox");
        assert_eq!(door_hint(Editor::Zed, None), "Opens it in Zed on this Mac");
        assert_eq!(door_hint(Editor::Cursor, Some("devbox")), "Cursor reaches devbox over ssh and opens it there");
    }

    #[test]
    fn the_line_of_the_settings_for_another_computer_is_one_sentence_that_names_ssh() {
        assert!(REMOTE_LINE.contains("another computer") && REMOTE_LINE.contains("ssh"), "{REMOTE_LINE}");
        assert!(REMOTE_LINE.ends_with('.') && !REMOTE_LINE.trim_end_matches('.').contains(". "), "{REMOTE_LINE}");
    }

    // ---- the one thing that starts a program ---------------------------------------------------------------------------

    #[test]
    fn a_start_in_a_test_is_caught_with_its_program_and_arguments_and_no_process_is_made() {
        let (result, caught) = catching(|| start(Path::new("/launch/zed"), &args(&["/tmp/x y:3"])));
        assert!(result.is_ok());
        assert_eq!(caught, vec![(PathBuf::from("/launch/zed"), args(&["/tmp/x y:3"]))]);
    }

    #[test]
    #[should_panic(expected = "a test started a real editor")]
    fn a_test_that_does_not_catch_cannot_start_a_program() {
        let _ = start(Path::new("/launch/zed"), &[]);
    }

    #[test]
    fn a_program_that_is_not_there_is_an_error_to_say_and_not_a_silence_or_a_wait() {
        let error = spawn(Path::new("/cursio-no-such-editor/zed"), &args(&["/tmp"])).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(failed(Editor::Zed, &error).starts_with("Zed did not start: "), "{}", failed(Editor::Zed, &error));
    }
}

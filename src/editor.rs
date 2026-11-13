//! Open the project's folder, or a file at a line, in the editor the person works in: Cursor, Zed or VS Code, on this
//! Mac or on another computer that Cursio reaches over ssh.
//!
//! Everything here is a function of its arguments: what is installed is read from the folders it is given (`Roots`),
//! what to run is a list of arguments (`launch_args`: no shell is ever asked, so a space, a quote or a letter that is not
//! ASCII is only part of one argument), and the one thing that starts a program is `start`, which a test replaces
//! (`catching`) so that no test can start a real editor. The window side (`workspace/editor_door.rs`) only gathers where
//! the thing is and says what this module returns.

use crate::config::MachineConfig;
use crate::os_fs::OsStrExt as _;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The editors a folder or a file can be opened in, in the order the first one that is installed is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Editor {
    Cursor,
    Zed,
    VsCode,
}

impl Editor {
    pub const ALL: [Editor; 3] = [Editor::Cursor, Editor::Zed, Editor::VsCode];

    /// What the window calls it.
    pub fn name(self) -> &'static str {
        match self {
            Editor::Cursor => "Cursor",
            Editor::Zed => "Zed",
            Editor::VsCode => "VS Code",
        }
    }

    /// The word of the config (`editor = "vscode"`).
    pub fn word(self) -> &'static str {
        match self {
            Editor::Cursor => "cursor",
            Editor::Zed => "zed",
            Editor::VsCode => "vscode",
        }
    }

    /// The editor a word names: the config's own words, and the names an app goes by.
    pub fn from_word(word: &str) -> Option<Editor> {
        match word.trim().to_ascii_lowercase().as_str() {
            "cursor" => Some(Editor::Cursor),
            "zed" => Some(Editor::Zed),
            "vscode" | "vs code" | "vs-code" | "code" | "visual studio code" => Some(Editor::VsCode),
            _ => None,
        }
    }

    /// Where its app keeps the program that starts it, below a folder that holds apps. Cursor ships `cursor` and `code`
    /// side by side; the Zed app's is its `cli`.
    fn in_app(self) -> &'static [&'static str] {
        match self {
            Editor::Cursor => &["Cursor.app/Contents/Resources/app/bin/cursor", "Cursor.app/Contents/Resources/app/bin/code"],
            Editor::Zed => &["Zed.app/Contents/MacOS/cli"],
            Editor::VsCode => &["Visual Studio Code.app/Contents/Resources/app/bin/code"],
        }
    }

    /// What its command is called on the `PATH`.
    fn on_path(self) -> &'static str {
        match self {
            Editor::Cursor => "cursor",
            Editor::Zed => "zed",
            Editor::VsCode => "code",
        }
    }
}

/// The folders an editor is looked for in: those that hold apps (`/Applications`), and those on the `PATH`.
#[derive(Clone, Debug, Default)]
pub struct Roots {
    pub apps: Vec<PathBuf>,
    pub path: Vec<PathBuf>,
}

impl Roots {
    /// Where this computer keeps them. A scripted run (the offscreen build) looks only at its own `PATH`: what it finds is
    /// what the script put there, and an editor of the Mac that runs it is never started by it.
    pub fn system() -> Roots {
        let path = std::env::var_os("PATH").map(|path| crate::agents::path_dirs(&path)).unwrap_or_default();
        #[cfg(feature = "offscreen")]
        let apps = Vec::new();
        #[cfg(not(feature = "offscreen"))]
        let apps = {
            let mut apps = vec![PathBuf::from("/Applications")];
            if let Some(home) = crate::os_paths::home_var() {
                apps.push(PathBuf::from(home).join("Applications"));
            }
            apps
        };
        Roots { apps, path }
    }
}

/// An editor that is installed, and the program that starts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub editor: Editor,
    pub launcher: PathBuf,
}

/// The editors that are installed, in the order of `Editor::ALL`; the app's own launcher before the one on the `PATH`.
pub fn detect(roots: &Roots) -> Vec<Found> {
    Editor::ALL
        .iter()
        .filter_map(|&editor| {
            let in_apps = roots.apps.iter().flat_map(|apps| editor.in_app().iter().map(move |inside| apps.join(inside)));
            // A folder of the `PATH` that is not absolute is the folder the window happens to be in: nothing is run from there.
            // Its command has the ending that the system runs programs by (`code.cmd` on Windows, where `code` alone is none).
            let on_path = roots.path.iter().filter(|dir| dir.is_absolute()).flat_map(|dir| crate::os_exec::program_names(editor.on_path()).into_iter().map(move |file| dir.join(file)));
            in_apps.chain(on_path).find(|launcher| runs(launcher)).map(|launcher| Found { editor, launcher })
        })
        .collect()
}

/// The editors this computer has.
pub fn found() -> Vec<Found> {
    detect(&Roots::system())
}

/// A file that can be run: a folder of the name is not one, nor a file that nobody may run (`os_fs::is_executable`: the exec bit, or on
/// Windows the extension of a program).
fn runs(path: &Path) -> bool {
    crate::os_fs::is_executable(path)
}

/// What is to be opened, and where it is. A line says it is a file; none says it is a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// On this Mac.
    Local { path: PathBuf, line: Option<u32> },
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

/// The arguments that make `editor` open `target`. The first is never a bare word: Cursor's launcher takes `agent` and
/// `editor` there as words of its own, so a path that is not absolute begins with `./`.
pub fn launch_args(editor: Editor, target: &Target) -> Vec<OsString> {
    match target {
        Target::Local { path, line } => {
            let path = guarded(path);
            match (editor, line) {
                (_, None) => vec![path],
                (Editor::Zed, Some(line)) => vec![with_line(path, *line)],
                (Editor::Cursor | Editor::VsCode, Some(line)) => vec!["--goto".into(), with_line(path, *line)],
            }
        }
        Target::Remote { host, port, user, path, line } => match editor {
            Editor::Zed => {
                let host = if host.contains(':') { format!("[{host}]") } else { encode(host.as_bytes(), false) };
                let user = user.as_ref().map(|user| format!("{}@", encode(user.as_bytes(), false))).unwrap_or_default();
                let port = port.map(|port| format!(":{port}")).unwrap_or_default();
                let line = line.map(|line| format!(":{line}")).unwrap_or_default();
                vec![format!("ssh://{user}{host}{port}{}{line}", url_path(path)).into()]
            }
            Editor::Cursor | Editor::VsCode => {
                let uri = format!("vscode-remote://ssh-remote+{}{}", vscode_authority(host, user.as_deref(), *port), url_path(path));
                match line {
                    None => vec!["--folder-uri".into(), uri.into()],
                    Some(line) => vec!["--goto".into(), "--file-uri".into(), format!("{uri}:{line}").into()],
                }
            }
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
    /// Named (by the config, or by the door) and not installed.
    Absent(Editor),
    /// None is named and none is installed.
    Nobody,
}

/// The editor a door means: the one it names, or that the config names (a word that is not one of the three names
/// none), or else the first that is installed. One that is named and not installed is not swapped for another.
pub fn choose(which: Which, word: Option<&str>, found: &[Found]) -> Chosen {
    let named = match which {
        Which::Is(editor) => Some(editor),
        Which::Chosen => word.and_then(Editor::from_word),
    };
    match named {
        Some(editor) => found.iter().find(|have| have.editor == editor).map_or(Chosen::Absent(editor), |have| Chosen::Is(have.clone())),
        None => found.first().map_or(Chosen::Nobody, |have| Chosen::Is(have.clone())),
    }
}

/// Whether the preview's button goes through the doors here: the config names one of the three; or names nothing, the
/// environment (`$VISUAL`, `$EDITOR`) names nothing either, and one is installed. Another word (an app, a terminal program)
/// keeps what that word did before the doors.
pub fn wants_door(word: Option<&str>, env_names_one: bool, found: &[Found]) -> bool {
    match word.map(str::trim).filter(|word| !word.is_empty()) {
        Some(word) => Editor::from_word(word).is_some(),
        None => !env_names_one && !found.is_empty(),
    }
}

/// Whether the palette lists a command of `which`: an installed editor's own; the chosen one's when it is installed, or is
/// named and says why it cannot be started.
pub fn listed(which: Which, word: Option<&str>, found: &[Found]) -> bool {
    match choose(which, word, found) {
        Chosen::Is(_) => true,
        Chosen::Absent(_) => which == Which::Chosen,
        Chosen::Nobody => false,
    }
}

/// Where the thing to open is, as the window knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub path: PathBuf,
    pub line: Option<u32>,
    /// The computer it is on, when that is not this one.
    pub there: Option<There>,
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

/// What to start for `place`, or the one plain line that says why nothing can be. A path of this Mac must be there; a path
/// of another computer is not looked for here, and the computer must be connected.
pub fn plan(which: Which, word: Option<&str>, found: &[Found], place: &Place) -> Result<Launch, String> {
    let have = match choose(which, word, found) {
        Chosen::Is(have) => have,
        Chosen::Absent(editor) => return Err(absent(editor)),
        Chosen::Nobody => return Err(nobody()),
    };
    let target = match &place.there {
        Some(there) if !there.up => return Err(not_connected(&there.machine.name)),
        Some(there) => Target::remote(&there.machine, place.path.clone(), place.line),
        None if !place.path.exists() => {
            return Err(format!("That {} is not there any more", if place.line.is_some() { "file" } else { "folder" }));
        }
        None => Target::Local { path: place.path.clone(), line: place.line },
    };
    Ok(Launch { editor: have.editor, program: have.launcher, args: launch_args(have.editor, &target) })
}

/// Plans `place` and starts what is planned. The line to say when that cannot be done, and nothing when it is.
pub fn go(which: Which, word: Option<&str>, found: &[Found], place: &Place) -> Option<String> {
    match plan(which, word, found, place) {
        Ok(launch) => start(&launch.program, &launch.args).err().map(|error| failed(launch.editor, &error)),
        Err(said) => Some(said),
    }
}

/// The editor that was asked for is not installed: it says so and what a person does, which is to install it or to choose one that is here (the
/// Editor row of the Projects page lists the ones that are).
pub fn absent(editor: Editor) -> String {
    crate::io_words::with_next(&format!("{} was not found", editor.name()), "Install it, or choose another editor in Settings, Projects")
}

/// None of the three is installed: the line names them and says that one of them is the way on. `Open scrollback in editor` is greyed with the same words.
pub fn nobody() -> String {
    crate::io_words::with_next("No editor was found: Cursor, Zed or VS Code", "Install one of them, then try again")
}

/// The editor was found and did not start: why, and that it can be tried by hand or another can be chosen.
pub fn failed(editor: Editor, error: &std::io::Error) -> String {
    let said = format!("{} did not start: {}", editor.name(), crate::io_words::why(error));
    crate::io_words::with_next(&said, "Try opening it yourself, or choose another editor in Settings, Projects")
}

/// A project of another computer is asked for while the window is not connected to that computer.
pub fn not_connected(machine: &str) -> String {
    crate::io_words::with_next(&format!("{machine} is not connected"), "Try again when it is back; Settings, Computers says how it stands")
}

/// What a door is called: "Open in Zed", and "Open in Zed on devbox" for a project of another computer.
pub fn door_title(editor: Editor, machine: Option<&str>) -> String {
    match machine {
        Some(machine) => format!("Open in {} on {machine}", editor.name()),
        None => format!("Open in {}", editor.name()),
    }
}

/// The line under it.
pub fn door_hint(editor: Editor, machine: Option<&str>) -> String {
    match machine {
        Some(machine) => format!("{} reaches {machine} over ssh and opens it there", editor.name()),
        None => format!("Opens it in {} on this Mac", editor.name()),
    }
}

/// What the settings say about a project of another computer, in one sentence.
pub const REMOTE_LINE: &str =
    "A project on another computer is opened over ssh: Zed connects to it by itself, Cursor and VS Code through their Remote - SSH extension.";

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
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    fn local(path: &str, line: Option<u32>) -> Target {
        Target::Local { path: PathBuf::from(path), line }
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
    fn the_three_have_a_name_for_the_window_and_a_word_for_the_config_that_names_them_back() {
        assert_eq!(Editor::ALL.map(Editor::name), ["Cursor", "Zed", "VS Code"]);
        assert_eq!(Editor::ALL.map(Editor::word), ["cursor", "zed", "vscode"]);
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
        for word in ["", "nvim", "Sublime Text", "zed preview", "cursor-agent"] {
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
    fn a_folder_of_this_mac_is_the_path_alone_for_all_three() {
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
    fn an_editor_is_found_by_the_launcher_in_its_app_or_on_the_path_and_they_come_in_the_order_cursor_zed_vs_code() {
        let root = scratch("detect");
        let apps = root.join("Applications");
        let bin = root.join("bin");
        let cursor = stand_in(&apps.join("Cursor.app/Contents/Resources/app/bin/cursor"), 0o755);
        let zed = stand_in(&bin.join("zed"), 0o755);
        let roots = Roots { apps: vec![apps.clone()], path: vec![bin.clone()] };
        assert_eq!(detect(&roots), vec![Found { editor: Editor::Cursor, launcher: cursor.clone() }, Found { editor: Editor::Zed, launcher: zed.clone() }]);
        let code = stand_in(&apps.join("Visual Studio Code.app/Contents/Resources/app/bin/code"), 0o755);
        let all = detect(&roots);
        assert_eq!(all.iter().map(|found| found.editor).collect::<Vec<_>>(), vec![Editor::Cursor, Editor::Zed, Editor::VsCode]);
        assert_eq!(all[2].launcher, code);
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
        let roots = Roots { apps: vec![apps], path: vec![one.clone(), two.clone()] };
        let all = detect(&roots);
        assert_eq!(all, vec![Found { editor: Editor::Zed, launcher: app_zed }, Found { editor: Editor::VsCode, launcher: two.join("code") }]);
        let by_path = detect(&Roots { apps: vec![], path: vec![one.clone(), two] });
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
        assert_eq!(detect(&Roots { apps: vec![], path: vec![bin.clone()] }), vec![Found { editor: Editor::VsCode, launcher: bin.join("code.cmd") }]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[cfg(unix)]
    #[test]
    fn cursor_s_code_launcher_serves_when_its_cursor_launcher_is_not_there() {
        let root = scratch("cursorcode");
        let apps = root.join("Applications");
        let code = stand_in(&apps.join("Cursor.app/Contents/Resources/app/bin/code"), 0o755);
        assert_eq!(detect(&Roots { apps: vec![apps], path: vec![] }), vec![Found { editor: Editor::Cursor, launcher: code }]);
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
        assert_eq!(detect(&Roots { apps: vec![root.join("Applications")], path: vec![bin, root.join("not-there")] }), vec![]);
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
            assert!(roots.apps.is_empty(), "{:?}", roots.apps);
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
        // Named and not installed is said, and is not another editor taken in its place.
        assert_eq!(choose(Which::Chosen, Some("zed"), &have(&[Editor::Cursor])), Chosen::Absent(Editor::Zed));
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
        assert!(!wants_door(Some("Sublime Text"), false, &some));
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
        // Named and not installed: the row is there to say so.
        assert!(listed(Which::Chosen, Some("zed"), &some));
        assert!(!listed(Which::Chosen, None, &[]));
    }

    // ---- what to start, or why not -------------------------------------------------------------------------------------

    #[test]
    fn a_folder_of_this_mac_is_planned_and_one_that_is_gone_is_said_to_be() {
        let dir = scratch("plan");
        let some = have(&[Editor::Zed]);
        let here = Place { path: dir.clone(), line: None, there: None };
        assert_eq!(
            plan(Which::Is(Editor::Zed), None, &some, &here),
            Ok(Launch { editor: Editor::Zed, program: PathBuf::from("/launch/zed"), args: vec![dir.clone().into_os_string()] })
        );
        let gone = Place { path: dir.join("gone"), line: None, there: None };
        assert_eq!(plan(Which::Is(Editor::Zed), None, &some, &gone), Err("That folder is not there any more".to_string()));
        let file = Place { path: dir.join("gone.rs"), line: Some(1), there: None };
        assert_eq!(plan(Which::Is(Editor::Zed), None, &some, &file), Err("That file is not there any more".to_string()));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_editor_that_is_not_there_and_no_editor_at_all_are_said_in_one_line() {
        let dir = scratch("plansay");
        let here = Place { path: dir.clone(), line: None, there: None };
        assert_eq!(plan(Which::Is(Editor::Zed), None, &have(&[Editor::Cursor]), &here), Err(absent(Editor::Zed)));
        assert_eq!(plan(Which::Chosen, Some("vscode"), &have(&[Editor::Cursor]), &here), Err(absent(Editor::VsCode)));
        assert_eq!(plan(Which::Chosen, None, &[], &here), Err(nobody()));
        assert!(absent(Editor::VsCode).starts_with("VS Code was not found. "), "the first half is the old line, the way on follows it");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_project_of_another_computer_builds_the_remote_form_from_its_entry_and_is_not_looked_for_on_this_mac() {
        let some = have(&[Editor::Zed, Editor::Cursor]);
        let there = |up: bool| Some(There { machine: machine("me@devbox", &["-p", "2222"]), up });
        let place = |up: bool, line: Option<u32>| Place { path: PathBuf::from("/home/me/proj/a b.rs"), line, there: there(up) };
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
        let place = |up: bool| Place { path: PathBuf::from("/home/me/my proj"), line: None, there: there(up) };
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
        let here = Place { path: file.clone(), line: Some(1), there: None };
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

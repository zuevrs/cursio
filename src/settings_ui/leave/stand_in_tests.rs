//! Tests only: what the two sheets that take Cursio out run on when a test opens one. Nothing here reaches beyond the folder the test made: the disk of the steps looks at a home of the
//! test's own and nowhere else, the session server, the login item and the lists of the agents are answered from memory and what they were asked is recorded, and the app is never moved,
//! only said to be. So no test ends a real server, switches a real login item off, moves a real app or edits a real agent's file.

use super::*;
use crate::command_link::{Disk, Entry, Gathered, RealDisk};
use crate::mcp_setup::Line;
use std::collections::BTreeSet;
use std::sync::Mutex;

/// Every path under `root`, what it is, and what a file says (the home of the test written as `HOME`, for two homes to be compared).
pub(in crate::settings_ui) fn tree(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let shown = path.strip_prefix(root).unwrap_or(&path).display().to_string();
            match std::fs::symlink_metadata(&path) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    let to = std::fs::read_link(&path).map(|to| to.display().to_string().replace(&root.display().to_string(), "HOME")).unwrap_or_default();
                    out.push(format!("link {shown} -> {to}"));
                }
                Ok(meta) if meta.is_dir() => {
                    out.push(format!("folder {shown}"));
                    walk(&path, root, out);
                }
                Ok(_) => {
                    let text = std::fs::read_to_string(&path).unwrap_or_default().replace(&root.display().to_string(), "HOME");
                    out.push(format!("file {shown}: {text}"));
                }
                Err(_) => out.push(format!("gone {shown}")),
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// What the stand-ins were asked, in the order it came.
#[derive(Clone, Default)]
pub(in crate::settings_ui) struct Record(Arc<Mutex<Vec<String>>>);

impl Record {
    pub(in crate::settings_ui) fn note(&self, line: impl Into<String>) {
        self.0.lock().unwrap().push(line.into());
    }

    pub(in crate::settings_ui) fn lines(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }

    /// The lines that begin with this word, each without it.
    pub(in crate::settings_ui) fn of(&self, word: &str) -> Vec<String> {
        self.lines().into_iter().filter_map(|line| line.strip_prefix(word).map(|rest| rest.trim().to_string())).collect()
    }
}

/// What the lists of the agents and Claude Code's settings hold, and what a take-out of them is to say.
#[derive(Default)]
pub(in crate::settings_ui) struct ToolsState {
    /// The agents whose list has Cursio's tools on it.
    pub listed: BTreeSet<VendorId>,
    /// The agents whose list cannot be edited: the take-out says so and leaves the tools on it.
    pub refuse: BTreeSet<VendorId>,
    /// Whether Claude Code's status line is Cursio's.
    pub status_line: bool,
    /// Whether Claude Code's settings cannot be edited.
    pub status_refused: bool,
}

struct StandTools {
    state: Arc<Mutex<ToolsState>>,
    record: Record,
}

impl Tools for StandTools {
    fn on_list(&self, agent: crate::mcp_setup::Agent) -> bool {
        self.state.lock().unwrap().listed.contains(&agent.id())
    }

    fn take_off(&self, agent: crate::mcp_setup::Agent) -> Vec<Line> {
        self.record.note(format!("tools off {}", agent.id().spec().key));
        let mut state = self.state.lock().unwrap();
        if state.refuse.contains(&agent.id()) {
            return vec![Line::failed(format!("{}: its list cannot be edited", agent.title()))];
        }
        state.listed.remove(&agent.id());
        vec![Line { text: format!("{}: Cursio's tools are off its list", agent.title()), bad: false }]
    }

    fn status_line_is_ours(&self) -> bool {
        self.state.lock().unwrap().status_line
    }

    fn status_line_back(&self) -> (Vec<String>, Option<String>) {
        self.record.note("status line back");
        let mut state = self.state.lock().unwrap();
        if state.status_refused {
            return (Vec::new(), Some("its settings cannot be edited".to_string()));
        }
        state.status_line = false;
        (vec!["Claude Code has its own status line again".to_string()], None)
    }
}

/// How the session server and the login item stand, and what a test of the Mac's sheet is told of them.
pub(in crate::settings_ui) struct Machinery {
    pub server: uninstall::Server,
    pub login: uninstall::Login,
}

/// The part of the steps that is not about the agents: answered from memory, and recorded.
struct Rest {
    machinery: Arc<Mutex<Machinery>>,
    record: Record,
}

impl Outside for Rest {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        self.record.note("zsh asked");
        Vec::new()
    }

    fn verb(&self, words: &[String]) -> i32 {
        // The steps about the agents are done by the window itself; a verb that reaches here is a step that was run as the command line runs it, which no sheet does.
        self.record.note(format!("verb {}", words.join(" ")));
        2
    }

    fn server(&self) -> uninstall::Server {
        self.machinery.lock().unwrap().server.clone()
    }

    fn end_server(&self) -> Result<(), String> {
        self.record.note("end server");
        self.machinery.lock().unwrap().server = uninstall::Server::NotRunning;
        Ok(())
    }

    fn in_a_pane(&self) -> bool {
        false
    }

    fn login_item(&self) -> uninstall::Login {
        self.machinery.lock().unwrap().login
    }

    fn login_item_off(&self) -> Result<uninstall::Login, String> {
        self.record.note("login item off");
        self.machinery.lock().unwrap().login = uninstall::Login::Off;
        Ok(uninstall::Login::Off)
    }
}

/// A disk that is the real one for the folders of the test's home and has nothing else: the step of the link looks in four places, and two of them are the machine's.
struct Inside(PathBuf);

impl Inside {
    fn inside(&self, path: &Path) -> bool {
        path.starts_with(&self.0)
    }
}

impl Disk for Inside {
    fn entry(&self, dir: &Path) -> Entry {
        if self.inside(dir) { RealDisk.entry(dir) } else { Entry::Nothing }
    }

    fn writable(&self, dir: &Path) -> bool {
        self.inside(dir) && RealDisk.writable(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> std::io::Result<()> {
        if self.inside(at) { RealDisk.link(to, at) } else { Err(std::io::ErrorKind::PermissionDenied.into()) }
    }

    fn unlink(&self, at: &Path) -> std::io::Result<()> {
        if self.inside(at) { RealDisk.unlink(at) } else { Err(std::io::ErrorKind::PermissionDenied.into()) }
    }

    fn make_dir(&self, dir: &Path) -> std::io::Result<()> {
        if self.inside(dir) { RealDisk.make_dir(dir) } else { Err(std::io::ErrorKind::PermissionDenied.into()) }
    }

    fn mine(&self, dir: &Path) -> bool {
        self.inside(dir) && RealDisk.mine(dir)
    }
}

/// The machine of a test: a home that is the test's own, the app in its `Applications`, and everything beyond them answered from memory.
pub(in crate::settings_ui) struct Stand {
    pub home: PathBuf,
    pub app: Option<PathBuf>,
    pub record: Record,
    pub tools: Arc<Mutex<ToolsState>>,
    pub machinery: Arc<Mutex<Machinery>>,
    /// Why the move to the Trash is to fail, if it is.
    pub trash_fails: Option<&'static str>,
    /// How this copy came, as the sheet of a PC reads it (`uninstall::pc::leaving`): a test says it, and nothing is read from the folder that the test program runs from.
    pub install: uninstall::pc::Leaving,
    /// Why the start of the uninstaller, or of the helper that moves the folder to the Recycle Bin, is to fail, if it is.
    pub start_fails: Option<&'static str>,
}

impl Stand {
    /// A stand-in whose app is `home/Applications/Cursio.app`, a folder that is made (the app stays on this Mac, and its row says how much it holds).
    pub(in crate::settings_ui) fn new(home: &Path) -> Stand {
        let app = home.join("Applications").join("Cursio.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        // The folder that Cursio keeps its data in is there before a sheet opens, as it is on a Mac that has run Cursio: reading what stays (`host`) makes nothing.
        std::fs::create_dir_all(home.join("data")).unwrap();
        Stand {
            home: home.to_path_buf(),
            app: Some(app),
            record: Record::default(),
            tools: Arc::default(),
            machinery: Arc::new(Mutex::new(Machinery { server: uninstall::Server::Running { panes: 3 }, login: uninstall::Login::On })),
            trash_fails: None,
            install: uninstall::pc::Leaving::Nothing,
            start_fails: None,
        }
    }

    fn started(&self, note: String) -> Result<(), String> {
        self.record.note(note);
        match self.start_fails {
            Some(why) => Err(why.to_string()),
            None => Ok(()),
        }
    }
}

impl Machine for Stand {
    fn outside(&self, places: Places) -> Box<dyn Outside> {
        let tools = StandTools { state: self.tools.clone(), record: self.record.clone() };
        let rest = Rest { machinery: self.machinery.clone(), record: self.record.clone() };
        Box::new(WindowOutside::new(places, Box::new(tools), Box::new(rest)))
    }

    fn host(&self) -> Host {
        std::fs::create_dir_all(self.home.join("data")).unwrap();
        // A live command link is removable only when it belongs to this copy of the app.
        let exe = self.app.as_ref().map(|app| app.join("Contents/MacOS/cursio")).filter(|path| path.is_file());
        let mut gathered = Gathered::from_process(Some(self.home.clone()), exe);
        gathered.path = Some(Vec::new());
        Host {
            gathered,
            disk: Box::new(Inside(self.home.clone())),
            data: self.home.join("data"),
            settings: self.home.join(".config").join("cursio"),
            pane_bin: Some(self.home.join(".cursio").join("bin")),
            pictures: Some(self.home.join("pictures")),
            app: self.app.clone(),
        }
    }

    fn trash(&self, app: &Path) -> Result<(), String> {
        self.record.note(format!("trash {}", app.display()));
        match self.trash_fails {
            Some(why) => Err(why.to_string()),
            None => Ok(()),
        }
    }

    fn show(&self, path: &Path) {
        self.record.note(format!("show {}", path.display()));
    }

    fn install(&self) -> uninstall::pc::Leaving {
        self.install.clone()
    }

    fn start_uninstaller(&self, uninstaller: &Path) -> Result<(), String> {
        self.started(format!("uninstaller {}", uninstaller.display()))
    }

    fn recycle_after_quit(&self, folder: &Path) -> Result<(), String> {
        self.started(format!("recycle {}", folder.display()))
    }
}

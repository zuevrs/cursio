//! A home folder that a test makes for itself, with a project folder in it, so that no test reads the files of the person who runs it.
//! A made home is also the home that every sheet read on this thread finds (`Places::here`) until it is dropped; with none made, a sheet
//! read in a test finds a home that is not there. A test window runs on one thread, so the home is per thread, and a test that makes
//! two homes at once gets the later one.

use super::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};

thread_local! {
    static HOME: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// A person who does not exist, and the folder of a project of theirs; both are removed when this is dropped.
pub(crate) struct TestHome {
    dir: PathBuf,
}

impl TestHome {
    pub(crate) fn new(name: &str) -> TestHome {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("cursio-agent-sheet-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("project")).unwrap();
        // The folder is named by its real path: a link in the path of a temporary folder would make a label of `~` and a path disagree.
        let dir = crate::os_fs::canonical(&dir).unwrap();
        HOME.with(|home| *home.borrow_mut() = Some(dir.clone()));
        TestHome { dir }
    }

    pub(crate) fn home(&self) -> &Path {
        &self.dir
    }

    /// A place in the home, written with `/` and spelled with the separator of the system, as the program that makes it spells it.
    pub(crate) fn path(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.dir.clone(), |place, part| place.join(part))
    }

    /// The folder that a Thread or a pane of the test works in.
    pub(crate) fn project(&self) -> PathBuf {
        self.dir.join("project")
    }

    /// A file of the home, with the folders above it made.
    pub(crate) fn write(&self, rel: &str, text: &str) -> PathBuf {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    pub(crate) fn json(&self, rel: &str, value: &Value) -> PathBuf {
        self.write(rel, &serde_json::to_string_pretty(value).unwrap())
    }

    pub(crate) fn facts(&self, vendor: VendorId) -> Facts {
        Facts::read_in(vendor, &Places::under(vendor, &self.dir), &self.project()).expect("the agent has a sheet")
    }
}

/// A long time ago: a file that is written again has the time of the writing, and no other, so a rewrite of the same bytes shows.
fn long_ago() -> std::time::SystemTime {
    std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000)
}

fn collect(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        into.push(path.clone());
        if path.is_dir() {
            collect(&path, into);
        }
    }
}

impl TestHome {
    /// Every file of every agent that the sheets read, as a person who uses all seven has them, each with the time of long ago. The
    /// secrets that a real file of each holds are fakes (no sheet shows one of them).
    pub(crate) fn of_all_seven(name: &str) -> TestHome {
        let home = TestHome::new(name);
        home.write(".claude/settings.json", "{\n  // the mode a new Thread starts in\n  \"permissions\": { \"defaultMode\": \"plan\", \"allow\": [\"Bash(ls:*)\"] },\n  \"env\": { \"TOKEN\": \"FAKE-SECRET-VALUE-0001\" },\n  \"model\": \"opus\"\n}\n");
        home.write(".claude.json", "{\"mcpServers\": {\"files\": {\"command\": \"npx\", \"args\": [\"-y\", \"@modelcontextprotocol/server-filesystem\"]}}}");
        home.write("project/CLAUDE.md", "Use tabs.\n");
        home.write(".codex/config.toml", "model = \"gpt-5\"\napproval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\"\n\n[mcp_servers.cursio]\ncommand = \"/opt/cursio\"\nargs = [\"mcp\"]\n");
        home.write("project/AGENTS.md", "Run the tests.\n");
        home.write(".cursor/cli-config.json", "{\"approvalMode\": \"allowlist\", \"editor\": {\"vimMode\": true}, \"authInfo\": {\"email\": \"a@example.com\", \"token\": \"FAKE-SECRET-VALUE-0002\"}}");
        home.write(".cursor/mcp.json", "{\"mcpServers\": {\"docs\": {\"url\": \"https://docs.example.com/mcp\"}}}");
        home.write("project/.cursor/rules/style.mdc", "---\nalwaysApply: true\n---\nShort lines.\n");
        home.write(".config/opencode/opencode.json", "{\"model\": \"anthropic/claude-sonnet\", \"small_model\": \"anthropic/claude-haiku\", \"share\": \"manual\"}");
        home.write(".pi/agent/settings.json", "{\"defaultThinkingLevel\": \"high\", \"theme\": \"dark\", \"defaultModel\": \"gpt-5\"}");
        home.write(".gemini/settings.json", "{\"ui\": {\"theme\": \"Default\"}}");
        home.write("project/GEMINI.md", "Be brief.\n");
        home.write(".dsh/sessions/one.json", "{}");
        let mut paths = Vec::new();
        collect(&home.dir, &mut paths);
        for path in paths {
            crate::os_fs::set_modified(&path, long_ago()).unwrap();
        }
        home
    }

    /// Everything under the home: each file and folder by its path under it, with what it is, how long it is, a hash of its bytes and the
    /// time it was last changed. A byte written, a file made or taken away, a folder made, and a file written again show.
    pub(crate) fn snapshot(&self) -> std::collections::BTreeMap<String, String> {
        use std::hash::{Hash, Hasher};
        let mut paths = Vec::new();
        collect(&self.dir, &mut paths);
        let mut seen = std::collections::BTreeMap::new();
        for path in paths {
            let meta = std::fs::symlink_metadata(&path).unwrap();
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            if meta.is_file() {
                std::fs::read(&path).unwrap().hash(&mut hasher);
            }
            let kind = if meta.is_dir() { "folder" } else { "file" };
            let changed = meta.modified().unwrap().duration_since(std::time::SystemTime::UNIX_EPOCH).unwrap().as_nanos();
            let key = path.strip_prefix(&self.dir).unwrap().to_string_lossy().into_owned();
            seen.insert(key, format!("{kind} {} bytes, hash {:x}, changed {changed}", meta.len(), hasher.finish()));
        }
        seen
    }
}

impl Drop for TestHome {
    fn drop(&mut self) {
        HOME.with(|home| *home.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Where the files of `vendor` are in a test: in the home that this thread made, or in one that is not there.
pub(super) fn places(vendor: VendorId) -> Places {
    let home = HOME.with(|home| home.borrow().clone()).unwrap_or_else(|| PathBuf::from("/nonexistent-home-of-a-test"));
    Places::under(vendor, &home)
}

//! What an agent has already, so that a person can pick what to adopt into the library.
//!
//! This only reads: it lists the skills in an agent's folder, the commands it keeps as prompts, and the servers in
//! its list, in the folders it is given (a throwaway home in a test, the person's own for `cursio library import`).
//! Nothing is written to the agent's folder, and nothing is adopted until a pick says so. A server's `env` and
//! `headers` come along as they are, for they are what the server needs, and are shown masked wherever they are shown.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::library::{self, Agent, Folders, Kind, Library, Line, Prompt, Server};

/// A prompt an agent keeps as one of its own commands.
#[derive(Clone, Debug)]
pub struct FoundPrompt {
    pub prompt: Prompt,
}

/// A skill in an agent's folder. What the tests read of it (`original`, `description`, `files`) is what the
/// import would say about it if it listed more.
#[derive(Clone, Debug)]
pub struct FoundSkill {
    /// What the library would call it.
    pub name: String,
    /// What the agent calls it: the name of its folder.
    #[cfg(test)]
    pub original: String,
    #[cfg(test)]
    pub description: String,
    pub path: PathBuf,
    #[cfg(test)]
    pub files: usize,
    /// It is a link into the library already: it came from there.
    pub ours: bool,
}

/// A server in an agent's list.
#[derive(Clone, Debug)]
pub struct FoundServer {
    pub server: Server,
    #[cfg(test)]
    pub original: String,
}

/// All that an agent has, and what could not be read of it.
#[derive(Clone, Debug)]
pub struct Offer {
    pub agent: Agent,
    pub prompts: Vec<FoundPrompt>,
    pub skills: Vec<FoundSkill>,
    pub servers: Vec<FoundServer>,
    pub notes: Vec<String>,
}

/// What the person picked: a kind of thing, by the name it has in the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub kind: Kind,
    pub name: String,
}

impl Offer {
    /// Every pick that is on offer: all of it but what is the library's already. It is what a person is shown to pick from; nothing
    /// is taken in until a pick of it is made.
    pub fn everything(&self) -> Vec<Pick> {
        let prompts = self.prompts.iter().map(|found| Pick { kind: Kind::Prompt, name: found.prompt.name.clone() });
        let skills = self.skills.iter().filter(|found| !found.ours).map(|found| Pick { kind: Kind::Skill, name: found.name.clone() });
        let servers = self.servers.iter().map(|found| Pick { kind: Kind::Server, name: found.server.name.clone() });
        prompts.chain(skills).chain(servers).collect()
    }

    /// Whether the agent has what a pick names: `Some(true)` for a skill that is a link into the library already (it came from there, so there
    /// is nothing to take in), `Some(false)` for anything else it has, `None` for what it does not have.
    pub fn holds(&self, pick: &Pick) -> Option<bool> {
        match pick.kind {
            Kind::Prompt => self.prompts.iter().any(|found| found.prompt.name == pick.name).then_some(false),
            Kind::Skill => self.skills.iter().find(|found| found.name == pick.name).map(|found| found.ours),
            Kind::Server => self.servers.iter().any(|found| found.server.name == pick.name).then_some(false),
        }
    }
}

/// The folders where an agent keeps commands that are prompts, and how they are written.
fn prompt_folders(agent: Agent, folders: &Folders) -> Vec<(PathBuf, bool)> {
    let base = folders.folder(agent);
    agent
        .spec()
        .prompt_folders
        .iter()
        .map(|&(name, toml_files)| (base.join(name), toml_files))
        .collect()
}

/// Everything an agent has of the three kinds, in the folders given.
pub fn scan(agent: Agent, folders: &Folders, library: &Library) -> Offer {
    let mut offer = Offer { agent, prompts: Vec::new(), skills: Vec::new(), servers: Vec::new(), notes: Vec::new() };
    if !folders.here(agent) {
        offer.notes.push(format!("{} has no folder here ({})", agent.title(), folders.folder(agent).display()));
        return offer;
    }
    scan_skills(&mut offer, folders, library);
    scan_prompts(&mut offer, folders);
    scan_servers(&mut offer, folders);
    offer.prompts.sort_by(|a, b| a.prompt.name.cmp(&b.prompt.name));
    offer.skills.sort_by(|a, b| a.name.cmp(&b.name));
    offer.servers.sort_by(|a, b| a.server.name.cmp(&b.server.name));
    offer
}

/// Reads a regular file up to `most` bytes without blocking on a pipe or reading a huge file into memory.
pub fn read_regular_capped(path: &Path, most: u64) -> Result<String, String> {
    use std::io::Read as _;
    use crate::os_fs::OpenOptionsExt as _;
    let io = |error: std::io::Error| crate::io_words::cannot("read", path.display(), &error);
    // A device that Windows has under a name in every folder (`NUL`, `CON`) opens but has no metadata: it is no file, and the person is told so, not what the system says of the call.
    if crate::install::is_a_device_without_metadata(path) {
        return Err(format!("{} is not a regular file", path.display()));
    }
    let meta = std::fs::metadata(path).map_err(io)?;
    if !meta.is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    if meta.len() > most {
        return Err(format!("{} is too large (at most {} KB)", path.display(), most / 1024));
    }
    let file = std::fs::OpenOptions::new().read(true).custom_flags(crate::os_fs::O_NONBLOCK).open(path).map_err(io)?;
    let opened = file.metadata().map_err(io)?;
    if !opened.is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    if opened.len() > most {
        return Err(format!("{} is too large (at most {} KB)", path.display(), most / 1024));
    }
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes).map_err(io)?;
    if bytes.len() as u64 > most {
        return Err(format!("{} is too large (at most {} KB)", path.display(), most / 1024));
    }
    String::from_utf8(bytes).map_err(|_| format!("cannot read {}: {}", path.display(), crate::io_words::NOT_TEXT_WORDS))
}

fn scan_skills(offer: &mut Offer, folders: &Folders, library: &Library) {
    let Some(dir) = folders.skills_dir(offer.agent) else { return };
    let Ok(read) = std::fs::read_dir(&dir) else { return };
    for entry in read.flatten() {
        let original = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        // A folder, or a link to one; the hidden ones are the agent's own (Codex keeps its built-ins in `.system`).
        if original.starts_with('.') || !path.is_dir() {
            continue;
        }
        let skill_md = path.join("SKILL.md");
        match std::fs::metadata(&skill_md) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            _ => {}
        }
        let text = match read_regular_capped(&skill_md, library::MAX_SKILL_BYTES) {
            Ok(text) => text,
            Err(why) => {
                offer.notes.push(format!("skill {original}: {why}"));
                continue;
            }
        };
        let name = library::sanitize_name(&original);
        if name.is_empty() {
            offer.notes.push(format!("skill {original}: its name cannot be made into one the library keeps"));
            continue;
        }
        #[cfg(not(test))]
        let _ = &text;
        #[cfg(test)]
        let description = library::split_matter(&text)
            .and_then(|(head, _)| library::matter_fields(head).into_iter().find(|(key, _)| key == "description").map(|(_, value)| value))
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| library::first_line(&text));
        let ours = library.is_our_link(&path);
        match library::measure_tree(&path) {
            Ok((files, _, _)) => {
                #[cfg(not(test))]
                let _ = files;
                offer.skills.push(FoundSkill {
                    name,
                    #[cfg(test)]
                    original,
                    #[cfg(test)]
                    description,
                    path,
                    #[cfg(test)]
                    files,
                    ours,
                })
            }
            Err(why) => offer.notes.push(format!("skill {original}: {why}, so it cannot be adopted")),
        }
    }
}

fn scan_prompts(offer: &mut Offer, folders: &Folders) {
    for (dir, toml_files) in prompt_folders(offer.agent, folders) {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        for entry in read.flatten() {
            let path = entry.path();
            let file = entry.file_name().to_string_lossy().into_owned();
            let ext = if toml_files { ".toml" } else { ".md" };
            let Some(stem) = file.strip_suffix(ext).filter(|stem| !stem.starts_with('.')) else { continue };
            let name = library::sanitize_name(stem);
            if name.is_empty() {
                offer.notes.push(format!("prompt {stem}: is too big or has no name the library keeps"));
                continue;
            }
            let text = match read_regular_capped(&path, library::MAX_PROMPT as u64) {
                Ok(text) => text,
                Err(why) => {
                    offer.notes.push(format!("prompt {stem}: {why}"));
                    continue;
                }
            };
            let found = if toml_files {
                // Gemini CLI's commands: `prompt = "..."`, `description = "..."`.
                toml::from_str::<toml::Table>(&text).ok().and_then(|table| {
                    let body = table.get("prompt")?.as_str()?.to_string();
                    let description = table.get("description").and_then(toml::Value::as_str).unwrap_or_default();
                    Some(Prompt::new(&name, description, &body))
                })
            } else {
                Prompt::parse(&name, &text).ok()
            };
            match found {
                Some(prompt) if prompt.body.trim().is_empty() => {}
                Some(prompt) => {
                    let name = library::sanitize_name(&prompt.name);
                    offer.prompts.push(FoundPrompt { prompt: Prompt { name, ..prompt } });
                }
                None => offer.notes.push(format!("prompt {stem}: could not be read")),
            }
        }
    }
}

fn scan_servers(offer: &mut Offer, folders: &Folders) {
    if offer.agent.spec().mcp_config_rel.is_none() {
        return;
    }
    let file = folders.mcp_file(offer.agent);
    match std::fs::metadata(&file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        _ => {}
    }
    let text = match read_regular_capped(&file, 64 * 1024 * 1024) {
        Ok(text) => text,
        Err(why) => {
            offer.notes.push(why);
            return;
        }
    };
    if text.trim().is_empty() {
        return;
    }
    match servers_in(offer.agent, &text) {
        Ok((found, notes)) => {
            offer.servers = found;
            offer.notes.extend(notes);
        }
        Err(why) => offer.notes.push(format!("{} {why}", file.display())),
    }
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value.and_then(Value::as_array).map(|items| items.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

fn map_of(value: Option<&Value>) -> BTreeMap<String, String> {
    let Some(object) = value.and_then(Value::as_object) else { return BTreeMap::new() };
    object
        .iter()
        .filter_map(|(key, value)| match value {
            Value::String(text) => Some((key.clone(), text.clone())),
            Value::Number(number) => Some((key.clone(), number.to_string())),
            Value::Bool(flag) => Some((key.clone(), flag.to_string())),
            _ => None,
        })
        .collect()
}

/// A server of the library from what an agent's list has for it (as JSON; Codex's table is turned into JSON first).
fn from_entry(name: &str, entry: &Value, opencode: bool) -> Result<Server, String> {
    let mut server = Server { name: name.to_string(), enabled: true, ..Server::default() };
    let url = ["url", "httpUrl", "serverUrl"].into_iter().find_map(|key| entry.get(key).and_then(Value::as_str));
    if opencode {
        server.enabled = entry.get("enabled").and_then(Value::as_bool).unwrap_or(true);
        if entry.get("type").and_then(Value::as_str) == Some("remote") {
            server.url = url.unwrap_or_default().to_string();
            server.headers = map_of(entry.get("headers"));
        } else {
            let mut words = strings(entry.get("command")).into_iter();
            server.command = words.next().unwrap_or_default();
            server.args = words.collect();
            server.env = map_of(entry.get("environment"));
        }
    } else if let Some(url) = url {
        server.url = url.to_string();
        server.headers = map_of(entry.get("headers").or_else(|| entry.get("http_headers")));
    } else if let Some(command) = entry.get("command").and_then(Value::as_str) {
        server.command = command.to_string();
        server.args = strings(entry.get("args"));
        server.env = map_of(entry.get("env"));
        if entry.get("enabled").and_then(Value::as_bool) == Some(false) {
            server.enabled = false;
        }
    } else {
        return Err("has neither a command nor a url".to_string());
    }
    server.check().map(|_| server)
}

/// The servers in what an agent's file says, and a line for each that could not be taken. The one called `cursio` is
/// Cursio's own, which `cursio mcp install` looks after: it is left out.
pub fn servers_in(agent: Agent, text: &str) -> Result<(Vec<FoundServer>, Vec<String>), String> {
    use crate::vendors::McpConfigShape;
    // A card that names no shape is never read as JSON under `mcpServers`, and a file of YAML is not the library's to read (`library_mcp::shape_of`).
    let Some(shape) = agent.spec().mcp_shape else { return Err("has no file of servers that Cursio knows how to read".to_string()) };
    let mut entries: Vec<(String, Value)> = Vec::new();
    match shape {
        McpConfigShape::YamlMcpServers => return Err("keeps its servers in YAML, which the library does not read or write".to_string()),
        McpConfigShape::CodexToml => {
            let table = toml::from_str::<toml::Table>(text).map_err(|error| format!("is not valid TOML ({})", error.message()))?;
            if let Some(servers) = table.get(shape.top_key()).and_then(toml::Value::as_table) {
                for (name, entry) in servers {
                    entries.push((name.clone(), serde_json::to_value(entry).unwrap_or(Value::Null)));
                }
            }
        }
        McpConfigShape::StandardMcpServers { top_key } => {
            let (root, _) = crate::mcp_setup::parse_lenient(text).map_err(|error| format!("is not valid JSON ({})", crate::io_words::json_place(&error)))?;
            if let Some(servers) = root.get(top_key).and_then(Value::as_object) {
                entries.extend(servers.iter().map(|(name, entry)| (name.clone(), entry.clone())));
            }
        }
        McpConfigShape::OpenCodeMcp => {
            let (root, _) = crate::mcp_setup::parse_lenient(text).map_err(|error| format!("is not valid JSON ({})", crate::io_words::json_place(&error)))?;
            if let Some(servers) = root.get(shape.top_key()).and_then(Value::as_object) {
                entries.extend(servers.iter().map(|(name, entry)| (name.clone(), entry.clone())));
            }
        }
    }
    let (mut found, mut notes) = (Vec::new(), Vec::new());
    let is_opencode = shape == McpConfigShape::OpenCodeMcp;
    for (original, entry) in entries {
        if original == "cursio" {
            continue;
        }
        let name = library::sanitize_name(&original);
        if name.is_empty() {
            notes.push(format!("server {original}: its name cannot be made into one the library keeps"));
            continue;
        }
        match from_entry(&name, &entry, is_opencode) {
            Ok(server) => found.push(FoundServer {
                server,
                #[cfg(test)]
                original,
            }),
            Err(why) => notes.push(format!("server {original}: {why}")),
        }
    }
    Ok((found, notes))
}

/// What `adopt` would do, said and not done: the library is not written, and what it would refuse is a line that is `bad`. A skill is said with
/// the folder it is copied from, so that a person knows which one of the agent's it is.
pub fn would_adopt(library: &Library, offer: &Offer, picks: &[Pick]) -> Vec<Line> {
    picks
        .iter()
        .map(|pick| {
            let label = format!("{} {}", pick.kind.word(), pick.name);
            match offer.holds(pick) {
                None => return Line::failed(format!("{label}: {} has no {} called {}", offer.agent.title(), pick.kind.word(), pick.name)),
                Some(true) => return Line::failed(format!("{label}: is a link into the library already")),
                Some(false) => {}
            }
            if let Some(why) = in_the_way(library, pick) {
                return Line::failed(format!("{label}: {why}"));
            }
            let from = offer.skills.iter().find(|found| pick.kind == Kind::Skill && found.name == pick.name).map(|found| format!(" ({})", crate::install::shown(&found.path)));
            Line::said(format!("would take {label} from {}{}", offer.agent.title(), from.unwrap_or_default()))
        })
        .collect()
}

/// Why a pick cannot be taken in, when the library has one of that name already.
pub fn in_the_way(library: &Library, pick: &Pick) -> Option<String> {
    let there = match pick.kind {
        Kind::Prompt => library.prompt_file(&pick.name).exists(),
        Kind::Skill => library.skill_dir(&pick.name).exists(),
        Kind::Server => library.servers().is_ok_and(|all| all.iter().any(|server| server.name == pick.name)),
    };
    there.then(|| format!("there is a {} called {} already", pick.kind.word(), pick.name))
}

/// The file that taking a pick in writes in the library, for a dry run to list.
pub fn written_for(library: &Library, pick: &Pick) -> PathBuf {
    match pick.kind {
        Kind::Prompt => library.prompt_file(&pick.name),
        Kind::Skill => library.skill_dir(&pick.name),
        Kind::Server => library.servers_file(),
    }
}

/// Adopts what was picked into the library, and says what became of each. What the library has of that name already is
/// left as it is: the person edits it, or takes it away first.
pub fn adopt(library: &Library, offer: &Offer, picks: &[Pick]) -> Vec<Line> {
    let mut out = Vec::new();
    for pick in picks {
        let label = format!("{} {}", pick.kind.word(), pick.name);
        let done = match pick.kind {
            Kind::Prompt => match offer.prompts.iter().find(|found| found.prompt.name == pick.name) {
                Some(found) => library.add_prompt(&found.prompt, false).map(|_| String::new()),
                None => Err(format!("{} has no prompt called {}", offer.agent.title(), pick.name)),
            },
            Kind::Skill => match offer.skills.iter().find(|found| found.name == pick.name) {
                Some(found) if found.ours => Err("is a link into the library already".to_string()),
                Some(found) => library.adopt_skill(&found.path, Some(&found.name), false).map(|(_, skipped)| {
                    if skipped.is_empty() { String::new() } else { format!(" ({} link(s) inside it were left out)", skipped.len()) }
                }),
                None => Err(format!("{} has no skill called {}", offer.agent.title(), pick.name)),
            },
            Kind::Server => match offer.servers.iter().find(|found| found.server.name == pick.name) {
                Some(found) => library.add_server(found.server.clone(), false).map(|_| String::new()),
                None => Err(format!("{} has no server called {}", offer.agent.title(), pick.name)),
            },
        };
        out.push(match done {
            Ok(extra) => Line::said(format!("adopted {label} from {}{extra}", offer.agent.title())),
            Err(why) => Line::failed(format!("{label}: {why}")),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("cursio-library-import-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn what_claude_code_has_is_listed_from_a_throwaway_home_and_nothing_is_written() {
        let home = home("claude");
        let folders = Folders::under(&home);
        let library = Library::at(home.join("lib"));
        put(&home.join(".claude/skills/Make_PDF/SKILL.md"), "---\nname: Make_PDF\ndescription: Make a PDF\n---\nsteps\n");
        put(&home.join(".claude/skills/Make_PDF/scripts/run.sh"), "echo\n");
        put(&home.join(".claude/skills/.system/SKILL.md"), "---\nname: hidden\n---\n");
        put(&home.join(".claude/skills/no-skill-file/README.md"), "not a skill");
        put(&home.join(".claude/commands/review.md"), "---\ndescription: Review code\nargument-hint: [file]\n---\nReview {{file}} please\n");
        put(&home.join(".claude/commands/Fix It.md"), "Fix the bug in $ARGUMENTS\n");
        put(&home.join(".claude/commands/readme.txt"), "ignored");
        put(
            &home.join(".claude.json"),
            r#"{ "numStartups": 3, "projects": { "/x": { "mcpServers": { "project-only": { "command": "p" } } } },
                "mcpServers": {
                  "Context7": { "type": "stdio", "command": "npx", "args": ["-y", "@upstash/context7-mcp"], "env": { "API_KEY": "sk-secret-1" } },
                  "web": { "type": "http", "url": "https://example.com/mcp", "headers": { "Authorization": "Bearer hunter2" } },
                  "cursio": { "command": "/w/cursio", "args": ["mcp"] },
                  "broken": { "type": "stdio" }
                } }"#,
        );
        let before: Vec<(PathBuf, String)> = ["skills/Make_PDF/SKILL.md", "commands/review.md"]
            .iter()
            .map(|rel| (home.join(".claude").join(rel), std::fs::read_to_string(home.join(".claude").join(rel)).unwrap()))
            .collect();

        let offer = scan(Agent::Claude, &folders, &library);
        assert_eq!(offer.skills.len(), 1);
        let skill = &offer.skills[0];
        assert_eq!((skill.name.as_str(), skill.original.as_str(), skill.description.as_str(), skill.files, skill.ours), ("make-pdf", "Make_PDF", "Make a PDF", 2, false));
        let prompts: Vec<(&str, &str)> = offer.prompts.iter().map(|found| (found.prompt.name.as_str(), found.prompt.description.as_str())).collect();
        assert_eq!(prompts, [("fix-it", "Fix the bug in $ARGUMENTS"), ("review", "Review code")]);
        let servers: Vec<(&str, &str)> = offer.servers.iter().map(|found| (found.server.name.as_str(), found.original.as_str())).collect();
        assert_eq!(servers, [("context7", "Context7"), ("web", "web")], "the project's, Cursio's and the broken one are not offered");
        assert_eq!(offer.servers[0].server.env["API_KEY"], "sk-secret-1", "what the server needs comes along");
        assert_eq!(offer.servers[1].server.headers["Authorization"], "Bearer hunter2");
        assert!(offer.notes.iter().any(|note| note.contains("broken") && note.contains("neither")), "{:?}", offer.notes);
        // Said anywhere, no secret is in it.
        let said = format!("{offer:?}");
        assert!(!said.contains("sk-secret-1") && !said.contains("hunter2"), "{said}");
        // It only read.
        for (path, text) in before {
            assert_eq!(std::fs::read_to_string(path).unwrap(), text);
        }
        assert!(!library.root().exists());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn what_codex_gemini_cursor_and_opencode_have_is_read_in_their_own_formats() {
        let home = home("others");
        let folders = Folders::under(&home);
        let library = Library::at(home.join("lib"));
        put(
            &home.join(".codex/config.toml"),
            "model = \"x\"\n[mcp_servers.docs]\ncommand = \"npx\"\nargs = [\"-y\", \"docs\"]\nenv = { TOKEN = \"t-1\" }\n\n[mcp_servers.remote]\nurl = \"https://r.io/mcp\"\nhttp_headers = { \"X-Key\" = \"k-1\" }\n",
        );
        put(&home.join(".codex/prompts/plan.md"), "Plan {{thing}}\n");
        put(&home.join(".codex/skills/.system/x/SKILL.md"), "---\nname: x\n---\n");
        put(&home.join(".codex/skills/tidy/SKILL.md"), "---\nname: tidy\ndescription: Tidy up\n---\nb\n");
        let codex = scan(Agent::Codex, &folders, &library);
        assert_eq!(codex.servers.len(), 2);
        assert_eq!((codex.servers[0].server.command.as_str(), codex.servers[0].server.args.as_slice(), codex.servers[0].server.env["TOKEN"].as_str()), ("npx", ["-y".to_string(), "docs".to_string()].as_slice(), "t-1"));
        assert_eq!(codex.servers[1].server.url, "https://r.io/mcp");
        assert_eq!(codex.servers[1].server.headers["X-Key"], "k-1");
        assert_eq!((codex.prompts.len(), codex.skills.len()), (1, 1));

        put(&home.join(".cursor/mcp.json"), r#"{ "mcpServers": { "a": { "command": "x", "args": ["1"] } } }"#);
        put(&home.join(".cursor/commands/ship.md"), "Ship it\n");
        let cursor = scan(Agent::Cursor, &folders, &library);
        assert_eq!((cursor.servers.len(), cursor.prompts.len(), cursor.skills.len()), (1, 1, 0));

        // Gemini: its commands are TOML, its settings JSON with whatever else in them.
        put(&home.join(".gemini/settings.json"), r#"{ "theme": "x", "mcpServers": { "g": { "httpUrl": "https://g.io/mcp", "headers": { "A": "b" } } } }"#);
        put(&home.join(".gemini/commands/refactor.toml"), "description = \"Refactor\"\nprompt = \"Refactor {{args}}\"\n");
        let gemini = scan(Agent::Gemini, &folders, &library);
        assert_eq!(gemini.servers[0].server.url, "https://g.io/mcp");
        assert_eq!((gemini.prompts[0].prompt.name.as_str(), gemini.prompts[0].prompt.description.as_str()), ("refactor", "Refactor"));
        assert!(gemini.skills.is_empty(), "not an agent with a skills folder");

        // OpenCode: its settings may have comments in them.
        put(
            &home.join(".config/opencode/opencode.jsonc"),
            "{\n  // mine\n  \"mcp\": {\n    \"loc\": { \"type\": \"local\", \"command\": [\"node\", \"s.js\"], \"environment\": { \"K\": \"v\" }, \"enabled\": false },\n    \"rem\": { \"type\": \"remote\", \"url\": \"https://o.io/mcp\" },\n  },\n}\n",
        );
        let opencode = scan(Agent::OpenCode, &folders, &library);
        let loc = &opencode.servers[0].server;
        assert_eq!((loc.name.as_str(), loc.command.as_str(), loc.args.as_slice(), loc.enabled), ("loc", "node", ["s.js".to_string()].as_slice(), false));
        assert_eq!(opencode.servers[1].server.url, "https://o.io/mcp");

        // An agent that is not here has nothing, and says so; a file that is not right is said so.
        assert!(scan(Agent::Pi, &folders, &library).notes[0].contains("no folder"));
        put(&home.join(".omp/agent/mcp.json"), "{ not json");
        let omp = scan(Agent::Omp, &folders, &library);
        assert!(omp.servers.is_empty() && omp.notes.iter().any(|note| note.contains("not valid JSON")), "{:?}", omp.notes);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn what_is_picked_is_adopted_and_what_the_library_has_is_not_taken_over() {
        let home = home("adopt");
        let folders = Folders::under(&home);
        let library = Library::at(home.join("lib"));
        put(&home.join(".claude/skills/pdf/SKILL.md"), "---\nname: pdf\ndescription: d\n---\nb\n");
        put(&home.join(".claude/commands/review.md"), "Review {{file}}\n");
        put(&home.join(".claude.json"), r#"{ "mcpServers": { "docs": { "command": "npx", "args": ["x"], "env": { "T": "secret" } } } }"#);
        let offer = scan(Agent::Claude, &folders, &library);
        assert_eq!(offer.everything().len(), 3);
        let lines = adopt(&library, &offer, &offer.everything());
        assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
        assert_eq!(library.skill("pdf").unwrap().description, "d");
        assert_eq!(library.prompt("review").unwrap().variables, ["file"]);
        assert_eq!(library.server("docs").unwrap().env["T"], "secret");
        // Again: nothing is taken over.
        let lines = adopt(&library, &offer, &offer.everything());
        assert!(lines.iter().all(|line| line.bad && line.text.contains("already")), "{lines:?}");
        // A pick of what is not there says so.
        let lines = adopt(&library, &offer, &[Pick { kind: Kind::Skill, name: "nope".into() }]);
        assert!(lines[0].bad && lines[0].text.contains("no skill called nope"));
        // The agent's own folder is as it was.
        assert!(home.join(".claude/skills/pdf/SKILL.md").is_file());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_oversized_skill_or_prompt_and_a_skill_file_that_is_a_folder_are_left_out_and_told_on_every_system() {
        let home = home("caps");
        let folders = Folders::under(&home);
        let library = Library::at(home.join("lib"));
        // The `SKILL.md` of a skill that is a folder is no regular file (the next test has a pipe there, which a Windows has none of).
        std::fs::create_dir_all(home.join(".claude/skills/piped/SKILL.md")).unwrap();
        put(&home.join(".claude/skills/huge/SKILL.md"), &format!("---\nname: huge\n---\n{}", "x".repeat(library::MAX_SKILL_BYTES as usize + 10)));
        put(&home.join(".claude/commands/big-prompt.md"), &"y".repeat(library::MAX_PROMPT + 10));
        let offer = scan(Agent::Claude, &folders, &library);
        assert!(offer.skills.is_empty(), "{:?}", offer.skills);
        assert!(offer.prompts.is_empty(), "{:?}", offer.prompts);
        assert!(offer.notes.iter().any(|note| note.contains("piped") && note.contains("is not a regular file")), "{:?}", offer.notes);
        assert!(offer.notes.iter().any(|note| note.contains("huge") && note.contains("too large")), "{:?}", offer.notes);
        assert!(offer.notes.iter().any(|note| note.contains("big-prompt") && note.contains("too large")), "{:?}", offer.notes);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_in_a_skill_folder_is_skipped_and_an_oversized_file_is_refused() {
        use std::ffi::CString;
        #[cfg(unix)]
        use std::os::unix::fs::OpenOptionsExt as _;
        let home = home("fifo-and-caps");
        let folders = Folders::under(&home);
        let library = Library::at(home.join("lib"));
        let piped = home.join(".claude/skills/piped");
        std::fs::create_dir_all(&piped).unwrap();
        let fifo_skill = piped.join("SKILL.md");
        let c_fifo = CString::new(fifo_skill.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c_fifo.as_ptr(), 0o600) }, 0);
        // Unblock an unfixed blocking open after 300 ms so a failing test run does not hang.
        let fifo_for_thread = fifo_skill.clone();
        let unblocked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let unblocked_for_thread = unblocked.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            if std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(&fifo_for_thread)
                .is_ok()
            {
                unblocked_for_thread.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        });
        put(&home.join(".claude/skills/huge/SKILL.md"), &format!("---\nname: huge\n---\n{}", "x".repeat(library::MAX_SKILL_BYTES as usize + 10)));
        put(&home.join(".claude/commands/big-prompt.md"), &"y".repeat(library::MAX_PROMPT + 10));

        let mut offer = None;
        let best = (0..3)
            .map(|_| {
                let started = std::time::Instant::now();
                offer = Some(scan(Agent::Claude, &folders, &library));
                started.elapsed()
            })
            .min()
            .unwrap();
        let offer = offer.unwrap();
        assert!(!unblocked.load(std::sync::atomic::Ordering::SeqCst), "scan blocked on FIFO");
        assert!(best < std::time::Duration::from_millis(250), "scan blocked on FIFO: {best:?}");
        assert!(offer.skills.is_empty(), "{:?}", offer.skills);
        assert!(offer.prompts.is_empty(), "{:?}", offer.prompts);
        assert!(offer.notes.iter().any(|note| note.contains("piped") && note.contains("regular file")), "{:?}", offer.notes);
        assert!(offer.notes.iter().any(|note| note.contains("huge")), "{:?}", offer.notes);
        assert!(offer.notes.iter().any(|note| note.contains("big-prompt")), "{:?}", offer.notes);
        let _ = std::fs::remove_dir_all(&home);
    }
}

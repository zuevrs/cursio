//! `cursio library`: the library of prompts, skills and MCP servers, from the command line.
//!
//! What a person does in Settings -> Library is done here too, with the same functions, so that a script or an agent
//! can: `list`, `show`, `add`, `remove`, `install` and `uninstall` (give skills and servers to the agents, or take
//! them back), and `import` (take in what an agent already has). `--dry-run` says exactly what would be made, written
//! or taken away and does none of it; `--json` is the same for a program to read. A secret (the value of an `env` or
//! a `header`) is never printed: `show` and `list` mask it, and a value given with `--env NAME` (no `=`) is read from
//! this command's own environment, so that it does not sit in a command line that others can list.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::library::{Agent, Folders, Kind, Library, Line, MASK, Prompt, Server, State};
use crate::{library_import, library_mcp, library_skills};

pub const HELP: &str = "\
usage: cursio library list [prompts|skills|servers] [--agent NAME] [--json]
       cursio library show prompt|skill|server NAME [--json]
       cursio library add prompt NAME (--text TEXT | --file FILE) [--description TEXT] [--replace]
       cursio library add skill NAME (--text INSTRUCTIONS | --from FOLDER) [--description TEXT] [--replace]
       cursio library add server NAME [--env NAME[=VALUE]]... [--header NAME[=VALUE]]... [--off] [--replace]
                                      (--url ADDRESS | --command PROGRAM [--arg WORD]... | -- PROGRAM WORD...)
       cursio library remove prompt|skill|server NAME [--dry-run]
       cursio library install|uninstall skill|server [NAME...] [--agent NAME]... [--dry-run] [--json]
       cursio library import [--agent NAME]... [skill|prompt|server NAME]... [--give AGENT]... [--dry-run] [--json]

One library of prompts, skills and MCP servers, kept in Cursio's state folder, for every agent to use.
  prompts   text with {{variable}} places, inserted into a chat or a terminal from the palette (Insert Prompt...)
  skills    folders with a SKILL.md: install makes a link in the agent's skills folder to the library's copy
  servers   MCP servers: install puts an entry in the agent's own list, in the shape that agent reads
install and uninstall touch only what Cursio made: a skill folder or a server of the same name that the agent
had is left alone and said to be in the way. The first change to an agent's file keeps it beside itself
(.cursio-backup); uninstalling the last of Cursio's servers puts a file that has not been touched since back
as it was. With no --agent, every agent that is here is asked. --dry-run lists the files it would write.
Without NAME, all of that kind. A secret is never printed: --env NAME with no value takes it from this
command's environment. import with no pick only lists what the agents have; a pick (import skill NAME)
takes in just that, as a copy in the library, and the agent's own folder is not changed; --give AGENT
links a picked skill into that agent's skills folder as well. --agent says where to look.
";

/// What a run said: standard output, standard error, and whether it went wrong.
#[derive(Default)]
pub struct Said {
    pub out: String,
    pub err: String,
}

impl Said {
    fn line(&mut self, text: impl AsRef<str>) {
        self.out.push_str(text.as_ref());
        self.out.push('\n');
    }

    fn problem(&mut self, text: impl AsRef<str>) {
        self.err.push_str("cursio library: ");
        self.err.push_str(text.as_ref());
        self.err.push('\n');
    }
}

/// The command line, taken apart.
#[derive(Default)]
struct Opts {
    words: Vec<String>,
    /// What came after a `--`.
    rest: Vec<String>,
    values: BTreeMap<String, Vec<String>>,
    on: BTreeSet<String>,
}

impl Opts {
    fn value(&self, flag: &str) -> Option<&str> {
        self.values.get(flag).and_then(|all| all.last()).map(String::as_str)
    }

    fn all(&self, flag: &str) -> &[String] {
        self.values.get(flag).map(Vec::as_slice).unwrap_or_default()
    }

    fn has(&self, flag: &str) -> bool {
        self.on.contains(flag)
    }
}

const WITH_VALUE: [&str; 11] = ["--agent", "--give", "--description", "--text", "--file", "--from", "--command", "--arg", "--url", "--env", "--header"];
const SWITCHES: [&str; 5] = ["--dry-run", "--json", "--replace", "--off", "--help"];

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut opts = Opts::default();
    let mut tokens = args.iter();
    while let Some(token) = tokens.next() {
        if token == "--" {
            opts.rest = tokens.by_ref().cloned().collect();
            break;
        }
        if !token.starts_with("--") {
            opts.words.push(token.clone());
            continue;
        }
        let (flag, inline) = match token.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_string())),
            None => (token.as_str(), None),
        };
        if SWITCHES.contains(&flag) && inline.is_none() {
            opts.on.insert(flag.to_string());
        } else if WITH_VALUE.contains(&flag) {
            let value = match inline {
                Some(value) => value,
                None => tokens.next().cloned().ok_or_else(|| format!("{flag} wants a value"))?,
            };
            opts.values.entry(flag.to_string()).or_default().push(value);
        } else {
            return Err(format!("unknown option {flag}"));
        }
    }
    Ok(opts)
}

/// The entry point: runs against this person's library and agents.
pub fn command(args: &[String]) -> i32 {
    let mut said = Said::default();
    let code = run_with(&Library::current(), &Folders::current(), args, &mut said);
    print!("{}", said.out);
    eprint!("{}", said.err);
    code
}

/// The same against any library and any home: what a test is given.
pub fn run_with(library: &Library, folders: &Folders, args: &[String], said: &mut Said) -> i32 {
    let opts = match parse(args) {
        Ok(opts) => opts,
        Err(why) => {
            said.problem(format!("{why} (cursio library --help)"));
            return 2;
        }
    };
    if opts.has("--help") || opts.words.is_empty() {
        said.out.push_str(HELP);
        return if opts.has("--help") { 0 } else { 2 };
    }
    if let Some(why) = surplus(&opts.words) {
        said.problem(why);
        return 2;
    }
    let verb = opts.words[0].as_str();
    let result = match verb {
        "list" => list(library, folders, &opts, said),
        "show" => show(library, folders, &opts, said),
        "add" => add(library, &opts, said),
        "remove" => remove(library, folders, &opts, said),
        "install" => give(library, folders, &opts, false, said),
        "uninstall" => give(library, folders, &opts, true, said),
        "import" => take_in::import(library, folders, &opts, said),
        other => Err((2, format!("unknown verb `{other}` (cursio library --help)"))),
    };
    match result {
        Ok(code) => code,
        Err((code, why)) => {
            said.problem(why);
            code
        }
    }
}

type Done = Result<i32, (i32, String)>;

fn usage<T>(why: impl Into<String>) -> Result<T, (i32, String)> {
    Err((2, why.into()))
}

fn failed<T>(why: impl Into<String>) -> Result<T, (i32, String)> {
    Err((1, why.into()))
}

/// A problem with what was asked for, as it comes from the library: the command goes on with exit code 1.
fn bad(why: String) -> (i32, String) {
    (1, why)
}

fn kind_of(opts: &Opts, at: usize) -> Result<Kind, (i32, String)> {
    let word = opts.words.get(at).map(String::as_str).unwrap_or_default();
    Kind::parse(word).map_or_else(|| usage(format!("say prompt, skill or server, not `{word}`")), Ok)
}

fn name_of(opts: &Opts, at: usize, what: &str) -> Result<String, (i32, String)> {
    opts.words.get(at).cloned().map_or_else(|| usage(format!("which {what}? give its name")), Ok)
}

/// The first word after the ones that a verb takes, told before anything is done: `remove skill a b` took `a` away and said nothing of `b`, which stayed in the library
/// and in every agent. `install` and `uninstall` take several names and `import` reads its own words, so they have none to refuse.
fn surplus(words: &[String]) -> Option<String> {
    let takes = match words.first()?.as_str() {
        "list" => 2,
        "show" | "add" | "remove" => 3,
        _ => return None,
    };
    let extra = words.get(takes)?;
    Some(format!("`{extra}` is not wanted after `{}` (cursio library --help)", words[..takes].join(" ")))
}

/// The agents asked for with `--agent`, or all that there are.
fn agents_of(opts: &Opts) -> Result<Vec<Agent>, (i32, String)> {
    let named = opts.all("--agent");
    if named.is_empty() {
        return Ok(Agent::all().to_vec());
    }
    agents_named(named)
}

/// The agents that words name (a word may name several, with commas), each once, in the order the words gave them; none for no words.
fn agents_named(named: &[String]) -> Result<Vec<Agent>, (i32, String)> {
    let mut out = Vec::new();
    for word in named.iter().flat_map(|word| word.split(',')) {
        let agent = Agent::parse(word.trim()).map_or_else(
            || usage(format!("`{word}` is not an agent the library knows: {}", Agent::all().iter().map(|agent| agent.word()).collect::<Vec<_>>().join(", "))),
            Ok,
        )?;
        if !out.contains(&agent) {
            out.push(agent);
        }
    }
    Ok(out)
}

/// A path as a word of JSON: what `Path::to_string_lossy` says, so that a path that is not UTF-8 (a folder that another program of the person's made) comes out with the mark for what could not be read and
/// does not stop the command: `json!` unwraps what `serde` refuses, and `serde` refuses a path that is not UTF-8 (b4886).
fn path_json(path: &std::path::Path) -> Value {
    Value::String(path.to_string_lossy().into_owned())
}

fn paths_json(paths: &[std::path::PathBuf]) -> Vec<Value> {
    paths.iter().map(|path| path_json(path)).collect()
}

fn state_json(state: &State) -> Value {
    match state {
        State::Different(why) => json!({ "state": state.word(), "why": why }),
        other => json!({ "state": other.word() }),
    }
}

fn server_json(server: &Server) -> Value {
    let server = server.masked();
    json!({
        "name": server.name, "command": server.command, "args": server.args, "env": server.env, "url": server.url,
        "headers": server.headers, "enabled": server.enabled,
    })
}

fn chips_text(chips: &[(Agent, State)]) -> String {
    chips.iter().map(|(agent, state)| format!("{} {}", agent.word(), state.word())).collect::<Vec<_>>().join(" · ")
}

/// Why skills do not go to some agents, in a line.
fn skill_agents_line() -> String {
    let yes: Vec<&str> = Agent::all().iter().copied().filter(|agent| agent.has_skills()).map(|agent| agent.title()).collect();
    let no: Vec<String> = Agent::all()
        .iter().copied()
        .filter_map(|agent| agent.no_skills_because().map(|why| format!("{} ({why})", agent.title())))
        .collect();
    format!("Skills go to {}. Not to {}.", yes.join(", "), no.join("; "))
}

// ---- list ---------------------------------------------------------------------------------

fn list(library: &Library, folders: &Folders, opts: &Opts, said: &mut Said) -> Done {
    let kinds: Vec<Kind> = match opts.words.get(1) {
        Some(_) => vec![kind_of(opts, 1)?],
        None => vec![Kind::Prompt, Kind::Skill, Kind::Server],
    };
    let agents: Vec<Agent> = agents_of(opts)?.into_iter().filter(|agent| folders.here(*agent)).collect();
    let json = opts.has("--json");
    let mut out = serde_json::Map::new();
    let mut problems: Vec<String> = Vec::new();
    for kind in kinds {
        match kind {
            Kind::Prompt => {
                let listing = library.prompts();
                problems.extend(listing.problems.clone());
                if json {
                    let items: Vec<Value> = listing
                        .items
                        .iter()
                        .map(|prompt| json!({ "name": prompt.name, "description": prompt.description, "variables": prompt.asks() }))
                        .collect();
                    out.insert("prompts".into(), Value::Array(items));
                } else {
                    said.line(format!("prompts ({})", listing.items.len()));
                    for prompt in &listing.items {
                        let asks = prompt.asks();
                        let vars = if asks.is_empty() { String::new() } else { format!("  {{{{{}}}}}", asks.join("}} {{")) };
                        said.line(format!("  {:<22} {}{vars}", prompt.name, prompt.description));
                    }
                }
            }
            Kind::Skill => {
                let listing = library.skills();
                problems.extend(listing.problems.clone());
                let rows: Vec<(&crate::library::Skill, Vec<(Agent, State)>)> = listing
                    .items
                    .iter()
                    .map(|skill| {
                        let chips = library_skills::chips(library, folders, &skill.name).into_iter().filter(|(agent, _)| agents.contains(agent)).collect();
                        (skill, chips)
                    })
                    .collect();
                if json {
                    let items: Vec<Value> = rows
                        .iter()
                        .map(|(skill, chips)| {
                            let agents: serde_json::Map<String, Value> =
                                chips.iter().map(|(agent, state)| (agent.word().to_string(), state_json(state))).collect();
                            json!({ "name": skill.name, "description": skill.description, "files": skill.files, "bytes": skill.bytes, "agents": agents })
                        })
                        .collect();
                    out.insert("skills".into(), Value::Array(items));
                } else {
                    said.line(format!("skills ({})", rows.len()));
                    for (skill, chips) in &rows {
                        said.line(format!("  {:<22} {}   {}", skill.name, skill.description, chips_text(chips)));
                    }
                    said.line(format!("  {}", skill_agents_line()));
                }
            }
            Kind::Server => {
                let servers = library.servers().map_err(bad)?;
                let mut states: BTreeMap<Agent, Vec<(String, State)>> = BTreeMap::new();
                for agent in &agents {
                    if agent.spec().mcp_config_rel.is_none() {
                        continue;
                    }
                    states.insert(*agent, library_mcp::states(library, folders, *agent).map_err(bad)?);
                }
                let chips_of = |name: &str| -> Vec<(Agent, State)> {
                    states
                        .iter()
                        .filter_map(|(agent, all)| all.iter().find(|(found, _)| found == name).map(|(_, state)| (*agent, state.clone())))
                        .collect()
                };
                if json {
                    let items: Vec<Value> = servers
                        .iter()
                        .map(|server| {
                            let agents: serde_json::Map<String, Value> =
                                chips_of(&server.name).iter().map(|(agent, state)| (agent.word().to_string(), state_json(state))).collect();
                            let mut item = server_json(server);
                            item["agents"] = Value::Object(agents);
                            item
                        })
                        .collect();
                    out.insert("servers".into(), Value::Array(items));
                } else {
                    said.line(format!("servers ({})", servers.len()));
                    for server in &servers {
                        said.line(format!("  {:<22} {}   {}", server.name, server.summary(), chips_text(&chips_of(&server.name))));
                    }
                }
            }
        }
    }
    if json {
        out.insert("problems".into(), json!(problems));
        said.line(serde_json::to_string_pretty(&Value::Object(out)).unwrap_or_default());
    } else {
        for problem in &problems {
            said.line(format!("  (not read: {problem})"));
        }
    }
    Ok(0)
}

// ---- show ---------------------------------------------------------------------------------

fn show(library: &Library, folders: &Folders, opts: &Opts, said: &mut Said) -> Done {
    let kind = kind_of(opts, 1)?;
    let name = name_of(opts, 2, kind.word())?;
    let json = opts.has("--json");
    match kind {
        Kind::Prompt => {
            let prompt = library.prompt(&name).map_err(bad)?;
            if json {
                said.line(json!({ "name": prompt.name, "description": prompt.description, "variables": prompt.asks(), "body": prompt.body }).to_string());
            } else {
                said.line(format!("prompt {}: {}", prompt.name, prompt.description));
                if !prompt.asks().is_empty() {
                    said.line(format!("variables: {}", prompt.asks().join(", ")));
                }
                said.line("");
                said.line(&prompt.body);
            }
        }
        Kind::Skill => {
            let skill = library.skill(&name).map_err(bad)?;
            let chips = library_skills::chips(library, folders, &name);
            if json {
                let agents: serde_json::Map<String, Value> = chips.iter().map(|(agent, state)| (agent.word().to_string(), state_json(state))).collect();
                said.line(json!({ "name": skill.name, "description": skill.description, "files": skill.files, "bytes": skill.bytes, "agents": agents, "folder": path_json(&library.skill_dir(&name)) }).to_string());
            } else {
                said.line(format!("skill {}: {}", skill.name, skill.description));
                let (files, bytes) = (if skill.files == 1 { "file" } else { "files" }, if skill.bytes == 1 { "byte" } else { "bytes" });
                said.line(format!("{} {files}, {} {bytes}, in {}", skill.files, skill.bytes, library.skill_dir(&name).display()));
                said.line(chips_text(&chips));
            }
        }
        Kind::Server => {
            let server = library.server(&name).map_err(bad)?;
            let mut chips = Vec::new();
            for agent in Agent::all().iter().copied().filter(|agent| folders.here(*agent)) {
                if let Some((_, state)) = library_mcp::states(library, folders, agent).map_err(bad)?.into_iter().find(|(found, _)| *found == name) {
                    chips.push((agent, state));
                }
            }
            if json {
                let agents: serde_json::Map<String, Value> = chips.iter().map(|(agent, state)| (agent.word().to_string(), state_json(state))).collect();
                let mut item = server_json(&server);
                item["agents"] = Value::Object(agents);
                said.line(item.to_string());
            } else {
                said.line(format!("server {}: {}", server.name, server.summary()));
                said.line(format!("(values of env and headers are not shown: {MASK})"));
                said.line(chips_text(&chips));
            }
        }
    }
    Ok(0)
}

// ---- add and remove ---------------------------------------------------------------------

/// `NAME=VALUE`, or `NAME` alone, whose value is taken from the environment of this command.
fn pairs(given: &[String], what: &str) -> Result<BTreeMap<String, String>, (i32, String)> {
    let mut out = BTreeMap::new();
    for item in given {
        match item.split_once('=') {
            Some((name, value)) => out.insert(name.to_string(), value.to_string()),
            None => match std::env::var(item) {
                Ok(value) => out.insert(item.clone(), value),
                Err(_) => return usage(format!("{what} `{item}` has no value: write {item}=VALUE, or have {item} in the environment")),
            },
        };
    }
    Ok(out)
}

fn add(library: &Library, opts: &Opts, said: &mut Said) -> Done {
    let kind = kind_of(opts, 1)?;
    let name = name_of(opts, 2, kind.word())?;
    let replace = opts.has("--replace");
    match kind {
        Kind::Prompt => {
            let body = match (opts.value("--text"), opts.value("--file")) {
                (Some(text), None) => text.to_string(),
                (None, Some(file)) => read_text(file)?,
                _ => return usage("give the text of the prompt with --text TEXT, or --file FILE (- is standard input)"),
            };
            let mut prompt = Prompt::new(&name, opts.value("--description").unwrap_or_default(), &body);
            if prompt.description.is_empty() {
                prompt.description = crate::library::first_line(&prompt.body);
            }
            library.add_prompt(&prompt, replace).map_err(bad)?;
            said.line(format!("added the prompt {name}"));
        }
        Kind::Skill => {
            let description = opts.value("--description").unwrap_or_default();
            match (opts.value("--text"), opts.value("--from")) {
                (Some(text), None) => {
                    library.add_skill(&name, description, text, replace).map_err(bad)?;
                    said.line(format!("added the skill {name}"));
                }
                (None, Some(folder)) => {
                    let (made, skipped) = library.adopt_skill(std::path::Path::new(folder), Some(&name), replace).map_err(bad)?;
                    said.line(format!("added the skill {made} from {folder}"));
                    for link in skipped {
                        said.line(format!("  left out the link {} (a link is not copied)", link.display()));
                    }
                }
                _ => return usage("give the skill with --text INSTRUCTIONS, or --from FOLDER (a folder with a SKILL.md)"),
            }
        }
        Kind::Server => {
            let env = pairs(opts.all("--env"), "the env")?;
            let headers = pairs(opts.all("--header"), "the header")?;
            let mut server = match (opts.value("--url"), opts.value("--command"), opts.rest.split_first()) {
                (Some(url), None, None) => Server::remote(&name, url),
                (None, Some(command), None) => Server::stdio(&name, command, &[]),
                (None, None, Some((command, args))) => Server::stdio(&name, command, &args.iter().map(String::as_str).collect::<Vec<_>>()),
                _ => return usage("give the server with --url ADDRESS, or --command PROGRAM, or -- PROGRAM WORD..."),
            };
            server.args.extend(opts.all("--arg").iter().cloned());
            server.env = env;
            server.headers = headers;
            server.enabled = !opts.has("--off");
            library.add_server(server, replace).map_err(bad)?;
            said.line(format!("added the server {name}"));
        }
    }
    Ok(0)
}

fn read_text(file: &str) -> Result<String, (i32, String)> {
    read_text_from(file, std::io::stdin())
}

/// `read_text` with the words of standard input given.
fn read_text_from(file: &str, stdin: impl std::io::Read) -> Result<String, (i32, String)> {
    let most = crate::library::MAX_PROMPT;
    let mut text = if file == "-" {
        // At most as much as a prompt may be, and a little over so that too much is seen.
        let text = crate::os_fs::read_piped(&mut stdin.take(most as u64 + 1))
            .map_err(|error| bad(format!("cannot read standard input: {}", crate::io_words::why(&error))))?;
        if text.len() > most {
            return Err(bad(format!("standard input is too large (at most {} KB)", most / 1024)));
        }
        text
    } else {
        library_import::read_regular_capped(std::path::Path::new(file), most as u64).map_err(bad)?
    };
    // A Windows editor puts a byte-order mark in front of what it saves, and it would be the first letter of the description.
    crate::os_fs::drop_text_mark(&mut text);
    Ok(text)
}

/// The files a dry run lists, each once, as a person writes them: what it would write, make or take away, or that it would write nothing.
fn say_files<'a>(said: &mut Said, files: impl Iterator<Item = &'a std::path::PathBuf>) {
    let mut shown: Vec<String> = Vec::new();
    for file in files {
        let file = crate::install::shown(file);
        if !shown.contains(&file) {
            shown.push(file);
        }
    }
    if shown.is_empty() {
        said.line("nothing would be written");
        return;
    }
    said.line(format!("files it would write, make or take away ({}):", shown.len()));
    for file in shown {
        said.line(format!("  {file}"));
    }
}

/// `remove --dry-run`: what taking a thing out of the library would take back from each agent that Cursio gave it to, and take away from the library, with the paths. None of it is done.
fn would_remove(library: &Library, folders: &Folders, kind: Kind, name: &str, said: &mut Said) -> Done {
    let (lines, files) = match kind {
        Kind::Prompt => {
            // A prompt that cannot be read is still a file of the library's own, and can be taken away: only its name has to be one that the library holds.
            crate::library::check_name(name).map_err(bad)?;
            if !library.prompt_file(name).is_file() {
                library.prompt(name).map_err(bad)?;
            }
            (Vec::new(), vec![library.prompt_file(name)])
        }
        Kind::Skill => {
            // So is a folder with no SKILL.md that can be read.
            crate::library::check_name(name).map_err(bad)?;
            if !library.skill_dir(name).is_dir() {
                library.skill(name).map_err(bad)?;
            }
            let (lines, mut files) = library_skills::would_forget(library, folders, name);
            files.push(library.skill_dir(name));
            (lines, files)
        }
        Kind::Server => {
            library.server(name).map_err(bad)?;
            let (lines, mut files) = library_mcp::would_forget(library, folders, name);
            files.push(library.servers_file());
            (lines, files)
        }
    };
    said.line("dry run: nothing is removed");
    for line in &lines {
        said.line(marked(line));
    }
    said.line(format!("would take the {} {name} away from the library", kind.word()));
    say_files(said, files.iter());
    // What it says of an agent that it cannot or may not change is said, and the removal goes on, as it does when it is done: the thing leaves the library whatever an agent's file says.
    // A line that is marked ends it with 1, as it does for `install`, so that a look and the removal after it end alike.
    Ok(i32::from(lines.iter().any(|line| line.bad)))
}

/// A line as it is said: a failure is marked with `! `.
fn marked(line: &Line) -> String {
    format!("{}{}", if line.bad { "! " } else { "" }, line.text)
}

fn remove(library: &Library, folders: &Folders, opts: &Opts, said: &mut Said) -> Done {
    let kind = kind_of(opts, 1)?;
    let name = name_of(opts, 2, kind.word())?;
    if opts.has("--dry-run") {
        return would_remove(library, folders, kind, &name, said);
    }
    // What could not be taken back from an agent: the thing leaves the library all the same, and the command ends with 1 and says so, as `uninstall` does.
    let mut stuck = false;
    match kind {
        Kind::Prompt => library.remove_prompt(&name).map_err(bad)?,
        Kind::Skill => {
            // A folder of the library with no SKILL.md that can be read is still its own to take away.
            crate::library::check_name(&name).map_err(bad)?;
            if !library.skill_dir(&name).is_dir() {
                library.skill(&name).map_err(bad)?;
            }
            for line in library_skills::forget(library, folders, &name) {
                stuck |= line.bad;
                said.line(marked(&line));
            }
            library.remove_skill(&name).map_err(bad)?;
        }
        Kind::Server => {
            library.server(&name).map_err(bad)?;
            for line in library_mcp::forget(library, folders, &name) {
                stuck |= line.bad;
                said.line(marked(&line));
            }
            library.remove_server(&name).map_err(bad)?;
        }
    }
    if stuck {
        said.line(format!("removed the {} {name} from the library; what is marked ! above was not taken back from an agent", kind.word()));
    } else {
        said.line(format!("removed the {} {name}", kind.word()));
    }
    Ok(i32::from(stuck))
}

// ---- install and uninstall --------------------------------------------------------------------

/// What each agent is told to do, as lines and the files they would touch.
struct Told {
    agent: Agent,
    lines: Vec<Line>,
    files: Vec<std::path::PathBuf>,
}

fn give(library: &Library, folders: &Folders, opts: &Opts, remove: bool, said: &mut Said) -> Done {
    let (kind, mut names): (Kind, Vec<String>) = match opts.words.get(1).map(String::as_str) {
        Some(word) if Kind::parse(word).is_none() && crate::library::is_builtin_skill(word) => {
            (Kind::Skill, opts.words.iter().skip(1).cloned().collect())
        }
        _ => (kind_of(opts, 1)?, opts.words.iter().skip(2).cloned().collect()),
    };
    if kind == Kind::Prompt {
        return usage("a prompt is not installed in an agent: insert it from the palette (Insert Prompt...)");
    }
    let dry = opts.has("--dry-run");
    let explicit = !opts.all("--agent").is_empty();
    if names.is_empty() {
        names = match kind {
            Kind::Skill => library.skills().items.into_iter().map(|skill| skill.name).collect(),
            _ if remove => library.servers().map_err(bad)?.into_iter().map(|server| server.name).collect(),
            _ => library.servers().map_err(bad)?.into_iter().filter(|server| server.enabled).map(|server| server.name).collect(),
        };
        if names.is_empty() {
            return failed(format!("there is no {} in the library", kind.word()));
        }
    }
    let mut told: Vec<Told> = Vec::new();
    // The agents that run now, asked of the session server once and only when a write has been made (b4281).
    let mut running: Option<Vec<Agent>> = None;
    for agent in agents_of(opts)? {
        match kind {
            Kind::Skill => {
                let plan = library_skills::skills_plan(library, agent, folders, &names, remove);
                let files = plan.touches();
                let lines = if dry { plan.text() } else { library_skills::apply(&plan) };
                told.push(Told { agent, lines, files });
            }
            _ => match library_mcp::servers_plan(library, folders, agent, &names, remove) {
                Err(why) => return failed(why),
                Ok(plan) => {
                    let files = plan.touches();
                    let mut lines = if dry { plan.text(false) } else { library_mcp::apply(library, &plan) };
                    // An agent reads its list of servers when it starts, so one that runs now has not heard of what was just written: one quiet line, after the
                    // write that was made, and none where nothing was written, where the write failed, or where the agent does not run.
                    let wrote = !dry && plan.changes() && plan.acts.iter().any(|act| matches!(act, library_mcp::Act::Put { .. })) && !lines.iter().any(|line| line.bad);
                    if wrote && running.get_or_insert_with(library_mcp::agents_running).contains(&agent) {
                        lines.push(library_mcp::start_line(agent));
                    }
                    told.push(Told { agent, lines, files });
                }
            },
        }
    }
    // Without an agent named, an agent that is not here is not worth a line, unless it is one that is never offered.
    if !explicit {
        told.retain(|item| folders.here(item.agent) || (kind == Kind::Skill && !item.agent.has_skills()));
    }
    let bad = told.iter().any(|item| item.lines.iter().any(|line| line.bad));
    if opts.has("--json") {
        let agents: Vec<Value> = told
            .iter()
            .map(|item| {
                let lines: Vec<Value> = item.lines.iter().map(|line| json!({ "text": line.text, "bad": line.bad })).collect();
                json!({ "agent": item.agent.word(), "lines": lines, "files": paths_json(&item.files) })
            })
            .collect();
        said.line(json!({ "dry_run": dry, "kind": kind.word(), "uninstall": remove, "agents": agents, "ok": !bad }).to_string());
    } else {
        if dry {
            said.line("dry run: nothing is written");
        }
        for item in &told {
            for line in &item.lines {
                said.line(format!("{}{}", if line.bad { "! " } else { "" }, line.text));
            }
        }
        if dry {
            say_files(said, told.iter().flat_map(|item| item.files.iter()));
        }
        if kind == Kind::Skill && !explicit {
            said.line(skill_agents_line());
        }
    }
    Ok(i32::from(bad))
}

// ---- import: `take_in.rs` ----------------------------------------------------------------------

mod take_in;

// What a path that is not UTF-8 does to the `--json` of a command (b4886).
#[cfg(test)]
#[path = "library_cmd_json_path_tests.rs"]
mod json_path_tests;

// Each of its tests starts from a skill that was linked into the agents' folders, and a link is made without a privilege only on a Unix.
#[cfg(all(test, unix))] mod remove_tests;

#[cfg(test)]
mod remove_problem_tests;

#[cfg(test)]
mod surplus_tests;

#[cfg(test)]
mod take_in_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn home(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("cursio-library-cmd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        crate::os_fs::canonical(&path).unwrap()
    }

    fn words(line: &str) -> Vec<String> {
        crate::library::split_words(line).unwrap()
    }

    fn run(library: &Library, folders: &Folders, line: &str) -> (i32, String, String) {
        let mut said = Said::default();
        let code = run_with(library, folders, &words(line), &mut said);
        (code, said.out, said.err)
    }

    fn fixture(name: &str) -> (PathBuf, Folders, Library) {
        let home = home(name);
        for folder in [".claude", ".codex", ".cursor"] {
            std::fs::create_dir_all(home.join(folder)).unwrap();
        }
        (home.clone(), Folders::under(&home), Library::at(home.join("lib")))
    }

    #[test]
    fn the_command_line_is_taken_apart_with_values_that_start_with_a_dash_and_a_rest() {
        let opts = parse(&words("add server docs --arg -y --env=K=V --off -- npx -y x")).unwrap();
        assert_eq!(opts.words, ["add", "server", "docs"]);
        assert_eq!(opts.all("--arg"), ["-y"]);
        assert_eq!(opts.all("--env"), ["K=V"]);
        assert!(opts.has("--off") && !opts.has("--json"));
        assert_eq!(opts.rest, ["npx", "-y", "x"]);
        assert!(parse(&words("list --nope")).err().unwrap_or_default().contains("unknown option"));
        assert!(parse(&words("add prompt x --text")).err().unwrap_or_default().contains("wants a value"));
    }

    #[test]
    fn prompts_skills_and_servers_are_added_listed_shown_and_removed_and_no_secret_is_printed() {
        let (home, folders, library) = fixture("crud");
        let secret = "sk-secret-value-123";
        for line in [
            "add prompt review --text 'Review {{focus}} in the diff' --description 'Review the diff'",
            "add skill pdf --text 'Make a PDF' --description 'Make a PDF'",
        ] {
            let (code, out, err) = run(&library, &folders, line);
            assert_eq!((code, err.as_str()), (0, ""), "{line}: {out}");
        }
        let (code, out, err) = run(&library, &folders, &format!("add server docs --env TOKEN={secret} --header X-Key=zzz-header --off -- npx -y docs"));
        assert_eq!(code, 1, "a program that is started has no headers: {out} {err}");
        let (code, _, err) = run(&library, &folders, &format!("add server docs --env TOKEN={secret} -- npx -y docs"));
        assert_eq!(code, 0, "{err}");
        let (code, _, err) = run(&library, &folders, &format!("add server wiki --url https://wiki.example.com/mcp --header Authorization=Bearer-{secret}"));
        assert_eq!(code, 0, "{err}");
        // A name that is taken is not replaced unless it is asked for.
        let (code, _, err) = run(&library, &folders, "add prompt review --text again");
        assert_eq!(code, 1, "{err}");
        assert!(run(&library, &folders, "add prompt review --text again --replace").0 == 0);
        let (_, out, _) = run(&library, &folders, "list");
        assert!(out.contains("prompts (1)") && out.contains("skills (1)") && out.contains("servers (2)"), "{out}");
        // Mended to the new fact (2026-11-22): the line named an experimental flag for Gemini CLI, which a real 0.68.0 does not have, and the card's reason was reworded; this pin held the old word,
        // and holds now that the line says the card's own reason whatever it is.
        let why = Agent::Gemini.no_skills_because().expect("Gemini CLI's card says why skills do not go to it");
        assert!(out.contains("Skills go to Claude Code") && out.contains("OpenCode") && out.contains(&format!("Gemini CLI ({why})")), "{out}");
        for line in ["list --json", "show server docs", "show server docs --json", "show server wiki --json", "list servers"] {
            let (code, out, err) = run(&library, &folders, line);
            assert_eq!(code, 0, "{line}: {err}");
            assert!(!out.contains(secret) && !err.contains(secret), "{line} printed a secret: {out}");
        }
        let (_, out, _) = run(&library, &folders, "show server docs --json");
        let item: Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(item["env"]["TOKEN"], MASK);
        assert_eq!(item["args"], json!(["-y", "docs"]));
        let (_, out, _) = run(&library, &folders, "show prompt review");
        assert!(out.contains("prompt review") && out.contains("again"), "{out}");
        let (code, _, _) = run(&library, &folders, "show skill nope");
        assert_eq!(code, 1);
        for line in ["remove prompt review", "remove skill pdf", "remove server docs", "remove server wiki"] {
            assert_eq!(run(&library, &folders, line).0, 0, "{line}");
        }
        let (_, out, _) = run(&library, &folders, "list --json");
        let all: Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!((all["prompts"].as_array().unwrap().len(), all["skills"].as_array().unwrap().len(), all["servers"].as_array().unwrap().len()), (0, 0, 0));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_skill_of_one_file_says_one_file_and_one_of_two_says_two() {
        let (home, folders, library) = fixture("one_file");
        assert_eq!(run(&library, &folders, "add skill pdf --text Steps --description 'Make a PDF'").0, 0);
        // Mended to the fact that stood before this test (`library::tests::a_skill_is_written_here_or_taken_from_a_folder_and_marked_as_cursios`): a skill that Cursio writes is two files, its
        // `SKILL.md` and the marker that says it is Cursio's, and the count takes in both. The skill of one file here is one without the marker, as a folder that a person put in by hand has it.
        let (_, out, _) = run(&library, &folders, "show skill pdf");
        assert!(out.contains("2 files, "), "{out}");
        std::fs::remove_file(library.skill_dir("pdf").join(crate::library::MARKER)).unwrap();
        let (code, out, err) = run(&library, &folders, "show skill pdf");
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        assert!(out.contains("1 file, ") && !out.contains("1 files"), "{out}");
        std::fs::write(library.skill_dir("pdf").join("notes.md"), "a second file\n").unwrap();
        let (_, out, _) = run(&library, &folders, "show skill pdf");
        assert!(out.contains("2 files, "), "{out}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_value_with_no_equals_is_taken_from_the_environment_and_a_missing_one_is_said() {
        let (home, folders, library) = fixture("env");
        let (code, _, err) = run(&library, &folders, "add server docs --env CURSIO_LIBRARY_TEST_NO_SUCH_VARIABLE -- npx x");
        assert_eq!(code, 2);
        assert!(err.contains("has no value") && err.contains("CURSIO_LIBRARY_TEST_NO_SUCH_VARIABLE"), "{err}");
        assert!(library.servers().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg_attr(windows, ignore = "a symbolic link needs an administrator or Developer Mode on Windows, so the link the test makes is not made")]
    #[test]
    fn install_says_what_it_would_do_does_it_and_takes_it_back() {
        let (home, folders, library) = fixture("give");
        run(&library, &folders, "add skill pdf --text Steps --description 'Make a PDF'");
        run(&library, &folders, "add server docs --env TOKEN=abc -- npx -y docs");
        // The dry run lists the files and writes none.
        let (code, out, err) = run(&library, &folders, "install skill pdf --agent claude --dry-run");
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        assert!(out.contains("dry run") && out.contains("would link") && out.contains("files it would write"), "{out}");
        assert!(!folders.claude.join("skills").exists());
        let (code, out, _) = run(&library, &folders, "install server docs --agent cursor --dry-run");
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("would put \"docs\"") && !out.contains("abc") && out.contains("installed.toml"), "{out}");
        assert!(!folders.cursor.join("mcp.json").exists() && !library.ledger_file().exists());
        // For real, to the agents that are here: and the others are said not to be.
        let (code, out, err) = run(&library, &folders, "install skill");
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        assert!(folders.claude.join("skills/pdf/SKILL.md").is_file() && folders.codex.join("skills/pdf/SKILL.md").is_file());
        assert!(out.contains("Not to Gemini CLI") && !out.contains("Not to OpenCode"), "{out}");
        let (code, out, _) = run(&library, &folders, "install server --json");
        assert_eq!(code, 0, "{out}");
        let told: Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(told["ok"], true);
        assert!(folders.cursor.join("mcp.json").is_file() && folders.codex.join("config.toml").is_file());
        assert!(!out.contains("abc"), "no secret in what is told");
        let (_, out, _) = run(&library, &folders, "list --json");
        let all: Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(all["servers"][0]["agents"]["cursor"]["state"], "installed");
        assert_eq!(all["skills"][0]["agents"]["codex"]["state"], "installed");
        // Back.
        assert_eq!(run(&library, &folders, "uninstall server").0, 0);
        assert_eq!(run(&library, &folders, "uninstall skill").0, 0);
        assert!(!folders.cursor.join("mcp.json").exists() && !folders.codex.join("config.toml").exists());
        assert!(!folders.claude.join("skills/pdf").exists());
        // A prompt is not installed in an agent.
        assert_eq!(run(&library, &folders, "install prompt x").0, 2);
        // An agent that is not an agent.
        assert_eq!(run(&library, &folders, "install skill --agent nobody").0, 2);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn what_an_agent_has_is_listed_and_then_taken_in_and_nothing_of_the_agent_is_changed() {
        let (home, folders, library) = fixture("import");
        std::fs::create_dir_all(folders.claude.join("commands")).unwrap();
        std::fs::write(folders.claude.join("commands/fix.md"), "Fix {{bug}} please").unwrap();
        std::fs::write(folders.cursor.join("mcp.json"), "{\"mcpServers\":{\"files\":{\"command\":\"fs\",\"env\":{\"K\":\"shh-secret\"}}}}").unwrap();
        // Mended to the new fact: a list takes nothing in, and only a pick does.
        let (code, out, _) = run(&library, &folders, "import");
        assert_eq!(code, 0);
        assert!(out.contains("prompt fix") && out.contains("server files") && out.contains("nothing is taken in until you pick") && !out.contains("shh-secret"), "{out}");
        assert!(library.prompts().items.is_empty() && library.servers().unwrap().is_empty(), "with no pick nothing is taken in");
        let (code, out, _) = run(&library, &folders, "import prompt fix server files --dry-run");
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("would take prompt fix from Claude Code") && out.contains(&format!("would take server files from {}", Agent::Cursor.title())) && !out.contains("shh-secret"), "{out}");
        assert!(library.prompts().items.is_empty(), "a dry run takes in nothing");
        let (code, out, _) = run(&library, &folders, "import --agent claude --agent cursor prompt fix server files");
        assert_eq!(code, 0, "{out}");
        assert_eq!(library.prompts().items.len(), 1);
        assert_eq!(library.servers().unwrap()[0].env["K"], "shh-secret");
        assert!(!out.contains("shh-secret"));
        assert!(Path::new(&folders.claude.join("commands/fix.md")).is_file(), "the agent's own file stays");
        let _ = std::fs::remove_dir_all(&home);
    }

    /// A prompt file as a Windows editor saves it (the second pass of the audit `night_cli_contract`): Notepad, and PowerShell 5.1 with
    /// `-Encoding UTF8`, put three bytes in front of the text. A Unix editor does not, and a file that has them there keeps them.
    #[cfg(windows)]
    #[test]
    fn a_prompt_that_a_windows_editor_saved_with_its_mark_is_kept_without_the_mark() {
        let (home, folders, library) = fixture("file-mark");
        let file = home.join("notepad.md");
        std::fs::write(&file, b"\xef\xbb\xbfReview the change\r\nand say what is wrong.\r\n").unwrap();
        let from = file.display().to_string();
        assert_eq!(read_text_from(&from, std::io::empty()).ok().as_deref(), Some("Review the change\r\nand say what is wrong.\r\n"));
        // The same text from a pipe, which `type notepad.md | cursio library add prompt notepad --file -` makes.
        assert_eq!(read_text_from("-", &b"\xef\xbb\xbfReview the change\r\n"[..]).ok().as_deref(), Some("Review the change\r\n"));
        let (code, _, err) = run(&library, &folders, &format!("add prompt notepad --file '{from}'"));
        assert_eq!((code, err.as_str()), (0, ""));
        let prompt = library.prompt("notepad").unwrap();
        assert!(!prompt.body.contains('\u{feff}') && !prompt.description.contains('\u{feff}'), "{prompt:?}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_prompt_file_over_the_limit_or_that_is_a_folder_is_refused_on_every_system() {
        let (home, folders, library) = fixture("file-cap");
        let big = home.join("big.md");
        // Trailing newlines exceed MAX_PROMPT on disk even though trim_end_matches would shrink them if read whole.
        std::fs::write(&big, format!("hello{}", "\n".repeat(crate::library::MAX_PROMPT + 10))).unwrap();
        let (code, _, err) = run(&library, &folders, &format!("add prompt big --file '{}'", big.display()));
        assert_eq!(code, 1, "{err}");
        assert!(err.contains("too large") || err.contains("64 KB"), "{err}");
        // A folder is no file to read a prompt from, and nothing is added for it.
        let (code, _, err) = run(&library, &folders, &format!("add prompt folder --file '{}'", home.display()));
        assert_eq!(code, 1, "{err}");
        assert!(err.contains("regular file"), "{err}");
        assert!(library.prompts().items.is_empty(), "no prompt was added");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg(unix)]
    #[test]
    fn prompt_file_must_not_block_on_a_fifo() {
        use std::ffi::CString;
        #[cfg(unix)]
        use std::os::unix::fs::OpenOptionsExt as _;
        let (home, folders, library) = fixture("file-fifo");
        let fifo = home.join("pipe.md");
        let c_fifo = CString::new(fifo.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c_fifo.as_ptr(), 0o600) }, 0);
        let fifo_for_thread = fifo.clone();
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
        let mut out = None;
        let best = (0..3)
            .map(|_| {
                let started = std::time::Instant::now();
                out = Some(run(&library, &folders, &format!("add prompt piped --file '{}'", fifo.display())));
                started.elapsed()
            })
            .min()
            .unwrap();
        let (code, _, err) = out.unwrap();
        assert!(!unblocked.load(std::sync::atomic::Ordering::SeqCst), "add prompt --file blocked on FIFO");
        assert!(best < std::time::Duration::from_millis(250), "add prompt --file blocked on FIFO: {best:?}");
        assert_eq!(code, 1, "{err}");
        assert!(err.contains("regular file"), "{err}");
        let _ = std::fs::remove_dir_all(&home);
    }
}

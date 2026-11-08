//! The tables, the reader of the program's files and the tests of `win_rules`. What it is for, what a table says and how a file is read
//! is told in the header of the module itself, `src/win_rules.rs`.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::Path;

/// A file, how many places of a kind it has, and in a few words what they do.
type Row = (&'static str, usize, &'static str);

/// One kind of place, and where the program has it today.
struct Table {
    /// What a place is, in the words of a failure.
    what: &'static str,
    /// Why it is wrong on Windows, and what to do instead.
    why: &'static str,
    /// How many places of this kind a line of code has: the line, and the same line with comments, strings and characters blanked.
    places: fn(&str, &str) -> usize,
    /// Sorted by file, each file once.
    rows: &'static [Row],
}

const HOME: Table = Table {
    what: "a read of the HOME variable",
    why: "Windows has USERPROFILE and no HOME (Git Bash sets one); take the folder from the one function of the Windows work that asks for it",
    places: |line, code| count(line, code, "var(\"HOME\")", false) + count(line, code, "var_os(\"HOME\")", false),
    rows: &[
        ("src/acp/cli.rs", 1, "`spawn_failure_events` shows the folder of an agent that did not start as `~`"),
        ("src/acp/engine.rs", 1, "`tidy_home` shows a folder as `~` in a message"),
        ("src/agents.rs", 1, "`search_dirs` adds the places in the home folder where agents install their programs"),
        ("src/browser.rs", 1, "`candidates` passes the home folder to the search for a Chromium browser"),
        ("src/catalogue.rs", 1, "`agent_roster` looks for the nine agents on the PATH and in the home folder"),
        ("src/chat_states.rs", 1, "`room` shows the folder of an empty Thread as `~`"),
        // fix181 t1: `expand_chat_cwd` is gone; `ChatLog::folder` turns a `~` back into the home folder, from `procinfo::home()` (a test pins its own).
        ("src/chat_ui/cards.rs", 1, "`greeting` shows the folder as `~`"),
        ("src/chat_ui/newroom.rs", 1, "`room_facts` shows the folder of a Thread as `~`"),
        ("src/chat_ui/view_offers.rs", 1, "`want_skills` looks for the skills that agents keep in the home folder"),
        ("src/chat_ui/visual.rs", 1, "`save_visual` starts in the home folder when the Thread has no folder"),
        ("src/cmdblocks.rs", 1, "`shorten_cwd_for_transient` shows the folder as `~`"),
        ("src/codex_bridge.rs", 1, "`here` lists the Codex homes in which the steering sockets are looked for"),
        ("src/complete.rs", 5, "the completions run the shell with the home folder, and complete paths and aliases from it"),
        ("src/config.rs", 1, "`home` is the one home folder of Cursio's own files, with the password file as the fallback"),
        ("src/disk.rs", 1, "`git` passes the home folder to the search for the git program"),
        ("src/editor.rs", 1, "`system` looks for editors in the `Applications` of the home folder"),
        ("src/files.rs", 1, "`editors` looks for editors in the `Applications` of the home folder"),
        ("src/gitops/gh.rs", 1, "`usual_places` adds `~/.local/bin` and `~/.nix-profile/bin` to where `gh` is looked for"),
        ("src/history.rs", 1, "`Env::current` reads the home folder to find the history file of the shell"),
        ("src/machines.rs", 1, "`ssh_hosts` reads `~/.ssh/config` and `known_hosts`"),
        ("src/procinfo.rs", 1, "`home` is the home folder that the look at a process uses"),
        ("src/region.rs", 1, "`directory` keeps the pictures of a point under the home folder"),
        ("src/report.rs", 1, "`write` takes the home folder out of the text of a report"),
        ("src/settings_ui/browser_card.rs", 1, "`installed` looks for browsers in the `Applications` of the home folder"),
        ("src/theme/custom/delete.rs", 1, "`real_bin` finds `~/.Trash` of a Mac and returns nothing, before it reads HOME, on any other system"),
        ("src/vendors/dsh.rs", 1, "`has_screen` finds the home of dsh: `DSH_HOME` first, then `HOME`"),
        ("src/watch.rs", 1, "`start` refuses to listen to the whole home folder"),
        ("src/workspace.rs", 1, "`start_directory` starts the first shell in the home folder when the program was run from `/`"),
    ],
};

const COMMAND: Table = Table {
    what: "a child program started with Command::new(",
    why: "from a program with no console every child opens a console window unless it is started with CREATE_NO_WINDOW, and a script is npx.cmd, not npx; start it through the one function of the Windows work that does that",
    places: |line, code| count(line, code, "Command::new(", true),
    rows: &[
        ("src/acp/cli.rs", 2, "`start_agent_in` starts the agent's own line and `run_login_within` its sign-in line"),
        ("src/acp/engine/client_terminal.rs", 1, "`terminal_create` runs the command that the agent asked the Thread's own terminal to run (a spike no card turns on)"),
        ("src/acp/omp_rpc.rs", 1, "`spawn` starts a tool server that the session's list names"),
        ("src/acp_registry.rs", 1, "`fetch` runs `curl` for the one file of the registry of agents"),
        ("src/adapters.rs", 2, "`run_tool` runs `npm` and `warm_run` runs an installed adapter once with `--version`"),
        ("src/agents.rs", 1, "`login_shell_output` runs the person's login shell to ask what it finds"),
        ("src/asked.rs", 1, "`command_for` runs this program to ask an agent which sessions it has"),
        ("src/browser.rs", 2, "`launch` starts the Chromium browser and `ensure` starts this program as its host"),
        ("src/catalogue.rs", 2, "`output_of_binary_within` asks an agent's program for its version and `talk_within` runs its launch line"),
        ("src/chat_ui/context.rs", 1, "`fetch_with` runs `curl` for an address that a person put in the field"),
        ("src/checkpoint.rs", 1, "`command` runs the git of the checkpoint store"),
        ("src/codex_bridge.rs", 3, "`proxy_command`, `adapter_command` and `local_server_command` start Codex and its adapter"),
        ("src/complete.rs", 3, "`ask`, `ask_fish` and `ask_for_aliases` run the person's shell to complete a line"),
        ("src/config.rs", 1, "`open_settings` runs the opener of the system: `/usr/bin/open` on a Mac"),
        ("src/control/machine_list.rs", 1, "`probe_with` runs ssh to ask one Computer whether it answers and has Cursio (`cursio --build` there), as `remote` runs it"),
        ("src/disk.rs", 1, "`ask_git` runs git for everything that asks it"),
        ("src/editor.rs", 1, "`spawn` starts the person's editor"),
        ("src/files.rs", 1, "`open` runs `/usr/bin/open` to open a file or show it in the Finder"),
        ("src/firstrun.rs", 1, "`run_within` runs an agent's program for its version and whether it is signed in"),
        ("src/forward.rs", 1, "`supervise` runs ssh to forward a port"),
        ("src/gitops.rs", 1, "`run_once` runs git, or `gh` for the pull requests"),
        ("src/harness.rs", 4, "the scripted app runs this program and `/usr/sbin/screencapture`, only where `CURSIO_SCRIPT` is set"),
        ("src/import/plist.rs", 1, "`plutil_xml` runs `/usr/bin/plutil` to turn a property list into text"),
        ("src/keymap/scripts_run.rs", 1, "`run` starts the program of a key of the person's own, out of sight and off the window's thread"),
        ("src/known_bad_file.rs", 1, "`fetch` runs `curl` for the one small file of the agent versions that are known not to work"),
        ("src/limits.rs", 1, "`run_original` runs `/bin/sh -c` with the status line command that the person had before Cursio's"),
        ("src/mcp.rs", 1, "`run` starts this program, or the command of a tool server that the person's list names"),
        ("src/mcp_setup.rs", 1, "`run` runs an agent's program to add Cursio's tool server to it or take it off"),
        ("src/omp_config.rs", 1, "`run` runs the omp program that `resolve_program` found"),
        ("src/os_exec.rs", 1, "`taskkill` ends a program, or a program and all it started, with the system's own `taskkill` by its whole path and with no console window"),
        ("src/outside.rs", 1, "`proc_by_ps` runs `ps` to say what a process is"),
        ("src/plugin_build.rs", 1, "`build_plugin_dir` runs the build line of a plugin's own manifest"),
        ("src/plugin_host.rs", 1, "`apply_effects` runs the program that a plugin asked the host to run"),
        ("src/plugin_install.rs", 1, "`run_git_with` runs git to install a plugin"),
        ("src/pty.rs", 1, "`spawn_shell` runs the shell that the pane was given"),
        ("src/region.rs", 1, "`take` runs `/usr/sbin/screencapture` to take a picture of the screen"),
        ("src/remote.rs", 3, "`ssh_command`, `exec_with` and `connect_with` run ssh for a computer"),
        ("src/report.rs", 2, "`say` runs `sw_vers` or `uname`, and `write` runs `zip`"),
        ("src/server.rs", 1, "`start_daemon` starts this program as the standalone server"),
        ("src/sessions/codex.rs", 1, "`ask_database` runs `sqlite3` to read Codex's own database"),
        ("src/tailscale.rs", 1, "`run_status_json` runs the tailscale program to ask its status"),
        ("src/update_check.rs", 1, "`ask` runs `curl` for the latest release"),
        ("src/update_check/agents.rs", 1, "`fetch` runs `curl` for a page of the update check"),
        ("src/update_check/download.rs", 3, "`resolve` and `get` run `curl` for the file of a newer Cursio and for its sum, and `sum_of` runs `shasum`"),
        ("src/update_check/feed.rs", 1, "`ask_why` runs `curl` for the list of the releases of the preview channel"),
        ("src/worktree.rs", 2, "`run` runs git and `run_setup` runs the setup line of a project in a shell"),
    ],
};

const TMP: Table = Table {
    what: "a literal /tmp folder",
    why: "Windows has no /tmp; ask std::env::temp_dir()",
    places: |line, code| count(line, code, "\"/tmp\"", false) + count(line, code, "\"/tmp/", false),
    rows: &[
        ("src/codex_bridge.rs", 2, "`steer_socket_in` and `here` look for the steering sockets of Codex in `/tmp` as well as in the temp folder"),
        ("src/harness.rs", 10, "the scripted app's default files for its numbers and pictures (`/tmp/cursio-*`)"),
        ("src/term_images/files.rs", 1, "`remove_if_made_for_the_terminal` takes a file away only under a temporary folder, and `/tmp` is one of them"),
        ("src/typeahead/rank.rs", 1, "`same_folder` knows the `/private` that a Mac puts before `/tmp`, `/var` and `/etc`"),
    ],
};

const TABLES: [&Table; 3] = [&HOME, &COMMAND, &TMP];

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// How many times `pattern` is in `line` as code: its first character is the same in `code` (the line with comments, strings and
/// characters blanked), and with `word` it does not go on from a longer word (`MyCommand::new(` is not `Command::new(`).
fn count(line: &str, code: &str, pattern: &str, word: bool) -> usize {
    line.match_indices(pattern)
        .filter(|&(at, _)| {
            code.as_bytes().get(at) == line.as_bytes().get(at) && (!word || at == 0 || !is_word(line.as_bytes()[at - 1]))
        })
        .count()
}

/// A blank that takes as many bytes as the character it stands for, and keeps the line breaks, so an offset and a line number mean the
/// same in a text and in its blanked copy.
fn blank(out: &mut String, c: char) {
    match c {
        '\n' | '\r' => out.push(c),
        _ => out.extend(std::iter::repeat_n(' ', c.len_utf8())),
    }
}

/// `text` with everything that is not code blanked out: the inside of a comment, of a string (also a raw one) and of a character
/// becomes blanks, the quotes stay. The flag says the file ended in code, not inside a string or a comment, which is how a mistake of
/// this reading shows.
fn blanked(text: &str) -> (String, bool) {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut in_code = true;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                blank(&mut out, chars[i]);
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            // A block comment, which nests.
            let mut depth = 0;
            in_code = false;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        in_code = true;
                        break;
                    }
                } else {
                    blank(&mut out, chars[i]);
                    i += 1;
                }
            }
        } else if (c == 'r' || ((c == 'b' || c == 'c') && next == Some('r'))) && !(i > 0 && is_word_char(chars[i - 1])) && raw_string_at(&chars, i).is_some() {
            // r"..", r#".."#, br#".."#: the prefix and the quotes stay, the inside goes.
            let (open, hashes) = raw_string_at(&chars, i).unwrap_or((i, 0));
            out.extend(&chars[i..=open]);
            i = open + 1;
            in_code = false;
            while i < chars.len() {
                if chars[i] == '"' && (0..hashes).all(|k| chars.get(i + 1 + k) == Some(&'#')) {
                    out.push('"');
                    out.extend(std::iter::repeat_n('#', hashes));
                    i += 1 + hashes;
                    in_code = true;
                    break;
                }
                blank(&mut out, chars[i]);
                i += 1;
            }
        } else if c == '"' {
            out.push('"');
            i += 1;
            in_code = false;
            while i < chars.len() {
                match chars[i] {
                    '\\' => {
                        blank(&mut out, '\\');
                        if let Some(&escaped) = chars.get(i + 1) {
                            blank(&mut out, escaped);
                        }
                        i += 2;
                    }
                    '"' => {
                        out.push('"');
                        i += 1;
                        in_code = true;
                        break;
                    }
                    other => {
                        blank(&mut out, other);
                        i += 1;
                    }
                }
            }
        } else if c == '\'' {
            if next == Some('\\') {
                // '\n', '\'', '\u{1F600}': to the quote that closes it, after the escaped character.
                let mut end = i + 3;
                while end < chars.len() && chars[end] != '\'' && chars[end] != '\n' {
                    end += 1;
                }
                out.push('\'');
                for &inner in &chars[i + 1..end.min(chars.len())] {
                    blank(&mut out, inner);
                }
                if chars.get(end) == Some(&'\'') {
                    out.push('\'');
                    end += 1;
                }
                i = end;
            } else if chars.get(i + 2) == Some(&'\'') && next != Some('\'') {
                // 'x': one character, which may be a quote or a brace.
                out.push('\'');
                blank(&mut out, chars[i + 1]);
                out.push('\'');
                i += 3;
            } else {
                // A lifetime or a label.
                out.push('\'');
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    (out, in_code)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// If a raw string starts at `at` (`r"`, `r#"`, `br##"`, `cr"`): where its opening quote is, and how many `#` it has.
fn raw_string_at(chars: &[char], at: usize) -> Option<(usize, usize)> {
    let mut i = at + if chars[at] == 'r' { 1 } else { 2 };
    let mut hashes = 0;
    while chars.get(i) == Some(&'#') {
        hashes += 1;
        i += 1;
    }
    (chars.get(i) == Some(&'"')).then_some((i, hashes))
}

/// Whether a condition of `cfg` keeps its item out of a program built for Windows: `test`, `unix`, a `target_os` or a `target_family`
/// that is not windows, `not(windows)`, or an `all(..)` with one of them among its parts. `any(..)` and every other `not(..)` never do
/// (`any(target_os = "macos", test)` is compiled on Windows in a test build, and `not(unix)` is the Windows way itself).
fn hides(condition: &str) -> bool {
    let condition = condition.trim();
    if let Some(parts) = condition.strip_prefix("all(").and_then(|rest| rest.strip_suffix(')')) {
        let mut depth = 0;
        let mut start = 0;
        let mut hidden = false;
        for (at, c) in parts.char_indices().chain([(parts.len(), ',')]) {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    hidden |= hides(&parts[start..at]);
                    start = at + 1;
                }
                _ => {}
            }
        }
        return hidden;
    }
    if let Some(inner) = condition.strip_prefix("not(").and_then(|rest| rest.strip_suffix(')')) {
        // Only the one `not` that says "everything but Windows" keeps an item out; `not(unix)` and `not(test)` are built there.
        return matches!(inner.trim(), "windows" | "target_os = \"windows\"" | "target_family = \"windows\"");
    }
    match condition.split_once('=') {
        Some((key, value)) => matches!(key.trim(), "target_os" | "target_family") && value.trim().trim_matches('"') != "windows",
        None => condition == "test" || condition == "unix",
    }
}

/// Whether an attribute (`#[cfg(unix)]`) is a gate that keeps its item out of a program built for Windows.
fn gate_hides(attribute: &str) -> bool {
    attribute.trim().strip_prefix("#[cfg(").and_then(|rest| rest.strip_suffix(")]")).is_some_and(hides)
}

/// The next gate at or after `from`, as an offset in `code`; `text` is the same file with its strings, for the words of the attribute.
fn next_gate(text: &str, code: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(found) = code[at..].find("#[cfg(") {
        let start = at + found;
        if gate_hides(&text[start..after_bracket(code.as_bytes(), start + 1)]) {
            return Some(start);
        }
        at = start + 1;
    }
    None
}

fn skip_space(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    at
}

/// After the bracket that closes the `[` at `open`.
fn after_bracket(bytes: &[u8], open: usize) -> usize {
    let mut depth = 0;
    for (at, &byte) in bytes.iter().enumerate().skip(open) {
        match byte {
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
    }
    bytes.len()
}

/// Whether the item that starts at `at` is one of the kinds with a name (`fn`, `impl`, `mod` ..., after any `pub`), as against a field,
/// a match arm or a statement, which a `,` or a `;` ends.
fn is_item(bytes: &[u8], mut at: usize) -> bool {
    const ITEMS: [&str; 15] = ["fn", "mod", "impl", "struct", "enum", "trait", "const", "static", "type", "use", "extern", "unsafe", "async", "macro_rules", "union"];
    let word_at = |at: usize| (at..bytes.len()).find(|&k| !is_word(bytes[k])).unwrap_or(bytes.len());
    if bytes[at..].starts_with(b"pub") && word_at(at) == at + 3 {
        at = skip_space(bytes, at + 3);
        if bytes.get(at) == Some(&b'(') {
            at = skip_space(bytes, bytes[at..].iter().position(|&byte| byte == b')').map_or(bytes.len(), |close| at + close + 1));
        }
    }
    ITEMS.iter().any(|item| item.as_bytes() == &bytes[at.min(bytes.len())..word_at(at.min(bytes.len()))])
}

/// Where the item that a gate at `gate` holds ends (the offset after its last character): the gate and the attributes after it are
/// passed, then the item runs to the `;` that ends it, to the `}` that closes its first block, to the `,` that ends a field or a
/// match arm, or to the bracket of its parent that closes before any of them.
fn gated_end(code: &str, gate: usize) -> usize {
    let bytes = code.as_bytes();
    let mut at = gate;
    loop {
        at = skip_space(bytes, at);
        if bytes[at..].starts_with(b"#[") {
            at = after_bracket(bytes, at + 1);
        } else {
            break;
        }
    }
    let item = is_item(bytes, at);
    let mut depth = 0i32;
    let mut opened = false;
    for (k, &byte) in bytes.iter().enumerate().skip(at) {
        match byte {
            b'(' | b'[' => depth += 1,
            b'{' => {
                depth += 1;
                opened = true;
            }
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth < 0 {
                    return k;
                }
                if byte == b'}' && depth == 0 && opened {
                    return k + 1;
                }
            }
            b';' if depth == 0 => return k + 1,
            b',' if depth == 0 && !item => return k + 1,
            _ => {}
        }
    }
    bytes.len()
}

/// For each line of a file whether it is the program (true) or inside an item that a gate holds out of a Windows program (false).
fn program_lines(text: &str, code: &str) -> Vec<bool> {
    let count = code.lines().count();
    let mut starts = vec![0usize];
    starts.extend(code.match_indices('\n').map(|(at, _)| at + 1));
    let line_of = |at: usize| starts.partition_point(|&start| start <= at).saturating_sub(1).min(count.saturating_sub(1));
    let mut kept = vec![true; count];
    let mut from = 0;
    while let Some(gate) = next_gate(text, code, from) {
        let end = gated_end(code, gate).max(gate + 1);
        kept[line_of(gate)..=line_of(end - 1)].fill(false);
        from = end;
    }
    kept
}

/// A file of the program as the tables read it.
struct Source {
    name: String,
    text: String,
    code: String,
    kept: Vec<bool>,
}

impl Source {
    fn new(name: &str, text: &str) -> Source {
        let (code, _) = blanked(text);
        let kept = program_lines(text, &code);
        Source { name: name.to_string(), text: text.to_string(), code, kept }
    }
}

/// The modules that gates hold out whole in `file` (`#[cfg(test)] mod kit;`, `#[cfg(unix)] #[path = "x.rs"] mod y;`): the files they
/// are, as paths from the folder that has `src`, and the folders (ending in `/`) that hold what is under them.
fn gated_modules(file: &str, text: &str, found: &mut Vec<String>) {
    let (parent, stem) = (file.rsplit_once('/').map_or("", |(parent, _)| parent), file.strip_suffix(".rs").unwrap_or(file));
    let name = file.rsplit('/').next().unwrap_or(file);
    let own = if matches!(name, "main.rs" | "lib.rs" | "mod.rs") { parent } else { stem };
    let mut gated = false;
    let mut path = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with("#[cfg(") {
            gated |= gate_hides(line.find(")]").map_or(line, |end| &line[..end + 2]));
        } else if !gated || line.is_empty() || line.starts_with("//") {
            continue;
        } else if line.starts_with("#[path") {
            path = line.split('"').nth(1).map(str::to_string);
        } else if !line.starts_with("#[") {
            let rest = ["mod ", "pub mod ", "pub(crate) mod "].iter().find_map(|prefix| line.strip_prefix(prefix));
            if let Some(module) = rest.and_then(|rest| rest.strip_suffix(';')) {
                match &path {
                    Some(path) => found.push(format!("{parent}/{path}")),
                    None => found.extend([format!("{own}/{module}.rs"), format!("{own}/{module}/")]),
                }
            }
            (gated, path) = (false, None);
        }
    }
}

fn rust_files(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// Every file of the program under `root/src`: not a test (`words_test::is_test_file`), not held whole by a gate.
fn program_sources(root: &Path) -> Vec<Source> {
    let mut paths = Vec::new();
    rust_files(&root.join("src"), &mut paths);
    let files: Vec<(String, String)> = paths
        .iter()
        .filter_map(|path| {
            let name = path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/");
            fs::read_to_string(path).ok().map(|text| (name, text))
        })
        .collect();
    let mut held = Vec::new();
    for (name, text) in &files {
        gated_modules(name, text, &mut held);
    }
    files
        .iter()
        .filter(|(name, _)| !crate::words_test::is_test_file(name) && !held.iter().any(|held| held == name || (held.ends_with('/') && name.starts_with(held.as_str()))))
        .map(|(name, text)| Source::new(name, text))
        .collect()
}

/// The lines (one entry for each place, so a line with two is there twice) of each file that has places of a kind.
fn places_of(sources: &[Source], table: &Table) -> BTreeMap<String, Vec<usize>> {
    let mut found: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for source in sources {
        for (at, (line, code)) in source.text.lines().zip(source.code.lines()).enumerate() {
            if source.kept.get(at) == Some(&true) {
                (0..(table.places)(line, code)).for_each(|_| found.entry(source.name.clone()).or_default().push(at + 1));
            }
        }
    }
    found
}

/// What a table says of a tree: `wrong` is what fails the test, `lower` is a row that may go down.
#[derive(Default)]
struct Verdict {
    wrong: Vec<String>,
    lower: Vec<String>,
}

fn lines_of(lines: &[usize]) -> String {
    lines.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")
}

fn judge(table: &Table, found: &BTreeMap<String, Vec<usize>>) -> Verdict {
    let mut verdict = Verdict::default();
    for (file, lines) in found {
        match table.rows.iter().find(|(row, _, _)| *row == file.as_str()) {
            None => {
                for line in lines {
                    verdict.wrong.push(format!(
                        "{file}:{line}: {}, and {file} has no row; {}; if it has to stay, give the file a row that says why (src/win_rules/tests.rs, docs/WINDOWS.md)",
                        table.what, table.why
                    ));
                }
            }
            Some((_, most, why)) if lines.len() > *most => verdict.wrong.push(format!(
                "{file} has {} places of {} and its row allows {most} ({why}), at lines {}: {}; the tables only shrink (src/win_rules/tests.rs, docs/WINDOWS.md)",
                lines.len(),
                table.what,
                lines_of(lines),
                table.why
            )),
            Some((_, most, _)) if lines.len() < *most => verdict.lower.push(format!("lower the row of {file} from {most} to {} ({})", lines.len(), table.what)),
            Some(_) => {}
        }
    }
    for (row, most, _) in table.rows.iter().filter(|(row, _, _)| !found.contains_key(*row)) {
        verdict.lower.push(format!("take the row of {row} out: it says {most} and the file has none ({})", table.what));
    }
    verdict
}

/// The note goes to the real stderr, not through the harness's capture, so that a green run says it too.
fn say(note: &str) {
    let _ = writeln!(std::io::stderr(), "{note}");
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn the_program_has_no_new_place_that_is_wrong_on_windows_and_a_lower_count_says_so() {
    let sources = program_sources(root());
    let mut wrong = Vec::new();
    for table in TABLES {
        let verdict = judge(table, &places_of(&sources, table));
        wrong.extend(verdict.wrong);
        verdict.lower.iter().for_each(|note| say(note));
    }
    assert!(wrong.is_empty(), "{} place(s) that build on Windows and are wrong there:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_row_names_one_file_once_in_order_and_says_in_words_what_the_places_do() {
    for table in TABLES {
        let mut last = "";
        for (file, count, why) in table.rows {
            assert!(file.starts_with("src/") && file.ends_with(".rs"), "{}: `{file}` is not a file of src", table.what);
            assert!(*file > last, "{}: `{file}` is out of order or twice (the rows are sorted by file, each file once)", table.what);
            assert!(*count >= 1, "{}: the row of {file} says 0; a file with no place has no row", table.what);
            assert!(why.split_whitespace().count() >= 2, "{}: the row of {file} says why in {why:?}, which is not words", table.what);
            last = file;
        }
    }
}

/// The three numbers of `.github/windows-errors.txt`, `headless window tests`: exactly one line of three whole numbers with one space
/// between them, the shape that `release/windows/ratchet.sh` reads too.
fn numbers(text: &str) -> Result<[u64; 3], String> {
    let line = text.strip_suffix('\n').unwrap_or(text);
    let words: Vec<&str> = line.split(' ').collect();
    if line.contains('\n') || words.len() != 3 {
        return Err(format!("it must be ONE line of three numbers (headless window tests) with one space between them, and it is {text:?}"));
    }
    let mut numbers = [0u64; 3];
    for (slot, word) in numbers.iter_mut().zip(&words) {
        if word.is_empty() || !word.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("`{word}` is not a whole number"));
        }
        *slot = word.parse().map_err(|_| format!("`{word}` is too big to be a count"))?;
    }
    Ok(numbers)
}

#[test]
fn the_numbers_file_of_the_windows_check_is_one_line_of_three_whole_numbers() {
    let file = root().join(".github/windows-errors.txt");
    let text = fs::read_to_string(&file).unwrap_or_else(|why| panic!("{} cannot be read: {why}", file.display()));
    if let Err(why) = numbers(&text) {
        panic!(".github/windows-errors.txt: {why}");
    }
}

#[test]
fn the_numbers_file_is_refused_when_it_is_not_three_whole_numbers_on_one_line() {
    assert_eq!(numbers("404 424 843\n"), Ok([404, 424, 843]));
    assert_eq!(numbers("0 0 0"), Ok([0, 0, 0]));
    for bad in ["", "\n", "404 424\n", "404 424 843 1\n", "404  424 843\n", "404, 424, 843\n", "404 424 8x3\n", "404 424 -3\n", "404 424 +3\n", "404 424 3.5\n", "404\n424\n843\n", "404 424 843\n\n", " 404 424 843\n", "404 424 99999999999999999999\n"] {
        assert!(numbers(bad).is_err(), "{bad:?} is not three whole numbers on one line and was accepted");
    }
}

fn found_in(name: &str, text: &str, table: &Table) -> Vec<usize> {
    places_of(&[Source::new(name, text)], table).remove(name).unwrap_or_default()
}

#[test]
fn a_place_is_code_and_not_a_comment_a_string_a_character_or_a_longer_word() {
    let text = concat!(
        "fn f() {\n",
        "    let a = std::env::var(\"HOME\");\n",
        "    let b = std::env::var_os(\"HOME\");\n",
        "    // std::env::var(\"HOME\") in a comment\n",
        "    /// Command::new(\"git\") in a doc comment\n",
        "    let c = \"Command::new(\"; let d = '\"'; let e = Command::new(\"git\");\n",
        "    let f = MyCommand::new(1);\n",
        "    let g = format!(\"std::env::var(\\\"HOME\\\") and \\\"/tmp\\\"\");\n",
        "    /* var(\"HOME\")\n",
        "       Command::new(\"x\") */ let h = \"/tmp\";\n",
        "    let i = r#\"\n",
        "Command::new(\"in a raw string\")\n",
        "}\n",
        "\"#; let j = (\"/tmp/a\", \"/tmp\"); let k = tokio::process::Command::new(\"y\");\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &HOME), vec![2, 3]);
    assert_eq!(found_in("src/a.rs", text, &COMMAND), vec![6, 14], "{:?}", blanked(text).0);
    assert_eq!(found_in("src/a.rs", text, &TMP), vec![10, 14, 14]);
    assert_eq!(found_in("src/a.rs", "fn f() { a(var(\"HOME\"), var(\"HOME\")) }\n", &HOME), vec![1, 1], "two places on a line are two places");
}

#[test]
fn a_gate_hides_its_item_wherever_it_stands_and_nothing_after_it() {
    let text = concat!(
        "fn one() { Command::new(\"a\"); }\n",
        "#[cfg(test)]\n",
        "fn only_for_tests() {\n",
        "    Command::new(\"hidden\");\n",
        "    let raw = r#\"\n",
        "}\n",
        "\"#;\n",
        "}\n",
        "fn two() { Command::new(\"b\"); }\n",
        "struct S {\n",
        "    #[cfg(test)]\n",
        "    pub hidden: Vec<u8>,\n",
        "    shown: u8,\n",
        "}\n",
        "impl S {\n",
        "    #[cfg(all(test, feature = \"offscreen\"))]\n",
        "    pub(crate) fn fixture() -> S {\n",
        "        Command::new(\"hidden\");\n",
        "        S { hidden: Vec::new(), shown: 0 }\n",
        "    }\n",
        "    fn three() { Command::new(\"c\"); }\n",
        "}\n",
        "#[cfg(test)]\n",
        "mod declared_elsewhere;\n",
        "fn four() { Command::new(\"d\"); }\n",
        "#[cfg(any(test, feature = \"gui\"))]\n",
        "fn five() { Command::new(\"e\"); }\n",
        "#[cfg(not(test))]\n",
        "fn six() { Command::new(\"f\"); }\n",
        "#[cfg(test)]\n",
        "mod tests {\n",
        "    use super::*;\n",
        "    fn t() { Command::new(\"hidden\"); }\n",
        "}\n",
        "fn seven() { Command::new(\"g\"); }\n",
        "#[cfg(test)]\n",
        "#[allow(dead_code)]\n",
        "const HIDDEN: [(&str, u8); 2] = [(\"a\", 1), (\"b\", 2)];\n",
        "fn eight() { Command::new(\"h\"); }\n",
        "#[cfg(unix)]\n",
        "fn nine() { Command::new(\"hidden\"); }\n",
        "#[cfg(target_os = \"macos\")]\n",
        "mod mac {\n",
        "    pub fn ten() { Command::new(\"hidden\"); }\n",
        "}\n",
        "#[cfg(all(feature = \"gui\", target_os = \"macos\"))]\n",
        "fn eleven() { Command::new(\"hidden\"); }\n",
        "#[cfg(not(target_os = \"macos\"))]\n",
        "fn twelve() { Command::new(\"i\"); }\n",
        "#[cfg(windows)]\n",
        "fn thirteen() { Command::new(\"j\"); }\n",
        "#[cfg(any(target_os = \"macos\", test))]\n",
        "fn fourteen() { Command::new(\"k\"); }\n",
        "#[cfg(all(not(target_os = \"macos\"), feature = \"gui\"))]\n",
        "fn fifteen() { Command::new(\"l\"); }\n",
        "#[cfg(not(windows))]\n",
        "fn sixteen() { Command::new(\"hidden\"); }\n",
    );
    assert_eq!(found_in("src/a.rs", text, &COMMAND), vec![1, 9, 21, 25, 27, 29, 35, 39, 49, 51, 53, 55]);
}

#[test]
fn a_file_that_is_a_test_or_that_a_gate_holds_out_whole_is_not_read() {
    let tmp = std::env::temp_dir().join(format!("cursio_win_rules_tree_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let write = |name: &str, text: &str| {
        let path = tmp.join(name);
        fs::create_dir_all(path.parent().expect("a parent folder")).expect("make the folder");
        fs::write(path, text).expect("write the file");
    };
    let line = "fn f() { let _ = std::process::Command::new(\"x\"); }\n";
    write("src/main.rs", "#[cfg(test)]\nmod kit;\n#[cfg(test)]\n#[path = \"extra_tests.rs\"]\nmod extra;\nmod real;\n#[cfg(target_os = \"macos\")]\nmod mac;\n#[cfg(not(target_os = \"macos\"))]\nmod other;\n");
    write("src/real.rs", &format!("{line}#[cfg(test)]\nmod fixtures;\n#[cfg(test)]\nmod tests;\n"));
    write("src/kit.rs", line);
    write("src/mac.rs", line);
    write("src/mac/deeper.rs", line);
    write("src/other.rs", line);
    write("src/kit/deeper.rs", line);
    write("src/extra_tests.rs", line);
    write("src/real/fixtures.rs", line);
    write("src/real/fixtures/more.rs", line);
    write("src/real/tests.rs", line);
    write("src/real/tests/a.rs", line);
    write("src/real/window_tests/b.rs", line);
    write("src/real/shown.rs", line);
    let mut names: Vec<String> = program_sources(&tmp).into_iter().map(|source| source.name).collect();
    let _ = fs::remove_dir_all(&tmp);
    names.sort();
    assert_eq!(names, ["src/main.rs", "src/other.rs", "src/real.rs", "src/real/shown.rs"]);
}

#[test]
fn a_gate_keeps_an_item_out_of_windows_when_it_says_test_unix_or_an_os_that_is_not_windows() {
    for hidden in [
        "#[cfg(test)]",
        "#[cfg(unix)]",
        "#[cfg(target_os = \"macos\")]",
        "#[cfg(target_os = \"linux\")]",
        "#[cfg(all(test, feature = \"offscreen\"))]",
        "#[cfg(all(feature = \"gui\", target_os = \"macos\"))]",
        "#[cfg(all(target_os = \"macos\", not(test)))]",
        "#[cfg(all(not(test), all(unix, feature = \"gui\")))]",
        "#[cfg(not(windows))]",
        "#[cfg(not(target_os = \"windows\"))]",
        "#[cfg(target_family = \"unix\")]",
        "#[cfg(all(feature = \"gui\", not(windows)))]",
    ] {
        assert!(gate_hides(hidden), "{hidden} is not compiled on Windows and was not hidden");
    }
    for shown in [
        "#[cfg(windows)]",
        "#[cfg(target_family = \"windows\")]",
        "#[cfg(not(unix))]",
        "#[cfg(not(target_family = \"unix\"))]",
        "#[cfg(not(test))]",
        "#[cfg(not(target_os = \"macos\"))]",
        "#[cfg(target_os = \"windows\")]",
        "#[cfg(feature = \"gui\")]",
        "#[cfg(any(test, feature = \"gui\"))]",
        "#[cfg(any(target_os = \"macos\", test))]",
        "#[cfg(all(not(target_os = \"macos\"), feature = \"gui\"))]",
        "#[cfg(all(feature = \"gui\", feature = \"offscreen\"))]",
        "#[cfg_attr(test, derive(Debug))]",
        "#[derive(Debug)]",
    ] {
        assert!(!gate_hides(shown), "{shown} is compiled on Windows and was hidden");
    }
}

fn table_of(rows: &'static [Row]) -> Table {
    Table { what: "a child program", why: "it opens a window", places: |line, code| count(line, code, "Command::new(", true), rows }
}

#[test]
fn a_new_place_names_its_file_and_line_and_a_higher_count_names_the_lines() {
    let found: BTreeMap<String, Vec<usize>> = [("src/new.rs".to_string(), vec![7, 90]), ("src/old.rs".to_string(), vec![3, 4, 5])].into();
    let verdict = judge(&table_of(&[("src/old.rs", 2, "the git calls")]), &found);
    assert!(verdict.lower.is_empty());
    assert_eq!(verdict.wrong.len(), 3, "{:?}", verdict.wrong);
    assert!(verdict.wrong[0].starts_with("src/new.rs:7: ") && verdict.wrong[1].starts_with("src/new.rs:90: "), "{:?}", verdict.wrong);
    assert!(verdict.wrong[2].starts_with("src/old.rs has 3 places") && verdict.wrong[2].contains("allows 2") && verdict.wrong[2].contains("lines 3, 4, 5"), "{:?}", verdict.wrong);
}

#[test]
fn a_lower_count_passes_and_says_to_lower_the_row_and_an_empty_file_to_take_it_out() {
    let found: BTreeMap<String, Vec<usize>> = [("src/old.rs".to_string(), vec![3])].into();
    let rows: &'static [Row] = &[("src/gone.rs", 1, "a call that went"), ("src/old.rs", 2, "the git calls")];
    let verdict = judge(&table_of(rows), &found);
    assert!(verdict.wrong.is_empty(), "{:?}", verdict.wrong);
    assert_eq!(verdict.lower.len(), 2, "{:?}", verdict.lower);
    assert!(verdict.lower.iter().any(|note| note.starts_with("lower the row of src/old.rs from 2 to 1")), "{:?}", verdict.lower);
    assert!(verdict.lower.iter().any(|note| note.starts_with("take the row of src/gone.rs out")), "{:?}", verdict.lower);
    assert!(judge(&table_of(&[("src/old.rs", 1, "the git calls")]), &found).lower.is_empty(), "a count that is the row's is quiet");
}

#[test]
fn every_file_of_the_program_is_read_to_its_end_in_code_with_its_braces_balanced() {
    let mut files = Vec::new();
    rust_files(&root().join("src"), &mut files);
    let mut wrong = Vec::new();
    for file in &files {
        let Ok(text) = fs::read_to_string(file) else { continue };
        let (code, in_code) = blanked(&text);
        let name = file.strip_prefix(root()).unwrap_or(file).display();
        if !in_code {
            wrong.push(format!("{name} ends inside a string or a comment"));
        }
        if code.len() != text.len() || code.lines().count() != text.lines().count() {
            wrong.push(format!("{name}: the blanked copy is not the shape of the file"));
        }
        let depth = code.bytes().fold(0i64, |depth, byte| depth + i64::from(byte == b'{') - i64::from(byte == b'}'));
        if depth != 0 {
            wrong.push(format!("{name}: {{ and }} differ by {depth} in the code, so a string or a character was read wrongly"));
        }
    }
    assert!(wrong.is_empty(), "the reading of Rust is wrong for {} file(s):\n{}", wrong.len(), wrong.join("\n"));
}

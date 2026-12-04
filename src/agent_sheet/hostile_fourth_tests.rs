//! The fourth pass of the audit `night_hostile_sessions`: the page of an agent in Settings reads the agent's own settings file and the list of its tool servers (`Facts::read_in`), for every agent
//! that has a sheet (Gemini CLI and Antigravity are the newest), and these are files that a person, an editor, a disk or another program has had their hands on. A cell is one damage of one of
//! the two files with the other one well: nothing panics; reading changes nothing in the home; what is read is as big as the file and no more than the known cost of its kind; a file that is
//! broken is told in words (a line, never the text) and says no key of the card; and the file that is well is still shown whole.

use super::test_home::TestHome as Home;
use super::*;
use crate::testkit::matrix::Matrix;
use serde_json::json;

/// A value that stands where a real secret would be: no page says it, whatever file it is in.
const SECRET: &str = "FAKE-SECRET-VALUE-4242";

/// What a cell asks of the page for a damaged file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Expect {
    /// The file is read: its keys are said, and nothing is said of it being broken.
    Reads,
    /// The file cannot be read as it is: it is told in words, and no key is said of it.
    Broken,
    /// Either of the two, which is not a mistake (JSON that is a list, a tree that is too deep for the reader).
    Either,
}

struct Damage {
    name: String,
    /// The bytes of the file; none is a folder in the place of the file.
    bytes: Option<Vec<u8>>,
    expect: Expect,
}

fn damage(name: &str, bytes: Vec<u8>, expect: Expect) -> Damage {
    Damage { name: name.to_string(), bytes: Some(bytes), expect }
}

/// A value at a path of a tree of JSON, the objects above it made.
fn set_at(root: &mut Value, path: &[&str], value: Value) {
    let Some((first, rest)) = path.split_first() else {
        *root = value;
        return;
    };
    if !root.is_object() {
        *root = json!({});
    }
    let inner = root.as_object_mut().expect("an object").entry(*first).or_insert(Value::Null);
    set_at(inner, rest, value);
}

/// A file of settings, written in the format that the card reads it in.
fn text_of(format: FileFormat, doc: &Value) -> Option<String> {
    match format {
        FileFormat::Toml => toml::to_string(doc).ok(),
        _ => Some(serde_json::to_string_pretty(doc).expect("a tree is text")),
    }
}

/// The settings of a person who is well: the first key of the card is set to a name, and a key that no card reads holds the secret.
fn good_settings(sheet: &SettingsSheet) -> Value {
    let mut doc = json!({ "zz_secret": SECRET });
    if let Some(path) = sheet.keys.first().and_then(|key| key.paths.first()) {
        set_at(&mut doc, path, json!("model-x"));
    }
    doc
}

/// The list of servers of a person who is well: one that runs through a launcher, with the secret in its environment.
fn good_servers(shape: McpConfigShape) -> Value {
    match shape {
        McpConfigShape::OpenCodeMcp => json!({ "mcp": { "docs": { "type": "local", "command": ["npx", "-y", "docs-pkg"], "environment": { "T": SECRET } } } }),
        _ => json!({ shape.top_key(): { "docs": { "command": "npx", "args": ["-y", "docs-pkg"], "env": { "T": SECRET } } } }),
    }
}

/// The damages that any file has, whatever it is written in, made of the file as a person who is well has it.
fn common(format: FileFormat, good: &str) -> Vec<Damage> {
    let toml = format == FileFormat::Toml;
    let mut cells = vec![
        damage("the file as the person has it", good.as_bytes().to_vec(), Expect::Reads),
        damage("CRLF line ends", good.replace('\n', "\r\n").into_bytes(), Expect::Reads),
        // Only the read of Windows drops the mark (`os_fs::read_text`, pinned for a Unix in `mark_tests`): on a Unix a JSON file with it is told in words, a TOML one reads.
        damage("UTF-8 BOM before the file", [vec![0xEF, 0xBB, 0xBF], good.as_bytes().to_vec()].concat(), if toml || cfg!(windows) { Expect::Reads } else { Expect::Broken }),
        damage("empty file", Vec::new(), Expect::Reads),
        damage("a space and a newline only", b" \n".to_vec(), Expect::Reads),
        damage("cut in the middle", good.as_bytes()[..good.len() / 2].to_vec(), if toml { Expect::Either } else { Expect::Broken }),
        damage("NUL bytes only (1 MiB)", vec![0; 1 << 20], Expect::Broken),
        damage("NUL bytes after the good bytes", [good.as_bytes().to_vec(), vec![0; 4096]].concat(), Expect::Broken),
        damage("UTF-16 with a BOM", [vec![0xFF, 0xFE], good.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat(), Expect::Broken),
        damage("a Latin-1 letter in the file", [good.as_bytes()[..1].to_vec(), vec![0xE9], good.as_bytes()[1..].to_vec()].concat(), Expect::Broken),
        damage("one line of 15 MiB of one letter", vec![b'x'; 15 << 20], Expect::Broken),
        damage("the good bytes, then 15 MiB of one letter", [good.as_bytes().to_vec(), vec![b'x'; 15 << 20]].concat(), Expect::Broken),
        damage("a file of 20 MiB, more than is read", vec![b'x'; 20 << 20], Expect::Broken),
    ];
    cells.push(Damage { name: "a folder in the place of the file".into(), bytes: None, expect: Expect::Broken });
    cells
}

/// The damages of a file of JSON.
fn json_only() -> Vec<Damage> {
    let object = |text: &str| text.as_bytes().to_vec();
    vec![
        damage("a comment line before the object", object("// the person's note\n{\"zz_secret\": 1}"), Expect::Reads),
        damage("a block comment that is never closed", object("{\"zz_secret\": 1} /* the person's note"), Expect::Either),
        damage("a trailing comma", object("{\"zz_secret\": 1,}"), Expect::Reads),
        damage("single quotes", object("{'zz_secret': 1}"), Expect::Broken),
        damage("a list at the top", object("[1, 2, 3]"), Expect::Either),
        damage("a string at the top", object("\"text\""), Expect::Either),
        damage("null at the top", object("null"), Expect::Either),
        damage("a number at the top", object("7"), Expect::Either),
        damage("a lone surrogate in a string", object("{\"zz_secret\": \"\\ud800\"}"), Expect::Either),
        damage("a list nested 10,000 deep", [b"{\"zz_secret\": ".to_vec(), b"[".repeat(10_000), b"]".repeat(10_000), b"}".to_vec()].concat(), Expect::Either),
        damage("100,000 keys", {
            let mut bytes = b"{\"zz_secret\": 1".to_vec();
            for n in 0..100_000 {
                bytes.extend(format!(",\"k{n}\":{n}").bytes());
            }
            bytes.extend(b"}");
            bytes
        }, Expect::Reads),
        damage("a string of 15 MiB", [b"{\"zz_secret\": \"".to_vec(), vec![b'x'; 15 << 20], b"\"}".to_vec()].concat(), Expect::Reads),
    ]
}

/// The damages of a file of TOML.
fn toml_only() -> Vec<Damage> {
    vec![
        damage("a key twice", b"a = 1\na = 2\n".to_vec(), Expect::Broken),
        damage("a key with no value", b"a =\n".to_vec(), Expect::Broken),
        damage("a table that is never closed", b"[a\nb = 1\n".to_vec(), Expect::Broken),
        damage("inline tables nested 10,000 deep", [b"a = ".to_vec(), b"{a = ".repeat(10_000), b"1".to_vec(), b"}".repeat(10_000)].concat(), Expect::Either),
        damage("100,000 keys", {
            let mut text = String::from("zz_secret = 1\n");
            for n in 0..100_000 {
                text.push_str(&format!("k{n} = {n}\n"));
            }
            text.into_bytes()
        }, Expect::Reads),
        damage("a string of 15 MiB", [b"zz_secret = \"".to_vec(), vec![b'x'; 15 << 20], b"\"\n".to_vec()].concat(), Expect::Reads),
    ]
}

/// What a card reads, with a value of the wrong kind in every place that it is read from: the settings of the card and what it counts.
fn wrong_values(sheet: &SettingsSheet, format: FileFormat) -> Vec<Damage> {
    let mut kinds: Vec<(&str, Value)> = vec![
        ("an object", json!({})),
        ("a list", json!([1, "a"])),
        ("a number", json!(7)),
        ("a string of 1 MiB", Value::String("é".repeat(512 << 10))),
        ("true", json!(true)),
        ("a list nested 100 deep", (0..100).fold(json!(1), |inner, _| json!([inner]))),
    ];
    if format != FileFormat::Toml {
        kinds.push(("null", Value::Null));
    }
    let mut cells = Vec::new();
    for (name, value) in kinds {
        let mut doc = json!({ "zz_secret": SECRET });
        for key in sheet.keys {
            for path in key.paths {
                set_at(&mut doc, path, value.clone());
            }
        }
        for counted in sheet.counted {
            set_at(&mut doc, counted.path, value.clone());
        }
        if let Some(text) = text_of(format, &doc) {
            // The reader of TOML stops at lists that lie too deep, and the page says so in words: no file that was well read, and no panic.
            let nested = format == FileFormat::Toml && name.starts_with("a list nested");
            let expect = if nested { Expect::Either } else { Expect::Reads };
            cells.push(damage(&format!("{name} in every place that the card reads"), text.into_bytes(), expect));
        }
    }
    cells
}

/// The damages of a list of servers of the JSON shapes: entries that are not what a server is, and lists that are too long.
fn servers_only(shape: McpConfigShape) -> Vec<Damage> {
    let top = shape.top_key();
    let entry = |value: Value| json!({ top: value }).to_string().into_bytes();
    vec![
        damage("servers that are no objects", entry(json!({ "a": 1, "b": null, "c": [], "d": "x", "e": true })), Expect::Reads),
        damage(
            "servers with a command or an address of the wrong kind",
            entry(json!({ "a": { "command": 7 }, "b": { "command": ["x", 1, null] }, "c": { "url": 5 }, "d": { "command": "" }, "e": { "args": "x" }, "f": { "command": "  " }, "g": { "command": "==" }, "h": { "url": "http://@" } })),
            Expect::Reads,
        ),
        damage("the servers are a list", entry(json!([{ "command": "x" }])), Expect::Reads),
        damage("the servers are a string", entry(json!("x")), Expect::Reads),
        damage("the servers are null", entry(Value::Null), Expect::Reads),
        damage("a server whose command is 1 MiB", entry(json!({ "big": { "command": "c".repeat(1 << 20) } })), Expect::Reads),
        damage("a server whose name is 1 MiB", entry(json!({ "n".repeat(1 << 20): { "command": "x" } })), Expect::Reads),
        damage("a server whose address is 1 MiB with a login in it", entry(json!({ "u": { "url": format!("http://a:b@{}", "h".repeat(1 << 20)) } })), Expect::Reads),
        damage("a server whose command is 1 MiB of marks with no letter", entry(json!({ "m": { "command": "\u{301}".repeat(512 << 10) } })), Expect::Reads),
        damage("100,000 servers", {
            let servers: serde_json::Map<String, Value> = (0..100_000).map(|n| (format!("s{n}"), json!({ "command": "npx", "args": ["-y", format!("p{n}")] }))).collect();
            entry(Value::Object(servers))
        }, Expect::Reads),
    ]
}

/// How many times the size of a file a cell may hold at once. A file of 1 MiB or more is a known cost, said here and in the report: the page holds the text, the tree that is made of it, and for
/// a file that is no JSON the copies that the reader of JSON with comments makes (`mcp_setup::without_comments` holds the text as a list of four-byte letters, and goes round twice); it was measured at
/// seven times for a file of 15 MiB. A file of 100,000 keys or servers costs more for each byte, since a key of seven letters is a node of the tree of some hundred and fifty bytes.
fn times_for(name: &str, size: u64) -> u64 {
    if name.starts_with("100,000") {
        40
    } else if size >= 1 << 20 {
        14
    } else {
        3
    }
}

/// Where a file of the sheet is, from the home: its way from it.
struct Plan {
    vendor: VendorId,
    format: FileFormat,
    shape: Option<McpConfigShape>,
    settings: Option<PathBuf>,
    servers: Option<PathBuf>,
}

fn plan_of(vendor: VendorId) -> Option<Plan> {
    let spec = vendor.spec();
    let sheet = spec.settings_sheet?;
    let probe = Home::new("sheet-plan");
    let places = Places::under(vendor, probe.home());
    let way = |path: &Path| path.strip_prefix(probe.home()).map(Path::to_path_buf).ok();
    let settings = sheet.file.as_ref().and_then(|file| way(&file_path(file, &places.folder)));
    // Hermes Agent keeps its servers in YAML and its sheet has no settings file: this matrix writes JSON and TOML, so the cells of its list are those of `newer_cards_tests`, which write YAML.
    let servers = places.user_servers.as_deref().and_then(way).filter(|servers| Some(servers) != settings.as_ref()).filter(|_| spec.mcp_shape != Some(McpConfigShape::YamlMcpServers));
    Some(Plan { vendor, format: sheet.file.as_ref().map_or(FileFormat::Json, |file| file.format), shape: spec.mcp_shape, settings, servers })
}

/// The files that every cell begins with: both of them as a person who is well has them.
fn write_well(home: &Home, plan: &Plan, sheet: &SettingsSheet) {
    if let Some(way) = &plan.settings {
        let mut doc = good_settings(sheet);
        if plan.servers.is_none()
            && let Some(shape) = plan.shape
            && let (Some(into), Some(servers)) = (doc.as_object_mut(), good_servers(shape).as_object())
        {
            // One file holds both (Gemini's `settings.json`, Codex's `config.toml`).
            into.extend(servers.clone());
        }
        if let Some(text) = text_of(plan.format, &doc) {
            home.write(&way.to_string_lossy().replace('\\', "/"), &text);
        }
    }
    if let (Some(way), Some(shape)) = (&plan.servers, plan.shape)
        && let Some(text) = text_of(if shape == McpConfigShape::CodexToml { FileFormat::Toml } else { FileFormat::Json }, &good_servers(shape))
    {
        home.write(&way.to_string_lossy().replace('\\', "/"), &text);
    }
}

/// Every file under the home with its length and its time: a byte written, a file made or taken away, or a file written again shows, and nothing is read of a file but that.
fn listing(dir: &Path, into: &mut Vec<(PathBuf, u64, Option<std::time::SystemTime>)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        into.push((path.clone(), meta.len(), meta.modified().ok()));
        if meta.is_dir() {
            listing(&path, into);
        }
    }
}

fn cell(plan: &Plan, sheet: &SettingsSheet, damaged: &Damage, in_settings: bool) -> Result<(), String> {
    let home = Home::new("sheet-damage");
    write_well(&home, plan, sheet);
    let way = if in_settings { plan.settings.as_ref() } else { plan.servers.as_ref() }.ok_or("no such file in this card")?;
    let path = home.home().join(way);
    std::fs::create_dir_all(path.parent().ok_or("a file with no folder")?).map_err(|error| error.to_string())?;
    match &damaged.bytes {
        Some(bytes) => std::fs::write(&path, bytes).map_err(|error| error.to_string())?,
        None => {
            let _ = std::fs::remove_file(&path);
            std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
        }
    }
    let mut before = Vec::new();
    listing(home.home(), &mut before);
    let facts = Facts::read_in(plan.vendor, &Places::under(plan.vendor, home.home()), &home.project()).ok_or("no sheet")?;
    let mut after = Vec::new();
    listing(home.home(), &mut after);
    if before != after {
        return Err("reading changed what is in the home".into());
    }
    let said = format!("{facts:?}");
    if said.contains(SECRET) {
        return Err("a value that no page says is in what the page says".into());
    }
    if let Some(long) = facts.servers.iter().find(|server| server.name.chars().count() > MAX_SHOWN + 1 || server.how.chars().count() > MAX_SHOWN + 1) {
        return Err(format!("a server is said at {} and {} letters", long.name.chars().count(), long.how.chars().count()));
    }
    let file = facts.file.as_ref().ok_or("no settings file in the facts")?;
    if in_settings {
        let broken = match &file.state {
            FileState::Unreadable(words) if words.trim().is_empty() => return Err("a file that is broken is told in no words".into()),
            FileState::Unreadable(_) => true,
            FileState::Found { .. } => false,
            FileState::Missing => return Err("a file that is there is told to be missing".into()),
        };
        match (damaged.expect, broken) {
            (Expect::Reads, true) => return Err(format!("the file reads, and the page says {:?}", file.state)),
            (Expect::Broken, false) => return Err("the file is broken, and the page says it reads".into()),
            _ => {}
        }
        if broken && !facts.settings.is_empty() {
            return Err("keys are said of a file that cannot be read".into());
        }
        if !broken && facts.settings.len() != sheet.keys.len() {
            return Err(format!("{} keys said of the {} of the card", facts.settings.len(), sheet.keys.len()));
        }
        if plan.servers.is_some() && !facts.servers.iter().any(|server| server.name == "docs" && server.how == "npx docs-pkg") {
            return Err(format!("the list of servers that is well is not shown whole: {:?}", facts.servers));
        }
    } else {
        if !matches!(file.state, FileState::Found { .. }) {
            return Err(format!("the settings file that is well is said to be {:?}", file.state));
        }
        let first = facts.settings.first().and_then(|setting| setting.shown.as_deref());
        if sheet.keys.first().is_some_and(|key| !key.paths.is_empty()) && first != Some("model-x") {
            return Err(format!("the settings that are well are not shown: {first:?}"));
        }
        match (damaged.expect, facts.servers_notes.is_empty()) {
            (Expect::Reads, false) => return Err(format!("the servers read, and the page says {:?}", facts.servers_notes)),
            (Expect::Broken, true) => return Err("the servers are broken, and the page says nothing".into()),
            _ => {}
        }
        if let Some(note) = facts.servers_notes.iter().find(|note| note.trim().is_empty()) {
            return Err(format!("a list that is broken is told in no words: {note:?}"));
        }
    }
    Ok(())
}

#[test]
fn the_page_of_each_agent_reads_its_settings_and_its_servers_whatever_has_happened_to_either_file() {
    let mut matrix = Matrix::new("the page of an agent in Settings");
    for vendor in VendorId::ALL {
        let Some(plan) = plan_of(vendor) else { continue };
        let sheet = vendor.spec().settings_sheet.expect("a plan has a sheet");
        let key = vendor.spec().key;
        if plan.settings.is_some() {
            let mut damages = common(plan.format, &text_of(plan.format, &good_settings(sheet)).unwrap_or_default());
            damages.extend(if plan.format == FileFormat::Toml { toml_only() } else { json_only() });
            damages.extend(wrong_values(sheet, plan.format));
            for damaged in damages {
                let size = damaged.bytes.as_ref().map_or(0, |bytes| bytes.len() as u64);
                let label = format!("{key} settings: {}", damaged.name);
                matrix.cell_costing(&label, size, 1, times_for(&damaged.name, size), || cell(&plan, sheet, &damaged, true));
            }
        }
        if let (Some(_), Some(shape)) = (&plan.servers, plan.shape) {
            let format = if shape == McpConfigShape::CodexToml { FileFormat::Toml } else { FileFormat::Json };
            let mut damages = common(format, &text_of(format, &good_servers(shape)).unwrap_or_default());
            if format == FileFormat::Json {
                damages.extend(json_only().into_iter().filter(|damaged| !damaged.name.starts_with("100,000")));
                damages.extend(servers_only(shape));
            }
            for damaged in damages {
                let size = damaged.bytes.as_ref().map_or(0, |bytes| bytes.len() as u64);
                let label = format!("{key} servers: {}", damaged.name);
                matrix.cell_costing(&label, size, 1, times_for(&damaged.name, size), || cell(&plan, sheet, &damaged, false));
            }
        }
    }
    matrix.end();
}

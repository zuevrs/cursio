//! `cursio plugin new`: scaffolds a self-contained plugin in `~/.config/cursio/plugins/<id>/` in the language that was asked for (`Language`).
//!
//! A Rust plugin is a crate with the single-file SDK (`src/cursio_plugin.rs`), fast-compile `Cargo.toml`, pre-resolved `Cargo.lock`, starter `src/main.rs`,
//! `plugin.toml`, `.gitignore`, and `README.md`. A Python or a Node plugin is a script: `plugin.toml`, the SDK as one file (`src/cursio_plugin.py`, `.mjs`), a starter
//! (`src/main.py`, `.mjs`), `.gitignore` and `README.md`, with no `build` line, because a person who has no compiler can write one and the host starts what `run` names.
//! The three SDKs have the same host calls and events and the same stamp on their first line (`plugin_sdk_scripts` holds the probes that the tests drive them with);
//! the guide that `cursio plugin --skill` prints and the README of each plugin are put together from the parts in `plugin_scaffold_guide/`.

use crate::plugin_host::is_valid_plugin_id;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Raw source of `extensions/cursio_plugin.rs` embedded into the `cursio` binary. A `static`, so that the program holds its 75 KB once (a `const` is
/// copied into each unit of the compiler that reads it).
pub static RAW_SDK_RS: &str = include_str!("../../extensions/cursio_plugin.rs");

/// Raw source of `extensions/cursio_plugin.py`, the Python SDK, embedded into the `cursio` binary. It has the Rust SDK's host calls and the same stamp.
pub const RAW_SDK_PY: &str = include_str!("../../extensions/cursio_plugin.py");

/// Raw source of `extensions/cursio_plugin.mjs`, the Node SDK, embedded into the `cursio` binary. It has the Rust SDK's host calls (in camelCase) and the same stamp.
pub const RAW_SDK_MJS: &str = include_str!("../../extensions/cursio_plugin.mjs");

/// The starter programs of a Python and a Node plugin: what the Rust starter does, with the SDK of the language.
pub const STARTER_PY: &str = include_str!("../../extensions/plugin_starters/main.py");
pub const STARTER_MJS: &str = include_str!("../../extensions/plugin_starters/main.mjs");

/// What a plugin is written in: the template that `cursio plugin new` copies and the file of the SDK that goes with it. A plugin is a program that speaks one protocol, so the
/// language is a choice about the person's machine: Python and Node need no compiler and have nothing to build, Rust makes the smallest program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Rust,
    Python,
    Node,
}

impl Language {
    /// Every language there is a template for, the one that `plugin new` takes when none is asked for first.
    pub const ALL: [Language; 3] = [Language::Rust, Language::Python, Language::Node];

    /// The flag of `cursio plugin new` that asks for it.
    pub fn flag(self) -> &'static str {
        match self {
            Language::Rust => "--rust",
            Language::Python => "--python",
            Language::Node => "--node",
        }
    }

    /// Whether a plugin of this language is built before it runs: a Rust program is, and a script is run as it stands.
    pub fn builds(self) -> bool {
        self == Language::Rust
    }

    /// What a person calls it.
    pub fn name(self) -> &'static str {
        match self {
            Language::Rust => "Rust",
            Language::Python => "Python",
            Language::Node => "Node",
        }
    }

    /// Where the plugin keeps its copy of the SDK, below its folder (`needs` reads the stamp on its first line).
    pub fn sdk_file(self) -> &'static str {
        match self {
            Language::Rust => "src/cursio_plugin.rs",
            Language::Python => "src/cursio_plugin.py",
            Language::Node => "src/cursio_plugin.mjs",
        }
    }

    /// Where the plugin's own program is, below its folder.
    pub fn main_file(self) -> &'static str {
        match self {
            Language::Rust => "src/main.rs",
            Language::Python => "src/main.py",
            Language::Node => "src/main.mjs",
        }
    }

    /// The `run` line of the manifest. A Rust plugin runs the program that its build makes; a script is run by its interpreter, which a Windows calls `python`
    /// (the Store's `python3` there is a stub that opens the Store), and `-B` keeps Python from writing a `__pycache__` into the folder that `plugin dev` watches.
    fn run_line(self, id: &str, windows: bool) -> String {
        match self {
            Language::Rust => format!("run = [\"target/release/{id}\"]\n"),
            Language::Python => format!("run = [\"{}\", \"-B\", \"{}\"]\n", if windows { "python" } else { "python3" }, self.main_file()),
            Language::Node => format!("run = [\"node\", \"{}\"]\n", self.main_file()),
        }
    }
}

/// The edition of the crate that the scaffold writes. The SDK is a file of Cursio's own crate, which is built in edition 2024, and it holds a
/// let chain, which edition 2021 refuses: until 2026-10-29 the scaffold wrote 2021 and no plugin that `cursio plugin new` made ever built
/// (F19). A test ties this to the edition of Cursio's own `Cargo.toml`.
pub const SCAFFOLD_EDITION: &str = "2024";

/// The oldest compiler that builds the SDK and the starter: let chains are stable from Rust 1.88 (edition 2024 alone would say 1.85). Cargo
/// refuses an older compiler by this line, in its own words and before any code is read, where it would otherwise stop at the let chain with
/// an error about `let` expressions that does not say what to do.
pub const SCAFFOLD_RUST_VERSION: &str = "1.88";

/// `raw`, the source of an SDK, with its first line stamped by the `cursio` build that writes it: the number of the SDK that is embedded here (the one on its own first
/// line, which says which methods the copy has), and the build. `comment` is the line comment of the language (`//`, and `#` in Python), which the stamp begins with.
fn stamp_sdk_source(raw: &str, comment: &str) -> String {
    let version = env!("CURSIO_VERSION");
    let build = crate::build_stamp::build();
    let prefix = format!("{comment} cursio-plugin-sdk:");
    let stamped = raw.split_once('\n').and_then(|(first, rest)| Some((first.strip_prefix(prefix.as_str())?, rest)));
    let (number, rest) = match stamped {
        Some((stamp, rest)) => (stamp.split_whitespace().next().unwrap_or("1"), rest),
        None => ("1", raw),
    };
    format!("{prefix} {number} (cursio {version}, build {build})\n{rest}")
}

/// Returns `src/cursio_plugin.rs` with the first line stamped by the `cursio` build that wrote it.
pub fn stamped_sdk_rs() -> String {
    stamp_sdk_source(RAW_SDK_RS, "//")
}

/// Returns `src/cursio_plugin.py` with the first line stamped by the `cursio` build that wrote it.
pub fn stamped_sdk_py() -> String {
    stamp_sdk_source(RAW_SDK_PY, "#")
}

/// Returns `src/cursio_plugin.mjs` with the first line stamped by the `cursio` build that wrote it.
pub fn stamped_sdk_mjs() -> String {
    stamp_sdk_source(RAW_SDK_MJS, "//")
}

/// The copy of the SDK of `language` as a plugin made now carries it.
pub fn stamped_sdk(language: Language) -> String {
    match language {
        Language::Rust => stamped_sdk_rs(),
        Language::Python => stamped_sdk_py(),
        Language::Node => stamped_sdk_mjs(),
    }
}

/// Converts a kebab-case or snake_case plugin id (`open-prs`, `test_plug`) into a human-readable title (`Open Prs`, `Test Plug`).
pub fn title_from_id(id: &str) -> String {
    id.split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut word = first.to_uppercase().to_string();
                    word.push_str(chars.as_str());
                    word
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` as what stands between the quotes of a TOML string: the quote and the backslash escaped, and each control character written as an
/// escape too. A string of TOML ends at the end of its line and holds no other control character (a person's shell can hand a line break to
/// `--description`, and an agent's text can hold the byte of an escape sequence), so a text that was only quoted made a manifest that no reader read.
pub fn toml_basic(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(ch))),
            ch => out.push(ch),
        }
    }
    out
}

/// Renders the starter `plugin.toml` manifest for the Rust plugin `id`, by the name it had when Rust was the only template (what the tests of the Rust scaffold call).
#[cfg(any(test, test_support))]
pub fn render_plugin_toml(id: &str, description: &str) -> String {
    render_plugin_toml_for(id, description, Language::Rust)
}

/// Renders the starter `plugin.toml` manifest for plugin `id` in `language`: the `run` line is the program that the language's template makes or is, and only a Rust plugin has a
/// `build` line (the host builds a plugin that has one, or a `Cargo.toml`, before it starts it, and a script has neither).
pub fn render_plugin_toml_for(id: &str, description: &str, language: Language) -> String {
    let name = title_from_id(id);
    let escaped_desc = toml_basic(description);
    let run = language.run_line(id, cfg!(windows));
    let build = if language == Language::Rust { "build = [\"cargo\", \"build\", \"--release\"]\n" } else { "" };
    format!(
        r#"id = "{id}"
name = "{name}"
version = "0.1.0"
description = "{escaped_desc}"
protocol = 1
{run}{build}
[[commands]]
id = "status"
title = "{name}: Agent Status"
keywords = ["agents", "status", "{id}"]
description = "Show working agent count in a toast"

[[rail]]
id = "agents"
title = "Agents"
"#
    )
}

/// Renders the standalone `Cargo.toml` for plugin `id`.
///
/// Includes `[workspace]` so Cargo never climbs into a parent workspace and a `[profile.release]`
/// tuned for fast incremental compilation (`opt-level = 1`, `debug = 0`, `codegen-units = 16`,
/// `incremental = true`, `strip = true`). The edition and the compiler are those that the SDK needs
/// (`SCAFFOLD_EDITION`, `SCAFFOLD_RUST_VERSION`).
pub fn render_cargo_toml(id: &str) -> String {
    format!(
        r#"[package]
name = "{id}"
version = "0.1.0"
edition = "{SCAFFOLD_EDITION}"
rust-version = "{SCAFFOLD_RUST_VERSION}"

[workspace]

[dependencies]
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"

[profile.release]
opt-level = 1
debug = 0
codegen-units = 16
incremental = true
strip = true
"#
    )
}

/// Renders a pre-resolved `Cargo.lock` matching Cursio's cached `serde` and `serde_json` crates
/// so `cargo build --release --offline` succeeds without network access.
pub fn render_cargo_lock(id: &str) -> String {
    let root_pkg = format!(
        r#"[[package]]
name = "{id}"
version = "0.1.0"
dependencies = [
 "serde",
 "serde_json",
]
"#
    );
    let deps: &[(&str, &str)] = &[
        (
            "itoa",
            r#"[[package]]
name = "itoa"
version = "1.0.18"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "8f42a60cbdf9a97f5d2305f08a87dc4e09308d1276d28c869c684d7777685682"
"#,
        ),
        (
            "memchr",
            r#"[[package]]
name = "memchr"
version = "2.8.3"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "cf8baf1c55e62ffcace7a9f06f4bd9cd3f0c4beb022d3b367256b91b87513d98"
"#,
        ),
        (
            "proc-macro2",
            r#"[[package]]
name = "proc-macro2"
version = "1.0.107"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "985e7ec9bb745e6ce6535b544d84d6cd6f7ad8bd711c398938ae983b91a766d9"
dependencies = [
 "unicode-ident",
]
"#,
        ),
        (
            "quote",
            r#"[[package]]
name = "quote"
version = "1.0.47"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "1fbf4db142a473a8d80c26bbf18454ed458bf8d26c8219c331daecfdbd079001"
dependencies = [
 "proc-macro2",
]
"#,
        ),
        (
            "serde",
            r#"[[package]]
name = "serde"
version = "1.0.229"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "4148590afebada386688f18773da617792bf2ef03ffc1e4cbd2b1d45b023e0ba"
dependencies = [
 "serde_core",
 "serde_derive",
]
"#,
        ),
        (
            "serde_core",
            r#"[[package]]
name = "serde_core"
version = "1.0.229"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "67dca2c9c51e58a4791a4b1ed58308b39c64224d349a935ab5039aa360942a48"
dependencies = [
 "serde_derive",
]
"#,
        ),
        (
            "serde_derive",
            r#"[[package]]
name = "serde_derive"
version = "1.0.229"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "e7a5d71263a5a7d47b41f6b3f06ba276f10cc18b0931f1799f710578e2309348"
dependencies = [
 "proc-macro2",
 "quote",
 "syn",
]
"#,
        ),
        (
            "serde_json",
            r#"[[package]]
name = "serde_json"
version = "1.0.151"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "c841b55ecdae098c80dcae9cf767f6f8a0c2cdb3416bbef72181df4d0fe73f14"
dependencies = [
 "itoa",
 "memchr",
 "serde",
 "serde_core",
 "zmij",
]
"#,
        ),
        (
            "syn",
            r#"[[package]]
name = "syn"
version = "3.0.6"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "8593e8e72159ed2257d083c7a454a85cbf854f37a0966d8d483aff8c8a3ebcee"
dependencies = [
 "proc-macro2",
 "quote",
 "unicode-ident",
]
"#,
        ),
        (
            "unicode-ident",
            r#"[[package]]
name = "unicode-ident"
version = "1.0.26"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "d245f478577f809a851594d02313b640fb437e0bb33866753cff937863096954"
"#,
        ),
        (
            "zmij",
            r#"[[package]]
name = "zmij"
version = "1.0.23"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "29666d0abbfad1e3dc4dcf6144730dd3a3ab225bbbdac83319345b1b44ccfc1b"
"#,
        ),
    ];

    let mut entries: Vec<(&str, &str)> = deps.to_vec();
    entries.push((id, root_pkg.as_str()));
    entries.sort_by_key(|(a, _)| *a);

    let mut out = String::from("# This file is automatically @generated by Cargo.\n# It is not intended for manual editing.\nversion = 4\n\n");
    for (idx, (_, block)) in entries.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(block);
    }
    out
}

/// Renders the ~40-line starter `src/main.rs` that counts agents by state from `agent_state`
/// events, shows the count as a rail chip, and answers the `status` command with a toast and log.
pub fn render_main_rs(id: &str) -> String {
    format!(
        r#"mod cursio_plugin;

use cursio_plugin::{{Ctx, Error, Event, Init, InitReply, Plugin, RailChip, Tone}};
use std::collections::BTreeMap;

#[derive(Default)]
struct MyPlugin {{
    states: BTreeMap<u32, String>,
}}

impl MyPlugin {{
    fn working_count(&self) -> usize {{
        self.states.values().filter(|s| s.as_str() == "working").count()
    }}

    fn chip(&self) -> RailChip {{
        let n = self.working_count();
        let tone = if n > 0 {{ Tone::Accent }} else {{ Tone::Neutral }};
        RailChip::new("agents", format!("{{n}} working")).tone(tone).command("status")
    }}
}}

impl Plugin for MyPlugin {{
    fn init(&mut self, ctx: &mut Ctx, init: Init) -> Result<InitReply, Error> {{
        ctx.info(&format!("started {{}} in {{}}", init.id, init.dir))?;
        Ok(InitReply::new()
            .with_events(["agent_state", "pane_exited"])
            .with_rail_chip(self.chip()))
    }}

    fn command(&mut self, ctx: &mut Ctx, id: &str, _pane: Option<u32>) -> Result<(), Error> {{
        if id == "status" {{
            let msg = format!("{id}: {{}} working, {{}} tracked", self.working_count(), self.states.len());
            ctx.info(&msg)?;
            ctx.toast(Tone::Info, &msg, None)?;
        }}
        Ok(())
    }}

    fn event(&mut self, ctx: &mut Ctx, event: Event) {{
        match event {{
            Event::AgentState {{ pane, state, .. }} => {{
                self.states.insert(pane, state);
                let _ = ctx.rail_set(self.chip());
            }}
            Event::PaneExited {{ pane, .. }} => {{
                self.states.remove(&pane);
                let _ = ctx.rail_set(self.chip());
            }}
            _ => {{}}
        }}
    }}
}}

fn main() {{
    cursio_plugin::run(MyPlugin::default());
}}
"#
    )
}

/// The parts of the guide, in `plugin_scaffold_guide/`. A part that is one language's own has its name in its file's (`loop_python.md`); the rest is every language's, with the two places
/// that differ (`@STAMP@` in the schema, the `run` and `build` lines that stand between its two halves) written by `compose_guide`.
const INTRO_ALL: &str = include_str!("../../src/plugin_scaffold_guide/intro_all.md");
const INTRO_RUST: &str = include_str!("../../src/plugin_scaffold_guide/intro_rust.md");
const INTRO_PYTHON: &str = include_str!("../../src/plugin_scaffold_guide/intro_python.md");
const INTRO_NODE: &str = include_str!("../../src/plugin_scaffold_guide/intro_node.md");
const PICK: &str = include_str!("../../src/plugin_scaffold_guide/pick.md");
/// The part about a plugin that is Luau and pictures (`plugin_scaffold_visual`): in the whole guide and, as its own README, in the plugin that `plugin new --luau` makes.
pub const VISUAL: &str = include_str!("../../src/plugin_scaffold_guide/visual.md");
const LOOP_RUST: &str = include_str!("../../src/plugin_scaffold_guide/loop_rust.md");
const LOOP_PYTHON: &str = include_str!("../../src/plugin_scaffold_guide/loop_python.md");
const LOOP_NODE: &str = include_str!("../../src/plugin_scaffold_guide/loop_node.md");
const LOOP_TAIL: &str = include_str!("../../src/plugin_scaffold_guide/loop_tail.md");
const SCHEMA_A: &str = include_str!("../../src/plugin_scaffold_guide/schema_a.md");
const SCHEMA_B: &str = include_str!("../../src/plugin_scaffold_guide/schema_b.md");
const SDK_RUST: &str = include_str!("../../src/plugin_scaffold_guide/sdk_rust.md");
const SDK_PYTHON: &str = include_str!("../../src/plugin_scaffold_guide/sdk_python.md");
const SDK_NODE: &str = include_str!("../../src/plugin_scaffold_guide/sdk_node.md");
const ASKING: &str = include_str!("../../src/plugin_scaffold_guide/asking.md");
const LIMITS: &str = include_str!("../../src/plugin_scaffold_guide/limits.md");
const LIMITS_PYTHON: &str = include_str!("../../src/plugin_scaffold_guide/limits_python.md");
const LIMITS_NODE: &str = include_str!("../../src/plugin_scaffold_guide/limits_node.md");

/// The sentence of the schema that says where the stamp of the SDK is and what it looks like: one language's, or all three's.
fn stamp_sentence(language: Option<Language>) -> String {
    match language {
        None => "The first line of the SDK's copy (`src/cursio_plugin.rs`, `.py` or `.mjs`) is the stamp of the SDK (`// cursio-plugin-sdk: 1`, `# cursio-plugin-sdk: 1` in Python, or `1.2` with a minor)".to_string(),
        Some(Language::Python) => "The first line of `src/cursio_plugin.py` is the stamp of the SDK (`# cursio-plugin-sdk: 1`, or `1.2` with a minor)".to_string(),
        Some(language) => format!("The first line of `{}` is the stamp of the SDK (`// cursio-plugin-sdk: 1`, or `1.2` with a minor)", language.sdk_file()),
    }
}

/// The `run` and `build` lines that the schema's example shows: the language's, or for the whole guide the Rust ones and a comment that says the other two.
fn schema_run_lines(language: Option<Language>) -> String {
    match language {
        None => format!(
            "{}{}# Python: run = [\"python3\", \"-B\", \"src/main.py\"], Node: run = [\"node\", \"src/main.mjs\"]; neither has a build line.\n",
            Language::Rust.run_line("my-plugin", false),
            "build = [\"cargo\", \"build\", \"--release\"]\n"
        ),
        Some(Language::Rust) => format!("{}build = [\"cargo\", \"build\", \"--release\"]\n", Language::Rust.run_line("my-plugin", false)),
        Some(language) => language.run_line("my-plugin", false),
    }
}

/// The text of one guide: the whole one that `cursio plugin --skill` prints (every language, and how to pick), or the README of a plugin of one language, which has that language's
/// loop, schema lines, SDK and limits and none of the others'.
fn compose_guide(language: Option<Language>) -> String {
    let in_play: Vec<Language> = language.map_or_else(|| Language::ALL.to_vec(), |one| vec![one]);
    let steps_of = |one: Language| match one {
        Language::Rust => LOOP_RUST,
        Language::Python => LOOP_PYTHON,
        Language::Node => LOOP_NODE,
    };
    let mut out = String::with_capacity(32 * 1024);
    out.push_str(match language {
        None => INTRO_ALL,
        Some(Language::Rust) => INTRO_RUST,
        Some(Language::Python) => INTRO_PYTHON,
        Some(Language::Node) => INTRO_NODE,
    });
    if language.is_none() {
        out.push_str(PICK);
        out.push_str(VISUAL);
    }
    match language {
        Some(one) => out.push_str(steps_of(one)),
        None => {
            out.push_str("## The Authoring Loop\n\nSteps 1 to 3 are the language's own, and steps 4 and 5 are the same for all three.\n\n");
            for one in &in_play {
                out.push_str(&format!("### {}\n\n", one.name()));
                out.push_str(steps_of(*one).trim_start_matches("## The Authoring Loop\n\n"));
                out.push('\n');
            }
            out.push_str("### Then, in every language\n\n");
        }
    }
    out.push_str(LOOP_TAIL);
    out.push_str(SCHEMA_A);
    out.push_str(&schema_run_lines(language));
    out.push_str(&SCHEMA_B.replace("@STAMP@", &stamp_sentence(language)));
    for one in &in_play {
        out.push_str(match one {
            Language::Rust => SDK_RUST,
            Language::Python => SDK_PYTHON,
            Language::Node => SDK_NODE,
        });
    }
    out.push_str(ASKING);
    out.push_str(LIMITS);
    for one in &in_play {
        out.push_str(match one {
            Language::Rust => "",
            Language::Python => LIMITS_PYTHON,
            Language::Node => LIMITS_NODE,
        });
    }
    out
}

/// The guides, put together once: the whole one, then the README of each language in the order of `Language::ALL`.
fn guides() -> &'static [String; 4] {
    static GUIDES: OnceLock<[String; 4]> = OnceLock::new();
    GUIDES.get_or_init(|| [compose_guide(None), compose_guide(Some(Language::Rust)), compose_guide(Some(Language::Python)), compose_guide(Some(Language::Node))])
}

/// The one-page plugin authoring guide that `cursio plugin --skill` prints: how to pick a language, and the loop, the schema, the SDK and the limits of each of the three.
pub fn plugin_authoring_guide_md() -> &'static str {
    &guides()[0]
}

/// The README that a plugin of `language` is scaffolded with: the guide for that language alone.
pub fn plugin_readme_md(language: Language) -> &'static str {
    &guides()[1 + language as usize]
}

/// Scaffolds a new Rust plugin at `plugins_dir/<id>`, by the name it had when Rust was the only template (what the tests of the Rust scaffold call).
///
/// Refuses invalid plugin identifiers and refuses to overwrite an existing folder.
#[cfg(any(test, test_support))]
pub fn scaffold_plugin(
    plugins_dir: &Path,
    id: &str,
    description: Option<&str>,
) -> Result<PathBuf, String> {
    scaffold_plugin_in(plugins_dir, id, description, Language::Rust)
}

/// Scaffolds a new plugin in `language` at `plugins_dir/<id>`: the files of its template, with the SDK stamped by this build and a README that is the guide for the language.
///
/// Refuses invalid plugin identifiers and refuses to overwrite an existing folder. The id is the name of the crate and of its program in Rust, so a Rust plugin has the extra rules of
/// Cargo's names; a script's folder has no such name, and its id is only the folder's.
pub fn scaffold_plugin_in(
    plugins_dir: &Path,
    id: &str,
    description: Option<&str>,
    language: Language,
) -> Result<PathBuf, String> {
    if !is_valid_plugin_id(id) {
        return Err(format!(
            "invalid plugin id `{id}`: must be 1..=40 lowercase ASCII letters, digits, or hyphens (`[a-z0-9][a-z0-9-]{{0,39}}`)"
        ));
    }
    // `plugins\nul` is the device of that name and no folder: the plugin was never made, and what was said of it was `failed to create ...\nul\src: it is not there`. The words
    // are those of the install, which refuses the same ids for the same reason (the rule of the id is not widened for it: a catalog that lists one is still a catalog).
    if cfg!(windows) && crate::os_fs::names_a_device(id) {
        return Err(format!("plugin id `{id}` is a name that Windows keeps for a device, so no folder can be called that there"));
    }
    // The id is the name of the crate (`name = "ID"` in `Cargo.toml`), and Cargo refuses a package name that begins with a digit (`2fa`): a plugin made so is one that nothing can build.
    if language == Language::Rust && id.chars().next().is_some_and(|first| first.is_ascii_digit()) {
        return Err(format!("plugin id `{id}` begins with a digit, and it is the name of the Rust crate, which Cargo does not take so: begin it with a letter"));
    }
    // The crate makes a program of the same name (`target/release/ID`), and Cargo refuses the manifest of a crate whose program is called by the name of a folder that it keeps in
    // `target/release` (`the binary target name `deps` is forbidden, it conflicts with cargo's build directory names`): a plugin made so is one that nothing can build either.
    if language == Language::Rust && matches!(id, "build" | "deps" | "examples" | "incremental") {
        return Err(format!("plugin id `{id}` is the name of a folder that Cargo keeps in `target`, and it is the name of the program that the crate makes, which Cargo does not take so: choose another id"));
    }
    let dir = plugins_dir.join(id);
    let src_dir = dir.join("src");
    // Where a folder cannot be made the words name `src`, the folder that the crate is made in, as they always did.
    let cannot = |e: &std::io::Error| format!("failed to create {}: {}", src_dir.display(), crate::io_words::why(e));
    // The folder of the plugin is claimed in one step (`create_dir` fails where the name is taken) and never looked at first and made after: two `plugin new` of one id at one
    // instant both saw nothing and both wrote their files into one folder. The folders above it are made only where it says they are not there, and never the plugin's own.
    let mut claimed = fs::create_dir(&dir);
    if claimed.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        if let Some(above) = dir.parent() {
            fs::create_dir_all(above).map_err(|e| cannot(&e))?;
        }
        claimed = fs::create_dir(&dir);
    }
    match claimed {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(format!("plugin `{id}` already exists at {} (refusing to overwrite)", dir.display()));
        }
        Err(e) => return Err(cannot(&e)),
    }
    if let Err(e) = fs::create_dir(&src_dir) {
        let _ = fs::remove_dir(&dir);
        return Err(cannot(&e));
    }

    let desc = description
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("A Cursio plugin");

    let files: Vec<(&str, String)> = match language {
        Language::Rust => vec![
            ("plugin.toml", render_plugin_toml_for(id, desc, language)),
            ("Cargo.toml", render_cargo_toml(id)),
            ("Cargo.lock", render_cargo_lock(id)),
            (".gitignore", "target/\n".to_string()),
            ("README.md", plugin_readme_md(language).to_string()),
            (language.sdk_file(), stamped_sdk(language)),
            (language.main_file(), render_main_rs(id)),
        ],
        Language::Python | Language::Node => vec![
            ("plugin.toml", render_plugin_toml_for(id, desc, language)),
            (".gitignore", if language == Language::Python { "__pycache__/\n" } else { "node_modules/\n" }.to_string()),
            ("README.md", plugin_readme_md(language).to_string()),
            (language.sdk_file(), stamped_sdk(language)),
            (language.main_file(), if language == Language::Python { STARTER_PY } else { STARTER_MJS }.to_string()),
        ],
    };
    write_crate(&dir, &files)?;

    Ok(dir)
}

/// Writes the files of a plugin below `dir`, the folder that this call made, and where one cannot be written takes `dir` away again with what was written into it: a folder with
/// a `plugin.toml` in it and no crate is a plugin that is listed and cannot be built, and `plugin new` would then refuse its id as one that is made already.
fn write_crate(dir: &Path, files: &[(&str, String)]) -> Result<(), String> {
    let written = files.iter().try_for_each(|(rel, content)| {
        let path = dir.join(rel);
        fs::write(&path, content).map_err(|e| format!("failed to write {}: {}", path.display(), crate::io_words::why(&e)))
    });
    if written.is_err() {
        let _ = fs::remove_dir_all(dir);
    }
    written
}

#[cfg(test)]
#[path = "plugin_scaffold_claim_tests.rs"]
mod claim_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_host::parse_manifest;

    fn temp_plugins_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cursio-plugin-scaffold-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scaffold_writes_expected_files_stamps_sdk_and_refuses_existing_or_bad_id() {
        let root = temp_plugins_dir("basic");

        // Invalid ids are refused according to slice 1's rule.
        for bad in ["", "-bad", "_bad", "BadUpper", "bad$char", "a/b", "../escape"] {
            let err = scaffold_plugin(&root, bad, None).unwrap_err();
            assert!(err.contains("invalid plugin id"), "expected id error for `{bad}`, got: {err}");
        }

        let dir = scaffold_plugin(&root, "pr-watch", Some("Watches open pull requests"))
            .expect("scaffold_plugin should succeed");
        assert_eq!(dir, root.join("pr-watch"));

        // Refuses to overwrite an existing folder.
        let sentinel = dir.join("src/main.rs");
        fs::write(&sentinel, "// user edit\n").unwrap();
        let err = scaffold_plugin(&root, "pr-watch", None).unwrap_err();
        assert!(err.contains("already exists"), "got: {err}");
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "// user edit\n");

        // Restore scaffold in a second plugin to inspect all generated files.
        let dir2 = scaffold_plugin(&root, "agent-count", Some("Counts active agents")).unwrap();
        assert!(dir2.join("plugin.toml").is_file());
        assert!(dir2.join("Cargo.toml").is_file());
        assert!(dir2.join("Cargo.lock").is_file());
        assert!(dir2.join(".gitignore").is_file());
        assert!(dir2.join("README.md").is_file());
        assert!(dir2.join("src/cursio_plugin.rs").is_file());
        assert!(dir2.join("src/main.rs").is_file());

        // Check `.gitignore`.
        assert_eq!(fs::read_to_string(dir2.join(".gitignore")).unwrap(), "target/\n");

        // Check `plugin.toml` against host manifest parser.
        let manifest_raw = fs::read_to_string(dir2.join("plugin.toml")).unwrap();
        let manifest = parse_manifest(&manifest_raw, "agent-count").expect("valid plugin.toml");
        assert_eq!(manifest.id, "agent-count");
        assert_eq!(manifest.name, "Agent Count");
        assert_eq!(manifest.description, "Counts active agents");
        assert_eq!(manifest.run, vec!["target/release/agent-count".to_string()]);
        assert_eq!(
            manifest.build,
            Some(vec!["cargo".to_string(), "build".to_string(), "--release".to_string()])
        );
        assert_eq!(manifest.commands.len(), 1);
        assert_eq!(manifest.commands[0].id, "status");
        assert_eq!(manifest.rail.len(), 1);
        assert_eq!(manifest.rail[0].id, "agents");

        // Check `Cargo.toml` dependencies and fast-compile release profile.
        let cargo_raw = fs::read_to_string(dir2.join("Cargo.toml")).unwrap();
        let cargo_val: toml::Value = toml::from_str(&cargo_raw).expect("valid Cargo.toml");
        assert_eq!(cargo_val["package"]["name"].as_str(), Some("agent-count"));
        // Mended to the NEW fact (fix132 r2, F19): this pinned "2021", the edition in which the SDK's let chain never compiled, so a plugin
        // that `cursio plugin new` made did not build. `plugin_scaffold_edition_tests.rs` holds the edition to the crate's own.
        assert_eq!(cargo_val["package"]["edition"].as_str(), Some("2024"));
        assert_eq!(cargo_val["package"]["rust-version"].as_str(), Some("1.88"));
        assert!(cargo_val.get("workspace").is_some(), "must have [workspace]");
        let deps = cargo_val["dependencies"].as_table().expect("[dependencies] table");
        let dep_names: Vec<&str> = deps.keys().map(String::as_str).collect();
        assert_eq!(dep_names, vec!["serde", "serde_json"]);
        let rel = cargo_val["profile"]["release"].as_table().expect("[profile.release]");
        assert_eq!(rel["opt-level"].as_integer(), Some(1));
        assert_eq!(rel["debug"].as_integer(), Some(0));
        assert_eq!(rel["codegen-units"].as_integer(), Some(16));
        assert_eq!(rel["incremental"].as_bool(), Some(true));
        assert_eq!(rel["strip"].as_bool(), Some(true));

        // Check SDK stamp on first line of `src/cursio_plugin.rs`.
        let sdk_text = fs::read_to_string(dir2.join("src/cursio_plugin.rs")).unwrap();
        let first_line = sdk_text.lines().next().unwrap();
        // Mended to the new fact: a plugin that is made now carries the number of the SDK that its copy is, `1.1` since the method `agents_deny` (it was `1`).
        assert!(
            first_line.starts_with("// cursio-plugin-sdk: 1.1 (cursio "),
            "unexpected stamp line: {first_line}"
        );
        assert!(first_line.contains(env!("CURSIO_VERSION")));

        // Check `src/main.rs` line count (~40-60 lines) and starter contents.
        let main_text = fs::read_to_string(dir2.join("src/main.rs")).unwrap();
        let main_lines = main_text.lines().count();
        assert!(
            (30..=75).contains(&main_lines),
            "expected starter main.rs around 40-60 lines, got {main_lines}"
        );
        assert!(main_text.contains("mod cursio_plugin;"));
        assert!(main_text.contains("AgentState"));
        assert!(main_text.contains("cursio_plugin::run"));

        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
#[path = "plugin_scaffold_edition_tests.rs"]
mod edition_tests;

#[cfg(test)]
#[path = "plugin_scaffold_attrs_tests.rs"]
mod attrs_tests;

// What of a description is written in the manifest.
#[cfg(test)]
#[path = "plugin_scaffold_toml_tests.rs"]
mod toml_tests;

// What of an id that Windows keeps for a device is made.
#[cfg(test)]
#[path = "plugin_scaffold_device_tests.rs"]
mod device_tests;

// What of a crate is left where a file of it cannot be written.
#[cfg(test)]
#[path = "plugin_scaffold_stopped_tests.rs"]
mod stopped_tests;

// What of an id that Cargo does not take for the name of a crate is made.
#[cfg(test)]
#[path = "plugin_scaffold_crate_name_tests.rs"]
mod crate_name_tests;

// The template of each language: its files, its manifest, and the copy of the SDK that it carries.
#[cfg(test)]
#[path = "plugin_scaffold_languages_tests.rs"]
mod languages_tests;

// What the guides say of the wire between a plugin and the host.
#[cfg(test)]
#[path = "plugin_scaffold_wire_words_tests.rs"]
mod wire_words_tests;

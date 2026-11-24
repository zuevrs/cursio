//! `cursio plugin new`: scaffolds a self-contained Rust plugin crate in
//! `~/.config/cursio/plugins/<id>/` with the single-file SDK (`src/cursio_plugin.rs`),
//! fast-compile `Cargo.toml`, pre-resolved `Cargo.lock`, starter `src/main.rs`,
//! `plugin.toml`, `.gitignore`, and `README.md`.

use crate::plugin_host::is_valid_plugin_id;
use std::fs;
use std::path::{Path, PathBuf};

/// Raw source of `extensions/cursio_plugin.rs` embedded into the `cursio` binary.
pub const RAW_SDK_RS: &str = include_str!("../extensions/cursio_plugin.rs");

/// The edition of the crate that the scaffold writes. The SDK is a file of Cursio's own crate, which is built in edition 2024, and it holds a
/// let chain, which edition 2021 refuses: until 2026-10-29 the scaffold wrote 2021 and no plugin that `cursio plugin new` made ever built
/// (F19). A test ties this to the edition of Cursio's own `Cargo.toml`.
pub const SCAFFOLD_EDITION: &str = "2024";

/// The oldest compiler that builds the SDK and the starter: let chains are stable from Rust 1.88 (edition 2024 alone would say 1.85). Cargo
/// refuses an older compiler by this line, in its own words and before any code is read, where it would otherwise stop at the let chain with
/// an error about `let` expressions that does not say what to do.
pub const SCAFFOLD_RUST_VERSION: &str = "1.88";

/// Returns `src/cursio_plugin.rs` with the first line stamped by the `cursio` build that wrote it: the number of the SDK that is embedded here (the one on
/// its own first line, which says which methods the copy has), and the build.
pub fn stamped_sdk_rs() -> String {
    let version = env!("CARGO_PKG_VERSION");
    let build = option_env!("CURSIO_BUILD").unwrap_or("dev");
    let stamped = RAW_SDK_RS.split_once('\n').and_then(|(first, rest)| Some((first.strip_prefix("// cursio-plugin-sdk:")?, rest)));
    let (number, rest) = match stamped {
        Some((stamp, rest)) => (stamp.split_whitespace().next().unwrap_or("1"), rest),
        None => ("1", RAW_SDK_RS),
    };
    format!("// cursio-plugin-sdk: {number} (cursio {version}, build {build})\n{rest}")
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
fn toml_basic(text: &str) -> String {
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

/// Renders the starter `plugin.toml` manifest for plugin `id`.
pub fn render_plugin_toml(id: &str, description: &str) -> String {
    let name = title_from_id(id);
    let escaped_desc = toml_basic(description);
    format!(
        r#"id = "{id}"
name = "{name}"
version = "0.1.0"
description = "{escaped_desc}"
protocol = 1
run = ["target/release/{id}"]
build = ["cargo", "build", "--release"]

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

/// Long one-page plugin authoring guide written to `<plugin>/README.md` and printed by
/// `cursio plugin --skill`.
pub fn plugin_authoring_guide_md() -> &'static str {
    r#"# Writing a Cursio Plugin (Rust)

A Cursio plugin is a small standalone Rust binary in `~/.config/cursio/plugins/<id>/` that the
session server starts beside itself and talks to over `stdin` and `stdout` using newline-delimited
JSON-RPC 2.0. The single-file SDK in `src/cursio_plugin.rs` hides the wire protocol and gives you
typed callbacks, host calls, and declarative `tsp` surface builders.

## The Authoring Loop

1. **Scaffold once**:
   ```sh
   cursio plugin new <id> --description "What this plugin does"
   ```
   This creates `~/.config/cursio/plugins/<id>/` with `plugin.toml`, `Cargo.toml`, `Cargo.lock`,
   `src/cursio_plugin.rs`, and `src/main.rs`. The plugin starts **Off**.
2. **Edit `plugin.toml` and `src/main.rs`**:
   Keep `serde` and `serde_json` as the only dependencies so builds stay fast and offline.
   The scaffold is Rust edition 2024 with `rust-version = "1.88"`: it needs Rust 1.88 or newer, and
   an older Cargo refuses it (`rustup update` brings a newer one).
3. **Build and inspect compiler errors**:
   ```sh
   cursio plugin build <id>
   ```
   Prints at most the first 40 lines of compiler errors (`file:line:col`) and writes the full output
   to `<data_dir>/plugins/<id>/build.log`.
4. **Reload or watch**:
   - If the plugin is already enabled: `cursio plugin reload <id>`
   - Or run `cursio plugin dev <id>` to watch `src/`, `Cargo.toml`, and `plugin.toml`, rebuild on
     every save, and reload automatically when enabled.
   - Read runtime logs with `cursio plugin logs <id>`. `cursio plugin doctor` says why a plugin is not
     running: after a failed build it names the `build.log` and says to fix the source and run
     `cursio plugin build <id>` again; a build that could not even start (no Rust) says what was missing.
   - A plugin that the person turned on stops with **Needs approval** when its `plugin.toml` or the
     program that `run` names changes, and a build changes the program. `reload` says so; ask the
     person to turn it on again (step 5).
5. **Ask the person to turn it on**:
   Cursio's own commands keep an agent from turning a plugin on: `cursio plugin enable <id>`
   refuses inside an agent pane (`$CURSIO_PANE`) and asks for a terminal, and the person turns it
   on in **Settings -> Plugins** in the Cursio window or by running that command in their own
   terminal outside any agent pane. You must not look for another way round it. Tell the user
   how to enable it and remind them: *turn on only plugins you wrote or trust*.

## `plugin.toml` Schema

```toml
id = "my-plugin"
name = "My Plugin"
version = "0.1.0"
description = "Short summary shown in Settings -> Plugins"
protocol = 1
run = ["target/release/my-plugin"]
build = ["cargo", "build", "--release"]
# Optional: plain words for what the plugin uses; the Turn on card shows them as "Declares: ..." (declared, not enforced), but "places", which Cursio keeps (below).
capabilities = ["panes.read", "ui.rail"]
# Optional: the lowest Cursio build it runs on; Turn on refuses an older Cursio and says which one is needed.
engines = { cursio = "0.1.0-alpha.1" }
# Optional: the plugin is asked at the end of an agent's turn (`turn.check`) and may HOLD Done with a reason; it can never allow anything.
checks_turns = true

[[commands]]
id = "sync"
title = "My Plugin: Sync"
keywords = ["sync"]
description = "Optional palette subtitle"

[[rail]]
id = "status"
title = "Status"

[[panels]]
id = "overview"
title = "Overview"

[[settings]]
key = "repo"
kind = "text" # "switch" | "number" | "text" | "choice"
title = "Repository"
default = "owner/repo"
```

`capabilities` is optional: up to 24 plain words (lower case, digits, `.`, `-`, `_`, from a letter) for what the plugin uses. The Turn on card
shows them as `Declares: ...` and says they are declared, not enforced: Cursio checks none of them, so do not rely on them for safety, but one.

`places` is the word that Cursio keeps. A plugin that fills a place of the window (the chip by a pane's title with `ui.place.set`, the ground behind an empty Thread with `[[backgrounds]]`)
must have written `capabilities = ["places"]`: without it `ui.place.set` is refused with `permission_denied` (taking a chip away too) and its scenes are left out. The Turn on card shows it as
`Places: ...` and says it is declared, enforced, and Settings -> Places lists every place with the shape of its data and its limits. A plugin that adds the word is turned on again.

`engines` is optional too, and goes above the first table: `engines.cursio` is the lowest Cursio build the plugin runs on (a version such as `0.1.0-alpha.1`). Turn on refuses an older Cursio and says which
one is needed. The first line of `src/cursio_plugin.rs` is the stamp of the SDK (`// cursio-plugin-sdk: 1`, or `1.2` with a minor): a stamp that is not a number,
or one newer than the SDK this Cursio has, is refused at Turn on in words.

`checks_turns = true` is optional and goes above the first table: the host asks the plugin `turn.check` (`{ pane, ts, agent, cwd, summary, changed }`: the agent's
last words, at most 2,000 characters, and the files the turn changed, at most 200) when an agent's turn ends, together with every other plugin that checks, and
the plugin answers `{ "verdict": "pass" | "hold" | "ask", "reason": "at most 200 characters" }` within two seconds. `hold` keeps the turn from being Done: the pane says
`Needs you`, `Held by <plugin>: <reason>`, and only the person's `Done anyway` lets it go; `ask` is a hold that also asks `Done?` in the Thread, with `Done anyway` and
`Tell the agent`. Any other answer, a late one, a crash and a plugin that is off are a `pass` and show nothing. A plugin can never allow an agent's permission ask,
mark a turn done or release a hold, and one that held three turn ends of a pane in a row is no longer asked about that pane. The Turn on card says `Checks a turn at
its end: can hold Done, never allow`, and a plugin that adds the key is turned on again.

## SDK Quick Reference (`src/cursio_plugin.rs`)

Implement `cursio_plugin::Plugin` and pass your struct to `cursio_plugin::run(...)`:

- **`init(&mut self, ctx: &mut Ctx, init: Init) -> Result<InitReply, Error>`**:
  Subscribe to workspace events (`"pane_started"`, `"pane_exited"`, `"agent_state"`,
  `"subagent_wake"`, `"command_started"`, `"command_finished"`, `"cwd_changed"`) and return initial
  rail chips, dynamic commands, or panels.
- **`command(&mut self, ctx: &mut Ctx, id: &str, pane: Option<u32>) -> Result<(), Error>`**:
  Handle a palette command or rail chip click.
- **`event(&mut self, ctx: &mut Ctx, event: Event)`**:
  React to subscribed workspace events.
- **Host calls on `Ctx`**:
  - `ctx.host_info()`, `ctx.settings()`
  - `ctx.panes_list()`, `ctx.panes_focused()`, `ctx.panes_read(pane, lines)`,
    `ctx.panes_send(pane, text, enter)`, `ctx.panes_keys(pane, keys)`,
    `ctx.panes_spawn(SpawnOpts::new())`, `ctx.panes_close(pane, subtree)`
  - `ctx.agents_start(AgentStartOpts::new(agent, prompt))`, `ctx.agents_prompt(pane, text)`,
    `ctx.agents_wait(opts)`, `ctx.agents_answer(pane, option, label)`, `ctx.agents_roster()`,
    `ctx.agents_explain(pane)`, `ctx.agents_deny(pane)` (the one answer a plugin may give at a
    helper's permission ask: the agent's own No)
  - `ctx.kv_get(key)`, `ctx.kv_get_str(key)`, `ctx.kv_get_i64(key)`, `ctx.kv_set(key, val)`,
    `ctx.kv_delete(key)` (stored in `<data_dir>/plugins/<id>/kv.json`, 256 KiB cap)
  - `ctx.info(msg)`, `ctx.warn(msg)`, `ctx.error(msg)` (written to `<data_dir>/plugins/<id>/log.txt`)
  - `ctx.toast(Tone::Info, title, sub)`, `ctx.rail_set(chip)`, `ctx.rail_clear(id)`,
    `ctx.panel_set(id, title, Doc::new(root))`, `ctx.open(path_or_url)`
  - `ctx.call_raw("ui.input", json!({ "title": "Branch name" }))` and `ctx.call_raw("ui.pick", json!({ "title": "Which one?", "items": [..] }))` ask the person a question
    (see **Asking the person** below)
- **Declarative surfaces (`Doc` & `Node`)**:
  Build panels out of Cursio's native `tsp` blocks: `Node::col`, `Node::row`, `Node::card`,
  `Node::section`, `Node::text`, `Node::md`, `Node::code`, `Node::diff`, `Node::kv`, `Node::badge`,
  `Node::list`, `Node::item`, `Node::tabs`, `Node::input`, `Node::status`, `Node::spinner`,
  `Node::progress`, `Node::rule`, `Node::spacer`.

## Asking the person

A command that needs an argument, or a task that must know which of several, can ask the person while it runs. The question is drawn in the one search of the Cursio window, one at a time, and the call
waits for the answer (your `command` callback is blocked in it, and the events meant for you wait behind it):

- `ui.input { title, placeholder?, value?, confirm?, timeout? }` answers `{ value }`: one line of text. `title` is the question; `value` is what the line holds to begin with; `confirm` is what Enter does, in a word or two.
- `ui.pick { title, items, multiple?, allow_other?, placeholder?, value?, confirm?, timeout? }` answers `{ ids, text? }`. `items` are at most 2,000, each a plain string or
  `{ id, title?, subtitle?, icon?, detail?, selected? }` (an id is yours and each is used once). With `multiple` the person ticks rows and finishes; with `allow_other` the words that they type in place of a row
  come back as `text`. You are never given an id that you did not offer.
- `timeout` is in seconds: 300 when you give none, at most 3600. While the person is asked, your own 2-second budgets stop.
- A command that the person runs (a button, a row of the search) is told as done once your question is open, so nothing waits for the person. A tool (an agent's call) and a `[[cli]]` command have a caller that waits
  only as long as its own limit (a tool: its `timeout_ms` and two seconds; a CLI command: five seconds): a question asked inside one that is not answered by then is still open for the person, but the caller has
  been told that it timed out. Ask in a command, not in a call that must answer quickly.
- When there is no answer the call is an error whose code is one of `cancelled` (the person closed it), `timeout`, `no_client` (no window is attached: an Automation that runs with no window gets this, so
  have a way out), `unsupported` (no window here can draw a question), `busy` (a question is open already: one at a time, of all plugins) and `failed`. Treat all six as "no answer", never as a yes.
- A question changes nothing by itself and is never an approval: it asks for words, and what you do with them is yours.

## Limits & Rules

- **Budgets**: each `init` or `command` call has a **2 s** timeout; each JSON line is at most
  **256 KiB**; resident memory is capped at **64 MiB**; events are rate-limited to **20/s** (`agent_state`
  bursts coalesce over 250 ms); **3 failures within 60 s** trip the circuit breaker to `Failed`.
- **Scrubbed environment**: plugins run with a clean environment. Secret keys (`ANTHROPIC_API_KEY`,
  `OPENAI_API_KEY`, `GITHUB_TOKEN`, etc.) are stripped unless the user explicitly lists them in
  `[plugin.<id>] env = ["GITHUB_TOKEN"]` in `~/.config/cursio/config.toml`.
- **Ownership & safety**: a plugin may only send keys to or close panes it spawned itself. Never
  start other coding agents (`agents_start`) unless the user explicitly asked for it in words, and
  never open pseudo-terminals (`pty`) inside a plugin.
"#
}

/// Scaffolds a new Rust plugin at `plugins_dir/<id>`.
///
/// Refuses invalid plugin identifiers and refuses to overwrite an existing folder.
pub fn scaffold_plugin(
    plugins_dir: &Path,
    id: &str,
    description: Option<&str>,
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
    if id.chars().next().is_some_and(|first| first.is_ascii_digit()) {
        return Err(format!("plugin id `{id}` begins with a digit, and it is the name of the Rust crate, which Cargo does not take so: begin it with a letter"));
    }
    // The crate makes a program of the same name (`target/release/ID`), and Cargo refuses the manifest of a crate whose program is called by the name of a folder that it keeps in
    // `target/release` (`the binary target name `deps` is forbidden, it conflicts with cargo's build directory names`): a plugin made so is one that nothing can build either.
    if matches!(id, "build" | "deps" | "examples" | "incremental") {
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

    let files: [(&str, String); 7] = [
        ("plugin.toml", render_plugin_toml(id, desc)),
        ("Cargo.toml", render_cargo_toml(id)),
        ("Cargo.lock", render_cargo_lock(id)),
        (".gitignore", "target/\n".to_string()),
        ("README.md", plugin_authoring_guide_md().to_string()),
        ("src/cursio_plugin.rs", stamped_sdk_rs()),
        ("src/main.rs", render_main_rs(id)),
    ];
    write_crate(&dir, &files)?;

    Ok(dir)
}

/// Writes the files of a crate below `dir`, the folder that this call made, and where one cannot be written takes `dir` away again with what was written into it: a folder with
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
        assert!(first_line.contains(env!("CARGO_PKG_VERSION")));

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


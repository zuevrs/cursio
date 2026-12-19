//! `cursio plugin`: inspect, approve, enable, disable, reload, and diagnose plugins kept by
//! the session server. With `--machine NAME` it runs on another computer (`main.rs` routes it).

use crate::config::{self, Config};
use crate::config_edit;
use crate::control::{self, Args};
use crate::plugin_host::{self, ApprovalStore, Budgets, Engine};
use crate::plugin_install::UpdateOutcome;
use crate::plugin_proto::{BuildStatus, PluginStatus, PluginSummary};
use crate::plugin_scaffold::Language;
use crate::server::Line;
use crate::wire::{Reply, Request};
use std::io::{IsTerminal, Write};

pub(crate) const USAGE: &str = "\
usage: cursio plugin list [--json]
           the plugins in ~/.config/cursio/plugins, and how each stands
       cursio plugin enable ID
           approve and turn a plugin on (it refuses in an agent pane and asks for the id typed in a terminal)
       cursio plugin disable ID
           turn a plugin off
       cursio plugin remove ID
           stop a plugin and delete its folder, approval, settings and data (it refuses in an agent pane and asks for the id typed in a terminal)
       cursio plugin reload ID
           restart a plugin that is on and approved
       cursio plugin logs ID [-n COUNT]
           the last lines of a plugin's log (the last 50 by default)
       cursio plugin doctor [--json]
           what is wrong with each plugin that is not running
       cursio plugin check DIR [--call NAME [--with JSON]] [--json]
           load the plugin in a folder and draw it once, changing nothing of yours (Luau code is run, a program is not); ends with 1 when anything is wrong
       cursio plugin theme export ID [--scene SCENE]... [--name TEXT] [--out FILE] [--force]
           say what sharing the scenes of a plugin as one theme file would hold and leave behind (never code); it writes the file only where --out says
       cursio plugin theme check FILE
           say what a theme file holds and what it leaves out; writes nothing
       cursio plugin theme import FILE [--yes]
           add a theme file as a plugin of its own, switched off; without --yes it only says what it would add, and it refuses --yes in an agent pane
       cursio plugin new ID [--rust | --python | --node | --luau] [--description TEXT]
           scaffold a new plugin in ~/.config/cursio/plugins/ID: a Rust program (the default, built with cargo), or a Python 3.8+ or a Node 18+ script (run as it is, nothing to build), or with --luau Luau code and the pictures of a first scene for how the window looks (it runs in the window and starts no program)
       cursio plugin build ID [--release] [--json]
           build a plugin in a scrubbed environment and print compiler diagnostics (a script has nothing to build and says so)
       cursio plugin dev ID
           watch src/, Cargo.toml and plugin.toml, rebuild on change and reload when on (a script is only reloaded)
       cursio plugin install SOURCE [--ref REF] [--build]
           install a plugin from a git URL, owner/repo, folder, or catalog name (always OFF)
       cursio plugin update ID | --all
           snapshot, fetch, rebuild and reload a plugin (rolls back on build or 20s startup failure)
       cursio plugin rollback ID
           restore the newest snapshot of a plugin
       cursio plugin outdated [--json]
           check each installed plugin with a source.json against its remote
       cursio plugin search [WORDS...] [--json] [--refresh]
           search configured [plugins] catalogs (by name, id, tags and description)
       cursio plugin --skill
           print the plugin authoring guide for coding agents
       cursio plugin run ID NAME [ARGS...] [--json]
           run a CLI subcommand (`[[cli]]`) of an enabled, running plugin
       any of them: --machine NAME, on another computer

A plugin is a folder in ~/.config/cursio/plugins/<id> with a plugin.toml and a
program that speaks Cursio's plugin protocol over standard input and output, or
(kind = \"luau\") Luau code that runs in the window and starts no program.
Cursio's own commands keep an agent from turning a plugin on (`cursio plugin
enable` refuses in an agent pane and asks for the id typed in a terminal, and
Settings -> Plugins in the window has a card of its own for it). An agent runs
as you, so turn on only plugins you wrote or trust.
";

/// What `cursio plugin help` says on this system. `USAGE` is what a Mac and a Linux read, with the folder of the plugins as they have it; a PC has it in `%APPDATA%\cursio`
/// (`os_paths::config_dir`), with the separator of Windows, as the help of the program says it (`win_help`). The system is a value, so that a test reads both.
pub(crate) fn usage_on(windows: bool) -> String {
    let mut text = USAGE.to_string();
    if windows {
        for (mac, pc) in [
            ("~/.config/cursio/plugins/<id>", r"%APPDATA%\cursio\plugins\<id>"),
            ("~/.config/cursio/plugins/ID", r"%APPDATA%\cursio\plugins\ID"),
            ("~/.config/cursio/plugins,", r"%APPDATA%\cursio\plugins,"),
        ] {
            text = text.replace(mac, pc);
        }
    }
    text
}

pub type Subcommand = fn(&[String]) -> Result<i32, String>;

/// Subcommand dispatch table. Subsequent plugin slices (`new`, `build`, `dev`, `run`,
/// `install`, `update`, `rollback`) append entries here without editing existing arms.
pub const SUBCOMMANDS: &[(&str, Subcommand)] = &[
    ("list", list),
    ("enable", enable),
    ("disable", disable),
    ("reload", reload),
    ("logs", logs),
    ("doctor", doctor),
    ("new", new_plugin),
    ("build", build_plugin),
    ("dev", dev_plugin),
    ("run", run),
    ("install", install_plugin_cmd),
    ("update", update_plugin_cmd),
    ("rollback", rollback_plugin_cmd),
    ("outdated", outdated_plugin_cmd),
    ("search", search_plugin_cmd),
    ("remove", remove_plugin_cmd),
    ("check", check_plugin_cmd),
    ("theme", crate::thread_theme::cli::command),
];

pub fn command(args: &[String]) -> i32 {
    let usage = usage_on(crate::win_help::here());
    let Some(first) = args.first().map(String::as_str) else {
        eprint!("{usage}");
        return 2;
    };
    if matches!(first, "--help" | "-h" | "help") {
        print!("{usage}");
        return 0;
    }
    if first == "--skill" {
        print!("{}", crate::plugin_scaffold::plugin_authoring_guide_md());
        return 0;
    }
    let result = match SUBCOMMANDS.iter().find(|(name, _)| *name == first) {
        Some((_, handler)) => handler(&args[1..]),
        None => Err(format!("`{first}` is not a `cursio plugin` command\n\n{usage}")),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("cursio: {message}");
            1
        }
    }
}

/// The most chars of one cell of `table` that a terminal is given: more than any line of ours says, so that no sentence of ours is cut, and far
/// fewer than a catalog or a manifest could put in one.
const TABLE_CELL_AT_MOST: usize = 1_000;

/// Lines in columns: every cell but the last of a row is as wide as the widest of its column, and two spaces more. A cell is text that a
/// plugin's folder, a catalog or a remote said, so it is made fit for a terminal first (`plugin_proto::shown`): an escape, a line break or a
/// mark that turns the text round would otherwise draw over the other rows or make a row that no plugin has. A width is in the cells that the letters take on a terminal (a wide letter, a
/// Japanese one or a flag, is two; a mark that sits on the letter before it is none), as the table of `cursio schedule` has it, and not in `char`s.
fn table(rows: &[Vec<String>]) -> String {
    let fit: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.iter().map(|cell| crate::plugin_proto::shown(cell, TABLE_CELL_AT_MOST)).collect())
        .collect();
    let rows = fit.as_slice();
    let cells = |text: &str| unicode_width::UnicodeWidthStr::width(text);
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|column| {
            rows.iter()
                .filter_map(|row| row.get(column))
                .map(|cell| cells(cell.as_str()))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut out = String::new();
    for row in rows {
        let mut line = String::new();
        for (column, cell) in row.iter().enumerate() {
            line.push_str(cell);
            if column + 1 < row.len() {
                line.push_str(&" ".repeat(widths[column] - cells(cell.as_str()) + 2));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Computes plugin summaries directly from disk when the session server is not reachable.
pub fn local_summaries() -> Vec<PluginSummary> {
    let plugins_dir = config::plugins_dir();
    let data_dir = config::data_dir();
    let (cfg, _) = Config::load();
    let discovered = crate::plugin_included::Roots::of(&plugins_dir).discover();
    let approvals = ApprovalStore::load(&data_dir);
    let enabled = cfg.enabled_plugins_set();
    let user_configs = cfg.plugin_user_configs();
    let mut engine = Engine::new(
        Budgets::default(),
        data_dir,
        None,
        plugin_host::is_safe_mode(),
    );
    let _ = engine.sync(discovered, &enabled, &approvals, &user_configs, std::time::Instant::now());
    engine.summaries()
}

/// Queries the session server for the current plugin list, falling back to local discovery if no server can be reached.
pub fn summaries_now(start_server: bool) -> Vec<PluginSummary> {
    if let Ok(mut line) = Line::open(start_server)
        && let Ok(Reply::Plugins { plugins }) = line.call(&Request::PluginList)
    {
        return plugins;
    }
    local_summaries()
}

fn status_text(status: &PluginStatus) -> String {
    match status {
        PluginStatus::Off => "off".to_string(),
        PluginStatus::Running => "running".to_string(),
        PluginStatus::Building => "building".to_string(),
        PluginStatus::NeedsApproval => "needs approval".to_string(),
        PluginStatus::SafeMode => "safe mode".to_string(),
        PluginStatus::Failed(reason) => format!("failed: {reason}"),
        PluginStatus::Invalid(reason) => format!("invalid: {reason}"),
    }
}

/// What is wrong with the last build of a plugin, when something is. It is read from the record that `cursio plugin build` (and a turn-on)
/// writes to `build.json`, never found out by building again: a plugin that was never built (`not built`) and one whose build went well
/// are not in trouble, and a record with no state that says it did not go well is a failed build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BuildTrouble {
    Failed,
    TimedOut,
}

fn build_trouble(last: Option<&BuildStatus>) -> Option<BuildTrouble> {
    let last = last?;
    match last.state.as_deref() {
        _ if last.ok => None,
        Some("not built") => None,
        Some("timeout") => Some(BuildTrouble::TimedOut),
        _ => Some(BuildTrouble::Failed),
    }
}

/// The STATUS of a plugin in `list` and `doctor`: `off` says nothing of a plugin that cannot be turned on because its last build failed
/// (fix132 r3, F20: `off` there sent a person to `enable`, which builds it again and fails again), so for such a plugin it is `build failed`.
/// Every other status is `status_text`'s, and the JSON keeps `status` and `build` as they were.
pub(crate) fn status_words(p: &PluginSummary) -> String {
    match (&p.status, build_trouble(p.last_build.as_ref())) {
        (PluginStatus::Off, Some(BuildTrouble::Failed)) => "build failed".to_string(),
        (PluginStatus::Off, Some(BuildTrouble::TimedOut)) => "build timed out".to_string(),
        _ => status_text(&p.status),
    }
}

/// Formats `PluginSummary` items as a pretty JSON string for `cursio plugin list --json`.
/// Includes `"build"` as an alias of `"last_build"` when build state is present.
pub fn format_list_json(plugins: &[PluginSummary]) -> Result<String, String> {
    let mut val = serde_json::to_value(plugins).map_err(|e| e.to_string())?;
    if let Some(arr) = val.as_array_mut() {
        for item in arr {
            if let Some(obj) = item.as_object_mut()
                && let Some(lb) = obj.get("last_build").cloned()
            {
                obj.insert("build".to_string(), lb);
            }
        }
    }
    serde_json::to_string_pretty(&val).map_err(|e| e.to_string())
}

fn list(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--json"], &[])?;
    if !args.words.is_empty() {
        return Err("usage: cursio plugin list [--json]".to_string());
    }
    let plugins = summaries_now(false);
    if args.flag(&["--json"]) {
        println!("{}", format_list_json(&plugins)?);
        return Ok(0);
    }
    if plugins.is_empty() {
        println!(
            "no plugins in {} (see `cursio plugin --help`)",
            config::plugins_dir().display()
        );
        return Ok(0);
    }
    let mut rows = vec![vec![
        "ID".to_string(),
        "VERSION".into(),
        "STATUS".into(),
        "DESCRIPTION".into(),
    ]];
    for p in &plugins {
        rows.push(vec![
            p.id.clone(),
            if p.version.is_empty() {
                "-".to_string()
            } else {
                p.version.clone()
            },
            if p.included { format!("{} (included)", status_words(p)) } else { status_words(p) },
            if p.description.is_empty() {
                "-".to_string()
            } else {
                p.description.clone()
            },
        ]);
    }
    print!("{}", table(&rows));
    Ok(0)
}

fn stdin_is_interactive() -> bool {
    std::io::stdin().is_terminal()
        || (std::env::var_os("CURSIO_TEST_TTY").is_some()
            && std::env::var_os("CURSIO_PANE").is_none())
}

/// What `cursio plugin enable` says, just before it asks for the id, that turning the plugin on lets run: Luau code in the window, a program on this machine for any plugin that names one (a package of scenes
/// and a program too is that program), and for a plugin that is data only nothing, since the window draws its scenes itself. The warning that code carries is said of code alone.
fn enable_warning(manifest: &crate::plugin_proto::PluginManifest, id: &str) -> String {
    if manifest.is_luau() {
        format!("Enabling {id} runs its Luau code inside the Cursio window whenever Cursio is open, and starts no program. Turn on only plugins you wrote or trust.")
    } else if manifest.is_data_only() {
        format!("Enabling {id} lets the window draw its scenes. It is data only: it has no code and starts no program.")
    } else {
        format!("Enabling {id} runs its code on THIS MACHINE with your user account's access whenever Cursio is open. Turn on only plugins you wrote or trust.")
    }
}

/// Whether `enable` builds the plugin after it has written the approval itself (no session server was there to turn it on): only a plugin that names a program that is not there yet, and has a `build` line or a
/// `Cargo.toml` to make it from. Luau code and a plugin that is data only have no program to build, whatever else lies in their folder: what `enable_warning` tells of them is that no program of theirs is started.
fn builds_at_turn_on(manifest: &crate::plugin_proto::PluginManifest, dir: &std::path::Path) -> bool {
    !manifest.is_luau()
        && !manifest.is_data_only()
        && plugin_host::resolve_run_argv(manifest, dir).is_err()
        && (manifest.build.is_some() || dir.join("Cargo.toml").is_file())
}

/// The facts that `cursio plugin enable` prints before it asks for the id (L5 of fix103): what runs, where it lives, how turning it on builds
/// it and where it came from, and what it is given. A line is there only where its data is: a plugin with no build has no `Build:` line, and
/// one that was never installed from a source (an agent wrote it, or a person did) has no `From:` line.
fn enable_lines(
    manifest: &crate::plugin_proto::PluginManifest,
    dir: &std::path::Path,
    source: Option<&crate::plugin_proto::PluginSource>,
    env_display: &str,
) -> Vec<String> {
    // What the manifest says is made fit for a terminal before it is printed (`plugin_proto::shown`): an escape or a line break in a name or in
    // an argument of the program could draw over the line that the person is about to answer for. Nothing is cut, so that no part of the program
    // that runs is hidden behind an ellipsis: the manifest itself is no longer than `MAX_MANIFEST_BYTES`.
    let said = |text: &str| crate::plugin_proto::shown(text, crate::plugin_proto::MAX_MANIFEST_BYTES);
    let runs = if manifest.is_luau() {
        // Luau code runs in the window (b2707): no program and no build, so the one thing to say is the file that starts it.
        format!("in the window, as Luau code from {} (no program is started)", crate::plugin_proto::LUAU_ENTRY)
    } else if manifest.is_data_only() {
        "none (data only: the window draws its scenes and no program runs)".to_string()
    } else {
        said(&manifest.run.join(" "))
    };
    let mut lines = vec![
        format!("Plugin:  {} ({} {})", manifest.id, said(&manifest.name), said(&manifest.version)),
        format!("Folder:  {}", dir.display()),
        format!("Run:     {runs}"),
    ];
    if !manifest.is_luau()
        && let Some(words) = crate::plugin_build::build_words(manifest.build.as_deref(), dir)
    {
        lines.push(format!("Build:   {words}"));
    }
    if let Some(from) = source.and_then(crate::plugin_proto::PluginSource::came_from_line) {
        lines.push(format!("From:    {from}"));
    }
    if let Some(declares) = plugin_host::needs::declares_line(manifest) {
        lines.push(format!("{declares} ({})", plugin_host::needs::NOT_ENFORCED));
    }
    // The one word that Cursio keeps (b2702): the places of the window the plugin may fill, from the table that the host checks.
    if let Some(places) = plugin_host::needs::places_line(manifest) {
        lines.push(format!("{places} ({})", plugin_host::needs::ENFORCED));
    }
    // The other: the one file that the person opens with one of its viewers, and how much of it (`viewer_grant`).
    if let Some(files) = plugin_host::needs::files_line(manifest) {
        lines.push(format!("{files} ({})", plugin_host::needs::ENFORCED));
    }
    // The other word that Cursio keeps: the plugin may draw the messages of a Thread once a person turns its switch on.
    if let Some(messages) = plugin_host::needs::messages_line(manifest) {
        lines.push(format!("{messages} ({})", plugin_host::needs::ENFORCED));
    }
    // The list at the side and the sections of the Board that a plugin may give (the other words that Cursio keeps): what the person is turning on, said before they do. Nothing is shown until
    // they choose it in Settings, on the plugin's card.
    for line in [plugin_host::sidebar_list::line(manifest), plugin_host::board_sections::line(manifest)].into_iter().flatten() {
        lines.push(format!("{line} ({})", plugin_host::needs::ENFORCED));
    }
    // The next one: the blocks of an answer that the plugin's code draws, by the language that each is written in.
    if let Some(blocks) = plugin_host::blocks::line(manifest) {
        lines.push(format!("{blocks} ({})", plugin_host::needs::ENFORCED));
    }
    // The word that lets it add lines to the menus of a message and of the draft: the only words it is given are the ones that the person chose, and what it makes is shown first.
    if let Some(actions) = plugin_host::needs::actions_line(manifest) {
        lines.push(format!("{actions} ({})", plugin_host::needs::ENFORCED));
    }
    // A plugin that checks the end of a turn says what that lets it do and what it never does (b1508).
    if manifest.checks_turns {
        lines.push(crate::turn_check::CHECKS_TURNS_LINE.to_string());
    }
    // The scenes a plugin gives for the ground behind an empty Thread, named as the plugin named them (b2697): what the person is turning on. Scenes of a plugin that did not declare
    // `places` are left out (`plugin_scenes::read_pack`), which its author is told here and not only in the log.
    if !manifest.backgrounds.is_empty() {
        let names: Vec<String> = manifest.backgrounds.iter().map(|scene| said(&scene.name)).collect();
        let left_out = plugin_host::places::check(manifest, &plugin_host::places::BACKGROUND).err().map(|denied| format!(" (left out: it did not declare `{}`)", denied.permission));
        lines.push(format!("Scenes:  {}{}", names.join(", "), left_out.unwrap_or_default()));
    }
    lines.push(format!("Env:     {env_display}"));
    lines
}

/// What `enable`, `build` and `dev` say of a plugin whose manifest is not read. The reason quotes the text of the manifest (an id, a key), which is the plugin's own and may hold the
/// bytes of an escape sequence or a mark that turns the text round, so it is made fit for a terminal as `enable_lines` makes the rest of what it prints of a manifest.
fn invalid_manifest(id: &str, reason: &str) -> String {
    format!("plugin `{id}` has an invalid manifest ({})", crate::plugin_proto::shown(reason, crate::plugin_proto::MAX_MANIFEST_BYTES))
}

/// What the person read is what they turn on: the words that refuse the turn-on when the manifest or the program differs between the lines that were shown (`read`) and the folder as it is when the person has said yes (`now`).
/// The host approves the folder as it finds it, so a plugin that is written again while its lines are read, or one that another plugin replaces under the same name, would be approved unread. This look is the early one, before
/// the host is asked; the host is given what was read (`DiscoveredPlugin::pin`) and holds the turn-on to it at its own look, which is later (`host_refusal`).
fn changed_since_read(id: &str, read: &plugin_host::DiscoveredPlugin, now: &plugin_host::DiscoveredPlugin) -> Option<String> {
    let same = read.manifest_sha256 == now.manifest_sha256 && read.run_sha256 == now.run_sha256;
    (!same).then(|| changed_while_reading(id))
}

fn changed_while_reading(id: &str) -> String {
    format!("plugin `{id}` changed while you were reading it, so it was not enabled: read it again with `cursio plugin enable {id}`")
}

/// What the host said to a turn-on, as the command line says it: a plugin that the host found written again since it was read is told in the words of `changed_since_read` and not in the host's, whose
/// "look at it again" is for a window; any other word is the host's own.
fn host_refusal(id: &str, message: String) -> String {
    if plugin_host::refused_for(&message).is_some() { changed_while_reading(id) } else { message }
}

fn enable(rest: &[String]) -> Result<i32, String> {
    if control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some() {
        return Err("only a person outside an agent pane may turn a plugin on".to_string());
    }
    for word in rest {
        if word == "--yes" || word == "-y" {
            return Err(
                "`cursio plugin enable` has no --yes: a person must confirm by typing the plugin id"
                    .to_string(),
            );
        }
    }
    let args = Args::read(rest, &[], &[])?;
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin enable ID`".to_string());
    };
    if crate::plugin_included::Roots::here().is_included(id) {
        return enable_included(id);
    }
    let dir = config::plugins_dir().join(id);
    if !dir.is_dir() {
        return Err(format!("no plugin is called `{id}`"));
    }
    let disc = plugin_host::discover_one(id, &dir);
    let manifest = match &disc.manifest {
        Ok(m) => m,
        Err(reason) => {
            return Err(invalid_manifest(id, reason));
        }
    };
    if let Some(refusal) = plugin_host::needs::turn_on_refusal(manifest, &dir, plugin_host::needs::RUNNING) {
        return Err(refusal);
    }
    if !stdin_is_interactive() {
        return Err(
            "`cursio plugin enable` requires a terminal on standard input (only a person may turn a plugin on)"
                .to_string(),
        );
    }

    let (cfg, _) = Config::load();
    let granted_env = cfg
        .plugin
        .get(id)
        .map(|entry| entry.env.clone())
        .unwrap_or_default();
    let env_display = if granted_env.is_empty() {
        "none".to_string()
    } else {
        granted_env.join(", ")
    };

    let source = plugin_host::read_source_record(&config::data_dir(), id);
    for line in enable_lines(manifest, &dir, source.as_ref(), &env_display) {
        println!("{line}");
    }
    println!();
    println!("{}", enable_warning(manifest, id));
    print!("Type `{id}` to enable: ");
    let _ = std::io::stdout().flush();

    let typed = crate::os_fs::read_piped_line(&mut std::io::stdin().lock())
        .map_err(|e| format!("failed to read confirmation: {}", crate::io_words::why(&e)))?;
    if typed.trim() != id {
        return Err("confirmation did not match: plugin was not enabled".to_string());
    }
    if let Some(words) = changed_since_read(id, &disc, &plugin_host::discover_one(id, &dir)) {
        return Err(words);
    }

    match Line::open(true) {
        Ok(mut line) => match line
            .call(&Request::PluginSetEnabled {
                id: id.clone(),
                enabled: true,
                from_pane: false,
                // The host turns on the folder that these lines were made from. The look above leaves the moments before the host's own look, in which the folder may be written again.
                reviewed: disc.pin(),
            })
            .map_err(|e| control::server_words(&e))?
        {
            Reply::Plugins { .. } => {
                println!("{id}: enabled");
                Ok(0)
            }
            Reply::Error { message, .. } => Err(host_refusal(id, message)),
            _ => Err("the session server answered something else".to_string()),
        },
        Err(_) => {
            // When no session server can be started (e.g. headless offline setup), write approval and config directly.
            let data_dir = config::data_dir();
            let mut earlier = None;
            if let Some(sha) = &disc.manifest_sha256 {
                let mut approvals = ApprovalStore::load(&data_dir);
                earlier = Some(approvals.plugins.get(id).cloned());
                approvals.approve(id, sha, "cli", plugin_host::now_ms() / 1000);
                // What was looked at above is what is approved: the program as it was when the person read the Run line.
                approvals.look_at_files(id, Some(sha), disc.run_sha256.as_deref());
                approvals.save(&data_dir).map_err(|e| format!("cannot save the approval: {}", crate::io_words::why(&e)))?;
            }
            if let Err(why) = config_edit::set_plugin_enabled(id, true) {
                // A turn-on that was not written down is not a turn-on: the approval that it gave is taken back.
                if let Some(before) = earlier {
                    let mut approvals = ApprovalStore::load(&data_dir);
                    approvals.put_back(id, before);
                    let _ = approvals.save(&data_dir);
                }
                return Err(why);
            }
            if builds_at_turn_on(manifest, &dir) {
                let _ = crate::plugin_build::build_plugin_dir(
                    id,
                    &dir,
                    &data_dir,
                    manifest.build.as_deref(),
                    Some(&manifest.run),
                    &Budgets::default(),
                );
            }
            println!("{id}: enabled");
            Ok(0)
        }
    }
}

/// Turns on a plugin that comes with Cursio, as its card on the page does: it is the app's own Luau code, so there is nothing to read first and nothing to type.
fn enable_included(id: &str) -> Result<i32, String> {
    match Line::open(true) {
        Ok(mut line) => match line
            .call(&Request::PluginSetEnabled {
                id: id.to_string(),
                enabled: true,
                from_pane: false,
                reviewed: None,
            })
            .map_err(|e| control::server_words(&e))?
        {
            Reply::Plugins { .. } => {
                println!("{id}: enabled");
                Ok(0)
            }
            Reply::Error { message, .. } => Err(message),
            _ => Err("the session server answered something else".to_string()),
        },
        Err(_) => {
            config_edit::set_plugin_enabled(id, true)?;
            println!("{id}: enabled");
            Ok(0)
        }
    }
}

fn disable(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &[])?;
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin disable ID`".to_string());
    };
    let from_pane = control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some();
    match Line::open(false) {
        Ok(mut line) => match line
            .call(&Request::PluginSetEnabled {
                id: id.clone(),
                enabled: false,
                from_pane,
                reviewed: None,
            })
            .map_err(|e| control::server_words(&e))?
        {
            Reply::Plugins { .. } => {
                let _ = crate::library_skills::forget_plugin_skills(
                    &crate::library::Library::current(),
                    &crate::library::Folders::current(),
                    id,
                );
                println!("{id}: disabled");
                Ok(0)
            }
            Reply::Error { message, .. } => Err(message),
            _ => Err("the session server answered something else".to_string()),
        },
        Err(_) => {
            config_edit::set_plugin_enabled(id, false)?;
            let _ = crate::library_skills::forget_plugin_skills(
                &crate::library::Library::current(),
                &crate::library::Folders::current(),
                id,
            );
            println!("{id}: disabled");
            Ok(0)
        }
    }
}

/// Why `cursio plugin remove` refuses before it looks at anything: taking a plugin away is a person's, as turning one on is, so an agent pane is
/// refused and so is a `--yes` that would answer in the person's place.
fn remove_refusal(in_pane: bool, rest: &[String]) -> Option<String> {
    if in_pane {
        return Some("only a person outside an agent pane may remove a plugin".to_string());
    }
    rest.iter()
        .any(|word| word == "--yes" || word == "-y")
        .then(|| "`cursio plugin remove` has no --yes: a person must confirm by typing the plugin id".to_string())
}

/// The facts that `cursio plugin remove` prints before it asks for the id: which plugin, where it lives and what is taken.
fn remove_lines(id: &str, dir: &std::path::Path, kept: &plugin_host::remove::Kept) -> Vec<String> {
    vec![format!("Plugin:  {id}"), format!("Folder:  {}", dir.display()), format!("Takes:   {}", kept.words())]
}

/// What `remove` says to a session server that was started by a build that cannot read the request.
const OLDER_SERVER_FOR_PLUGIN_REMOVE: &str = "the session server was started by an older Cursio that does not know `plugin remove`. \
     Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again";

/// Takes a plugin away when no session server runs: the config forgets it, then the places of files are taken, as the host does it (nothing is
/// running, so nothing needs stopping). Says what was taken, or that there was nothing.
fn remove_without_server_in(
    config_file: &std::path::Path,
    plugins_dir: &std::path::Path,
    data_dir: &std::path::Path,
    id: &str,
) -> Result<plugin_host::remove::Kept, String> {
    if !plugin_host::is_valid_plugin_id(id) {
        return Err(format!("`{id}` is not a valid plugin id"));
    }
    let mut approvals = ApprovalStore::load(data_dir);
    let held = plugin_host::remove::kept(plugins_dir, data_dir, id, &approvals);
    let wrote = config_edit::forget_plugin_in(config_file, id)?;
    let settings = matches!(wrote, crate::install::Wrote::Changed { .. });
    if !held.anything() && !settings {
        return Err(format!("no plugin is called `{id}`"));
    }
    let taken = plugin_host::remove::remove_files(plugins_dir, data_dir, id, &mut approvals)?;
    Ok(plugin_host::remove::Kept { settings, ..taken })
}

fn remove_plugin_cmd(rest: &[String]) -> Result<i32, String> {
    let in_pane = control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some();
    if let Some(refusal) = remove_refusal(in_pane, rest) {
        return Err(refusal);
    }
    let args = Args::read(rest, &[], &[])?;
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin remove ID`".to_string());
    };
    if !plugin_host::is_valid_plugin_id(id) {
        return Err(format!("`{id}` is not a valid plugin id"));
    }
    if let Some(refusal) = crate::plugin_included::Roots::here().removal_refusal(id) {
        return Err(refusal);
    }
    let (plugins_dir, data_dir) = (config::plugins_dir(), config::data_dir());
    let (cfg, _) = Config::load();
    let held = plugin_host::remove::Kept {
        settings: cfg.enabled_plugins_set().contains(id.as_str()) || cfg.plugin.contains_key(id.as_str()),
        ..plugin_host::remove::kept(&plugins_dir, &data_dir, id, &ApprovalStore::load(&data_dir))
    };
    if !held.anything() {
        return Err(format!("no plugin is called `{id}`"));
    }
    if !stdin_is_interactive() {
        return Err("`cursio plugin remove` requires a terminal on standard input (only a person may remove a plugin)".to_string());
    }
    for line in remove_lines(id, &plugins_dir.join(id), &held) {
        println!("{line}");
    }
    println!();
    println!("Removing {id} stops it if it runs and deletes what is listed above. It cannot be undone.");
    print!("Type `{id}` to remove: ");
    let _ = std::io::stdout().flush();

    let typed = crate::os_fs::read_piped_line(&mut std::io::stdin().lock())
        .map_err(|e| format!("failed to read confirmation: {}", crate::io_words::why(&e)))?;
    if typed.trim() != id {
        return Err("confirmation did not match: plugin was not removed".to_string());
    }

    let taken = match Line::open(false) {
        Ok(mut line) => {
            if !line.serves(crate::wire::READS_PLUGIN_REMOVE) {
                return Err(OLDER_SERVER_FOR_PLUGIN_REMOVE.to_string());
            }
            match line
                .call(&Request::PluginRemove { id: id.clone(), from_pane: false })
                .map_err(|e| control::server_words(&e))?
            {
                Reply::Plugins { .. } => held,
                Reply::Error { message, .. } => return Err(message),
                _ => return Err("the session server answered something else".to_string()),
            }
        }
        Err(_) => {
            let taken = remove_without_server_in(&config::config_path(), &plugins_dir, &data_dir, id)?;
            let _ = crate::library_skills::forget_plugin_skills(
                &crate::library::Library::current(),
                &crate::library::Folders::current(),
                id,
            );
            taken
        }
    };
    println!("{id}: removed ({})", taken.words());
    Ok(0)
}

fn reload(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &[])?;
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin reload ID`".to_string());
    };
    let mut line = Line::open(true).map_err(|e| format!("cannot reload `{id}`: {}", control::server_words(&e)))?;
    match line
        .call(&Request::PluginReload { id: id.clone() })
        .map_err(|e| control::server_words(&e))?
    {
        Reply::Plugins { .. } => {
            println!("{id}: reloaded");
            Ok(0)
        }
        Reply::Error { message, .. } => Err(message),
        _ => Err("the session server answered something else".to_string()),
    }
}

/// The log of a plugin made fit for a terminal. The plugin wrote the log (what it prints on stderr and what it says through `log`), and `plugin logs` shows it to the person who looks
/// into why it stopped: a byte that a terminal obeys in it (an escape sequence that writes to the clipboard or clears the screen, a carriage return that draws over the line, a
/// backspace, a bell) or a mark that turns the text round or is not seen must not get there. A tab and the line ends stay, so the layout of the rest is as the plugin wrote it.
fn log_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, line) in text.split('\n').enumerate() {
        if at > 0 {
            out.push('\n');
        }
        // A carriage return right before the line end is part of that end (a log written on Windows); any other is a control like the rest.
        let line = line.strip_suffix('\r').unwrap_or(line);
        for ch in line.chars() {
            if ch == '\t' {
                out.push(ch);
            } else if ch.is_control() {
                out.push(' ');
            } else if !crate::graphemes::is_unseen(ch) {
                out.push(ch);
            }
        }
    }
    out
}

fn logs(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &["-n"])?;
    let count = match args.option(&["-n"]) {
        Some(text) => text
            .parse::<usize>()
            .map_err(|_| format!("-n wants a number, not {text}"))?,
        None => 50,
    };
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin logs ID [-n COUNT]`".to_string());
    };
    let lines = log_text(&plugin_host::read_plugin_log(&config::data_dir(), id, count));
    if lines.trim().is_empty() {
        println!("no log lines for {id}");
        return Ok(0);
    }
    print!("{lines}");
    if !lines.ends_with('\n') {
        println!();
    }
    Ok(0)
}

/// What `cursio plugin doctor` says of one plugin: whether it is as it should be, and the words. The Diagnostics page of the settings says the same words.
pub(crate) fn diagnose_plugin(p: &PluginSummary) -> (bool, String) {
    diagnose_plugin_in(p, &config::data_dir())
}

/// What `doctor` says of one plugin; `data_dir` is where `build.log` of its last build is kept.
fn diagnose_plugin_in(p: &PluginSummary, data_dir: &std::path::Path) -> (bool, String) {
    match &p.status {
        PluginStatus::Running => (true, "running".to_string()),
        // A plugin that is off because its last build failed is not "off, run enable": enabling builds it again, and the source is what
        // is wrong (fix132 r3, F21). The words say where the compiler's text is and what to do, from the record and with no new build.
        PluginStatus::Off => match build_trouble(p.last_build.as_ref()) {
            Some(BuildTrouble::Failed) => {
                let log = crate::plugin_build::build_log_path(data_dir, &p.id);
                let said = p.last_build.as_ref().and_then(|last| last.message.as_deref()).map(|said| crate::plugin_proto::shown(said, 160));
                let words = if log.is_file() {
                    format!("the last build failed (see {}): fix the source and run cursio plugin build {}", log.display(), p.id)
                } else if let Some(said) = said.filter(|said| !said.is_empty()) {
                    // A build that could not even run (no cargo, no folder) writes no log: what it said is the whole story, and the source is not
                    // what to fix.
                    format!("the last build could not run ({said}): run cursio plugin build {} again when that is mended", p.id)
                } else {
                    format!("the last build failed and left no log: run cursio plugin build {} again", p.id)
                };
                (false, words)
            }
            Some(BuildTrouble::TimedOut) => (
                false,
                format!(
                    "the last build did not end in time (see {}): run cursio plugin build {} again",
                    crate::plugin_build::build_log_path(data_dir, &p.id).display(),
                    p.id
                ),
            ),
            None => (true, format!("off (run `cursio plugin enable {}` to turn it on)", p.id)),
        },
        PluginStatus::Building => (true, "building".to_string()),
        PluginStatus::NeedsApproval => (
            false,
            format!(
                "needs approval: plugin.toml or the program it runs is not approved or changed since approval (run `cursio plugin enable {}` in your terminal)",
                p.id
            ),
        ),
        PluginStatus::Invalid(reason) => (false, format!("invalid manifest: {reason}")),
        PluginStatus::Failed(reason) => (
            false,
            format!(
                "stopped after repeated failures ({reason}); check `cursio plugin logs {}` and run `cursio plugin reload {}`",
                p.id, p.id
            ),
        ),
        PluginStatus::SafeMode => (
            false,
            "safe mode is on (`--safe` or `CURSIO_SAFE=1`): plugins are not started".to_string(),
        ),
    }
}

fn doctor(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--json"], &[])?;
    if !args.words.is_empty() {
        return Err("usage: cursio plugin doctor [--json]".to_string());
    }
    let plugins = summaries_now(false);
    let mut json_items = Vec::with_capacity(plugins.len());
    let mut rows = vec![vec!["ID".to_string(), "STATUS".into(), "DIAGNOSIS".into()]];
    for p in &plugins {
        let (ok, diagnosis) = diagnose_plugin(p);
        rows.push(vec![p.id.clone(), status_words(p), diagnosis.clone()]);
        json_items.push(serde_json::json!({
            "id": p.id,
            "status": p.status,
            "ok": ok,
            "diagnosis": diagnosis,
            "dir": p.dir,
        }));
    }
    if args.flag(&["--json"]) {
        println!(
            "{}",
            serde_json::to_string_pretty(&json_items).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    if plugins.is_empty() {
        println!(
            "no plugins installed in {}",
            config::plugins_dir().display()
        );
        return Ok(0);
    }
    print!("{}", table(&rows));
    Ok(0)
}

/// The function that `check` is asked to call once, with the data made up for it (`--call NAME`, `--with JSON`, which is null when it is left out).
fn check_ask(args: &Args) -> Result<Option<crate::plugin_check::Ask>, String> {
    match (args.option(&["--call"]), args.option(&["--with"])) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err("`--with` goes with `--call NAME`: it is the data that the function is called with".to_string()),
        (Some(function), with) => {
            let with = match with {
                Some(text) => serde_json::from_str(text).map_err(|error| format!("`--with` is not JSON ({error})"))?,
                None => serde_json::Value::Null,
            };
            Ok(Some(crate::plugin_check::Ask { function: function.to_string(), with }))
        }
    }
}

/// `cursio plugin check DIR`: the folder is loaded and drawn once (`plugin_check`), and the command ends with 1 when the report has a problem.
fn check_plugin_cmd(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--json"], &["--call", "--with"])?;
    let [folder] = args.words.as_slice() else {
        return Err("which folder? `cursio plugin check DIR [--call NAME [--with JSON]] [--json]`".to_string());
    };
    let ask = check_ask(&args)?;
    let report = crate::plugin_check::check_folder(std::path::Path::new(folder), ask.as_ref());
    if args.flag(&["--json"]) {
        println!("{}", serde_json::to_string_pretty(&report.json()).map_err(|error| error.to_string())?);
    } else {
        print!("{}", report.words());
    }
    Ok(if report.ok { 0 } else { 1 })
}

fn new_plugin(rest: &[String]) -> Result<i32, String> {
    if rest.iter().any(|w| w == "--skill") {
        print!("{}", crate::plugin_scaffold::plugin_authoring_guide_md());
        return Ok(0);
    }
    for word in rest {
        if matches!(word.as_str(), "--ts" | "--js" | "--wasm") {
            return Err("Cursio plugins are Rust, Python or Node programs (`--rust`, `--python` or `--node`; there is no template for TypeScript, JavaScript or WebAssembly)".to_string());
        }
    }
    let args = Args::read(rest, &["--rust", "--python", "--node", "--luau"], &["--description"])?;
    let asked: Vec<Language> = Language::ALL.into_iter().filter(|language| args.flag(&[language.flag()])).collect();
    let visual = args.flag(&["--luau"]);
    if asked.len() + usize::from(visual) > 1 {
        return Err("a plugin is in one language: `--rust`, `--python`, `--node` or `--luau`, not more than one".to_string());
    }
    let language = asked.first().copied().unwrap_or_default();
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin new ID [--rust | --python | --node | --luau] [--description TEXT]`".to_string());
    };
    // A plugin of this name that was taken away by hand left its approval and its turn-on behind: the new one starts from nothing, as an installed one does.
    if plugin_host::is_valid_plugin_id(id) && !config::plugins_dir().join(id).exists() {
        crate::plugin_install::forget_earlier_turn_on(Some(&config::config_path()), &config::data_dir(), id)?;
    }
    if visual {
        let dir = crate::plugin_scaffold_visual::scaffold_luau_in(&config::plugins_dir(), id, args.option(&["--description"]))?;
        println!(
            "{id}: scaffolded in {} (off; nothing to build: edit `plugin.toml`, `init.luau` and the pictures in `img/`, look at it with `cursio plugin check {}`, then enable with `cursio plugin enable {id}` in your terminal)",
            dir.display(),
            dir.display()
        );
        return Ok(0);
    }
    let dir = crate::plugin_scaffold::scaffold_plugin_in(
        &config::plugins_dir(),
        id,
        args.option(&["--description"]),
        language,
    )?;
    if language.builds() {
        println!(
            "{id}: scaffolded in {} (off; build with `cursio plugin build {id}`, enable with `cursio plugin enable {id}` in your terminal)",
            dir.display()
        );
    } else {
        println!(
            "{id}: scaffolded in {} (off; nothing to build: edit `{}`, then enable with `cursio plugin enable {id}` in your terminal)",
            dir.display(),
            language.main_file()
        );
    }
    Ok(0)
}

/// Whether this command runs inside an agent's pane (Cursio sets `CURSIO_PANE` there, and the window's own tools know their pane).
fn in_agent_pane() -> bool {
    control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some()
}

/// L4: `build` and `dev` run a plugin's build line (or `cargo build`, and a `build.rs` is a program). When the plugin came from a source
/// (`install`, `update` and `rollback` write `source.json`) that is code from outside, and `install --build` is refused from an agent pane
/// for that reason: without this the two steps `install` and then `build` got round it. A plugin that an agent wrote itself has no record
/// and keeps its loop. The words say what is refused, why and what to do, as the refusal of `install --build` does. Any entry that is named
/// `source.json` counts, a link or a record that was cut too: a record that cannot be read is no proof that the code did not come from outside.
fn build_refused_from_pane(verb: &str, id: &str, data_dir: &std::path::Path, from_pane: bool) -> Option<String> {
    if !from_pane || std::fs::symlink_metadata(plugin_host::source_record_path(data_dir, id)).is_err() {
        return None;
    }
    let from = plugin_host::read_source_record(data_dir, id)
        .map(|record| record.summary_label())
        .filter(|label| !label.is_empty())
        .map_or_else(|| "a source".to_string(), |label| format!("`{label}`"));
    Some(format!(
        "refused: `cursio plugin {verb} {id}` is not allowed from an agent pane, because `{id}` came from {from} and a build runs that code on {} (a person can run it in their own terminal, and turning the plugin on builds it)",
        crate::os_words::system_words("this Mac")
    ))
}

/// `text` as it may be put on a terminal when a plugin, a program that it started or the server of a remote update wrote it: no escape sequence (whole: `escapes` reads
/// them by the one grammar that the other places that clean a stranger's text read by), no control character that a terminal obeys (a bell, a backspace and a carriage
/// return that draws over what is before it are a space, and the carriage return of a Windows line end is part of the line end), and no mark that turns the text
/// round or takes no room. The line ends and the tabs are as they were written.
fn terminal_text(text: &str) -> String {
    let clean = crate::escapes::without_escapes(text);
    let mut shown = String::with_capacity(clean.len());
    for (index, line) in clean.split('\n').enumerate() {
        if index > 0 {
            shown.push('\n');
        }
        let line = line.strip_suffix('\r').unwrap_or(line);
        shown.extend(line.chars().filter_map(|ch| match ch {
            '\t' => Some(ch),
            ch if ch.is_control() => Some(' '),
            ch if crate::graphemes::is_unseen(ch) => None,
            ch => Some(ch),
        }));
    }
    shown
}

/// What `plugin run` prints of a reply: on standard error and on standard output, each ending in a line end where it has words.
fn run_texts(stdout: &str, stderr: Option<&str>) -> (String, String) {
    let ended = |text: &str| {
        let mut text = terminal_text(text);
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text
    };
    (ended(stderr.unwrap_or_default()), ended(stdout))
}

/// What `plugin build` prints of a build.
fn build_text(outcome: &crate::plugin_build::BuildOutcome) -> String {
    terminal_text(&outcome.stdout_summary)
}

/// What `plugin install` prints of what it did.
fn install_text(summary: &str) -> String {
    terminal_text(summary)
}

/// The line that `plugin update --all` prints for a plugin that could not be updated.
fn update_failure(id: &str, error: &str) -> String {
    terminal_text(&format!("cursio: {id}: {error}"))
}

fn build_plugin(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--release", "--json"], &[])?;
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin build ID [--release] [--json]`".to_string());
    };
    let dir = config::plugins_dir().join(id);
    if !dir.is_dir() {
        return Err(format!("no plugin is called `{id}`"));
    }
    if let Some(refusal) = build_refused_from_pane("build", id, &config::data_dir(), in_agent_pane()) {
        return Err(refusal);
    }
    let disc = plugin_host::discover_one(id, &dir);
    let manifest = match &disc.manifest {
        Ok(m) => m,
        Err(reason) => return Err(invalid_manifest(id, reason)),
    };
    if manifest.is_luau() {
        return Err(luau_not_built(id));
    }
    let outcome = crate::plugin_build::build_plugin_dir(
        id,
        &dir,
        &config::data_dir(),
        manifest.build.as_deref(),
        Some(&manifest.run),
        &Budgets::default(),
    )?;
    if args.flag(&["--json"]) {
        let payload = serde_json::json!({
            "id": id,
            "ok": outcome.status.ok,
            "timed_out": outcome.timed_out,
            "exit_code": outcome.exit_code,
            "when": outcome.status.when,
            "seconds": outcome.status.seconds,
            "message": outcome.status.message,
            "error": outcome.status.error,
            "state": outcome.status.state,
            "binary": outcome.status.binary,
            "log_path": outcome.log_path.to_string_lossy(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?
        );
    } else {
        print!("{}", build_text(&outcome));
    }
    Ok(outcome.exit_code)
}

fn dev_plugin(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &[])?;
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin dev ID`".to_string());
    };
    let dir = config::plugins_dir().join(id);
    if !dir.is_dir() {
        return Err(format!("no plugin is called `{id}`"));
    }
    if let Some(refusal) = build_refused_from_pane("dev", id, &config::data_dir(), in_agent_pane()) {
        return Err(refusal);
    }
    let disc = plugin_host::discover_one(id, &dir);
    if let Err(reason) = &disc.manifest {
        return Err(invalid_manifest(id, reason));
    }
    if disc.manifest.as_ref().is_ok_and(crate::plugin_proto::PluginManifest::is_luau) {
        return Err(luau_not_built(id));
    }
    crate::plugin_build::run_dev_loop(id, &dir, &config::data_dir(), &Budgets::default())
}

/// What `build` and `dev` say of a plugin of kind `luau`: its code runs in the window as it is, so there is nothing for them to do (and a `cargo build` of a folder that has no program would only fail).
fn luau_not_built(id: &str) -> String {
    format!("plugin `{id}` is Luau code that runs in the window as it is: there is nothing to build")
}

/// Parses `cursio plugin run ID NAME [ARGS...] [--json]` arguments.
/// Accepts `--json` before `ID` or between `ID`/`NAME`; once `NAME` is seen, remaining tokens are passed through
/// to the plugin CLI subcommand (except a standalone `--json` when no `--` separator was given).
pub fn parse_run_args(rest: &[String]) -> Result<(String, String, Vec<String>, bool), String> {
    let mut json_flag = false;
    let mut id: Option<String> = None;
    let mut name: Option<String> = None;
    let mut cli_args: Vec<String> = Vec::new();
    let mut after_dashdash = false;
    for token in rest {
        if after_dashdash {
            cli_args.push(token.clone());
            continue;
        }
        if token == "--" {
            after_dashdash = true;
            continue;
        }
        if token == "--json" {
            json_flag = true;
            continue;
        }
        if id.is_none() {
            if token.starts_with('-') {
                return Err(format!("unknown option `{token}` (usage: `cursio plugin run ID NAME [ARGS...] [--json]`)"));
            }
            id = Some(token.clone());
        } else if name.is_none() {
            if token.starts_with('-') {
                return Err(format!("unknown option `{token}` (usage: `cursio plugin run ID NAME [ARGS...] [--json]`)"));
            }
            name = Some(token.clone());
        } else {
            cli_args.push(token.clone());
        }
    }
    let Some(id) = id else {
        return Err("which plugin and command? `cursio plugin run ID NAME [ARGS...] [--json]`".to_string());
    };
    let Some(name) = name else {
        return Err(format!("which command of `{id}`? `cursio plugin run {id} NAME [ARGS...] [--json]`"));
    };
    Ok((id, name, cli_args, json_flag))
}

fn run(rest: &[String]) -> Result<i32, String> {
    let (id, name, args, json_flag) = parse_run_args(rest)?;
    let mut line = Line::open(true).map_err(|e| format!("cannot run `{id} {name}`: {}", control::server_words(&e)))?;
    match line
        .call(&Request::PluginCli {
            id: id.clone(),
            name: name.clone(),
            args,
        })
        .map_err(|e| control::server_words(&e))?
    {
        Reply::PluginCliResult {
            stdout,
            stderr,
            code,
        } => {
            if json_flag {
                let out = serde_json::json!({
                    "stdout": stdout,
                    "stderr": stderr.unwrap_or_default(),
                    "code": code,
                });
                println!("{}", out);
            } else {
                let (to_stderr, to_stdout) = run_texts(&stdout, stderr.as_deref());
                eprint!("{to_stderr}");
                print!("{to_stdout}");
            }
            Ok(code)
        }
        Reply::Error { message, .. } => Err(message),
        _ => Err("the session server answered something else".to_string()),
    }
}

fn install_plugin_cmd(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--build"], &["--ref"])?;
    let [source] = args.words.as_slice() else {
        return Err(
            "which plugin? `cursio plugin install SOURCE [--ref REF] [--build]`".to_string(),
        );
    };
    let from_pane = control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some();
    let (cfg, _) = Config::load();
    let opts = crate::plugin_install::InstallOptions::from_env_and_config(&cfg, from_pane);
    let outcome = crate::plugin_install::install_plugin(
        source,
        args.option(&["--ref"]),
        args.flag(&["--build"]),
        &opts,
    )?;
    print!("{}", install_text(&outcome.summary_text));
    if let Ok(mut line) = Line::open(false) {
        let _ = line.call(&Request::PluginList);
    }
    Ok(0)
}

/// What the line of an update adds when something that an approval pins has changed: the manifest, the program that the manifest runs, or both.
fn changed_note(manifest: bool, program: bool) -> &'static str {
    match (manifest, program) {
        (false, false) => "",
        (true, false) => " (plugin.toml changed; needs approval)",
        (false, true) => " (the program it runs changed; needs approval)",
        (true, true) => " (plugin.toml and the program it runs changed; needs approval)",
    }
}

/// The line of `plugin update` for one plugin. A plugin that was copied from a folder has no revisions (`updated folder -> folder` said
/// nothing, fix132 r3, F22), so it says where it was updated from and that nothing is versioned there; one from git keeps `OLD -> NEW`.
fn update_line(out: &UpdateOutcome) -> String {
    let note = changed_note(out.manifest_changed, out.program_changed);
    if out.old_rev == crate::plugin_install::FOLDER_REV && out.new_rev == crate::plugin_install::FOLDER_REV {
        format!("{}: updated from the folder (nothing is versioned there){note}", out.id)
    } else if out.old_rev.trim().is_empty() {
        // A record that named no revision before: there is no first half of `OLD -> NEW` to write.
        format!("{}: updated to {}{note}", out.id, crate::plugin_proto::short_rev(&out.new_rev))
    } else {
        let (old, new) = (crate::plugin_proto::short_rev(&out.old_rev), crate::plugin_proto::short_rev(&out.new_rev));
        format!("{}: updated {old} -> {new}{note}", out.id)
    }
}

/// The line of `plugin rollback`: the revision it went back to where there is one, and for a plugin from a folder (`rolled back to folder`
/// named no revision) the day of the copy that was brought back, which is the one made just before the update it undoes. `copy_made` is
/// that copy's moment in milliseconds (`newest_snapshot_ms`).
fn rollback_line(id: &str, rev: &str, copy_made: Option<u64>) -> String {
    if !rev.is_empty() && rev != crate::plugin_install::FOLDER_REV {
        return format!("{id}: rolled back to {}", crate::plugin_proto::short_rev(rev));
    }
    // A folder that is named with a number that no calendar holds is a copy with no moment.
    match copy_made.and_then(crate::asked::time_of_millis) {
        Some(made) => format!("{id}: rolled back to the copy of {}", crate::project::threads::day_of(made)),
        None => format!("{id}: rolled back to the copy that was kept before the last update"),
    }
}

fn update_plugin_cmd(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--all"], &[])?;
    let from_pane = control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some();
    let (cfg, _) = Config::load();
    let opts = crate::plugin_install::InstallOptions::from_env_and_config(&cfg, from_pane);

    if args.flag(&["--all"]) {
        if !args.words.is_empty() {
            return Err("`cursio plugin update --all` takes no plugin ID".to_string());
        }
        let outcomes = crate::plugin_install::update_all_plugins(&opts);
        if outcomes.is_empty() {
            println!("no installed plugins with a source.json to update");
            return Ok(0);
        }
        let mut any_err = false;
        for (id, res) in outcomes {
            match res {
                Ok(out) => {
                    println!("{}", update_line(&out));
                    if let Ok(mut line) = Line::open(false) {
                        let _ = line.call(&Request::PluginReload { id });
                    }
                }
                Err(err) => {
                    eprintln!("{}", update_failure(&id, &err));
                    any_err = true;
                }
            }
        }
        return Ok(if any_err { 1 } else { 0 });
    }

    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin update ID | --all`".to_string());
    };
    let out = crate::plugin_install::update_plugin(id, &opts)?;
    println!("{}", update_line(&out));
    if let Ok(mut line) = Line::open(false) {
        let _ = line.call(&Request::PluginReload { id: id.clone() });
    }
    Ok(0)
}

fn rollback_plugin_cmd(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &[])?;
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin rollback ID`".to_string());
    };
    let from_pane = control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some();
    let (cfg, _) = Config::load();
    let opts = crate::plugin_install::InstallOptions::from_env_and_config(&cfg, from_pane);
    // Asked before the restore: it is the copy that the restore brings back.
    let copy_made = crate::plugin_install::newest_snapshot_ms(&opts.data_dir, id);
    let src = crate::plugin_install::rollback_plugin(id, &opts)?;
    println!("{}", rollback_line(id, &src.rev, copy_made));
    if let Ok(mut line) = Line::open(false) {
        let _ = line.call(&Request::PluginReload { id: id.clone() });
    }
    Ok(0)
}

fn outdated_plugin_cmd(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--json"], &[])?;
    if !args.words.is_empty() {
        return Err("usage: cursio plugin outdated [--json]".to_string());
    }
    let from_pane = control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some();
    let (cfg, _) = Config::load();
    let opts = crate::plugin_install::InstallOptions::from_env_and_config(&cfg, from_pane);
    let entries = crate::plugin_install::outdated_plugins(&opts);
    if let Ok(mut line) = Line::open(false) {
        let _ = line.call(&Request::PluginList);
    }
    if args.flag(&["--json"]) {
        println!(
            "{}",
            serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    if entries.is_empty() {
        println!("no installed plugins with a source.json");
        return Ok(0);
    }
    let mut rows = vec![vec![
        "ID".to_string(),
        "CURRENT".to_string(),
        "REMOTE".to_string(),
        "STATUS".to_string(),
    ]];
    for e in &entries {
        let status = if let Some(ref err) = e.error {
            format!("error: {err}")
        } else if e.behind {
            "behind".to_string()
        } else {
            "up to date".to_string()
        };
        rows.push(vec![
            e.id.clone(),
            crate::plugin_proto::short_rev(&e.current_rev).to_string(),
            if e.remote_rev.is_empty() {
                "-".to_string()
            } else {
                crate::plugin_proto::short_rev(&e.remote_rev).to_string()
            },
            status,
        ]);
    }
    print!("{}", table(&rows));
    Ok(0)
}

fn search_plugin_cmd(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--json", "--refresh"], &[])?;
    let from_pane = control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some();
    let (cfg, _) = Config::load();
    let opts = crate::plugin_install::InstallOptions::from_env_and_config(&cfg, from_pane);
    let query = args.words.join(" ");
    let (entries, warnings) =
        crate::plugin_install::search_catalogs(&query, &opts, args.flag(&["--refresh"]));
    for w in &warnings {
        eprintln!("cursio: {w}");
    }
    if args.flag(&["--json"]) {
        println!(
            "{}",
            serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    if entries.is_empty() {
        if opts.catalogs.is_empty() {
            println!("no catalogs configured in [plugins] catalogs");
        } else {
            println!("no matching plugins found");
        }
        return Ok(0);
    }
    let mut rows = vec![vec![
        "ID".to_string(),
        "NAME".to_string(),
        "SOURCE".to_string(),
        "DESCRIPTION".to_string(),
    ]];
    for e in &entries {
        rows.push(vec![
            e.id.clone(),
            e.name.clone(),
            e.source.clone(),
            if e.description.is_empty() {
                "-".to_string()
            } else {
                e.description.clone()
            },
        ]);
    }
    print!("{}", table(&rows));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_proto::{
        PluginCommandSpec, PluginSettingSummary, PluginStatus, PluginSummary, RailChip, SettingKind,
        Tone,
    };

    #[test]
    fn plugin_list_json_shape_and_subcommand_table_have_expected_entries() {
        let names: Vec<&str> = SUBCOMMANDS.iter().map(|(n, _)| *n).collect();
        // Mended to the new fact: `theme` (share the scenes of a plugin as one file) is the last subcommand.
        assert_eq!(
            names,
            vec![
                "list", "enable", "disable", "reload", "logs", "doctor", "new", "build", "dev", "run", "install",
                "update", "rollback", "outdated", "search", "remove", "check", "theme"
            ]
        );

        let (id, cmd, args, json_flag) = parse_run_args(&[
            "linear".into(),
            "issue".into(),
            "ENG-42".into(),
            "--json".into(),
        ])
        .unwrap();
        assert_eq!(id, "linear");
        assert_eq!(cmd, "issue");
        assert_eq!(args, vec!["ENG-42"]);
        assert!(json_flag);

        let (_, _, passthrough, json_flag2) = parse_run_args(&[
            "linear".into(),
            "issue".into(),
            "--".into(),
            "--json".into(),
            "-v".into(),
        ])
        .unwrap();
        assert_eq!(passthrough, vec!["--json", "-v"]);
        assert!(!json_flag2);

        let sample = vec![PluginSummary {
            id: "linear-tasks".into(),
            name: "Linear Tasks".into(),
            version: "0.1.0".into(),
            description: "Linear issues on the rail".into(),
            status: PluginStatus::Running,
            enabled: true,
            approved: true,
            commands: vec![PluginCommandSpec {
                id: "sync".into(),
                title: "Sync".into(),
                description: None,
                keywords: vec!["linear".into()],
            }],
            rail_chips: vec![RailChip {
                id: "issue".into(),
                label: "ENG-42".into(),
                tone: Some(Tone::Accent),
                command: Some("sync".into()),
            }],
            panels: vec![],
            fences: vec![],
            blocks: vec![],
            settings: vec![PluginSettingSummary {
                key: "team".into(),
                kind: SettingKind::Text,
                title: "Team".into(),
                description: None,
                default: serde_json::json!("ENG"),
                value: serde_json::json!("CORE"),
                choices: vec![],
                min: None,
                max: None,
            }],
            last_build: None,
            dir: "/Users/test/.config/cursio/plugins/linear-tasks".into(),
            unknown: vec![],
            ignored_note: None,
            pid: Some(1234),
            failures: 0,
            ..Default::default()
        }];
        let json_str = format_list_json(&sample).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        let arr = parsed.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["id"], "linear-tasks");
        assert_eq!(arr[0]["status"]["state"], "running");
        assert_eq!(arr[0]["enabled"], true);
        assert_eq!(arr[0]["approved"], true);
        assert_eq!(arr[0]["rail_chips"][0]["label"], "ENG-42");
        assert_eq!(arr[0]["settings"][0]["value"], "CORE");
        assert_eq!(arr[0]["dir"], "/Users/test/.config/cursio/plugins/linear-tasks");
    }

    #[test]
    fn new_then_list_json_shows_plugin_off_with_not_built_state() {
        let base = std::env::temp_dir().join(format!(
            "cursio-plugin-cmd-new-list-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let plugins_dir = base.join("plugins");
        let data_dir = base.join("data");
        std::fs::create_dir_all(&plugins_dir).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();

        crate::plugin_scaffold::scaffold_plugin(&plugins_dir, "demo_plug", Some("Demo")).unwrap();

        let discovered = plugin_host::discover_plugins(&plugins_dir);
        let approvals = ApprovalStore::default();
        let enabled = std::collections::HashSet::new();
        let user_configs = std::collections::BTreeMap::new();
        let mut engine = Engine::new(Budgets::default(), data_dir, None, false);
        let _ = engine.sync(discovered, &enabled, &approvals, &user_configs, std::time::Instant::now());
        let summaries = engine.summaries();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].status, PluginStatus::Off);

        let json_str = format_list_json(&summaries).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        let arr = parsed.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["id"], "demo_plug");
        assert_eq!(arr[0]["status"]["state"], "off");
        assert_eq!(arr[0]["build"]["state"], "not built");
        assert_eq!(arr[0]["last_build"]["state"], "not built");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn what_an_update_and_the_doctor_say_of_a_plugin_that_needs_approval_names_the_manifest_and_the_program_it_runs() {
        assert_eq!(changed_note(false, false), "");
        assert_eq!(changed_note(true, false), " (plugin.toml changed; needs approval)", "the old words stand for a manifest alone");
        assert_eq!(changed_note(false, true), " (the program it runs changed; needs approval)");
        assert_eq!(changed_note(true, true), " (plugin.toml and the program it runs changed; needs approval)");

        let waiting = PluginSummary { id: "demo".into(), status: PluginStatus::NeedsApproval, ..Default::default() };
        let (ok, words) = diagnose_plugin(&waiting);
        assert!(!ok);
        assert!(words.contains("plugin.toml or the program it runs") && words.contains("cursio plugin enable demo"), "got: {words}");
    }

    /// L4 (`o4`): `build` and `dev` run a plugin's build line (or `cargo build`, and a `build.rs` is a program). For a plugin that came from a
    /// source that is code from outside, which `install --build` is already refused for from an agent pane: the two steps `install` and then
    /// `build` got round it. A plugin that an agent wrote itself has no record and keeps its loop; a person's terminal builds everything.
    #[test]
    fn a_plugin_that_came_from_a_source_is_not_built_or_watched_from_an_agent_pane_and_one_the_agent_wrote_is() {
        let data = crate::testkit::scratch::Scratch::new("build-from-pane");
        data.create();
        for id in ["installed", "wrote", "cut"] {
            std::fs::create_dir_all(plugin_host::source_record_path(&data, id).parent().unwrap()).unwrap();
        }
        let record = crate::plugin_proto::PluginSource {
            url: "https://example.com/owner/notes.git".into(),
            rev: "0123456789abcdef".into(),
            ..Default::default()
        };
        plugin_host::write_source_record(&data, "installed", &record).unwrap();
        std::fs::write(plugin_host::source_record_path(&data, "cut"), b"{\"url\": \"https://exam").unwrap();

        for verb in ["build", "dev"] {
            let refusal = build_refused_from_pane(verb, "installed", &data, true)
                .unwrap_or_else(|| panic!("`plugin {verb}` of a plugin that came from a source ran in an agent pane"));
            assert!(
                refusal.starts_with("refused:") && refusal.contains(&format!("`cursio plugin {verb} installed`")) && refusal.contains("not allowed from an agent pane"),
                "what is refused: {refusal}"
            );
            assert!(refusal.contains("a build runs that code on this Mac") && refusal.contains("owner/notes"), "why, and where it came from: {refusal}");
            assert!(refusal.contains("their own terminal") && refusal.contains("turning the plugin on builds it"), "what to do: {refusal}");
            assert_eq!(build_refused_from_pane(verb, "installed", &data, false), None, "a person's terminal builds it as before");
            assert_eq!(build_refused_from_pane(verb, "wrote", &data, true), None, "a plugin that an agent wrote itself keeps its loop");
            assert_eq!(build_refused_from_pane(verb, "not-there", &data, true), None, "no record, no data folder: nothing came from outside");
            let cut = build_refused_from_pane(verb, "cut", &data, true).expect("a record that was cut is still a record: the code may have come from outside");
            assert!(cut.contains("came from a source"), "an unreadable record names no place: {cut}");
        }
    }
}

#[cfg(test)]
#[path = "plugin_sdk_tests.rs"]
mod plugin_sdk_tests;
#[cfg(test)]
#[path = "plugin_sdk_scripts_tests.rs"]
mod plugin_sdk_scripts_tests;
#[cfg(test)]
#[path = "plugin_cmd_languages_tests.rs"]
mod plugin_cmd_languages_tests;

#[cfg(test)]
#[path = "plugin_turn_on_tests.rs"]
mod plugin_turn_on_tests;

#[cfg(test)]
#[path = "plugin_cmd_words_tests.rs"]
mod plugin_cmd_words_tests;

#[cfg(test)]
#[path = "plugin_cmd_remove_tests.rs"]
mod plugin_cmd_remove_tests;
#[cfg(test)]
#[path = "plugin_cmd_hostile_times_tests.rs"]
mod plugin_cmd_hostile_times_tests;
#[cfg(test)]
#[path = "plugin_cmd_declares_tests.rs"]
mod plugin_cmd_declares_tests;
// What the commands print of words that a plugin or a program it started wrote: nothing in them is a terminal's to obey.
#[cfg(test)]
#[path = "plugin_cmd_printed_tests.rs"]
mod plugin_cmd_printed_tests;

// What `enable` says of a plugin that gives scenes and of one that has no program (b2697).
#[cfg(test)]
#[path = "plugin_cmd_scenes_tests.rs"]
mod plugin_cmd_scenes_tests;

// What `enable` and the tables print of text that a plugin's folder, a catalog or a remote wrote is made fit for a terminal first.
#[cfg(test)]
#[path = "plugin_cmd_shown_tests.rs"]
mod plugin_cmd_shown_tests;
// What `enable` says of the one word that Cursio keeps, `places` (b2702).
#[cfg(test)]
#[path = "plugin_cmd_places_tests.rs"]
mod plugin_cmd_places_tests;

// What the tables of the commands draw: every column begins at the same cell in every row, whatever letters the cells hold.
#[cfg(test)]
#[path = "plugin_cmd_table_tests.rs"]
mod table_tests;

// What `enable` says of a plugin of kind `luau` (it runs in the window and starts no program) and what `build` and `dev` say of it (there is nothing to build): b2707.
#[cfg(test)]
#[path = "plugin_cmd_luau_tests.rs"]
mod plugin_cmd_luau_tests;

// What `enable` says and builds by what a plugin holds that runs: scenes alone, Luau code, a program, and a package of scenes with code too.
#[cfg(test)]
#[path = "plugin_cmd_kinds_tests.rs"]
mod plugin_cmd_kinds_tests;

// What `check` reads from the command line and the code it ends with (b2709).
#[cfg(test)]
#[path = "plugin_cmd_check_tests.rs"]
mod plugin_cmd_check_tests;

// What `enable` turns on: the plugin that was read, or nothing.
#[cfg(test)]
#[path = "plugin_cmd_activation_tests.rs"]
mod plugin_cmd_activation_tests;

// A word after `outdated`, which takes none.
#[cfg(test)]
#[path = "plugin_cmd_listing_tests.rs"]
mod plugin_cmd_listing_tests;

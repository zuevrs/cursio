//! Session-server supervisor for out-of-process plugins (`~/.config/cursio/plugins/<id>/plugin.toml`).
//!
//! # Plugin Wire Protocol (v1)
//!
//! Every enabled, approved plugin runs as an isolated child process of the session server (`server.rs`)
//! in its own process group (`process_group(0)`), speaking newline-delimited JSON objects over `stdin`
//! and `stdout` (UTF-8, at most 256 KiB per line). `stderr` is plain UTF-8 text appended to a rolling
//! `<data_dir>/plugins/<id>/log.txt` (256 KiB cap).
//!
//! ## 1. Framing & Version Rule
//!
//! - One JSON object per line (`\n`), UTF-8, maximum 256 KiB per line (`MAX_LINE_BYTES`).
//! - Requests have `{ "id": <number|string>, "method": "<name>", "params": { ... } }`.
//! - Notifications omit `"id"`: `{ "method": "<name>", "params": { ... } }`.
//! - Responses have `{ "id": <id>, "result": <value> }` or `{ "id": <id>, "error": { "code": "<word>", "message": "..." } }`.
//! - Error codes are small words: `refused`, `busy_typing`, `cap_reached`, `unknown_method`, `bad_params`, `timeout`, `not_yours`, `permission_denied`.
//! - **Version rule**: the host speaks `protocol = 1` (`PROTOCOL_VERSION`). A plugin whose manifest or `init`
//!   reply declares a higher `protocol` than the host knows is refused with a clear status (`Invalid` or `Failed`).
//!
//! ## 2. Host -> Plugin Requests & Notifications
//!
//! - `init` (`{ protocol: 1, id, dir, data_dir, settings, machine }`, 2000 ms budget):
//!   the plugin answers with `{ protocol: 1, commands, rail_chips, panels, events }` (what it adds and which
//!   event names it wants).
//! - `command` (`{ id, pane? }`, 2000 ms budget): runs a command declared by the plugin.
//! - `tool` (`{ name, arguments, caller: "mcp" }`, per-tool `timeout_ms` budget up to 30000 ms, default 5000 ms):
//!   runs a declared `[[tools]]` entry and answers with `{ content: [{ type: "text", text }], is_error? }`.
//! - `cli` (`{ name, args: [..], caller: "cli" }`, 2000 ms `call_timeout` budget):
//!   runs a declared `[[cli]]` subcommand (`cursio plugin run <id> <name> [args...]`) and answers with
//!   `{ stdout, stderr?, code }`.
//! - `turn.check` (`{ pane, ts, agent, cwd, summary, changed }`, 2000 ms budget, only for a plugin whose manifest says
//!   `checks_turns = true`): an agent's turn ended and the plugin may hold Done. `summary` is what the agent said last (at most 2,000
//!   characters), `changed` the files the turn changed as far as the checkpoints know them (at most 200). The plugin answers
//!   `{ verdict: "pass" | "hold" | "ask", reason? }` (`reason` at most 200 characters): `hold` puts the pane in `Needs you` with
//!   `Held by <plugin>: <reason>`, `ask` is a hold that also asks `Done?` in the Thread. Every other shape, a late answer, a crash, a
//!   plugin that is off and a plugin with no such key are a `pass` and show nothing. All the plugins that check are asked together and the
//!   strictest answer stands; a plugin that held three turn ends of one pane in a row is not asked about that pane any more (it is ignored for
//!   it, from the fourth turn end, until it is turned off or reloaded). A plugin allows nothing here: only the person's `Done anyway`
//!   lets a held turn go.
//! - `shutdown` (`{}`): asks the plugin to exit cleanly before its process group is killed.
//! - `event` (notification, `{ kind, pane?, ts, ... }`): sent for subscribed event kinds (`pane_started`,
//!   `pane_exited`, `agent_state`, `subagent_wake`, `command_started`, `command_finished`, `cwd_changed`),
//!   rate-limited to 20 events/s per plugin with 250 ms coalescing for bursts of `agent_state` on one pane.
//!
//! ### Tools and commands (`[[tools]]` and `[[cli]]`)
//!
//! - A plugin may declare up to 16 `[[tools]]` (`name` matching `[a-z][a-z0-9_]{0,39}`, `description`,
//!   `input_schema` as a TOML table or JSON object string up to 16 KiB, `readonly = true|false`,
//!   `timeout_ms` in `1..=30000` with default `5000`) and up to 16 `[[cli]]` commands (`name`, `summary`, `usage`).
//! - A plugin cannot declare a tool whose name collides with a built-in MCP tool.
//! - On MCP (`cursio mcp --plugins`), each tool of an enabled, `Running` plugin is offered as `plugin_<id>_<name>`
//!   (with `-` in `<id>` turned into `_`). A tool call that exceeds `timeout_ms` returns `"<id> did not answer in time"`
//!   and counts as a plugin failure when it times out twice in a row.
//! - Both `tool` and `cli` requests/responses over the 256 KiB line limit are an error; a tool result over 256 KiB
//!   is cut with a note. The plugin sees only `caller: "mcp"` or `"cli"`, never a pane ID or secret key.
//!
//! ## 3. Plugin -> Host Requests & Notifications
//!
//! - Requests (answered with `result` or `error { code, message }`):
//!   - `host.info` -> `{ cursio_version, cursio_build, protocol: 1, safe_mode, machine }`
//!   - `panes.list` -> `{ panes: Vec<PaneInfo> }` (same shape as `cursio ps --json`, including `parent` and `children`)
//!   - `panes.focused` -> `{ pane: Option<u32> }`
//!   - `panes.read { pane, lines? }` -> `{ text: String }`
//!   - `panes.send { pane, text, enter? }` -> `{ ok: true }` (subject to the human-typing guard; error `busy_typing`)
//!   - `panes.keys { pane, keys }` -> `{ ok: true }` (subject to the human-typing guard; error `busy_typing`)
//!   - `panes.spawn { name?, cwd?, command?, parent?, idem? }` -> `{ pane: u32 }` (subject to `[orchestration]` caps and 2 panes / 10 s; error `cap_reached`; a `command` that starts an agent is held as `agents.start` is)
//!   - `panes.close { pane, subtree? }` -> `{ ok: true }` (only for a pane this plugin started or one below it; error `not_yours` otherwise)
//!   - `agents.start { name?, cwd?, command, prompt?, parent?, idem? }` -> `{ pane: u32 }` (subject to `[orchestration]` caps and 2 panes / 10 s; error `cap_reached`;
//!     a helper never starts with more power than its Manager: the start is refused whole, with error `refused`, when it asks for more than the agent pane that `parent`
//!     names has, and a start that names no agent as its parent may ask only for what an agent that asks before it acts does)
//!   - `agents.prompt { pane, text }` -> `{ ok: true }` (subject to the human-typing guard; error `busy_typing`)
//!   - `agents.wait { panes, states?, any?, timeout_ms? }` -> `{ pane, state, exit_code, timed_out }`
//!   - `agents.answer { pane, option?, label? }` -> `{ ok: true, chosen }` (answers a question; what a helper asks to be allowed is the user's to allow, so an answer at a
//!     permission ask is refused with error `refused`, as an agent's is)
//!   - `agents.answer { pane, deny: true }` -> `{ ok: true, chosen }` (the one answer a plugin may give at a helper's permission ask: the agent's own No, which the
//!     server finds on the helper's screen by the word its card gives and presses; it goes alone, with no `option` or `label`, and `chosen` is the offer it pressed. It
//!     is refused with error `refused`, and nothing is pressed, when nothing on the screen says No in that agent's words, when two offers do, or when the card of
//!     the agent says nothing of how it says No)
//!   - `agents.roster` -> `{ agents: [{ pane, name, process, cwd, state, message, parent }] }` (the agent panes of this server, by pane number)
//!   - `agents.explain { pane }` -> `PaneExplain`
//!   - `kv.get { key }` -> `{ value: Option<Value> }`
//!   - `kv.set { key, value }` -> `{ ok: true }` (persisted in `<data_dir>/plugins/<id>/kv.json`, capped at 1 MiB)
//!   - `kv.delete { key }` -> `{ ok: true }`
//!   - `settings.get` -> `{ settings: BTreeMap<String, Value> }` (values from `[plugin.<id>]` for keys declared in `plugin.toml`)
//!   - `ui.input { title, placeholder?, value?, confirm?, timeout? }` -> `{ value }` and `ui.pick { title, items, multiple?, allow_other?, placeholder?, value?, confirm?, timeout? }` -> `{ ids, text? }`:
//!     a question for the person, drawn in the one search of a window; the answer may be an error whose `code` is one of six reasons. See "Questions to the person" below.
//! - Notifications:
//!   - `log { level, message }`
//!   - `ui.toast { level, title, sub?, action? }`: `action` is `{ label, command }`, a button on the message that runs that command of this plugin once and
//!     takes the message away; a message with no action is drawn as it always was
//!   - `ui.rail.set { id, label, tone?, command? }` and `ui.rail.clear { id }`
//!   - `ui.panel.set { panel, doc }` (`id` and `content` are read as `panel` and `doc`): the document of one of the
//!     plugin's panels (declared in `[[panels]]` or in `init`), as the SDK's `Doc` writes it: `{ id, mode, listen, ops }`, or a
//!     root node `{ k, p, c }`. See "Panels and fences" below.
//!   - `ui.panel.close { panel }`: takes the document away; the tab stays and says that it waits.
//!   - `ui.open { path_or_url }`
//!   - `ui.place.set { place, data }`: fills a place of the window, or takes what the plugin put there away when `data` is null. See "Pictures and places" below.
//!
//! ## Panels and fences (what a plugin's own screens ask of the host)
//!
//! - A panel is a document of Cursio's own blocks (`tsp`, see `src/tsp.rs`) that the window draws in a tab at the right. The
//!   host checks each document (`tsp::panel::news`: at most 10,000 nodes and 1 MiB of text, depth `MAX_DEPTH`) and tells every
//!   window the whole of it as `Reply::PluginSurface`, and a window that joins later. At most ten documents a second go out
//!   for a panel and the newest wins: a document that comes sooner waits for its turn and is checked then. A document that is
//!   not taken leaves the last good one in place and shows an error toast (one in five seconds for a panel).
//!   A plugin that is turned off, fails or is removed has its panels closed at once.
//! - What the person does in a panel (a click, a key, an edit) reaches the plugin as the notification
//!   `input { panel, input }`, where `input` is the body that a pane's program would read (`tsp::input_body`):
//!   `{ ev: "pointer", sf, id, btn, x, y, do? }`, `{ ev: "key", ... }` or `{ ev: "edit", ... }`. A click on a tab, a segment or
//!   a choice of a `select` has the id `<node id>/<item id>`.
//! - A fence is a block in the chat's markdown whose language the plugin declared in `[[fences]]`. The host asks the plugin
//!   `fence { lang, code }` (a request: the plugin answers `{ doc }`, a document as above, or an error) and passes the answer
//!   to the window that asked. The host waits for one second; the window gives up sooner.
//!
//! ## Questions to the person (`ui.input` and `ui.pick`)
//!
//! - A plugin that needs a word from the person (a command that wants an argument, a choice of one thing among several) sends a request and waits for its answer, as it waits for any other (the SDK's
//!   `ctx.call_raw("ui.input", ...)` returns when the answer comes). `ui.input` is one line of text: `title` (what is asked, required), `placeholder`, `value` (what the line holds to begin with) and `confirm` (what Enter
//!   does, in a word or two). It answers `{ value }`. `ui.pick` is a list to choose from: `items` (at most 2,000, each a plain string or `{ id, title?, subtitle?, icon?, detail?, selected? }`), `multiple` and
//!   `allow_other`. It answers `{ ids: [..], text? }`: the ids of the rows taken, and `text` when the person typed words of their own in place of a row and the question allowed it. The plugin is never given an
//!   id that it did not offer. `timeout` is in seconds, 300 when it is not given and at most 3600.
//! - The question is drawn in the one search (the palette) of every window that is attached and has said that it can draw one. One question is open at a time in the whole host, the first window that answers decides
//!   and the others take theirs away, and Esc in any window closes it for all of them.
//! - What is not an answer is an error whose `code` is one of six words: `cancelled` (the person closed it), `timeout`, `no_client` (no window is attached), `unsupported` (no attached window can draw a question,
//!   or the plugin is Luau code that Cursio runs in a window, which cannot wait for a person), `busy` (a question is already open, by any plugin) and `failed` (a window sent an answer that does not fit). A question
//!   that is not well made is `bad_params`, with the words that say what is wrong.
//! - While the person is asked, the plugin's own clock stops: the command that was waiting is told to the window as done, and the calls that the plugin was given meanwhile (a tool, a CLI call, a command) have their whole
//!   budget again from the moment the question ends. The callers of a tool and of a CLI command keep their own waits (the tool's `timeout_ms` and two seconds, five seconds): a question that is still open after
//!   them is not waited for, and the caller is told that the call timed out.
//!
//! ## Buttons and openers (what a plugin puts in Cursio's own controls)
//!
//! Three manifest tables, all of them read when the plugin is discovered and shown only while it is running (a plugin that is off
//! or failed has none). Cursio draws the controls in its own style; the plugin gives a title and the name of a picture.
//!
//! - `[[pane_actions]]` (`id`, `title`, `icon`, `when = "any" | "chat" | "terminal" | "agent"`, at most 4 for a plugin): a button in
//!   the head of a pane, and a row (with the plugin's name beside it) in the head's `...` menu where the head is too narrow. `chat`
//!   is a pane that shows a chat, `terminal` one that shows a screen, `agent` one with an agent in it (in either form).
//! - `[[composer_actions]]` (`id`, `title`, `icon`, at most 4): a small button at the end of the left group of a chat's composer
//!   footer, in the footer's overflow where it is narrow.
//! - `[[openers]]` (`id`, `title`, `glob = ["*.sqlite", "*.db"]`, at most 8, at most 8 globs each): `Open with <plugin>` in the menu of
//!   a file in the Files panel, for the files whose name a glob names (the case of letters does not matter). It never becomes the
//!   way a file is opened when it is clicked.
//! - Not more than 12 pane buttons, 12 composer buttons and 12 openers are shown of all the plugins together (the first 12 in the
//!   order of the plugin list); the rest are still the plugin's commands.
//! - A click on a pane or composer button is the request `command { id, pane }` with the action's `id`, and the plugin answers it
//!   as it answers any command. The id need not be listed in `[[commands]]` (that list is what the one search offers): the
//!   action itself is the declaration. A plugin that answers with an error is told to the person in plain words, as an error of
//!   any command is.
//! - What the plugin answers with is what it can already say: `ui.toast`, `ui.rail.set`, `ui.panel.set`, and now
//!   `ui.compose.insert { pane, text }` (a notification): `text` goes to the composer line of the chat in `pane`, on a new line
//!   after what the person wrote there (a blank line between them), and is NEVER sent: the person reads it and sends it, or does not (no plugin can press
//!   send). Text is cut at 16 KiB, and a pane with no chat in it takes none.
//! - `open { id, path, pane? }` (a request, 2 s): the person chose `Open with` for the opener `id` on the file at `path`. The plugin
//!   answers `{ doc }`, a document as for a panel (`tsp::panel::news`: at most 10,000 nodes and 1 MiB), or an error. The request never
//!   carries the file: the plugin gets the PATH and reads the file itself, as a program with the person's own rights, however big it is
//!   (Cursio reads nothing in the plugin's name, and the peek's own `Source` side keeps its bounds). The document is drawn in the
//!   peek beside the Files panel, with a `Preview | Source` switch; it is a still picture of the file (it has no way back to the
//!   plugin). A plugin that does not answer in time leaves the peek as it was, with one quiet line. The host also refuses an
//!   `open` for an opener the plugin did not declare, or for a file that none of the opener's globs names.
//!
//! ## Scenes (what a plugin gives for the ground behind an empty Thread)
//!
//! `[[backgrounds]]` (`id`, `name`, `layers`, `parallax`, `reduced_motion`, `shader`, `dark`, `twin`, at most 64 for a plugin) is DATA ONLY. Each scene is layers of pictures from the plugin's own folder
//! (`[[backgrounds.layers]]`: `picture`, a PNG, JPEG or WebP path below the folder, and `depth` from 0 to 8, how far it follows the pointer), `parallax = { x, y }` in points (from -40 to 40)
//! for a layer one step deep, and `reduced_motion = "still"` (the layers stand at rest, the default) or `"off"` (nothing is drawn) for a window that asks for less motion. A scene has from one
//! to `MAX_BACKGROUND_LAYERS` layers (a part that moves is a layer of its own), a picture weighs at most 2 MiB and the pictures of a scene 8 MiB together (`plugin_scenes` looks at the files when the window reads them). No program of the plugin runs
//! for a scene and the plugin sends nothing for it: a plugin may have no `run`, and is then data only (it declares no `[[commands]]`, `[[rail]]`, `[[panels]]` or anything else that a program
//! would answer; it is `running` as soon as it is on and approved, with no process).
//!
//! The manifest says `engines.cursio` of `BACKGROUNDS_SINCE` or newer, so that an older Cursio refuses the plugin at the turn-on in words that say which Cursio it needs
//! (`needs::turn_on_refusal`), and this one refuses a manifest that has the table and does not say it (`backgrounds::check`). The window reads the pictures from ITS OWN plugin folder, for the
//! plugins that are on and approved on that computer: no `Reply::Plugins` carries a scene, no flag of a greeting, no picture goes over the wire, and a window that shows another
//! Computer wears the scenes of THIS computer's plugins.
//!
//! ## The places, and the one permission that Cursio keeps (b2702)
//!
//! Every place of the window that a plugin may fill has a row in `places::TABLE` (its name, how it is filled, the shape of its data, its limits and the permission that it asks), and the
//! Turn on card, `cursio plugin enable` and the page of Settings that lists the places are written from that table. The permission is the word `places` of `capabilities`, the first word
//! that Cursio keeps and does not only show: a plugin that did not declare it is refused with `permission_denied` at each `ui.place.set` (taking a chip away too, and whatever place it
//! names) and its scenes are left out when the window reads them (`plugin_scenes::read_pack`). It cannot give itself the word later: the manifest's bytes are what the person approved.
//!
//! ## Pictures and places (what a plugin PROCESS may send, b2696 and b2701)
//!
//! - A picture is `{ src }`, a PNG, JPEG or WebP file below the plugin's own folder (written as a scene's layer is: no `.` or `..`, no root, no link that leads out), or `{ data }`, its
//!   bytes in base64: never an address (`https:`, `data:`, `file:` and `//host` are refused with the reason: the window has no HTTP client, and a plugin never makes this computer fetch
//!   anything). A picture weighs at most 2 MiB and has at most 2048 by 2048 pixels, a document has at most 8 pictures and 4 MiB of them together (`plugin_proto::picture`). The host reads
//!   and checks the picture where the plugin runs, writes what it checked as a file of its own in the data folder (`plugin-pictures`, held to 64 MiB), and tells a window THAT file: what is
//!   drawn is what was checked, through `picture_cache::source`, and a window draws no file that is not in that folder.
//! - The node `image` of a panel's document (or of a fence's or an `open`'s) is a picture: `{ k: "image", p: { src | data, alt?, w?, h? } }` (`w` and `h` are points; with one of them the
//!   other follows the picture's proportions, with none the picture is drawn at its own size, brought down to 240 points on its longer side; no side is more than 640). A document with a
//!   picture that is refused is refused whole (a budget refusal for a cap, a bad document for the rest) and the panel keeps the last good one.
//! - `ui.place.set { place, data }` fills a place of the window (a plugin that declared `places`: see above). The places that a call fills are the rows of `places::TABLE` that are `Fill::Call`, and
//!   each row says which keys of `data` it draws and what it needs at the least: data that does not fit is `bad_params` with the reason, at once (`Place::fit`), and is never held. `pane.chip` is a chip next to the
//!   title of a pane's head, the same on every head of the window:
//!   `data` is `{ text?, icon?, tone?, command?, tip?, picture? }` with at least one of `text`, `icon` and `picture`; `tone` is a word that `ui.rail.set` takes (`neutral`, `accent`, `good` or `ok`, `warn` or `warning`, `bad` or `error`, `info`), `command` the id of one of the
//!   plugin's commands (a press runs it for the pane whose head it is on), `icon` a name that a pane action's icon may be, `picture` a picture as above. `data` of null takes the chip away. At
//!   most ten sets a second go out for a place and the newest wins (a set that comes sooner waits for its turn and is checked then, as a panel's document is); an unknown place is `bad_params`.
//!   The chip goes to every window as `Reply::PluginPlace`, and to a window that joins later; it is taken away when the plugin stops. A window that shows another Computer shows no chip: the
//!   plugins that it would hear are the other machine's, and nothing of a foreign machine's plugins is drawn.
//! - `composer.line` (b2607) is one quiet line under the field of every Thread, in the strip that holds what the Thread says of itself: `data` is `{ text, icon?, tone?, command?, tip? }` and no picture
//!   (a line is words), and a press on it runs `command` for the pane. `pane.menu` is an item in the menu of every pane's head: `data` is `{ text, command }`, and a press runs `command` for that pane.
//!   Each plugin has one of each, they are held and sent as a chip is, they go to the windows as the chip does and are drawn only for plugins that run, and a window that shows another Computer draws
//!   neither (`workspace::plugin_places`). What a window draws of a place is what the place's row says it takes: the plugin's code has no part in it.
//!
//! ## Luau plugins (what a plugin may be made of, b2707)
//!
//! `kind = "luau"` makes a plugin of Luau code that runs INSIDE the window: no program is started for it, so its manifest has no `run` and no `build`, and its folder is the code (`init.luau` starts it, and every other
//! `.luau` file of the folder is code that it may load). The manifest names `engines.cursio` of `LUAU_SINCE` or newer, so that an older Cursio refuses the plugin at the turn-on in words that say which Cursio it needs
//! (`luau_kind::check`, `needs::turn_on_refusal`). The approval pins EVERY `.luau` file of the folder beside `plugin.toml` (`luau_files::pin`, held in `DiscoveredPlugin::run_sha256`): a file that is edited, added or taken away
//! is `Needs approval`. An install refuses a folder that has no `init.luau` and builds nothing for one that has; the Turn on card and `cursio plugin enable` say that the code runs in the window and starts no program.
//! The code runs in the window, from the folder of the computer that the window is on, and is approved there (`luau_window`, b2711): the server starts nothing for it. It lists a Luau plugin that is on and approved
//! as `Running` in a build that has the engine (the window lays over that what it knows of the code: one that failed stands `Failed` with the words), and as `Failed` with `luau_kind::NO_ENGINE` in a build that has
//! none, the session server of a computer that has no window.
//! The one permission that Cursio keeps, `places`, is asked at the door that every call of a plugin comes through (`handle_local_call`, then `PluginSlot::set_place`), whatever the plugin is made of: a call of Luau code
//! that the host binds must come in by that door and not beside it, and `luau_places_tests` pins that the slot of the kind is refused as a program is. The bindings themselves are not built yet.
//!
//! ## 4. Budgets & Supervision (`Budgets`)
//!
//! - `init` or `command` reply: 2000 ms (`call_timeout`).
//! - Pipe write blocked: 2000 ms (`pipe_timeout`).
//! - Line length: 256 KiB (`max_line_bytes`).
//! - Lines waiting: at most 1,024 lines (and 8 MiB) of a plugin's output wait for the supervisor (`waiting::MAX_WAITING_LINES`); the plugin's reader waits for room at that, so a plugin that writes faster
//!   than the host reads is stopped by its own pipe and the host holds a few megabytes of its output, not a gigabyte (b4903).
//! - Names: `name` is cut to 80 letters and `description` to 400 when the manifest is read (`MAX_NAME_LETTERS`, `MAX_DESCRIPTION_LETTERS`), between whole letters (b4901).
//! - Scene copies: the layers of a manifest that say `like = N` copy at most 40,000 keys of motion together, over all its scenes (`backgrounds::MAX_COPIED_KEYS`); the manifest that would copy more is refused (b4902).
//! - Memory RSS: 64 MiB (`max_rss_bytes`), sampled every 5 s (`memory_poll`).
//! - Event rate: 20 events/s per plugin, with 250 ms coalescing window for `agent_state` per pane.
//! - Circuit breaker (`breaker::strike`, the one count that a plugin of Luau code is held to as well): 1st failure restarts after 1 s, 2nd after 2 s, 3rd failure within 60 s marks the
//!   plugin `PluginStatus::Failed(reason)`, kills its process group (`SIGTERM`, then `SIGKILL` after 200 ms),
//!   and does not restart until `reload` or a new `enable`.
//! - A plugin never keeps the session server alive when all windows and panes are gone (a plugin that must
//!   run with no window is a schedule's job).

pub use crate::plugin_proto::*;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::tsp;

/// The most letters of a plugin's `name` that the host keeps: it is shown in the plugin list, on the chips and in the messages that the window says in the plugin's name, and a name of a
/// thousand letters is nobody's wish. What is more is cut when the manifest is read, between whole letters (`parse_manifest`).
pub const MAX_NAME_LETTERS: usize = 80;
/// The same for `description`, the sentence under the name in the list of plugins.
pub const MAX_DESCRIPTION_LETTERS: usize = 400;

pub(crate) mod breaker;
mod manifest_memo;
// The stamp of a file, which the window's reading of a plugin's scenes keeps what it read by (b4916).
pub(crate) mod run_files;
pub(crate) mod run_names;
pub mod backgrounds;
pub mod board_sections;
pub mod needs;
pub mod places;
pub mod registration;
pub mod sidebar_list;
// The blocks of an answer that a plugin of Luau code draws: what `[[blocks]]` may say, and which plugin draws which language.
pub mod blocks;
pub mod remove;
mod turn_asks;
mod listed;
/// The plugin that the host's refusal of a window's turn-on says was not turned on because it changed since the window looked at it, and none for any other message (`listed::refused_for`).
pub fn refused_for(message: &str) -> Option<&str> {
    listed::refused_for(message)
}
mod prompts;
// How many lines of a plugin's output may stand waiting for the supervisor: the reader of a plugin that writes faster waits for room (b4903).
mod waiting;
pub mod luau_files;
pub mod luau_kind;
pub mod file_viewers;
pub mod viewer_grant;
pub mod messages;
pub mod actions;
// The door that the Luau code of a folder under check is given: the engine's own answer to its calls (b2709).
#[cfg(feature = "luau")]
pub(crate) mod luau_door;

const KNOWN_TOP_KEYS: &[&str] = &[
    "id",
    "name",
    "version",
    "description",
    "protocol",
    "run",
    "build",
    "commands",
    "rail",
    "panels",
    "fences",
    "pane_actions",
    "composer_actions",
    "openers",
    "capabilities",
    "engines",
    "checks_turns",
    "settings",
    "plugin",
    "tools",
    "cli",
    "backgrounds",
    "kind",
    "file_viewers",
    "messages",
    "sidebar_lists",
    "board_sections",
    "blocks",
    "message_actions",
    "draft_transforms",
];

// ---- Budgets ----------------------------------------------------------------

/// Supervision, rate-limit, and memory budgets for plugin processes.
/// Tests can shorten these durations and limits to run in milliseconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Budgets {
    /// Maximum time for a plugin to answer `init` or `command` (default 2000 ms).
    pub call_timeout: Duration,
    /// Maximum time a plugin's stdin pipe may stay full before it is treated as stuck (default 2000 ms).
    pub pipe_timeout: Duration,
    /// Maximum bytes in a single JSON line from plugin stdout (default 256 KiB).
    pub max_line_bytes: usize,
    /// Maximum resident memory (`RSS`) in bytes before a plugin is killed (default 64 MiB).
    pub max_rss_bytes: u64,
    /// How often resident memory is sampled via `procinfo::process_rss_bytes` (default 5 s).
    pub memory_poll: Duration,
    /// Maximum `event` notifications sent to one plugin per second (default 20).
    pub max_events_per_sec: usize,
    /// Window over which bursts of `agent_state` for the same pane are coalesced to the last one (default 250 ms).
    pub coalesce_window: Duration,
    /// Consecutive non-JSON stdout lines that trigger a plugin failure (default 3).
    pub max_bad_json_lines: u32,
    /// Rolling window for counting consecutive failures toward the circuit breaker (default 60 s).
    pub failure_window: Duration,
    /// Number of failures within `failure_window` that trips the circuit breaker to `Failed` (default 3).
    pub max_failures: u32,
    /// Delay before restarting after the first failure (default 1 s).
    pub backoff_first: Duration,
    /// Delay before restarting after the second failure (default 2 s).
    pub backoff_second: Duration,
    /// Grace period between `SIGTERM` and `SIGKILL` when stopping a plugin process group (default 200 ms).
    pub kill_grace: Duration,
    /// Maximum panes/agents a single plugin may start within `spawn_window` (default 2).
    pub max_spawns_per_10s: usize,
    /// Rolling window for `max_spawns_per_10s` (default 10 s).
    pub spawn_window: Duration,
    /// Maximum wall-clock duration for `cursio plugin build` before its process group is killed (default 5 min).
    pub build_timeout: Duration,
}

impl Default for Budgets {
    fn default() -> Self {
        Budgets {
            call_timeout: Duration::from_millis(2000),
            pipe_timeout: Duration::from_millis(2000),
            max_line_bytes: MAX_LINE_BYTES,
            max_rss_bytes: 64 * 1024 * 1024,
            memory_poll: Duration::from_secs(5),
            max_events_per_sec: 20,
            coalesce_window: Duration::from_millis(250),
            max_bad_json_lines: 3,
            failure_window: Duration::from_secs(60),
            max_failures: 3,
            backoff_first: Duration::from_secs(1),
            backoff_second: Duration::from_secs(2),
            kill_grace: Duration::from_millis(200),
            max_spawns_per_10s: 2,
            spawn_window: Duration::from_secs(10),
            build_timeout: Duration::from_secs(300),
        }
    }
}

// ---- Manifest parsing & validation ------------------------------------------

/// Validates a plugin identifier against `[a-z0-9][a-z0-9_-]{0,39}`.
pub fn is_valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > 40 {
        return false;
    }
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

/// Validates a plugin tool name against `[a-z][a-z0-9_]{0,39}`.
pub fn is_valid_tool_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 40 {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

/// Validates a plugin CLI subcommand name against `[a-z][a-z0-9_-]{0,39}`.
pub fn is_valid_cli_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 40 {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
}

/// Canonical MCP tool name for a plugin tool (`plugin_<id>_<name>`, with `-` in `<id>` turned into `_`).
pub fn plugin_tool_name(plugin_id: &str, tool_name: &str) -> String {
    format!("plugin_{}_{tool_name}", plugin_id.replace('-', "_"))
}

/// Validates that a relative executable path in `run[0]` contains no `..` traversal when it is a relative path.
pub fn is_safe_run_program(program: &str) -> bool {
    let trimmed = program.trim();
    if trimmed.is_empty() {
        return false;
    }
    let path = Path::new(trimmed);
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return false;
        }
    }
    true
}

/// Finds the 1-based line number of `needle` in `raw` (defaults to 1 if not found). A comment is not looked in (`without_comment`): a line over the key that says "the name of the plugin" is not the line of `name`,
/// which an error would be said to be at (b4917).
fn line_of(raw: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 1;
    }
    raw.lines().position(|line| without_comment(line).contains(needle)).map_or(1, |at| at + 1)
}

/// A line of a manifest without its comment: the text up to the first `#` that does not stand in a string (a basic string in double quotes, which has escapes, or a literal one in single quotes).
fn without_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, ch) in line.char_indices() {
        match quote {
            Some('"') if escaped => escaped = false,
            Some('"') if ch == '\\' => escaped = true,
            Some(open) if ch == open => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '#' => return &line[..at],
            None => {}
        }
    }
    line
}

/// The first `most` bytes of `text`, or fewer so that no cluster is cut in two: a letter is not left without its accent, nor a flag with one of its two letters.
fn cut_at(text: &str, most: usize) -> &str {
    crate::graphemes::head_bytes(text, most)
}

/// Converts a byte offset into a 1-based line number in `raw`.
fn line_at_offset(raw: &str, offset: usize) -> usize {
    let clamped = offset.min(raw.len());
    raw.as_bytes()[..clamped].iter().filter(|&&b| b == b'\n').count() + 1
}

/// Parses and validates a `plugin.toml` string for a plugin living in folder `folder_name`.
///
/// Unknown top-level tables (`[[tools]]`, `[[cli]]`, etc.) are recorded in `manifest.unknown` and ignored so an older Cursio never
/// refuses a newer manifest.
/// Any syntax or validation problem returns `Err("line N: ...")` suitable for `PluginStatus::Invalid`.
pub fn parse_manifest(raw: &str, folder_name: &str) -> Result<PluginManifest, String> {
    if raw.len() > MAX_MANIFEST_BYTES {
        return Err(format!(
            "line 1: manifest is {} bytes (at most {MAX_MANIFEST_BYTES} bytes allowed)",
            raw.len()
        ));
    }
    let mut table: toml::map::Map<String, toml::Value> = toml::from_str(raw).map_err(|err| {
        let line = err.span().map(|s| line_at_offset(raw, s.start)).unwrap_or(1);
        format!("line {line}: {}", err.message())
    })?;

    // If a manifest wraps header fields in `[plugin]`, hoist them to the top level if not already set.
    if let Some(toml::Value::Table(plugin_sec)) = table.remove("plugin") {
        for (k, v) in plugin_sec {
            if k == "entrypoint" && !table.contains_key("run") {
                if let Some(s) = v.as_str() {
                    table.insert("run".to_string(), toml::Value::Array(vec![toml::Value::String(s.to_string())]));
                }
            } else {
                table.entry(k).or_insert(v);
            }
        }
    }

    let mut unknown = Vec::new();
    let keys: Vec<String> = table.keys().cloned().collect();
    for key in keys {
        if !KNOWN_TOP_KEYS.contains(&key.as_str()) {
            table.remove(&key);
            unknown.push(key);
        }
    }

    // A layer of a scene that is like an earlier one (`like = N`) gets that layer's table before the manifest is read from the text's tables.
    backgrounds::share_tables(&mut table, raw)?;

    // An empty list is the plugin saying that it uses nothing; no key is it saying nothing (the card tells them apart).
    let declares_said = table.contains_key("capabilities");
    let json_val = serde_json::to_value(&table).map_err(|e| format!("line 1: {e}"))?;
    let mut manifest: PluginManifest = serde_json::from_value(json_val).map_err(|err| {
        let msg = err.to_string();
        let line = msg
            .split('`')
            .nth(1)
            .map(|token| line_of(raw, token))
            .unwrap_or(1);
        format!("line {line}: {msg}")
    })?;
    manifest.unknown = unknown;
    manifest.declares_said = declares_said;
    // What a plugin calls itself and says of itself is shown as it comes, so it is cut here, once, to what the window can show (b4901): the plugin is not refused for the length of a word.
    manifest.name = crate::graphemes::head(&manifest.name, MAX_NAME_LETTERS).to_string();
    manifest.description = crate::graphemes::head(&manifest.description, MAX_DESCRIPTION_LETTERS).to_string();

    validate_manifest(&manifest, raw, folder_name)?;
    // The switch that chooses a plugin that draws messages is the host's, so it is added after the manifest was checked and is never one that the plugin wrote.
    messages::with_switch(&mut manifest);
    Ok(manifest)
}

/// Validates semantic rules and caps on a parsed `PluginManifest`.
pub fn validate_manifest(manifest: &PluginManifest, raw: &str, folder_name: &str) -> Result<(), String> {
    let id = &manifest.id;
    if !is_valid_plugin_id(id) {
        let line = line_of(raw, id);
        return Err(format!(
            "line {line}: id `{id}` must match [a-z0-9][a-z0-9-]{{0,39}}"
        ));
    }
    if !folder_name.is_empty() && id != folder_name {
        let line = line_of(raw, id);
        return Err(format!(
            "line {line}: id `{id}` does not match folder name `{folder_name}`"
        ));
    }
    if manifest.name.trim().is_empty() {
        let line = line_of(raw, "name");
        return Err(format!("line {line}: name cannot be empty"));
    }
    if manifest.version.trim().is_empty() {
        let line = line_of(raw, "version");
        return Err(format!("line {line}: version cannot be empty"));
    }
    if manifest.protocol > PROTOCOL_VERSION || manifest.protocol == 0 {
        let line = line_of(raw, "protocol");
        return Err(format!(
            "line {line}: unsupported protocol {} (this Cursio supports protocol {PROTOCOL_VERSION})",
            manifest.protocol
        ));
    }
    if manifest.kind == PluginKind::Luau {
        // Code that runs in the window has no program and no build, and names the Cursio that reads it (b2707).
        luau_kind::check(manifest, raw)?;
    } else if manifest.run.is_empty() {
        // A plugin that gives scenes may have no program (b2697); any other that has none is refused as it always was.
        backgrounds::check_without_run(manifest, raw)?;
    } else if !is_safe_run_program(&manifest.run[0]) {
        let line = line_of(raw, "run");
        return Err(format!(
            "line {line}: `run` must be a non-empty argv list with no `..` path traversal"
        ));
    }
    if let Some(build) = &manifest.build
        && (build.is_empty() || build[0].trim().is_empty())
    {
        let line = line_of(raw, "build");
        return Err(format!("line {line}: `build` cannot be an empty command list"));
    }
    needs::check_declared(manifest, raw)?;
    backgrounds::check(manifest, raw)?;
    file_viewers::check(manifest, raw)?;
    messages::check(manifest, raw)?;
    sidebar_list::check(manifest, raw)?;
    board_sections::check(manifest, raw)?;
    blocks::check(manifest, raw)?;
    actions::check(manifest, raw)?;

    if manifest.commands.len() > MAX_COMMANDS {
        let line = line_of(raw, "[[commands]]");
        return Err(format!(
            "line {line}: plugin declares {} commands (at most {MAX_COMMANDS} allowed)",
            manifest.commands.len()
        ));
    }
    let mut seen_commands = HashSet::new();
    for cmd in &manifest.commands {
        if cmd.id.trim().is_empty() || cmd.title.trim().is_empty() {
            let line = line_of(raw, "[[commands]]");
            return Err(format!("line {line}: command `id` and `title` cannot be empty"));
        }
        if !seen_commands.insert(cmd.id.as_str()) {
            let line = line_of(raw, &cmd.id);
            return Err(format!("line {line}: duplicate command id `{}`", cmd.id));
        }
    }

    if manifest.rail.len() > MAX_RAIL_CHIPS {
        let line = line_of(raw, "[[rail]]");
        return Err(format!(
            "line {line}: plugin declares {} rail chips (at most {MAX_RAIL_CHIPS} allowed)",
            manifest.rail.len()
        ));
    }
    let mut seen_rail = HashSet::new();
    for chip in &manifest.rail {
        if chip.id.trim().is_empty() || chip.title.trim().is_empty() {
            let line = line_of(raw, "[[rail]]");
            return Err(format!("line {line}: rail `id` and `title` cannot be empty"));
        }
        if !seen_rail.insert(chip.id.as_str()) {
            let line = line_of(raw, &chip.id);
            return Err(format!("line {line}: duplicate rail id `{}`", chip.id));
        }
    }

    if manifest.panels.len() > MAX_PANELS {
        let line = line_of(raw, "[[panels]]");
        return Err(format!(
            "line {line}: plugin declares {} panels (at most {MAX_PANELS} allowed)",
            manifest.panels.len()
        ));
    }
    let mut seen_panels = HashSet::new();
    for panel in &manifest.panels {
        if panel.id.trim().is_empty() || panel.title.trim().is_empty() {
            let line = line_of(raw, "[[panels]]");
            return Err(format!("line {line}: panel `id` and `title` cannot be empty"));
        }
        if !seen_panels.insert(panel.id.as_str()) {
            let line = line_of(raw, &panel.id);
            return Err(format!("line {line}: duplicate panel id `{}`", panel.id));
        }
    }

    if manifest.fences.len() > MAX_FENCES {
        let line = line_of(raw, "[[fences]]");
        return Err(format!(
            "line {line}: plugin declares {} fences (at most {MAX_FENCES} allowed)",
            manifest.fences.len()
        ));
    }
    let mut seen_fences = HashSet::new();
    for fence in &manifest.fences {
        if fence.lang.trim().is_empty() {
            let line = line_of(raw, "[[fences]]");
            return Err(format!("line {line}: fence `lang` cannot be empty"));
        }
        if !seen_fences.insert(fence.lang.as_str()) {
            let line = line_of(raw, &fence.lang);
            return Err(format!("line {line}: duplicate fence lang `{}`", fence.lang));
        }
    }

    // Buttons and openers: the words of a title are what the person sees, so none may be empty; the ids are what a click runs.
    if manifest.pane_actions.len() > MAX_PANE_ACTIONS {
        let line = line_of(raw, "[[pane_actions]]");
        return Err(format!(
            "line {line}: plugin declares {} pane actions (at most {MAX_PANE_ACTIONS} allowed)",
            manifest.pane_actions.len()
        ));
    }
    let mut seen_pane_actions = HashSet::new();
    for action in &manifest.pane_actions {
        if action.id.trim().is_empty() || action.title.trim().is_empty() {
            let line = line_of(raw, "[[pane_actions]]");
            return Err(format!("line {line}: pane action `id` and `title` cannot be empty"));
        }
        if !seen_pane_actions.insert(action.id.as_str()) {
            let line = line_of(raw, &action.id);
            return Err(format!("line {line}: duplicate pane action id `{}`", action.id));
        }
    }
    if manifest.composer_actions.len() > MAX_COMPOSER_ACTIONS {
        let line = line_of(raw, "[[composer_actions]]");
        return Err(format!(
            "line {line}: plugin declares {} composer actions (at most {MAX_COMPOSER_ACTIONS} allowed)",
            manifest.composer_actions.len()
        ));
    }
    let mut seen_composer_actions = HashSet::new();
    for action in &manifest.composer_actions {
        if action.id.trim().is_empty() || action.title.trim().is_empty() {
            let line = line_of(raw, "[[composer_actions]]");
            return Err(format!("line {line}: composer action `id` and `title` cannot be empty"));
        }
        if !seen_composer_actions.insert(action.id.as_str()) {
            let line = line_of(raw, &action.id);
            return Err(format!("line {line}: duplicate composer action id `{}`", action.id));
        }
    }
    if manifest.openers.len() > MAX_OPENERS {
        let line = line_of(raw, "[[openers]]");
        return Err(format!(
            "line {line}: plugin declares {} openers (at most {MAX_OPENERS} allowed)",
            manifest.openers.len()
        ));
    }
    let mut seen_openers = HashSet::new();
    for opener in &manifest.openers {
        if opener.id.trim().is_empty() || opener.title.trim().is_empty() {
            let line = line_of(raw, "[[openers]]");
            return Err(format!("line {line}: opener `id` and `title` cannot be empty"));
        }
        if !seen_openers.insert(opener.id.as_str()) {
            let line = line_of(raw, &opener.id);
            return Err(format!("line {line}: duplicate opener id `{}`", opener.id));
        }
        if opener.glob.is_empty() || opener.glob.len() > MAX_OPENER_GLOBS {
            let line = line_of(raw, &opener.id);
            return Err(format!(
                "line {line}: opener `{}` needs 1 to {MAX_OPENER_GLOBS} globs in `glob`, like [\"*.sqlite\"]",
                opener.id
            ));
        }
        if let Some(bad) = opener.glob.iter().find(|glob| glob.trim().is_empty() || glob.len() > MAX_GLOB_BYTES || glob.chars().any(char::is_control)) {
            let line = line_of(raw, &opener.id);
            return Err(format!(
                "line {line}: opener `{}` has a glob that is empty, longer than {MAX_GLOB_BYTES} bytes or holds a control character: `{}`",
                opener.id,
                bad.escape_debug()
            ));
        }
    }

    if manifest.settings.len() > MAX_SETTINGS {
        let line = line_of(raw, "[[settings]]");
        return Err(format!(
            "line {line}: plugin declares {} settings (at most {MAX_SETTINGS} allowed)",
            manifest.settings.len()
        ));
    }
    let mut seen_settings = HashSet::new();
    for setting in &manifest.settings {
        if setting.key.trim().is_empty() || setting.title.trim().is_empty() {
            let line = line_of(raw, "[[settings]]");
            return Err(format!("line {line}: setting `key` and `title` cannot be empty"));
        }
        if !seen_settings.insert(setting.key.as_str()) {
            let line = line_of(raw, &setting.key);
            return Err(format!("line {line}: duplicate setting key `{}`", setting.key));
        }
        match setting.kind {
            SettingKind::Switch => {
                if !setting.default.is_boolean() {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` default must be a boolean", setting.key));
                }
            }
            SettingKind::Text => {
                if !setting.default.is_string() {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` default must be a string", setting.key));
                }
            }
            SettingKind::Number => {
                let Some(num) = setting.default.as_f64() else {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` default must be a number", setting.key));
                };
                if let (Some(min), Some(max)) = (setting.min, setting.max)
                    && min > max
                {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` min ({min}) exceeds max ({max})", setting.key));
                }
                if setting.min.is_some_and(|min| num < min) || setting.max.is_some_and(|max| num > max) {
                    let line = line_of(raw, &setting.key);
                    return Err(format!(
                        "line {line}: setting `{}` default ({num}) is outside [min, max]",
                        setting.key
                    ));
                }
            }
            SettingKind::Choice => {
                if setting.choices.is_empty() {
                    let line = line_of(raw, &setting.key);
                    return Err(format!(
                        "line {line}: choice setting `{}` must declare non-empty `choices`",
                        setting.key
                    ));
                }
                let Some(def) = setting.default.as_str() else {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: choice setting `{}` default must be a string", setting.key));
                };
                if !setting.choices.iter().any(|c| c == def) {
                    let line = line_of(raw, &setting.key);
                    return Err(format!(
                        "line {line}: choice setting `{}` default `{def}` is not in `choices`",
                        setting.key
                    ));
                }
            }
        }
    }

    if manifest.tools.len() > MAX_TOOLS {
        let line = line_of(raw, "[[tools]]");
        return Err(format!(
            "line {line}: plugin declares {} tools (at most {MAX_TOOLS} allowed)",
            manifest.tools.len()
        ));
    }
    let mut seen_tools = HashSet::new();
    for tool in &manifest.tools {
        if !is_valid_tool_name(&tool.name) {
            let line = line_of(raw, &tool.name);
            return Err(format!(
                "line {line}: tool name `{}` must match [a-z][a-z0-9_]{{0,39}}",
                tool.name
            ));
        }
        if crate::mcp::is_builtin_tool_name(&tool.name)
            || crate::mcp::is_builtin_tool_name(&plugin_tool_name(id, &tool.name))
        {
            let line = line_of(raw, &tool.name);
            return Err(format!(
                "line {line}: tool `{}` collides with a built-in tool",
                tool.name
            ));
        }
        if !seen_tools.insert(tool.name.as_str()) {
            let line = line_of(raw, &tool.name);
            return Err(format!("line {line}: duplicate tool name `{}`", tool.name));
        }
        if !tool.input_schema.is_object() {
            let line = line_of(raw, &tool.name);
            return Err(format!(
                "line {line}: tool `{}` input_schema must be a JSON object",
                tool.name
            ));
        }
        let schema_bytes = serde_json::to_string(&tool.input_schema)
            .map(|s| s.len())
            .unwrap_or(MAX_TOOL_SCHEMA_BYTES + 1);
        if schema_bytes > MAX_TOOL_SCHEMA_BYTES {
            let line = line_of(raw, &tool.name);
            return Err(format!(
                "line {line}: tool `{}` input_schema is {schema_bytes} bytes (at most {MAX_TOOL_SCHEMA_BYTES} bytes allowed)",
                tool.name
            ));
        }
        if tool.timeout_ms == 0 || tool.timeout_ms > MAX_TOOL_TIMEOUT_MS {
            let line = line_of(raw, &tool.name);
            return Err(format!(
                "line {line}: tool `{}` timeout_ms ({}) must be between 1 and {MAX_TOOL_TIMEOUT_MS}",
                tool.name, tool.timeout_ms
            ));
        }
    }

    if manifest.cli.len() > MAX_CLI_COMMANDS {
        let line = line_of(raw, "[[cli]]");
        return Err(format!(
            "line {line}: plugin declares {} cli commands (at most {MAX_CLI_COMMANDS} allowed)",
            manifest.cli.len()
        ));
    }
    let mut seen_cli = HashSet::new();
    for cmd in &manifest.cli {
        if !is_valid_cli_name(&cmd.name) {
            let line = line_of(raw, "[[cli]]");
            return Err(format!(
                "line {line}: cli command name `{}` must match [a-z][a-z0-9_-]{{0,39}}",
                cmd.name
            ));
        }
        if !seen_cli.insert(cmd.name.as_str()) {
            let line = line_of(raw, &cmd.name);
            return Err(format!("line {line}: duplicate cli command name `{}`", cmd.name));
        }
    }

    Ok(())
}

/// Resolves the first word of `manifest.run` in `plugin_dir` first, then in `PATH`.
pub fn resolve_run_argv(manifest: &PluginManifest, plugin_dir: &Path) -> Result<(PathBuf, Vec<String>), String> {
    resolve_run_argv_on(manifest, plugin_dir, &std::env::var_os("PATH").unwrap_or_default())
}

/// `resolve_run_argv` for the PATH that is given: the one that a bare name is looked for in.
fn resolve_run_argv_on(manifest: &PluginManifest, plugin_dir: &Path, path: &std::ffi::OsStr) -> Result<(PathBuf, Vec<String>), String> {
    let Some(first) = manifest.run.first() else {
        return Err("manifest `run` is empty".into());
    };
    if !is_safe_run_program(first) {
        return Err(format!("`run` program `{first}` is not a safe path"));
    }
    let args = manifest.run[1..].to_vec();
    // The file that the word stands for: as it is written, or with the ending that a program has on this system (`demo.exe`), which is the file
    // that an approval pins too (`run_files`).
    if let Some(file) = run_names::file_in(plugin_dir, first) {
        return Ok((file, args));
    }
    if first.contains('/') && !Path::new(first).is_absolute() {
        return Err(format!("program `{first}` was not found in {}", plugin_dir.display()));
    }
    Ok((run_names::program_on(first, path), args))
}

// ---- Discovery --------------------------------------------------------------

/// Where plugins live on disk (`~/.config/cursio/plugins` or beside `CURSIO_CONFIG`).
pub fn plugins_dir_for(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("plugins")
}

/// One plugin folder found in `~/.config/cursio/plugins/*`.
#[derive(Clone, Debug, PartialEq)]
pub struct DiscoveredPlugin {
    pub id: String,
    pub dir: PathBuf,
    pub manifest_sha256: Option<String>,
    /// One digest of the files that the manifest's `run` line names inside the folder (`run_files::pin`), and, for a Python or a Node program, of the script
    /// files that stand with them, which an approval pins beside the manifest's hash. None when the manifest is not valid, or names no file that is
    /// there: an interpreter, a program not yet built.
    /// For a plugin of kind `luau` it is the digest of every `.luau` file of the folder (`luau_files::pin`, b2707): the code is what the approval pins.
    pub run_sha256: Option<String>,
    pub manifest: Result<PluginManifest, String>,
}

impl DiscoveredPlugin {
    /// What a yes to turning this folder on approves, as one word (`listed::Look::pin`): a person who is shown the folder keeps it and gives it back with the yes (`PluginSummary::pin`, `Handle::set_enabled_reviewed`), so
    /// that the host turns on the folder that was shown and not one that was written again since. None where the manifest was not read.
    pub fn pin(&self) -> Option<String> {
        listed::Look { manifest: self.manifest_sha256.as_deref(), run: self.run_sha256.as_deref() }.pin()
    }
}

/// Scans `plugins_dir` for `*` subdirectories and reads `<dir>/plugin.toml`.
/// Any folder whose manifest is missing, unreadable, or invalid still appears with `manifest: Err(reason)`.
pub fn discover_plugins(root: &Path) -> Vec<DiscoveredPlugin> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_dir() {
                return None;
            }
            let name = entry.file_name().into_string().ok()?;
            if name.starts_with('.') {
                return None;
            }
            Some((name, path))
        })
        .collect();
    dirs.sort_by(|a, b| a.0.cmp(&b.0));

    dirs.into_iter()
        .map(|(id, dir)| discover_one(&id, &dir))
        .collect()
}

pub fn discover_one(folder_name: &str, dir: &Path) -> DiscoveredPlugin {
    discover_one_by(folder_name, dir, SystemTime::now(), run_files::Stamp::of)
}

/// `discover_one` at the moment `now` and with the stamp that a system gives a file as a function (a test says what a Windows gives). The manifest is asked of what was kept of it (`manifest_memo`) before it is
/// read: a file that was left alone and has the stamp it had is not read, digested or parsed again, and one whose stamp has moved is read and digested and parsed only when its digest is not the one that was
/// kept. What the folder holds besides the manifest (the program, the files of Luau code) is asked at every look.
fn discover_one_by(folder_name: &str, dir: &Path, now: SystemTime, stamp_of: fn(&std::fs::Metadata) -> run_files::Stamp) -> DiscoveredPlugin {
    let manifest_path = dir.join("plugin.toml");
    let meta = match std::fs::metadata(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            manifest_memo::forget(&manifest_path);
            return DiscoveredPlugin {
                id: folder_name.to_string(),
                dir: dir.to_path_buf(),
                manifest_sha256: None,
                run_sha256: None,
                manifest: Err(format!("line 1: cannot read plugin.toml ({})", crate::io_words::why(&e))),
            };
        }
    };
    // Only a file is read. A device has no size that the cap below could stop (`/dev/zero` says it has none) and is read for as long as it gives, which may be for ever, and a pipe is waited for.
    if !meta.is_file() {
        manifest_memo::forget(&manifest_path);
        return DiscoveredPlugin {
            id: folder_name.to_string(),
            dir: dir.to_path_buf(),
            manifest_sha256: None,
            run_sha256: None,
            manifest: Err("line 1: cannot read plugin.toml (it is not a file)".to_string()),
        };
    }
    if meta.len() > MAX_MANIFEST_BYTES as u64 {
        manifest_memo::forget(&manifest_path);
        return DiscoveredPlugin {
            id: folder_name.to_string(),
            dir: dir.to_path_buf(),
            manifest_sha256: None,
            run_sha256: None,
            manifest: Err(format!(
                "line 1: plugin.toml is {} bytes (at most {MAX_MANIFEST_BYTES} bytes allowed)",
                meta.len()
            )),
        };
    }
    // The stamp is taken before the file is read, so that a write that comes between the two shows at the next look as a stamp that has moved.
    let stamp = stamp_of(&meta);
    let standing = match manifest_memo::standing(&manifest_path, folder_name, &stamp) {
        Some(standing) => standing,
        None => {
            let bytes = match manifest_memo::read(&manifest_path) {
                Ok(b) => b,
                Err(e) => {
                    manifest_memo::forget(&manifest_path);
                    return DiscoveredPlugin {
                        id: folder_name.to_string(),
                        dir: dir.to_path_buf(),
                        manifest_sha256: None,
                        run_sha256: None,
                        manifest: Err(format!("line 1: cannot read plugin.toml ({})", crate::io_words::why(&e))),
                    };
                }
            };
            let sha = crate::sha256::hex(&bytes);
            let raw = match String::from_utf8(bytes) {
                Ok(s) => s,
                Err(_) => {
                    manifest_memo::forget(&manifest_path);
                    return DiscoveredPlugin {
                        id: folder_name.to_string(),
                        dir: dir.to_path_buf(),
                        manifest_sha256: Some(sha),
                        run_sha256: None,
                        manifest: Err("line 1: plugin.toml is not valid UTF-8".to_string()),
                    };
                }
            };
            let parsed = manifest_memo::parsed_before(&manifest_path, folder_name, &sha).unwrap_or_else(|| Arc::new(manifest_memo::parse(&raw, folder_name)));
            let standing = manifest_memo::Standing { sha, raw: raw.into(), parsed };
            manifest_memo::keep(&manifest_path, folder_name, &stamp, now, &standing);
            standing
        }
    };
    let raw: &str = &standing.raw;
    let sha = standing.sha.clone();
    let mut parsed = (*standing.parsed).clone();
    // What an approval pins beside the manifest: the program that `run` names, or, for Luau code, every `.luau` file of the folder. A Luau plugin whose folder cannot be one (no `init.luau`, too many
    // files) is invalid in the words that say so.
    let run_sha256 = if parsed.as_ref().is_ok_and(PluginManifest::is_luau) {
        match luau_kind::pin_of_folder(raw, dir) {
            Ok(digest) => Some(digest),
            Err(why) => {
                parsed = Err(why);
                None
            }
        }
    } else {
        // A script program whose folder holds more script files than a program is cannot be pinned whole, so it is invalid in the words that say so, as a Luau folder is.
        match parsed.as_ref().ok().map(|manifest| run_files::pin(&manifest.run, dir)) {
            Some(Ok(digest)) => digest,
            Some(Err(why)) => {
                parsed = Err(why);
                None
            }
            None => None,
        }
    };
    DiscoveredPlugin {
        id: folder_name.to_string(),
        dir: dir.to_path_buf(),
        manifest_sha256: Some(sha),
        run_sha256,
        manifest: parsed,
    }
}

// ---- Scrubbed environment ---------------------------------------------------

/// Returns true if an environment variable name matches a sensitive credential pattern.
pub fn is_secret_env_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.ends_with("_API_KEY")
        || upper.ends_with("_TOKEN")
        || upper.ends_with("_SECRET")
        || upper.starts_with("ANTHROPIC_")
        || upper.starts_with("OPENAI_")
        || upper.starts_with("CURSOR_")
        || upper.starts_with("CLAUDE_")
}

/// The names of a Windows process that the system's own programs ask for, and that say nothing of a person: where the system is (`SystemRoot`,
/// `SystemDrive`, `windir`: a program that is started without `SystemRoot` cannot open a socket, os error 10106, for its network library cannot
/// find its own files), what runs a script (`ComSpec`, `PATHEXT`) and where a temporary file goes (`TEMP`, `TMP`: without them a program takes
/// `C:\windows\`). A Unix has none of them. A build is started with them too: its environment is made from this one (`plugin_build::build_env`).
pub const SYSTEM_ENV_VARS: [&str; 7] = ["SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT", "TEMP", "TMP"];

/// Builds the scrubbed environment map for a plugin child process.
///
/// Only the allow-list (`HOME`, `USER`, `LOGNAME`, `LANG`, on Windows the names of `SYSTEM_ENV_VARS`, `PATH` with, on a Unix,
/// `/opt/homebrew/bin:/usr/local/bin` added, `TERM=dumb`, `NO_COLOR=1`, `CURSIO_SOCK`, `CURSIO_PLUGIN=<id>`) and the exact variable names
/// listed by the user in `[plugin.<id>] env = [...]` are included. `CURSIO_PANE` is never passed even if listed.
pub fn build_plugin_env(
    plugin_id: &str,
    sock_path: &Path,
    granted_env: &[String],
    lookup: impl Fn(&str) -> Option<String>,
) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    for key in ["HOME", "USER", "LOGNAME", "LANG"] {
        if let Some(val) = lookup(key) {
            env.insert(key.to_string(), val);
        }
    }
    // The names that Windows' own programs cannot start without: only where they are the system's.
    if cfg!(windows) {
        for key in SYSTEM_ENV_VARS {
            if let Some(val) = lookup(key) {
                env.insert(key.to_string(), val);
            }
        }
    }

    let base_path = lookup("PATH").unwrap_or_else(|| "/usr/bin:/bin:/usr/sbin:/sbin".to_string());
    let mut path_parts: Vec<String> = crate::agents::path_dirs(std::ffi::OsStr::new(&base_path)).iter().map(|dir| dir.to_string_lossy().into_owned()).collect();
    // The two places of a Mac's package manager and of a Unix's own programs are places of those systems. Windows reads a name that begins with a slash
    // as a folder of the current drive (`C:\opt\homebrew\bin`), which no one made and any account may.
    if !cfg!(windows) {
        for extra in ["/opt/homebrew/bin", "/usr/local/bin"] {
            if !path_parts.iter().any(|part| part == extra) {
                path_parts.push(extra.to_string());
            }
        }
    }
    env.insert("PATH".to_string(), path_parts.join(&crate::os_exec::path_separator().to_string()));
    env.insert("TERM".to_string(), "dumb".to_string());
    env.insert("NO_COLOR".to_string(), "1".to_string());
    env.insert("CURSIO_SOCK".to_string(), sock_path.to_string_lossy().into_owned());
    env.insert("CURSIO_PLUGIN".to_string(), plugin_id.to_string());

    for raw_name in granted_env {
        let name = raw_name.trim();
        if name.is_empty() || name == "CURSIO_PANE" || name == "CURSIO_PLUGIN" || name == "CURSIO_SOCK" {
            continue;
        }
        if let Some(val) = lookup(name) {
            env.insert(name.to_string(), val);
        }
    }
    env
}

/// Builds the scrubbed environment from the current process's environment variables.
pub fn build_plugin_env_from_process(
    plugin_id: &str,
    sock_path: &Path,
    granted_env: &[String],
) -> BTreeMap<String, String> {
    build_plugin_env(plugin_id, sock_path, granted_env, |k| std::env::var(k).ok())
}

// ---- Approvals (`<data_dir>/plugins/approved.json`) -------------------------

/// Record of a user's approval of a plugin: the hash of its `plugin.toml` and, beside it, the digest of the files that the manifest's `run`
/// line names inside its folder (fix108 `o2`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRecord {
    pub sha256: String,
    /// `DiscoveredPlugin::run_sha256` as it was at the first look after the approval (`ApprovalStore::look_at_files`), and None until
    /// then. An approval written before the files were pinned has the manifest's hash only, and one given before the program was built
    /// has no file to hash yet: the first look takes the files as they are (trust on first use), so neither is asked for again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_sha256: Option<String>,
    pub approved_at: u64,
    pub via: String,
}

/// On-disk table of approved plugins (`<data_dir>/plugins/approved.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalStore {
    #[serde(default)]
    pub plugins: BTreeMap<String, ApprovalRecord>,
    /// What the app vouches for: a record for each plugin of Luau code that comes with it (`plugin_included`), made from the folder when the table is read and never written to the file.
    #[serde(skip)]
    pub included: BTreeMap<String, ApprovalRecord>,
}

impl ApprovalStore {
    pub fn path(data_dir: &Path) -> PathBuf {
        data_dir.join("plugins").join("approved.json")
    }

    pub fn load(data_dir: &Path) -> Self {
        let path = Self::path(data_dir);
        let Ok(bytes) = std::fs::read(&path) else {
            return ApprovalStore::default().with_included(crate::plugin_included::dir().as_deref());
        };
        serde_json::from_slice::<ApprovalStore>(&bytes).unwrap_or_default().with_included(crate::plugin_included::dir().as_deref())
    }

    /// The table with the app's records made from `root`, the folder of the plugins that come with it (none where there is none).
    pub fn with_included(self, root: Option<&Path>) -> Self {
        ApprovalStore { included: root.map(crate::plugin_included::records).unwrap_or_default(), ..self }
    }

    pub fn save(&self, data_dir: &Path) -> std::io::Result<()> {
        let path = Self::path(data_dir);
        let bytes = serde_json::to_vec_pretty(self).unwrap_or_default();
        crate::atomic_file::keep_what_cannot_be_read::<ApprovalStore>(&path);
        crate::scrollsave::write_atomic_file(&path, &bytes, 0o600)
    }

    /// Whether the person approved this plugin as it stands: the hash of `plugin.toml` is the one on record and, once the record has a
    /// digest of the files too, so is theirs (a program that was written again, or taken away, is a change as an edited manifest is). A plugin
    /// that comes with the app is as approved as the app's own record of it says (`included`), which is the same test of the same two hashes.
    pub fn is_approved(&self, id: &str, sha256: Option<&str>, run_sha256: Option<&str>) -> bool {
        let Some(sha) = sha256 else {
            return false;
        };
        let pins = |rec: &ApprovalRecord| rec.sha256 == sha && rec.run_sha256.as_deref().is_none_or(|kept| Some(kept) == run_sha256);
        self.plugins.get(id).is_some_and(pins) || self.included.get(id).is_some_and(pins)
    }

    /// Puts the record of `id` back as it was before an approval wrote it (`None`: there was none).
    pub fn put_back(&mut self, id: &str, before: Option<ApprovalRecord>) {
        match before {
            Some(record) => {
                self.plugins.insert(id.to_string(), record);
            }
            None => {
                self.plugins.remove(id);
            }
        }
    }

    /// Records an approval of the manifest whose hash is `sha256`. The files that it names to run are not on it yet: `look_at_files` puts
    /// their digest there, at once when the program is there to be looked at (the person's own turning on) or at the first look after.
    pub fn approve(&mut self, id: &str, sha256: &str, via: &str, now_secs: u64) {
        self.plugins.insert(
            id.to_string(),
            ApprovalRecord {
                sha256: sha256.to_string(),
                run_sha256: None,
                approved_at: now_secs,
                via: via.to_string(),
            },
        );
    }

    /// The first look at the files of an approved plugin: when the record is of this very `plugin.toml` and has no digest of the files
    /// yet, the files as they are now are what it pins from here on (trust on first use). Nothing is written when the program is not
    /// there to be looked at, or when there is a digest already. Says whether the record was written, so that the caller saves the table.
    pub fn look_at_files(&mut self, id: &str, sha256: Option<&str>, run_sha256: Option<&str>) -> bool {
        let (Some(sha), Some(run)) = (sha256, run_sha256) else {
            return false;
        };
        match self.plugins.get_mut(id) {
            Some(record) if record.sha256 == sha && record.run_sha256.is_none() => {
                record.run_sha256 = Some(run.to_string());
                true
            }
            _ => false,
        }
    }
}

// ---- Per-plugin KV store & rolling log (`<data_dir>/plugins/<id>/`) ---------

pub fn plugin_data_dir(data_dir: &Path, id: &str) -> PathBuf {
    data_dir.join("plugins").join(id)
}

pub fn plugin_log_path(data_dir: &Path, id: &str) -> PathBuf {
    plugin_data_dir(data_dir, id).join("log.txt")
}

pub fn plugin_kv_path(data_dir: &Path, id: &str) -> PathBuf {
    plugin_data_dir(data_dir, id).join("kv.json")
}

/// One writer of a log at a time: the writer that must cut the log reads the file, adds its line and writes the whole of it again, so two that did it together would each leave the file without the other's line.
static LOG_LINES: Mutex<()> = Mutex::new(());

/// Appends a line to `<data_dir>/plugins/<id>/log.txt`, keeping the file at or below `MAX_LOG_BYTES` (256 KiB): over it, the end stays (`log_tail`). A line is written for each one that a
/// plugin prints on its error output, each one that the host has to say (on the supervisor's thread, which serves every plugin) and each message of a plugin that the window dropped (on the
/// window's own thread), so the write does not wait for the disk: what a power cut may take of the last lines of a log is not worth a wait at each of them. A line that fits is added at the end of the
/// file (`append_within_bound`); the one that would take the log over its bound makes the file again whole (`atomic_file::write_quick`).
pub fn append_plugin_log(data_dir: &Path, id: &str, line: &str) {
    let path = plugin_log_path(data_dir, id);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _one_at_a_time = LOG_LINES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let line = line.trim_end_matches('\n').as_bytes();
    // The usual line is added at the end of the file with no read of it: a plugin that logs a thousand lines a second read and wrote its 256 KiB a thousand times a second (b4915).
    if append_within_bound(&path, line) {
        return;
    }
    let mut existing = std::fs::read(&path).unwrap_or_default();
    if !existing.is_empty() && !existing.ends_with(b"\n") {
        existing.push(b'\n');
    }
    existing.extend_from_slice(line);
    existing.push(b'\n');
    if existing.len() > MAX_LOG_BYTES {
        existing = log_tail(existing, MAX_LOG_BYTES * 3 / 4);
    }
    let _ = crate::atomic_file::write_quick(&path, &existing, crate::atomic_file::PRIVATE);
}

/// Adds `line` and its end to the log that is there, with no read of what it holds but its last byte, when the log stays within `MAX_LOG_BYTES` with it; says whether it did. A log that is not
/// there, an empty one, one that the line would take over the bound and one that cannot be opened are the whole-file path's: it makes the file for the person alone, cuts the end that stays, and
/// says nothing of a disk that refuses.
fn append_within_bound(path: &Path, line: &[u8]) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(size) = std::fs::metadata(path).map(|meta| if meta.is_file() { meta.len() } else { 0 }) else { return false };
    // The line, its end, and the end of the line before when that had none.
    if size == 0 || size.saturating_add(line.len() as u64 + 2) > MAX_LOG_BYTES as u64 {
        return false;
    }
    let Ok(mut file) = std::fs::OpenOptions::new().read(true).append(true).open(path) else { return false };
    let mut last = [0u8; 1];
    if file.seek(SeekFrom::End(-1)).and_then(|_| file.read_exact(&mut last)).is_err() {
        return false;
    }
    let mut added = Vec::with_capacity(line.len() + 2);
    if last[0] != b'\n' {
        added.push(b'\n');
    }
    added.extend_from_slice(line);
    added.push(b'\n');
    // The file is open to be added to, so the write goes to its end whatever the seek above left; one write, so that a line is whole in the file or not in it at all.
    file.write_all(&added).is_ok()
}

/// The end of a log that is not more than `keep` bytes, which the log is longer than: from the start of the first line that begins in what can be kept,
/// counting the line end that closes the log as no start (the newest line is kept, whole or not); where no line begins there (one line is longer than what
/// stays) from the first whole letter that does, so that the log is text still (a cut at a byte inside a letter left no text, and a log that stayed empty
/// kept nothing of the line that was longer than the bound).
fn log_tail(log: Vec<u8>, keep: usize) -> Vec<u8> {
    let from = log.len() - keep;
    if let Some(at) = log[from..log.len() - 1].iter().position(|&byte| byte == b'\n') {
        return log[from + at + 1..].to_vec();
    }
    let text = String::from_utf8_lossy(&log);
    let mut at = text.len().saturating_sub(keep);
    // A cluster that goes on for longer than a kilobyte is no letter that a person reads: it is cut where a char begins.
    let most = (at + 1024).min(text.len());
    while at < most && !crate::graphemes::is_edge(&text, at) {
        at += 1;
    }
    while !text.is_char_boundary(at) {
        at += 1;
    }
    text.as_bytes()[at..].to_vec()
}

/// Reads the last `max_lines` lines from `<data_dir>/plugins/<id>/log.txt`, as the text that the file can be: a byte that is no letter (a program that writes in
/// the code page of its console) is the mark of one, and the rest of the log is read.
pub fn read_plugin_log(data_dir: &Path, id: &str, max_lines: usize) -> String {
    let path = plugin_log_path(data_dir, id);
    let Ok(bytes) = std::fs::read(&path) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    if max_lines == 0 {
        return text.into_owned();
    }
    let lines: Vec<&str> = text.lines().collect();
    let skip = lines.len().saturating_sub(max_lines);
    let mut out = lines[skip..].join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Loads `<data_dir>/plugins/<id>/kv.json`.
pub fn load_plugin_kv(data_dir: &Path, id: &str) -> BTreeMap<String, Value> {
    let path = plugin_kv_path(data_dir, id);
    let Ok(bytes) = std::fs::read(&path) else {
        return BTreeMap::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Saves `<data_dir>/plugins/<id>/kv.json`, enforcing the 1 MiB (`MAX_KV_BYTES`) cap.
pub fn save_plugin_kv(data_dir: &Path, id: &str, kv: &BTreeMap<String, Value>) -> Result<(), (String, String)> {
    let bytes = serde_json::to_vec(kv).map_err(|e| (ERR_BAD_PARAMS.to_string(), e.to_string()))?;
    if bytes.len() > MAX_KV_BYTES {
        return Err((
            ERR_CAP_REACHED.to_string(),
            format!("kv.json size ({} bytes) exceeds 1 MiB cap ({MAX_KV_BYTES} bytes)", bytes.len()),
        ));
    }
    let path = plugin_kv_path(data_dir, id);
    // A table that cannot be read is read as an empty one, and this save would take it away with whatever it held: it is kept first.
    crate::atomic_file::keep_what_cannot_be_read::<BTreeMap<String, Value>>(&path);
    crate::scrollsave::write_atomic_file(&path, &bytes, 0o600)
        .map_err(|e| (ERR_REFUSED.to_string(), format!("failed to write kv.json: {}", crate::io_words::why(&e))))
}

// ---- Pure Engine & Host trait -----------------------------------------------

/// Per-plugin configuration from `[plugin.<id>]` in `config.toml`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginUserConfig {
    pub env: Vec<String>,
    pub settings: BTreeMap<String, Value>,
    pub watch: bool,
}

/// Actions the pure `Engine` instructs the `Host` to perform.
#[derive(Clone, Debug, PartialEq)]
pub enum EngineEffect {
    /// Start a plugin process and assign `run_id`.
    Spawn {
        id: String,
        run_id: u64,
        dir: PathBuf,
        program: PathBuf,
        args: Vec<String>,
        env: Vec<String>,
    },
    /// Send a JSON line to the plugin's `stdin`.
    SendLine {
        id: String,
        run_id: u64,
        line: String,
    },
    /// Kill a plugin's process group (`SIGTERM`, then `SIGKILL` after `kill_grace`).
    Kill {
        id: String,
        run_id: u64,
        pid: Option<u32>,
    },
    /// Append a diagnostic or log line to `<data_dir>/plugins/<id>/log.txt`.
    Log {
        id: String,
        line: String,
    },
    /// Broadcast updated `Reply::Plugins` to connected windows.
    BroadcastPlugins,
    /// Broadcast a `Reply::PluginToast` to connected windows.
    BroadcastToast {
        plugin: String,
        level: String,
        title: String,
        sub: Option<String>,
        action: Option<crate::plugin_proto::ToastAction>,
    },
    /// Deliver the result of a `PluginRunCommand` request.
    CommandDone {
        req_token: u64,
        result: Result<CommandResult, String>,
    },
    /// Build a plugin once when enabled with a missing binary, then start it if the build succeeds.
    BuildAndStart {
        id: String,
        dir: PathBuf,
        build_argv: Option<Vec<String>>,
        run_argv: Vec<String>,
    },
    /// Deliver the result of a `tool` request.
    ToolDone {
        req_token: u64,
        result: Result<ToolCallResult, String>,
    },
    /// Deliver the result of a `cli` request.
    CliDone {
        req_token: u64,
        result: Result<CliCallResult, String>,
    },
    /// Tell every window what a plugin's panel now holds (`Reply::PluginSurface`); the server keeps it for a window that joins later.
    PanelNews {
        plugin: String,
        panel: String,
        news: tsp::Native,
    },
    /// A plugin's panel is gone: every window drops its document.
    PanelClosed {
        plugin: String,
        panel: String,
    },
    /// The answer to a fence that a window asked about (`token` is what the window's request was given).
    FenceDone {
        token: u64,
        result: Result<tsp::Native, String>,
    },
    /// The answer to an `open` that a window asked for (`token` is what the window's request was given): the document that the
    /// plugin drew of the file, or why there is none.
    OpenDone {
        token: u64,
        result: Result<tsp::Native, String>,
    },
    /// A plugin put words on the composer line of the chat in a pane (`ui.compose.insert`): every window is told, and the one that
    /// has that chat takes them, after what the person wrote and unsent.
    ComposeInsert {
        plugin: String,
        pane: u32,
        text: String,
    },
    /// The plugins that check turns have been asked about a turn that ended (`Engine::check_turn`), and this is what they come to: the strictest
    /// answer, or a pass where nobody was asked, nobody answered in time, or all of them failed. `token` is what the server gave the ask.
    TurnChecked {
        token: u64,
        outcome: crate::turn_check::Outcome,
    },
    /// A plugin filled a place of the window, or took what it put there away (`chip` of none): every window is told (`Reply::PluginPlace`), and the server keeps the
    /// chip for a window that joins later.
    PlaceSet {
        plugin: String,
        place: String,
        chip: Option<PlaceChip>,
    },
    /// A plugin asks a person (`ui.input`, `ui.pick`): the backend asks the windows that can draw a question, and says at once, when there is no one, why (`HostBackend::prompt_open`).
    /// The answer comes back as `ControlMsg::PromptAnswered`.
    PromptOpen {
        plugin: String,
        number: u64,
        spec: crate::plugin_proto::prompt::PromptSpec,
    },
    /// Question `number` is over without an answer from a window (it timed out, its plugin stopped): the windows that show it close it.
    PromptClose {
        number: u64,
    },
}

/// How long the host waits for a plugin to draw a fence.
pub const FENCE_WAIT: Duration = Duration::from_secs(1);
/// How long the host waits for a plugin to open a file (`open`): the window gives up at the same time.
pub const OPEN_WAIT: Duration = Duration::from_secs(2);
/// How seldom the window is told, by a toast, that a panel's document was not taken.
const PANEL_TOAST_EVERY: Duration = Duration::from_secs(5);
/// How many panes the times of a plugin's last `agent_state` are kept for before the ones that no longer matter are let go (`PluginSlot::note_agent_state_sent`).
const MOST_SENT_TIMES: usize = 64;

/// What the host keeps of one panel's turn to speak: when the windows were last told of it, the newest document that waits for its
/// turn (checked when it is sent), and when an error toast was last shown for it.
#[derive(Clone, Debug, Default)]
pub struct PanelFlow {
    pub last_sent: Option<Instant>,
    pub held: Option<Value>,
    /// Whether the windows hold a document of this panel (so that closing it is worth saying).
    pub shown: bool,
    pub last_toast: Option<Instant>,
}

/// How seldom the windows are told of a place: at most once in this long for each place of each plugin (ten sets a second), and the newest set waits for its turn.
pub const PLACE_HOLD: Duration = Duration::from_millis(100);

/// What the host keeps of one place's turn to speak (`PanelFlow` for a chip): when the windows were last told of it, the newest set that waits for its turn (the inner
/// `None` is `data` of null, the chip taken away), whether the windows hold a chip of this place, and when an error toast was last shown for it.
#[derive(Clone, Debug, Default)]
pub struct PlaceFlow {
    pub last_sent: Option<Instant>,
    pub held: Option<Option<PlaceSpec>>,
    pub shown: bool,
    pub last_toast: Option<Instant>,
}

/// How many closed panes a plugin's slot remembers by number (`PluginSlot::closed_panes`): a few hundred 4-byte numbers, and far more panes than a plugin closes
/// again in the moments after they went (a person who closed a pane first, a close that is tried again after a time-out).
const MOST_CLOSED_PANES: usize = 256;

/// Runtime slot for one discovered plugin inside `Engine`.
#[derive(Clone, Debug)]
pub struct PluginSlot {
    pub id: String,
    pub dir: PathBuf,
    pub manifest_sha256: Option<String>,
    /// The digest of the files that its `run` names as the last look found them (`DiscoveredPlugin::run_sha256`): with the manifest's, what a window was told of this plugin (`listed`).
    pub run_sha256: Option<String>,
    pub manifest: Result<PluginManifest, String>,
    pub enabled: bool,
    pub approved: bool,
    pub user_config: PluginUserConfig,
    pub status: PluginStatus,
    pub run_id: Option<u64>,
    pub pid: Option<u32>,
    pub next_rpc_id: u64,
    pub init_deadline: Option<Instant>,
    /// `rpc_id -> (req_token, command_id, deadline)`
    pub pending_commands: BTreeMap<u64, (u64, String, Instant)>,
    pub bad_json_streak: u32,
    pub failure_times: Vec<Instant>,
    pub restart_at: Option<Instant>,
    pub runtime_commands: Vec<PluginCommandSpec>,
    pub rail_chips: Vec<RailChip>,
    pub runtime_panels: Vec<PluginPanelSpec>,
    pub panel_states: BTreeMap<String, PluginPanelState>,
    pub subscribed_events: Vec<String>,
    pub event_sent_times: VecDeque<Instant>,
    pub last_agent_state_sent: BTreeMap<u32, Instant>,
    pub coalesced_agent_state: BTreeMap<u32, (Instant, PluginEvent)>,
    pub spawn_times: VecDeque<Instant>,
    /// The panes this plugin started that are open, so that `panes.close` may close them and what they started. A pane that is closed is let go
    /// (`Engine::forget_pane`): the list kept every pane that a plugin ever started for as long as the server ran (`b1614`).
    pub owned_panes: HashSet<u32>,
    /// The newest `MOST_CLOSED_PANES` panes of this plugin that were closed, oldest first: a second `panes.close` of one of them is answered as it
    /// always was, with nothing closed, and not refused as if the pane were another plugin's.
    pub closed_panes: VecDeque<u32>,
    pub last_build: Option<BuildStatus>,
    pub kv: BTreeMap<String, Value>,
    /// `rpc_id -> (req_token, tool_name, deadline)`
    pub pending_tools: BTreeMap<u64, (u64, String, Instant)>,
    /// `rpc_id -> (req_token, cli_name, deadline)`
    pub pending_cli: BTreeMap<u64, (u64, String, Instant)>,
    pub tool_timeout_streak: u32,
    pub clashing_tools: HashSet<String>,
    /// The turn of each panel that has spoken (`ui.panel.set`).
    pub panels: BTreeMap<String, PanelFlow>,
    /// `rpc_id -> (token, deadline)` of the `fence` requests that wait for this plugin's answer.
    pub fences: BTreeMap<u64, (u64, Instant)>,
    pub source_info: Option<PluginSource>,
    pub update_watch: Option<UpdateWatch>,
    /// `rpc_id -> (token, deadline)` of the `open` requests that wait for this plugin's answer.
    pub opens: BTreeMap<u64, (u64, Instant)>,
    /// `rpc_id ->` the `turn.check` requests that wait for this plugin's answer (`turn_asks`).
    pub turn_checks: BTreeMap<u64, turn_asks::TurnWait>,
    /// How many turn ends of each pane this plugin held in a row: it is not asked for the fourth (`turn_check::Strikes`).
    pub strikes: crate::turn_check::Strikes,
    /// The turn of each place that this plugin has filled (`ui.place.set`).
    pub places: BTreeMap<String, PlaceFlow>,
    /// Whether the log of this plugin has been told that it may not fill places (`places::Denied`): once, however many times it asks.
    pub place_denial_logged: bool,
    /// Where the pictures that this plugin sends are kept, when that is not `picture::kept_dir()`: a check of a folder keeps them in a folder of its own and takes it away
    /// (`plugin_check`), so that a check changes nothing of what the person has.
    pub kept: Option<PathBuf>,
    /// The question that this plugin asked a person (`ui.input`, `ui.pick`) and that no one has answered; at most one in the whole host (`prompts`).
    pub prompt: Option<prompts::OpenPrompt>,
}

/// Active 20-second post-update health watch on a restarted plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateWatch {
    pub target_rev: String,
    pub started_at: Instant,
    pub deadline: Instant,
    pub init_answered: bool,
}

impl PluginSlot {
    /// Notes that the plugin was sent the state of `pane` at `now`. The time only matters for the `window` after it (a state of the same pane that comes inside it
    /// waits for its end, `Engine::notify_event`), but a pane that was closed never took its time away, so a plugin that ran for weeks held one for every pane
    /// that had ever been told of. Once there are `MOST_SENT_TIMES`, the times that are older than the window go.
    fn note_agent_state_sent(&mut self, pane: u32, now: Instant, window: Duration) {
        if self.last_agent_state_sent.len() >= MOST_SENT_TIMES {
            self.last_agent_state_sent.retain(|_, sent| now.saturating_duration_since(*sent) < window);
        }
        self.last_agent_state_sent.insert(pane, now);
    }

    fn new(disc: DiscoveredPlugin) -> Self {
        let status = match &disc.manifest {
            Ok(_) => PluginStatus::Off,
            Err(reason) => PluginStatus::Invalid(reason.clone()),
        };
        PluginSlot {
            id: disc.id,
            dir: disc.dir,
            manifest_sha256: disc.manifest_sha256,
            run_sha256: disc.run_sha256.clone(),
            manifest: disc.manifest,
            enabled: false,
            approved: false,
            user_config: PluginUserConfig::default(),
            status,
            run_id: None,
            pid: None,
            next_rpc_id: 2,
            init_deadline: None,
            pending_commands: BTreeMap::new(),
            bad_json_streak: 0,
            failure_times: Vec::new(),
            restart_at: None,
            runtime_commands: Vec::new(),
            rail_chips: Vec::new(),
            runtime_panels: Vec::new(),
            panel_states: BTreeMap::new(),
            subscribed_events: Vec::new(),
            event_sent_times: VecDeque::new(),
            last_agent_state_sent: BTreeMap::new(),
            coalesced_agent_state: BTreeMap::new(),
            spawn_times: VecDeque::new(),
            owned_panes: HashSet::new(),
            closed_panes: VecDeque::new(),
            last_build: None,
            kv: BTreeMap::new(),
            pending_tools: BTreeMap::new(),
            pending_cli: BTreeMap::new(),
            tool_timeout_streak: 0,
            clashing_tools: HashSet::new(),
            panels: BTreeMap::new(),
            fences: BTreeMap::new(),
            source_info: None,
            update_watch: None,
            opens: BTreeMap::new(),
            turn_checks: BTreeMap::new(),
            strikes: crate::turn_check::Strikes::default(),
            places: BTreeMap::new(),
            place_denial_logged: false,
            kept: None,
            prompt: None,
        }
    }

    /// The panels this plugin has: those it named in `init`, else those of its manifest.
    fn declared_panels(&self) -> &[PluginPanelSpec] {
        if !self.runtime_panels.is_empty() {
            return &self.runtime_panels;
        }
        self.manifest.as_ref().map(|manifest| manifest.panels.as_slice()).unwrap_or(&[])
    }

    /// Where the pictures that this plugin sends are kept: the folder of Cursio's data, unless a check gave it a folder of its own (`kept`).
    fn kept_dir(&self) -> PathBuf {
        self.kept.clone().unwrap_or_else(picture::kept_dir)
    }

    /// What the person sees this plugin called: its name, else its folder's.
    fn shown_name(&self) -> String {
        self.manifest.as_ref().ok().map(|manifest| manifest.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| self.id.clone())
    }

    /// A plugin's new document for a panel (`ui.panel.set`). The first one, and any that comes after a quiet tenth of a second, is
    /// checked and sent at once, and what is wrong with it is the plugin's answer; one that comes sooner is held for its turn (the
    /// newest wins), checked when it is sent, and a document that is then not taken is only told by a toast.
    fn set_panel(&mut self, panel: &str, doc: &Value, now: Instant, effects: &mut Vec<EngineEffect>) -> Result<(), (String, String)> {
        if !self.declared_panels().iter().any(|spec| spec.id == panel) {
            return Err((ERR_BAD_PARAMS.to_string(), format!("`{panel}` is not a panel of this plugin: declare it in `[[panels]]`")));
        }
        let flow = self.panels.entry(panel.to_string()).or_default();
        if flow.last_sent.is_some_and(|at| now.saturating_duration_since(at) < tsp::panel::PANEL_HOLD) {
            flow.held = Some(doc.clone());
            return Ok(());
        }
        flow.held = None;
        self.push_panel(panel, doc, now, effects)
    }

    /// Checks a document and, when it is good, tells the windows. A document that is not taken leaves the last good one, takes its
    /// turn all the same (so that a plugin that sends nothing else stays within ten a second), and shows a toast at most once in
    /// five seconds.
    fn push_panel(&mut self, panel: &str, doc: &Value, now: Instant, effects: &mut Vec<EngineEffect>) -> Result<(), (String, String)> {
        let (plugin, name, kept) = (self.id.clone(), self.shown_name(), self.kept_dir());
        let flow = self.panels.entry(panel.to_string()).or_default();
        flow.last_sent = Some(now);
        match tsp::panel::news_with_pictures(doc, &self.dir, &kept) {
            Ok(news) => {
                flow.shown = true;
                effects.push(EngineEffect::PanelNews { plugin, panel: panel.to_string(), news });
                Ok(())
            }
            Err(refused) => {
                let code = if matches!(refused, tsp::panel::Refused::Budget(_)) { ERR_CAP_REACHED } else { ERR_BAD_PARAMS };
                let why = refused.message().to_string();
                effects.push(EngineEffect::Log { id: plugin.clone(), line: format!("[host] panel `{panel}` not shown: {why}") });
                if flow.last_toast.is_none_or(|at| now.saturating_duration_since(at) >= PANEL_TOAST_EVERY) {
                    flow.last_toast = Some(now);
                    effects.push(EngineEffect::BroadcastToast {
                        plugin,
                        level: Tone::Bad.word().to_string(),
                        title: format!("{name}: a panel was not shown"),
                        sub: Some(why.clone()),
                        action: None,
                    });
                }
                Err((code.to_string(), why))
            }
        }
    }

    /// The plugin takes a panel's document away (`ui.panel.close`), or the plugin is gone.
    fn close_panel(&mut self, panel: &str, effects: &mut Vec<EngineEffect>) {
        if self.panels.remove(panel).is_some_and(|flow| flow.shown) {
            effects.push(EngineEffect::PanelClosed { plugin: self.id.clone(), panel: panel.to_string() });
        }
    }

    /// A plugin fills a place of the window, or takes what it put there away (`ui.place.set`). The first set, and any that comes after a quiet tenth of a second, is read and sent at
    /// once, and what is wrong with it is the plugin's answer; one that comes sooner is held for its turn (the newest wins), read when it is sent, and a chip that is then not taken is
    /// only told by a toast. A plugin that did not declare `places` is refused every set, taking a chip away too, with `permission_denied` and the words that say what to write
    /// (`places::check_call`: it is asked first, so that the answer is the same whatever place is named); a place that a call does not fill (`places::TABLE`) is refused at once, and so
    /// is data that the place cannot show (`Place::fit`: a key it does not draw, or too little of what it needs), which is the plugin's answer and is never held.
    fn set_place(&mut self, place: &str, data: Option<&PlaceSpec>, now: Instant, effects: &mut Vec<EngineEffect>) -> Result<(), (String, String)> {
        if let Err(denied) = places::check_call(self.manifest.as_ref().ok(), place) {
            if !std::mem::replace(&mut self.place_denial_logged, true) {
                effects.push(EngineEffect::Log { id: self.id.clone(), line: format!("[host] place `{place}` not filled: {}", denied.words()) });
            }
            return Err((denied.code().to_string(), denied.words()));
        }
        let Some(row) = places::Place::by_call().find(|row| row.id == place) else {
            return Err((ERR_BAD_PARAMS.to_string(), places::Place::not_by_call(place)));
        };
        // What the place draws and needs is its own row's rule, asked at once and before the hold: data that a place cannot show is refused where the plugin reads why, not later.
        if let Some(spec) = data
            && let Err(why) = row.fit(spec)
        {
            return Err((ERR_BAD_PARAMS.to_string(), why));
        }
        let flow = self.places.entry(place.to_string()).or_default();
        if flow.last_sent.is_some_and(|at| now.saturating_duration_since(at) < PLACE_HOLD) {
            flow.held = Some(data.cloned());
            return Ok(());
        }
        flow.held = None;
        self.push_place(place, data, now, effects)
    }

    /// Reads a chip and, when it is good, tells the windows; takes the chip away from them when there is none. A chip that is not taken leaves the last good one, takes its turn
    /// all the same (so that a plugin that sends nothing else stays within ten a second), and shows a toast at most once in five seconds.
    fn push_place(&mut self, place: &str, data: Option<&PlaceSpec>, now: Instant, effects: &mut Vec<EngineEffect>) -> Result<(), (String, String)> {
        let (plugin, name, kept) = (self.id.clone(), self.shown_name(), self.kept_dir());
        let flow = self.places.entry(place.to_string()).or_default();
        let Some(spec) = data else {
            if std::mem::take(&mut flow.shown) {
                flow.last_sent = Some(now);
                effects.push(EngineEffect::PlaceSet { plugin, place: place.to_string(), chip: None });
            }
            return Ok(());
        };
        flow.last_sent = Some(now);
        match spec.settle(&self.dir, &kept) {
            Ok(chip) => {
                flow.shown = true;
                effects.push(EngineEffect::PlaceSet { plugin, place: place.to_string(), chip: Some(chip) });
                Ok(())
            }
            Err(refused) => {
                let code = if matches!(refused, picture::Refusal::Cap(_)) { ERR_CAP_REACHED } else { ERR_BAD_PARAMS };
                let why = refused.message().to_string();
                effects.push(EngineEffect::Log { id: plugin.clone(), line: format!("[host] place `{place}` not filled: {why}") });
                if flow.last_toast.is_none_or(|at| now.saturating_duration_since(at) >= PANEL_TOAST_EVERY) {
                    flow.last_toast = Some(now);
                    effects.push(EngineEffect::BroadcastToast {
                        plugin,
                        level: Tone::Bad.word().to_string(),
                        title: format!("{name}: a chip was not shown"),
                        sub: Some(why.clone()),
                        action: None,
                    });
                }
                Err((code.to_string(), why))
            }
        }
    }

    /// Sends the chips that waited for their turn and whose turn has come.
    fn flush_places(&mut self, now: Instant, effects: &mut Vec<EngineEffect>) {
        let due: Vec<String> = self
            .places
            .iter()
            .filter(|(_, flow)| flow.held.is_some() && flow.last_sent.is_none_or(|at| now.saturating_duration_since(at) >= PLACE_HOLD))
            .map(|(place, _)| place.clone())
            .collect();
        for place in due {
            if let Some(data) = self.places.get_mut(&place).and_then(|flow| flow.held.take()) {
                let _ = self.push_place(&place, data.as_ref(), now, effects);
            }
        }
    }

    /// Sends the documents that waited for their turn and whose turn has come, and drops fences that were not answered in time.
    fn flush_panels(&mut self, now: Instant, effects: &mut Vec<EngineEffect>) {
        let due: Vec<String> = self
            .panels
            .iter()
            .filter(|(_, flow)| {
                flow.held.is_some() && flow.last_sent.is_none_or(|at| now.saturating_duration_since(at) >= tsp::panel::PANEL_HOLD)
            })
            .map(|(panel, _)| panel.clone())
            .collect();
        for panel in due {
            if let Some(doc) = self.panels.get_mut(&panel).and_then(|flow| flow.held.take()) {
                let _ = self.push_panel(&panel, &doc, now, effects);
            }
        }
        let late: Vec<u64> = self.fences.iter().filter(|(_, (_, deadline))| now >= *deadline).map(|(rpc, _)| *rpc).collect();
        for rpc in late {
            if let Some((token, _)) = self.fences.remove(&rpc) {
                effects.push(EngineEffect::FenceDone { token, result: Err("the plugin did not answer in time".to_string()) });
            }
        }
        let slow: Vec<u64> = self.opens.iter().filter(|(_, (_, deadline))| now >= *deadline).map(|(rpc, _)| *rpc).collect();
        for rpc in slow {
            if let Some((token, _)) = self.opens.remove(&rpc) {
                effects.push(EngineEffect::OpenDone { token, result: Err(format!("{ERR_TIMEOUT}: the plugin did not answer in time")) });
            }
        }
    }

    /// Resolved settings map combining `[[settings]]` defaults with `[plugin.<id>]` overrides.
    pub fn resolved_settings(&self) -> BTreeMap<String, Value> {
        let mut out = BTreeMap::new();
        let Ok(manifest) = &self.manifest else {
            return out;
        };
        for spec in &manifest.settings {
            let val = self
                .user_config
                .settings
                .get(&spec.key)
                .cloned()
                .unwrap_or_else(|| spec.default.clone());
            out.insert(spec.key.clone(), val);
        }
        out
    }

    /// Builds the `PluginSummary` sent over the wire and displayed by `cursio plugin list`.
    pub fn summary(&self) -> PluginSummary {
        match &self.manifest {
            Ok(m) => {
                let resolved = self.resolved_settings();
                let settings = m
                    .settings
                    .iter()
                    .map(|spec| PluginSettingSummary {
                        key: spec.key.clone(),
                        kind: spec.kind,
                        title: spec.title.clone(),
                        default: spec.default.clone(),
                        value: resolved.get(&spec.key).cloned().unwrap_or_else(|| spec.default.clone()),
                        choices: spec.choices.clone(),
                        min: spec.min,
                        max: spec.max,
                        description: spec.description.clone(),
                    })
                    .collect();
                let commands = if self.runtime_commands.is_empty() {
                    m.commands.clone()
                } else {
                    self.runtime_commands.clone()
                };
                let panels = if self.runtime_panels.is_empty() {
                    m.panels.clone()
                } else {
                    self.runtime_panels.clone()
                };
                PluginSummary {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    version: m.version.clone(),
                    description: m.description.clone(),
                    status: self.status.clone(),
                    enabled: self.enabled,
                    approved: self.approved,
                    commands,
                    rail_chips: self.rail_chips.clone(),
                    panels,
                    fences: m.fences.clone(),
                    blocks: m.blocks.clone(),
                    settings,
                    last_build: self.last_build.clone(),
                    dir: self.dir.to_string_lossy().into_owned(),
                    unknown: m.unknown.clone(),
                    ignored_note: m.ignored_note(),
                    pid: self.pid,
                    failures: self.failure_times.len() as u32,
                    source: self.source_info.as_ref().map(PluginSource::summary_label),
                    behind: self.source_info.as_ref().is_some_and(|s| s.behind),
                    rolled_back: self.source_info.as_ref().and_then(|s| s.rolled_back.clone()),
                    pane_actions: m.pane_actions.clone(),
                    composer_actions: m.composer_actions.clone(),
                    openers: m.openers.clone(),
                    // Luau code is not built, whatever else its folder holds.
                    build_words: if m.is_luau() { None } else { crate::plugin_build::build_words(m.build.as_deref(), &self.dir) },
                    came_from: self.source_info.as_ref().and_then(PluginSource::came_from_line),
                    capabilities: needs::declared(m),
                    declares_said: m.declares_said,
                    // A plugin that is on has been through the turn-on, so only one that is off is looked at.
                    cannot_turn_on: if self.enabled { None } else { needs::turn_on_refusal(m, &self.dir, needs::RUNNING) },
                    checks_turns: m.checks_turns,
                    kind: m.kind,
                    included: crate::plugin_included::holds(&self.dir),
                    file_viewers: m.file_viewers.clone(),
                    sidebar_lists: sidebar_list::offered(m),
                    board_sections: board_sections::offered(m),
                    message_actions: m.message_actions.clone(),
                    draft_transforms: m.draft_transforms.clone(),
                    data_only: m.is_data_only(),
                    // The folder as the last look found it: what a person is shown on a card, and what the host holds their yes to when the window gives it back (`listed`).
                    pin: listed::Look { manifest: self.manifest_sha256.as_deref(), run: self.run_sha256.as_deref() }.pin(),
                }
            }
            Err(reason) => PluginSummary {
                id: self.id.clone(),
                name: self.id.clone(),
                version: String::new(),
                description: String::new(),
                status: PluginStatus::Invalid(reason.clone()),
                enabled: self.enabled,
                approved: self.approved,
                commands: Vec::new(),
                rail_chips: Vec::new(),
                panels: Vec::new(),
                fences: Vec::new(),
                blocks: Vec::new(),
                settings: Vec::new(),
                last_build: self.last_build.clone(),
                dir: self.dir.to_string_lossy().into_owned(),
                unknown: Vec::new(),
                ignored_note: None,
                pid: None,
                failures: self.failure_times.len() as u32,
                source: self.source_info.as_ref().map(PluginSource::summary_label),
                behind: self.source_info.as_ref().is_some_and(|s| s.behind),
                rolled_back: self.source_info.as_ref().and_then(|s| s.rolled_back.clone()),
                pane_actions: Vec::new(),
                composer_actions: Vec::new(),
                openers: Vec::new(),
                build_words: None,
                came_from: None,
                capabilities: Vec::new(),
                declares_said: false,
                cannot_turn_on: None,
                checks_turns: false,
                kind: PluginKind::Process,
                included: crate::plugin_included::holds(&self.dir),
                file_viewers: Vec::new(),
                sidebar_lists: Vec::new(),
                board_sections: Vec::new(),
                message_actions: Vec::new(),
                draft_transforms: Vec::new(),
                // A manifest that cannot be read says nothing of what it holds, so it is not called data only.
                data_only: false,
                // Nothing is shown for a person to say yes to, so there is nothing to hold a yes to.
                pin: None,
            },
        }
    }
}

/// Pure state machine for the plugin host, modelled on `scheduler::Engine`.
/// Knows no clock, socket, or OS process; takes `now: Instant` and returns `Vec<EngineEffect>`.
pub struct Engine {
    pub budgets: Budgets,
    pub data_dir: PathBuf,
    pub machine: Option<String>,
    pub safe_mode: bool,
    pub slots: BTreeMap<String, PluginSlot>,
    next_run_id: u64,
    /// The turn ends that the plugins that check turns are being asked about, by the token the server gave them (`turn_asks`).
    turn_rounds: BTreeMap<u64, turn_asks::Round>,
    /// The number that the next question of a plugin is given (`prompts`).
    next_prompt: u64,
}

impl Engine {
    pub fn new(budgets: Budgets, data_dir: PathBuf, machine: Option<String>, safe_mode: bool) -> Self {
        Engine {
            budgets,
            data_dir,
            machine,
            safe_mode,
            slots: BTreeMap::new(),
            next_run_id: 1,
            turn_rounds: BTreeMap::new(),
            next_prompt: 1,
        }
    }

    pub fn summaries(&self) -> Vec<PluginSummary> {
        self.slots.values().map(PluginSlot::summary).collect()
    }

    /// Synchronizes the discovered plugin folders, enabled list, approvals, and user config with `Engine`.
    pub fn sync(
        &mut self,
        discovered: Vec<DiscoveredPlugin>,
        enabled_ids: &HashSet<String>,
        approvals: &ApprovalStore,
        user_configs: &BTreeMap<String, PluginUserConfig>,
        now: Instant,
    ) -> Vec<EngineEffect> {
        let mut effects = Vec::new();
        let mut seen = HashSet::new();

        for disc in discovered {
            let id = disc.id.clone();
            seen.insert(id.clone());
            let enabled = enabled_ids.contains(&id);
            let approved = approvals.is_approved(&id, disc.manifest_sha256.as_deref(), disc.run_sha256.as_deref());
            let user_cfg = user_configs.get(&id).cloned().unwrap_or_default();

            let slot = self.slots.entry(id.clone()).or_insert_with(|| {
                let mut s = PluginSlot::new(disc.clone());
                s.kv = load_plugin_kv(&self.data_dir, &id);
                s
            });

            let manifest_changed = slot.manifest_sha256 != disc.manifest_sha256 || slot.manifest != disc.manifest;
            slot.dir = disc.dir;
            slot.manifest_sha256 = disc.manifest_sha256;
            slot.run_sha256 = disc.run_sha256.clone();
            slot.manifest = disc.manifest;
            slot.enabled = enabled;
            slot.approved = approved;
            slot.user_config = user_cfg;
            slot.last_build = crate::plugin_build::load_build_status(
                &self.data_dir,
                &id,
                &slot.dir,
                slot.manifest.as_ref().ok(),
            );
            slot.source_info = read_source_record(&self.data_dir, &id);

            if let Err(reason) = &slot.manifest {
                let reason = reason.clone();
                Self::stop_slot(slot, &mut effects);
                slot.status = PluginStatus::Invalid(reason);
                continue;
            }

            if self.safe_mode {
                Self::stop_slot(slot, &mut effects);
                slot.status = PluginStatus::SafeMode;
                continue;
            }

            if !enabled {
                Self::stop_slot(slot, &mut effects);
                slot.failure_times.clear();
                slot.restart_at = None;
                // Turned off, it starts afresh when it is turned on: the loop guard asks about every pane again (`turn_check::Strikes`).
                slot.strikes.forget();
                slot.status = PluginStatus::Off;
                continue;
            }

            if !approved {
                Self::stop_slot(slot, &mut effects);
                slot.restart_at = None;
                slot.status = PluginStatus::NeedsApproval;
                continue;
            }

            // Enabled and approved!
            if manifest_changed && slot.run_id.is_some() {
                Self::stop_slot(slot, &mut effects);
            }
            if slot.run_id.is_none()
                && slot.restart_at.is_none()
                && !matches!(slot.status, PluginStatus::Failed(_) | PluginStatus::Building)
            {
                self.start_slot(&id, now, &mut effects);
            }
        }

        // Remove folders that no longer exist on disk.
        let removed: Vec<String> = self.slots.keys().filter(|k| !seen.contains(*k)).cloned().collect();
        for id in removed {
            if let Some(mut slot) = self.slots.remove(&id) {
                Self::stop_slot(&mut slot, &mut effects);
            }
        }

        self.recompute_tool_clashes(&mut effects);
        effects.push(EngineEffect::BroadcastPlugins);
        effects
    }

    fn recompute_tool_clashes(&mut self, effects: &mut Vec<EngineEffect>) {
        let mut seen_mcp: BTreeMap<String, (String, String)> = BTreeMap::new();
        let ids: Vec<String> = self.slots.keys().cloned().collect();
        for id in ids {
            let Some(slot) = self.slots.get_mut(&id) else {
                continue;
            };
            slot.clashing_tools.clear();
            if !slot.enabled || !slot.approved {
                continue;
            }
            let Ok(manifest) = &slot.manifest else {
                continue;
            };
            let tool_names: Vec<String> = manifest.tools.iter().map(|t| t.name.clone()).collect();
            for tool_name in tool_names {
                let mcp_name = plugin_tool_name(&id, &tool_name);
                if let Some((first_id, first_tool)) = seen_mcp.get(&mcp_name).cloned() {
                    if let Some(s) = self.slots.get_mut(&id) {
                        s.clashing_tools.insert(tool_name.clone());
                    }
                    if let Some(first_slot) = self.slots.get_mut(&first_id) {
                        first_slot.clashing_tools.insert(first_tool.clone());
                    }
                    let msg = format!(
                        "[host] tool clash on `{mcp_name}`: refused `{id}:{tool_name}` and `{first_id}:{first_tool}`"
                    );
                    effects.push(EngineEffect::Log {
                        id: id.clone(),
                        line: msg.clone(),
                    });
                    effects.push(EngineEffect::Log {
                        id: first_id,
                        line: msg,
                    });
                } else {
                    seen_mcp.insert(mcp_name, (id.clone(), tool_name));
                }
            }
        }
    }

    fn stop_slot(slot: &mut PluginSlot, effects: &mut Vec<EngineEffect>) {
        if let Some(run_id) = slot.run_id.take() {
            let pid = slot.pid.take();
            let shutdown = RpcFrame::Request(RpcRequest::call(0, "shutdown", json!({}))).to_line();
            effects.push(EngineEffect::SendLine {
                id: slot.id.clone(),
                run_id,
                line: shutdown,
            });
            effects.push(EngineEffect::Kill {
                id: slot.id.clone(),
                run_id,
                pid,
            });
        }
        slot.init_deadline = None;
        slot.rail_chips.clear();
        slot.tool_timeout_streak = 0;
        // A plugin that is off, failed or gone has no screen: its panels close at once, and a window that waits for a fence is told.
        for (panel, flow) in std::mem::take(&mut slot.panels) {
            if flow.shown {
                effects.push(EngineEffect::PanelClosed { plugin: slot.id.clone(), panel });
            }
        }
        // And what it put in the places of the window goes with it.
        for (place, flow) in std::mem::take(&mut slot.places) {
            if flow.shown {
                effects.push(EngineEffect::PlaceSet { plugin: slot.id.clone(), place, chip: None });
            }
        }
        for (_, (token, _)) in std::mem::take(&mut slot.fences) {
            effects.push(EngineEffect::FenceDone { token, result: Err("plugin stopped".to_string()) });
        }
        for (_, (token, _)) in std::mem::take(&mut slot.opens) {
            effects.push(EngineEffect::OpenDone { token, result: Err("plugin stopped".to_string()) });
        }
        // The asks of a turn's end that waited for it: the engine's next look finds them gone and counts the plugin as a pass (`turn_tick`).
        slot.turn_checks.clear();
        // A question that it asked and no one answered goes with it: the windows that show it close it, and there is no one left to answer.
        if let Some(open) = slot.prompt.take() {
            effects.push(EngineEffect::PromptClose { number: open.number });
        }
        let pending = std::mem::take(&mut slot.pending_commands);
        for (_, (req_token, _, _)) in pending {
            effects.push(EngineEffect::CommandDone {
                req_token,
                result: Err("plugin stopped".to_string()),
            });
        }
        let pending_tools = std::mem::take(&mut slot.pending_tools);
        for (_, (req_token, _, _)) in pending_tools {
            effects.push(EngineEffect::ToolDone {
                req_token,
                result: Err("plugin stopped".to_string()),
            });
        }
        let pending_cli = std::mem::take(&mut slot.pending_cli);
        for (_, (req_token, _, _)) in pending_cli {
            effects.push(EngineEffect::CliDone {
                req_token,
                result: Err("plugin stopped".to_string()),
            });
        }
    }

    fn start_slot(&mut self, id: &str, now: Instant, effects: &mut Vec<EngineEffect>) {
        let Some(slot) = self.slots.get_mut(id) else {
            return;
        };
        let Ok(manifest) = &slot.manifest else {
            return;
        };
        if manifest.is_luau() {
            // Luau code runs in the window and no program is started for it (b2707). A build that has the engine lists the plugin that is on and approved as running, as it lists a plugin of scenes:
            // the window that has the code starts it, and says how it does (b2711). A build that has none says that it cannot, instead of standing `running` with nothing behind it.
            slot.status = if cfg!(feature = "luau") { PluginStatus::Running } else { PluginStatus::Failed(luau_kind::NO_ENGINE.to_string()) };
            slot.restart_at = None;
            slot.init_deadline = None;
            return;
        }
        if manifest.is_data_only() {
            // Nothing to start: its scenes are files that the window reads itself. It counts as on (the switch of its card is on) with no process and no `init`.
            slot.status = PluginStatus::Running;
            slot.restart_at = None;
            slot.init_deadline = None;
            return;
        }
        let (program, args) = match resolve_run_argv(manifest, &slot.dir) {
            Ok(pair) => pair,
            Err(err) => {
                if manifest.build.is_some() || slot.dir.join("Cargo.toml").is_file() {
                    if let Some(ref lb) = slot.last_build
                        && !lb.ok
                        && lb.state.as_deref() != Some("not built")
                    {
                        slot.status = PluginStatus::Failed(
                            lb.message.clone().unwrap_or_else(|| err.clone()),
                        );
                        return;
                    }
                    slot.status = PluginStatus::Building;
                    effects.push(EngineEffect::BuildAndStart {
                        id: id.to_string(),
                        dir: slot.dir.clone(),
                        build_argv: manifest.build.clone(),
                        run_argv: manifest.run.clone(),
                    });
                    return;
                }
                slot.status = PluginStatus::Failed(err);
                return;
            }
        };
        let run_id = self.next_run_id;
        self.next_run_id += 1;
        slot.run_id = Some(run_id);
        slot.pid = None;
        slot.bad_json_streak = 0;
        slot.restart_at = None;
        slot.init_deadline = Some(now + self.budgets.call_timeout);
        slot.status = PluginStatus::Running;
        slot.runtime_commands = manifest.commands.clone();
        slot.runtime_panels = manifest.panels.clone();
        slot.rail_chips.clear();
        slot.subscribed_events.clear();

        let p_data_dir = plugin_data_dir(&self.data_dir, id);
        let init_params = InitParams {
            protocol: PROTOCOL_VERSION,
            id: id.to_string(),
            dir: slot.dir.to_string_lossy().into_owned(),
            data_dir: p_data_dir.to_string_lossy().into_owned(),
            settings: slot.resolved_settings(),
            machine: self.machine.clone(),
        };
        let init_line = RpcFrame::Request(RpcRequest::call(1, "init", init_params)).to_line();

        effects.push(EngineEffect::Spawn {
            id: id.to_string(),
            run_id,
            dir: slot.dir.clone(),
            program,
            args,
            env: slot.user_config.env.clone(),
        });
        effects.push(EngineEffect::SendLine {
            id: id.to_string(),
            run_id,
            line: init_line,
        });
    }

    /// Records the OS PID of a newly spawned plugin process.
    pub fn note_spawned(&mut self, id: &str, run_id: u64, pid: u32) {
        if let Some(slot) = self.slots.get_mut(id)
            && slot.run_id == Some(run_id)
        {
            slot.pid = Some(pid);
        }
    }

    /// Completes an initial build triggered when a plugin with a missing binary was enabled.
    pub fn on_build_finished(
        &mut self,
        id: &str,
        outcome: &crate::plugin_build::BuildOutcome,
        now: Instant,
    ) -> Vec<EngineEffect> {
        let mut effects = Vec::new();
        let Some(slot) = self.slots.get_mut(id) else {
            return effects;
        };
        slot.last_build = Some(outcome.status.clone());
        if outcome.status.ok {
            let can_run = slot
                .manifest
                .as_ref()
                .ok()
                .map(|m| resolve_run_argv(m, &slot.dir));
            match can_run {
                Some(Ok(_)) => self.start_slot(id, now, &mut effects),
                Some(Err(err)) => {
                    slot.status = PluginStatus::Failed(err);
                }
                None => {}
            }
        } else {
            let reason = outcome
                .status
                .message
                .clone()
                .unwrap_or_else(|| "build failed".to_string());
            slot.status = PluginStatus::Failed(reason);
        }
        effects.push(EngineEffect::BroadcastPlugins);
        effects
    }

    /// Reloads an enabled, approved plugin (clears failure history and restarts).
    pub fn reload(&mut self, id: &str, disc: DiscoveredPlugin, approvals: &ApprovalStore, now: Instant) -> Result<Vec<EngineEffect>, String> {
        let Some(slot) = self.slots.get_mut(id) else {
            return Err(format!("no plugin is called `{id}`"));
        };
        slot.dir = disc.dir;
        slot.manifest_sha256 = disc.manifest_sha256;
        slot.run_sha256 = disc.run_sha256.clone();
        slot.manifest = disc.manifest;
        slot.approved = approvals.is_approved(id, slot.manifest_sha256.as_deref(), disc.run_sha256.as_deref());
        slot.last_build = crate::plugin_build::load_build_status(
            &self.data_dir,
            id,
            &slot.dir,
            slot.manifest.as_ref().ok(),
        );
        slot.source_info = read_source_record(&self.data_dir, id);

        let mut effects = Vec::new();
        if let Err(reason) = &slot.manifest {
            let reason = reason.clone();
            Self::stop_slot(slot, &mut effects);
            slot.status = PluginStatus::Invalid(reason.clone());
            effects.push(EngineEffect::BroadcastPlugins);
            return Err(format!("plugin `{id}` has an invalid manifest ({reason})"));
        }
        if !slot.enabled {
            return Err(format!("plugin `{id}` is off (`cursio plugin enable {id}` turns it on)"));
        }
        if !slot.approved {
            Self::stop_slot(slot, &mut effects);
            slot.status = PluginStatus::NeedsApproval;
            effects.push(EngineEffect::BroadcastPlugins);
            return Err(format!(
                "plugin `{id}` needs approval because its plugin.toml or the program it runs changed (`cursio plugin enable {id}`)"
            ));
        }
        if self.safe_mode {
            return Err("plugins are disabled in safe mode (`--safe` / `CURSIO_SAFE=1`)".to_string());
        }

        Self::stop_slot(slot, &mut effects);
        slot.failure_times.clear();
        slot.restart_at = None;
        // A plugin that the person reloads starts afresh: the loop guard asks it about every pane again (`turn_check::Strikes`).
        slot.strikes.forget();
        if let Some(ref mut lb) = slot.last_build
            && !lb.ok
        {
            lb.state = Some("not built".into());
        }
        self.start_slot(id, now, &mut effects);
        self.recompute_tool_clashes(&mut effects);
        effects.push(EngineEffect::BroadcastPlugins);
        Ok(effects)
    }

    /// Sends a `command` request to a running plugin.
    pub fn run_command(
        &mut self,
        id: &str,
        command: &str,
        pane: Option<u32>,
        req_token: u64,
        now: Instant,
    ) -> Result<Vec<EngineEffect>, String> {
        let Some(slot) = self.slots.get_mut(id) else {
            return Err(format!("no plugin is called `{id}`"));
        };
        let Some(run_id) = slot.run_id else {
            return Err(format!("plugin `{id}` is not running (status: {})", slot.status.word()));
        };
        let rpc_id = slot.next_rpc_id;
        slot.next_rpc_id += 1;
        slot.pending_commands.insert(
            rpc_id,
            (req_token, command.to_string(), now + self.budgets.call_timeout),
        );
        let line = RpcFrame::Request(RpcRequest::call(
            rpc_id,
            "command",
            CommandParams {
                id: command.to_string(),
                pane,
            },
        ))
        .to_line();
        Ok(vec![EngineEffect::SendLine {
            id: id.to_string(),
            run_id,
            line,
        }])
    }

    /// Returns all non-clashing MCP tools declared by enabled, approved, `Running` plugins.
    pub fn list_tools(&self) -> Vec<PluginListedTool> {
        let mut out = Vec::new();
        for slot in self.slots.values() {
            if !slot.enabled || !slot.approved || slot.status != PluginStatus::Running {
                continue;
            }
            let Ok(m) = &slot.manifest else {
                continue;
            };
            for tool in &m.tools {
                if slot.clashing_tools.contains(&tool.name) {
                    continue;
                }
                out.push(PluginListedTool {
                    plugin_id: slot.id.clone(),
                    plugin_name: m.name.clone(),
                    tool_name: tool.name.clone(),
                    mcp_name: plugin_tool_name(&slot.id, &tool.name),
                    description: tool.description.clone(),
                    input_schema: tool.input_schema.clone(),
                    readonly: tool.readonly,
                    timeout_ms: tool.timeout_ms,
                });
            }
        }
        out
    }

    fn resolve_mcp_tool(&self, id: &str, tool_name: &str) -> (String, String) {
        if !id.is_empty() {
            return (id.to_string(), tool_name.to_string());
        }
        if let Some(rest) = tool_name.strip_prefix("plugin_") {
            for slot in self.slots.values() {
                if let Ok(m) = &slot.manifest {
                    for t in &m.tools {
                        if plugin_tool_name(&slot.id, &t.name) == tool_name {
                            return (slot.id.clone(), t.name.clone());
                        }
                    }
                }
            }
            let mut by_len: Vec<&String> = self.slots.keys().collect();
            by_len.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
            for pid in by_len {
                let prefix = format!("{}_", pid.replace('-', "_"));
                if let Some(suffix) = rest.strip_prefix(&prefix)
                    && !suffix.is_empty()
                {
                    return (pid.clone(), suffix.to_string());
                }
            }
            if let Some((cand_id, suffix)) = rest.split_once('_') {
                return (cand_id.to_string(), suffix.to_string());
            }
        }
        (id.to_string(), tool_name.to_string())
    }

    /// Sends a `tool` request (`{ name, arguments, caller: "mcp" }`) to a running plugin.
    pub fn call_tool(
        &mut self,
        id: &str,
        tool_name: &str,
        arguments: Value,
        req_token: u64,
        now: Instant,
    ) -> Result<Vec<EngineEffect>, String> {
        if self.safe_mode {
            return Err("plugins are disabled in safe mode (`--safe` / `CURSIO_SAFE=1`)".to_string());
        }
        let (resolved_id, resolved_tool) = self.resolve_mcp_tool(id, tool_name);
        let id = resolved_id.as_str();
        let tool_name = resolved_tool.as_str();
        let Some(slot) = self.slots.get_mut(id) else {
            return Err(format!("plugin {id} is not running"));
        };
        if !slot.enabled || !slot.approved || slot.status != PluginStatus::Running {
            return Err(format!("plugin {id} is not running"));
        }
        let Some(run_id) = slot.run_id else {
            return Err(format!("plugin {id} is not running"));
        };
        let Ok(manifest) = &slot.manifest else {
            return Err(format!("plugin {id} is not running"));
        };
        if slot.clashing_tools.contains(tool_name) {
            return Err(format!("tool `{tool_name}` of `{id}` was refused due to a name clash"));
        }
        let Some(spec) = manifest.tools.iter().find(|t| t.name == tool_name) else {
            return Err(format!("plugin `{id}` has no tool `{tool_name}`"));
        };
        let timeout = Duration::from_millis(spec.timeout_ms.clamp(1, MAX_TOOL_TIMEOUT_MS));
        let rpc_id = slot.next_rpc_id;
        slot.next_rpc_id += 1;
        let line = RpcFrame::Request(RpcRequest::call(
            rpc_id,
            "tool",
            ToolCallParams {
                name: tool_name.to_string(),
                arguments,
                caller: "mcp".to_string(),
            },
        ))
        .to_line();
        if line.len() > self.budgets.max_line_bytes {
            return Err(format!(
                "tool request ({} bytes) exceeds 256 KiB line limit ({} bytes)",
                line.len(),
                self.budgets.max_line_bytes
            ));
        }
        slot.pending_tools
            .insert(rpc_id, (req_token, tool_name.to_string(), now + timeout));
        Ok(vec![EngineEffect::SendLine {
            id: id.to_string(),
            run_id,
            line,
        }])
    }

    /// Sends a `cli` request (`{ name, args, caller: "cli" }`) to a running plugin.
    pub fn run_cli(
        &mut self,
        id: &str,
        name: &str,
        args: Vec<String>,
        req_token: u64,
        now: Instant,
    ) -> Result<Vec<EngineEffect>, String> {
        if self.safe_mode {
            return Err("plugins are disabled in safe mode (`--safe` / `CURSIO_SAFE=1`)".to_string());
        }
        let Some(slot) = self.slots.get_mut(id) else {
            return Err(format!("no plugin is called `{id}`"));
        };
        if !slot.enabled || slot.status != PluginStatus::Running {
            return Err(format!("plugin `{id}` is not running (status: {})", slot.status.word()));
        }
        let Some(run_id) = slot.run_id else {
            return Err(format!("plugin `{id}` is not running (status: {})", slot.status.word()));
        };
        let Ok(manifest) = &slot.manifest else {
            return Err(format!("plugin `{id}` has an invalid manifest"));
        };
        if !manifest.cli.iter().any(|c| c.name == name) {
            let has = if manifest.cli.is_empty() {
                "none".to_string()
            } else {
                manifest
                    .cli
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            return Err(format!("{id} has no command {name}; it has: {has}"));
        }
        let rpc_id = slot.next_rpc_id;
        slot.next_rpc_id += 1;
        let line = RpcFrame::Request(RpcRequest::call(
            rpc_id,
            "cli",
            CliCallParams {
                name: name.to_string(),
                args,
                caller: "cli".to_string(),
            },
        ))
        .to_line();
        if line.len() > self.budgets.max_line_bytes {
            return Err(format!(
                "cli request ({} bytes) exceeds 256 KiB line limit ({} bytes)",
                line.len(),
                self.budgets.max_line_bytes
            ));
        }
        slot.pending_cli.insert(
            rpc_id,
            (req_token, name.to_string(), now + self.budgets.call_timeout),
        );
        Ok(vec![EngineEffect::SendLine {
            id: id.to_string(),
            run_id,
            line,
        }])
    }

    /// What the person did in a plugin's panel, told to the plugin as the notification `input { panel, input }`. It is passed on only
    /// while the plugin runs and only for a panel that it has: anything else is a window that has not yet heard of a change.
    pub fn panel_input(&mut self, id: &str, panel: &str, input: tsp::Input) -> Vec<EngineEffect> {
        let Some(slot) = self.slots.get_mut(id) else { return Vec::new() };
        let Some(run_id) = slot.run_id else { return Vec::new() };
        if !slot.declared_panels().iter().any(|spec| spec.id == panel) {
            return Vec::new();
        }
        let body = tsp::input_body(panel, &tsp::panel::bounded(input));
        let line = RpcFrame::Request(RpcRequest::notify("input", json!({ "panel": panel, "input": body }))).to_line();
        vec![EngineEffect::SendLine { id: id.to_string(), run_id, line }]
    }

    /// Asks a running plugin that declared the fence's language to draw it: `fence { lang, code }`, answered with `{ doc }`. The
    /// answer comes back as `EngineEffect::FenceDone { token }`, and so does every way that it cannot.
    pub fn fence(&mut self, id: &str, lang: &str, code: &str, token: u64, now: Instant) -> Result<Vec<EngineEffect>, String> {
        let Some(slot) = self.slots.get_mut(id) else {
            return Err(format!("no plugin is called `{id}`"));
        };
        let Some(run_id) = slot.run_id else {
            return Err(format!("`{id}` is not running"));
        };
        if !slot.manifest.as_ref().is_ok_and(|manifest| manifest.fences.iter().any(|fence| fence.lang == lang)) {
            return Err(format!("`{id}` does not draw `{lang}`"));
        }
        if code.len() > tsp::panel::FENCE_CODE {
            return Err("the block is too long to draw".to_string());
        }
        let rpc_id = slot.next_rpc_id;
        slot.next_rpc_id += 1;
        slot.fences.insert(rpc_id, (token, now + FENCE_WAIT));
        let line = RpcFrame::Request(RpcRequest::call(rpc_id, "fence", json!({ "lang": lang, "code": code }))).to_line();
        Ok(vec![EngineEffect::SendLine { id: id.to_string(), run_id, line }])
    }

    /// Asks a running plugin to open a file that one of its openers names: `open { id, path, pane? }`, answered with `{ doc }`. Only
    /// the path goes (see `OpenParams`). The answer comes back as `EngineEffect::OpenDone { token }`, and so does every way that it
    /// cannot: an opener that the plugin does not have, and a file that none of its globs names, are refused here.
    pub fn open(&mut self, id: &str, opener: &str, path: &str, pane: Option<u32>, token: u64, now: Instant) -> Result<Vec<EngineEffect>, String> {
        let Some(slot) = self.slots.get_mut(id) else {
            return Err(format!("no plugin is called `{id}`"));
        };
        let Some(run_id) = slot.run_id else {
            return Err(format!("`{id}` is not running"));
        };
        let Some(spec) = slot.manifest.as_ref().ok().and_then(|manifest| manifest.openers.iter().find(|spec| spec.id == opener)) else {
            return Err(format!("`{id}` has no way to open files called `{opener}`"));
        };
        if !spec.opens(path) {
            return Err(format!("`{id}` does not open that kind of file"));
        }
        let rpc_id = slot.next_rpc_id;
        slot.next_rpc_id += 1;
        slot.opens.insert(rpc_id, (token, now + OPEN_WAIT));
        let line = RpcFrame::Request(RpcRequest::call(rpc_id, "open", OpenParams { id: opener.to_string(), path: path.to_string(), pane })).to_line();
        Ok(vec![EngineEffect::SendLine { id: id.to_string(), run_id, line }])
    }

    /// Records a failure for `(id, run_id)`, kills the process, and either schedules a 1s/2s backoff
    /// restart or trips the 3-failures-in-60s circuit breaker (`PluginStatus::Failed`).
    pub fn fail_plugin(&mut self, id: &str, run_id: u64, reason: impl Into<String>, permanent: bool, now: Instant) -> Vec<EngineEffect> {
        let reason = reason.into();
        let Some(slot) = self.slots.get_mut(id) else {
            return Vec::new();
        };
        if slot.run_id != Some(run_id) {
            return Vec::new();
        }
        let mut effects = Vec::new();
        effects.push(EngineEffect::Log {
            id: id.to_string(),
            line: format!("[host] failure: {reason}"),
        });
        Self::stop_slot(slot, &mut effects);

        if let Some(watch) = slot.update_watch.take()
            && now <= watch.deadline
        {
            self.rollback_updated_slot(id, &watch.target_rev, &reason, now, &mut effects);
            return effects;
        }

        let Some(slot) = self.slots.get_mut(id) else {
            return effects;
        };
        slot.restart_at = match breaker::strike(&mut slot.failure_times, &self.budgets, now, permanent) {
            breaker::Verdict::Restart(delay) => Some(now + delay),
            breaker::Verdict::Trip => None,
        };
        slot.status = PluginStatus::Failed(reason);
        effects.push(EngineEffect::BroadcastPlugins);
        effects
    }

    /// Handles a child process exit for `(id, run_id)`.
    pub fn on_process_exit(&mut self, id: &str, run_id: u64, code: i32, now: Instant) -> Vec<EngineEffect> {
        let Some(slot) = self.slots.get(id) else {
            return Vec::new();
        };
        if slot.run_id != Some(run_id) {
            return Vec::new();
        }
        self.fail_plugin(id, run_id, format!("exited with code {code}"), false, now)
    }

    /// Checks a memory RSS reading against `budgets.max_rss_bytes`.
    pub fn on_memory_sample(&mut self, id: &str, run_id: u64, rss_bytes: u64, now: Instant) -> Vec<EngineEffect> {
        if rss_bytes > self.budgets.max_rss_bytes {
            let mib = rss_bytes / (1024 * 1024);
            let cap_mib = self.budgets.max_rss_bytes / (1024 * 1024);
            return self.fail_plugin(
                id,
                run_id,
                format!("memory {mib} MiB exceeded budget ({cap_mib} MiB)"),
                false,
                now,
            );
        }
        Vec::new()
    }

    /// Handles one line of stdout from a plugin process.
    ///
    /// Reverse RPC calls (`panes.*`, `agents.*`) that need the session server are returned as
    /// `Some((rpc_id, HostCall))` so the caller can execute them against `Server` and send the reply.
    pub fn on_stdout_line(
        &mut self,
        id: &str,
        run_id: u64,
        line: &str,
        now: Instant,
    ) -> (Vec<EngineEffect>, Option<(Option<Value>, HostCall)>) {
        let Some(slot) = self.slots.get_mut(id) else {
            return (Vec::new(), None);
        };
        if slot.run_id != Some(run_id) {
            return (Vec::new(), None);
        }
        if line.len() > self.budgets.max_line_bytes {
            return (
                self.fail_plugin(
                    id,
                    run_id,
                    format!("stdout line ({} bytes) exceeded budget ({} bytes)", line.len(), self.budgets.max_line_bytes),
                    false,
                    now,
                ),
                None,
            );
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return (Vec::new(), None);
        }
        let frame = match RpcFrame::parse_line(trimmed) {
            Ok(f) => {
                slot.bad_json_streak = 0;
                f
            }
            Err(err) => {
                slot.bad_json_streak += 1;
                let streak = slot.bad_json_streak;
                let mut effects = vec![EngineEffect::Log {
                    id: id.to_string(),
                    line: format!("[host] invalid JSON on stdout ({streak}/{}): {err}", self.budgets.max_bad_json_lines),
                }];
                if streak >= self.budgets.max_bad_json_lines {
                    effects.extend(self.fail_plugin(
                        id,
                        run_id,
                        format!("{} consecutive non-JSON lines on stdout", self.budgets.max_bad_json_lines),
                        false,
                        now,
                    ));
                }
                return (effects, None);
            }
        };

        let mut effects = Vec::new();
        match frame {
            RpcFrame::Response(resp) => {
                if resp.id == json!(1) && slot.init_deadline.is_some() {
                    slot.init_deadline = None;
                    if let Some(err) = resp.error {
                        return (
                            self.fail_plugin(id, run_id, format!("init failed: {}", err.message), false, now),
                            None,
                        );
                    }
                    let init: InitResult = resp
                        .result
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_default();
                    if init.protocol > PROTOCOL_VERSION || init.protocol == 0 {
                        return (
                            self.fail_plugin(
                                id,
                                run_id,
                                format!("unsupported protocol {} (host supports {PROTOCOL_VERSION})", init.protocol),
                                true,
                                now,
                            ),
                            None,
                        );
                    }
                    if !init.commands.is_empty() {
                        slot.runtime_commands = init.commands.into_iter().take(MAX_COMMANDS).collect();
                    }
                    if !init.rail_chips.is_empty() {
                        slot.rail_chips = init.rail_chips.into_iter().take(MAX_RAIL_CHIPS).collect();
                    }
                    if !init.panels.is_empty() {
                        slot.runtime_panels = init.panels.into_iter().take(MAX_PANELS).collect();
                    }
                    slot.subscribed_events = init
                        .events
                        .into_iter()
                        .filter(|ev| KNOWN_EVENTS.contains(&ev.as_str()))
                        .collect();
                    if let Some(ref mut w) = slot.update_watch {
                        w.init_answered = true;
                    }
                    effects.push(EngineEffect::BroadcastPlugins);
                } else if let Some(rpc_id) = resp.id.as_u64()
                    && let Some((req_token, _, _)) = slot.pending_commands.remove(&rpc_id)
                {
                    let res = if let Some(err) = resp.error {
                        Err(format!("{}: {}", err.code, err.message))
                    } else {
                        let cmd_res: CommandResult = resp
                            .result
                            .and_then(|v| serde_json::from_value(v).ok())
                            .unwrap_or(CommandResult { ok: true, message: None });
                        Ok(cmd_res)
                    };
                    effects.push(EngineEffect::CommandDone { req_token, result: res });
                } else if let Some(rpc_id) = resp.id.as_u64()
                    && let Some((req_token, _, _)) = slot.pending_tools.remove(&rpc_id)
                {
                    slot.tool_timeout_streak = 0;
                    let res = if let Some(err) = resp.error {
                        Err(format!("{}: {}", err.code, err.message))
                    } else if let Some(val) = resp.result {
                        match serde_json::from_value::<ToolCallResult>(val) {
                            Ok(mut tool_res) => {
                                tool_res.truncate_to(self.budgets.max_line_bytes);
                                Ok(tool_res)
                            }
                            Err(e) => Err(format!("invalid tool result: {e}")),
                        }
                    } else {
                        Ok(ToolCallResult::default())
                    };
                    effects.push(EngineEffect::ToolDone { req_token, result: res });
                } else if let Some(rpc_id) = resp.id.as_u64()
                    && let Some((req_token, _, _)) = slot.pending_cli.remove(&rpc_id)
                {
                    let res = if let Some(err) = resp.error {
                        Err(format!("{}: {}", err.code, err.message))
                    } else if let Some(val) = resp.result {
                        serde_json::from_value::<CliCallResult>(val)
                            .map_err(|e| format!("invalid cli result: {e}"))
                    } else {
                        Ok(CliCallResult::default())
                    };
                    effects.push(EngineEffect::CliDone { req_token, result: res });
                } else if let Some(rpc_id) = resp.id.as_u64()
                    && let Some((token, _)) = slot.fences.remove(&rpc_id)
                {
                    // The answer to a fence is `{ doc }` (or the document itself); what is wrong with it is the window's to be told,
                    // and a plugin is not failed for a block that it could not draw.
                    let result = match resp.error {
                        Some(err) => Err(format!("{}: {}", err.code, err.message)),
                        None => {
                            let answer = resp.result.unwrap_or(Value::Null);
                            tsp::panel::news_with_pictures(answer.get("doc").unwrap_or(&answer), &slot.dir, &picture::kept_dir()).map_err(|refused| refused.message().to_string())
                        }
                    };
                    effects.push(EngineEffect::FenceDone { token, result });
                } else if let Some(rpc_id) = resp.id.as_u64()
                    && let Some((token, _)) = slot.opens.remove(&rpc_id)
                {
                    // The same shape as a fence's answer, and as little a reason to fail the plugin: a file that it could not open is
                    // a message to the person.
                    let result = match resp.error {
                        Some(err) => Err(format!("{}: {}", err.code, err.message)),
                        None => {
                            let answer = resp.result.unwrap_or(Value::Null);
                            tsp::panel::news_with_pictures(answer.get("doc").unwrap_or(&answer), &slot.dir, &picture::kept_dir()).map_err(|refused| refused.message().to_string())
                        }
                    };
                    effects.push(EngineEffect::OpenDone { token, result });
                } else if let Some(rpc_id) = resp.id.as_u64()
                    && let Some(wait) = slot.turn_checks.remove(&rpc_id)
                {
                    // The answer to a turn's check: its verdict is read by `turn_check::answer_of`, and a response that is an error says none.
                    let said = resp.result.unwrap_or(Value::Null);
                    effects.extend(self.turn_answered(id, &wait, resp.error.is_none().then_some(&said)));
                }
                (effects, None)
            }
            RpcFrame::Request(req) => {
                let call = match HostCall::from_rpc(&req.method, &req.params) {
                    Ok(c) => c,
                    Err((code, msg)) => {
                        if let Some(req_id) = req.id {
                            let line = RpcFrame::Response(RpcResponse::err(req_id, code, msg)).to_line();
                            effects.push(EngineEffect::SendLine {
                                id: id.to_string(),
                                run_id,
                                line,
                            });
                        }
                        return (effects, None);
                    }
                };
                if let Some(reply_effect) = self.handle_local_call(id, run_id, req.id.clone(), &call, now, &mut effects) {
                    if let Some(line) = reply_effect {
                        effects.push(EngineEffect::SendLine {
                            id: id.to_string(),
                            run_id,
                            line,
                        });
                    }
                    return (effects, None);
                }
                (effects, Some((req.id, call)))
            }
        }
    }

    /// Handles host calls that `Engine` can answer directly without locking `Server`
    /// (`host.info`, `kv.*`, `settings.get`, `log`, `ui.*`).
    /// Returns `Some(Option<String>)` if handled locally, or `None` if the caller must run it against `Server`.
    fn handle_local_call(
        &mut self,
        id: &str,
        _run_id: u64,
        req_id: Option<Value>,
        call: &HostCall,
        now: Instant,
        effects: &mut Vec<EngineEffect>,
    ) -> Option<Option<String>> {
        // A question for a person is the engine's own business, but it looks at every plugin's slot (one question at a time), so it is taken before this one is borrowed.
        if let HostCall::UiPrompt { spec } = call {
            return self.prompt_asked(id, req_id, spec, now, effects);
        }
        let slot = self.slots.get_mut(id)?;
        let respond_ok = |req_id: Option<Value>, val: Value| -> Option<String> {
            req_id.map(|rid| RpcFrame::Response(RpcResponse::ok(rid, val)).to_line())
        };
        let respond_err = |req_id: Option<Value>, code: &str, msg: String| -> Option<String> {
            req_id.map(|rid| RpcFrame::Response(RpcResponse::err(rid, code, msg)).to_line())
        };

        match call {
            HostCall::HostInfo => {
                let info = HostInfoResult {
                    cursio_version: env!("CARGO_PKG_VERSION").to_string(),
                    cursio_build: crate::build_stamp::build().to_string(),
                    protocol: PROTOCOL_VERSION,
                    safe_mode: self.safe_mode,
                    machine: self.machine.clone(),
                };
                Some(respond_ok(req_id, serde_json::to_value(info).unwrap_or(Value::Null)))
            }
            HostCall::SettingsGet => {
                let settings = slot.resolved_settings();
                Some(respond_ok(req_id, json!({ "settings": settings })))
            }
            HostCall::KvGet { key } => {
                let val = slot.kv.get(key).cloned();
                Some(respond_ok(req_id, json!({ "value": val })))
            }
            HostCall::KvSet { key, value } => {
                let mut candidate = slot.kv.clone();
                candidate.insert(key.clone(), value.clone());
                match save_plugin_kv(&self.data_dir, id, &candidate) {
                    Ok(()) => {
                        slot.kv = candidate;
                        Some(respond_ok(req_id, json!({ "ok": true })))
                    }
                    Err((code, msg)) => Some(respond_err(req_id, &code, msg)),
                }
            }
            HostCall::KvDelete { key } => {
                let mut candidate = slot.kv.clone();
                candidate.remove(key);
                match save_plugin_kv(&self.data_dir, id, &candidate) {
                    Ok(()) => {
                        slot.kv = candidate;
                        Some(respond_ok(req_id, json!({ "ok": true })))
                    }
                    Err((code, msg)) => Some(respond_err(req_id, &code, msg)),
                }
            }
            HostCall::Log { level, message } => {
                effects.push(EngineEffect::Log {
                    id: id.to_string(),
                    line: format!("[{level}] {message}"),
                });
                Some(respond_ok(req_id, json!({ "ok": true })))
            }
            HostCall::UiToast { level, title, sub, action } => {
                effects.push(EngineEffect::BroadcastToast {
                    plugin: id.to_string(),
                    level: level.word().to_string(),
                    title: title.clone(),
                    sub: sub.clone(),
                    action: action.clone(),
                });
                Some(respond_ok(req_id, json!({ "ok": true })))
            }
            HostCall::UiRailSet {
                id: chip_id,
                label,
                tone,
                command,
            } => {
                if let Some(existing) = slot.rail_chips.iter_mut().find(|c| c.id == *chip_id) {
                    existing.label = label.clone();
                    existing.tone = *tone;
                    existing.command = command.clone();
                } else if slot.rail_chips.len() < MAX_RAIL_CHIPS {
                    slot.rail_chips.push(RailChip {
                        id: chip_id.clone(),
                        label: label.clone(),
                        tone: *tone,
                        command: command.clone(),
                    });
                } else {
                    return Some(respond_err(
                        req_id,
                        ERR_CAP_REACHED,
                        format!("at most {MAX_RAIL_CHIPS} rail chips allowed per plugin"),
                    ));
                }
                effects.push(EngineEffect::BroadcastPlugins);
                Some(respond_ok(req_id, json!({ "ok": true })))
            }
            HostCall::UiRailClear { id: chip_id } => {
                let before = slot.rail_chips.len();
                slot.rail_chips.retain(|c| c.id != *chip_id);
                if slot.rail_chips.len() != before {
                    effects.push(EngineEffect::BroadcastPlugins);
                }
                Some(respond_ok(req_id, json!({ "ok": true })))
            }
            HostCall::UiPanelSet {
                id: panel_id,
                title,
                content,
            } => {
                match slot.set_panel(panel_id, content, now, effects) {
                    Ok(()) => {
                        slot.panel_states.insert(
                            panel_id.clone(),
                            PluginPanelState {
                                id: panel_id.clone(),
                                title: title.clone(),
                                content: Value::Null,
                            },
                        );
                        Some(respond_ok(req_id, json!({ "ok": true })))
                    }
                    Err((code, msg)) => Some(respond_err(req_id, &code, msg)),
                }
            }
            HostCall::UiPanelClose { id: panel_id } => {
                slot.close_panel(panel_id, effects);
                Some(respond_ok(req_id, json!({ "ok": true })))
            }
            HostCall::UiComposeInsert { pane, text } => {
                // Words for a person to read and send: bounded, and never sent from here. An empty one is nothing to put.
                let text = cut_at(text, MAX_COMPOSE_BYTES);
                if !text.trim().is_empty() {
                    effects.push(EngineEffect::ComposeInsert { plugin: id.to_string(), pane: *pane, text: text.to_string() });
                }
                Some(respond_ok(req_id, json!({ "ok": true })))
            }
            HostCall::UiOpen { path_or_url } => {
                effects.push(EngineEffect::Log {
                    id: id.to_string(),
                    line: format!("[ui.open] {path_or_url}"),
                });
                Some(respond_ok(req_id, json!({ "ok": true })))
            }
            HostCall::UiPlaceSet { place, data } => match slot.set_place(place, data.as_ref(), now, effects) {
                Ok(()) => Some(respond_ok(req_id, json!({ "ok": true }))),
                Err((code, msg)) => Some(respond_err(req_id, &code, msg)),
            },
            _ => None,
        }
    }

    /// Checks and records whether plugin `id` may spawn another pane right now (2 panes per 10 s cap).
    pub fn check_and_note_spawn(&mut self, id: &str, now: Instant) -> Result<(), String> {
        let Some(slot) = self.slots.get_mut(id) else {
            return Err("unknown plugin".to_string());
        };
        let win = self.budgets.spawn_window;
        while slot
            .spawn_times
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= win)
        {
            slot.spawn_times.pop_front();
        }
        if slot.spawn_times.len() >= self.budgets.max_spawns_per_10s {
            return Err(format!(
                "plugin spawn rate limit reached (max_spawns_per_10s = {} per {}s)",
                self.budgets.max_spawns_per_10s,
                win.as_secs()
            ));
        }
        slot.spawn_times.push_back(now);
        Ok(())
    }

    /// Records that `pane` was started by plugin `id` (so `panes.close` permits closing it or its descendants).
    pub fn note_owned_pane(&mut self, id: &str, pane: u32) {
        if let Some(slot) = self.slots.get_mut(id) {
            slot.owned_panes.insert(pane);
        }
    }

    /// Returns whether `pane` (or one of its ancestors in `ancestors`) was started by plugin `id`. A pane of the plugin that was closed a short while ago
    /// still counts for itself (`closed_panes`): closing it again closes nothing, and that is what the plugin is told.
    pub fn owns_pane(&self, id: &str, pane: u32, ancestors: &[u32]) -> bool {
        let Some(slot) = self.slots.get(id) else {
            return false;
        };
        slot.owned_panes.contains(&pane) || slot.closed_panes.contains(&pane) || ancestors.iter().any(|a| slot.owned_panes.contains(a))
    }

    /// Takes the pane `pane`, which the server has closed, out of what every plugin that started it holds (`b1614`). `heirs` are the panes that were its children
    /// and live on: their chain of parents names a pane that is gone, so what the plugin could close through it it holds by their own numbers now, and a
    /// plugin that never held the pane is given nothing. The number is remembered among the closed panes of each plugin that held it, up to `MOST_CLOSED_PANES`.
    pub fn forget_pane(&mut self, pane: u32, heirs: &[u32]) {
        for slot in self.slots.values_mut() {
            if slot.owned_panes.remove(&pane) {
                slot.owned_panes.extend(heirs.iter().copied());
                slot.closed_panes.push_back(pane);
                if slot.closed_panes.len() > MOST_CLOSED_PANES {
                    slot.closed_panes.pop_front();
                }
            }
        }
    }

    /// Queues or sends a `PluginEvent` to all running plugins that subscribed to its kind in `init`.
    ///
    /// Enforces:
    /// - 250 ms coalescing (`budgets.coalesce_window`) for bursts of `agent_state` on the same pane.
    /// - 20 events/s rate limit (`budgets.max_events_per_sec`) per plugin.
    pub fn notify_event(&mut self, event: &PluginEvent, now: Instant) -> Vec<EngineEffect> {
        let mut effects = Vec::new();
        let kind = event.kind_name();
        let pane_id = event.pane_id();
        let coalesce_win = self.budgets.coalesce_window;
        let max_per_sec = self.budgets.max_events_per_sec;

        for slot in self.slots.values_mut() {
            let Some(run_id) = slot.run_id else {
                continue;
            };
            if slot.init_deadline.is_some() {
                continue;
            }
            if !slot.subscribed_events.iter().any(|s| s == kind) {
                continue;
            }

            if matches!(event, PluginEvent::AgentState { .. }) {
                let due = slot
                    .last_agent_state_sent
                    .get(&pane_id)
                    .map(|last| *last + coalesce_win)
                    .unwrap_or(now);
                if due > now {
                    slot.coalesced_agent_state.insert(pane_id, (due, event.clone()));
                    continue;
                }
                slot.coalesced_agent_state.remove(&pane_id);
                if Self::try_take_event_budget(&mut slot.event_sent_times, max_per_sec, now) {
                    slot.note_agent_state_sent(pane_id, now, coalesce_win);
                    let line = RpcFrame::Request(RpcRequest::notify("event", event)).to_line();
                    effects.push(EngineEffect::SendLine {
                        id: slot.id.clone(),
                        run_id,
                        line,
                    });
                }
            } else if Self::try_take_event_budget(&mut slot.event_sent_times, max_per_sec, now) {
                let line = RpcFrame::Request(RpcRequest::notify("event", event)).to_line();
                effects.push(EngineEffect::SendLine {
                    id: slot.id.clone(),
                    run_id,
                    line,
                });
            }
        }
        effects
    }

    fn try_take_event_budget(times: &mut VecDeque<Instant>, max_per_sec: usize, now: Instant) -> bool {
        while times
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= Duration::from_secs(1))
        {
            times.pop_front();
        }
        if times.len() >= max_per_sec {
            return false;
        }
        times.push_back(now);
        true
    }

    /// Periodic tick: checks `init` and `command` deadlines, flushes coalesced `agent_state` events,
    /// and triggers scheduled 1s/2s backoff restarts.
    pub fn tick(&mut self, now: Instant) -> Vec<EngineEffect> {
        let mut effects = Vec::new();
        let ids: Vec<String> = self.slots.keys().cloned().collect();
        let max_per_sec = self.budgets.max_events_per_sec;
        let coalesce_win = self.budgets.coalesce_window;

        for id in ids {
            // 1. Check init deadline.
            let init_timed_out = self
                .slots
                .get(&id)
                .and_then(|s| s.run_id.zip(s.init_deadline))
                .filter(|(_, deadline)| now >= *deadline)
                .map(|(run_id, _)| run_id);
            if let Some(run_id) = init_timed_out {
                effects.extend(self.fail_plugin(&id, run_id, "init timed out (2000 ms budget)", false, now));
                continue;
            }

            // 2. Check pending command deadlines.
            let cmd_timed_out = self.slots.get(&id).and_then(|s| {
                // While the plugin's question is open a person is being waited for, and the plugin's own clock stands still (`prompts`).
                if s.prompt.is_some() {
                    return None;
                }
                let run_id = s.run_id?;
                let (&rpc_id, &(req_token, ref cmd_id, _deadline)) =
                    s.pending_commands.iter().find(|(_, (_, _, d))| now >= *d)?;
                Some((run_id, rpc_id, req_token, cmd_id.clone()))
            });
            if let Some((run_id, rpc_id, req_token, cmd_id)) = cmd_timed_out {
                if let Some(slot) = self.slots.get_mut(&id) {
                    slot.pending_commands.remove(&rpc_id);
                }
                effects.push(EngineEffect::CommandDone {
                    req_token,
                    result: Err(format!("{ERR_TIMEOUT}: command `{cmd_id}` timed out")),
                });
                effects.extend(self.fail_plugin(
                    &id,
                    run_id,
                    format!("command `{cmd_id}` timed out (2000 ms budget)"),
                    false,
                    now,
                ));
                continue;
            }

            // 2b. Check pending tool deadlines (counts as a plugin failure on 2 consecutive timeouts).
            let tool_timed_out = self.slots.get(&id).and_then(|s| {
                if s.prompt.is_some() {
                    return None;
                }
                let run_id = s.run_id?;
                let (&rpc_id, &(req_token, ref tool_name, _deadline)) =
                    s.pending_tools.iter().find(|(_, (_, _, d))| now >= *d)?;
                Some((run_id, rpc_id, req_token, tool_name.clone()))
            });
            if let Some((run_id, rpc_id, req_token, tool_name)) = tool_timed_out {
                let streak = if let Some(slot) = self.slots.get_mut(&id) {
                    slot.pending_tools.remove(&rpc_id);
                    slot.tool_timeout_streak += 1;
                    slot.tool_timeout_streak
                } else {
                    0
                };
                effects.push(EngineEffect::ToolDone {
                    req_token,
                    result: Err(format!("{id} did not answer in time")),
                });
                if streak >= 2 {
                    if let Some(slot) = self.slots.get_mut(&id) {
                        slot.tool_timeout_streak = 0;
                    }
                    effects.extend(self.fail_plugin(
                        &id,
                        run_id,
                        format!("tool `{tool_name}` timed out twice in a row"),
                        false,
                        now,
                    ));
                    continue;
                }
            }

            // 2c. Check pending cli deadlines.
            let cli_timed_out = self.slots.get(&id).and_then(|s| {
                if s.prompt.is_some() {
                    return None;
                }
                let run_id = s.run_id?;
                let (&rpc_id, &(req_token, ref cli_name, _deadline)) =
                    s.pending_cli.iter().find(|(_, (_, _, d))| now >= *d)?;
                Some((run_id, rpc_id, req_token, cli_name.clone()))
            });
            if let Some((run_id, rpc_id, req_token, cli_name)) = cli_timed_out {
                if let Some(slot) = self.slots.get_mut(&id) {
                    slot.pending_cli.remove(&rpc_id);
                }
                effects.push(EngineEffect::CliDone {
                    req_token,
                    result: Err(format!("{ERR_TIMEOUT}: cli command `{cli_name}` timed out")),
                });
                effects.extend(self.fail_plugin(
                    &id,
                    run_id,
                    format!(
                        "cli command `{cli_name}` timed out ({} ms budget)",
                        self.budgets.call_timeout.as_millis()
                    ),
                    false,
                    now,
                ));
                continue;
            }

            // 3. Check scheduled backoff restart.
            let should_restart = self
                .slots
                .get(&id)
                .is_some_and(|s| s.run_id.is_none() && s.enabled && s.approved && !self.safe_mode && s.restart_at.is_some_and(|at| now >= at));
            if should_restart {
                self.start_slot(&id, now, &mut effects);
                effects.push(EngineEffect::BroadcastPlugins);
                continue;
            }

            // 4. Flush due coalesced `agent_state` events.
            if let Some(slot) = self.slots.get_mut(&id)
                && let Some(run_id) = slot.run_id
            {
                let due_panes: Vec<u32> = slot
                    .coalesced_agent_state
                    .iter()
                    .filter(|(_, (due, _))| now >= *due)
                    .map(|(&pane, _)| pane)
                    .collect();
                for pane in due_panes {
                    if let Some((_, ev)) = slot.coalesced_agent_state.remove(&pane)
                        && Self::try_take_event_budget(&mut slot.event_sent_times, max_per_sec, now)
                    {
                        slot.note_agent_state_sent(pane, now, coalesce_win);
                        let line = RpcFrame::Request(RpcRequest::notify("event", &ev)).to_line();
                        effects.push(EngineEffect::SendLine {
                            id: slot.id.clone(),
                            run_id,
                            line,
                        });
                    }
                }
            }

            // 5. Send the documents of panels that waited for their turn, and drop fences nobody answered.
            if let Some(slot) = self.slots.get_mut(&id) {
                slot.flush_panels(now, &mut effects);
                slot.flush_places(now, &mut effects);
            }

            // 6. Check 20-second post-update watch deadline.
            let watch_outcome = self.slots.get(&id).and_then(|s| {
                let w = s.update_watch.as_ref()?;
                if now >= w.deadline {
                    Some((
                        w.target_rev.clone(),
                        s.status == PluginStatus::Running && w.init_answered,
                    ))
                } else {
                    None
                }
            });
            if let Some((target_rev, ok)) = watch_outcome {
                if let Some(slot) = self.slots.get_mut(&id) {
                    slot.update_watch = None;
                }
                if !ok {
                    if let Some(slot) = self.slots.get_mut(&id) {
                        Self::stop_slot(slot, &mut effects);
                    }
                    self.rollback_updated_slot(
                        &id,
                        &target_rev,
                        "plugin was not Running and answered within 20s of update restart",
                        now,
                        &mut effects,
                    );
                }
            }
        }
        // 7. The asks of a turn's end whose plugin is gone or late.
        effects.extend(self.turn_tick(now));
        // 8. The questions that a person did not answer in time.
        effects.extend(self.prompts_over(now));
        effects
    }

    /// The first moment `tick` has something to do, or `None` when it has nothing to wait for: the same deadlines, under the same conditions
    /// (init, commands, tools and CLI calls, a restart after a backoff, coalesced events, the turn of a panel, fences, opens and the 20-second
    /// watch), so that the supervisor can sleep until then and not look every 25 ms. A deadline that `tick` would let pass (the restart of
    /// a plugin that was turned off, the timeout of one that is not running) is not one here either, or it would wake the supervisor for
    /// nothing, again and again. `now` is the turn of a panel's document that waits though nothing was sent for that panel before: at once.
    pub fn next_due(&self, now: Instant) -> Option<Instant> {
        let mut first: Option<Instant> = None;
        let mut note = |at: Instant| first = Some(first.map_or(at, |before| before.min(at)));
        for slot in self.slots.values() {
            if slot.run_id.is_some() {
                slot.init_deadline.into_iter().for_each(&mut note);
                // While a question is open the plugin's calls have no deadline (`tick` does not look at them): the question's own is the one to wake for.
                match &slot.prompt {
                    Some(open) => note(open.deadline),
                    None => {
                        let calls = slot.pending_commands.values().chain(slot.pending_tools.values()).chain(slot.pending_cli.values());
                        for (_, _, deadline) in calls {
                            note(*deadline);
                        }
                    }
                }
                for (due, _) in slot.coalesced_agent_state.values() {
                    note(*due);
                }
            } else if slot.enabled && slot.approved && !self.safe_mode {
                slot.restart_at.into_iter().for_each(&mut note);
            }
            for flow in slot.panels.values().filter(|flow| flow.held.is_some()) {
                note(flow.last_sent.map_or(now, |at| at + tsp::panel::PANEL_HOLD));
            }
            for flow in slot.places.values().filter(|flow| flow.held.is_some()) {
                note(flow.last_sent.map_or(now, |at| at + PLACE_HOLD));
            }
            for (_, deadline) in slot.fences.values().chain(slot.opens.values()) {
                note(*deadline);
            }
            if let Some(watch) = &slot.update_watch {
                note(watch.deadline);
            }
        }
        self.turn_due().into_iter().for_each(&mut note);
        first
    }

    /// Reloads a plugin after `cursio plugin update` and, when enabled and approved, starts
    /// the 20-second post-restart watch that automatically restores the snapshot on failure.
    pub fn reload_after_update(
        &mut self,
        id: &str,
        disc: DiscoveredPlugin,
        approvals: &ApprovalStore,
        target_rev: &str,
        now: Instant,
    ) -> Vec<EngineEffect> {
        let mut effects = Vec::new();
        let Some(slot) = self.slots.get_mut(id) else {
            return effects;
        };
        slot.dir = disc.dir;
        slot.manifest_sha256 = disc.manifest_sha256;
        slot.run_sha256 = disc.run_sha256.clone();
        slot.manifest = disc.manifest;
        slot.approved = approvals.is_approved(id, slot.manifest_sha256.as_deref(), disc.run_sha256.as_deref());
        slot.last_build = crate::plugin_build::load_build_status(
            &self.data_dir,
            id,
            &slot.dir,
            slot.manifest.as_ref().ok(),
        );
        slot.source_info = read_source_record(&self.data_dir, id);
        slot.update_watch = None;

        if let Err(reason) = &slot.manifest {
            let reason = reason.clone();
            Self::stop_slot(slot, &mut effects);
            self.rollback_updated_slot(id, target_rev, &reason, now, &mut effects);
            return effects;
        }
        if !slot.enabled {
            Self::stop_slot(slot, &mut effects);
            slot.status = PluginStatus::Off;
            effects.push(EngineEffect::BroadcastPlugins);
            return effects;
        }
        if !slot.approved {
            // A manifest or a program whose hash changed is NOT a failure: the plugin is NeedsApproval,
            // runs nothing, and the snapshot stays for rollback.
            Self::stop_slot(slot, &mut effects);
            slot.restart_at = None;
            slot.status = PluginStatus::NeedsApproval;
            effects.push(EngineEffect::BroadcastPlugins);
            return effects;
        }
        if self.safe_mode {
            Self::stop_slot(slot, &mut effects);
            slot.status = PluginStatus::SafeMode;
            effects.push(EngineEffect::BroadcastPlugins);
            return effects;
        }

        Self::stop_slot(slot, &mut effects);
        slot.failure_times.clear();
        slot.restart_at = None;
        self.start_slot(id, now, &mut effects);

        let immediate_fail = self.slots.get(id).and_then(|s| match &s.status {
            PluginStatus::Failed(reason) => Some(reason.clone()),
            _ => None,
        });
        if let Some(reason) = immediate_fail {
            self.rollback_updated_slot(id, target_rev, &reason, now, &mut effects);
            return effects;
        }

        if let Some(slot) = self.slots.get_mut(id) {
            slot.update_watch = Some(UpdateWatch {
                target_rev: target_rev.to_string(),
                started_at: now,
                deadline: now + Duration::from_secs(20),
                init_answered: false,
            });
        }
        effects.push(EngineEffect::BroadcastPlugins);
        effects
    }

    /// Restores the newest snapshot for `id`, records `"rolled back from REV: REASON"` in `source.json`,
    /// and restarts the restored version if the slot is enabled and approved.
    pub fn rollback_updated_slot(
        &mut self,
        id: &str,
        target_rev: &str,
        reason: &str,
        now: Instant,
        effects: &mut Vec<EngineEffect>,
    ) {
        let Some(dir) = self.slots.get(id).map(|s| s.dir.clone()) else {
            return;
        };
        let _ = crate::plugin_install::restore_newest_snapshot_with_reason(
            id,
            &dir,
            &self.data_dir,
            target_rev,
            reason,
        );
        let disc = discover_one(id, &dir);
        let approvals = ApprovalStore::load(&self.data_dir);
        if let Some(slot) = self.slots.get_mut(id) {
            slot.manifest_sha256 = disc.manifest_sha256;
            slot.run_sha256 = disc.run_sha256.clone();
            slot.manifest = disc.manifest;
            slot.approved = approvals.is_approved(id, slot.manifest_sha256.as_deref(), disc.run_sha256.as_deref());
            slot.last_build = crate::plugin_build::load_build_status(
                &self.data_dir,
                id,
                &slot.dir,
                slot.manifest.as_ref().ok(),
            );
            slot.source_info = read_source_record(&self.data_dir, id);
            slot.failure_times.clear();
            slot.restart_at = None;
            slot.update_watch = None;
        }
        let short = crate::plugin_proto::short_rev(target_rev);
        effects.push(EngineEffect::Log {
            id: id.to_string(),
            line: format!("[host] rolled back from {short}: {reason}"),
        });
        let can_start = self
            .slots
            .get(id)
            .is_some_and(|s| s.enabled && s.approved && !self.safe_mode && s.manifest.is_ok());
        if can_start {
            self.start_slot(id, now, effects);
        } else if let Some(slot) = self.slots.get_mut(id) {
            slot.status = if !slot.enabled {
                PluginStatus::Off
            } else if !slot.approved {
                PluginStatus::NeedsApproval
            } else {
                PluginStatus::Off
            };
        }
        effects.push(EngineEffect::BroadcastPlugins);
    }
}

/// Kills a plugin process group with `SIGTERM`, waits up to `grace`, and sends `SIGKILL`.
pub fn kill_process_group(pid: u32, mut child: Option<Child>, grace: Duration) {
    if pid > 0 {
        // The group that `own_group` made for the plugin.
        let _ = crate::os_process::terminate_group(pid as crate::os_process::Pid);
    }
    let deadline = Instant::now() + grace;
    if let Some(ref mut c) = child {
        while Instant::now() < deadline {
            if let Ok(Some(_)) = c.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    } else if pid > 0 {
        std::thread::sleep(grace);
    }
    if pid > 0 {
        // The grace window has expired.
        let _ = crate::os_process::kill_hard_group(pid as crate::os_process::Pid);
    }
    if let Some(mut c) = child {
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// Reads lines from `reader` with a strict per-line byte cap (`max_line_bytes`).
/// If a line exceeds `max_line_bytes` without a newline, returns `Ok(oversized_string)` immediately
/// so the supervisor can enforce the line budget without unbounded allocation.
pub fn read_bounded_line<R: BufRead>(reader: &mut R, max_line_bytes: usize) -> std::io::Result<Option<String>> {
    let mut buf = Vec::new();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if buf.is_empty() {
                return Ok(None);
            }
            return Ok(Some(String::from_utf8_lossy(&buf).into_owned()));
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            buf.extend_from_slice(&available[..=pos]);
            reader.consume(pos + 1);
            return Ok(Some(String::from_utf8_lossy(&buf).into_owned()));
        }
        let len = available.len();
        buf.extend_from_slice(available);
        reader.consume(len);
        if buf.len() > max_line_bytes {
            return Ok(Some(String::from_utf8_lossy(&buf).into_owned()));
        }
    }
}

// ---- Live supervisor (`Setup`, `start`, `Handle`) ---------------------------

/// Backend callbacks into the session server (`src/server.rs`) or a test rig.
pub trait HostBackend: Send + Sync + 'static {
    /// Executes a reverse RPC call (`panes.*`, `agents.*`) on the session server.
    fn handle_call(&self, plugin_id: &str, call: HostCall) -> Result<Value, (String, String)>;
    /// Returns ancestor pane IDs (parent, grandparent, ...) of `pane` for `panes.close` ownership checks.
    fn pane_ancestors(&self, _pane: u32) -> Vec<u32> {
        Vec::new()
    }
    /// Broadcasts `Reply::Plugins` to connected windows whenever the plugin list or status changes.
    fn broadcast_plugins(&self, plugins: Vec<PluginSummary>);
    /// Broadcasts `Reply::PluginToast` to connected windows.
    fn broadcast_toast(&self, plugin: String, level: String, title: String, sub: Option<String>);
    /// The same with the action that the message offers. A backend that has no way to say one tells the message as it was, without it.
    fn broadcast_toast_action(&self, plugin: String, level: String, title: String, sub: Option<String>, _action: Option<crate::plugin_proto::ToastAction>) {
        self.broadcast_toast(plugin, level, title, sub);
    }
    /// Reads the current enabled plugin IDs (`[plugins] enabled`) and `[plugin.<id>]` tables from `config.toml`.
    fn load_config(&self) -> (HashSet<String>, BTreeMap<String, PluginUserConfig>);
    /// The same, only where the file was read to its end: None for a file that a person is in the middle of typing, which `load_config` takes for the defaults, and the host stops no plugin
    /// and takes no link away for a word that nobody said (b4838). A backend that cannot tell reads it as `load_config` does.
    fn read_config(&self) -> Option<(HashSet<String>, BTreeMap<String, PluginUserConfig>)> {
        Some(self.load_config())
    }
    /// Persists `[plugins] enabled` in `config.toml` via `config_edit`.
    fn set_enabled_in_config(&self, id: &str, enabled: bool) -> Result<(), String>;
    /// Takes everything `config.toml` says of a plugin out when it is removed: its id in `[plugins] enabled` and its `[plugin.<id>]` table.
    fn forget_in_config(&self, _id: &str) -> Result<(), String> {
        Ok(())
    }
    /// Persists `[plugin.<id>] <key> = <value>` in `config.toml` via `config_edit`.
    fn set_setting_in_config(&self, id: &str, key: &str, value: &Value) -> Result<(), String>;
    /// Tells every window what a plugin's panel now holds (`Reply::PluginSurface`), and keeps it for a window that joins later.
    fn broadcast_panel(&self, _plugin: String, _panel: String, _news: tsp::Native) {}
    /// A plugin's panel is gone: tells every window, and forgets what was kept.
    fn close_panel(&self, _plugin: String, _panel: String) {}
    /// Passes the answer to a fence to the window that asked (`token` is what the request was given).
    fn fence_done(&self, _token: u64, _result: Result<tsp::Native, String>) {}
    /// Passes the answer to an `open` to the window that asked (`token` is what the request was given).
    fn open_done(&self, _token: u64, _result: Result<tsp::Native, String>) {}
    /// Tells every window that a plugin put words on the composer line of the chat in `pane`.
    fn compose_insert(&self, _plugin: String, _pane: u32, _text: String) {}
    /// What the plugins that check turns said of the turn end that was asked about as `token` (`Handle::check_turn`): the strictest answer, or a
    /// pass. It comes once for each ask, from the host's own thread, and a backend must not wait on anything there.
    fn turn_checked(&self, _token: u64, _outcome: crate::turn_check::Outcome) {}
    /// Tells every window what a plugin put in a place of the window (`chip` of none: it took it away), and keeps it for a window that joins later.
    fn place_set(&self, _plugin: String, _place: String, _chip: Option<PlaceChip>) {}
    /// A plugin asks a person (`ui.input`, `ui.pick`): shows question `number` in the windows that can draw one. `Err` says at once why there is no one to ask (no window is attached, or none is
    /// new enough), and the plugin is answered with it. A backend that has no windows says it cannot. Called from the host's own thread: it sends and does not wait for an answer.
    fn prompt_open(&self, _plugin: &str, _number: u64, _spec: &crate::plugin_proto::prompt::PromptSpec) -> Result<(), crate::plugin_proto::prompt::PromptReason> {
        Err(crate::plugin_proto::prompt::PromptReason::Unsupported)
    }
    /// Question `number` ended with no answer from a window (it timed out, its plugin stopped, or no window could be asked): the windows that show it close it.
    fn prompt_close(&self, _number: u64) {}
}

/// Configuration for starting a live plugin host supervisor thread.
pub struct Setup {
    pub plugins_dir: PathBuf,
    pub data_dir: PathBuf,
    pub sock_path: PathBuf,
    pub machine: Option<String>,
    pub safe_mode: bool,
    pub budgets: Budgets,
    pub backend: Box<dyn HostBackend>,
}

enum ControlMsg {
    List(Sender<Vec<PluginSummary>>),
    SetEnabled {
        id: String,
        enabled: bool,
        from_pane: bool,
        via: String,
        /// The pin of the folder as the person was shown it (`PluginSummary::pin`), when the one who asks says so: the turn-on is for that folder and no other (`listed::refusal_of_pin`).
        reviewed: Option<String>,
        reply: Sender<Result<Vec<PluginSummary>, String>>,
    },
    Reload {
        id: String,
        reply: Sender<Result<Vec<PluginSummary>, String>>,
    },
    ReloadAfterUpdate {
        id: String,
        target_rev: String,
        reply: Sender<Vec<PluginSummary>>,
    },
    RunCommand {
        id: String,
        command: String,
        pane: Option<u32>,
        reply: Sender<Result<CommandResult, String>>,
    },
    SetSetting {
        id: String,
        key: String,
        value: Value,
        reply: Sender<Result<Vec<PluginSummary>, String>>,
    },
    NotifyEvent(PluginEvent),
    StdoutLine {
        id: String,
        run_id: u64,
        line: String,
    },
    StdoutEof {
        id: String,
        run_id: u64,
    },
    Stop,
    CallTool {
        id: String,
        tool: String,
        arguments: Value,
        reply: Sender<Result<ToolCallResult, String>>,
    },
    RunCli {
        id: String,
        name: String,
        args: Vec<String>,
        reply: Sender<Result<CliCallResult, String>>,
    },
    ListTools(Sender<Vec<PluginListedTool>>),
    PanelInput {
        id: String,
        panel: String,
        input: tsp::Input,
    },
    Fence {
        id: String,
        lang: String,
        code: String,
        token: u64,
    },
    Open {
        id: String,
        opener: String,
        path: String,
        pane: Option<u32>,
        token: u64,
    },
    Remove {
        id: String,
        from_pane: bool,
        reply: Sender<Result<Vec<PluginSummary>, String>>,
    },
    CheckTurn {
        token: u64,
        params: TurnCheckParams,
    },
    /// The server closed `pane`; `heirs` are the panes that were its children and are still open (`Engine::forget_pane`).
    PaneClosed {
        pane: u32,
        heirs: Vec<u32>,
    },
    /// A window answered question `number` (`Engine::prompt_answered`); the server passes on the first answer only.
    PromptAnswered {
        number: u64,
        answer: crate::plugin_proto::prompt::PromptAnswer,
    },
    /// Question `number` can have no answer from a window for a reason of the server's (the last window that could answer went away): the plugin is answered with `reason`.
    PromptUnasked {
        number: u64,
        reason: crate::plugin_proto::prompt::PromptReason,
    },
}

/// The end of `Handle::recording` that a test reads.
#[cfg(test)]
pub(crate) struct ClosesSent(mpsc::Receiver<ControlMsg>);

#[cfg(test)]
impl ClosesSent {
    /// The panes that the server said it closed since this was last asked, in order, each with the children that were still open: `(pane, heirs)`.
    pub(crate) fn closes(&self) -> Vec<(u32, Vec<u32>)> {
        self.0.try_iter().filter_map(|msg| match msg {
            ControlMsg::PaneClosed { pane, heirs } => Some((pane, heirs)),
            _ => None,
        }).collect()
    }

    /// What the server said of the questions that plugins ask since this was last asked, in order: the question's number with the answer that a window gave (`Ok`), or the reason that the
    /// server gave for there being none (`Err`).
    pub(crate) fn prompts(&self) -> Vec<(u64, Result<crate::plugin_proto::prompt::PromptAnswer, crate::plugin_proto::prompt::PromptReason>)> {
        self.0.try_iter().filter_map(|msg| match msg {
            ControlMsg::PromptAnswered { number, answer } => Some((number, Ok(answer))),
            ControlMsg::PromptUnasked { number, reason } => Some((number, Err(reason))),
            _ => None,
        }).collect()
    }
}

/// How long the list of plugins is waited for before the host is taken to be busy (`Handle::try_list`).
const LIST_WAIT: Duration = Duration::from_secs(3);

struct LiveProcess {
    run_id: u64,
    pid: u32,
    child: Child,
    stdin_tx: SyncSender<String>,
    write_started: Arc<Mutex<Option<Instant>>>,
    queue_full_since: Option<Instant>,
    /// How many lines of this process's output wait for the supervisor; its reader waits for room at `MAX_WAITING_LINES`, and is told that the process is gone when this is let go of.
    room: waiting::Gate,
}

/// Handle to the running plugin host thread inside the session server.
#[derive(Clone)]
pub struct Handle {
    tx: Sender<ControlMsg>,
    /// How many plugins check turns, as the supervisor last counted (`Engine::checkers`): read without a round trip.
    checkers: Arc<std::sync::atomic::AtomicUsize>,
}

impl Handle {
    /// Returns the current `PluginSummary` list for all discovered plugins; none when the host does not answer (`try_list`), for a caller that has nothing better to do with that.
    #[cfg(test)]
    pub fn list(&self) -> Vec<PluginSummary> {
        self.try_list().unwrap_or_default()
    }

    /// The list of plugins, or `None` when the host did not answer: it has ended, or it was too busy to say in `LIST_WAIT`. A list of no plugins is an answer, and a caller that tells a window what is
    /// installed must not make it of a host that said nothing (b4915): a window that was told it shows no plugin at all until the next change.
    pub fn try_list(&self) -> Option<Vec<PluginSummary>> {
        self.try_list_within(LIST_WAIT)
    }

    /// The same, waiting `wait` for the answer.
    pub(crate) fn try_list_within(&self, wait: Duration) -> Option<Vec<PluginSummary>> {
        let (tx, rx) = mpsc::channel();
        self.tx.send(ControlMsg::List(tx)).ok()?;
        rx.recv_timeout(wait).ok()
    }

    /// Enables or disables a plugin for a caller that says nothing of what it was given for, as a window or a command of the build before the pin does: refuses enabling when `from_pane` is true, holds a window to
    /// the list that the host last gave it and the command line to nothing (`listed`).
    #[cfg(test)]
    pub fn set_enabled(&self, id: &str, enabled: bool, from_pane: bool, via: &str) -> Result<Vec<PluginSummary>, String> {
        self.set_enabled_reviewed(id, enabled, from_pane, via, None)
    }

    /// Enables or disables a plugin. Refuses enabling when `from_pane` is true. `reviewed` is the pin of the folder as the person was shown it (`PluginSummary::pin`, `DiscoveredPlugin::pin`), and a plugin whose
    /// folder is not that one now is not turned on, whichever list the host gave since; without it the yes is held as `listed` says.
    pub fn set_enabled_reviewed(&self, id: &str, enabled: bool, from_pane: bool, via: &str, reviewed: Option<&str>) -> Result<Vec<PluginSummary>, String> {
        if enabled && from_pane {
            return Err("only a person outside an agent pane may turn a plugin on".to_string());
        }
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(ControlMsg::SetEnabled {
                id: id.to_string(),
                enabled,
                from_pane,
                via: via.to_string(),
                reviewed: reviewed.map(str::to_string),
                reply: tx,
            })
            .map_err(|_| "plugin host is not running".to_string())?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| "plugin host timed out".to_string())?
    }

    /// Takes a plugin away for good: it is stopped, forgotten by the config, and its approval, data and folder are deleted (`remove`).
    /// Refused when `from_pane` is true, as turning one on is. Answers with the list that is left. The wait is long: the plugin is given
    /// its shutdown grace before its folder goes.
    pub fn remove(&self, id: &str, from_pane: bool) -> Result<Vec<PluginSummary>, String> {
        if from_pane {
            return Err("only a person outside an agent pane may remove a plugin".to_string());
        }
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(ControlMsg::Remove { id: id.to_string(), from_pane, reply: tx })
            .map_err(|_| "plugin host is not running".to_string())?;
        rx.recv_timeout(Duration::from_secs(60)).map_err(|_| "plugin host timed out".to_string())?
    }

    /// Reloads an enabled, approved plugin.
    pub fn reload(&self, id: &str) -> Result<Vec<PluginSummary>, String> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(ControlMsg::Reload {
                id: id.to_string(),
                reply: tx,
            })
            .map_err(|_| "plugin host is not running".to_string())?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| "plugin host timed out".to_string())?
    }

    /// Invokes a command declared by a running plugin.
    pub fn run_command(&self, id: &str, command: &str, pane: Option<u32>) -> Result<CommandResult, String> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(ControlMsg::RunCommand {
                id: id.to_string(),
                command: command.to_string(),
                pane,
                reply: tx,
            })
            .map_err(|_| "plugin host is not running".to_string())?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| format!("{ERR_TIMEOUT}: command `{command}` timed out"))?
    }

    /// Returns the active MCP tools declared by all enabled, `Running` plugins.
    pub fn list_tools(&self) -> Vec<PluginListedTool> {
        let (tx, rx) = mpsc::channel();
        if self.tx.send(ControlMsg::ListTools(tx)).is_err() {
            return Vec::new();
        }
        rx.recv_timeout(Duration::from_secs(3)).unwrap_or_default()
    }

    /// Invokes an MCP tool declared by a running plugin (`[[tools]]`).
    pub fn call_tool(&self, id: &str, tool: &str, arguments: Value) -> Result<ToolCallResult, String> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(ControlMsg::CallTool {
                id: id.to_string(),
                tool: tool.to_string(),
                arguments,
                reply: tx,
            })
            .map_err(|_| "plugin host is not running".to_string())?;
        rx.recv_timeout(Duration::from_millis(MAX_TOOL_TIMEOUT_MS + 2_000))
            .map_err(|_| format!("{id} did not answer in time"))?
    }

    /// Invokes a CLI subcommand declared by a running plugin (`[[cli]]`).
    pub fn run_cli(&self, id: &str, name: &str, args: Vec<String>) -> Result<CliCallResult, String> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(ControlMsg::RunCli {
                id: id.to_string(),
                name: name.to_string(),
                args,
                reply: tx,
            })
            .map_err(|_| "plugin host is not running".to_string())?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| format!("{ERR_TIMEOUT}: cli command `{name}` timed out"))?
    }

    /// Updates a setting in `[plugin.<id>]` and notifies the plugin.
    pub fn set_setting(&self, id: &str, key: &str, value: Value) -> Result<Vec<PluginSummary>, String> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(ControlMsg::SetSetting {
                id: id.to_string(),
                key: key.to_string(),
                value,
                reply: tx,
            })
            .map_err(|_| "plugin host is not running".to_string())?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| "plugin host timed out".to_string())?
    }

    /// Sends a server event (`pane_started`, `pane_exited`, `agent_state`, etc.) to subscribed plugins.
    pub fn notify_event(&self, event: PluginEvent) {
        let _ = self.tx.send(ControlMsg::NotifyEvent(event));
    }

    /// Tells the host that the server closed `pane`, and which of its children are still open (`heirs`): what the plugins hold of it is let go
    /// (`Engine::forget_pane`). Nothing comes back, and a host that has ended is not told.
    pub fn pane_closed(&self, pane: u32, heirs: Vec<u32>) {
        let _ = self.tx.send(ControlMsg::PaneClosed { pane, heirs });
    }

    /// A handle that no host serves, for a test of what the server says to the host: the other end gives back, in order, what was said.
    /// No plugin of it checks turns (`checkers` is 0, as a host that has just started counts), so a turn that ends in such a test is never held.
    #[cfg(test)]
    pub(crate) fn recording() -> (Handle, ClosesSent) {
        let (tx, rx) = mpsc::channel();
        (Handle { tx, checkers: Arc::new(std::sync::atomic::AtomicUsize::new(0)) }, ClosesSent(rx))
    }

    /// Reloads a plugin after `cursio plugin update` and activates the 20-second health watch.
    pub fn reload_after_update(&self, id: &str, target_rev: &str) -> Vec<PluginSummary> {
        let (tx, rx) = mpsc::channel();
        if self
            .tx
            .send(ControlMsg::ReloadAfterUpdate {
                id: id.to_string(),
                target_rev: target_rev.to_string(),
                reply: tx,
            })
            .is_err()
        {
            return Vec::new();
        }
        rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default()
    }

    /// Stops all running plugins and terminates the supervisor thread.
    pub fn shutdown(&self) {
        let _ = self.tx.send(ControlMsg::Stop);
    }

    /// Passes what the person did in a plugin's panel on to the plugin (`input { panel, input }`).
    pub fn panel_input(&self, id: &str, panel: &str, input: tsp::Input) {
        let _ = self.tx.send(ControlMsg::PanelInput { id: id.to_string(), panel: panel.to_string(), input });
    }

    /// Asks a plugin to draw a fence; the answer, or why there is none, is `HostBackend::fence_done(token, ..)`. False when the
    /// host is not running, which is the one case where nothing will be said.
    pub fn fence(&self, id: &str, lang: &str, code: &str, token: u64) -> bool {
        self.tx.send(ControlMsg::Fence { id: id.to_string(), lang: lang.to_string(), code: code.to_string(), token }).is_ok()
    }

    /// A person answered question `number` of a plugin (`ui.input`, `ui.pick`), in a window; the plugin is answered with it. False when the host is not running.
    pub fn prompt_answer(&self, number: u64, answer: crate::plugin_proto::prompt::PromptAnswer) -> bool {
        self.tx.send(ControlMsg::PromptAnswered { number, answer }).is_ok()
    }

    /// Question `number` of a plugin cannot be answered by a window any more (`reason`: no window is attached): the plugin is answered with it. False when the host is not running.
    pub fn prompt_unasked(&self, number: u64, reason: crate::plugin_proto::prompt::PromptReason) -> bool {
        self.tx.send(ControlMsg::PromptUnasked { number, reason }).is_ok()
    }

    /// Asks a plugin to open a file by one of its openers; the answer, or why there is none, is `HostBackend::open_done(token, ..)`.
    /// False when the host is not running, which is the one case where nothing will be said.
    pub fn open(&self, id: &str, opener: &str, path: &str, pane: Option<u32>, token: u64) -> bool {
        self.tx.send(ControlMsg::Open { id: id.to_string(), opener: opener.to_string(), path: path.to_string(), pane, token }).is_ok()
    }

    /// How many plugins check a turn at its end now: a server that finds none ends the turn as it always did, with no waiting.
    pub fn checkers(&self) -> usize {
        self.checkers.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Asks the plugins that check turns about a turn that ended: all of them at once, two seconds at most; the strictest answer is
    /// `HostBackend::turn_checked(token, ..)`, once, whatever happens (a pass where nobody answers). False when the host is not running, which is the
    /// one case where nothing will be said.
    pub fn check_turn(&self, token: u64, params: TurnCheckParams) -> bool {
        self.tx.send(ControlMsg::CheckTurn { token, params }).is_ok()
    }
}

/// What a test of the server plays the plugin host with: a handle with no supervisor behind it, which says that `checkers` plugins check turns and lets
/// the test read what the server asked of them, in the order it asked. The test answers by calling `Server::turn_check_done`.
#[cfg(test)]
pub(crate) struct StandIn {
    asked: Receiver<ControlMsg>,
}

#[cfg(test)]
impl StandIn {
    pub(crate) fn new(checkers: usize) -> (Handle, StandIn) {
        let (tx, asked) = mpsc::channel();
        (Handle { tx, checkers: Arc::new(std::sync::atomic::AtomicUsize::new(checkers)) }, StandIn { asked })
    }

    /// The turn ends that the server asked about since the last look: the token it gave and what the plugins would be asked.
    pub(crate) fn asked(&self) -> Vec<(u64, TurnCheckParams)> {
        self.asked
            .try_iter()
            .filter_map(|message| match message {
                ControlMsg::CheckTurn { token, params } => Some((token, params)),
                _ => None,
            })
            .collect()
    }
}

static SAFE_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Enables or disables process-wide plugin safe mode (`--safe`).
pub fn set_safe_mode(on: bool) {
    SAFE_MODE.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Returns whether safe mode (`--safe` or `CURSIO_SAFE=1`) is active for this process.
pub fn is_safe_mode() -> bool {
    safe_mode_from(SAFE_MODE.load(std::sync::atomic::Ordering::Relaxed), std::env::var("CURSIO_SAFE").ok().as_deref())
}

fn safe_mode_from(flag: bool, value: Option<&str>) -> bool {
    flag || value.is_some_and(|v| matches!(v.trim(), "1" | "true" | "yes"))
}

/// Current unix timestamp in milliseconds.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Starts the live plugin supervisor thread.
pub fn start(setup: Setup) -> Handle {
    let (tx, rx) = mpsc::channel();
    let tx_loop = tx.clone();
    let checkers = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = checkers.clone();
    std::thread::Builder::new()
        .name("cursio-plugin-host".to_string())
        .spawn(move || run_supervisor(setup, rx, tx_loop, counted))
        .expect("spawn cursio-plugin-host thread");
    Handle { tx, checkers }
}

#[derive(Default)]
struct PendingReplies {
    commands: BTreeMap<u64, Sender<Result<CommandResult, String>>>,
    tools: BTreeMap<u64, Sender<Result<ToolCallResult, String>>>,
    cli: BTreeMap<u64, Sender<Result<CliCallResult, String>>>,
}

/// How often the supervisor looks at the plugin folders for a manifest that was edited on disk.
const RESYNC_EVERY: Duration = Duration::from_secs(2);

#[cfg(test)]
thread_local! {
    /// How often the supervisor that runs on this thread looks at the plugin folders, when a test has put a period here (`wait_tests`).
    static RESYNC: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// `RESYNC_EVERY`, and in a test build what a test that runs a host on a thread of its own asked for: a host that slept through a deadline to
/// its next resync is told from one that was only slow by a resync that is far beyond what a loaded machine can add to a wait.
fn resync_every() -> Duration {
    #[cfg(test)]
    if let Some(every) = RESYNC.with(std::cell::Cell::get) {
        return every;
    }
    RESYNC_EVERY
}

/// How often the supervisor looks at what nobody tells it of, while there is something to look at: a plugin process that has ended while
/// its output is still held open by a program it started, a write to a plugin that is stuck, a plugin's source that was edited
/// (`watch = true`). It is also how soon a deadline that was not met by a look is looked at again.
const LOOK_EVERY: Duration = Duration::from_millis(25);

/// What the supervisor owes the clock, when no request and no word from a plugin comes to wake it (see `wait_for`).
struct Owed {
    /// When the plugin folders are looked at again.
    resync_at: Instant,
    /// The first deadline of the engine (`Engine::next_due`).
    engine_at: Option<Instant>,
    /// Whether there is something that nobody announces: a plugin process is alive (its end with the output held open, a stuck write and
    /// its memory are looked at here and told by nothing), or a watcher of a plugin's source is on.
    watching: bool,
}

/// How long the supervisor waits for a message before it looks again: until the first of what it owes. A host with no plugin waits for its
/// resync, two seconds, where it used to wake forty times a second to find nothing. A message (a request, what a plugin said, the end of
/// a plugin's output) wakes it by itself and is answered at once, as it was. A deadline of the engine that is ahead is waited for exactly;
/// one that is already behind was not met by the look that has just been made, and is looked at again after `LOOK_EVERY`, as it was before,
/// so that a deadline that nothing can meet never makes the host spin.
fn wait_for(now: Instant, owed: &Owed) -> Duration {
    let mut wait = owed.resync_at.saturating_duration_since(now);
    if let Some(at) = owed.engine_at {
        wait = wait.min(if at > now { at - now } else { LOOK_EVERY });
    }
    if owed.watching {
        wait = wait.min(LOOK_EVERY);
    }
    wait
}

#[cfg(test)]
thread_local! {
    /// Where the supervisor that runs on this thread counts its rounds, when a test has put a counter here (`wait_tests`).
    static ROUNDS: std::cell::RefCell<Option<Arc<std::sync::atomic::AtomicUsize>>> = const { std::cell::RefCell::new(None) };
}

/// The first look at the files of the plugins that are turned on (`ApprovalStore::look_at_files`): an approval that has no digest of them
/// yet (one written before they were pinned, or given before the program was built) takes them as they are. A plugin that is being built
/// is left for after its build, for what a build has half written is not the program. Saves the table when it wrote a record, and says
/// whether it did.
fn first_look(engine: &Engine, approvals: &mut ApprovalStore, discovered: &[DiscoveredPlugin], enabled: &HashSet<String>, data_dir: &Path) -> bool {
    let mut wrote = false;
    for disc in discovered {
        let building = engine.slots.get(&disc.id).is_some_and(|slot| matches!(slot.status, PluginStatus::Building));
        if enabled.contains(&disc.id) && !building {
            wrote |= approvals.look_at_files(&disc.id, disc.manifest_sha256.as_deref(), disc.run_sha256.as_deref());
        }
    }
    if wrote {
        let _ = approvals.save(data_dir);
    }
    wrote
}

fn run_supervisor(setup: Setup, rx: Receiver<ControlMsg>, self_tx: Sender<ControlMsg>, checkers: Arc<std::sync::atomic::AtomicUsize>) {
    let mut engine = Engine::new(
        setup.budgets.clone(),
        setup.data_dir.clone(),
        setup.machine.clone(),
        setup.safe_mode,
    );
    let mut approvals = ApprovalStore::load(&setup.data_dir);
    let mut procs: BTreeMap<String, LiveProcess> = BTreeMap::new();
    let mut watchers: BTreeMap<String, crate::plugin_build::HostPluginWatcher> = BTreeMap::new();
    let mut pending_cmd_replies = PendingReplies::default();
    let mut next_req_token: u64 = 1;
    let mut last_mem_poll = Instant::now();
    let mut last_resync = Instant::now();

    // The built-in `cursio` skill that an older Cursio put in the library is brought up to today's text once, as the host starts (fix164, A6): the
    // copy was written when the person first linked it and nothing wrote it again, though agents read it through their links.
    let _ = crate::library::Library::at(setup.data_dir.join("library")).refresh_builtin_skill();

    let resync_all = |engine: &mut Engine,
                      approvals: &mut ApprovalStore,
                      setup: &Setup,
                      now: Instant|
     -> Vec<EngineEffect> {
        // A config that cannot be read to its end is left as it is: what runs keeps running and the links of the skills stay, until the file is whole again (b4838).
        let Some((enabled, user_configs)) = setup.backend.read_config() else {
            return Vec::new();
        };
        let discovered = crate::plugin_included::Roots::of(&setup.plugins_dir).discover();
        first_look(engine, approvals, &discovered, &enabled, &setup.data_dir);
        let lib = crate::library::Library::at(setup.data_dir.join("library"))
            .with_plugins(&setup.plugins_dir, enabled.iter().cloned());
        let _ = crate::library_skills::prune_disabled_plugin_skills(&lib, &crate::library::Folders::current());
        engine.sync(discovered, &enabled, approvals, &user_configs, now)
    };

    let init_effects = resync_all(&mut engine, &mut approvals, &setup, Instant::now());
    apply_effects(
        init_effects,
        &mut engine,
        &mut procs,
        &mut pending_cmd_replies,
        &setup,
        &self_tx,
        Instant::now(),
    );

    loop {
        #[cfg(test)]
        ROUNDS.with(|rounds| {
            if let Some(count) = &*rounds.borrow() {
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
        });
        let looked = Instant::now();
        let owed = Owed {
            resync_at: last_resync + resync_every(),
            engine_at: engine.next_due(looked),
            watching: !procs.is_empty() || !watchers.is_empty(),
        };
        let msg = rx.recv_timeout(wait_for(looked, &owed));
        let now = Instant::now();

        match msg {
            Ok(ControlMsg::Stop) => {
                for (_, proc) in std::mem::take(&mut procs) {
                    kill_process_group(proc.pid, Some(proc.child), setup.budgets.kill_grace);
                }
                break;
            }
            Ok(ControlMsg::List(reply)) => {
                // Refresh discovery if any plugin folder changed on disk.
                let effects = resync_all(&mut engine, &mut approvals, &setup, now);
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                let _ = reply.send(engine.summaries());
            }
            Ok(ControlMsg::SetEnabled {
                id,
                enabled,
                from_pane,
                via,
                reviewed,
                reply,
            }) => {
                if enabled && from_pane {
                    let _ = reply.send(Err(
                        "only a person outside an agent pane may turn a plugin on".to_string(),
                    ));
                    continue;
                }
                let discovered = crate::plugin_included::Roots::of(&setup.plugins_dir).discover();
                let Some(disc) = discovered.iter().find(|d| d.id == id) else {
                    let _ = reply.send(Err(format!("no plugin is called `{id}`")));
                    continue;
                };
                // What the table held of this plugin before the turn-on wrote its approval, kept so that a turn-on that does not complete can put it back.
                let mut earlier: Option<Option<ApprovalRecord>> = None;
                if enabled {
                    if let Err(reason) = &disc.manifest {
                        let _ = reply.send(Err(format!("plugin `{id}` has an invalid manifest ({reason})")));
                        continue;
                    }
                    // A plugin that needs a newer Cursio, or whose SDK stamp is bad, is refused before anything is written: no approval, no config.
                    if let Ok(manifest) = &disc.manifest
                        && let Some(refusal) = needs::turn_on_refusal(manifest, &disc.dir, needs::RUNNING)
                    {
                        let _ = reply.send(Err(refusal));
                        continue;
                    }
                    // A yes is for the folder that the person was shown. One that says which (`reviewed`, the pin of the card or of the lines that were read) is held to that folder as it is now, whatever the host
                    // listed since: a look that a refusal makes would otherwise make the next yes for the new files as good as one that was read. One that says nothing is an older Cursio's, which a window asks
                    // on the list that the host last gave it, so its yes is for the plugin as that list had it, and the command line reads the folder itself and holds it to what it read (`listed`). A folder that
                    // was written again since is looked at again at once, so that every window shows what is there, and is not approved on the yes.
                    let now_look = listed::Look { manifest: disc.manifest_sha256.as_deref(), run: disc.run_sha256.as_deref() };
                    let stale = if crate::plugin_included::holds(&disc.dir) {
                        None
                    } else if let Some(reviewed) = reviewed.as_deref() {
                        listed::refusal_of_pin(&id, reviewed, now_look)
                    } else if via == "window" {
                        engine.slots.get(&id).and_then(|slot| {
                            let was = listed::Look { manifest: slot.manifest_sha256.as_deref(), run: slot.run_sha256.as_deref() };
                            listed::refusal(&id, was, now_look)
                        })
                    } else {
                        None
                    };
                    if let Some(words) = stale {
                        let effects = resync_all(&mut engine, &mut approvals, &setup, now);
                        apply_effects(effects, &mut engine, &mut procs, &mut pending_cmd_replies, &setup, &self_tx, now);
                        let _ = reply.send(Err(words));
                        continue;
                    }
                    // A plugin that comes with the app has the app's own record of it, so nothing is written for the person's turning it on.
                    if let Some(sha) = disc.manifest_sha256.as_ref().filter(|_| !crate::plugin_included::holds(&disc.dir)) {
                        let now_secs = now_ms() / 1000;
                        earlier = Some(approvals.plugins.get(&id).cloned());
                        approvals.approve(&id, sha, &via, now_secs);
                        // The person turns on the program that is there now: its files are pinned with the manifest, at once.
                        approvals.look_at_files(&id, Some(sha), disc.run_sha256.as_deref());
                        if let Err(e) = approvals.save(&setup.data_dir) {
                            // What is not on the disk is not approved: the table that this host holds goes back to what the file has.
                            approvals.put_back(&id, earlier.take().flatten());
                            let _ = reply.send(Err(format!("failed to save approval: {}", crate::io_words::why(&e))));
                            continue;
                        }
                    }
                    // Clear any prior failure circuit-breaker or failed-build state on explicit enable.
                    let status_path = crate::plugin_build::build_status_path(&setup.data_dir, &id);
                    if let Ok(raw) = std::fs::read_to_string(&status_path)
                        && let Ok(st) = serde_json::from_str::<BuildStatus>(&raw)
                        && !st.ok
                    {
                        let _ = std::fs::remove_file(&status_path);
                    }
                    if let Some(slot) = engine.slots.get_mut(&id) {
                        slot.failure_times.clear();
                        slot.restart_at = None;
                        if slot.last_build.as_ref().is_some_and(|b| !b.ok) {
                            slot.last_build = None;
                        }
                        if matches!(slot.status, PluginStatus::Failed(_)) {
                            slot.status = PluginStatus::Off;
                        }
                    }
                }
                if let Err(e) = setup.backend.set_enabled_in_config(&id, enabled) {
                    // A turn-on that was not written down is not a turn-on: the approval that it gave is taken back, so that nothing starts on it later.
                    if let Some(before) = earlier.take() {
                        approvals.put_back(&id, before);
                        let _ = approvals.save(&setup.data_dir);
                    }
                    let _ = reply.send(Err(e));
                    continue;
                }
                if !enabled {
                    let _ = crate::library_skills::forget_plugin_skills(
                        &crate::library::Library::current(),
                        &crate::library::Folders::current(),
                        &id,
                    );
                }
                let effects = resync_all(&mut engine, &mut approvals, &setup, now);
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                let _ = reply.send(Ok(engine.summaries()));
            }
            Ok(ControlMsg::Remove { id, from_pane, reply }) => {
                if from_pane {
                    let _ = reply.send(Err("only a person outside an agent pane may remove a plugin".to_string()));
                    continue;
                }
                if !is_valid_plugin_id(&id) {
                    let _ = reply.send(Err(format!("`{id}` is not a valid plugin id")));
                    continue;
                }
                if let Some(refusal) = crate::plugin_included::Roots::of(&setup.plugins_dir).removal_refusal(&id) {
                    let _ = reply.send(Err(refusal));
                    continue;
                }
                let (enabled, settings) = setup.backend.load_config();
                let held = remove::Kept {
                    settings: enabled.contains(&id) || settings.contains_key(&id),
                    ..remove::kept(&setup.plugins_dir, &setup.data_dir, &id, &approvals)
                };
                if !held.anything() {
                    let _ = reply.send(Err(format!("no plugin is called `{id}`")));
                    continue;
                }
                // Nothing may bring it back by itself: the config forgets it first, so that the look below stops it and nothing starts it
                // again, and the folder, which the list is made of, goes last.
                if let Err(why) = setup.backend.forget_in_config(&id) {
                    let _ = reply.send(Err(format!("plugin host could not remove `{id}`: {why}")));
                    continue;
                }
                let effects = resync_all(&mut engine, &mut approvals, &setup, now);
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                // The links of its skills are found by where they point, so they go while the folder is there.
                let _ = crate::library_skills::forget_plugin_skills(
                    &crate::library::Library::current(),
                    &crate::library::Folders::current(),
                    &id,
                );
                let taken = remove::remove_files(&setup.plugins_dir, &setup.data_dir, &id, &mut approvals);
                let effects = resync_all(&mut engine, &mut approvals, &setup, now);
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                let _ = match taken {
                    Ok(_) => reply.send(Ok(engine.summaries())),
                    Err(why) => reply.send(Err(format!("plugin host could not remove `{id}`: {why}"))),
                };
            }
            Ok(ControlMsg::Reload { id, reply }) => {
                let sync_effects = resync_all(&mut engine, &mut approvals, &setup, now);
                apply_effects(
                    sync_effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                let disc = discover_one(&id, &crate::plugin_included::Roots::of(&setup.plugins_dir).folder(&id));
                match engine.reload(&id, disc, &approvals, now) {
                    Ok(effects) => {
                        apply_effects(
                            effects,
                            &mut engine,
                            &mut procs,
                            &mut pending_cmd_replies,
                            &setup,
                            &self_tx,
                            now,
                        );
                        let _ = reply.send(Ok(engine.summaries()));
                    }
                    Err(e) => {
                        let _ = reply.send(Err(e));
                    }
                }
            }
            Ok(ControlMsg::ReloadAfterUpdate {
                id,
                target_rev,
                reply,
            }) => {
                let disc = discover_one(&id, &crate::plugin_included::Roots::of(&setup.plugins_dir).folder(&id));
                let effects = engine.reload_after_update(&id, disc, &approvals, &target_rev, now);
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                let _ = reply.send(engine.summaries());
            }
            Ok(ControlMsg::RunCommand {
                id,
                command,
                pane,
                reply,
            }) => {
                let token = next_req_token;
                next_req_token += 1;
                match engine.run_command(&id, &command, pane, token, now) {
                    Ok(effects) => {
                        pending_cmd_replies.commands.insert(token, reply);
                        apply_effects(
                            effects,
                            &mut engine,
                            &mut procs,
                            &mut pending_cmd_replies,
                            &setup,
                            &self_tx,
                            now,
                        );
                    }
                    Err(e) => {
                        let _ = reply.send(Err(e));
                    }
                }
            }
            Ok(ControlMsg::ListTools(reply)) => {
                let effects = resync_all(&mut engine, &mut approvals, &setup, now);
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                let _ = reply.send(engine.list_tools());
            }
            Ok(ControlMsg::CallTool {
                id,
                tool,
                arguments,
                reply,
            }) => {
                let sync_effects = resync_all(&mut engine, &mut approvals, &setup, now);
                apply_effects(
                    sync_effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                let token = next_req_token;
                next_req_token += 1;
                match engine.call_tool(&id, &tool, arguments, token, now) {
                    Ok(effects) => {
                        pending_cmd_replies.tools.insert(token, reply);
                        apply_effects(
                            effects,
                            &mut engine,
                            &mut procs,
                            &mut pending_cmd_replies,
                            &setup,
                            &self_tx,
                            now,
                        );
                    }
                    Err(e) => {
                        let _ = reply.send(Err(e));
                    }
                }
            }
            Ok(ControlMsg::RunCli {
                id,
                name,
                args,
                reply,
            }) => {
                let sync_effects = resync_all(&mut engine, &mut approvals, &setup, now);
                apply_effects(
                    sync_effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                let token = next_req_token;
                next_req_token += 1;
                match engine.run_cli(&id, &name, args, token, now) {
                    Ok(effects) => {
                        pending_cmd_replies.cli.insert(token, reply);
                        apply_effects(
                            effects,
                            &mut engine,
                            &mut procs,
                            &mut pending_cmd_replies,
                            &setup,
                            &self_tx,
                            now,
                        );
                    }
                    Err(e) => {
                        let _ = reply.send(Err(e));
                    }
                }
            }
            Ok(ControlMsg::SetSetting {
                id,
                key,
                value,
                reply,
            }) => {
                if let Err(e) = setup.backend.set_setting_in_config(&id, &key, &value) {
                    let _ = reply.send(Err(e));
                    continue;
                }
                let effects = resync_all(&mut engine, &mut approvals, &setup, now);
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
                let _ = reply.send(Ok(engine.summaries()));
            }
            Ok(ControlMsg::NotifyEvent(ev)) => {
                let effects = engine.notify_event(&ev, now);
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
            }
            Ok(ControlMsg::StdoutLine { id, run_id, line }) => {
                // The line is off the queue: its reader may put the next one on. A line of a process that is gone counted for nothing (its reader was told to stop).
                if let Some(proc) = procs.get(&id)
                    && proc.run_id == run_id
                {
                    proc.room.0.taken(line.len());
                }
                let (mut effects, host_call) = engine.on_stdout_line(&id, run_id, &line, now);
                if let Some((req_id, call)) = host_call {
                    let result = dispatch_server_call(&mut engine, &setup, &id, call, now);
                    if let Some(rid) = req_id {
                        let resp_line = match result {
                            Ok(val) => RpcFrame::Response(RpcResponse::ok(rid, val)).to_line(),
                            Err((code, msg)) => RpcFrame::Response(RpcResponse::err(rid, code, msg)).to_line(),
                        };
                        effects.push(EngineEffect::SendLine {
                            id: id.clone(),
                            run_id,
                            line: resp_line,
                        });
                    }
                }
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
            }
            Ok(ControlMsg::StdoutEof { id, run_id }) => {
                check_exited_proc(&id, Some(run_id), &mut engine, &mut procs, &mut pending_cmd_replies, &setup, &self_tx, now);
            }
            Ok(ControlMsg::PanelInput { id, panel, input }) => {
                let effects = engine.panel_input(&id, &panel, input);
                apply_effects(effects, &mut engine, &mut procs, &mut pending_cmd_replies, &setup, &self_tx, now);
            }
            Ok(ControlMsg::Fence { id, lang, code, token }) => {
                let effects = engine
                    .fence(&id, &lang, &code, token, now)
                    .unwrap_or_else(|why| vec![EngineEffect::FenceDone { token, result: Err(why) }]);
                apply_effects(effects, &mut engine, &mut procs, &mut pending_cmd_replies, &setup, &self_tx, now);
            }
            Ok(ControlMsg::Open { id, opener, path, pane, token }) => {
                let effects = engine
                    .open(&id, &opener, &path, pane, token, now)
                    .unwrap_or_else(|why| vec![EngineEffect::OpenDone { token, result: Err(why) }]);
                apply_effects(effects, &mut engine, &mut procs, &mut pending_cmd_replies, &setup, &self_tx, now);
            }
            Ok(ControlMsg::CheckTurn { token, params }) => {
                let effects = engine.check_turn(token, &params, now);
                apply_effects(effects, &mut engine, &mut procs, &mut pending_cmd_replies, &setup, &self_tx, now);
            }
            Ok(ControlMsg::PaneClosed { pane, heirs }) => engine.forget_pane(pane, &heirs),
            Ok(ControlMsg::PromptAnswered { number, answer }) => {
                let effects = engine.prompt_answered(number, &answer, now);
                apply_effects(effects, &mut engine, &mut procs, &mut pending_cmd_replies, &setup, &self_tx, now);
            }
            Ok(ControlMsg::PromptUnasked { number, reason }) => {
                let effects = engine.prompt_unasked(number, reason, now);
                apply_effects(effects, &mut engine, &mut procs, &mut pending_cmd_replies, &setup, &self_tx, now);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        // Check for exited processes and blocked stdin pipes.
        let proc_ids: Vec<String> = procs.keys().cloned().collect();
        for id in proc_ids {
            check_exited_proc(&id, None, &mut engine, &mut procs, &mut pending_cmd_replies, &setup, &self_tx, now);
            let pipe_stuck = procs.get(&id).and_then(|p| {
                let blocked_write = p
                    .write_started
                    .lock()
                    .ok()
                    .and_then(|g| *g)
                    .is_some_and(|t| now.saturating_duration_since(t) >= setup.budgets.pipe_timeout);
                let blocked_queue = p
                    .queue_full_since
                    .is_some_and(|t| now.saturating_duration_since(t) >= setup.budgets.pipe_timeout);
                (blocked_write || blocked_queue).then_some(p.run_id)
            });
            if let Some(run_id) = pipe_stuck {
                let effects = engine.fail_plugin(&id, run_id, "stdin pipe stayed full for 2 s (stuck)", false, now);
                apply_effects(
                    effects,
                    &mut engine,
                    &mut procs,
                    &mut pending_cmd_replies,
                    &setup,
                    &self_tx,
                    now,
                );
            }
        }

        // Periodic memory RSS check.
        if now.saturating_duration_since(last_mem_poll) >= setup.budgets.memory_poll {
            last_mem_poll = now;
            let active: Vec<(String, u64, u32)> = procs
                .iter()
                .map(|(id, p)| (id.clone(), p.run_id, p.pid))
                .collect();
            for (id, run_id, pid) in active {
                if let Some(rss) = crate::procinfo::process_rss_bytes(pid as crate::os_process::Pid) {
                    let effects = engine.on_memory_sample(&id, run_id, rss, now);
                    if !effects.is_empty() {
                        apply_effects(
                            effects,
                            &mut engine,
                            &mut procs,
                            &mut pending_cmd_replies,
                            &setup,
                            &self_tx,
                            now,
                        );
                    }
                }
            }
        }

        // Periodic resync for manifest edits on disk (every 2 seconds).
        if now.saturating_duration_since(last_resync) >= resync_every() {
            last_resync = now;
            let effects = resync_all(&mut engine, &mut approvals, &setup, now);
            apply_effects(
                effects,
                &mut engine,
                &mut procs,
                &mut pending_cmd_replies,
                &setup,
                &self_tx,
                now,
            );
        }

        // Engine tick (init/command timeouts, backoff restarts, coalesced event flush).
        let tick_effects = engine.tick(now);
        if !tick_effects.is_empty() {
            apply_effects(
                tick_effects,
                &mut engine,
                &mut procs,
                &mut pending_cmd_replies,
                &setup,
                &self_tx,
                now,
            );
        }
        checkers.store(engine.checkers(), std::sync::atomic::Ordering::Relaxed);

        // Per-plugin `[plugin.<id>] watch = true` watchers (off by default).
        struct WatchedSpec {
            id: String,
            dir: PathBuf,
            build_argv: Option<Vec<String>>,
            run_argv: Vec<String>,
        }
        let watched_plugins: Vec<WatchedSpec> = engine
            .slots
            .values()
            .filter(|s| s.enabled && s.approved && s.user_config.watch && s.manifest.is_ok())
            .filter_map(|s| {
                let m = s.manifest.as_ref().ok()?;
                Some(WatchedSpec {
                    id: s.id.clone(),
                    dir: s.dir.clone(),
                    build_argv: m.build.clone(),
                    run_argv: m.run.clone(),
                })
            })
            .collect();
        watchers.retain(|id, _| watched_plugins.iter().any(|w| &w.id == id));
        for w in watched_plugins {
            let watcher = watchers
                .entry(w.id.clone())
                .or_insert_with(|| crate::plugin_build::HostPluginWatcher::new(w.dir.clone()));
            if watcher.poll(now)
                && let Ok(outcome) = crate::plugin_build::build_plugin_dir(
                    &w.id,
                    &w.dir,
                    &setup.data_dir,
                    w.build_argv.as_deref(),
                    Some(&w.run_argv),
                    &setup.budgets,
                )
            {
                if let Some(slot) = engine.slots.get_mut(&w.id) {
                    slot.last_build = Some(outcome.status.clone());
                }
                if outcome.status.ok {
                    let disc = discover_one(&w.id, &w.dir);
                    if let Ok(reload_effects) = engine.reload(&w.id, disc, &approvals, Instant::now()) {
                        apply_effects(
                            reload_effects,
                            &mut engine,
                            &mut procs,
                            &mut pending_cmd_replies,
                            &setup,
                            &self_tx,
                            Instant::now(),
                        );
                    }
                } else {
                    setup.backend.broadcast_plugins(engine.summaries());
                }
            }
        }
    }
}

fn dispatch_server_call(
    engine: &mut Engine,
    setup: &Setup,
    plugin_id: &str,
    call: HostCall,
    now: Instant,
) -> Result<Value, (String, String)> {
    if let HostCall::PanesClose { pane, .. } = &call {
        let ancestors = setup.backend.pane_ancestors(*pane);
        if !engine.owns_pane(plugin_id, *pane, &ancestors) {
            return Err((
                ERR_NOT_YOURS.to_string(),
                format!("pane {pane} was not started by plugin `{plugin_id}`"),
            ));
        }
    }
    if matches!(call, HostCall::PanesSpawn { .. } | HostCall::AgentsStart { .. })
        && let Err(msg) = engine.check_and_note_spawn(plugin_id, now)
    {
        return Err((ERR_CAP_REACHED.to_string(), msg));
    }
    let res = setup.backend.handle_call(plugin_id, call.clone());
    if let Ok(ref val) = res
        && matches!(call, HostCall::PanesSpawn { .. } | HostCall::AgentsStart { .. })
        && let Some(pane) = val.get("pane").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok())
    {
        engine.note_owned_pane(plugin_id, pane);
    }
    res
}

#[allow(clippy::too_many_arguments)]
fn check_exited_proc(
    id: &str,
    expected_run_id: Option<u64>,
    engine: &mut Engine,
    procs: &mut BTreeMap<String, LiveProcess>,
    pending_cmd_replies: &mut PendingReplies,
    setup: &Setup,
    self_tx: &Sender<ControlMsg>,
    now: Instant,
) {
    let exited = if let Some(proc) = procs.get_mut(id) {
        if expected_run_id.is_some_and(|r| r != proc.run_id) {
            return;
        }
        match proc.child.try_wait() {
            Ok(Some(status)) => Some((proc.run_id, crate::pty::exit_code(status))),
            Ok(None) if expected_run_id.is_some() => {
                // Stdout hit EOF; give the process up to 20 ms to reap its exit code.
                std::thread::sleep(Duration::from_millis(20));
                proc.child
                    .try_wait()
                    .ok()
                    .flatten()
                    .map(|status| (proc.run_id, crate::pty::exit_code(status)))
            }
            _ => None,
        }
    } else {
        None
    };
    if let Some((run_id, code)) = exited {
        procs.remove(id);
        let effects = engine.on_process_exit(id, run_id, code, now);
        apply_effects(
            effects,
            engine,
            procs,
            pending_cmd_replies,
            setup,
            self_tx,
            now,
        );
    }
}

fn apply_effects(
    effects: Vec<EngineEffect>,
    engine: &mut Engine,
    procs: &mut BTreeMap<String, LiveProcess>,
    pending_cmd_replies: &mut PendingReplies,
    setup: &Setup,
    self_tx: &Sender<ControlMsg>,
    now: Instant,
) {
    let mut follow_up = Vec::new();
    for effect in effects {
        match effect {
            EngineEffect::Spawn {
                id,
                run_id,
                dir,
                program,
                args,
                env,
            } => {
                if let Some(old) = procs.remove(&id) {
                    kill_process_group(old.pid, Some(old.child), setup.budgets.kill_grace);
                }
                let p_data = plugin_data_dir(&setup.data_dir, &id);
                let _ = std::fs::create_dir_all(&p_data);
                let scrubbed = build_plugin_env_from_process(&id, &setup.sock_path, &env);
                let mut cmd = crate::os_exec::command(&program);
                cmd.args(&args)
                    .current_dir(&dir)
                    .env_clear()
                    .envs(&scrubbed)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                crate::os_process::own_group(&mut cmd);
                match cmd.spawn() {
                    Ok(mut child) => {
                        let pid = child.id();
                        engine.note_spawned(&id, run_id, pid);
                        let stdin = child.stdin.take().expect("piped stdin");
                        let stdout = child.stdout.take().expect("piped stdout");
                        let stderr = child.stderr.take().expect("piped stderr");

                        let (stdin_tx, stdin_rx) = mpsc::sync_channel::<String>(64);
                        let write_started = Arc::new(Mutex::new(None));
                        let write_started_worker = Arc::clone(&write_started);
                        std::thread::spawn(move || {
                            let mut writer = stdin;
                            while let Ok(line) = stdin_rx.recv() {
                                if let Ok(mut g) = write_started_worker.lock() {
                                    *g = Some(Instant::now());
                                }
                                let mut bytes = line.into_bytes();
                                bytes.push(b'\n');
                                let ok = writer.write_all(&bytes).is_ok() && writer.flush().is_ok();
                                if let Ok(mut g) = write_started_worker.lock() {
                                    *g = None;
                                }
                                if !ok {
                                    break;
                                }
                            }
                        });

                        let tx_out = self_tx.clone();
                        let id_out = id.clone();
                        let max_line = setup.budgets.max_line_bytes;
                        let room = Arc::new(waiting::Waiting::default());
                        let room_reader = Arc::clone(&room);
                        std::thread::spawn(move || {
                            let mut reader = BufReader::new(stdout);
                            let ended = waiting::pump(&mut reader, max_line, &room_reader, |line| {
                                tx_out.send(ControlMsg::StdoutLine { id: id_out.clone(), run_id, line }).is_ok()
                            });
                            if ended {
                                let _ = tx_out.send(ControlMsg::StdoutEof { id: id_out, run_id });
                            }
                        });

                        let data_dir_err = setup.data_dir.clone();
                        let id_err = id.clone();
                        std::thread::spawn(move || {
                            let mut reader = BufReader::new(stderr);
                            while let Ok(Some(line)) = read_bounded_line(&mut reader, 64 * 1024) {
                                append_plugin_log(&data_dir_err, &id_err, &format!("[stderr] {}", line.trim_end()));
                            }
                        });

                        procs.insert(
                            id,
                            LiveProcess {
                                run_id,
                                pid,
                                child,
                                stdin_tx,
                                write_started,
                                queue_full_since: None,
                                room: waiting::Gate(room),
                            },
                        );
                    }
                    Err(err) => {
                        follow_up.extend(engine.fail_plugin(&id, run_id, run_names::start_failure(&program, &err), false, now));
                    }
                }
            }
            EngineEffect::SendLine { id, run_id, line } => {
                if let Some(proc) = procs.get_mut(&id)
                    && proc.run_id == run_id
                {
                    match proc.stdin_tx.try_send(line) {
                        Ok(()) => {
                            proc.queue_full_since = None;
                        }
                        Err(TrySendError::Full(_)) => {
                            proc.queue_full_since.get_or_insert(now);
                        }
                        Err(TrySendError::Disconnected(_)) => {}
                    }
                }
            }
            EngineEffect::Kill { id, run_id, pid } => {
                if let Some(proc) = procs.remove(&id) {
                    if proc.run_id == run_id {
                        kill_process_group(proc.pid, Some(proc.child), setup.budgets.kill_grace);
                    } else {
                        procs.insert(id, proc);
                        if let Some(p) = pid {
                            kill_process_group(p, None, setup.budgets.kill_grace);
                        }
                    }
                } else if let Some(p) = pid {
                    kill_process_group(p, None, setup.budgets.kill_grace);
                }
            }
            EngineEffect::Log { id, line } => {
                append_plugin_log(&setup.data_dir, &id, &line);
            }
            EngineEffect::BroadcastPlugins => {
                setup.backend.broadcast_plugins(engine.summaries());
            }
            EngineEffect::BroadcastToast {
                plugin,
                level,
                title,
                sub,
                action,
            } => {
                setup.backend.broadcast_toast_action(plugin, level, title, sub, action);
            }
            EngineEffect::CommandDone { req_token, result } => {
                if let Some(reply) = pending_cmd_replies.commands.remove(&req_token) {
                    let _ = reply.send(result);
                }
            }
            EngineEffect::ToolDone { req_token, result } => {
                if let Some(reply) = pending_cmd_replies.tools.remove(&req_token) {
                    let _ = reply.send(result);
                }
            }
            EngineEffect::CliDone { req_token, result } => {
                if let Some(reply) = pending_cmd_replies.cli.remove(&req_token) {
                    let _ = reply.send(result);
                }
            }
            EngineEffect::PanelNews { plugin, panel, news } => setup.backend.broadcast_panel(plugin, panel, news),
            EngineEffect::PanelClosed { plugin, panel } => setup.backend.close_panel(plugin, panel),
            EngineEffect::FenceDone { token, result } => setup.backend.fence_done(token, result),
            EngineEffect::OpenDone { token, result } => setup.backend.open_done(token, result),
            EngineEffect::ComposeInsert { plugin, pane, text } => setup.backend.compose_insert(plugin, pane, text),
            EngineEffect::TurnChecked { token, outcome } => setup.backend.turn_checked(token, outcome),
            EngineEffect::PlaceSet { plugin, place, chip } => setup.backend.place_set(plugin, place, chip),
            // The windows are asked here, and if there is no one to ask the plugin is answered with the reason at once.
            EngineEffect::PromptOpen { plugin, number, spec } => {
                if let Err(reason) = setup.backend.prompt_open(&plugin, number, &spec) {
                    follow_up.extend(engine.prompt_unasked(number, reason, now));
                }
            }
            EngineEffect::PromptClose { number } => setup.backend.prompt_close(number),
            EngineEffect::BuildAndStart {
                id,
                dir,
                build_argv,
                run_argv,
            } => {
                setup.backend.broadcast_plugins(engine.summaries());
                match crate::plugin_build::build_plugin_dir(
                    &id,
                    &dir,
                    &setup.data_dir,
                    build_argv.as_deref(),
                    Some(&run_argv),
                    &setup.budgets,
                ) {
                    Ok(outcome) => {
                        follow_up.extend(engine.on_build_finished(&id, &outcome, Instant::now()));
                    }
                    Err(err) => {
                        let status = BuildStatus {
                            ok: false,
                            when: Some(now_ms() / 1000),
                            message: Some(err.clone()),
                            binary: run_argv
                                .first()
                                .map(|r| dir.join(r).to_string_lossy().into_owned()),
                            seconds: Some(0.0),
                            error: Some(err.clone()),
                            state: Some("failed".into()),
                        };
                        crate::plugin_build::save_build_status(&setup.data_dir, &id, &status);
                        let outcome = crate::plugin_build::BuildOutcome {
                            exit_code: 1,
                            timed_out: false,
                            status,
                            stdout_summary: err,
                            log_path: crate::plugin_build::build_log_path(&setup.data_dir, &id),
                        };
                        follow_up.extend(engine.on_build_finished(&id, &outcome, Instant::now()));
                    }
                }
            }
        }
    }
    if !follow_up.is_empty() {
        apply_effects(
            follow_up,
            engine,
            procs,
            pending_cmd_replies,
            setup,
            self_tx,
            now,
        );
    }
}

/// Path to `<data_dir>/plugins/<id>/source.json`.
pub fn source_record_path(data_dir: &Path, id: &str) -> PathBuf {
    plugin_data_dir(data_dir, id).join("source.json")
}

/// Reads `<data_dir>/plugins/<id>/source.json` if present and valid.
pub fn read_source_record(data_dir: &Path, id: &str) -> Option<PluginSource> {
    let raw = std::fs::read_to_string(source_record_path(data_dir, id)).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Writes `<data_dir>/plugins/<id>/source.json` whole or not at all, on the disk before it is told, and where a link at its place points
/// (`atomic_file::write`). A record that cannot be read (a crash cut it, a hand edit) was read as none (`read_source_record`) and this
/// takes its place, so it is kept as `source.json.bad` first.
pub fn write_source_record(data_dir: &Path, id: &str, record: &PluginSource) -> Result<(), String> {
    let path = source_record_path(data_dir, id);
    let body = serde_json::to_string_pretty(record).map_err(|e| format!("encode source.json: {e}"))?;
    crate::atomic_file::keep_what_cannot_be_read::<PluginSource>(&path);
    crate::atomic_file::write(&path, format!("{body}\n").as_bytes(), crate::atomic_file::Mode::Usual)
        .map_err(|e| crate::io_words::cannot("write", path.display(), &e))
}

/// Clears the `rolled_back` notice in `<data_dir>/plugins/<id>/source.json`.
pub fn clear_rolled_back(data_dir: &Path, id: &str) -> Result<(), String> {
    let Some(mut record) = read_source_record(data_dir, id) else {
        return Ok(());
    };
    if record.rolled_back.take().is_some() {
        write_source_record(data_dir, id, &record)?;
    }
    Ok(())
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod wait_tests;
#[cfg(test)]
mod half_typed_tests;
#[cfg(test)]
mod kept_tests;
#[cfg(test)]
mod source_record_tests;
#[cfg(test)]
mod approval_files_tests;
// A plugin that is only installed starts nothing, a change after the approval asks again, and a restart keeps what was said and invents none.
#[cfg(test)]
mod inert_install_tests;
#[cfg(test)]
mod windows_path_tests;
// What the host keeps of a plugin's manifest between its looks: a file that was left alone is read and parsed once, one that was written again is what it holds now.
#[cfg(test)]
mod manifest_memo_tests;
// The words that a plugin puts into a person's field are cut at the most that the host takes, between whole clusters.
#[cfg(test)]
mod compose_cut_tests;
// The head of this file, which a plugin's author reads first, gives the limits of a scene as the host holds them.
#[cfg(test)]
mod head_limits_tests;
// The name and the description of a plugin are cut when its manifest is read (b4901).
#[cfg(test)]
mod name_cut_tests;
// The keys that the copies of a layer's motion may make (b4902).
#[cfg(test)]
mod copied_keys_tests;
// A line is added to a plugin's log with no read of the file, and a host that says nothing gives no list (b4915).
#[cfg(test)]
mod log_and_list_tests;
// A picture path that names a device of Windows (b4886).
#[cfg(test)]
mod device_parts_tests;
// The line that an error of a manifest is said to be at (b4917).
#[cfg(test)]
mod line_of_tests;
// The lines of a plugin's output that wait for the supervisor: a reader that waits for room at the bound, through a real stand-in plugin as well (b4903).
#[cfg(test)]
mod waiting_tests;
// Which file a word of `run` stands for on this system (`demo.exe` where cargo builds that): the program that is started and the files that an approval pins.
#[cfg(test)]
mod run_names_tests;
// A bare name in `run` (`npm`) is the file that Windows means by it.
#[cfg(test)]
mod bare_name_tests;
// What a plugin's process is given of the environment: the names that the system's own programs need, and the places of a Unix only on a Unix.
#[cfg(test)]
mod run_env_tests;
// The log that a plugin's process leaves: read as the text it can be, cut at a whole line or a whole letter.
#[cfg(test)]
mod log_file_tests;
#[cfg(test)]
mod remove_tests;
#[cfg(test)]
mod declares_tests;
#[cfg(test)]
mod engines_tests;
#[cfg(test)]
mod turn_asks_tests;
#[cfg(test)]
mod closed_panes_tests;
#[cfg(test)]
mod backgrounds_tests;
// What a plugin PROCESS sends as a picture and as the chip next to a pane's title (b2696, b2701): what the host reads, keeps and tells.
#[cfg(test)]
mod pictures_tests;
#[cfg(test)]
mod backgrounds_follow_tests;
#[cfg(test)]
mod places_tests;
// The permission that the places ask, and the table that holds them (b2702).
#[cfg(test)]
mod places_guard_tests;
// What the turn-on says of a plugin by what it holds that runs: scenes alone, Luau code, a program, and a package of scenes with code too.
#[cfg(test)]
mod kinds_tests;
// The registrations of the list at the side and of the sections of the Board: the tables, the words kept, the functions, what a person's file chooses.
#[cfg(test)]
mod registration_tests;
// The line under the field and the item in a pane's menu (b2607): the keys that each place takes, the permission asked first, the turn that each place has.
#[cfg(test)]
mod places_line_menu_tests;
// The kind `luau` (b2707): what its manifest may say, the files that its approval pins, and what its slot does while no engine is built in.
#[cfg(test)]
mod luau_kind_tests;
// What `[[file_viewers]]` may say, which viewers a file is offered, and how they are ordered: the registration of the viewers of Luau plugins.
#[cfg(test)]
mod file_viewers_tests;
#[cfg(test)]
mod viewer_grant_tests;
// What a viewer is given when what lies at the chosen file's place is changed at the last moment: a link out of the project, a folder, another file, nothing.
#[cfg(test)]
mod viewer_identity_tests;
#[cfg(test)]
mod luau_files_tests;
#[cfg(test)]
mod luau_slots_tests;
// The permission `places` at the door that a call of a plugin of kind `luau` comes through: refused as a program is, let through when declared (b2708).
#[cfg(test)]
mod luau_places_tests;
// The registration and the permission of a plugin that draws the messages of a Thread: what its table may say, the word that Cursio keeps, the switch that is off, and what is given only when all of it holds.
#[cfg(test)]
mod messages_tests;
// The registration of the lines that a plugin adds to the menus of a message and of the draft: what the tables may say, the word that Cursio keeps, and which lines are offered for which words.
#[cfg(test)]
mod actions_tests;
// The code of a Luau plugin read once, with the digest of the bytes that were read (b2711).
#[cfg(all(test, feature = "luau"))]
mod luau_bundle_tests;
// What the engine does with the question that a plugin asks a person (`ui.input`, `ui.pick`, b2918): one at a time, the plugin's own clock stopped while it waits, the six reasons.
#[cfg(test)]
mod prompt_tests;
// The same through a real program: a stand-in plugin of `sh`, the supervisor and its pipes, and the clock that ends a question that no one answers (b2918).
#[cfg(all(test, unix))]
mod prompt_live_tests;
// A plugin that is a script (Python or Node): what its approval pins, the SDK stamp of the copy that it carries, the words of an interpreter that is not there, and the host starting a starter.
#[cfg(test)]
mod script_approval_tests;
#[cfg(test)]
mod script_plugin_tests;
#[cfg(test)]
mod script_live_tests;
// The turn-on traced through the supervisor: an install is off and approved by nobody, only a person turns a plugin on, a removal takes the choice away.
#[cfg(all(test, unix))]
mod activation_tests;
#[cfg(test)]
mod listed_tests;
#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_MANIFEST: &str = r#"
id = "linear-tasks"
name = "Linear Tasks"
version = "0.1.0"
description = "Show the current branch's Linear issue on the rail."
protocol = 1
run = ["bin/plugin", "--serve"]
build = ["cargo", "build", "--release"]

[[commands]]
id = "sync"
title = "Linear: Sync Issues"
keywords = ["linear", "issues"]

[[rail]]
id = "issue"
title = "Current Issue"

[[panels]]
id = "issues"
title = "Linear Issues"

[[fences]]
lang = "linear"

[[settings]]
key = "team"
kind = "text"
title = "Team key"
default = "ENG"

[[settings]]
key = "poll_secs"
kind = "number"
title = "Poll interval"
default = 30
min = 5
max = 300

[[tools]]
name = "linear_fetch"

[[hooks]]
pattern = "*.linear"
"#;

    #[test]
    fn manifest_parses_all_sections_and_records_unknown_tables_as_ignored() {
        let parsed = parse_manifest(SAMPLE_MANIFEST, "linear-tasks").expect("valid manifest");
        assert_eq!(parsed.id, "linear-tasks");
        assert_eq!(parsed.name, "Linear Tasks");
        assert_eq!(parsed.version, "0.1.0");
        assert_eq!(parsed.protocol, 1);
        assert_eq!(parsed.run, vec!["bin/plugin", "--serve"]);
        assert_eq!(
            parsed.build.as_deref(),
            Some(&["cargo".to_string(), "build".to_string(), "--release".to_string()][..])
        );
        assert_eq!(parsed.commands.len(), 1);
        assert_eq!(parsed.commands[0].keywords, vec!["linear", "issues"]);
        assert_eq!(parsed.rail.len(), 1);
        assert_eq!(parsed.panels.len(), 1);
        assert_eq!(parsed.fences.len(), 1);
        assert_eq!(parsed.settings.len(), 2);
        assert_eq!(parsed.tools.len(), 1);
        assert_eq!(parsed.tools[0].name, "linear_fetch");
        assert!(parsed.unknown.contains(&"hooks".to_string()));
        assert_eq!(parsed.ignored_note().as_deref(), Some("ignored: hooks"));
    }

    #[test]
    fn manifest_rejects_id_mismatch_higher_protocol_and_cap_overflows_with_line_numbers() {
        let mismatch = parse_manifest(SAMPLE_MANIFEST, "wrong-folder").unwrap_err();
        assert!(mismatch.starts_with("line 2:"), "got: {mismatch}");
        assert!(mismatch.contains("does not match folder name"));

        let bad_id = SAMPLE_MANIFEST.replace("id = \"linear-tasks\"", "id = \"bad$id\"");
        let err = parse_manifest(&bad_id, "bad$id").unwrap_err();
        assert!(err.starts_with("line 2:"), "got: {err}");

        let higher_proto = SAMPLE_MANIFEST.replace("protocol = 1", "protocol = 2");
        let err = parse_manifest(&higher_proto, "linear-tasks").unwrap_err();
        assert!(err.starts_with("line 6:"), "got: {err}");
        assert!(err.contains("unsupported protocol 2"));

        let mut many_panels = SAMPLE_MANIFEST.to_string();
        for i in 0..4 {
            many_panels.push_str(&format!("\n[[panels]]\nid = \"p{i}\"\ntitle = \"P{i}\"\n"));
        }
        let err = parse_manifest(&many_panels, "linear-tasks").unwrap_err();
        assert!(err.contains("at most 4 allowed"), "got: {err}");

        let mut many_cmds = SAMPLE_MANIFEST.to_string();
        for i in 0..32 {
            many_cmds.push_str(&format!("\n[[commands]]\nid = \"c{i}\"\ntitle = \"C {i}\"\n"));
        }
        let err = parse_manifest(&many_cmds, "linear-tasks").unwrap_err();
        assert!(err.contains("at most 32 allowed"), "got: {err}");

        let syntax_err = parse_manifest("id = [unclosed", "foo").unwrap_err();
        assert!(syntax_err.starts_with("line 1:"), "got: {syntax_err}");
    }

    #[test]
    fn scrubbed_env_strips_secrets_and_cursio_pane_and_keeps_explicit_grants() {
        let fake_env = BTreeMap::from([
            ("HOME", "/Users/tester"),
            ("USER", "tester"),
            ("PATH", "/usr/bin:/bin"),
            ("CURSIO_PANE", "7"),
            ("OPENAI_API_KEY", "sk-secret"),
            ("ANTHROPIC_API_KEY", "sk-ant"),
            ("GITHUB_TOKEN", "ghp_secret"),
            ("LINEAR_API_KEY", "lin_granted"),
        ]);
        let env = build_plugin_env(
            "linear-tasks",
            Path::new("/tmp/cursio.sock"),
            &["LINEAR_API_KEY".to_string(), "CURSIO_PANE".to_string()],
            |k| fake_env.get(k).map(|s| (*s).to_string()),
        );
        assert_eq!(env.get("HOME").map(String::as_str), Some("/Users/tester"));
        assert_eq!(env.get("TERM").map(String::as_str), Some("dumb"));
        assert_eq!(env.get("NO_COLOR").map(String::as_str), Some("1"));
        assert_eq!(env.get("CURSIO_PLUGIN").map(String::as_str), Some("linear-tasks"));
        assert_eq!(env.get("CURSIO_SOCK").map(String::as_str), Some("/tmp/cursio.sock"));
        // The two places of a Unix are on a Unix's PATH and no other's: on Windows `/opt/homebrew/bin` is a folder of the current drive that any account may make.
        assert_eq!(env.get("PATH").unwrap().contains("/opt/homebrew/bin"), !cfg!(windows));
        assert_eq!(env.get("PATH").unwrap().contains("/usr/local/bin"), !cfg!(windows));
        assert!(!env.contains_key("CURSIO_PANE"));
        assert!(!env.contains_key("OPENAI_API_KEY"));
        assert!(!env.contains_key("ANTHROPIC_API_KEY"));
        assert!(!env.contains_key("GITHUB_TOKEN"));
        assert_eq!(env.get("LINEAR_API_KEY").map(String::as_str), Some("lin_granted"));
    }

    #[test]
    fn engine_restarts_after_1s_and_2s_and_trips_circuit_breaker_on_third_failure_within_60s() {
        let t0 = Instant::now();
        let tmp = std::env::temp_dir().join(format!("cursio-plugin-eng-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut engine = Engine::new(Budgets::default(), tmp.clone(), None, false);
        let manifest = parse_manifest(
            "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"true\"]\n",
            "demo",
        )
        .unwrap();
        let disc = DiscoveredPlugin {
            id: "demo".to_string(),
            dir: tmp.clone(),
            manifest_sha256: Some("sha1".to_string()),
            run_sha256: None,
            manifest: Ok(manifest),
        };
        let mut approvals = ApprovalStore::default();
        approvals.approve("demo", "sha1", "cli", 1);
        let enabled = HashSet::from(["demo".to_string()]);

        let effects = engine.sync(vec![disc.clone()], &enabled, &approvals, &BTreeMap::new(), t0);
        assert!(effects.iter().any(|e| matches!(e, EngineEffect::Spawn { id, run_id: 1, .. } if id == "demo")));
        assert_eq!(engine.slots["demo"].status, PluginStatus::Running);

        // 1st failure at t0 + 100ms -> scheduled restart at +1s.
        let t1 = t0 + Duration::from_millis(100);
        engine.on_process_exit("demo", 1, 1, t1);
        assert_eq!(engine.slots["demo"].restart_at, Some(t1 + Duration::from_secs(1)));
        assert!(engine.tick(t1 + Duration::from_millis(500)).is_empty());

        // At t1 + 1s -> restarts (run_id = 2).
        let t2 = t1 + Duration::from_secs(1);
        let effects = engine.tick(t2);
        assert!(effects.iter().any(|e| matches!(e, EngineEffect::Spawn { id, run_id: 2, .. } if id == "demo")));
        assert_eq!(engine.slots["demo"].status, PluginStatus::Running);

        // 2nd failure at t2 + 100ms -> scheduled restart at +2s.
        let t3 = t2 + Duration::from_millis(100);
        engine.on_process_exit("demo", 2, 1, t3);
        assert_eq!(engine.slots["demo"].restart_at, Some(t3 + Duration::from_secs(2)));

        // At t3 + 2s -> restarts (run_id = 3).
        let t4 = t3 + Duration::from_secs(2);
        let effects = engine.tick(t4);
        assert!(effects.iter().any(|e| matches!(e, EngineEffect::Spawn { id, run_id: 3, .. } if id == "demo")));

        // 3rd failure within 60s -> circuit breaker trips: Failed and restart_at is None!
        let t5 = t4 + Duration::from_millis(100);
        engine.on_process_exit("demo", 3, 1, t5);
        assert_eq!(engine.slots["demo"].restart_at, None);
        assert!(matches!(engine.slots["demo"].status, PluginStatus::Failed(_)));
        assert!(engine.tick(t5 + Duration::from_secs(10)).is_empty());

        // Reload clears failure history and starts run_id = 4.
        let effects = engine
            .reload("demo", disc, &approvals, t5 + Duration::from_secs(11))
            .unwrap();
        assert!(effects.iter().any(|e| matches!(e, EngineEffect::Spawn { id, run_id: 4, .. } if id == "demo")));
        assert_eq!(engine.slots["demo"].status, PluginStatus::Running);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn engine_coalesces_agent_state_per_pane_and_rate_limits_events_to_20_per_sec() {
        let t0 = Instant::now();
        let tmp = std::env::temp_dir().join(format!("cursio-plugin-ev-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut engine = Engine::new(Budgets::default(), tmp.clone(), None, false);
        let manifest = parse_manifest(
            "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\"]\n",
            "demo",
        )
        .unwrap();
        let disc = DiscoveredPlugin {
            id: "demo".to_string(),
            dir: tmp.clone(),
            manifest_sha256: Some("sha1".to_string()),
            run_sha256: None,
            manifest: Ok(manifest),
        };
        let mut approvals = ApprovalStore::default();
        approvals.approve("demo", "sha1", "cli", 1);
        let enabled = HashSet::from(["demo".to_string()]);
        engine.sync(vec![disc], &enabled, &approvals, &BTreeMap::new(), t0);

        // Complete init subscribing to agent_state and pane_exited.
        let init_reply = RpcFrame::Response(RpcResponse::ok(
            json!(1),
            json!({"protocol": 1, "events": ["agent_state", "pane_exited"]}),
        ))
        .to_line();
        engine.on_stdout_line("demo", 1, &init_reply, t0);

        // Burst of 5 agent_state events for pane 7 within 50ms: first is sent immediately, next 4 coalesce.
        for i in 0..5 {
            let ev = PluginEvent::AgentState {
                pane: 7,
                ts: i,
                state: format!("step-{i}"),
                agent: Some("claude".into()),
                message: None,
                task: None,
                activity: None,
            };
            let eff = engine.notify_event(&ev, t0 + Duration::from_millis(i * 10));
            if i == 0 {
                assert_eq!(eff.len(), 1);
            } else {
                assert!(eff.is_empty());
            }
        }
        // After 250ms coalesce window, only the last one ("step-4") is flushed.
        let flushed = engine.tick(t0 + Duration::from_millis(260));
        assert_eq!(flushed.len(), 1);
        if let EngineEffect::SendLine { line, .. } = &flushed[0] {
            assert!(line.contains("step-4"), "got: {line}");
        } else {
            panic!("expected SendLine");
        }

        // Rate limit: 30 pane_exited events at t0 + 2s -> at most 20 sent.
        let t_burst = t0 + Duration::from_secs(2);
        let mut sent = 0;
        for i in 0..30 {
            let ev = PluginEvent::PaneExited {
                pane: i,
                ts: 100,
                code: 0,
            };
            sent += engine.notify_event(&ev, t_burst).len();
        }
        assert_eq!(sent, 20);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_plugin_that_is_told_of_thousands_of_panes_keeps_the_time_of_the_latest_ones_only() {
        // The time of the last `agent_state` that a plugin was sent is kept for each pane, and a pane that closed never took its time away: here three thousand
        // panes are told of, one a third of a second after the one before, which is far more than the panes that a week of work opens and closes.
        let t0 = Instant::now();
        let tmp = std::env::temp_dir().join(format!("cursio-plugin-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut engine = Engine::new(Budgets::default(), tmp.clone(), None, false);
        let manifest = parse_manifest("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\"]\n", "demo").unwrap();
        let disc = DiscoveredPlugin { id: "demo".to_string(), dir: tmp.clone(), manifest_sha256: Some("sha1".to_string()), run_sha256: None, manifest: Ok(manifest) };
        let mut approvals = ApprovalStore::default();
        approvals.approve("demo", "sha1", "cli", 1);
        let enabled = HashSet::from(["demo".to_string()]);
        engine.sync(vec![disc], &enabled, &approvals, &BTreeMap::new(), t0);
        let init_reply = RpcFrame::Response(RpcResponse::ok(json!(1), json!({"protocol": 1, "events": ["agent_state"]}))).to_line();
        engine.on_stdout_line("demo", 1, &init_reply, t0);

        let mut sent = 0;
        for pane in 0..3_000_u32 {
            let ev = PluginEvent::AgentState { pane, ts: 100, state: "working".into(), agent: Some("claude".into()), message: None, task: None, activity: None };
            sent += engine.notify_event(&ev, t0 + Duration::from_millis(300 * u64::from(pane))).len();
        }
        assert_eq!(sent, 3_000, "each pane was told of once: the budget of events in a second was never met");
        let kept = engine.slots["demo"].last_agent_state_sent.len();
        assert!(kept <= 64, "the time of the last event is kept for {kept} of 3000 panes, and only the quarter of a second after it ever matters");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn safe_mode_does_not_count_as_a_normal_start_with_either_switch() {
        let counts = |flag, value| crate::launch_record::counted_run(true, false, safe_mode_from(flag, value));
        assert!(!counts(true, None));
        assert!(!counts(true, Some("0")));
        assert!(!counts(false, Some("1")));
        assert!(counts(false, Some("0")));
        assert!(counts(false, None));
    }

    #[test]
    fn safe_mode_marks_enabled_plugins_as_safe_mode_and_starts_nothing() {
        let t0 = Instant::now();
        let tmp = std::env::temp_dir().join(format!("cursio-plugin-safe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut engine = Engine::new(Budgets::default(), tmp.clone(), None, true);
        let manifest = parse_manifest(
            "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\"]\n",
            "demo",
        )
        .unwrap();
        let disc = DiscoveredPlugin {
            id: "demo".to_string(),
            dir: tmp.clone(),
            manifest_sha256: Some("sha1".to_string()),
            run_sha256: None,
            manifest: Ok(manifest),
        };
        let mut approvals = ApprovalStore::default();
        approvals.approve("demo", "sha1", "cli", 1);
        let enabled = HashSet::from(["demo".to_string()]);
        let effects = engine.sync(vec![disc.clone()], &enabled, &approvals, &BTreeMap::new(), t0);

        assert!(!effects.iter().any(|e| matches!(e, EngineEffect::Spawn { .. })));
        assert_eq!(engine.slots["demo"].status, PluginStatus::SafeMode);
        assert!(engine.reload("demo", disc, &approvals, t0).is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn kv_store_persists_across_reloads_and_enforces_1mib_cap() {
        let tmp = std::env::temp_dir().join(format!("cursio-plugin-kv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut kv = load_plugin_kv(&tmp, "demo");
        kv.insert("cursor".into(), json!("abc-123"));
        kv.insert("count".into(), json!(42));
        save_plugin_kv(&tmp, "demo", &kv).unwrap();

        let reloaded = load_plugin_kv(&tmp, "demo");
        assert_eq!(reloaded.get("cursor"), Some(&json!("abc-123")));
        assert_eq!(reloaded.get("count"), Some(&json!(42)));

        let mut huge_kv = reloaded.clone();
        huge_kv.insert("huge".into(), json!("x".repeat(MAX_KV_BYTES + 1024)));
        let (code, err) = save_plugin_kv(&tmp, "demo", &huge_kv).unwrap_err();
        assert_eq!(code, ERR_CAP_REACHED);
        assert!(err.contains("exceeds 1 MiB cap"), "got: {err}");
        // Previous keys are still intact on disk.
        assert_eq!(load_plugin_kv(&tmp, "demo").get("count"), Some(&json!(42)));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn oversized_stdout_line_and_three_non_json_lines_fail_plugin() {
        let t0 = Instant::now();
        let tmp = std::env::temp_dir().join(format!("cursio-plugin-badline-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let budgets = Budgets {
            max_line_bytes: 128,
            ..Budgets::default()
        };
        let mut engine = Engine::new(budgets, tmp.clone(), None, false);
        let manifest = parse_manifest(
            "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\"]\n",
            "demo",
        )
        .unwrap();
        let disc = DiscoveredPlugin {
            id: "demo".to_string(),
            dir: tmp.clone(),
            manifest_sha256: Some("sha1".to_string()),
            run_sha256: None,
            manifest: Ok(manifest),
        };
        let mut approvals = ApprovalStore::default();
        approvals.approve("demo", "sha1", "cli", 1);
        let enabled = HashSet::from(["demo".to_string()]);
        engine.sync(vec![disc.clone()], &enabled, &approvals, &BTreeMap::new(), t0);

        // 1. Line exceeding max_line_bytes (128 bytes) fails the plugin immediately.
        let big_line = "x".repeat(200);
        let (effects, _) = engine.on_stdout_line("demo", 1, &big_line, t0);
        assert!(effects.iter().any(|e| matches!(e, EngineEffect::Kill { id, run_id: 1, .. } if id == "demo")));
        assert!(matches!(&engine.slots["demo"].status, PluginStatus::Failed(r) if r.contains("exceeded budget")));

        // Reload and test 3 consecutive non-JSON lines.
        engine.reload("demo", disc, &approvals, t0 + Duration::from_secs(1)).unwrap();
        let (eff1, _) = engine.on_stdout_line("demo", 2, "not json 1", t0);
        assert!(!eff1.iter().any(|e| matches!(e, EngineEffect::Kill { .. })));
        let (eff2, _) = engine.on_stdout_line("demo", 2, "not json 2", t0);
        assert!(!eff2.iter().any(|e| matches!(e, EngineEffect::Kill { .. })));
        let (eff3, _) = engine.on_stdout_line("demo", 2, "not json 3", t0);
        assert!(eff3.iter().any(|e| matches!(e, EngineEffect::Kill { id, run_id: 2, .. } if id == "demo")));
        assert!(matches!(&engine.slots["demo"].status, PluginStatus::Failed(r) if r.contains("non-JSON")));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[cfg(unix)]
    struct TestBackend {
        enabled: Arc<Mutex<HashSet<String>>>,
        user_configs: Arc<Mutex<BTreeMap<String, PluginUserConfig>>>,
    }

    #[cfg(unix)]
    impl HostBackend for TestBackend {
        fn handle_call(&self, _plugin_id: &str, _call: HostCall) -> Result<Value, (String, String)> {
            Ok(json!({"ok": true}))
        }
        fn broadcast_plugins(&self, _plugins: Vec<PluginSummary>) {}
        fn broadcast_toast(&self, _plugin: String, _level: String, _title: String, _sub: Option<String>) {}
        fn load_config(&self) -> (HashSet<String>, BTreeMap<String, PluginUserConfig>) {
            (
                self.enabled.lock().unwrap().clone(),
                self.user_configs.lock().unwrap().clone(),
            )
        }
        fn set_enabled_in_config(&self, id: &str, on: bool) -> Result<(), String> {
            let mut g = self.enabled.lock().unwrap();
            if on {
                g.insert(id.to_string());
            } else {
                g.remove(id);
            }
            Ok(())
        }
        fn set_setting_in_config(&self, id: &str, key: &str, value: &Value) -> Result<(), String> {
            let mut g = self.user_configs.lock().unwrap();
            g.entry(id.to_string())
                .or_default()
                .settings
                .insert(key.to_string(), value.clone());
            Ok(())
        }
    }

    #[cfg(unix)]
    #[test]
    fn live_gate_and_sh_standin_init_command_event_scrubbed_env_and_stuck_timeout() {
        let tmp = std::env::temp_dir().join(format!("cursio-plugin-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let plugins_dir = tmp.join("plugins");
        let data_dir = tmp.join("data");
        std::fs::create_dir_all(&plugins_dir).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();

        // 1. Create a stand-in `sh` plugin that dumps its environment to `env_dump.txt`,
        // answers `init` (subscribing to `agent_state`), sets a rail chip on `agent_state`,
        // and answers `command`.
        let demo_dir = plugins_dir.join("demo");
        std::fs::create_dir_all(&demo_dir).unwrap();
        let env_out = tmp.join("env_dump.txt");
        let script_path = demo_dir.join("run.sh");
        let script = format!(
            "#!/bin/sh\nexport -p > '{}'\nwhile IFS= read -r line; do\n  case \"$line\" in\n    *'\"method\":\"init\"'*)\n      printf '{{\"id\":1,\"result\":{{\"protocol\":1,\"events\":[\"agent_state\"],\"rail\":[{{\"id\":\"st\",\"title\":\"Status\"}}]}}}}\\n'\n      ;;\n    *'\"method\":\"command\"'*)\n      printf '{{\"id\":2,\"result\":{{\"ok\":true,\"message\":\"ran-sync\"}}}}\\n'\n      ;;\n    *'\"method\":\"event\"'*)\n      printf '{{\"method\":\"ui.rail.set\",\"params\":{{\"id\":\"st\",\"label\":\"working-now\",\"tone\":\"accent\"}}}}\\n'\n      ;;\n    *'\"method\":\"shutdown\"'*)\n      exit 0\n      ;;\n  esac\ndone\n",
            env_out.display()
        );
        std::fs::write(&script_path, script).unwrap();
        let manifest_path = demo_dir.join("plugin.toml");
        let manifest_toml = r#"id = "demo"
name = "Demo Plugin"
version = "0.1.0"
description = "Test stand-in"
protocol = 1
run = ["sh", "run.sh"]

[[commands]]
id = "sync"
title = "Sync"
"#;
        std::fs::write(&manifest_path, manifest_toml).unwrap();

        // Also create a `stuck` plugin that never replies to `init`.
        let stuck_dir = plugins_dir.join("stuck");
        std::fs::create_dir_all(&stuck_dir).unwrap();
        std::fs::write(
            stuck_dir.join("plugin.toml"),
            "id = \"stuck\"\nname = \"Stuck\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"sleep 5\"]\n",
        )
        .unwrap();

        // Start with `demo` enabled in config, but NOT approved in ApprovalStore -> NeedsApproval!
        let enabled = Arc::new(Mutex::new(HashSet::from(["demo".to_string()])));
        let mut user_cfg = BTreeMap::new();
        user_cfg.insert(
            "demo".to_string(),
            PluginUserConfig {
                env: vec!["HOME".to_string()],
                settings: BTreeMap::new(),
                watch: false,
            },
        );
        let user_configs = Arc::new(Mutex::new(user_cfg));

        // The host that runs `demo` is given all the time that a loaded machine can need (a gate beside other builds, a load of 100): this half
        // of the test is about what the host does with an answer, and not about how fast a shell starts and answers. What it does with a
        // silence is the other half, in a host of its own with a short budget, for a plugin that never answers is timed out at any speed.
        let budgets = Budgets {
            call_timeout: Duration::from_secs(60),
            pipe_timeout: Duration::from_secs(60),
            backoff_first: Duration::from_millis(100),
            backoff_second: Duration::from_millis(150),
            failure_window: Duration::from_secs(10),
            max_failures: 3,
            kill_grace: Duration::from_millis(20),
            ..Budgets::default()
        };

        let host = start(Setup {
            plugins_dir: plugins_dir.clone(),
            data_dir: data_dir.clone(),
            sock_path: tmp.join("cursio.sock"),
            machine: None,
            safe_mode: false,
            budgets,
            backend: Box::new(TestBackend {
                enabled: Arc::clone(&enabled),
                user_configs: Arc::clone(&user_configs),
            }),
        });

        // Enabled in config without approval -> NeedsApproval and does NOT run.
        let list0 = host.list();
        let demo0 = list0.iter().find(|p| p.id == "demo").unwrap();
        assert_eq!(demo0.status, PluginStatus::NeedsApproval);
        assert!(!env_out.exists(), "unapproved plugin must not start");

        // Request from a pane (`from_pane: true`) is refused and writes no approval.
        let refused = host.set_enabled("demo", true, true, "cli").unwrap_err();
        assert!(refused.contains("only a person outside an agent pane"), "got: {refused}");
        assert!(!ApprovalStore::load(&data_dir).plugins.contains_key("demo"));

        // Person enables `demo` (`from_pane: false`) -> writes approval and starts plugin.
        let list1 = host.set_enabled("demo", true, false, "cli").unwrap();
        let demo1 = list1.iter().find(|p| p.id == "demo").unwrap();
        assert_eq!(demo1.status, PluginStatus::Running);
        assert_eq!(
            ApprovalStore::load(&data_dir).plugins["demo"].via,
            "cli"
        );

        // Wait for what the stand-in writes into `env_dump.txt`, not for the file: its shell makes the file before `export -p` fills it, and
        // a loaded machine can leave it empty for a good while. The minute is only how long a stand-in that never starts takes to show.
        let mut dumped = String::new();
        let dumped_by = Instant::now() + Duration::from_secs(60);
        while Instant::now() < dumped_by {
            dumped = std::fs::read_to_string(&env_out).unwrap_or_default();
            if dumped.contains("CURSIO_PLUGIN") {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(dumped.contains("CURSIO_PLUGIN") && dumped.contains("demo"), "the environment dump of the stand-in has {} bytes and not what it should", dumped.len());
        assert!(!dumped.contains("CURSIO_PANE="));

        // Wait for the answer to `init` to be taken, which is when the chip that it declares is in the list (and the events that it asked
        // for are subscribed: an event that is sent before is not one that the plugin asked for), then run `sync` command and send
        // `agent_state` event. It is waited for as long as a stand-in that never starts takes to show.
        let init_by = Instant::now() + Duration::from_secs(60);
        while !host.list().iter().any(|p| p.id == "demo" && p.rail_chips.iter().any(|chip| chip.id == "st")) {
            assert!(Instant::now() < init_by, "the answer of the stand-in to init was not taken in a minute");
            std::thread::sleep(Duration::from_millis(10));
        }
        let cmd_res = host.run_command("demo", "sync", Some(1)).expect("command round-trip");
        assert!(cmd_res.ok);
        assert_eq!(cmd_res.message.as_deref(), Some("ran-sync"));

        host.notify_event(PluginEvent::AgentState {
            pane: 1,
            ts: 100,
            state: "working".into(),
            agent: Some("claude".into()),
            message: None,
            task: None,
            activity: None,
        });
        let mut saw_chip = false;
        let chip_by = Instant::now() + Duration::from_secs(60);
        while Instant::now() < chip_by {
            let list = host.list();
            let d = list.iter().find(|p| p.id == "demo").unwrap();
            if d.rail_chips.iter().any(|c| c.label == "working-now") {
                saw_chip = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(saw_chip, "expected rail chip updated by event");

        // Modify `plugin.toml` on disk -> manifest hash changes -> NeedsApproval and process stopped!
        std::fs::write(
            &manifest_path,
            format!("{manifest_toml}\n[[commands]]\nid = \"extra\"\ntitle = \"Extra\"\n"),
        )
        .unwrap();
        let reload_err = host.reload("demo").unwrap_err();
        assert!(reload_err.contains("needs approval"), "got: {reload_err}");
        let list2 = host.list();
        assert_eq!(
            list2.iter().find(|p| p.id == "demo").unwrap().status,
            PluginStatus::NeedsApproval
        );

        host.shutdown();

        // Enable `stuck` plugin, in a host with a short budget -> killed at its 600 ms init budget and trips circuit breaker after 3 failures.
        let silent = Budgets {
            call_timeout: Duration::from_millis(600),
            pipe_timeout: Duration::from_millis(1000),
            backoff_first: Duration::from_millis(100),
            backoff_second: Duration::from_millis(150),
            failure_window: Duration::from_secs(10),
            max_failures: 3,
            kill_grace: Duration::from_millis(20),
            ..Budgets::default()
        };
        let host = start(Setup {
            plugins_dir: plugins_dir.clone(),
            data_dir: data_dir.clone(),
            sock_path: tmp.join("silent.sock"),
            machine: None,
            safe_mode: false,
            budgets: silent,
            backend: Box::new(TestBackend { enabled: Arc::new(Mutex::new(HashSet::new())), user_configs: Arc::new(Mutex::new(BTreeMap::new())) }),
        });
        host.set_enabled("stuck", true, false, "cli").unwrap();
        let mut stuck_failed = false;
        let stuck_by = Instant::now() + Duration::from_secs(60);
        while Instant::now() < stuck_by {
            let list = host.list();
            let s = list.iter().find(|p| p.id == "stuck").unwrap();
            if matches!(&s.status, PluginStatus::Failed(r) if r.contains("timed out")) && s.pid.is_none() {
                stuck_failed = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(stuck_failed, "stuck plugin should be killed at its init budget");

        host.shutdown();
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn manifest_tools_and_cli_validation_enforces_caps_and_names() {
        // JSON string input_schema and TOML table input_schema both parse.
        let ok_raw = r#"
[plugin]
id = "linear"
name = "Linear"
version = "0.1.0"
run = ["echo"]

[[tools]]
name = "issue_fetch"
description = "Fetch a Linear issue."
input_schema = '{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}'
readonly = true
timeout_ms = 5000

[[cli]]
name = "sync-now"
summary = "Sync Linear issues."
usage = "cursio plugin run linear sync-now [--team ENG]"
"#;
        let parsed = parse_manifest(ok_raw, "linear").expect("valid tools & cli");
        assert_eq!(parsed.tools.len(), 1);
        assert_eq!(parsed.tools[0].name, "issue_fetch");
        assert!(parsed.tools[0].readonly);
        assert_eq!(parsed.tools[0].timeout_ms, 5000);
        assert_eq!(parsed.cli.len(), 1);
        assert_eq!(parsed.cli[0].name, "sync-now");

        // Collision with built-in MCP tool is refused.
        let builtin_raw = r#"
[plugin]
id = "linear"
name = "Linear"
version = "0.1.0"
run = ["echo"]

[[tools]]
name = "pane_list"
description = "Collides with built-in."
"#;
        let err = parse_manifest(builtin_raw, "linear").unwrap_err();
        assert!(err.contains("built-in tool"), "got: {err}");

        // Timeout > 30000 ms is refused.
        let timeout_raw = r#"
[plugin]
id = "linear"
name = "Linear"
version = "0.1.0"
run = ["echo"]

[[tools]]
name = "issue_fetch"
description = "Too slow."
timeout_ms = 30001
"#;
        let err = parse_manifest(timeout_raw, "linear").unwrap_err();
        assert!(err.contains("30000"), "got: {err}");

        // Schema > 16 KiB is refused.
        let big_desc = "x".repeat(17 * 1024);
        let big_schema_raw = format!(
            r#"
[plugin]
id = "linear"
name = "Linear"
version = "0.1.0"
run = ["echo"]

[[tools]]
name = "issue_fetch"
description = "Big schema."
input_schema = '{{"type":"object","description":"{big_desc}"}}'
"#
        );
        let err = parse_manifest(&big_schema_raw, "linear").unwrap_err();
        assert!(err.contains("16384"), "got: {err}");

        // 17 tools is refused.
        let mut seventeen_tools = String::from(
            r#"
[plugin]
id = "linear"
name = "Linear"
version = "0.1.0"
run = ["echo"]
"#,
        );
        for i in 0..17 {
            seventeen_tools.push_str(&format!(
                "\n[[tools]]\nname = \"tool_{i}\"\ndescription = \"Tool {i}\"\n"
            ));
        }
        let err = parse_manifest(&seventeen_tools, "linear").unwrap_err();
        assert!(err.contains("17 tools"), "got: {err}");

        // 17 CLI commands is refused.
        let mut seventeen_cli = String::from(
            r#"
[plugin]
id = "linear"
name = "Linear"
version = "0.1.0"
run = ["echo"]
"#,
        );
        for i in 0..17 {
            seventeen_cli.push_str(&format!(
                "\n[[cli]]\nname = \"cmd-{i}\"\nsummary = \"Cmd {i}\"\n"
            ));
        }
        let err = parse_manifest(&seventeen_cli, "linear").unwrap_err();
        assert!(err.contains("17 cli commands"), "got: {err}");
    }

    #[cfg(unix)]
    #[test]
    fn engine_tool_and_cli_dispatch_truncation_timeout_and_clash() {
        let t0 = Instant::now();
        let mut engine = Engine::new(
            Budgets::default(),
            PathBuf::from("/tmp/cursio-data"),
            None,
            false,
        );
        let raw_a = r#"
[plugin]
id = "a-b"
name = "AB"
version = "0.1.0"
run = ["sh", "-c", "true"]

[[tools]]
name = "fetch"
description = "Fetch item."
readonly = true
timeout_ms = 200

[[cli]]
name = "sync"
summary = "Sync items."
usage = "cursio plugin run a-b sync"
"#;
        let disc_a = DiscoveredPlugin {
            id: "a-b".to_string(),
            dir: PathBuf::from("/tmp/fake-a-b"),
            manifest_sha256: Some("sha-ab".to_string()),
            run_sha256: None,
            manifest: Ok(parse_manifest(raw_a, "a-b").unwrap()),
        };
        let mut approvals = ApprovalStore::default();
        approvals.approve("a-b", disc_a.manifest_sha256.as_ref().unwrap(), "cli", 1);
        let enabled = HashSet::from(["a-b".to_string()]);
        let effects = engine.sync(vec![disc_a.clone()], &enabled, &approvals, &BTreeMap::new(), t0);
        let run_id = effects
            .iter()
            .find_map(|e| match e {
                EngineEffect::Spawn { run_id, .. } => Some(*run_id),
                _ => None,
            })
            .unwrap();
        engine.note_spawned("a-b", run_id, 5001);
        let init_line = effects
            .iter()
            .find_map(|e| match e {
                EngineEffect::SendLine { line, .. } => Some(line.clone()),
                _ => None,
            })
            .unwrap();
        let init_req: RpcRequest = serde_json::from_str(&init_line).unwrap();
        let init_resp = RpcFrame::Response(RpcResponse::ok(
            init_req.id.unwrap(),
            json!({ "protocol": 1 }),
        ))
        .to_line();
        engine.on_stdout_line("a-b", run_id, &init_resp, t0);

        let listed = engine.list_tools();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].mcp_name, "plugin_a_b_fetch");
        assert!(listed[0].readonly);

        // Call tool -> sends `"tool"` RPC and truncates result > 256 KiB.
        let tool_effects = engine
            .call_tool("", "plugin_a_b_fetch", json!({"id": "ENG-1"}), 41, t0)
            .unwrap();
        let tool_line = tool_effects
            .iter()
            .find_map(|e| match e {
                EngineEffect::SendLine { line, .. } => Some(line.clone()),
                _ => None,
            })
            .unwrap();
        let tool_req: RpcRequest = serde_json::from_str(&tool_line).unwrap();
        assert_eq!(tool_req.method, "tool");
        assert_eq!(tool_req.params["name"], "fetch");
        assert_eq!(tool_req.params["caller"], "mcp");

        let huge_text = "A".repeat(MAX_LINE_BYTES - 1024);
        let mut raw_res = ToolCallResult {
            content: vec![
                ToolContentBlock::text(&huge_text),
                ToolContentBlock::text("C".repeat(4096)),
            ],
            is_error: false,
        };
        assert!(raw_res.truncate_to(MAX_LINE_BYTES));
        let combined: String = raw_res.content.iter().map(|b| b.text.as_str()).collect();
        assert!(combined.contains("truncated: tool result exceeded 256 KiB"));
        assert!(combined.len() <= MAX_LINE_BYTES);

        let tool_resp = RpcFrame::Response(RpcResponse::ok(
            tool_req.id.unwrap(),
            json!({
                "content": [{ "type": "text", "text": "issue ENG-1: Ready" }]
            }),
        ))
        .to_line();
        let (done_effects, _) = engine.on_stdout_line("a-b", run_id, &tool_resp, t0);
        let tool_res = done_effects
            .into_iter()
            .find_map(|e| match e {
                EngineEffect::ToolDone { req_token: 41, result } => Some(result),
                _ => None,
            })
            .unwrap()
            .expect("tool succeeded");
        assert_eq!(tool_res.content[0].text, "issue ENG-1: Ready");

        // Call CLI -> sends `"cli"` RPC and returns stdout/stderr/code; undeclared command lists available ones.
        let bad_cli = engine.run_cli("a-b", "nope", vec![], 42, t0).unwrap_err();
        assert_eq!(bad_cli, "a-b has no command nope; it has: sync");

        let cli_effects = engine
            .run_cli("a-b", "sync", vec!["--all".into()], 43, t0)
            .unwrap();
        let cli_line = cli_effects
            .iter()
            .find_map(|e| match e {
                EngineEffect::SendLine { line, .. } => Some(line.clone()),
                _ => None,
            })
            .unwrap();
        let cli_req: RpcRequest = serde_json::from_str(&cli_line).unwrap();
        assert_eq!(cli_req.method, "cli");
        assert_eq!(cli_req.params["name"], "sync");
        assert_eq!(cli_req.params["args"], json!(["--all"]));
        let cli_resp = RpcFrame::Response(RpcResponse::ok(
            cli_req.id.unwrap(),
            json!({ "stdout": "synced 3\n", "stderr": "", "code": 0 }),
        ))
        .to_line();
        let (cli_done, _) = engine.on_stdout_line("a-b", run_id, &cli_resp, t0);
        let cli_res = cli_done
            .into_iter()
            .find_map(|e| match e {
                EngineEffect::CliDone { req_token: 43, result } => Some(result),
                _ => None,
            })
            .unwrap()
            .expect("cli succeeded");
        assert_eq!(cli_res.stdout, "synced 3\n");
        assert_eq!(cli_res.code, 0);

        // Two tool timeouts in a row count as a plugin failure and schedule a backoff restart.
        let _ = engine.call_tool("a-b", "fetch", json!({}), 44, t0).unwrap();
        let t1 = t0 + Duration::from_millis(250);
        let tick1 = engine.tick(t1);
        let err1 = tick1
            .iter()
            .find_map(|e| match e {
                EngineEffect::ToolDone { req_token: 44, result } => Some(result.clone()),
                _ => None,
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(err1, "a-b did not answer in time");
        assert_eq!(engine.slots["a-b"].status, PluginStatus::Running);
        assert_eq!(engine.slots["a-b"].failure_times.len(), 0);

        let _ = engine.call_tool("a-b", "fetch", json!({}), 45, t1).unwrap();
        let t2 = t1 + Duration::from_millis(250);
        let tick2 = engine.tick(t2);
        let err2 = tick2
            .iter()
            .find_map(|e| match e {
                EngineEffect::ToolDone { req_token: 45, result } => Some(result.clone()),
                _ => None,
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(err2, "a-b did not answer in time");
        assert_eq!(engine.slots["a-b"].failure_times.len(), 1);
        assert!(engine.slots["a-b"].restart_at.is_some());

        // Clashing MCP tool names across two enabled plugins (`a-b` tool `fetch` vs `a` tool `b_fetch` -> `plugin_a_b_fetch`).
        let raw_clash = r#"
[plugin]
id = "a"
name = "A"
version = "0.1.0"
run = ["sh", "-c", "true"]

[[tools]]
name = "b_fetch"
description = "Clashes with a-b fetch."
"#;
        let disc_clash = DiscoveredPlugin {
            id: "a".to_string(),
            dir: PathBuf::from("/tmp/fake-a"),
            manifest_sha256: Some("sha-a".to_string()),
            run_sha256: None,
            manifest: Ok(parse_manifest(raw_clash, "a").unwrap()),
        };
        approvals.approve("a", disc_clash.manifest_sha256.as_ref().unwrap(), "cli", 1);
        let both_enabled = HashSet::from(["a-b".to_string(), "a".to_string()]);
        engine.sync(
            vec![disc_a, disc_clash],
            &both_enabled,
            &approvals,
            &BTreeMap::new(),
            t2,
        );
        assert!(engine.slots["a-b"].clashing_tools.contains("fetch"));
        assert!(engine.slots["a"].clashing_tools.contains("b_fetch"));
    }

    // ---- screens: panels and fences --------------------------------------------------------------------------

    /// An engine with one plugin, `demo`, that is running (its first run is 1) and declares the panel `main` and the fence `kanban`.
    fn running_demo(name: &str, t0: Instant) -> (Engine, PathBuf, DiscoveredPlugin, HashSet<String>, ApprovalStore) {
        let tmp = std::env::temp_dir().join(format!("cursio-plugin-surf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let mut engine = Engine::new(Budgets::default(), tmp.clone(), None, false);
        let manifest = parse_manifest(
            "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"true\"]\n[[panels]]\nid = \"main\"\ntitle = \"Main\"\n[[fences]]\nlang = \"kanban\"\n",
            "demo",
        )
        .unwrap();
        let disc = DiscoveredPlugin { id: "demo".to_string(), dir: tmp.clone(), manifest_sha256: Some("sha1".to_string()), run_sha256: None, manifest: Ok(manifest) };
        let mut approvals = ApprovalStore::default();
        approvals.approve("demo", "sha1", "cli", 1);
        let enabled = HashSet::from(["demo".to_string()]);
        engine.sync(vec![disc.clone()], &enabled, &approvals, &BTreeMap::new(), t0);
        assert_eq!(engine.slots["demo"].status, PluginStatus::Running);
        (engine, tmp, disc, enabled, approvals)
    }

    fn text_doc(text: &str) -> Value {
        json!({ "k": "col", "c": [{ "id": "t", "k": "text", "p": { "text": text } }] })
    }

    /// One request from the plugin `demo` (its first run), as the host reads a line of its stdout.
    fn said(engine: &mut Engine, method: &str, params: Value, now: Instant) -> Vec<EngineEffect> {
        let line = json!({ "jsonrpc": "2.0", "id": 5, "method": method, "params": params }).to_string();
        engine.on_stdout_line("demo", 1, &line, now).0
    }

    fn panel_news(effects: &[EngineEffect]) -> Vec<&tsp::Native> {
        effects.iter().filter_map(|effect| match effect { EngineEffect::PanelNews { news, .. } => Some(news), _ => None }).collect()
    }

    fn words_of(news: &tsp::Native) -> String {
        let mut doc = tsp::Doc::default();
        doc.apply_native(news);
        tsp::panel::describe(&doc)
    }

    #[test]
    fn a_panel_is_told_at_once_and_what_comes_within_a_tenth_of_a_second_waits_and_the_last_one_wins() {
        let t0 = Instant::now();
        let (mut engine, tmp, ..) = running_demo("turns", t0);
        let first = said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": text_doc("one") }), t0);
        let told = panel_news(&first);
        assert_eq!(told.len(), 1, "the first document of a panel is told at once");
        assert!(words_of(told[0]).contains("one"));
        let (a, b) = (
            said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": text_doc("two") }), t0 + Duration::from_millis(10)),
            said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": text_doc("three") }), t0 + Duration::from_millis(20)),
        );
        assert!(panel_news(&a).is_empty() && panel_news(&b).is_empty(), "within a tenth of a second the windows are not told again");
        assert!(panel_news(&engine.tick(t0 + Duration::from_millis(50))).is_empty());
        let due = engine.tick(t0 + Duration::from_millis(110));
        let told = panel_news(&due);
        assert_eq!(told.len(), 1, "one document for the turn, not two");
        let said_now = words_of(told[0]);
        assert!(said_now.contains("three") && !said_now.contains("two"), "the last wins: {said_now}");
        assert!(panel_news(&engine.tick(t0 + Duration::from_millis(400))).is_empty(), "nothing is told again when nothing was said");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_document_over_budget_is_refused_with_a_toast_at_most_every_five_seconds_and_the_last_good_one_stays() {
        let t0 = Instant::now();
        let (mut engine, tmp, ..) = running_demo("budget", t0);
        said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": text_doc("good") }), t0);
        // As many nodes as a panel may hold and a little more, written short enough to go in one line of the plugin's output.
        let rows: Vec<Value> = (0..tsp::panel::PANEL_NODES).map(|at| json!({ "id": format!("{at:x}"), "k": "text" })).collect();
        let huge = json!({ "k": "col", "c": rows });
        let refused = said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": huge.clone() }), t0 + Duration::from_millis(200));
        assert!(panel_news(&refused).is_empty(), "a document that is over budget is not told");
        assert!(
            refused.iter().any(|effect| matches!(effect, EngineEffect::BroadcastToast { level, sub: Some(sub), .. } if level == "bad" && sub.contains("nodes"))),
            "{refused:?}"
        );
        assert!(
            refused.iter().any(|effect| matches!(effect, EngineEffect::SendLine { line, .. } if line.contains("\"error\"") && line.contains("nodes"))),
            "the plugin is answered with the error"
        );
        assert!(!refused.iter().any(|effect| matches!(effect, EngineEffect::PanelClosed { .. })), "the last good document is left");
        assert!(engine.slots["demo"].panels["main"].shown);
        let again = said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": huge }), t0 + Duration::from_millis(400));
        assert!(!again.iter().any(|effect| matches!(effect, EngineEffect::BroadcastToast { .. })), "a second toast within five seconds is not shown");
        // A chain of nodes one inside the other, one more than the protocol allows, written as `add` ops so that the line stays shallow.
        let mut ops = vec![json!(["add", "n0", "panel", null, { "id": "n0", "k": "col" }])];
        for level in 1..=tsp::MAX_DEPTH {
            ops.push(json!(["add", format!("n{level}"), format!("n{}", level - 1), null, { "id": format!("n{level}"), "k": "col" }]));
        }
        let too_deep = said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": { "id": "panel", "ops": ops } }), t0 + Duration::from_secs(6));
        assert!(panel_news(&too_deep).is_empty());
        assert!(
            too_deep.iter().any(|effect| matches!(effect, EngineEffect::SendLine { line, .. } if line.contains("deeper"))),
            "a tree deeper than the protocol allows is refused with the reason"
        );
        assert!(
            said(&mut engine, "ui.panel.set", json!({ "panel": "nothere", "doc": text_doc("x") }), t0 + Duration::from_secs(7))
                .iter()
                .any(|effect| matches!(effect, EngineEffect::SendLine { line, .. } if line.contains("not a panel of this plugin"))),
            "a panel that the manifest does not declare is refused"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_panel_is_closed_at_once_when_the_plugin_closes_it_fails_is_turned_off_or_is_gone() {
        let t0 = Instant::now();
        let (mut engine, tmp, ..) = running_demo("closing", t0);
        let closed = |effects: &[EngineEffect]| effects.iter().any(|effect| matches!(effect, EngineEffect::PanelClosed { plugin, panel } if plugin == "demo" && panel == "main"));
        let shown = |engine: &mut Engine, at: Instant| {
            said(engine, "ui.panel.set", json!({ "panel": "main", "doc": text_doc("here") }), at);
        };
        shown(&mut engine, t0);
        assert!(closed(&said(&mut engine, "ui.panel.close", json!({ "panel": "main" }), t0 + Duration::from_millis(5))), "the plugin closes it");
        assert!(!closed(&said(&mut engine, "ui.panel.close", json!({ "panel": "main" }), t0 + Duration::from_millis(6))), "what is not shown is not closed again");
        shown(&mut engine, t0 + Duration::from_secs(1));
        assert!(closed(&engine.fail_plugin("demo", 1, "boom", true, t0 + Duration::from_secs(2))), "a plugin that failed shows nothing");
        // Turned off: taken out of the enabled ones.
        let (mut engine, tmp2, disc2, _, approvals2) = running_demo("closing-off", t0);
        shown(&mut engine, t0);
        let off = engine.sync(vec![disc2.clone()], &HashSet::new(), &approvals2, &BTreeMap::new(), t0 + Duration::from_secs(1));
        assert!(closed(&off), "a plugin that is turned off shows nothing");
        let (mut engine, tmp3, _, enabled3, approvals3) = running_demo("closing-gone", t0);
        shown(&mut engine, t0);
        let gone = engine.sync(Vec::new(), &enabled3, &approvals3, &BTreeMap::new(), t0 + Duration::from_secs(1));
        assert!(closed(&gone), "a plugin that was taken away shows nothing");
        for dir in [tmp, tmp2, tmp3] {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_fence_is_asked_of_the_plugin_that_declares_it_and_answered_with_a_document_or_an_error_or_given_up_after_a_second() {
        let t0 = Instant::now();
        let (mut engine, tmp, ..) = running_demo("fence", t0);
        let asked = engine.fence("demo", "kanban", "todo: a", 7, t0).expect("a fence that the plugin draws");
        let line = asked.iter().find_map(|effect| match effect { EngineEffect::SendLine { line, .. } => Some(line.clone()), _ => None }).expect("the request");
        let sent: Value = serde_json::from_str(&line).unwrap();
        assert_eq!((sent["method"].as_str(), sent["params"]["lang"].as_str(), sent["params"]["code"].as_str()), (Some("fence"), Some("kanban"), Some("todo: a")));
        let answer = json!({ "jsonrpc": "2.0", "id": sent["id"], "result": { "doc": text_doc("drawn") } }).to_string();
        let done = engine.on_stdout_line("demo", 1, &answer, t0 + Duration::from_millis(30)).0;
        assert!(
            done.iter().any(|effect| matches!(effect, EngineEffect::FenceDone { token: 7, result: Ok(news) } if words_of(news).contains("drawn"))),
            "{done:?}"
        );
        // An error is the window's to be told; the plugin is not failed for a block that it could not draw.
        let asked = engine.fence("demo", "kanban", "todo: b", 8, t0).unwrap();
        let sent: Value = serde_json::from_str(&asked.iter().find_map(|effect| match effect { EngineEffect::SendLine { line, .. } => Some(line.clone()), _ => None }).unwrap()).unwrap();
        let answer = json!({ "jsonrpc": "2.0", "id": sent["id"], "error": { "code": "bad", "message": "cannot" } }).to_string();
        let done = engine.on_stdout_line("demo", 1, &answer, t0 + Duration::from_millis(30)).0;
        assert!(done.iter().any(|effect| matches!(effect, EngineEffect::FenceDone { token: 8, result: Err(why) } if why.contains("cannot"))));
        assert_eq!(engine.slots["demo"].status, PluginStatus::Running);
        // Nobody answers: given up after a second.
        engine.fence("demo", "kanban", "todo: c", 9, t0).unwrap();
        assert!(!engine.tick(t0 + FENCE_WAIT / 2).iter().any(|effect| matches!(effect, EngineEffect::FenceDone { .. })));
        assert!(engine.tick(t0 + FENCE_WAIT).iter().any(|effect| matches!(effect, EngineEffect::FenceDone { token: 9, result: Err(_) })));
        // A language the plugin does not declare, a plugin that is not there, and a block that is too long are not asked.
        assert!(engine.fence("demo", "rust", "x", 10, t0).is_err());
        assert!(engine.fence("nobody", "kanban", "x", 11, t0).is_err());
        assert!(engine.fence("demo", "kanban", &"x".repeat(tsp::panel::FENCE_CODE + 1), 12, t0).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn what_the_person_does_in_a_panel_goes_to_the_plugin_as_the_notification_input_and_only_for_a_panel_it_has() {
        let t0 = Instant::now();
        let (mut engine, tmp, ..) = running_demo("input", t0);
        let click = tsp::Input::Pointer { id: "row-1".into(), act: Some("open".into()), button: "left", x: 1.0, y: 2.0 };
        let effects = engine.panel_input("demo", "main", click.clone());
        let line = effects.iter().find_map(|effect| match effect { EngineEffect::SendLine { line, .. } => Some(line.clone()), _ => None }).expect("a line for the plugin");
        let sent: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(sent["method"], json!("input"));
        assert!(sent.get("id").is_none(), "a notification: the plugin is not asked to answer");
        assert_eq!(sent["params"]["panel"], json!("main"));
        assert!(sent["params"]["input"].is_object());
        assert!(engine.panel_input("demo", "other", click.clone()).is_empty(), "a panel the plugin does not have");
        assert!(engine.panel_input("nobody", "main", click).is_empty());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    // ---- buttons and openers ---------------------------------------------------------------------------------

    const BUTTONS_MANIFEST: &str = r#"id = "demo"
name = "Demo"
version = "0.1.0"
run = ["sh", "-c", "true"]

[[pane_actions]]
id = "refresh"
title = "Refresh"
icon = "reload"
when = "agent"

[[pane_actions]]
id = "note"
title = "Note"

[[composer_actions]]
id = "review"
title = "Review PR"
icon = "git-pull-request"

[[openers]]
id = "tables"
title = "Tables"
glob = ["*.sqlite", "*.db"]
"#;

    /// An engine with one plugin, `demo`, that is running (its first run is 1) and declares `BUTTONS_MANIFEST`.
    fn running_buttons(name: &str, t0: Instant) -> (Engine, PathBuf) {
        let tmp = std::env::temp_dir().join(format!("cursio-plugin-buttons-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let mut engine = Engine::new(Budgets::default(), tmp.clone(), None, false);
        let manifest = parse_manifest(BUTTONS_MANIFEST, "demo").unwrap();
        let disc = DiscoveredPlugin { id: "demo".to_string(), dir: tmp.clone(), manifest_sha256: Some("sha1".to_string()), run_sha256: None, manifest: Ok(manifest) };
        let mut approvals = ApprovalStore::default();
        approvals.approve("demo", "sha1", "cli", 1);
        engine.sync(vec![disc], &HashSet::from(["demo"].map(String::from)), &approvals, &BTreeMap::new(), t0);
        assert_eq!(engine.slots["demo"].status, PluginStatus::Running);
        // The plugin has said hello: a plugin that was still at its init would be failed at two seconds, as long as an open waits.
        engine.on_stdout_line("demo", 1, &json!({ "jsonrpc": "2.0", "id": 1, "result": { "protocol": 1 } }).to_string(), t0);
        assert!(engine.slots["demo"].init_deadline.is_none());
        (engine, tmp)
    }

    fn sent_line(effects: &[EngineEffect]) -> Value {
        let line = effects.iter().find_map(|effect| match effect { EngineEffect::SendLine { line, .. } => Some(line.clone()), _ => None }).expect("a line for the plugin");
        serde_json::from_str(&line).unwrap()
    }

    #[test]
    fn the_tables_of_buttons_and_openers_are_read_shown_in_the_summary_and_held_to_their_caps_and_words() {
        let parsed = parse_manifest(BUTTONS_MANIFEST, "demo").expect("valid manifest");
        assert_eq!(parsed.pane_actions.len(), 2);
        assert_eq!((parsed.pane_actions[0].id.as_str(), parsed.pane_actions[0].icon.as_str(), parsed.pane_actions[0].when), ("refresh", "reload", PaneWhen::Agent));
        assert_eq!(parsed.pane_actions[1].when, PaneWhen::Any, "a button that says nothing of `when` is for any pane");
        assert_eq!(parsed.composer_actions[0].title, "Review PR");
        assert_eq!(parsed.openers[0].glob, ["*.sqlite", "*.db"]);
        assert!(parsed.unknown.is_empty(), "the three tables are known now: {:?}", parsed.unknown);
        let t0 = Instant::now();
        let (engine, tmp) = running_buttons("summary", t0);
        let summary = engine.slots["demo"].summary();
        assert_eq!((summary.pane_actions.len(), summary.composer_actions.len(), summary.openers.len()), (2, 1, 1));
        let _ = std::fs::remove_dir_all(&tmp);

        let table = |name: &str, id: &str| format!("[[{name}]]\nid = \"{id}\"\ntitle = \"T\"\nglob = [\"*.x\"]\n");
        let head = "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"true\"]\n";
        let many = |name: &str, count: usize| (0..count).map(|at| table(name, &format!("a{at}"))).collect::<String>();
        for (name, most) in [("pane_actions", MAX_PANE_ACTIONS), ("composer_actions", MAX_COMPOSER_ACTIONS), ("openers", MAX_OPENERS)] {
            assert!(parse_manifest(&format!("{head}{}", many(name, most)), "demo").is_ok(), "{name}: exactly the most is allowed");
            let err = parse_manifest(&format!("{head}{}", many(name, most + 1)), "demo").unwrap_err();
            assert!(err.contains(&format!("at most {most}")), "{name}: {err}");
        }
        let refused = |extra: &str| parse_manifest(&format!("{head}{extra}"), "demo").unwrap_err();
        assert!(refused("[[pane_actions]]\nid = \"a\"\ntitle = \" \"\n").contains("cannot be empty"));
        assert!(refused(&format!("{}{}", table("composer_actions", "a"), table("composer_actions", "a"))).contains("duplicate composer action id `a`"));
        assert!(refused("[[pane_actions]]\nid = \"a\"\ntitle = \"A\"\nwhen = \"sidebar\"\n").contains("sidebar"), "a place that is not one is refused, by name");
        assert!(refused("[[openers]]\nid = \"a\"\ntitle = \"A\"\n").contains("needs 1 to 8 globs"), "an opener with no file to open is no opener");
        assert!(refused("[[openers]]\nid = \"a\"\ntitle = \"A\"\nglob = [\"\"]\n").contains("empty"));
        assert!(refused(&format!("[[openers]]\nid = \"a\"\ntitle = \"A\"\nglob = [\"{}\"]\n", "x".repeat(MAX_GLOB_BYTES + 1))).contains("longer than"));
    }

    #[test]
    fn a_file_is_opened_by_the_plugin_that_declares_the_opener_for_a_name_its_glob_names_and_answered_with_a_document_an_error_or_given_up_after_two_seconds() {
        let t0 = Instant::now();
        let (mut engine, tmp) = running_buttons("open", t0);
        let path = "/p/my data/Orders 2024.SQLite";
        let asked = engine.open("demo", "tables", path, Some(3), 7, t0).expect("a file that the opener names");
        let sent = sent_line(&asked);
        assert_eq!(sent["method"], json!("open"));
        assert_eq!(sent["params"], json!({ "id": "tables", "path": path, "pane": 3 }), "the path goes, and no bytes of the file");
        let answer = json!({ "jsonrpc": "2.0", "id": sent["id"], "result": { "doc": text_doc("three tables") } }).to_string();
        let done = engine.on_stdout_line("demo", 1, &answer, t0 + Duration::from_millis(30)).0;
        assert!(done.iter().any(|effect| matches!(effect, EngineEffect::OpenDone { token: 7, result: Ok(news) } if words_of(news).contains("three tables"))), "{done:?}");
        // Without a pane in front, none is said.
        let asked = engine.open("demo", "tables", "/p/a.db", None, 8, t0).unwrap();
        let sent = sent_line(&asked);
        assert!(sent["params"].get("pane").is_none(), "{sent}");
        // An error is the person's to be told; the plugin is not failed for a file that it could not open.
        let answer = json!({ "jsonrpc": "2.0", "id": sent["id"], "error": { "code": "bad_params", "message": "not a database" } }).to_string();
        let done = engine.on_stdout_line("demo", 1, &answer, t0 + Duration::from_millis(30)).0;
        assert!(done.iter().any(|effect| matches!(effect, EngineEffect::OpenDone { token: 8, result: Err(why) } if why.contains("not a database"))), "{done:?}");
        assert_eq!(engine.slots["demo"].status, PluginStatus::Running);
        // What is not a document is an error, not a document (the budgets of a document are `tsp::panel::news`'s, as for a panel).
        let asked = engine.open("demo", "tables", "/p/b.db", None, 9, t0).unwrap();
        let answer = json!({ "jsonrpc": "2.0", "id": sent_line(&asked)["id"], "result": { "doc": "three tables" } }).to_string();
        let done = engine.on_stdout_line("demo", 1, &answer, t0 + Duration::from_millis(30)).0;
        assert!(done.iter().any(|effect| matches!(effect, EngineEffect::OpenDone { token: 9, result: Err(_) })), "{done:?}");
        // Nobody answers: given up after two seconds, with the small word that says why.
        engine.open("demo", "tables", "/p/c.db", None, 10, t0).unwrap();
        assert!(!engine.tick(t0 + OPEN_WAIT / 2).iter().any(|effect| matches!(effect, EngineEffect::OpenDone { .. })));
        let late = engine.tick(t0 + OPEN_WAIT);
        assert!(late.iter().any(|effect| matches!(effect, EngineEffect::OpenDone { token: 10, result: Err(why) } if why.starts_with("timeout:"))), "{late:?}");
        // What is not asked: an opener that the plugin does not have, a file that no glob names, a plugin that is not there.
        assert!(engine.open("demo", "nothing", "/p/a.db", None, 11, t0).unwrap_err().contains("nothing"));
        assert!(engine.open("demo", "tables", "/p/notes.txt", None, 12, t0).unwrap_err().contains("does not open"));
        assert!(engine.open("demo", "tables", "/p/dir.db/readme", None, 13, t0).is_err(), "the name is held to the glob, not a folder before it");
        assert!(engine.open("nobody", "tables", "/p/a.db", None, 14, t0).is_err());
        // A plugin that stops while a file waits tells the window at once.
        engine.open("demo", "tables", "/p/d.db", None, 15, t0).unwrap();
        let stopped = engine.fail_plugin("demo", 1, "boom", true, t0 + Duration::from_millis(100));
        assert!(stopped.iter().any(|effect| matches!(effect, EngineEffect::OpenDone { token: 15, result: Err(why) } if why == "plugin stopped")), "{stopped:?}");
        assert!(engine.open("demo", "tables", "/p/a.db", None, 16, t0).unwrap_err().contains("not running"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn words_for_the_composer_are_told_to_the_windows_cut_at_a_letter_and_never_sent_to_a_pane() {
        let t0 = Instant::now();
        let (mut engine, tmp) = running_buttons("compose", t0);
        let call = |engine: &mut Engine, text: &str| {
            let line = json!({ "jsonrpc": "2.0", "id": 5, "method": "ui.compose.insert", "params": { "pane": 3, "text": text } }).to_string();
            engine.on_stdout_line("demo", 1, &line, t0)
        };
        let (effects, passed_on) = call(&mut engine, "Review PR 12");
        assert!(passed_on.is_none(), "it is the host's own: nothing is handed to the server, which is where a pane is typed into");
        assert!(effects.iter().any(|effect| matches!(effect, EngineEffect::ComposeInsert { plugin, pane: 3, text } if plugin == "demo" && text == "Review PR 12")), "{effects:?}");
        assert_eq!(sent_line(&effects)["result"], json!({ "ok": true }), "the plugin is told that it was taken");
        assert!(
            !effects.iter().any(|effect| matches!(effect, EngineEffect::Kill { .. } | EngineEffect::Log { .. } | EngineEffect::BroadcastToast { .. })),
            "nothing else is done with it: {effects:?}"
        );
        // Words that are nothing are nothing to put; the plugin is still answered.
        let (effects, _) = call(&mut engine, " \n ");
        assert!(!effects.iter().any(|effect| matches!(effect, EngineEffect::ComposeInsert { .. })));
        assert_eq!(sent_line(&effects)["result"], json!({ "ok": true }));
        // A long text is cut at the most, and not in the middle of a letter.
        let long = "\u{e9}".repeat(MAX_COMPOSE_BYTES);
        let (effects, _) = call(&mut engine, &long);
        let told = effects.iter().find_map(|effect| match effect { EngineEffect::ComposeInsert { text, .. } => Some(text.clone()), _ => None }).expect("the words that fit");
        assert!(told.len() <= MAX_COMPOSE_BYTES && told.chars().all(|letter| letter == '\u{e9}'), "{}", told.len());
        assert_eq!(cut_at("a\u{e9}", 2), "a", "a letter of two bytes is not cut in two");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

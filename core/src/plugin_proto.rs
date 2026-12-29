//! Wire types, manifest schema, and status summaries for Cursio's out-of-process plugin system.
//!
//! Shared between the session-server plugin supervisor (`plugin_host`), the daemon wire protocol (`wire`),
//! and the `cursio plugin` CLI (`plugin_cmd`).

#[cfg(test)]
use crate::wire::PaneInfo;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Current version of the newline-delimited JSON plugin protocol (`init`).
pub const PROTOCOL_VERSION: u32 = 1;

/// Maximum size in bytes of a single newline-delimited JSON line on plugin stdin/stdout (256 KiB).
pub const MAX_LINE_BYTES: usize = 256 * 1024;
/// Maximum size in bytes of a `plugin.toml` manifest file (512 KiB). A plugin of painted scenes keeps the table of every part's motion in its manifest: the twenty scenes of Open Scenes, each cut into the
/// parts that move, come to about 270 KiB (the koi alone are twelve paths of 127 keys), where the sixteen that were one picture a layer came to 33 KiB under the 64 KiB that was the bound.
pub const MAX_MANIFEST_BYTES: usize = 512 * 1024;
/// Maximum size in bytes of a plugin's `kv.json` store on disk (1 MiB).
pub const MAX_KV_BYTES: usize = 1024 * 1024;
/// Maximum size in bytes of a plugin's rolling `log.txt` file on disk (256 KiB).
pub const MAX_LOG_BYTES: usize = 256 * 1024;

/// Maximum number of commands a single plugin may declare in `plugin.toml`.
pub const MAX_COMMANDS: usize = 32;
/// Maximum number of rail chips a single plugin may declare or display at once.
pub const MAX_RAIL_CHIPS: usize = 4;
/// Maximum number of panels a single plugin may declare in `plugin.toml`.
pub const MAX_PANELS: usize = 4;
/// Maximum number of code-fence renderers a single plugin may declare in `plugin.toml`.
pub const MAX_FENCES: usize = 8;
/// Maximum number of buttons in a pane's head that a single plugin may declare (`[[pane_actions]]`).
pub const MAX_PANE_ACTIONS: usize = 4;
/// Maximum number of buttons in a chat's composer that a single plugin may declare (`[[composer_actions]]`).
pub const MAX_COMPOSER_ACTIONS: usize = 4;
/// Maximum number of "Open with" entries that a single plugin may declare (`[[openers]]`).
pub const MAX_OPENERS: usize = 8;
/// Maximum number of globs of one opener, and the longest of them in bytes.
pub const MAX_OPENER_GLOBS: usize = 8;
pub const MAX_GLOB_BYTES: usize = 96;
/// How many pane buttons, composer buttons and openers a window shows of all plugins together (each kind by itself): a plugin
/// that came later than the twelfth has the rest in its commands.
pub const MAX_SHOWN_CONTROLS: usize = 12;
/// The most bytes of words that one `ui.compose.insert` may put on a composer line.
pub const MAX_COMPOSE_BYTES: usize = 16 * 1024;
/// Maximum number of settings a single plugin may declare in `plugin.toml`.
pub const MAX_SETTINGS: usize = 16;
/// Maximum number of MCP tools a single plugin may declare in `[[tools]]` of `plugin.toml`.
pub const MAX_TOOLS: usize = 16;
/// Maximum number of CLI subcommands a single plugin may declare in `[[cli]]` of `plugin.toml`.
pub const MAX_CLI_COMMANDS: usize = 16;
/// Maximum serialized size in bytes of a tool's `input_schema` (16 KiB).
pub const MAX_TOOL_SCHEMA_BYTES: usize = 16 * 1024;
/// Default timeout in milliseconds for a plugin tool call (`5000`).
pub const DEFAULT_TOOL_TIMEOUT_MS: u64 = 5_000;
/// Maximum timeout in milliseconds a plugin tool may declare (`30000`).
pub const MAX_TOOL_TIMEOUT_MS: u64 = 30_000;

/// Maximum number of background scenes a single plugin may declare in `[[backgrounds]]` of `plugin.toml` (b2697; sixteen, thirty-two since the twenty scenes of Open Scenes are all in one plugin, and
/// sixty-four since its nine more, each by day and by night, made thirty-eight).
pub const MAX_BACKGROUNDS: usize = 64;
/// Maximum number of layers of one scene. A part that moves on its own is a layer (a limb, a leaf, a ring), and a part that only carries others (a node) is one too, so a scene made of parts has many.
/// Sixty-four until the paper garden stirred every one of its sixty-one groups and the koi bent in many pieces; ninety-six is what those need, and the window's cost grows with the pixels they cover
/// (`MAX_SCENE_PIXELS`) and with the poses that change in a frame, not with this number.
pub const MAX_BACKGROUND_LAYERS: usize = 96;
/// The most pixels of all the pictures of one scene together, which the window decodes at four bytes each: a part is a picture of its own size (`PluginBackgroundLayer::frame`), so a scene of many parts
/// weighs what the parts cover and not a window's worth for each. Twenty-four million until the scenes of Open Scenes were drawn on the whole of their view box (1.6 across for each high, a tenth
/// more pixels for a picture that fills it): the one that holds most, Braille Stars with eight pictures of the whole canvas, is 24.1 million, which is 96 MB of texture.
pub const MAX_SCENE_PIXELS: u64 = 25_000_000;
/// The longest name of a scene in letters, and the longest path of one of its pictures in bytes.
pub const MAX_BACKGROUND_NAME: usize = 32;
pub const MAX_PICTURE_PATH: usize = 128;
/// The deepest a layer may lie in steps, and the furthest in points that a layer one step deep may follow the pointer on one axis.
pub const MAX_LAYER_DEPTH: f32 = 8.0;
pub const MAX_PARALLAX: f32 = 40.0;
/// The most bytes of one picture file (2 MiB) and of all the pictures of one scene (8 MiB): the window reads them from the plugin's folder (`plugin_scenes`).
pub const MAX_PICTURE_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_SCENE_BYTES: u64 = 8 * 1024 * 1024;
/// What a layer's motion table may hold (`LayerMotion`): the most keys, the shortest and the longest loop in seconds (a loop of a second is a flicker, and one of an hour a layer that is never seen
/// to move), the furthest a key may take the picture from where it lies at rest in shares of the picture's own width and height (a layer that crosses the room goes from past one edge to past the
/// other, which is a share and a half at the most), and the most steps between two keys.
pub const MAX_MOTION_KEYS: usize = 128;
pub const MIN_MOTION_PERIOD: f32 = 2.0;
pub const MAX_MOTION_PERIOD: f32 = 3600.0;
pub const MAX_MOTION_REACH: f32 = 1.5;
pub const MAX_MOTION_STEPS: u32 = 240;
/// What a key may turn, grow and shear a layer by: the most degrees of a turn (two whole turns), the most that a layer may be grown to, and the most degrees of a shear (a shear of ninety is a line).
pub const MAX_MOTION_TURN: f32 = 720.0;
pub const MAX_MOTION_SCALE: f32 = 4.0;
pub const MAX_MOTION_SKEW: f32 = 60.0;
/// How far from the canvas the pivot of a turn may lie, in shares of its width and height (a part that turns about a point beyond its own edge, as a branch about its root, may have it outside the canvas).
pub const MAX_PIVOT_REACH: f32 = 1.5;
/// The most that a layer's picture may hold beyond what the window shows, on each side, in shares of the window's width and height (`PluginBackgroundLayer::bleed`).
pub const MAX_BLEED: f32 = 0.5;
/// What a layer that draws LINES may hold (`LayerStrokes`, the pack `scenes_originals_1to1`): the most lines of one layer, the most points of one line and of one layer together, the widest a line may be (in shares
/// of the canvas's height: a tenth of it is a band, not a line), how far from the canvas a point may lie (in shares of its width and height), and how far along a line, either way, the start of its visible part
/// may be (in lengths of the line: a trail that rides a path of two laps starts two laps before it and ends two after).
pub const MAX_STROKE_LINES: usize = 192;
pub const MAX_STROKE_POINTS: usize = 512;
pub const MAX_STROKE_POINTS_TOTAL: usize = 8192;
pub const MAX_STROKE_WIDTH: f32 = 0.1;
pub const MAX_STROKE_REACH: f32 = 2.0;
pub const MAX_MOTION_ALONG: f32 = 4.0;
/// The first Cursio that reads `[[backgrounds]]`. A manifest that has them names this build, or a newer, in `engines.cursio`, so that an older Cursio refuses the
/// plugin at the turn-on in words that say which Cursio it needs (`plugin_host::backgrounds`).
pub const BACKGROUNDS_SINCE: &str = "0.1.0-alpha.5";
/// The first Cursio that reads `kind = "luau"`, a plugin that is Luau code and no program (b2707). A manifest of that kind names this build, or a newer, in `engines.cursio`, so that an older Cursio
/// (which would ignore the key and then fail to read a plugin that has no `run`) refuses the plugin at the turn-on in words that say which Cursio it needs (`plugin_host::luau_kind`).
pub const LUAU_SINCE: &str = "0.1.0-alpha.6";
/// The first Cursio that reads `[[file_viewers]]`: a manifest that has them names this build, or a newer, in `engines.cursio`, so that an older Cursio (which would ignore the table and
/// offer no viewer) refuses the plugin at the turn-on in words that say which Cursio it needs (`plugin_host::file_viewers`).
pub const FILE_VIEWERS_SINCE: &str = "0.1.0-alpha.15";
/// The first Cursio that reads `[[blocks]]`, the blocks of an answer that a plugin of Luau code draws. A manifest that has them names this build, or a newer, in `engines.cursio`, so that an older Cursio (which
/// would ignore the table and show every such block as code, with no word of why) refuses the plugin at the turn-on in words that say which Cursio it needs (`plugin_host::blocks`).
pub const BLOCKS_SINCE: &str = "0.1.0-alpha.15";
/// The first Cursio that reads `[[message_actions]]` and `[[draft_transforms]]`: a manifest that has either names this build, or a newer, in `engines.cursio`, so that an older Cursio (which would ignore the
/// tables and offer no line) refuses the plugin at the turn-on in words that say which Cursio it needs (`plugin_host::actions`).
pub const ACTIONS_SINCE: &str = "0.1.0-alpha.15";
/// The file of a Luau plugin's own folder that starts it.
pub const LUAU_ENTRY: &str = "init.luau";
/// The ending of the files of a Luau plugin that an approval pins, in any case of letters (`plugin_host::luau_files`): the loader reads files with this ending and no other.
pub const LUAU_EXTENSION: &str = "luau";
/// The most Luau files that a plugin's folder holds, at any depth: the approval pins each of them, and a folder is not made to cost without bound.
pub const MAX_LUAU_FILES: usize = 256;
/// The most bytes that the Luau files of a plugin's folder weigh together.
pub const MAX_LUAU_BYTES: u64 = 8 * 1024 * 1024;
/// The most entries of any kind (files and folders) that are looked at to find the Luau files of a plugin's folder.
pub const MAX_LUAU_ENTRIES: usize = 10_000;

/// Known server event names that a plugin may subscribe to in its `init` reply.
pub const KNOWN_EVENTS: &[&str] = &[
    "pane_started",
    "pane_exited",
    "agent_state",
    "subagent_wake",
    "command_started",
    "command_finished",
    "cwd_changed",
];

// ---- Protocol error codes (small words) -------------------------------------

pub const ERR_REFUSED: &str = "refused";
pub const ERR_BUSY_TYPING: &str = "busy_typing";
pub const ERR_CAP_REACHED: &str = "cap_reached";
pub const ERR_UNKNOWN_METHOD: &str = "unknown_method";
pub const ERR_BAD_PARAMS: &str = "bad_params";
pub const ERR_TIMEOUT: &str = "timeout";
pub const ERR_NOT_YOURS: &str = "not_yours";
/// The plugin did not declare the word of `capabilities` that the call asks for (the first one that Cursio keeps: `places`, b2702).
pub const ERR_PERMISSION_DENIED: &str = "permission_denied";

// ---- Line-delimited JSON RPC framing ----------------------------------------

/// Outgoing or incoming request or notification (`id` is `None` for notifications).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default = "empty_object")]
    pub params: Value,
}

fn empty_object() -> Value {
    Value::Object(Default::default())
}

impl RpcRequest {
    pub fn call(id: impl Into<Value>, method: impl Into<String>, params: impl Serialize) -> Self {
        RpcRequest {
            id: Some(id.into()),
            method: method.into(),
            params: serde_json::to_value(params).unwrap_or_else(|_| empty_object()),
        }
    }

    pub fn notify(method: impl Into<String>, params: impl Serialize) -> Self {
        RpcRequest {
            id: None,
            method: method.into(),
            params: serde_json::to_value(params).unwrap_or_else(|_| empty_object()),
        }
    }
}

/// Outgoing or incoming response to a request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcResponse {
    pub id: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl RpcResponse {
    pub fn ok(id: Value, result: impl Serialize) -> Self {
        RpcResponse {
            id,
            result: Some(serde_json::to_value(result).unwrap_or(Value::Null)),
            error: None,
        }
    }

    pub fn err(id: Value, code: impl Into<String>, message: impl Into<String>) -> Self {
        RpcResponse {
            id,
            result: None,
            error: Some(RpcError {
                code: code.into(),
                message: message.into(),
            }),
        }
    }
}

/// Error object with a small-word `code` (`refused`, `busy_typing`, `cap_reached`,
/// `unknown_method`, `bad_params`, `timeout`, `not_yours`, `permission_denied`) and human-readable `message`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcError {
    #[serde(deserialize_with = "deserialize_code")]
    pub code: String,
    pub message: String,
}

fn deserialize_code<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = Value::deserialize(deserializer)?;
    match v {
        Value::String(s) => Ok(s),
        Value::Number(n) => Ok(n.to_string()),
        other => Ok(other.to_string()),
    }
}

/// A single decoded JSON line over the plugin's stdio pipe.
#[derive(Clone, Debug, PartialEq)]
pub enum RpcFrame {
    Request(RpcRequest),
    Response(RpcResponse),
}

impl RpcFrame {
    /// Parses one newline-delimited JSON message (at most `MAX_LINE_BYTES`).
    pub fn parse_line(line: &str) -> Result<Self, String> {
        if line.len() > MAX_LINE_BYTES {
            return Err(format!("line exceeds maximum size of {MAX_LINE_BYTES} bytes"));
        }
        let value: Value = serde_json::from_str(line.trim()).map_err(|e| format!("invalid json: {e}"))?;
        let Some(obj) = value.as_object() else {
            return Err("message must be a JSON object".into());
        };
        if obj.contains_key("method") {
            let req: RpcRequest = serde_json::from_value(value).map_err(|e| format!("invalid request: {e}"))?;
            Ok(RpcFrame::Request(req))
        } else if obj.contains_key("result") || obj.contains_key("error") {
            let resp: RpcResponse = serde_json::from_value(value).map_err(|e| format!("invalid response: {e}"))?;
            Ok(RpcFrame::Response(resp))
        } else {
            Err("object has neither `method` nor `result`/`error`".into())
        }
    }

    pub fn to_line(&self) -> String {
        match self {
            RpcFrame::Request(req) => serde_json::to_string(req).unwrap_or_default(),
            RpcFrame::Response(resp) => serde_json::to_string(resp).unwrap_or_default(),
        }
    }
}

// ---- Visual tones & UI items ------------------------------------------------

/// What a toast offers to do (`ui.toast { action: { label, command } }`): a button with a label, and the name of a command of the plugin that made the
/// toast. A press runs that command once, as a command of the one search is run, and the toast goes. A toast that says none is the message it always was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToastAction {
    pub label: String,
    pub command: String,
}

impl ToastAction {
    /// The most characters that a label or a command name may have: more is not an action but a paragraph.
    pub const MOST: usize = 80;

    /// The action as a plugin wrote it: an object with a `label` and a `command`, neither empty, neither long, neither with a control character in it.
    /// The label is read without the characters that turn a line round (`wire::without_turning`: the button shows what a plugin wrote, and reads from
    /// the left as it is); a command is a name of the plugin's, and a name that has one of them is no command of it. Anything else is no action (a
    /// plugin that sends a wrong one is told, and the toast is not shown as if it had none).
    pub fn read(value: &serde_json::Value) -> Option<ToastAction> {
        let word = |text: &str| {
            let text = text.trim();
            (!text.is_empty() && text.chars().count() <= Self::MOST && !text.chars().any(char::is_control)).then(|| text.to_string())
        };
        let said = |key: &str| value.get(key)?.as_str();
        let command = word(said("command")?).filter(|command| !command.chars().any(crate::wire::is_turning))?;
        Some(ToastAction { label: word(&crate::wire::without_turning(said("label")?))?, command })
    }
}

/// Visual tone for plugin rail chips, panel lines, and toasts. A plugin in any language says it in one of these words, and the
/// plain ones people reach for (`ok`, `warning`, `error`) are read as the tone they mean: a toast that was dropped for its
/// word would be a plugin that seems not to work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    #[serde(alias = "ok")]
    Good,
    #[serde(alias = "warning")]
    Warn,
    #[serde(alias = "error")]
    Bad,
    Info,
}

impl Tone {
    pub fn word(self) -> &'static str {
        match self {
            Tone::Neutral => "neutral",
            Tone::Accent => "accent",
            Tone::Good => "good",
            Tone::Warn => "warn",
            Tone::Bad => "bad",
            Tone::Info => "info",
        }
    }
}

/// A compact status chip contributed by a plugin to the rail (`ui.rail.set` / `init`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RailChip {
    pub id: String,
    #[serde(default, alias = "title")]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

/// State of a plugin panel updated by `ui.panel.set` (kept per plugin; drawn by `plugins_4_surfaces`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginPanelState {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub content: Value,
}

// ---- Manifest schema (`plugin.toml`) ----------------------------------------

/// A command declared by a plugin (`[[commands]]` in `plugin.toml` or returned in `init`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginCommandSpec {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A rail chip slot declared in `[[rail]]` of `plugin.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginRailSpec {
    pub id: String,
    #[serde(default, alias = "label")]
    pub title: String,
}

/// A side panel declared by a plugin (`[[panels]]` in `plugin.toml` or returned in `init`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginPanelSpec {
    pub id: String,
    pub title: String,
}

/// A code-fence block language declared in `[[fences]]` of `plugin.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginFenceSpec {
    pub lang: String,
}

/// What a plugin of Luau code says of drawing the messages of a Thread (`[messages]` in `plugin.toml`, read by `plugin_host::messages` and drawn by `plugin_message`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginMessagesSpec {
    /// The version of the contract of the subject and the tree that the plugin was written for (`plugin_message::API`).
    pub api: u32,
    /// The kinds of message it draws, `agent` and `user`; none said is both.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<String>,
}

/// A block of an answer that a plugin of Luau code draws, declared in `[[blocks]]` of `plugin.toml`: the fenced blocks that are written in `lang` are drawn by the function `call` of the plugin's code.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginBlockSpec {
    pub lang: String,
    /// The function of the plugin's code that draws a block of this language. A manifest that names none gets `block_` and the language, each letter that a name cannot hold turned to `_`
    /// (`plugin_host::blocks::call_of`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
}

/// Which panes a button in a pane's head is for (`when` of `[[pane_actions]]`): any pane, a pane that shows a chat, a pane that shows
/// a terminal screen, or a pane that has an agent in it (whichever form it is shown in).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaneWhen {
    #[default]
    Any,
    Chat,
    Terminal,
    Agent,
}

impl PaneWhen {
    #[cfg(test)]
    pub fn word(self) -> &'static str {
        match self {
            PaneWhen::Any => "any",
            PaneWhen::Chat => "chat",
            PaneWhen::Terminal => "terminal",
            PaneWhen::Agent => "agent",
        }
    }

    /// Whether a pane is one this is for: `chat` says it shows a chat (and not a screen), `agent` says an agent is in it.
    pub fn holds(self, chat: bool, agent: bool) -> bool {
        match self {
            PaneWhen::Any => true,
            PaneWhen::Chat => chat,
            PaneWhen::Terminal => !chat,
            PaneWhen::Agent => agent,
        }
    }
}

/// A button in the head of a pane, declared in `[[pane_actions]]` of `plugin.toml`. A click is the plugin's command `id`, run for that
/// pane (the same request as `PluginRunCommand`, with the pane): a plugin that does not know the command answers with an error, and the
/// person is told in plain words that the button's command did not run.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginPaneActionSpec {
    pub id: String,
    pub title: String,
    /// The name of a picture Cursio knows (`reload`, `gear`, `play`, `git` ...); one it does not know is drawn as a bolt.
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub when: PaneWhen,
}

/// A button in the composer of a chat, declared in `[[composer_actions]]` of `plugin.toml`. A click is the plugin's command `id`, run
/// for the chat's pane. What the plugin answers with is words for the composer line (`ui.compose.insert`): they are never sent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginComposerActionSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub icon: String,
}

/// A way to open a file that a plugin offers in the menu of the Files panel (`Open with <plugin>`), declared in `[[openers]]`. `glob`
/// says which files: `["*.sqlite", "*.db"]` (see `glob_matches`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginOpenerSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub glob: Vec<String>,
}

impl PluginOpenerSpec {
    /// Whether this opener is offered for a file.
    pub fn opens(&self, path: &str) -> bool {
        self.glob.iter().any(|glob| glob_matches(glob, path))
    }
}

/// A way that a plugin of Luau code draws the one file the person opens with it (`Open with TITLE`), declared in `[[file_viewers]]`. It names the files by their ending (`extensions`, in lower
/// case, without the dot) and by their exact name (`filenames`), and nothing else: no glob and no folder. The code that draws is the plugin's function `view_ID` (`plugin_host::file_viewers`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginFileViewerSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub filenames: Vec<String>,
}

/// A line that a plugin of Luau code adds to the menu of the words that a person selected in a message of a Thread, and to the menu of a message (`[[message_actions]]`). It is DATA in the manifest and CODE in
/// the plugin: the manifest says what the line is called, what it may be run on and where its result may go, and the plugin's function `act_ID` makes the result from the one excerpt or the one message that the
/// person chose it for (`plugin_host::actions`, `plugin_action`). `on` is `selection` and `message`, none said is both; `roles` is `agent` and `user`, none said is both; `to` is where the words that it makes go, and
/// only after the person has seen them and said yes: `draft` (the field of this Thread, which is the one that nothing is sent from), `new_thread` (the field of a new Thread, unsent) or `clipboard`; none said is `draft`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginMessageActionSpec {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to: String,
}

/// A way that a plugin of Luau code rewrites the draft in the field of a Thread, when the person asks for it by name (`[[draft_transforms]]`): the plugin's function `transform_ID` is given the words of the draft
/// or of what is selected in it, and makes the words that may take their place after the person has seen the change (`plugin_host::actions`, `plugin_action`). `on` is `draft` and `selection`, none said is both.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginDraftTransformSpec {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
}

/// Whether a file's path is one that a glob names. `*` stands for any run of letters but `/`, `**` for any run, `**/` for any number of
/// folders (none too: `docs/**/*.md` is `docs/a.md`), `?` for one letter, and the case of letters does not matter (`*.sqlite` is
/// `Orders.SQLite`). A glob with no `/` is held against the name of the file; one with a `/` against the end of the path, from a
/// folder's start (`data/*.csv` is `/p/data/a b.csv` and not `/p/mydata/a.csv`); one that starts with `/` against the whole path.
/// Spaces and other letters are what they are: they are not special. An empty glob names nothing.
pub fn glob_matches(glob: &str, path: &str) -> bool {
    #[derive(Clone, Copy)]
    enum Part {
        Letter(char),
        One,
        Run,
        Deep,
        Folders,
    }
    let glob = glob.trim();
    if glob.is_empty() || path.is_empty() {
        return false;
    }
    let mut parts: Vec<Part> = Vec::new();
    let mut letters = glob.chars().flat_map(char::to_lowercase).peekable();
    while let Some(letter) = letters.next() {
        parts.push(match letter {
            '*' if letters.peek() == Some(&'*') => {
                while letters.peek() == Some(&'*') {
                    letters.next();
                }
                if letters.peek() == Some(&'/') {
                    letters.next();
                    Part::Folders
                } else {
                    Part::Deep
                }
            }
            '*' => Part::Run,
            '?' => Part::One,
            other => Part::Letter(other),
        });
    }
    // What is looked at is the end of a long path: a name is never so long that its start is the point.
    let text: Vec<char> = path.chars().flat_map(char::to_lowercase).collect();
    let text = &text[text.len().saturating_sub(1024)..];
    let fits = |from: usize| -> bool {
        let rest = &text[from..];
        // `ahead[at]`: the parts from here on hold for the letters of `rest` from `at` on.
        let mut ahead = vec![false; rest.len() + 1];
        ahead[rest.len()] = true;
        for part in parts.iter().rev() {
            let mut here = vec![false; rest.len() + 1];
            // `folders[at]`: some letters from `at` on, the last of them a `/`, are what `**/` took.
            let mut folders = vec![false; rest.len() + 1];
            for at in (0..=rest.len()).rev() {
                let next = rest.get(at).copied();
                here[at] = match part {
                    Part::Letter(want) => next == Some(*want) && ahead[at + 1],
                    Part::One => next.is_some_and(|got| got != '/') && ahead[at + 1],
                    Part::Run => ahead[at] || (next.is_some_and(|got| got != '/') && here[at + 1]),
                    Part::Deep => ahead[at] || (next.is_some() && here[at + 1]),
                    Part::Folders => {
                        folders[at] = next.is_some() && ((next == Some('/') && ahead[at + 1]) || folders[at + 1]);
                        ahead[at] || folders[at]
                    }
                };
            }
            ahead = here;
        }
        ahead[0]
    };
    if !glob.contains('/') {
        let name = text.iter().rposition(|letter| *letter == '/').map_or(0, |slash| slash + 1);
        return fits(name);
    }
    if glob.starts_with('/') {
        return fits(0);
    }
    std::iter::once(0).chain(text.iter().enumerate().filter(|(_, letter)| **letter == '/').map(|(at, _)| at + 1)).any(fits)
}

/// Schema kind of a plugin setting (`[[settings]] kind = "switch"|"number"|"text"|"choice"`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingKind {
    #[serde(alias = "bool", alias = "boolean")]
    Switch,
    #[serde(alias = "int", alias = "integer", alias = "float")]
    Number,
    #[default]
    #[serde(alias = "string")]
    Text,
    Choice,
}

/// One setting declared in `[[settings]]` of `plugin.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginSettingSpec {
    pub key: String,
    pub kind: SettingKind,
    #[serde(alias = "label")]
    pub title: String,
    pub default: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Setting schema paired with its current value from `[plugin.<id>]` in `config.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginSettingSummary {
    pub key: String,
    pub kind: SettingKind,
    #[serde(default)]
    pub title: String,
    pub default: Value,
    pub value: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Default JSON schema for a plugin tool when `input_schema` is omitted.
pub fn default_tool_schema() -> Value {
    serde_json::json!({ "type": "object", "properties": {} })
}

/// Default timeout in milliseconds for a plugin tool (`5000`).
pub fn default_tool_timeout_ms() -> u64 {
    DEFAULT_TOOL_TIMEOUT_MS
}

fn deserialize_tool_schema<'de, D>(deserializer: D) -> Result<Value, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Value::deserialize(deserializer)?;
    match raw {
        Value::String(s) => {
            if s.len() > MAX_TOOL_SCHEMA_BYTES {
                return Err(serde::de::Error::custom(format!(
                    "input_schema exceeds maximum size of {MAX_TOOL_SCHEMA_BYTES} bytes (16 KiB)"
                )));
            }
            let parsed: Value = serde_json::from_str(&s).map_err(|err| {
                serde::de::Error::custom(format!("input_schema is not valid JSON: {err}"))
            })?;
            if !parsed.is_object() {
                return Err(serde::de::Error::custom(
                    "input_schema JSON string must decode to a JSON object",
                ));
            }
            Ok(parsed)
        }
        Value::Object(_) => Ok(raw),
        _ => Err(serde::de::Error::custom(
            "input_schema must be a TOML table or a JSON object string",
        )),
    }
}

fn deserialize_opt_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

/// One MCP tool declared in `[[tools]]` of `plugin.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginToolSpec {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_tool_schema", deserialize_with = "deserialize_tool_schema")]
    pub input_schema: Value,
    #[serde(default)]
    pub readonly: bool,
    #[serde(default = "default_tool_timeout_ms")]
    pub timeout_ms: u64,
}

/// One CLI command declared in `[[cli]]` of `plugin.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginCliSpec {
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default, deserialize_with = "deserialize_opt_string", skip_serializing_if = "String::is_empty")]
    pub usage: String,
}

/// One scene for the ground behind an empty Thread, declared in `[[backgrounds]]` of `plugin.toml` (b2697). DATA ONLY: the layers are pictures of the plugin's own folder,
/// from the back to the front, and the window draws them itself; no program of the plugin runs for a scene, so a plugin may have no `run`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginBackgroundSpec {
    pub id: String,
    /// What the list of Settings calls the scene, in the plugin's own words.
    pub name: String,
    #[serde(default)]
    pub layers: Vec<PluginBackgroundLayer>,
    /// How far, in points, a layer that lies one step deep follows the pointer: nothing by default, a scene that stands still.
    #[serde(default)]
    pub parallax: PluginParallax,
    /// What the scene does for a window that asks for less motion: `still` (the layers at rest, the default) or `off` (nothing is drawn).
    #[serde(default)]
    pub reduced_motion: crate::plugin_scenes::ReducedMotion,
    /// How the scene answers a hand in the margins beside the reading column: nothing by default (only the spring of the layers that follow the pointer). The window draws it itself (`PointerAnswer`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointer: Option<PointerAnswer>,
    /// The shape of the scene's canvas, its width over its height (1.7778 for 1920 by 1080): the drawing that its parts are cut from (`PluginBackgroundLayer::frame`). A scene whose layers are all whole
    /// pictures has no use for it (the first picture's own shape is the canvas); a scene with a part or a node must say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canvas: Option<f32>,
    /// The name of a program of the app that draws the scene by the pixel over its first layer, one of those the window carries (`chat_ui::shader_scenes`): none by default. A plugin ships no program; a name
    /// the window does not carry, and a computer that cannot run one, leave the first layer as it lies, so the scene is a still picture there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader: Option<String>,
    /// Whether the scene is made for a dark window (`true`) or a light one (`false`): the card of scenes stands it under that kind of window, and a program is told which of its two looks to draw. Not said:
    /// the card measures the first picture, as it did before the word was there, and a program draws its light look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<bool>,
    /// The id of the scene of this plugin that is the same scene made for the other kind of window (a scene for a light window and its twin for a dark one): the card names it under the scene's tile.
    /// Not said: the scene has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin: Option<String>,
}

/// What the window draws over a scene where the hand is in the margins beside the reading column (`pointer = "ripples"`): a press or a drag raises rings that spread, cross and fade (`ripples`), a press
/// drops a morsel that the layers that say `lure` lean towards (`lure`), a press pours grains that fall and settle (`grains`), or the pointer wakes points of light near it that fade (`sparkle`).
/// A scene names the one that suits its picture; the code is the window's, so the plugin stays data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PointerAnswer {
    Ripples,
    Lure,
    Grains,
    Sparkle,
}

/// How a layer answers the session behind the scene (`answer = { busy = 1.2, waiting = 0.3 }` in the layer's table): the window tells every scene how the agent stands (at work, how busy, waited for, failed)
/// and each layer says how much of that it shows. `busy` is how much quicker the layer's own motion goes at the full pace of work (a number below nothing is slower; no layer stands still, the window keeps a floor),
/// `waiting` how much more of the layer shows, in a slow breath, while the person is waited for (below nothing, how much less: a hill over a lit sky lets the sky through), and `lure` how far, in shares of its
/// own width, the layer leans towards a morsel that was dropped (`PointerAnswer::Lure`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerAnswer {
    #[serde(default)]
    pub busy: f32,
    #[serde(default)]
    pub waiting: f32,
    #[serde(default)]
    pub lure: f32,
}

/// One layer of a scene: a picture of the plugin's folder (a PNG, JPEG or WebP path below it) and how deep it lies, from 0 (it stands still) up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginBackgroundLayer {
    pub picture: String,
    #[serde(default)]
    pub depth: f32,
    /// How much of the layer shows at rest, in the still picture and for a window that asked for less motion: all of it by default, 0 for a layer that only a moving scene shows (the other phase of
    /// a pattern that breathes), and no more than 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    /// What the layer does while the scene moves (`[backgrounds.layers.motion]`): none by default, a layer that stays where it lies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<LayerMotion>,
    /// How much more than the window shows the picture holds on each side, in shares of the window's width (left and right) and of its height (above and below): nothing by default, a picture that is the window's own.
    /// A layer that moves and has something at an edge is drawn with a bleed, and the window places the picture so that the part it shows is where it would be without one, so a shift of the layer never shows
    /// the edge of its picture. From 0 to `MAX_BLEED`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bleed: Option<f32>,
    /// How the layer answers the session behind the scene (`LayerAnswer`): none by default, a layer that shows nothing of how the agent stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<LayerAnswer>,
    /// Where on the scene's canvas the picture lies, where it is a PART cut out of the whole drawing (a limb, a leaf, a ring) and not the whole of it: the picture is only as large as the part is, and the
    /// window lays it where it was. None by default, a picture that is the whole canvas. A layer with a frame is shifted in shares of the canvas, not of its own picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<LayerFrame>,
    /// The layer, by its place in `layers` (counting from 0, and an earlier one), that this layer moves WITH: the parent's turn, growth and shift carry this layer along (a flipper goes with the turtle, a
    /// leaf with its stem), and this layer's own motion is on top of it. None by default, a layer that moves by itself. A layer with no `picture` is a NODE: it draws nothing and only carries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<usize>,
    /// Lines that the layer DRAWS in place of a picture (`LayerStrokes`): none by default. A layer with lines has no `picture` and is part of a drawing, so the scene needs a `canvas`. Many small things that
    /// share a loop (the dots of a pen that go along their lines, a beam that runs along a ridge, a trail behind a comet) are one layer with many lines, and not a layer for each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strokes: Option<LayerStrokes>,
}

/// Where a part lies on its scene's canvas, in shares of the canvas's width (`x`, `width`) and height (`y`, `height`) from its top left corner: a part lies on the canvas as a part of the drawing does, and
/// may reach a little beyond an edge where its own shift would show more than the canvas holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerFrame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LayerFrame {
    /// What is wrong with a frame, in words that follow "frame": nothing when every number is one, the part has a size and is at most two canvases across and down, and its corner is at most half a canvas beyond
    /// an edge.
    pub fn problem(&self) -> Option<&'static str> {
        if ![self.x, self.y, self.width, self.height].iter().all(|number| number.is_finite()) {
            return Some("has a number that is not a number");
        }
        if self.width <= 0.0 || self.height <= 0.0 {
            return Some("has no size");
        }
        if self.width > 2.0 || self.height > 2.0 {
            return Some("is more than two canvases across or down");
        }
        if !(-0.5..=1.5).contains(&self.x) || !(-0.5..=1.5).contains(&self.y) {
            return Some("lies more than half a canvas beyond an edge");
        }
        None
    }

    /// The frame as `[x, y, width, height]`.
    pub fn rect(&self) -> [f32; 4] {
        [self.x, self.y, self.width, self.height]
    }
}

/// What one layer does while its scene moves, as a loop of `period` seconds over a few KEYS: `at` runs from 0 to 1 along the loop, and each key says where the layer's picture is shifted to (`x`, `y`: shares
/// of the picture's own width and height, positive to the right and down) and how much of it shows (`opacity`: the layer's opacity at rest where a key says none). Between two keys the pose goes by `ease`
/// (`smooth`, the default, has no slope at a key; `linear`; `steps` jumps `steps` times between two keys, the last at the key). A loop that `alternate`s goes along the keys and back in one period; one that
/// does not must end where it began, so that neither shows a seam. `phase` (0 to 1) is how far into the loop the layer is at second 0, as a negative delay in a stylesheet. A layer is shifted as a
/// picture and nothing grows it: a layer that moves and has something at an edge that the shift would show is drawn with a `bleed` (the picture then holds more than the window does), and the base of a
/// scene, which has, stays where it lies. The window works every pose out from one number, the scene's clock, so a layer is in the same place at the same second on every machine (`plugin_scenes::motion`).
/// A key may also TURN the layer (`rotate`), GROW it (`scale`) and SHEAR it (`skew`), each about the table's `pivot`, and a layer that `follows` another is carried by what the other does (`plugin_scenes::nest`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerMotion {
    pub period: f32,
    #[serde(default)]
    pub ease: MotionEase,
    #[serde(default)]
    pub steps: u32,
    #[serde(default)]
    pub alternate: bool,
    #[serde(default)]
    pub phase: f32,
    pub keys: Vec<MotionKey>,
    /// The point that a turn, a growth and a shear are about, as shares of the canvas's width and height from its top left corner (`[0.5, 0.5]` is the middle of the canvas): the root of a stem, the shoulder of a
    /// flipper. None by default, the middle of the layer's own picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<[f32; 2]>,
}

/// How the pose goes from one key to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MotionEase {
    Linear,
    #[default]
    Smooth,
    Steps,
}

/// One key of a motion table: the pose of the layer at `at` (0 to 1) of its loop. Where `opacity` is none the layer shows what it shows at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MotionKey {
    pub at: f32,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    /// How many degrees the layer is turned about the layer's `pivot`, clockwise on the screen where it is more than nothing: none by default.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotate: f32,
    /// How much the layer is grown about the pivot, 1 for its own size: a key that says none is 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    /// How many degrees the layer is sheared along its width about the pivot, as `skewX` of a stylesheet: none by default.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skew: f32,
    /// How much more the layer is grown DOWN than across, about the pivot, as `scaleY` of a stylesheet on top of `scale` (a ribbon that stretches, a radius that lengthens): a key that says none is 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_y: Option<f32>,
    /// For a layer that draws lines (`LayerStrokes`): how far along each of its lines the visible part of it BEGINS, in lengths of the line from its start (below nothing: not yet begun; above 1: past its end), as
    /// `stroke-dashoffset` of a stylesheet moves a dash. The visible part is `window` of a line long from there. None by default.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub along: f32,
}

/// Whether a number is nothing, for a table that leaves out what it does not say.
fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

/// The points that a layer one step deep follows the pointer across and down (`parallax = { x = 12, y = 6 }`), each from -`MAX_PARALLAX` to `MAX_PARALLAX`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginParallax {
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
}

/// Lines that a layer draws in place of a picture (`[backgrounds.layers.strokes]`, the pack `scenes_originals_1to1`): a pen's dots that go along the line they draw, a beam that runs along a ridge, a trail behind a
/// comet, the many strokes of a drawing that is drawn while you watch. They are DATA like the pictures: each line is points on the scene's canvas, the layer says how wide they are, what colour, and how much of a
/// line shows at once, and the layer's own table of motion says where along its lines that part BEGINS (`MotionKey::along`) and how much of the layer shows, in a loop of one period that every line shares
/// (each line is `phase` of the loop ahead, as a negative delay in a stylesheet is). So one layer plays many small things from one table, and no program of the plugin runs for any of them. The lines are drawn in
/// the layer's own place on the canvas, carried by the layers it follows, as a picture would be.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerStrokes {
    /// How wide a line is, in shares of the canvas's height, from more than nothing to `MAX_STROKE_WIDTH`.
    pub width: f32,
    /// The colour, red then green then blue, each from 0 to 255; how much of it shows is the layer's own opacity (at rest and in its table of motion) and each line's.
    pub color: [u8; 3],
    /// How much of a line shows at once, in lengths of the line, from 0 to 2: 1 is the whole line, a share is a dash that runs along it, and 0 is a dot at the place `along` says (round, as wide as the line).
    #[serde(default)]
    pub window: f32,
    /// Where along its lines the visible part begins when the scene stands still (a window that asks for less motion, or a layer with no table of motion), in lengths of a line from its start: the start by default.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub at_rest: f32,
    pub lines: Vec<StrokeLine>,
}

/// One line of a layer that draws lines: its points, and how far into the layer's loop it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StrokeLine {
    /// The points the line goes through, flat: `x0, y0, x1, y1, ...`, each pair in shares of the canvas's width (`x`) and height (`y`) from its top left corner. At least two points, and at most `MAX_STROKE_POINTS`.
    pub points: Vec<f32>,
    /// How far into the layer's loop the line is at second 0, 0 to 1 (the layer's own `phase` is added): none by default.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub phase: f32,
    /// How much of the layer's own opacity the line has, 0 to 1: all of it by default.
    #[serde(default = "whole", skip_serializing_if = "is_whole")]
    pub opacity: f32,
}

/// The default of a line's opacity: all of the layer's.
fn whole() -> f32 {
    1.0
}

/// Whether a line's opacity is all of the layer's, for a table that leaves out what it does not say.
fn is_whole(value: &f32) -> bool {
    *value == 1.0
}

impl LayerStrokes {
    /// What is wrong with the lines, in words that follow "lines": nothing when every number is one, the width is a width, the window is from 0 to 2, there are at most `MAX_STROKE_LINES` lines of at least two points
    /// each (and `MAX_STROKE_POINTS` at the most), the layer holds at most `MAX_STROKE_POINTS_TOTAL` points, each point lies within `MAX_STROKE_REACH` of the canvas, and each phase and opacity is from 0 to 1.
    pub fn problem(&self) -> Option<String> {
        if !self.width.is_finite() || self.width <= 0.0 || self.width > MAX_STROKE_WIDTH {
            return Some(format!("have a width of {}, which must be more than nothing and at most {MAX_STROKE_WIDTH} of the canvas's height", self.width));
        }
        if !self.window.is_finite() || !(0.0..=2.0).contains(&self.window) {
            return Some(format!("show {} of a line at once, which must be from 0 to 2 of its length", self.window));
        }
        if !self.at_rest.is_finite() || self.at_rest.abs() > MAX_MOTION_ALONG {
            return Some(format!("begin at {} of a line at rest, which must be from -{MAX_MOTION_ALONG} to {MAX_MOTION_ALONG} of its length", self.at_rest));
        }
        if self.lines.is_empty() || self.lines.len() > MAX_STROKE_LINES {
            return Some(format!("are {} (from 1 to {MAX_STROKE_LINES} lines are allowed)", self.lines.len()));
        }
        let mut total = 0usize;
        for (number, line) in self.lines.iter().enumerate() {
            let points = line.points.len() / 2;
            total += points;
            if line.points.len() % 2 != 0 || !(2..=MAX_STROKE_POINTS).contains(&points) {
                return Some(format!("have a line {} of {} numbers, which must be from 2 to {MAX_STROKE_POINTS} points of two numbers each", number + 1, line.points.len()));
            }
            if line.points.iter().any(|at| !at.is_finite() || at.abs() > MAX_STROKE_REACH) {
                return Some(format!("have a line {} with a point that is not a number or lies further than {MAX_STROKE_REACH} of the canvas from its corner", number + 1));
            }
            if !line.phase.is_finite() || !(0.0..=1.0).contains(&line.phase) {
                return Some(format!("have a line {} with a phase of {}, which must be from 0 to 1", number + 1, line.phase));
            }
            if !line.opacity.is_finite() || !(0.0..=1.0).contains(&line.opacity) {
                return Some(format!("have a line {} with an opacity of {}, which must be from 0 to 1", number + 1, line.opacity));
            }
        }
        if total > MAX_STROKE_POINTS_TOTAL {
            return Some(format!("hold {total} points together (at most {MAX_STROKE_POINTS_TOTAL} are allowed to one layer)"));
        }
        None
    }
}

/// What a plugin asks of the Cursio that runs it (`[engines]` in `plugin.toml`): the lowest build it runs on. A table that names nothing asks nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginEngines {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursio: Option<String>,
}

impl PluginEngines {
    pub fn is_empty(&self) -> bool {
        self.cursio.is_none()
    }
}

/// What a plugin is made of (`kind` in `plugin.toml`, b2707): a program that the host starts and speaks to (`process`, which is what a manifest with no `kind` is), or Luau code that runs
/// inside the window and starts no program (`luau`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginKind {
    #[default]
    Process,
    Luau,
}

impl PluginKind {
    /// Whether the plugin is a program: the kind that every manifest had before `kind` was a key, and so the one that is left out of what is written.
    pub fn is_process(&self) -> bool {
        *self == PluginKind::Process
    }
}

/// Parsed and validated `plugin.toml` manifest.
///
/// Unknown tables (`[[tools]]`, `[[cli]]`, etc.) are recorded in `unknown` and ignored so an older Cursio never refuses a newer
/// manifest.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_protocol")]
    pub protocol: u32,
    /// What the plugin is made of: a program (the default) or Luau code that runs in the window (`kind = "luau"`, b2707: it has no `run` and no `build`, and names `LUAU_SINCE` in `engines.cursio`).
    #[serde(default, skip_serializing_if = "PluginKind::is_process")]
    pub kind: PluginKind,
    /// The program and its arguments. None for a plugin that is only data (it gives scenes and nothing a program would answer: `validate_manifest`) and for a Luau plugin.
    #[serde(default)]
    pub run: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<Vec<String>>,
    #[serde(default)]
    pub commands: Vec<PluginCommandSpec>,
    #[serde(default)]
    pub rail: Vec<PluginRailSpec>,
    #[serde(default)]
    pub panels: Vec<PluginPanelSpec>,
    #[serde(default)]
    pub fences: Vec<PluginFenceSpec>,
    /// The blocks of an answer that the plugin's Luau code draws (`[[blocks]]`): a plugin that declares the word `blocks` in `capabilities` and names `BLOCKS_SINCE` in `engines.cursio`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<PluginBlockSpec>,
    #[serde(default)]
    pub settings: Vec<PluginSettingSpec>,
    /// Buttons in a pane's head (`[[pane_actions]]`), each the plugin's command of the same id run for that pane.
    #[serde(default)]
    pub pane_actions: Vec<PluginPaneActionSpec>,
    /// Buttons in a chat's composer (`[[composer_actions]]`), each a command run for the chat's pane.
    #[serde(default)]
    pub composer_actions: Vec<PluginComposerActionSpec>,
    /// Files that the plugin opens (`[[openers]]`): `Open with <plugin>` in the menu of the Files panel.
    #[serde(default)]
    pub openers: Vec<PluginOpenerSpec>,
    /// What the plugin says it uses, as plain words (`capabilities = ["panes.read", "ui.panel"]`), shown on the card that asks to turn it on. Declared and
    /// not enforced: Cursio checks none of it but for the word `places` (b2702), the one that it keeps: a plugin that did not declare it is refused the places of the window
    /// (`plugin_host::places`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    /// Whether the manifest has the key `capabilities` at all: `capabilities = []` says that the plugin uses nothing, and a manifest with no such key says nothing, which the card tells apart.
    /// Set where the text is read (`plugin_host::parse_manifest`), never by the file's own words.
    #[serde(skip)]
    pub declares_said: bool,
    /// What the plugin asks of the Cursio that runs it (`[engines] cursio = "0.2.0"`: the lowest build it runs on).
    #[serde(default, skip_serializing_if = "PluginEngines::is_empty")]
    pub engines: PluginEngines,
    /// The plugin looks at a turn when it ends (`checks_turns = true`): the host asks it `turn.check` and it may hold Done with a reason,
    /// and may allow nothing. The card that turns the plugin on says so, and a plugin that adds the key is turned on again, for the approval is
    /// of the manifest's bytes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checks_turns: bool,
    /// Names of unknown top-level keys or tables in `plugin.toml` that were ignored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<String>,
    #[serde(default)]
    pub tools: Vec<PluginToolSpec>,
    #[serde(default)]
    pub cli: Vec<PluginCliSpec>,
    /// Scenes for the ground behind an empty Thread (`[[backgrounds]]`, b2697): data only, read by the window from the plugin's own folder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backgrounds: Vec<PluginBackgroundSpec>,
    /// Files that a plugin of Luau code draws when the person opens one with it (`[[file_viewers]]`): `Open with TITLE` in the menu of a file of the Files panel and of a file that a Thread names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_viewers: Vec<PluginFileViewerSpec>,
    /// The plugin draws the messages of a Thread (`[messages]`): only a plugin of kind `luau` that declares the word `messages`, and only for a person who turned its switch `messages` on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub messages: Option<PluginMessagesSpec>,
    /// Lists of Threads that the plugin offers for the side of the window (`[[sidebar_lists]]`): a choice of the person, never put there by the plugin (`plugin_host::sidebar_list`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sidebar_lists: Vec<crate::plugin_host::sidebar_list::Spec>,
    /// Sections that the plugin offers to add to the Board (`[[board_sections]]`): a choice of the person, and beside the Board's own (`plugin_host::board_sections`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub board_sections: Vec<crate::plugin_host::board_sections::Spec>,
    /// Lines that a plugin of Luau code adds to the menu of selected words and of a message of a Thread (`[[message_actions]]`): the plugin is given that excerpt or that one message when the person picks one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub message_actions: Vec<PluginMessageActionSpec>,
    /// Rewrites of the draft that a plugin of Luau code offers by name (`[[draft_transforms]]`): the plugin is given the draft, or what is selected in it, when the person picks one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub draft_transforms: Vec<PluginDraftTransformSpec>,
}

fn default_protocol() -> u32 {
    PROTOCOL_VERSION
}

impl PluginManifest {
    /// Human-readable note listing ignored unknown tables (`"ignored: tools, cli"`), if any.
    pub fn ignored_note(&self) -> Option<String> {
        if self.unknown.is_empty() {
            None
        } else {
            Some(format!("ignored: {}", self.unknown.join(", ")))
        }
    }

    /// Whether the plugin is only data: it names no program to run, and it is not Luau code either. `validate_manifest` lets a plugin be that when it gives scenes and holds nothing that a
    /// program would answer.
    pub fn is_data_only(&self) -> bool {
        self.run.is_empty() && self.kind == PluginKind::Process
    }

    /// Whether the plugin is Luau code that runs in the window (`kind = "luau"`, b2707): it has no program, and nothing is started for it.
    pub fn is_luau(&self) -> bool {
        self.kind == PluginKind::Luau
    }
}

// ---- Host <-> Plugin RPC payloads -------------------------------------------

/// `init` request parameters sent from host to plugin on startup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InitParams {
    pub protocol: u32,
    pub id: String,
    pub dir: String,
    pub data_dir: String,
    pub settings: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

/// `init` response returned by the plugin within the startup budget (2000 ms).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InitResult {
    #[serde(default = "default_protocol")]
    pub protocol: u32,
    #[serde(default)]
    pub commands: Vec<PluginCommandSpec>,
    #[serde(default, alias = "rail")]
    pub rail_chips: Vec<RailChip>,
    #[serde(default)]
    pub panels: Vec<PluginPanelSpec>,
    #[serde(default)]
    pub events: Vec<String>,
}

impl Default for InitResult {
    fn default() -> Self {
        InitResult {
            protocol: PROTOCOL_VERSION,
            commands: Vec::new(),
            rail_chips: Vec::new(),
            panels: Vec::new(),
            events: Vec::new(),
        }
    }
}

/// `command` request parameters sent from host to plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandParams {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<u32>,
}

/// `open` request parameters sent from host to plugin (`[[openers]]`): which opener of the plugin, and the file's path. The request
/// never holds the file's bytes, whatever its size: a plugin is a program with the person's own rights and reads the file itself. So a
/// file of more than 8 MiB is not read by Cursio in the plugin's name either: the plugin gets the PATH, as it does for every file.
/// `pane` is the pane in front when the person chose it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenParams {
    pub id: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<u32>,
}

/// The method of the request that asks a plugin that declared `checks_turns` to look at a turn that ended (`turn.check`).
pub const METHOD_TURN_CHECK: &str = "turn.check";

/// `turn.check` request parameters sent from host to plugin when an agent's turn ends: what the turn was and what it changed, as far as the host
/// knows. The answer is `{ verdict: "pass" | "hold" | "ask", reason? }` (`turn_check::answer_of`); any other shape, a late answer and no answer are
/// `pass`. The words are the agent's and a plugin reads them as it reads any text: they are cut here (`turn_check::params_of`), never trusted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnCheckParams {
    /// The pane whose turn ended.
    pub pane: u32,
    /// When the turn ended, in milliseconds since the epoch.
    pub ts: u64,
    /// The agent that ran the turn, by the name it said (empty where it said none).
    #[serde(default)]
    pub agent: String,
    /// The folder the pane is in (empty where the server does not know it).
    #[serde(default)]
    pub cwd: String,
    /// The agent's closing words, cut to 2,000 chars.
    #[serde(default)]
    pub summary: String,
    /// The files that the turn changed, where the checkpoint of the pane knows them, at most 200.
    #[serde(default)]
    pub changed: Vec<String>,
}

/// `command` response from plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandResult {
    #[serde(default = "default_true")]
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

fn default_true() -> bool {
    true
}

/// Simple `{ ok: bool }` acknowledgement.
#[cfg(test)]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OkReply {
    pub ok: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn deserialize_bool_or_null<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<bool>::deserialize(deserializer)?.unwrap_or(false))
}

fn default_mcp_caller() -> String {
    "mcp".to_string()
}

fn default_cli_caller() -> String {
    "cli".to_string()
}

fn default_text_kind() -> String {
    "text".to_string()
}

/// `tool` request parameters sent from host to plugin (`{ name, arguments, caller: "mcp" }`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCallParams {
    pub name: String,
    #[serde(default = "empty_object")]
    pub arguments: Value,
    #[serde(default = "default_mcp_caller")]
    pub caller: String,
}

/// One content block in a plugin tool result (`{ type: "text", text }`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolContentBlock {
    #[serde(rename = "type", default = "default_text_kind")]
    pub kind: String,
    #[serde(default)]
    pub text: String,
}

impl ToolContentBlock {
    pub fn text(text: impl Into<String>) -> Self {
        ToolContentBlock {
            kind: "text".to_string(),
            text: text.into(),
        }
    }
}

/// `tool` response returned by the plugin (`{ content: [{ type: "text", text }], is_error? }`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallResult {
    #[serde(default)]
    pub content: Vec<ToolContentBlock>,
    #[serde(
        default,
        skip_serializing_if = "is_false",
        alias = "isError",
        deserialize_with = "deserialize_bool_or_null"
    )]
    pub is_error: bool,
}

impl ToolCallResult {
    #[cfg(test)]
    pub fn text(text: impl Into<String>, is_error: bool) -> Self {
        ToolCallResult {
            content: vec![ToolContentBlock::text(text)],
            is_error,
        }
    }

    /// Cuts the combined text of `content` if it exceeds `max_bytes` (256 KiB) and appends a truncation note.
    pub fn truncate_to(&mut self, max_bytes: usize) -> bool {
        const NOTE: &str = "\n... (truncated: tool result exceeded 256 KiB)";
        let total: usize = self.content.iter().map(|b| b.text.len()).sum();
        if total <= max_bytes {
            return false;
        }
        let budget = max_bytes.saturating_sub(NOTE.len());
        let mut remaining = budget;
        let mut kept = Vec::new();
        for mut block in std::mem::take(&mut self.content) {
            if remaining == 0 {
                break;
            }
            if block.text.len() <= remaining {
                remaining -= block.text.len();
                kept.push(block);
            } else {
                let mut cut = remaining;
                while cut > 0 && !block.text.is_char_boundary(cut) {
                    cut -= 1;
                }
                block.text.truncate(cut);
                block.text.push_str(NOTE);
                kept.push(block);
                break;
            }
        }
        if kept.is_empty() {
            kept.push(ToolContentBlock::text(NOTE.trim_start_matches('\n')));
        } else if let Some(last) = kept.last_mut()
            && !last.text.ends_with(NOTE)
        {
            last.text.push_str(NOTE);
        }
        self.content = kept;
        true
    }
}

/// `cli` request parameters sent from host to plugin (`{ name, args: [..], caller: "cli" }`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliCallParams {
    pub name: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_cli_caller")]
    pub caller: String,
}

/// `cli` response returned by the plugin (`{ stdout, stderr?, code }`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliCallResult {
    #[serde(default)]
    pub stdout: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stderr: Option<String>,
    #[serde(default)]
    pub code: i32,
}

/// `event` notification payload sent from host to plugin for subscribed events.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PluginEvent {
    PaneStarted {
        pane: u32,
        ts: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
        process: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<u32>,
    },
    PaneExited {
        pane: u32,
        ts: u64,
        code: i32,
    },
    AgentState {
        pane: u32,
        ts: u64,
        state: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        activity: Option<String>,
    },
    SubagentWake {
        #[serde(alias = "parent")]
        pane: u32,
        child: u32,
        ts: u64,
        #[serde(default, alias = "wake")]
        wake_kind: String,
        summary: String,
    },
    CommandStarted {
        pane: u32,
        ts: u64,
    },
    CommandFinished {
        pane: u32,
        ts: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration_ms: Option<u64>,
    },
    CwdChanged {
        pane: u32,
        ts: u64,
        cwd: String,
    },
}

impl PluginEvent {
    /// Canonical event name as requested in `init` (`events`).
    pub fn kind_name(&self) -> &'static str {
        match self {
            PluginEvent::PaneStarted { .. } => "pane_started",
            PluginEvent::PaneExited { .. } => "pane_exited",
            PluginEvent::AgentState { .. } => "agent_state",
            PluginEvent::SubagentWake { .. } => "subagent_wake",
            PluginEvent::CommandStarted { .. } => "command_started",
            PluginEvent::CommandFinished { .. } => "command_finished",
            PluginEvent::CwdChanged { .. } => "cwd_changed",
        }
    }

    /// Target pane identifier for rate-limiting and coalescing.
    pub fn pane_id(&self) -> u32 {
        match self {
            PluginEvent::PaneStarted { pane, .. }
            | PluginEvent::PaneExited { pane, .. }
            | PluginEvent::AgentState { pane, .. }
            | PluginEvent::SubagentWake { pane, .. }
            | PluginEvent::CommandStarted { pane, .. }
            | PluginEvent::CommandFinished { pane, .. }
            | PluginEvent::CwdChanged { pane, .. } => *pane,
        }
    }
}

/// Response to `host.info`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostInfoResult {
    pub cursio_version: String,
    pub cursio_build: String,
    pub protocol: u32,
    pub safe_mode: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

/// Response to `panes.list`.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PanesListResult {
    pub panes: Vec<PaneInfo>,
}

/// Response to `panes.focused`.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneFocusedResult {
    pub pane: Option<u32>,
}

/// Response to `panes.read`.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneReadResult {
    pub text: String,
}

/// Response to `panes.spawn` and `agents.start`.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneSpawnResult {
    pub pane: u32,
}

/// Response to `agents.answer`.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentAnswerResult {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
}

/// Typed representation of a reverse request or notification from a plugin to the host.
#[derive(Clone, Debug, PartialEq)]
pub enum HostCall {
    // Requests
    HostInfo,
    PanesList,
    PanesFocused,
    PanesRead {
        pane: u32,
        lines: Option<usize>,
    },
    PanesSend {
        pane: u32,
        text: String,
        enter: bool,
    },
    PanesKeys {
        pane: u32,
        keys: Vec<String>,
    },
    PanesSpawn {
        name: Option<String>,
        cwd: Option<String>,
        command: Option<String>,
        parent: Option<u32>,
        idem: Option<String>,
    },
    PanesClose {
        pane: u32,
        subtree: bool,
    },
    AgentsStart {
        name: Option<String>,
        cwd: Option<String>,
        command: String,
        prompt: Option<String>,
        parent: Option<u32>,
        idem: Option<String>,
    },
    AgentsPrompt {
        pane: u32,
        text: String,
    },
    AgentsWait {
        panes: Vec<u32>,
        states: Vec<String>,
        any: bool,
        timeout_ms: Option<u64>,
    },
    AgentsAnswer {
        pane: u32,
        option: Option<String>,
        label: Option<String>,
    },
    /// `agents.answer` with `deny: true`: the one answer a plugin may give at a helper's permission ask, the agent's own No. It carries no text,
    /// for what says No is the agent's to say (`vendors::refusal`) and the server finds it on the helper's screen.
    AgentsDeny {
        pane: u32,
    },
    AgentsRoster,
    AgentsExplain {
        pane: u32,
    },
    KvGet {
        key: String,
    },
    KvSet {
        key: String,
        value: Value,
    },
    KvDelete {
        key: String,
    },
    SettingsGet,
    // Notifications (also accepted as requests when `id` is present)
    Log {
        level: String,
        message: String,
    },
    UiToast {
        level: Tone,
        title: String,
        sub: Option<String>,
        action: Option<ToastAction>,
    },
    UiRailSet {
        id: String,
        label: String,
        tone: Option<Tone>,
        command: Option<String>,
    },
    UiRailClear {
        id: String,
    },
    UiPanelSet {
        id: String,
        title: Option<String>,
        content: Value,
    },
    UiOpen {
        path_or_url: String,
    },
    /// `ui.panel.close { panel }`: the plugin takes its panel's document away (the tab stays, and says it waits).
    UiPanelClose {
        id: String,
    },
    /// `ui.compose.insert { pane, text }`: words for the composer line of the chat in `pane`, put on a new line after what the person
    /// has written there. They are never sent: the person sends them, or does not.
    UiComposeInsert {
        pane: u32,
        text: String,
    },
    /// `ui.place.set { place, data }`: the plugin fills a place of the window (`plugin_host::places::TABLE`) with `data`, or takes what it put there away with `data` of null. At most ten a second
    /// for each place, and the newest is the one that stays.
    UiPlaceSet {
        place: String,
        data: Option<PlaceSpec>,
    },
    /// `ui.input { title, placeholder, value, confirm, timeout }` and `ui.pick { ..., items, multiple, allow_other }` (b2918): the plugin asks the person and waits for the answer (`prompt`).
    /// The two are one call with a list or none; the answer comes as the response to the request, a result or an error whose `code` is one of the six reasons.
    UiPrompt {
        spec: prompt::PromptSpec,
    },
}

impl HostCall {
    /// Parses a reverse JSON-RPC request or notification from a plugin into a typed `HostCall`.
    pub fn from_rpc(method: &str, params: &Value) -> Result<Self, (String, String)> {
        let bad = |msg: &str| (ERR_BAD_PARAMS.to_string(), msg.to_string());
        let str_field = |key: &str| -> Result<String, (String, String)> {
            params
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| bad(&format!("missing string parameter `{key}`")))
        };
        let opt_str = |key: &str| -> Option<String> {
            params.get(key).and_then(Value::as_str).map(str::to_string)
        };
        let u32_field = |key: &str| -> Result<u32, (String, String)> {
            params
                .get(key)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| bad(&format!("missing integer parameter `{key}`")))
        };
        let opt_u32 = |key: &str| -> Option<u32> {
            params
                .get(key)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
        };
        match method {
            "host.info" => Ok(HostCall::HostInfo),
            "panes.list" => Ok(HostCall::PanesList),
            "panes.focused" => Ok(HostCall::PanesFocused),
            "panes.read" => {
                let pane = u32_field("pane")?;
                let lines = params.get("lines").and_then(Value::as_u64).map(|n| n as usize);
                Ok(HostCall::PanesRead { pane, lines })
            }
            "panes.send" => {
                let pane = u32_field("pane")?;
                let text = str_field("text")?;
                let enter = params.get("enter").and_then(Value::as_bool).unwrap_or(true);
                Ok(HostCall::PanesSend { pane, text, enter })
            }
            "panes.keys" => {
                let pane = u32_field("pane")?;
                let keys = params
                    .get("keys")
                    .and_then(Value::as_array)
                    .ok_or_else(|| bad("missing array parameter `keys`"))?
                    .iter()
                    .map(|v| v.as_str().map(str::to_string).ok_or_else(|| bad("`keys` items must be strings")))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(HostCall::PanesKeys { pane, keys })
            }
            "panes.spawn" => Ok(HostCall::PanesSpawn {
                name: opt_str("name"),
                cwd: opt_str("cwd"),
                command: opt_str("command").or_else(|| opt_str("run")),
                parent: opt_u32("parent"),
                idem: opt_str("idem"),
            }),
            "panes.close" => {
                let pane = u32_field("pane")?;
                let subtree = params.get("subtree").and_then(Value::as_bool).unwrap_or(false);
                Ok(HostCall::PanesClose { pane, subtree })
            }
            "agents.start" => {
                let command = match params.get("command") {
                    Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
                    Some(Value::Array(arr)) if !arr.is_empty() => arr
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" "),
                    _ => return Err(bad("missing string or array parameter `command`")),
                };
                Ok(HostCall::AgentsStart {
                    name: opt_str("name"),
                    cwd: opt_str("cwd"),
                    command,
                    prompt: opt_str("prompt"),
                    parent: opt_u32("parent"),
                    idem: opt_str("idem"),
                })
            }
            "agents.prompt" => {
                let pane = u32_field("pane")?;
                let text = str_field("text")?;
                Ok(HostCall::AgentsPrompt { pane, text })
            }
            "agents.wait" => {
                let panes = if let Some(arr) = params.get("panes").and_then(Value::as_array) {
                    arr.iter()
                        .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                        .collect()
                } else if let Some(one) = opt_u32("pane") {
                    vec![one]
                } else {
                    return Err(bad("missing `pane` or `panes` parameter"));
                };
                let states = params
                    .get("states")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let any = params.get("any").and_then(Value::as_bool).unwrap_or(true);
                let timeout_ms = params.get("timeout_ms").and_then(Value::as_u64);
                Ok(HostCall::AgentsWait {
                    panes,
                    states,
                    any,
                    timeout_ms,
                })
            }
            "agents.answer" => {
                let pane = u32_field("pane")?;
                // `deny: true` is the agent's own No and stands alone: a call that also says what to type is a bad call, refused before anything is looked
                // at, because a text beside a No is not a No. `deny: false` or none is an answer by its text, as it always was.
                match params.get("deny") {
                    None | Some(Value::Null | Value::Bool(false)) => {}
                    Some(Value::Bool(true)) => {
                        let says = |key: &str| params.get(key).is_some_and(|value| !value.is_null());
                        if says("option") || says("label") {
                            return Err(bad("`deny` goes alone: give no `option` or `label` with it"));
                        }
                        return Ok(HostCall::AgentsDeny { pane });
                    }
                    Some(_) => return Err(bad("`deny` must be true or false")),
                }
                // The SDK sends the number of an offer as a JSON number, and an agent's numbered menu is answered by typing it: a whole number from 0
                // up is read as its digits. Any other number is no option, as it always was.
                let option = match params.get("option") {
                    Some(Value::Number(number)) => number.as_u64().map(|number| number.to_string()),
                    _ => opt_str("option"),
                };
                let label = opt_str("label");
                Ok(HostCall::AgentsAnswer { pane, option, label })
            }
            "agents.roster" => Ok(HostCall::AgentsRoster),
            "agents.explain" => Ok(HostCall::AgentsExplain {
                pane: u32_field("pane")?,
            }),
            "kv.get" => Ok(HostCall::KvGet { key: str_field("key")? }),
            "kv.set" => {
                let key = str_field("key")?;
                let value = params
                    .get("value")
                    .cloned()
                    .ok_or_else(|| bad("missing parameter `value`"))?;
                Ok(HostCall::KvSet { key, value })
            }
            "kv.delete" => Ok(HostCall::KvDelete { key: str_field("key")? }),
            "settings.get" => Ok(HostCall::SettingsGet),
            "log" => Ok(HostCall::Log {
                level: opt_str("level").unwrap_or_else(|| "info".to_string()),
                message: str_field("message")?,
            }),
            "ui.toast" => {
                let level = match params.get("level").filter(|v| !v.is_null()) {
                    Some(v) => serde_json::from_value(v.clone()).map_err(|_| bad("invalid `level`"))?,
                    None => Tone::Neutral,
                };
                let title = str_field("title")?;
                let sub = opt_str("sub");
                let action = match params.get("action").filter(|v| !v.is_null()) {
                    Some(v) => Some(ToastAction::read(v).ok_or_else(|| bad("invalid `action`: it takes a `label` and a `command` of this plugin, both words"))?),
                    None => None,
                };
                Ok(HostCall::UiToast { level, title, sub, action })
            }
            "ui.rail.set" => {
                let id = str_field("id")?;
                let label = str_field("label")?;
                let tone = match params.get("tone").filter(|v| !v.is_null()) {
                    Some(v) => Some(serde_json::from_value(v.clone()).map_err(|_| bad("invalid `tone`"))?),
                    None => None,
                };
                let command = opt_str("command");
                Ok(HostCall::UiRailSet {
                    id,
                    label,
                    tone,
                    command,
                })
            }
            "ui.rail.clear" => Ok(HostCall::UiRailClear { id: str_field("id")? }),
            "ui.panel.set" => {
                // The words of the protocol are `panel` and `doc`; the first draft (and the SDK's `ui_panel_set`) said `id` and
                // `content`, and both are read, `panel` and `doc` first.
                let id = opt_str("panel").map_or_else(|| str_field("id"), Ok)?;
                let title = opt_str("title");
                let content = params.get("doc").or(params.get("content")).cloned().unwrap_or_else(|| params.clone());
                Ok(HostCall::UiPanelSet { id, title, content })
            }
            "ui.panel.close" => Ok(HostCall::UiPanelClose { id: opt_str("panel").map_or_else(|| str_field("id"), Ok)? }),
            "ui.compose.insert" => Ok(HostCall::UiComposeInsert { pane: u32_field("pane")?, text: str_field("text")? }),
            "ui.place.set" => {
                let place = str_field("place")?;
                let data = match params.get("data") {
                    None | Some(Value::Null) => None,
                    Some(Value::Object(fields)) => Some(PlaceSpec::read(fields).map_err(|why| bad(&why))?),
                    Some(_) => return Err(bad("`data` of a place is an object, or null to take what the plugin put there away")),
                };
                Ok(HostCall::UiPlaceSet { place, data })
            }
            "ui.input" => Ok(HostCall::UiPrompt { spec: prompt::PromptSpec::read(false, params).map_err(|why| bad(&why))? }),
            "ui.pick" => Ok(HostCall::UiPrompt { spec: prompt::PromptSpec::read(true, params).map_err(|why| bad(&why))? }),
            "ui.open" => {
                let path_or_url = opt_str("path_or_url")
                    .or_else(|| opt_str("url"))
                    .or_else(|| opt_str("path"))
                    .ok_or_else(|| bad("missing string parameter `path_or_url`"))?;
                Ok(HostCall::UiOpen { path_or_url })
            }
            other => Err((ERR_UNKNOWN_METHOD.to_string(), format!("unknown method `{other}`"))),
        }
    }
}

// ---- Status & Summary shared with wire.rs and CLI ---------------------------

/// Lifecycle status of a discovered plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "reason", rename_all = "snake_case")]
pub enum PluginStatus {
    #[default]
    Off,
    Running,
    Building,
    Failed(String),
    NeedsApproval,
    Invalid(String),
    SafeMode,
}

impl PluginStatus {
    pub fn word(&self) -> &'static str {
        match self {
            PluginStatus::Off => "off",
            PluginStatus::Running => "running",
            PluginStatus::Building => "building",
            PluginStatus::Failed(_) => "failed",
            PluginStatus::NeedsApproval => "needs-approval",
            PluginStatus::Invalid(_) => "invalid",
            PluginStatus::SafeMode => "safe-mode",
        }
    }
}

/// Last build result recorded for a plugin (used by `plugins_2_rust_sdk`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildStatus {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

impl BuildStatus {
    /// Default state for a plugin with a `build` command that has not been built yet.
    pub fn not_built(binary: Option<String>) -> Self {
        Self {
            ok: false,
            when: None,
            message: Some("not built".into()),
            binary,
            seconds: None,
            error: None,
            state: Some("not built".into()),
        }
    }
}

/// Summary of one discovered plugin, sent in `Reply::Plugins` and printed by `cursio plugin list`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginSummary {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub status: PluginStatus,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    pub commands: Vec<PluginCommandSpec>,
    #[serde(default)]
    pub rail_chips: Vec<RailChip>,
    #[serde(default)]
    pub panels: Vec<PluginPanelSpec>,
    #[serde(default)]
    pub fences: Vec<PluginFenceSpec>,
    /// The blocks of an answer that the plugin's code draws (`[[blocks]]` of its manifest).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<PluginBlockSpec>,
    #[serde(default)]
    pub settings: Vec<PluginSettingSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_build: Option<BuildStatus>,
    #[serde(default)]
    pub dir: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignored_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default)]
    pub failures: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub behind: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolled_back: Option<String>,
    /// The buttons this plugin puts in a pane's head, in a chat's composer, and the files it opens (from its manifest).
    #[serde(default)]
    pub pane_actions: Vec<PluginPaneActionSpec>,
    #[serde(default)]
    pub composer_actions: Vec<PluginComposerActionSpec>,
    #[serde(default)]
    pub openers: Vec<PluginOpenerSpec>,
    /// What turning the plugin on builds it with (`o5`, L5 of fix103): the words of its `build` line, or `cargo build --release` when it
    /// has none and has a `Cargo.toml`. None for a plugin that has no build, and for a server that does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_words: Option<String>,
    /// Where `source.json` says the plugin came from, as `URL at REV` (`PluginSource::came_from_line`). None for a plugin that was not
    /// installed from a source, and for a server that does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub came_from: Option<String>,
    /// What the plugin declares (`capabilities` in its manifest), each word once, in the order it wrote them. Declared and not enforced, but for `places`; empty for a
    /// plugin that says nothing, and for a server that does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    /// The manifest has the key `capabilities`, whether or not it names a word: an empty list is the plugin saying that it uses nothing, and no key is it saying nothing, which the card tells apart
    /// (`PluginManifest::declares_said`). False for a manifest with no such key, and for a server that does not say.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub declares_said: bool,
    /// Why this Cursio will not turn the plugin on, in words that say which Cursio it needs (or what is wrong with its SDK stamp): the card says it and
    /// has no switch to press. None where the plugin can be turned on, where it is on already, and for a server that does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cannot_turn_on: Option<String>,
    /// The plugin says in its manifest that it checks a turn at its end (`checks_turns`): the card that turns it on says that it can hold Done and
    /// allows nothing. False for a plugin that says nothing, and for a server that does not say.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checks_turns: bool,
    /// What the plugin is made of (`kind` of its manifest): the card that turns a Luau plugin on says that it runs in the window and starts no program. A program for a plugin that says nothing, and for a
    /// server that does not say.
    #[serde(default, skip_serializing_if = "PluginKind::is_process")]
    pub kind: PluginKind,
    /// The plugin comes with the app (its folder is the app's own, `plugin_included`): the card says so, asks nothing when it is turned on, and has no Remove. False for a plugin in
    /// the person's own folder, and for a server that does not say.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub included: bool,
    /// The files that the plugin draws on request (`[[file_viewers]]` of its manifest). Empty for a plugin that has none, and for a server that does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_viewers: Vec<PluginFileViewerSpec>,
    /// The lists for the side of the window that the plugin offers, when it declares the word for them (`plugin_host::sidebar_list::offered`). Empty for a plugin that has none, and for a server that does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sidebar_lists: Vec<crate::plugin_host::sidebar_list::Spec>,
    /// The sections for the Board that the plugin offers, when it declares the word for them (`plugin_host::board_sections::offered`). Empty for a plugin that has none, and for a server that does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub board_sections: Vec<crate::plugin_host::board_sections::Spec>,
    /// The lines that the plugin adds to the menu of selected words and of a message (`[[message_actions]]` of its manifest). Empty for a plugin that has none, and for a server that does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub message_actions: Vec<PluginMessageActionSpec>,
    /// The rewrites of the draft that the plugin offers by name (`[[draft_transforms]]` of its manifest). Empty for a plugin that has none, and for a server that does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub draft_transforms: Vec<PluginDraftTransformSpec>,
    /// The plugin is data only (`PluginManifest::is_data_only`): no program to run and no Luau code, so what it gives the window is scenes that the window reads itself and nothing of it runs. The card
    /// that turns it on says that, and not that its code runs. A package that has scenes and code too is not this one. False for a plugin that is code, and for a server that does not say, so a plugin
    /// that an older server lists keeps the warning that code gets.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub data_only: bool,
    /// What a yes to turning the plugin on would approve, as one word: the digests of its manifest and of its program as the host looked at the folder last (`plugin_host::DiscoveredPlugin::pin`). A window keeps it with
    /// the card that it shows a person and gives it back with their yes (`Request::PluginSetEnabled`, `reviewed`), and the host turns the plugin on only while the folder is still that one. None for a folder whose
    /// manifest was not read, and for a server that does not say: a yes to a plugin of such a server is held to what that server listed last, as it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
}

/// Provenance written to `<data_dir>/plugins/<id>/source.json` by `install`, `update`, and `rollback`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSource {
    #[serde(default)]
    pub url: String,
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default)]
    pub rev: String,
    #[serde(default)]
    pub installed_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_rev: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub behind: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolled_back: Option<String>,
}

/// The most chars of one line of what a plugin's folder says (a build line, the place it came from) that a card or a terminal is given.
pub const SHOWN_AT_MOST: usize = 300;

/// A line of what a plugin's folder says, made fit to be shown on a card and in a terminal: a control character, a character that takes
/// no room or turns the text round (`graphemes::is_unseen`) and any white space is a space, a run of spaces is one, and a line of more than
/// `most` chars is cut at the edge of a whole cluster with an ellipsis after it. What a plugin's author wrote is not trusted with a terminal.
pub fn shown(text: &str, most: usize) -> String {
    let mut out = String::with_capacity(text.len().min(most.saturating_mul(4)));
    let mut spaced = true;
    for ch in text.chars() {
        if ch.is_control() || ch.is_whitespace() || crate::graphemes::is_unseen(ch) {
            if !spaced {
                out.push(' ');
                spaced = true;
            }
        } else {
            out.push(ch);
            spaced = false;
        }
        // One char past the cut is all the cut needs to see: a line of 20 MB costs what a line of 300 does.
        if out.len() > most.saturating_mul(4) {
            break;
        }
    }
    let out = out.trim_end();
    let head = crate::graphemes::head(out, most);
    if head.len() < out.len() { format!("{head}\u{2026}") } else { out.to_string() }
}

/// A URL without what a person may have typed into it that is a secret: the `user:password@` of its address, and a query or a fragment
/// (`?token=...`). A folder (no `://` in it) is left as it is: a `?` or a `#` in a folder's name belongs to the name. An scp address
/// (`git@host:owner/repo`) has none of the three: its `git@` is a user name that every such address carries.
fn without_secrets(url: &str) -> String {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    format!("{scheme}://{}{path}", authority.rsplit('@').next().unwrap_or(authority))
}

/// The first seven letters of a revision, as git writes one short. A revision that git made is hex, but `source.json` is a file and
/// says what it says: it is cut at a letter and never in the middle of one.
pub fn short_rev(rev: &str) -> &str {
    rev.char_indices().nth(7).map_or(rev, |(at, _)| &rev[..at])
}

impl PluginSource {
    /// The line of the turn-on text that says where the plugin came from (`o5`, L5 of fix103): `URL at REV` (the revision cut as git cuts
    /// one), or `PATH (a folder on this Mac)` when it was copied from a folder. A password or a token that a person typed into the URL is
    /// never shown (`without_secrets`), and the words are made fit to be shown (`shown`): the record is a file, and the line is printed in a
    /// terminal and drawn on a card. None where the record names no place.
    pub fn came_from_line(&self) -> Option<String> {
        let place = shown(&without_secrets(&self.url), SHOWN_AT_MOST);
        if place.is_empty() {
            return None;
        }
        let rev = shown(&self.rev, 40);
        Some(match rev.as_str() {
            "" => place,
            "folder" => format!("{place} (a folder on {})", crate::os_words::system_words("this Mac")),
            rev => format!("{place} at {}", short_rev(rev)),
        })
    }

    /// Short human-readable provenance (`"owner/repo @ abc1234"`) shown on a plugin card. Like `came_from_line` it never shows what a person typed into the URL that is a secret: the label is drawn
    /// before a plugin is turned on, so it is the place that must stay clean.
    pub fn summary_label(&self) -> String {
        let origin = short_source_url(&without_secrets(&self.url), self.label.as_deref());
        let rev = self.rev.trim();
        if rev.is_empty() || rev == "folder" {
            origin
        } else {
            format!("{origin} @ {}", short_rev(rev))
        }
    }
}

/// Condenses a git URL or path to `"owner/repo"` (or folder name) for card and CLI display.
pub fn short_source_url(url: &str, label: Option<&str>) -> String {
    if let Some(lbl) = label.map(str::trim).filter(|s| !s.is_empty()) {
        return lbl.to_string();
    }
    let trimmed = url.trim().trim_end_matches('/').trim_end_matches(".git").trim_end_matches('/');
    if let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .or_else(|| trimmed.strip_prefix("ssh://"))
        .or_else(|| trimmed.strip_prefix("git://"))
        && let Some((_, path)) = rest.split_once('/')
    {
        let path = path.trim_matches('/');
        if !path.is_empty() {
            return path.to_string();
        }
    }
    if let Some(rest) = trimmed.strip_prefix("git@")
        && let Some((_, path)) = rest.split_once(':')
    {
        let path = path.trim_matches('/');
        if !path.is_empty() {
            return path.to_string();
        }
    }
    let trimmed = trimmed.strip_prefix("file://").unwrap_or(trimmed);
    let parts: Vec<&str> = trimmed.split('/').filter(|s| !s.is_empty()).collect();
    match parts.as_slice() {
        [] => url.trim().to_string(),
        [only] => (*only).to_string(),
        [.., parent, name] => {
            if matches!(*parent, "tmp" | "var" | "repos" | "plugins" | "bare" | "git")
                || parent.starts_with("cursio")
                || parent.starts_with('.')
            {
                (*name).to_string()
            } else {
                format!("{parent}/{name}")
            }
        }
    }
}

/// Active MCP tool exported by a `Running` plugin (`plugin_<id>_<name>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginListedTool {
    pub plugin_id: String,
    #[serde(default)]
    pub plugin_name: String,
    pub tool_name: String,
    pub mcp_name: String,
    pub description: String,
    pub input_schema: Value,
    #[serde(default)]
    pub readonly: bool,
    #[serde(default = "default_tool_timeout_ms")]
    pub timeout_ms: u64,
}

// ---- Places (b2701) --------------------------------------------------------------------------

/// The place next to the title of a pane's head: one chip (an icon or a picture, words, a tone, and a command that a press runs for that pane).
pub const PLACE_PANE_CHIP: &str = "pane.chip";
/// The ground behind an empty Thread, which a plugin fills with scenes of its manifest and not with `ui.place.set` (b2697). Every place has its row in `plugin_host::places::TABLE`,
/// which is the one list of places (the permission that each asks, the shape and the limits); a place that comes after these is added at the end of that table.
pub const PLACE_THREAD_BACKGROUND: &str = "thread.background";
/// The line under the field of a Thread: one quiet line of words (an icon, a tone, a tip, and a command that a press runs for the pane), the same under the field of every Thread (b2607).
pub const PLACE_COMPOSER_LINE: &str = "composer.line";
/// An item in the menu of a pane's head: its words and the command that a press runs for that pane, the same in the menu of every head (b2607).
pub const PLACE_PANE_MENU: &str = "pane.menu";
/// The longest words of a chip as the host passes them on (the window cuts them to the room of the head and says them whole in the tooltip).
pub const MAX_PLACE_WORDS: usize = 120;
/// The longest words of the tooltip of a chip.
pub const MAX_PLACE_TIP: usize = 200;
/// The longest name of an icon, and of a command, in a chip.
pub const MAX_PLACE_NAME: usize = 64;

/// What a plugin says of a place in `ui.place.set` (its `data`), as `HostCall::from_rpc` read it: the keys that any place takes, each of the right kind. Which of them a place takes and
/// which it needs is the place's row of `plugin_host::places::TABLE` (`Place::fit`), asked by the host after the permission, so that the answer of a plugin that may not fill places
/// is the same whatever it sends. The picture is still the plugin's own word: the host reads it when the chip is sent (`Engine`), as it checks a panel's document then, so that a
/// plugin that sets a chip many times a second is not read that many times a second.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaceSpec {
    pub text: String,
    pub icon: String,
    pub tone: Option<Tone>,
    pub command: Option<String>,
    pub tip: String,
    pub picture: Option<serde_json::Map<String, Value>>,
}

impl PlaceSpec {
    /// The data that `data` says. The words are made fit to be put in front of a person (one line, no control characters: `program_status::shown`) and cut to their caps. Data that says
    /// nothing is not refused here: whether a place can show it is the place's own rule (`Place::fit`), and taking what a plugin put in a place away is `data` of null.
    pub fn read(fields: &serde_json::Map<String, Value>) -> Result<PlaceSpec, String> {
        let words = |key: &str, most: usize| -> Result<String, String> {
            match fields.get(key) {
                None | Some(Value::Null) => Ok(String::new()),
                Some(Value::String(text)) => Ok(crate::program_status::shown(text, most)),
                Some(_) => Err(format!("`{key}` is text")),
            }
        };
        let tone = match fields.get("tone").filter(|value| !value.is_null()) {
            Some(value) => Some(serde_json::from_value(value.clone()).map_err(|_| "invalid `tone`".to_string())?),
            None => None,
        };
        let picture = match fields.get("picture") {
            None | Some(Value::Null) => None,
            Some(Value::Object(spec)) => Some(spec.clone()),
            Some(_) => return Err("`picture` is an object with `src` or `data`".to_string()),
        };
        let command = Some(words("command", MAX_PLACE_NAME)?).filter(|command| !command.is_empty());
        Ok(PlaceSpec { text: words("text", MAX_PLACE_WORDS)?, icon: words("icon", MAX_PLACE_NAME)?, tone, command, tip: words("tip", MAX_PLACE_TIP)?, picture })
    }

    /// The chip as a window is told it: its picture, when it has one, read from the plugin's `folder` (or decoded from its bytes), checked and kept in `keep_in`
    /// (`picture::take`), and the rest as it was said.
    pub fn settle(&self, folder: &std::path::Path, keep_in: &std::path::Path) -> Result<PlaceChip, picture::Refusal> {
        let picture = match &self.picture {
            Some(spec) => Some(picture::take(spec, folder, keep_in, &mut picture::Budget::default())?),
            None => None,
        };
        Ok(PlaceChip { text: self.text.clone(), icon: self.icon.clone(), tone: self.tone, command: self.command.clone(), tip: self.tip.clone(), picture })
    }
}

/// What a plugin put in a place that `ui.place.set` fills (`pane.chip`, `composer.line`, `pane.menu`), as a window is told it (`Reply::PluginPlace`): the words are the plugin's own,
/// and the picture, which only a chip may have, is a file that the host checked and kept (`picture::Picture`), never what the plugin wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceChip {
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tip: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<picture::Picture>,
}

pub mod picture;

pub mod prompt;

#[cfg(test)]
mod hostile_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_toast_in_the_plain_words_ok_warning_and_error_is_read_as_the_tone_they_mean_and_a_word_that_is_none_is_refused() {
        let level_of = |word: &str| match HostCall::from_rpc("ui.toast", &json!({ "level": word, "title": "Built" })) {
            Ok(HostCall::UiToast { level, .. }) => Ok(level),
            Ok(other) => panic!("{other:?}"),
            Err((code, _)) => Err(code),
        };
        for (word, tone) in [
            ("good", Tone::Good),
            ("ok", Tone::Good),
            ("warn", Tone::Warn),
            ("warning", Tone::Warn),
            ("bad", Tone::Bad),
            ("error", Tone::Bad),
            ("info", Tone::Info),
            ("neutral", Tone::Neutral),
            ("accent", Tone::Accent),
        ] {
            assert_eq!(level_of(word), Ok(tone), "{word}");
        }
        assert_eq!(level_of("loud"), Err(ERR_BAD_PARAMS.to_string()));
        // What the host says back is its own word, never the alias.
        assert_eq!(serde_json::to_string(&Tone::Bad).unwrap(), "\"bad\"");
    }

    #[test]
    fn a_toast_may_carry_an_action_with_a_label_and_a_command_and_one_that_has_none_is_as_before() {
        let read = |params: serde_json::Value| HostCall::from_rpc("ui.toast", &params);
        let action_of = |params: serde_json::Value| match read(params) {
            Ok(HostCall::UiToast { action, .. }) => Ok(action),
            Ok(other) => panic!("{other:?}"),
            Err((code, _)) => Err(code),
        };
        // With an action: the label and the command are kept as they were said, trimmed.
        assert_eq!(
            action_of(json!({ "title": "Built", "action": { "label": " Undo ", "command": "undo" } })),
            Ok(Some(ToastAction { label: "Undo".to_string(), command: "undo".to_string() }))
        );
        // With none, or a null: the message it always was.
        assert_eq!(action_of(json!({ "title": "Built" })), Ok(None));
        assert_eq!(action_of(json!({ "title": "Built", "action": null })), Ok(None));
        // A wrong one is refused as a wrong parameter, and the toast is not shown as if it had none.
        let long = "x".repeat(ToastAction::MOST + 1);
        for wrong in [
            json!("undo"),
            json!({}),
            json!({ "label": "Undo" }),
            json!({ "command": "undo" }),
            json!({ "label": "", "command": "undo" }),
            json!({ "label": "Undo", "command": "  " }),
            json!({ "label": 5, "command": "undo" }),
            json!({ "label": long, "command": "undo" }),
            json!({ "label": "Un\ndo", "command": "undo" }),
        ] {
            assert_eq!(action_of(json!({ "title": "Built", "action": wrong.clone() })), Err(ERR_BAD_PARAMS.to_string()), "{wrong}");
        }
        // What the window is told round-trips whole.
        let action = ToastAction { label: "Undo".to_string(), command: "undo".to_string() };
        assert_eq!(serde_json::from_value::<ToastAction>(serde_json::to_value(&action).unwrap()).unwrap(), action);
    }

    #[test]
    fn rpc_frame_parses_requests_notifications_and_responses_and_rejects_oversized_lines() {
        let call = RpcRequest::call(1, "init", json!({"protocol": 1, "id": "demo"}));
        let line = RpcFrame::Request(call.clone()).to_line();
        assert_eq!(RpcFrame::parse_line(&line).unwrap(), RpcFrame::Request(call));

        let note = RpcRequest::notify(
            "event",
            PluginEvent::PaneExited {
                pane: 3,
                ts: 1700000000,
                code: 0,
            },
        );
        let note_line = RpcFrame::Request(note.clone()).to_line();
        let parsed = RpcFrame::parse_line(&note_line).unwrap();
        assert_eq!(parsed, RpcFrame::Request(note));

        let resp = RpcResponse::ok(json!(1), json!({"protocol": 1, "events": ["agent_state"]}));
        let resp_line = RpcFrame::Response(resp.clone()).to_line();
        assert_eq!(RpcFrame::parse_line(&resp_line).unwrap(), RpcFrame::Response(resp));

        let err = RpcResponse::err(json!(2), ERR_BUSY_TYPING, "pane is busy");
        let err_line = RpcFrame::Response(err.clone()).to_line();
        assert_eq!(RpcFrame::parse_line(&err_line).unwrap(), RpcFrame::Response(err));

        let huge = "x".repeat(MAX_LINE_BYTES + 1);
        assert!(RpcFrame::parse_line(&huge).is_err());
    }

    #[test]
    fn host_call_parses_all_requests_and_notifications_and_reports_unknown_method() {
        assert_eq!(
            HostCall::from_rpc("host.info", &json!({})).unwrap(),
            HostCall::HostInfo
        );
        assert_eq!(
            HostCall::from_rpc("panes.focused", &json!({})).unwrap(),
            HostCall::PanesFocused
        );
        assert_eq!(
            HostCall::from_rpc("kv.set", &json!({"key": "k", "value": 42})).unwrap(),
            HostCall::KvSet {
                key: "k".into(),
                value: json!(42)
            }
        );
        assert_eq!(
            HostCall::from_rpc(
                "ui.rail.set",
                &json!({"id": "c1", "label": "ENG-42", "tone": "accent", "command": "sync"}),
            )
            .unwrap(),
            HostCall::UiRailSet {
                id: "c1".into(),
                label: "ENG-42".into(),
                tone: Some(Tone::Accent),
                command: Some("sync".into()),
            }
        );
        assert_eq!(
            HostCall::from_rpc("ui.rail.clear", &json!({"id": "c1"})).unwrap(),
            HostCall::UiRailClear { id: "c1".into() }
        );
        assert_eq!(
            HostCall::from_rpc("ui.open", &json!({"path_or_url": "https://example.com"})).unwrap(),
            HostCall::UiOpen {
                path_or_url: "https://example.com".into()
            }
        );
        let err = HostCall::from_rpc("fetch.get", &json!({})).unwrap_err();
        assert_eq!(err.0, ERR_UNKNOWN_METHOD);
    }

    #[test]
    fn a_glob_names_a_file_by_its_name_whatever_the_case_of_its_letters_and_spaces_in_the_path() {
        // The name, whatever the folders before it, and whatever the case.
        assert!(glob_matches("*.sqlite", "/Users/me/data/orders.sqlite"));
        assert!(glob_matches("*.sqlite", "/Users/me/data/ORDERS.SQLITE"));
        assert!(glob_matches("*.SQLite", "/Users/me/data/orders.sqlite"));
        assert!(glob_matches("*.sqlite", "orders.sqlite"));
        // Spaces are letters like the others, in the name and in the folders.
        assert!(glob_matches("*.sqlite", "/Users/me/My Data/Orders 2024.Sqlite"));
        assert!(glob_matches("orders 20??.sqlite", "/p/My Data/Orders 2024.Sqlite"));
        assert!(glob_matches("*.csv", "/Users/me/Q3 report (final).CSV"));
        // The end of the name is the end of the glob: nothing is named by a part of its name, and `*` does not cross a folder.
        assert!(!glob_matches("*.db", "/p/a.db.bak"));
        assert!(!glob_matches("*.db", "/p/dir.db/readme"));
        assert!(!glob_matches("*.db", "/p/dir.db/"));
        assert!(!glob_matches("a*", "/p/dir/b"));
        assert!(glob_matches("*", "/p/dir/b"), "a lone star is any name");
        assert!(glob_matches("?.md", "/p/a.md") && !glob_matches("?.md", "/p/ab.md"));
        // A glob with a folder is held against the end of the path from a folder's start; `**` crosses folders, `/` at the start anchors.
        assert!(glob_matches("data/*.csv", "/p/data/a b.csv"));
        assert!(glob_matches("Data/*.CSV", "/p/data/a b.csv"));
        assert!(!glob_matches("data/*.csv", "/p/mydata/a.csv"));
        assert!(!glob_matches("data/*.csv", "/p/data/deep/a.csv"));
        assert!(glob_matches("data/**/*.csv", "/p/data/deep/er/a.csv"));
        assert!(glob_matches("data/**/*.csv", "/p/data/a.csv"), "`**/` is any number of folders, none too");
        assert!(!glob_matches("data/**/*.csv", "/p/data/deep/a.txt") && !glob_matches("data/**/*.csv", "/p/datax/a.csv"));
        assert!(glob_matches("**/*.csv", "/p/data/a.csv") && glob_matches("**/*.csv", "a.csv"));
        assert!(glob_matches("data/**", "/p/data/deep/er/a.csv") && glob_matches("**", "/p/a"));
        assert!(glob_matches("/p/data/*.csv", "/p/data/a.csv"));
        assert!(!glob_matches("/data/*.csv", "/p/data/a.csv"));
        // Nothing is named by nothing, and a letter of two bytes is a letter.
        assert!(!glob_matches("", "/p/a.db") && !glob_matches("  ", "/p/a.db") && !glob_matches("*.db", ""));
        assert!(glob_matches("*.\u{e9}t\u{e9}", "/p/Fin.\u{c9}T\u{c9}"));
        // The glob is read as it is: the characters of a regular expression mean nothing here.
        assert!(glob_matches("a+b[1].txt", "/p/A+B[1].TXT") && !glob_matches("a+b[1].txt", "/p/aab1.txt"));
        // A path that is very long is read at its end, and a glob that is all stars does not take long to say no.
        let long = format!("{}/x.db", "d/".repeat(5000));
        assert!(glob_matches("*.db", &long));
        assert!(!glob_matches("*a*a*a*a*a*a*a*a*a*b", &"a".repeat(2000)));
    }

    #[test]
    fn an_opener_opens_what_any_of_its_globs_names() {
        let opener = PluginOpenerSpec { id: "tables".into(), title: "Tables".into(), glob: vec!["*.sqlite".into(), "*.db".into()] };
        assert!(opener.opens("/p/a.DB") && opener.opens("/p/b c/d.sqlite") && !opener.opens("/p/a.txt"));
        assert!(!PluginOpenerSpec::default().opens("/p/a.txt"), "an opener with no glob opens nothing");
    }

    #[test]
    fn a_pane_button_is_for_the_panes_its_word_says() {
        // (chat, agent): a chat is an agent's too, a screen has one when an agent runs in it.
        let kinds = [(true, true), (false, true), (false, false)];
        let holds = |when: PaneWhen| kinds.map(|(chat, agent)| when.holds(chat, agent));
        assert_eq!(holds(PaneWhen::Any), [true, true, true]);
        assert_eq!(holds(PaneWhen::Chat), [true, false, false]);
        assert_eq!(holds(PaneWhen::Terminal), [false, true, true]);
        assert_eq!(holds(PaneWhen::Agent), [true, true, false]);
        for when in [PaneWhen::Any, PaneWhen::Chat, PaneWhen::Terminal, PaneWhen::Agent] {
            assert_eq!(serde_json::from_value::<PaneWhen>(json!(when.word())).unwrap(), when, "the word is the word of the manifest");
        }
    }

    #[test]
    fn words_for_the_composer_are_a_request_of_their_own_with_a_pane_and_text() {
        assert_eq!(
            HostCall::from_rpc("ui.compose.insert", &json!({ "pane": 4, "text": "Review PR 12" })).unwrap(),
            HostCall::UiComposeInsert { pane: 4, text: "Review PR 12".into() }
        );
        let err = HostCall::from_rpc("ui.compose.insert", &json!({ "text": "no pane" })).unwrap_err();
        assert_ne!(err.0, ERR_UNKNOWN_METHOD, "it is a method that is known and was given badly");
        assert!(HostCall::from_rpc("ui.compose.send", &json!({ "pane": 4, "text": "x" })).is_err(), "there is no way to send, only to insert");
    }
}

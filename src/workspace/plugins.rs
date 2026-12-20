//! What a window does with plugins: the list the server last said, the commands that are found in the one search, the chips on the
//! strip of tabs and on the rail, and the messages that plugins show (toasts). What a card of the settings looks like is
//! `settings_ui/plugins_page.rs`; the words, the order and the limits are functions here, with tests of their own.
//!
//! A window that is told by an older server that it hosts no plugins asks for none and shows none: the session says so
//! (`Session::speaks_plugins`), and `Workspace::plugins_known` is what a page asks to tell the person.

use super::notice::Hold;
use super::notice_card::{BUTTON_MOST, CROSS, Face, Handler, card, come, go, is_long, is_long_under, measured};
use super::pill::AFTER_POINTER;
use super::*;
use crate::chat_ui::ComposerAction;
use crate::design::{Lit, Surface as _, Tone};
use crate::plugin_proto::{PluginStatus, PluginSummary, ToastAction, Tone as PluginTone};
use crate::settings_ui::plugins_page::PluginDo;
use std::collections::VecDeque;
use crate::design::{Form, Shaped};

// ---- words ---------------------------------------------------------------------------------------------------------------

/// What the settings say when the server is from before plugins: it cannot be asked about them, and the way to a server that can
/// is to end the old one.
pub(crate) const OLDER_SERVER: &str =
    tr_const!("This Cursio server was started by an older app. Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again to use plugins.");

/// What is put on the line of the agent for a new plugin: the person says what it is to do, and sends it. A line is left with a space
/// after it, for what follows.
pub(crate) const PLUGIN_ASK: &str = "Write me a plugin that ";

/// How a plugin stands, in the colour that says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mood {
    Calm,
    Good,
    Busy,
    Warn,
    Bad,
}

/// The two colours of a mood on a plugin's card: `(tint, ink)`. The tint is the colour of a mark, the wash of the tile and of the pill, and is
/// the dot's colour (`done`, `waiting`); the ink is of the words on them, the letter and the pill's words, which are read, so it is the words'
/// own (`ok`, `warn`).
pub(crate) fn mood_colours(mood: Mood, theme: &Theme) -> (Hsla, Hsla) {
    match mood {
        Mood::Calm => (theme.text_dim, theme.text_dim),
        Mood::Good => (theme.done, theme.ok),
        Mood::Busy => (theme.working(), theme.working()),
        Mood::Warn => (theme.waiting, theme.warn),
        Mood::Bad => (theme.danger, theme.danger),
    }
}

/// The most of a reason that the pill of a card shows: the rest is under the name, whole.
const REASON_SHOWN: usize = 38;

/// The first line of `text`, cut to `most` characters with an ellipsis where it was cut. The characters that turn a line round (`wire::is_turning`) are left out: what a plugin says is read from
/// the left as it was written.
pub(crate) fn cut(text: &str, most: usize) -> String {
    let text = crate::wire::without_turning(text);
    let line = text.lines().next().unwrap_or_default().trim();
    if line.chars().count() <= most {
        return line.to_string();
    }
    let kept = crate::graphemes::head(line, most.saturating_sub(1));
    format!("{}\u{2026}", kept.trim_end())
}

/// The line of a plugin's log about a message that the window let go of for the rate it came at: `before` is how many were let go of since the last such line with none written for them.
fn dropped_line(title: &str, before: u32) -> String {
    format!("[window] dropped a message (more than {TOASTS_PER_PLUGIN} in {}), {before} more since the last line: {}", crate::elapsed::span(RATE_SPAN.as_secs()), cut(title, 90))
}

/// `text` with no backticks in it: a word between a pair is put in curly quotes, as the window quotes a name everywhere else. The
/// install writes its sentences plain at the source (`plugin_install`); this is for what none of ours said first: an error that a
/// plugin's program, git or the command line's own words sent (`refused: file `x` is 2.0 MiB`), which a person reads as it comes.
pub(crate) fn plain(text: &str) -> String {
    let mut quoting = false;
    text.chars()
        .map(|letter| match letter {
            '`' => {
                quoting = !quoting;
                if quoting { '\u{201c}' } else { '\u{201d}' }
            }
            other => other,
        })
        .collect()
}

/// The words of the pill of a plugin's card, and how it stands.
pub(crate) fn standing(status: &PluginStatus) -> (String, Mood) {
    match status {
        PluginStatus::Running => (tr!("Running").to_string(), Mood::Good),
        PluginStatus::Off => (tr!("Off").to_string(), Mood::Calm),
        PluginStatus::Building => (tr!("Building\u{2026}").to_string(), Mood::Busy),
        PluginStatus::Failed(reason) => (reason_of(tr!("Failed"), reason), Mood::Bad),
        PluginStatus::NeedsApproval => (tr!("Needs approval").to_string(), Mood::Warn),
        PluginStatus::Invalid(reason) => (reason_of(tr!("Invalid"), reason), Mood::Bad),
        PluginStatus::SafeMode => (tr!("Off (safe mode)").to_string(), Mood::Calm),
    }
}

/// What the pill of a card says, if it says anything. A plugin that is off has none: the switch beside it says so, and a pill that
/// repeats the switch is a second word for one fact. A failure is the state only (`Failed`): what went wrong is the line under the name
/// (`failure_line`), so that it is read in one place and not twice. `standing` is the whole of it, for the places that have one line.
pub(crate) fn card_says(status: &PluginStatus) -> Option<(String, Mood)> {
    match status {
        PluginStatus::Off => None,
        PluginStatus::Failed(_) => Some((tr!("Failed").to_string(), Mood::Bad)),
        PluginStatus::Invalid(_) => Some((tr!("Invalid").to_string(), Mood::Bad)),
        other => Some(standing(other)),
    }
}

/// What went wrong, whole, on the line under a card's name, in plain words: the one place a failure's reason is said. None when the
/// plugin has not failed, or the host gave no reason.
pub(crate) fn failure_line(status: &PluginStatus) -> Option<String> {
    match status {
        PluginStatus::Failed(reason) | PluginStatus::Invalid(reason) => Some(plain(&cut(reason, 160))).filter(|line| !line.is_empty()),
        _ => None,
    }
}

/// What a card offers beside its switch, as (Reload, Logs). Reload is there where it can do something, that is when the plugin runs or
/// has failed: for one that is off, building, invalid or waiting for approval it would be a dim button that says "not now" to a person
/// who did not ask. Logs is there when the plugin is at work and may write one, or when there is a log to show: a plugin that is off and
/// never wrote a line has none, and a click on it would only say that there is nothing.
pub(crate) fn offers(status: &PluginStatus, has_log: bool) -> (bool, bool) {
    let reload = matches!(status, PluginStatus::Running | PluginStatus::Failed(_));
    let at_work = matches!(status, PluginStatus::Running | PluginStatus::Building | PluginStatus::Failed(_));
    (reload, at_work || has_log)
}

fn reason_of(word: &str, reason: &str) -> String {
    match cut(reason, REASON_SHOWN) {
        short if short.is_empty() => word.to_string(),
        short => format!("{word} \u{b7} {short}"),
    }
}

/// The name a plugin is shown by: its own, or its folder's when it has none (a manifest that could not be read).
pub(crate) fn shown_name(plugin: &PluginSummary) -> &str {
    if plugin.name.trim().is_empty() { &plugin.id } else { &plugin.name }
}

/// What the card that asks to remove a plugin says it does: it is stopped first if it runs, and what is deleted.
pub(crate) fn removal_says(plugin: &PluginSummary) -> String {
    // A whole sentence for each case: the first is not a piece that another language may put in front of the second as it stands.
    if matches!(plugin.status, PluginStatus::Running | PluginStatus::Building) {
        tr!("It is stopped first. Its folder, settings and data are deleted. This cannot be undone.").to_string()
    } else {
        tr!("Its folder, settings and data are deleted. This cannot be undone.").to_string()
    }
}

/// The plugin and the reason in the host's words for a removal that did not go through (`plugin host could not remove `demo`: cannot remove
/// /p/demo: permission denied`): the reason begins with a capital, as the other reasons of the window do, and is cut.
pub(crate) fn removal_failure(message: &str) -> Option<(String, String)> {
    let rest = message.strip_prefix("plugin host could not remove `")?;
    let (id, why) = rest.split_once("`: ")?;
    Some((id.to_string(), capital(why)))
}

/// A reason in the host's words, cut, and beginning with a capital as the other reasons of the window do.
fn capital(why: &str) -> String {
    let said = cut(why, 160);
    said.chars().next().map_or(String::new(), |first| first.to_uppercase().chain(said.chars().skip(1)).collect())
}

/// The key of the progress line of a removal (`remove:demo`): the page of the plugins keeps it on the card of that plugin.
pub(crate) const REMOVE_PROGRESS: &str = "remove:";

/// The words on the card of a plugin that stayed, when its removal did not go through: what did not happen, then why.
pub(crate) fn removal_stayed(why: &str) -> String {
    tr_f!("The plugin was not removed: {why}", why = why)
}

/// The reason of a removal that the host answered without the words of `removal_failure`: it does not know the plugin (`no plugin is called `demo``),
/// or it was slow or is not running (`plugin host timed out`). Anything else is not an answer to a removal.
fn removal_unnamed(message: &str, id: &str) -> Option<String> {
    if message.starts_with("no plugin is called") && message.contains(&format!("`{id}`")) {
        Some(tr!("That plugin is not there any more.").to_string())
    } else if message.starts_with("plugin host ") {
        Some(capital(message))
    } else {
        None
    }
}

/// What a person is told when a command of a plugin did not run, in plain words: the server's message starts with a small word
/// that says why (`refused`, `busy_typing`, `timeout`, `not_yours` ...), and that word is never shown.
pub(crate) fn failure_words(plugin: &str, command: &str, message: &str) -> String {
    let what = if command.is_empty() { tr!("The command").to_string() } else { format!("\u{201c}{command}\u{201d}") };
    let code = message.split_once(':').map_or("", |(code, _)| code.trim());
    let why = match code {
        "refused" => tr_f!("Cursio did not allow what {plugin} asked for.", plugin = plugin),
        "busy_typing" => tr!("You are typing in that pane. Try again when you stop.").to_string(),
        "timeout" => tr_f!("{plugin} did not answer in time.", plugin = plugin),
        "not_yours" => tr_f!("{plugin} may not touch that pane: it belongs to someone else.", plugin = plugin),
        "cap_reached" => tr_f!("{plugin} has done as much as it may for now. Try again in a minute.", plugin = plugin),
        "unknown_method" | "bad_params" => tr_f!("{plugin} asked in a way that Cursio does not understand.", plugin = plugin),
        _ if message == "plugin stopped" => tr_f!("{plugin} stopped while it was doing it.", plugin = plugin),
        _ if message.starts_with("no plugin is called") => tr!("That plugin is not there any more.").to_string(),
        _ if message.contains("is not running") => tr_f!("{plugin} is not running. Turn it on in Settings, Plugins.", plugin = plugin),
        _ => {
            let said = message.split_once(": ").map_or(message, |(_, said)| said);
            let said = cut(said, 120);
            // The plugin's own words stand after a full stop of ours: a capital in front, as the sentences of the other reasons have (build240's sweep).
            let said = said.chars().next().map_or(String::new(), |first| first.to_uppercase().chain(said.chars().skip(1)).collect());
            if said.is_empty() { tr_f!("{plugin} could not do it.", plugin = plugin) } else { format!("{said}.").replace("..", ".") }
        }
    };
    tr_f!("{what} did not run. {why}", what = what, why = why)
}

// ---- the chips -------------------------------------------------------------------------------------------------------------

/// How many chips of all the plugins together are shown, on the strip and on the rail.
pub(crate) const CHIPS_SHOWN: usize = 4;
/// The longest label of a chip, in characters, and the shortest of the three that a round chip has room for.
pub(crate) const CHIP_LABEL: usize = 32;
pub(crate) const CHIP_SHORT: usize = 3;

/// What the chip says that stands for the `more` plugin chips with no room on the strip, and what its tooltip says: a plug and a count,
/// never "+1" (beside the new-tab "+" that read as "new tab, new tab 1").
pub(crate) fn folded_words(more: usize) -> (String, String) {
    (more.to_string(), tr_n!(more, "{n} more plugin chip", "{n} more plugin chips"))
}

/// A chip of a plugin, ready to be drawn: whose it is, what it says in full and cut, the few letters a round chip has room for, how
/// it looks, and what a click on it runs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChipView {
    pub plugin: String,
    pub plugin_name: String,
    pub id: String,
    pub full: String,
    pub label: String,
    pub short: String,
    pub look: rail::Look,
    pub command: Option<String>,
}

impl ChipView {
    /// What the scripts call it: `ctl plugin-chip-ID-CHIP`.
    pub fn probe(&self) -> String {
        format!("plugin-chip-{}-{}", self.plugin, self.id)
    }
}

/// The look that a tone of a plugin is drawn as: the colours the rail has for how an agent is.
pub(crate) fn look_of(tone: Option<PluginTone>) -> rail::Look {
    match tone.unwrap_or_default() {
        PluginTone::Neutral => rail::Look::Idle,
        PluginTone::Accent | PluginTone::Info => rail::Look::Working,
        PluginTone::Good => rail::Look::Done,
        PluginTone::Warn => rail::Look::Waiting,
        PluginTone::Bad => rail::Look::Error,
    }
}

/// The colour of a chip's words and picture: what the rail says of the look in words (`rail_ui::word_tone`: a chip is read, so `warn` and `ok`
/// and not the dot's `waiting` and `done`), except that a chip with no tone is read, and not faint. The mark of a toast is drawn in the same inks
/// (`notice_card::Level::mark`).
pub(crate) fn chip_ink(look: rail::Look, theme: &Theme) -> Hsla {
    match look {
        rail::Look::Idle => theme.text_dim,
        other => crate::rail_ui::word_tone(other, theme),
    }
}

/// The few letters of a round chip: the label's first characters up to a space, no more than three. A chip has no letters of its own
/// in the protocol, so they are taken from the words.
pub(crate) fn short_of(label: &str) -> String {
    let letters: String = label.trim().chars().take_while(|letter| !letter.is_whitespace()).take(CHIP_SHORT).collect();
    if letters.is_empty() { "\u{2022}".to_string() } else { letters }
}

/// The chips that are shown: those of the plugins that are running, in the order of the plugins and then of their chips, and the
/// first four of them, of all plugins together.
pub(crate) fn chips_of(plugins: &[PluginSummary]) -> Vec<ChipView> {
    plugins
        .iter()
        .filter(|plugin| plugin.status == PluginStatus::Running)
        .flat_map(|plugin| {
            plugin.rail_chips.iter().filter(|chip| !chip.label.trim().is_empty()).map(move |chip| ChipView {
                plugin: plugin.id.clone(),
                plugin_name: shown_name(plugin).to_string(),
                id: chip.id.clone(),
                full: chip.label.trim().to_string(),
                label: cut(&chip.label, CHIP_LABEL),
                short: short_of(&chip.label),
                look: look_of(chip.tone),
                command: chip.command.clone().filter(|command| !command.is_empty()),
            })
        })
        .take(CHIPS_SHOWN)
        .collect()
}

/// How many of `count` chips the strip of tabs has room for in a window this wide (design points): a narrow window folds them first,
/// behind one chip that says how many are not shown, before a tab gives up any room.
pub(crate) fn chips_that_fit(count: usize, width: f32) -> usize {
    let room = match width {
        w if w < 760.0 => 0,
        w if w < 980.0 => 1,
        w if w < 1200.0 => 2,
        _ => CHIPS_SHOWN,
    };
    count.min(room)
}

// ---- the buttons -----------------------------------------------------------------------------------------------------------

/// A button that a plugin puts in the head of a pane or in the footer of a chat's composer, ready to be drawn: whose it is, what it is
/// called, and what it looks like. A click runs the plugin's command `action` for the pane (`Request::PluginRunCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ButtonView {
    pub plugin: String,
    /// The name of the plugin, which a tooltip and a line of a menu say the button is whose.
    pub plugin_name: String,
    pub action: String,
    pub title: String,
    /// The name of the picture, as the manifest wrote it (`icon_of` says which picture it is).
    pub icon: String,
}

/// An id as a probe's name has it: the way a script writes it, with no space in it.
fn probe_word(id: &str) -> String {
    id.chars().map(|letter| if letter.is_whitespace() { '-' } else { letter }).collect()
}

impl ButtonView {
    /// What the scripts call it in the head of a pane: `ctl pane-plugin-ID-ACTION`. Two panes that both draw it have one name, which is
    /// the one drawn last; the menu of a pane is one at a time.
    pub fn pane_probe(&self) -> String {
        format!("pane-plugin-{}-{}", self.plugin, probe_word(&self.action))
    }

    /// What a line of the pane's menu is called after `pane-menu-` when the head had no room: `ctl pane-menu-plugin-ID-ACTION`.
    pub fn menu_key(&self) -> String {
        format!("plugin-{}-{}", self.plugin, probe_word(&self.action))
    }

    /// What the scripts call it in the footer of a chat's composer: `ctl composer-plugin-ID-ACTION`.
    pub fn composer_probe(&self) -> String {
        format!("composer-plugin-{}-{}", self.plugin, probe_word(&self.action))
    }
}

/// The picture that a name in a manifest means (`icon = "reload"`): the names that a plugin's documents know, and a few more. A name
/// that is not known is a bolt, so that a button is never left bare.
pub(crate) fn icon_of(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "check" | "tick" | "done" => assets::CHECK,
        "x" | "close" | "cancel" => assets::CLOSE,
        "plus" | "add" | "new" => assets::PLUS,
        "minus" => assets::MINUS,
        "search" | "find" => assets::SEARCH,
        "folder" => assets::FOLDER,
        "folder-open" => assets::FOLDER_OPEN,
        "folder-plus" => assets::FOLDER_PLUS,
        "file" => assets::FILE,
        "file-plus" => assets::FILE_PLUS,
        "code" => assets::FILE_CODE,
        "text" | "doc" => assets::FILE_TEXT,
        "image" => assets::FILE_IMAGE,
        "config" => assets::FILE_CONFIG,
        "lock" => assets::FILE_LOCK,
        "alert" | "warning" | "error" => assets::ALERT,
        "play" | "run" => assets::PLAY,
        "stop" => assets::STOP, // look-allow: the picture a plugin gets when its manifest names the icon `stop`
        "square" => assets::SQUARE, // look-allow: the picture a plugin gets when its manifest names the icon `square`
        "branch" | "git" | "git-branch" => assets::GIT_BRANCH,
        "edit" | "pencil" => assets::PENCIL,
        "square-pen" | "compose" => assets::SQUARE_PEN,
        "settings" | "gear" => assets::SETTINGS,
        "send" => assets::SEND,
        "think" | "thinking" => assets::THINK,
        "tool" | "wrench" => assets::WRENCH,
        "globe" | "web" => assets::GLOBE,
        "chevron-right" | "chevron" => assets::CHEVRON_RIGHT,
        "chevron-down" => assets::CHEVRON_DOWN,
        "chevron-up" => assets::CHEVRON_UP,
        "eye" => assets::EYE,
        "pin" => assets::PIN,
        "bot" | "agent" => assets::BOT,
        "reload" | "refresh" | "sync" => assets::RELOAD,
        "undo" => assets::UNDO,
        "history" => assets::HISTORY,
        "calendar" | "schedule" => assets::CALENDAR_CLOCK,
        "kanban" | "board" => assets::KANBAN,
        "filter" => assets::FILTER,
        "chat" => assets::CHAT,
        "terminal" | "prompt" => assets::PROMPT,
        "server" => assets::SERVER,
        "laptop" => assets::LAPTOP,
        "mic" => assets::MIC,
        "open" | "external" => assets::OPEN,
        "scan" => assets::SCAN,
        "swap" => assets::SWAP,
        "command" => assets::COMMAND,
        "hexagon" => assets::HEXAGON,
        "maximize" => assets::MAXIMIZE,
        "minimize" => assets::MINIMIZE,
        "arrow-left" => assets::ARROW_LEFT,
        "arrow-right" => assets::ARROW_RIGHT,
        "steer" => assets::STEER,
        // `bolt` and `zap` are the bolt, as is every name that is not here.
        _ => assets::ZAP,
    }
}

/// The first twelve (`MAX_SHOWN_CONTROLS`) of the buttons that `pick` makes of the plugins that are running, in the order of the plugins
/// and then of their manifests. A plugin that is off, failed, or waits for approval has none: a button for what cannot answer is a
/// click that does nothing.
fn buttons_of<'a>(plugins: &'a [PluginSummary], pick: impl Fn(&'a PluginSummary) -> Vec<(&'a str, &'a str, &'a str)>) -> Vec<ButtonView> {
    plugins
        .iter()
        .filter(|plugin| plugin.status == PluginStatus::Running)
        .flat_map(|plugin| {
            pick(plugin).into_iter().filter(|(_, title, _)| !title.trim().is_empty()).map(move |(action, title, icon)| ButtonView {
                plugin: plugin.id.clone(),
                plugin_name: shown_name(plugin).to_string(),
                action: action.to_string(),
                title: cut(title, 60),
                icon: icon.to_string(),
            })
        })
        .take(crate::plugin_proto::MAX_SHOWN_CONTROLS)
        .collect()
}

/// The buttons for the head of a pane that shows a chat (`chat`) or a screen, and has an agent in it (`agent`) or has none: those of
/// the running plugins whose `when` holds for it. The twelve are counted among those this pane gets, so that a button for another kind
/// of pane never takes the place of one for this.
pub(crate) fn pane_buttons_of(plugins: &[PluginSummary], chat: bool, agent: bool) -> Vec<ButtonView> {
    buttons_of(plugins, |plugin| {
        plugin.pane_actions.iter().filter(|spec| spec.when.holds(chat, agent)).map(|spec| (spec.id.as_str(), spec.title.as_str(), spec.icon.as_str())).collect()
    })
}

/// The buttons for the footer of a chat's composer: those of the running plugins, twelve at most in all.
pub(crate) fn composer_buttons_of(plugins: &[PluginSummary]) -> Vec<ButtonView> {
    buttons_of(plugins, |plugin| {
        plugin.composer_actions.iter().map(|spec| (spec.id.as_str(), spec.title.as_str(), spec.icon.as_str())).collect()
    })
}

/// The same, as the chat is told of them (`ChatView::set_plugin_actions`).
pub(crate) fn composer_actions_of(plugins: &[PluginSummary]) -> Vec<ComposerAction> {
    composer_buttons_of(plugins)
        .into_iter()
        .map(|button| ComposerAction {
            probe: button.composer_probe(),
            icon: icon_of(&button.icon),
            plugin: button.plugin,
            plugin_name: button.plugin_name,
            action: button.action,
            title: button.title,
        })
        .collect()
}

/// The lines that a pane's menu has for buttons that the head had no room for: the button's words and the plugin's name beside them.
pub(super) fn plugin_menu_rows(buttons: &[ButtonView]) -> Vec<(String, String, pane_view::HeaderMenuDo, bool)> {
    buttons
        .iter()
        .map(|button| {
            (
                format!("{} \u{b7} {}", button.title, button.plugin_name),
                button.menu_key(),
                pane_view::HeaderMenuDo::Plugin { plugin: button.plugin.clone(), action: button.action.clone() },
                true,
            )
        })
        .collect()
}

// ---- the openers -----------------------------------------------------------------------------------------------------------

/// A way that a running plugin offers to open a file: a line of the file's menu in the Files panel, `Open with TITLE`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpenerView {
    pub plugin: String,
    pub plugin_name: String,
    pub opener: String,
    pub title: String,
}

impl OpenerView {
    /// What the scripts call its line in the menu: `ctl files-open-with-ID-OPENER`.
    pub fn probe(&self) -> String {
        format!("files-open-with-{}-{}", self.plugin, probe_word(&self.opener))
    }
}

/// The openers of the running plugins for the file at `path`, in the order of the plugins and then of their manifests: those whose
/// globs name the file (`PluginOpenerSpec::opens`: a path with spaces, a capital in the ending), twelve at most in all, and the openers
/// of other kinds of files do not take a place of the twelve. A plugin that is off, failed or not yet approved offers none, and an
/// opener that has no words is none.
pub(crate) fn openers_for(plugins: &[PluginSummary], path: &str) -> Vec<OpenerView> {
    plugins
        .iter()
        .filter(|plugin| plugin.status == PluginStatus::Running)
        .flat_map(|plugin| {
            plugin.openers.iter().filter(|spec| !spec.title.trim().is_empty() && spec.opens(path)).map(move |spec| OpenerView {
                plugin: plugin.id.clone(),
                plugin_name: shown_name(plugin).to_string(),
                opener: spec.id.clone(),
                title: cut(&spec.title, 60),
            })
        })
        .take(crate::plugin_proto::MAX_SHOWN_CONTROLS)
        .collect()
}

/// The words of the line for an opener: `Open with TITLE`, and the plugin's name after the title when two of the openers that are
/// listed carry one title (two plugins that both say `Table`), so that the lines can be told apart.
pub(crate) fn open_with_label(opener: &OpenerView, all: &[OpenerView]) -> String {
    let alike = all.iter().filter(|other| other.title.eq_ignore_ascii_case(&opener.title)).count();
    if alike > 1 { tr_f!("Open with {} \u{b7} {}", opener.title, opener.plugin_name) } else { tr_f!("Open with {}", opener.title) }
}

/// The lines of a file's menu for `openers`, to stand before "Copy path": each opens the file with that plugin
/// (`Workspace::plugin_open_file`). They are only ever lines of the menu: no opener becomes the way that a file opens by itself.
pub(super) fn open_with_items(openers: &[OpenerView], this: &gpui_kit::WeakEntity<Workspace>, path: &Path, theme: Theme) -> Vec<PopupMenuItem> {
    openers
        .iter()
        .map(|opener| {
            let (label, name) = (open_with_label(opener, openers), opener.probe());
            let (this, path, opener) = (this.clone(), path.to_path_buf(), opener.clone());
            crate::controls::menu_item(move |_, _| {
                let name = name.clone();
                probe::named(controls::menu_line(label.clone(), controls::MenuLook::default(), true, theme), move || name)
            })
            .on_click(move |_, window, cx| {
                this.update(cx, |this, cx| this.plugin_open_file(&opener, &path, window, cx)).ok();
            })
        })
        .collect()
}

/// What a plugin answered when it was asked to open a file (`Reply::PluginOpened`): for which file, and the document or why none.
pub(crate) struct OpenAnswer {
    pub plugin: String,
    pub opener: String,
    pub path: String,
    pub doc: Option<crate::tsp::Native>,
    pub error: Option<String>,
}

/// What the peek says, in one quiet line, when a plugin did not draw a file, in plain words: the server's message starts with a small
/// word that says why (`timeout`, `bad_params` ...), and that word is never shown. The file stays as the peek had it.
pub(crate) fn open_failure_words(plugin: &str, message: &str) -> String {
    let message = message.trim();
    let (code, said) = match message.split_once(':') {
        Some((code, said)) if !code.trim().is_empty() && !code.trim().contains(char::is_whitespace) => (code.trim(), said.trim()),
        _ => ("", message),
    };
    match code {
        "timeout" => tr_f!("{plugin} did not answer in time.", plugin = plugin),
        "refused" => tr_f!("Cursio did not allow what {plugin} asked for.", plugin = plugin),
        "unknown_method" => tr_f!("{plugin} does not know how to open files, though it says it does.", plugin = plugin),
        _ if message == "plugin stopped" => tr_f!("{plugin} stopped while it was opening the file.", plugin = plugin),
        _ if message.starts_with("no plugin is called") => tr!("That plugin is not there any more.").to_string(),
        _ if message.contains("is not running") => tr_f!("{plugin} is not running. Turn it on in Settings, Plugins.", plugin = plugin),
        _ if message.contains("does not open that kind of file") || message.contains("has no way to open files") => tr_f!("{plugin} does not open this file.", plugin = plugin),
        _ if said.is_empty() => tr_f!("{plugin} could not open it.", plugin = plugin),
        _ => tr_f!("{plugin} could not open it: {}.", cut(said, 120).trim_end_matches('.'), plugin = plugin),
    }
}

// ---- the messages ----------------------------------------------------------------------------------------------------------

/// How serious a message of a plugin is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    Info,
    Ok,
    Warn,
    Error,
}

impl Level {
    /// The level a plugin named; one that is not known is plain information.
    pub fn of(word: &str) -> Level {
        match word.trim().to_ascii_lowercase().as_str() {
            "ok" | "good" | "success" | "done" => Level::Ok,
            "warn" | "warning" => Level::Warn,
            "error" | "bad" | "danger" => Level::Error,
            _ => Level::Info,
        }
    }

    /// How long a message stays, or none: an error stays until the person puts it away, because one that said what failed and went in six seconds was never read.
    pub fn stays(self) -> Option<Duration> {
        (self != Level::Error).then_some(Duration::from_secs(4))
    }

    /// Whether it says that something went wrong or could not be done (a warning and an error): what a notice of the window counts as a problem.
    pub fn bad(self) -> bool {
        matches!(self, Level::Warn | Level::Error)
    }
}

/// The most messages that stand at once, and how many one plugin may show in `RATE_SPAN`.
pub(crate) const TOASTS_STACKED: usize = 3;
pub(crate) const TOASTS_PER_PLUGIN: usize = 3;
pub(crate) const RATE_SPAN: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Toast {
    pub id: u64,
    pub plugin: String,
    /// The name of the plugin, which the message says it is whose.
    pub name: String,
    pub level: Level,
    pub title: String,
    pub sub: Option<String>,
    /// The whole message, title and then line, when what the card shows of it is cut or is more than one line: the card opens to it (`notice_card::Face::full`).
    pub full: Option<String>,
    /// A button on the message that runs a command of the plugin (`ui.toast`'s `action`).
    pub action: Option<ToastAction>,
    /// When it goes by itself, or none for an error, which stays until it is put away.
    pub until: Option<Instant>,
    /// What the pointer has done to it: a message is kept while the pointer is on it, as the line at the foot is.
    pub hold: Hold,
}

/// The most characters of an action's label that its button shows: the rest is cut.
const ACTION_SHOWN: usize = 24;
/// The most characters of a message's title and of the line under it that its card shows: the rest is in the message that the card opens to.
const TITLE_SHOWN: usize = 90;
const SUB_SHOWN: usize = 140;

/// The messages that are up, and what lets them in: at most three stand at once (the oldest goes when a fourth comes), each stays
/// four seconds (an error until it is put away), and a plugin that says more than three in ten seconds is not let say the rest.
#[derive(Default)]
pub(crate) struct Toasts {
    shown: Vec<Toast>,
    next: u64,
    lately: HashMap<String, Vec<Instant>>,
    /// For each plugin that was let go of: when a line about it was last written, and how many messages were let go of since without one (`dropped`).
    let_go: HashMap<String, (Instant, u32)>,
}

impl Toasts {
    /// A message comes at `now`. It is put up, and its place is given; or it is let go of, with `None`, because the plugin has said
    /// as many as it may lately.
    #[allow(clippy::too_many_arguments)]
    pub fn offer(&mut self, plugin: &str, name: &str, level: Level, title: &str, sub: Option<&str>, action: Option<ToastAction>, now: Instant) -> Option<u64> {
        let times = self.lately.entry(plugin.to_string()).or_default();
        times.retain(|at| now.saturating_duration_since(*at) < RATE_SPAN);
        if times.len() >= TOASTS_PER_PLUGIN {
            return None;
        }
        times.push(now);
        self.next += 1;
        let id = self.next;
        // The card has the title and one line under it: what is more than that is kept whole, for the card that opens.
        let (title, sub) = (title.trim(), sub.map(str::trim).filter(|sub| !sub.is_empty()));
        let cut_short = title.chars().count() > TITLE_SHOWN || sub.is_some_and(|sub| sub.chars().count() > SUB_SHOWN || sub.contains('\n'));
        let full = cut_short.then(|| match sub {
            Some(sub) => format!("{title}\n{sub}"),
            None => title.to_string(),
        });
        self.shown.push(Toast {
            id,
            plugin: plugin.to_string(),
            name: name.to_string(),
            level,
            title: cut(title, TITLE_SHOWN),
            sub: sub.map(|sub| cut(&sub.split_whitespace().collect::<Vec<_>>().join(" "), SUB_SHOWN)).filter(|sub| !sub.is_empty()),
            full,
            // A message that has a button stays twice as long: a button that is gone before it can be reached is no button.
            until: level.stays().map(|stays| now + if action.is_some() { stays * 2 } else { stays }),
            hold: Hold::default(),
            action: action.map(|action| ToastAction { label: cut(&action.label, ACTION_SHOWN), command: action.command }),
        });
        while self.shown.len() > TOASTS_STACKED {
            self.shown.remove(0);
        }
        Some(id)
    }

    /// A message of `plugin` was let go of at `now`: how many have been let go of silently when a line is to be written about it (the first of a burst, and the first after `RATE_SPAN` since the last line),
    /// and `None` when the last line is newer than that, which counts the message and writes nothing. A plugin that says a message a frame, over a rate that lets none in, wrote a line (and rewrote its log)
    /// for each of them on the window's own thread (b4915).
    pub fn dropped(&mut self, plugin: &str, now: Instant) -> Option<u32> {
        match self.let_go.get_mut(plugin) {
            Some((at, silent)) if now.saturating_duration_since(*at) < RATE_SPAN => {
                *silent = silent.saturating_add(1);
                None
            }
            Some((at, silent)) => {
                *at = now;
                Some(std::mem::take(silent))
            }
            None => {
                self.let_go.insert(plugin.to_string(), (now, 0));
                Some(0)
            }
        }
    }

    /// What has stayed its time goes, but for a message that the pointer is on: that one is marked as past its time and stays, and goes `AFTER_POINTER` after the pointer leaves
    /// (`pointed`). An error has no time. Whether something went.
    pub fn expire(&mut self, now: Instant) -> bool {
        let before = self.shown.len();
        self.shown.retain_mut(|toast| match toast.until {
            Some(until) if until <= now && toast.hold.pinned() => {
                toast.hold.due = true;
                true
            }
            Some(until) => until > now,
            None => true,
        });
        self.shown.len() != before
    }

    /// The pointer came onto the message `id` or left it. One that goes by itself stays while the pointer is on it; where its time ran out under the pointer it has only
    /// `AFTER_POINTER` left once the pointer is gone. An error has no time, so the pointer changes nothing for it. Whether anything changed.
    pub fn pointed(&mut self, id: u64, on: bool, now: Instant) -> bool {
        let Some(toast) = self.shown.iter_mut().find(|toast| toast.id == id && toast.until.is_some()) else {
            return false;
        };
        if toast.hold.on == on {
            return false;
        }
        toast.hold.on = on;
        if !on && toast.hold.due && !toast.hold.read {
            toast.hold.due = false;
            toast.until = Some(now + AFTER_POINTER);
        }
        true
    }

    /// The person opened the message `id` to read it, or closed it again: one that goes by itself stays while it is open, and where its time ran out meanwhile has only `AFTER_POINTER` left once it
    /// is closed (and the pointer is off it). Whether anything changed.
    pub fn opened(&mut self, id: u64, open: bool, now: Instant) -> bool {
        let Some(toast) = self.shown.iter_mut().find(|toast| toast.id == id) else {
            return false;
        };
        if toast.hold.read == open {
            return false;
        }
        toast.hold.read = open;
        if !open && toast.hold.due && !toast.hold.on {
            toast.hold.due = false;
            toast.until = Some(now + AFTER_POINTER);
        }
        true
    }

    /// A click takes a message away. Whether it was there.
    pub fn dismiss(&mut self, id: u64) -> bool {
        let before = self.shown.len();
        self.shown.retain(|toast| toast.id != id);
        self.shown.len() != before
    }

    /// The messages that stand, the oldest first: the newest is drawn nearest the edge.
    pub fn shown(&self) -> &[Toast] {
        &self.shown
    }

    /// When the first of them is to go: a message that stays until it is put away has no time, and one that the pointer is on waits for the pointer.
    pub fn next_due(&self) -> Option<Instant> {
        self.shown.iter().filter(|toast| !toast.hold.pinned()).filter_map(|toast| toast.until).min()
    }
}

/// Latest progress or completion message of an install, update, rollback, or outdated check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginProgressState {
    pub what: String,
    pub text: String,
    pub done: bool,
    pub error: bool,
}

/// What the window keeps of plugins besides their list.
#[derive(Default)]
pub(crate) struct State {
    pub toasts: Toasts,
    /// The commands that were asked of plugins a moment ago (plugin, command, when): the answer is an error that names neither, so
    /// the window remembers what it asked to say whose the error is.
    asked: VecDeque<(String, String, Instant)>,
    /// The screens that plugins draw, as the window holds them (see `plugin_panels`).
    pub panels: super::plugin_panels::Panels,
    pub progress: Option<PluginProgressState>,
    /// The holds that plugins that check turns put on the end of a turn, by pane, as the server last said them (`Reply::TurnHold`): the Thread of the pane
    /// says one under its last row (`chat_ui::turn_hold`).
    pub holds: std::collections::BTreeMap<u32, crate::wire::TurnHold>,
    /// What plugins put in the places of the window, as the server last said it (`Reply::PluginPlace`, `plugin_places.rs`).
    pub places: super::plugin_places::Places,
    /// The window's own half of the plugins that are Luau code: the code of this computer's folders, which runs here (`luau_half.rs`, b2711).
    pub luau: super::luau_half::LuauHalf,
    /// The question of a plugin that this window shows, if one is (`plugin_prompt.rs`, b2918).
    pub prompts: super::plugin_prompt::Prompts,
    /// The plugin whose removal the window asked of the server and has no answer to yet: an error that names no plugin, and is not the answer to a command, is the answer to this.
    pub removing: Option<String>,
    /// The plugins whose turn-on the window asked of the server a moment ago (plugin, when): the answer that names a plugin is for the yes that was given to it, and for nothing else.
    turning_on: VecDeque<(String, Instant)>,
    /// The copies that are being made for an agent to change (`plugin_change.rs`).
    pub changes: super::plugin_change::Changes,
    /// The list at the side that a plugin gives, and what the window holds of its questions (`plugin_list.rs`).
    pub lists: super::plugin_list::Lists,
    /// How the blocks of an answer that plugins draw are asked (`plugin_blocks.rs`).
    pub blocks: super::plugin_blocks::Blocks,
}

/// How long an ask is remembered: the server answers within five seconds.
const ASKED_FOR: Duration = Duration::from_secs(6);

/// The most that a composer's draft may hold for a plugin to add to it (`ui.compose.insert`): a person's own typing is not held to it.
const DRAFT_MOST: usize = 64 * 1024;

impl State {
    /// What was asked of plugins a moment ago, as (plugin, command): for the tests, which have no server to answer.
    #[cfg(test)]
    pub(crate) fn asked_lately(&self) -> Vec<(String, String)> {
        self.asked.iter().map(|(plugin, command, _)| (plugin.clone(), command.clone())).collect()
    }

    fn remember(&mut self, plugin: &str, command: &str, now: Instant) {
        self.asked.retain(|(_, _, at)| now.saturating_duration_since(*at) < ASKED_FOR);
        self.asked.push_back((plugin.to_string(), command.to_string(), now));
    }

    /// Whose an error is: the ask that its words name, else the oldest that has not been answered.
    fn whose(&mut self, message: &str, now: Instant) -> Option<(String, String)> {
        self.asked.retain(|(_, _, at)| now.saturating_duration_since(*at) < ASKED_FOR);
        let at = self.asked.iter().position(|(_, command, _)| message.contains(&format!("`{command}`"))).or(if self.asked.is_empty() { None } else { Some(0) })?;
        self.asked.remove(at).map(|(plugin, command, _)| (plugin, command))
    }

    /// Whose removal an error answers, and why it did not go through. A message that names its plugin is that plugin's. One that names none (the host
    /// was slow, is not running, or does not know the plugin) is the answer to the removal that waits, unless a command waits as well and could be its own.
    fn removal_answered(&mut self, message: &str, now: Instant) -> Option<(String, String)> {
        let answered = match removal_failure(message) {
            Some(named) => named,
            None => {
                self.asked.retain(|(_, _, at)| now.saturating_duration_since(*at) < ASKED_FOR);
                let id = self.removing.clone().filter(|_| self.asked.is_empty())?;
                let why = removal_unnamed(message, &id)?;
                (id, why)
            }
        };
        if self.removing.as_deref() == Some(answered.0.as_str()) {
            self.removing = None;
        }
        Some(answered)
    }

    /// A yes to turn `plugin` on was sent to the server: the answer that names it is the answer to this. A second yes on the same plugin is the same wait.
    fn turn_on_asked(&mut self, plugin: &str, now: Instant) {
        self.turning_on.retain(|(asked, at)| asked != plugin && now.saturating_duration_since(*at) < ASKED_FOR);
        self.turning_on.push_back((plugin.to_string(), now));
    }

    /// Whether an error is the host's word on a yes that the window gave a moment ago, and for which plugin: the host held it back because the plugin was written again since the list that
    /// the card was read from (`plugin_host::refused_for`), or does not know the plugin any more. An error that names a plugin that no yes waits for is no answer to one, and a yes that has
    /// no answer to it yet is not taken for another's.
    fn turn_on_answered(&mut self, message: &str, now: Instant) -> Option<NotTurnedOn> {
        self.turning_on.retain(|(_, at)| now.saturating_duration_since(*at) < ASKED_FOR);
        let changed = crate::plugin_host::refused_for(message);
        let names = |asked: &str| match changed {
            Some(plugin) => plugin == asked,
            None => message.starts_with("no plugin is called") && message.contains(&format!("`{asked}`")),
        };
        let at = self.turning_on.iter().position(|(asked, _)| names(asked))?;
        let (plugin, _) = self.turning_on.remove(at)?;
        Some(if changed.is_some() { NotTurnedOn::Changed(plugin) } else { NotTurnedOn::Gone(plugin) })
    }
}

/// Why the host did not take a yes to turn a plugin on, when it answered with the plugin's name.
#[derive(Debug, PartialEq, Eq)]
enum NotTurnedOn {
    /// The folder was written again after the list that the card was read from: nothing was turned on or approved, and the person is asked again on what is there now.
    Changed(String),
    /// The host does not know the plugin: it was taken away since.
    Gone(String),
}

// ---- the one search ------------------------------------------------------------------------------------------------------

/// The commands of the plugins that are running, as rows of the one search.
pub(crate) fn command_entries(plugins: &[PluginSummary]) -> Vec<Entry> {
    plugins
        .iter()
        .filter(|plugin| plugin.status == PluginStatus::Running)
        .flat_map(|plugin| plugin.commands.iter().map(move |command| Entry::plugin_command(&plugin.id, shown_name(plugin), command)))
        .collect()
}

// ---- the window ------------------------------------------------------------------------------------------------------------

impl Workspace {
    /// What the server last said of the plugins on this computer. Nothing while the server is one that does not host them.
    pub fn plugins(&self) -> &[PluginSummary] {
        &self.plugins
    }

    /// Whether the server of this window hosts plugins: when it does not, a window asks it nothing about them.
    pub fn plugins_known(&self) -> bool {
        self.session.speaks_plugins()
    }

    /// Latest install/update/rollback/outdated progress state for Settings -> Plugins.
    pub fn plugin_progress(&self) -> Option<&PluginProgressState> {
        self.plugin_state.progress.as_ref()
    }

    pub(super) fn on_plugin_progress(
        &mut self,
        what: String,
        text: String,
        done: bool,
        error: bool,
        cx: &mut Context<Self>,
    ) {
        self.plugin_state.progress = if text.is_empty() && done && !error {
            None
        } else {
            Some(PluginProgressState {
                what,
                text: plain(&text),
                done,
                error,
            })
        };
        cx.emit(WorkspaceEvent::PluginsChanged);
        cx.notify();
    }

    /// Asks for the list, when the connection is made (a server from before plugins is not asked: the session sees to it).
    pub(super) fn plugins_ask(&mut self) {
        self.session.request(&Request::PluginList);
    }

    /// The server said what the plugins are: the page, the chips and the one search show it.
    pub(super) fn set_plugins(&mut self, list: Vec<PluginSummary>, cx: &mut Context<Self>) {
        let first = !self.plugin_state.panels.listed;
        // The window's own half knows what the server cannot see of the plugins that are code: it is told the list, and what it knows is laid over it (b2711).
        let heard_afresh = self.plugin_state.luau.hear(&list);
        let list = super::luau_half::overlaid(list, &self.plugin_state.luau.standing, self.machine.is_some());
        // The removal that was waited for is over once its plugin is not in the list.
        if self.plugin_state.removing.as_ref().is_some_and(|id| !list.iter().any(|plugin| &plugin.id == id)) {
            self.plugin_state.removing = None;
        }
        if self.plugins == list && !first {
            if heard_afresh {
                self.luau_follow();
            }
            return;
        }
        let before = std::mem::replace(&mut self.plugins, list);
        if heard_afresh {
            self.luau_follow();
        }
        self.plugin_state.places.keep_only(&self.plugins);
        self.plugin_panels_follow(cx);
        self.plugin_composers_follow(cx);
        self.plugin_acts_follow(&before, cx);
        self.plugin_lists_changed(&before, cx);
        cx.emit(WorkspaceEvent::PluginsChanged);
        cx.notify();
    }

    /// The chats are told which buttons plugins put in the footers of their fields and which lines they put under them, now that the list is another or a line is.
    pub(super) fn plugin_composers_follow(&mut self, cx: &mut Context<Self>) {
        let actions = composer_actions_of(&self.plugins);
        let lines = self.composer_lines();
        let chats: Vec<Entity<ChatView>> = self.panes.values().filter_map(|pane| pane.chat.clone()).collect();
        for chat in chats {
            chat.update(cx, |chat, cx| {
                chat.set_plugin_actions(actions.clone(), cx);
                chat.set_plugin_lines(lines.clone(), cx);
            });
        }
    }

    /// What the window shows of plugins, as text for a script: the plugins and how each stands, the chips that are drawn, the commands
    /// the one search lists, and the messages that are up. Nothing while there are none of them.
    pub(super) fn plugins_report(&self) -> String {
        let mut out = String::new();
        for plugin in &self.plugins {
            out.push_str(&format!("plugin {}: {}\n", plugin.id, standing(&plugin.status).0));
        }
        for chip in chips_of(&self.plugins) {
            out.push_str(&format!(
                "plugin chip {}: \"{}\" short \"{}\" look {:?}{}\n",
                chip.probe(),
                chip.label,
                chip.short,
                chip.look,
                chip.command.as_ref().map(|command| format!(" runs {command}")).unwrap_or_default()
            ));
        }
        // The chip that a plugin put next to the title of the heads (`plugin_places.rs`), as the heads draw it.
        if let Some(view) = self.place_chip() {
            out.push_str(&format!(
                "plugin place {}: {} \"{}\" look {:?}{}{}\n",
                crate::plugin_proto::PLACE_PANE_CHIP,
                view.plugin,
                view.label,
                view.look,
                if view.picture.is_some() { " picture=kept" } else { "" },
                view.command.as_ref().map(|command| format!(" command={command}")).unwrap_or_default()
            ));
        }
        // The lines under the fields and the items of the head's menu (`composer.line`, `pane.menu`), one for each running plugin that put one, as the Threads and the menu draw them.
        for view in self.place_lines() {
            out.push_str(&format!(
                "plugin place {}: {} \"{}\" look {:?}{}\n",
                crate::plugin_proto::PLACE_COMPOSER_LINE,
                view.plugin,
                view.label,
                view.look,
                view.command.as_ref().map(|command| format!(" command={command}")).unwrap_or_default()
            ));
        }
        for view in self.place_items() {
            out.push_str(&format!(
                "plugin place {}: {} \"{}\" command={}\n",
                crate::plugin_proto::PLACE_PANE_MENU,
                view.plugin,
                view.label,
                view.command.as_deref().unwrap_or_default()
            ));
        }
        for row in self.plugin_rows() {
            out.push_str(&format!("plugin command: {} ({})\n", row.title, row.detail.as_deref().unwrap_or_default()));
        }
        self.plugin_tabs_report(&mut out);
        for toast in self.plugin_state.toasts.shown() {
            out.push_str(&format!("plugin toast: {:?} {} | {}{}\n", toast.level, toast.name, toast.title, toast.sub.as_ref().map(|sub| format!(" | {sub}")).unwrap_or_default()));
        }
        out
    }

    /// The commands of the plugins that are running, as the one search has them.
    pub(super) fn plugin_rows(&self) -> Vec<Entry> {
        let mut rows = command_entries(&self.plugins);
        rows.extend(super::plugin_panels::panel_entries(&self.plugins));
        rows
    }

    /// A row of the one search was chosen: the plugin is asked to run the command, with the pane in front.
    pub(super) fn run_plugin_command(&mut self, plugin: &str, command: &str) {
        let pane = self.tabs.get(self.active).map(|tab| tab.focused);
        self.run_plugin_command_in(plugin, command, pane);
    }

    /// The plugin is asked to run the command for a pane (a button of that pane's head or of its composer): what it answers with is
    /// a message, a chip, a screen, or words for the composer, and an error is told in plain words (`plugin_problem`). Nothing is typed
    /// for the person and nothing is sent to an agent by this.
    pub(super) fn run_plugin_command_in(&mut self, plugin: &str, command: &str, pane: Option<PaneId>) {
        self.plugin_state.remember(plugin, command, Instant::now());
        // A plugin that is code runs here: its half is asked, and the server is not (b2711).
        if self.luau_command(plugin, command, pane) {
            return;
        }
        self.session.request(&Request::PluginRunCommand { id: plugin.to_string(), command: command.to_string(), pane });
    }

    /// The buttons that plugins put in the head of a pane: of the plugins that run, those whose `when` is for what is in the pane. A pane
    /// that is not in this window has none.
    pub(super) fn pane_plugin_buttons(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<ButtonView> {
        if self.plugins.is_empty() {
            return Vec::new();
        }
        let Some(pane) = self.panes.get(&id) else { return Vec::new() };
        // An agent is in the pane when it has a chat, says how it is, or is a program that is known to be one: in either of its forms.
        let agent = pane.chat.is_some() || {
            let terminal = pane.terminal.read(cx);
            terminal.status.is_some() || terminal.process.as_deref().is_some_and(|process| self.is_agent(process))
        };
        pane_buttons_of(&self.plugins, pane.shows_chat(), agent)
    }

    /// One plugin's button in the head of pane `id`, as an icon among the head's own (it shows with them while the pointer is on the
    /// pane). A click runs the plugin's command for this pane.
    pub(super) fn pane_plugin_button(&self, id: PaneId, at: usize, button: &ButtonView, group: SharedString, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (plugin, action) = (button.plugin.clone(), button.action.clone());
        let name = button.pane_probe();
        probe::named(
            controls::icon_button(("pane-plugin", (u64::from(id) << 8) | at as u64), icon_of(&button.icon), theme)
                .chrome()
                .shown_with(group)
                .tooltip(widgets::tip_with(button.title.clone(), tr_f!("Plugin \u{b7} {}", button.plugin_name), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.run_plugin_command_in(&plugin, &action, Some(id));
                    cx.notify();
                })),
            move || name.clone(),
        )
        .into_any_element()
    }

    /// The settings (or the strip) ask for something to be done to a plugin.
    pub fn plugin_do(&mut self, what: PluginDo, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            PluginDo::Enable(id) => {
                self.plugin_state.turn_on_asked(&id, Instant::now());
                self.session.request(&Request::PluginSetEnabled { id, enabled: true, from_pane: false, reviewed: None });
            }
            // The yes of a card that was made from a list with a pin: the host is told which folder the card showed, and refuses one that is not that now (`plugin_problem` reads the refusal).
            PluginDo::EnableReviewed { id, reviewed } => {
                self.plugin_state.turn_on_asked(&id, Instant::now());
                self.session.request(&Request::PluginSetEnabled { id, enabled: true, from_pane: false, reviewed: Some(reviewed) });
            }
            PluginDo::Disable(id) => {
                self.session.request(&Request::PluginSetEnabled { id, enabled: false, from_pane: false, reviewed: None });
            }
            PluginDo::Reload(id) => self.session.request(&Request::PluginReload { id }),
            PluginDo::ReloadAll => {
                let ids: Vec<String> = self
                    .plugins
                    .iter()
                    .filter(|plugin| matches!(plugin.status, PluginStatus::Running | PluginStatus::Failed(_)))
                    .map(|plugin| plugin.id.clone())
                    .collect();
                for id in ids {
                    self.session.request(&Request::PluginReload { id });
                }
            }
            PluginDo::Setting { id, key, value } => self.session.request(&Request::PluginSetting { id, key, value }),
            PluginDo::Logs(id) => self.show_plugin_log(&id, cx),
            PluginDo::New => self.new_plugin_chat(window, cx),
            PluginDo::Change(id) => self.change_plugin(&id, window, cx),
            PluginDo::Look => self.make_look(window, cx),
            PluginDo::Install { source, ref_ } => {
                self.session.request(&Request::PluginInstall {
                    source,
                    ref_,
                    build: false,
                });
            }
            PluginDo::Update(id) => {
                self.session.request(&Request::PluginUpdate { id });
            }
            PluginDo::Rollback(id) => {
                self.session.request(&Request::PluginRollback { id });
            }
            PluginDo::DismissRolledBack(id) => {
                self.session.request(&Request::PluginRollback {
                    id: format!("clear:{id}"),
                });
            }
            PluginDo::CheckUpdates => {
                self.session.request(&Request::PluginOutdated);
            }
            PluginDo::Remove(id) => {
                // A line that an earlier removal left on the page is not what this one will say.
                if self.plugin_state.progress.as_ref().is_some_and(|said| said.what.starts_with(REMOVE_PROGRESS)) {
                    self.on_plugin_progress(String::new(), String::new(), true, false, cx);
                }
                if self.session.serves(crate::wire::READS_PLUGIN_REMOVE) {
                    self.plugin_state.removing = Some(id.clone());
                    self.session.request(&Request::PluginRemove { id, from_pane: false });
                } else {
                    // A server of an older build hangs up on a request it cannot read, so none is sent: the window says why, once, and so does the card on the page.
                    let name = self.plugins.iter().find(|plugin| plugin.id == id).map_or(id.clone(), |plugin| shown_name(plugin).to_string());
                    let why = tr!("It was started by an older Cursio. Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again.");
                    self.plugin_say((&id, &name), Level::Error, tr!("This session cannot remove a plugin"), Some(why), Some(window), cx);
                    self.on_plugin_progress(format!("{REMOVE_PROGRESS}{id}"), removal_stayed(why), true, true, cx);
                }
            }
        }
    }

    /// New plugin...: a chat with the default agent is opened, and what starts the ask is put on its line for the person to finish
    /// and send: nothing is sent, as when the Files panel puts a name on an agent's line (`send::deliver`).
    fn new_plugin_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_chat(window, cx);
        if let Some(tab) = self.tabs.get(self.active)
            && let Some(chat) = self.panes.get(&tab.focused).and_then(|pane| pane.chat.clone())
        {
            chat.update(cx, |chat, cx| chat.add_text(PLUGIN_ASK, window, cx));
        }
    }

    /// The log of a plugin is shown where the Mac shows a file: in Finder, selected. A plugin of another computer has its log there.
    fn show_plugin_log(&mut self, id: &str, cx: &mut Context<Self>) {
        let path = crate::plugin_host::plugin_log_path(&crate::config::data_dir(), id);
        if self.machine.is_none() && path.is_file() {
            files::open(&path, files::Open::Show);
        } else {
            let name = self.plugins.iter().find(|plugin| plugin.id == id).map_or(id.to_string(), |plugin| shown_name(plugin).to_string());
            self.plugin_say((id, &name), Level::Info, tr!("No log to show yet"), Some(tr!("It is written when the plugin has something to say.")), None, cx);
        }
    }

    /// A message from a plugin: put up as a pill, and said by the system when the window is away.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plugin_toast(&mut self, plugin: &str, level: &str, title: &str, sub: Option<&str>, action: Option<ToastAction>, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.plugins.iter().find(|known| known.id == plugin).map_or(plugin.to_string(), |known| shown_name(known).to_string());
        self.plugin_say_with((plugin, &name), Level::of(level), title, sub, action, Some(window), cx);
    }

    /// A message in the window's name for a plugin: `whose` is the plugin's id and the name it is shown by.
    pub(super) fn plugin_say(&mut self, whose: (&str, &str), level: Level, title: &str, sub: Option<&str>, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.plugin_say_with(whose, level, title, sub, None, window, cx);
    }

    /// The same for a message that may have a button on it: the command of the plugin that a press runs.
    #[allow(clippy::too_many_arguments)]
    fn plugin_say_with(
        &mut self,
        whose: (&str, &str),
        level: Level,
        title: &str,
        sub: Option<&str>,
        action: Option<ToastAction>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let (plugin, name) = whose;
        let now = Instant::now();
        let Some(id) = self.plugin_state.toasts.offer(plugin, name, level, title, sub, action, now) else {
            // One line for a burst, not one for each message: the next line says how many were let go of between (b4915).
            if let Some(before) = self.plugin_state.toasts.dropped(plugin, now) {
                eprintln!("cursio: plugin {plugin} said more than {TOASTS_PER_PLUGIN} messages in {} s: the rest are dropped", RATE_SPAN.as_secs());
                if self.machine.is_none() {
                    crate::plugin_host::append_plugin_log(&crate::config::data_dir(), plugin, &dropped_line(title, before));
                }
            }
            return;
        };
        let _ = id;
        if let Some(window) = window {
            // While the window is away the system says it, with the name of whose it is, as it says what an agent wants.
            if !notify::window_active(window) {
                cx.emit(WorkspaceEvent::Notify(Note {
                    machine: self.machine.clone(),
                    pane: 0,
                    kind: Kind::Message,
                    title: name.to_string(),
                    body: match sub {
                        Some(sub) => format!("{title} \u{b7} {sub}"),
                        None => title.to_string(),
                    },
                    anchor: None,
                }));
            }
            self.mind_toasts(window, cx);
        }
        cx.notify();
    }

    /// Takes the messages away when their time is up: one timer, for the first that is due.
    fn mind_toasts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(due) = self.plugin_state.toasts.next_due() else { return };
        let wait = due.saturating_duration_since(Instant::now()) + Duration::from_millis(20);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.plugin_state.toasts.expire(Instant::now());
                this.mind_toasts(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The person chose `Open with NAME` on a file of the Files panel: the peek opens on the file, and the plugin is asked to draw it
    /// (`preview_ask_plugin`). Only the PATH goes to the plugin, whatever the size of the file: it is a program with the person's own
    /// rights and reads the file itself, so Cursio reads nothing in its name (a file of more than 8 MiB is no different). The plugin is
    /// asked in the pane that is in front, as a command is. A plugin that has stopped being there (or no longer declares the opener)
    /// since the menu was drawn is asked nothing.
    pub(super) fn plugin_open_file(&mut self, opener: &OpenerView, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let offered = self
            .plugins
            .iter()
            .any(|known| known.id == opener.plugin && known.status == PluginStatus::Running && known.openers.iter().any(|spec| spec.id == opener.opener));
        if !offered {
            return;
        }
        let pane = self.tabs.get(self.active).map(|tab| tab.focused);
        self.preview_ask_plugin(opener, pane, path, window, cx);
    }

    /// The answer to a file that a plugin was asked to open (`Reply::PluginOpened`): its document is drawn in the peek, or the peek says
    /// why there is none.
    pub(super) fn plugin_opened(&mut self, answer: OpenAnswer, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_plugin_answer(answer, window, cx);
    }

    /// Words that a plugin put on the composer line of the chat in `pane` (`ui.compose.insert`): they go on the end of what the person
    /// wrote there, after a blank line, and are NEVER sent (`ChatView::add_text`, which the Files panel's "Add to prompt"
    /// uses too). A pane that has no chat, or is not in this window, takes none, and nothing is said: a plugin cannot know what a window
    /// shows. Words that would make the draft more than `DRAFT_MOST` long are not taken, so that a plugin cannot fill a person's draft.
    pub(super) fn plugin_compose(&mut self, _plugin: &str, pane: PaneId, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone()) else { return };
        if chat.read(cx).draft(cx).len() + text.len() > DRAFT_MOST {
            return;
        }
        chat.update(cx, |chat, cx| chat.add_text(text, window, cx));
        cx.notify();
    }

    /// A plugin that checks turns holds the end of the turn in `pane`, or lets go of it (`Reply::TurnHold`): the Thread of the pane says it under its last
    /// row (`turn_hold_of`), so it is drawn again. A pane that is not in this window keeps the word no longer than the server does.
    pub(super) fn turn_hold_told(&mut self, pane: PaneId, hold: Option<crate::wire::TurnHold>, cx: &mut Context<Self>) {
        match hold {
            Some(hold) => {
                self.plugin_state.holds.insert(pane, hold);
            }
            None => {
                self.plugin_state.holds.remove(&pane);
            }
        }
        if let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }

    /// The hold that stands on the end of the turn in `pane` now, for the Thread to say.
    pub(super) fn turn_hold_of(&self, pane: PaneId) -> Option<crate::wire::TurnHold> {
        self.plugin_state.holds.get(&pane).cloned()
    }

    /// `Done anyway` under a hold: the server is asked to say the Done that it kept. The hold goes from the Thread when the server says it is gone, not before.
    pub(super) fn turn_release_pressed(&mut self, pane: PaneId) {
        self.session.request(&crate::wire::Request::TurnRelease { pane });
    }

    /// An error that came for a plugin's command, as plain words in a message of the window's own.
    pub(super) fn plugin_problem(&mut self, message: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A removal that did not go through names its plugin itself, or is the one that waits: it is no command, and no command is waiting for it.
        // The card of the plugin on the page of the plugins says it too, in the place of the button that was pressed.
        if let Some((plugin, why)) = self.plugin_state.removal_answered(message, Instant::now()) {
            let name = self.plugins.iter().find(|known| known.id == plugin).map_or(plugin.clone(), |known| shown_name(known).to_string());
            let title = tr_f!("{name} was not removed", name = name);
            self.plugin_say((&plugin, &name), Level::Error, &title, Some(&why), Some(window), cx);
            self.on_plugin_progress(format!("{REMOVE_PROGRESS}{plugin}"), removal_stayed(&why), true, true, cx);
            return;
        }
        // A yes that the host would not take names its plugin too: no command asked for it. A plugin that was written again since the card was read has its card put up again, on what is there now;
        // one that is gone is said so, in the words of a removal that finds nothing to remove.
        match self.plugin_state.turn_on_answered(message, Instant::now()) {
            Some(NotTurnedOn::Changed(plugin)) => {
                cx.emit(WorkspaceEvent::PluginNotTurnedOn(plugin));
                return;
            }
            Some(NotTurnedOn::Gone(plugin)) => {
                let name = self.plugins.iter().find(|known| known.id == plugin).map_or(plugin.clone(), |known| shown_name(known).to_string());
                let title = tr_f!("{name} was not turned on", name = name);
                let why = tr!("That plugin is not there any more.").to_string();
                self.plugin_say((&plugin, &name), Level::Error, &title, Some(&why), Some(window), cx);
                return;
            }
            // A refusal that no yes waits for any more (it came late, or was answered already) changes nothing that the window shows: the list that came with it is on the page, and no command is its.
            None if crate::plugin_host::refused_for(message).is_some() => return,
            None => {}
        }
        let (plugin, command) = self.plugin_state.whose(message, Instant::now()).unwrap_or_default();
        let name = self.plugins.iter().find(|known| known.id == plugin).map_or(plugin.clone(), |known| shown_name(known).to_string());
        // A command is named by its title, and a button's command by the button's: the person pressed that, not a command.
        let title = self
            .plugins
            .iter()
            .find(|known| known.id == plugin)
            .and_then(|known| {
                known
                    .commands
                    .iter()
                    .find(|spec| spec.id == command)
                    .map(|spec| spec.title.clone())
                    .or_else(|| known.pane_actions.iter().find(|spec| spec.id == command).map(|spec| spec.title.clone()))
                    .or_else(|| known.composer_actions.iter().find(|spec| spec.id == command).map(|spec| spec.title.clone()))
            })
            .unwrap_or_else(|| command.clone());
        let words = failure_words(if name.is_empty() { tr!("The plugin") } else { &name }, &title, message);
        self.plugin_say((&plugin, &name), Level::Error, &words, None, Some(window), cx);
    }

    /// The button of a message is pressed: the plugin is asked for the command it named, once, for the pane in front, and the message goes. The message goes
    /// first, so that a second press of the same button finds nothing to run.
    fn plugin_toast_action(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(toast) = self.plugin_state.toasts.shown().iter().find(|toast| toast.id == id).cloned() else { return };
        self.plugin_state.toasts.dismiss(id);
        if let Some(action) = toast.action {
            self.run_plugin_command(&toast.plugin, &action.command);
        }
        cx.notify();
    }

    /// A message is clicked: it goes.
    fn dismiss_plugin_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.plugin_state.toasts.dismiss(id) {
            cx.notify();
        }
    }

    /// The pointer came onto a message or left it: it stays while the pointer is on it, and the timer is set again for the time that leaving gives it (`Toasts::pointed`).
    fn plugin_toast_pointed(&mut self, id: u64, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.plugin_state.toasts.pointed(id, on, Instant::now()) {
            self.mind_toasts(window, cx);
            cx.notify();
        }
    }

    /// The words that open the message `id` or close it again were pressed: it stays while it is open (`Toasts::opened`).
    fn plugin_toast_opened(&mut self, id: u64, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.plugin_state.toasts.opened(id, open, Instant::now()) {
            self.mind_toasts(window, cx);
            cx.notify();
        }
    }

    /// The messages as cards, the newest first: the newest is nearest the edge (`notice_card::stack`). A click on one takes it away, an error has a cross, and a message that is more than its line shows
    /// has the words that open it. A message that was taken away a moment ago stands where it stood, going (`notice_going.rs`).
    pub(super) fn toast_cards(&self, width: f32, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let mut cards = Vec::new();
        for (at, toast) in self.plugin_state.toasts.shown().iter().enumerate().rev() {
            cards.push(self.toast_card(toast, at, width, None, cx));
        }
        let going = self.going_cards.toasts.going(widgets::now()).map(|gone| (gone.at, self.toast_card(&gone.what, gone.at, width, Some(gone.from), cx))).collect();
        super::notice_going::laid(cards, going)
    }

    /// One message as a card. `going` is where it is going from when it was taken away a moment ago (`notice_going::Gone::from`): it is then the picture of the card that it was, with names and keys of its own,
    /// no probes and nothing in it that does anything.
    fn toast_card(&self, toast: &Toast, at: usize, width: f32, going: Option<(f32, f32)>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let live = going.is_none();
        let (id, open) = (toast.id, toast.hold.read);
        // The button: a quiet word of the ladder's own, which runs the command once. It stops the click, so that the card does not also take it.
        let button = toast.action.as_ref().map(|action| {
            let button = div()
                .id((if live { "plugin-toast-action" } else { "plugin-toast-going-action" }, id))
                .flex_none()
                .h(px(24.0))
                .px(px(crate::design::SM))
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .text_size(px(12.0))
                .font_weight(crate::theme::medium())
                .text_color(theme.text)
                .child(SharedString::from(action.label.clone()));
            if !live {
                return button.into_any_element();
            }
            probe::named(
                button.cursor_pointer().lit_shaped(&theme, Lit::Card).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.plugin_toast_action(id, cx);
                })),
                move || format!("plugin-toast-action-{at}"),
            )
            .into_any_element()
        });
        // A message that the line of its card cuts is as long as one that the model cut: what stands beside its title on the line (the plugin's name, the cross of an error, the button) is counted, and
        // the title and the quiet line under it are set in the window's own font. One that fits has no words that open it.
        let ends = if toast.level == Level::Error { CROSS } else { 0.0 } + if toast.action.is_some() { BUTTON_MOST } else { 0.0 };
        let by_line = is_long(cx, &toast.title, width, ends + measured(cx, &toast.name, super::pill::WORDS) + crate::design::SM)
            || toast.sub.as_deref().is_some_and(|sub| is_long_under(cx, sub, width, ends));
        let full = toast.full.clone().or_else(|| {
            by_line.then(|| match &toast.sub {
                Some(sub) => format!("{}\n{sub}", toast.title),
                None => toast.title.clone(),
            })
        });
        let toggle: Option<Handler> = match (&full, live) {
            (Some(_), true) => Some(Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| this.plugin_toast_opened(id, !open, window, cx)))),
            (Some(_), false) => Some(Box::new(|_: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {})),
            (None, _) => None,
        };
        let away: Option<Handler> = match (toast.level == Level::Error, live) {
            (true, true) => Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| this.dismiss_plugin_toast(id, cx)))),
            (true, false) => Some(Box::new(|_: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {})),
            (false, _) => None,
        };
        let face = Face {
            level: toast.level,
            who: Some(SharedString::from(toast.name.clone())),
            title: SharedString::from(toast.title.clone()),
            more: toast.sub.clone().map(SharedString::from),
            full: full.clone().map(SharedString::from),
            open,
            button,
            toggle,
            away,
            picture: !live,
        };
        let name = if live { "plugin-toast" } else { "plugin-toast-going" };
        let card = if live { card(&theme, name, (name, id), id, width, face) } else { probe::unnamed(|| card(&theme, name, (name, id), id, width, face)) };
        let Some(from) = going else {
            let card = card
                .cursor_pointer()
                .on_hover(cx.listener(move |this, on: &bool, window, cx| this.plugin_toast_pointed(id, *on, window, cx)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.dismiss_plugin_toast(id, cx);
                }));
            let card = probe::named(card, move || format!("plugin-toast-{at}"));
            // The arrival is `widgets::eased`, which puts no id of its own on the stack: a pointer that is on the message while it arrives is not lost to its hover.
            return come(widgets::moves(), card, ("plugin-toast-in", id), None, false);
        };
        go(card, ("plugin-toast-going-in", id), from)
    }

    /// The chips of the plugins on the strip of tabs, at its right end: as many as the window has room for, the rest behind one chip
    /// that says how many. A click runs the chip's command, or shows the Plugins page when it has none.
    pub(super) fn render_plugin_chips(&self, width: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let chips = chips_of(&self.plugins);
        if chips.is_empty() {
            return None;
        }
        let theme = self.theme;
        let fit = chips_that_fit(chips.len(), width);
        let mut row = div().flex_none().flex().items_center().gap(px(controls::XS));
        for (at, chip) in chips.iter().take(fit).enumerate() {
            let look = chip.look;
            let (plugin, command) = (chip.plugin.clone(), chip.command.clone());
            row = row.child(probe::named(
                controls::chip(("plugin-chip", at), chip.label.clone(), theme)
                    .on(Tone::Ground)
                    .tint(chip_ink(look, &theme))
                    .max_w(px(180.0))
                    .tooltip(widgets::tip_with(chip.full.clone(), tr_f!("Plugin \u{b7} {}", chip.plugin_name), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.chip_clicked(&plugin, command.as_deref(), window, cx);
                    })),
                {
                    let name = chip.probe();
                    move || name.clone()
                },
            ));
        }
        if fit < chips.len() {
            let (count, tip) = folded_words(chips.len() - fit);
            row = row.child(probe::named(
                controls::chip("plugin-chips-more", count, theme)
                    .icon(assets::PLUG)
                    .on(Tone::Ground)
                    .tooltip(widgets::tip_with(tip, tr!("Settings, Plugins").to_string(), theme))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::OpenPlugins))),
                || "plugin-chips-more".to_string(),
            ));
        }
        Some(row.into_any_element())
    }

    /// A chip was clicked: its command runs, or the page of plugins is shown when it has none.
    pub(super) fn chip_clicked(&mut self, plugin: &str, command: Option<&str>, _: &mut Window, cx: &mut Context<Self>) {
        match command {
            Some(command) => self.run_plugin_command(plugin, command),
            None => cx.emit(WorkspaceEvent::OpenPlugins),
        }
    }
}

#[cfg(test)]
#[path = "plugins/ink_tests.rs"]
mod ink_tests;
#[cfg(test)]
#[path = "plugins/hostile_tests.rs"]
mod hostile_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "plugins/toast_action_tests.rs"]
mod toast_action_tests;
#[cfg(test)]
#[path = "plugins/text_folding_tests.rs"]
mod text_folding_tests;
// A plugin that is let say no more is written one line about it for a burst, not one for each message (b4915).
#[cfg(test)]
#[path = "plugins/toast_drop_tests.rs"]
mod toast_drop_tests;
// A removal that did not go through is told to the card of its plugin on the page, as well as to the window.
#[cfg(all(test, feature = "offscreen"))]
#[path = "plugins/removal_tests.rs"]
mod removal_tests;
// A turn-on that the host held back because the plugin was written again since the card was read: the window knows which yes it answers, and tells the page to read the card again.
#[cfg(all(test, feature = "offscreen"))]
#[path = "plugins/turn_on_refused_tests.rs"]
mod turn_on_refused_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_proto::{PaneWhen, PluginCommandSpec, PluginComposerActionSpec, PluginOpenerSpec, PluginPaneActionSpec, RailChip};

    fn running(id: &str, chips: &[(&str, &str, Option<PluginTone>)]) -> PluginSummary {
        PluginSummary {
            id: id.to_string(),
            name: id.to_uppercase(),
            status: PluginStatus::Running,
            enabled: true,
            approved: true,
            rail_chips: chips
                .iter()
                .map(|(chip, label, tone)| RailChip { id: chip.to_string(), label: label.to_string(), tone: *tone, command: None })
                .collect(),
            ..PluginSummary::default()
        }
    }

    #[test]
    fn a_status_is_said_in_the_words_of_the_cards_pill() {
        let say = |status| standing(&status);
        assert_eq!(say(PluginStatus::Running), ("Running".to_string(), Mood::Good));
        assert_eq!(say(PluginStatus::Off), ("Off".to_string(), Mood::Calm));
        assert_eq!(say(PluginStatus::Building), ("Building\u{2026}".to_string(), Mood::Busy));
        assert_eq!(say(PluginStatus::NeedsApproval), ("Needs approval".to_string(), Mood::Warn));
        assert_eq!(say(PluginStatus::SafeMode), ("Off (safe mode)".to_string(), Mood::Calm));
        assert_eq!(say(PluginStatus::Failed("exited with code 1".into())), ("Failed \u{b7} exited with code 1".to_string(), Mood::Bad));
        assert_eq!(say(PluginStatus::Invalid("line 3: no id".into())), ("Invalid \u{b7} line 3: no id".to_string(), Mood::Bad));
        // A reason that runs on is cut on the pill, and only its first line is there.
        let (words, _) = say(PluginStatus::Failed("a reason that goes on and on and on, past what a pill has room for\nsecond line".into()));
        assert!(words.starts_with("Failed \u{b7} a reason that goes on"));
        assert!(words.ends_with('\u{2026}') && !words.contains("second") && words.chars().count() <= 8 + REASON_SHOWN);
        assert_eq!(say(PluginStatus::Failed(String::new())).0, "Failed");
    }

    /// Beside its switch a card offers Reload only where a reload can do something, and Logs where the plugin is at work or has a log:
    /// a plugin that is off, and never wrote a line, has neither (the card showed a dim Reload and a Logs that only said "no log").
    #[test]
    fn a_plugin_that_is_off_has_no_reload_and_logs_only_when_it_has_one() {
        let failed = || PluginStatus::Failed("exited with code 1".into());
        let table = [
            (PluginStatus::Running, false, (true, true)),
            (failed(), false, (true, true)),
            (PluginStatus::Building, false, (false, true)),
            (PluginStatus::Off, false, (false, false)),
            (PluginStatus::Off, true, (false, true)),
            (PluginStatus::NeedsApproval, false, (false, false)),
            (PluginStatus::NeedsApproval, true, (false, true)),
            (PluginStatus::Invalid("line 3: no id".into()), false, (false, false)),
            (PluginStatus::SafeMode, false, (false, false)),
            (PluginStatus::SafeMode, true, (false, true)),
        ];
        for (status, has_log, offered) in table {
            assert_eq!(offers(&status, has_log), offered, "{status:?}, log {has_log}");
        }
    }

    /// A plugin that is off has no pill, as its switch says it, and a failure is the state on the pill and the reason on one line under
    /// the name: "exited with code 1" was on the pill and again in red below it.
    #[test]
    fn a_failure_is_said_once_and_an_off_plugin_has_no_pill() {
        assert_eq!(card_says(&PluginStatus::Off), None);
        assert_eq!(card_says(&PluginStatus::Running), Some(("Running".to_string(), Mood::Good)));
        assert_eq!(card_says(&PluginStatus::SafeMode), Some(("Off (safe mode)".to_string(), Mood::Calm)));
        let failed = PluginStatus::Failed("exited with code 1".into());
        assert_eq!(card_says(&failed), Some(("Failed".to_string(), Mood::Bad)));
        assert_eq!(failure_line(&failed).as_deref(), Some("exited with code 1"));
        let invalid = PluginStatus::Invalid("line 3: no id".into());
        assert_eq!(card_says(&invalid), Some(("Invalid".to_string(), Mood::Bad)));
        assert_eq!(failure_line(&invalid).as_deref(), Some("line 3: no id"));
        // The reason is in one place: never on the pill, and the line is the whole of the first line, in plain words.
        let long = format!("refused: file `big.bin` is 2.0 MiB\nsecond line {}", "x".repeat(200));
        let says = card_says(&PluginStatus::Failed(long.clone())).unwrap().0;
        assert_eq!(says, "Failed");
        assert_eq!(failure_line(&PluginStatus::Failed(long)).as_deref(), Some("refused: file \u{201c}big.bin\u{201d} is 2.0 MiB"));
        // A failure with no reason has the pill and no line; a plugin that did not fail has no line.
        assert_eq!(failure_line(&PluginStatus::Failed(String::new())), None);
        assert_eq!(failure_line(&PluginStatus::Running), None);
        assert_eq!(failure_line(&PluginStatus::Off), None);
    }

    /// A message the install or a plugin's program sends with backticks in it reaches the page without them: a quoted word is in curly
    /// quotes, a pair at a time, and a message with none is left as it was.
    #[test]
    fn a_message_with_backticks_is_shown_with_quotes_instead() {
        let table = [
            ("refused: file `big.bin` is 2.0 MiB", "refused: file \u{201c}big.bin\u{201d} is 2.0 MiB"),
            ("`a` and `b`: both", "\u{201c}a\u{201d} and \u{201c}b\u{201d}: both"),
            ("That folder does not exist", "That folder does not exist"),
            ("", ""),
        ];
        for (said, shown) in table {
            assert_eq!(plain(said), shown, "{said:?}");
            assert!(!plain(said).contains('`'), "{said:?}");
        }
    }

    #[test]
    fn chips_are_those_of_running_plugins_in_order_and_four_in_all() {
        let plugins = vec![
            running("a", &[("one", "14 tests \u{b7} 6s", Some(PluginTone::Good)), ("two", "second", None)]),
            PluginSummary { status: PluginStatus::Off, ..running("off", &[("x", "never shown", None)]) },
            running("b", &[("one", "PR #142", Some(PluginTone::Warn)), ("two", "three", None), ("three", "four", None)]),
        ];
        let chips = chips_of(&plugins);
        let said: Vec<(&str, &str)> = chips.iter().map(|chip| (chip.plugin.as_str(), chip.id.as_str())).collect();
        assert_eq!(said, [("a", "one"), ("a", "two"), ("b", "one"), ("b", "two")]);
        assert_eq!((chips[0].look, chips[1].look, chips[2].look), (rail::Look::Done, rail::Look::Idle, rail::Look::Waiting));
        assert_eq!(chips[0].probe(), "plugin-chip-a-one");
        assert_eq!(chips[0].plugin_name, "A");
        // A chip with no words is no chip.
        assert!(chips_of(&[running("a", &[("blank", "  ", None)])]).is_empty());
    }

    #[test]
    fn a_label_is_cut_at_thirty_two_characters_and_the_round_chip_has_three_letters() {
        let long = "x".repeat(50);
        let chips = chips_of(&[running("a", &[("one", &long, None)])]);
        assert_eq!(chips[0].label.chars().count(), CHIP_LABEL);
        assert!(chips[0].label.ends_with('\u{2026}'));
        assert_eq!(chips[0].full, long);
        assert_eq!(short_of("14 tests \u{b7} 6s"), "14");
        assert_eq!(short_of("PR #142"), "PR");
        assert_eq!(short_of("ENG-42 open"), "ENG");
        assert_eq!(short_of("   "), "\u{2022}");
        assert_eq!(cut("two\nlines", 32), "two");
    }

    /// The chip of the folded plugin chips is a plug with a count: "+1" stood right after the new-tab "+" and read as a second plus.
    #[test]
    fn the_folded_plugin_chips_are_a_count_beside_a_plug_and_never_a_plus() {
        assert_eq!(folded_words(1), ("1".to_string(), "1 more plugin chip".to_string()));
        assert_eq!(folded_words(3), ("3".to_string(), "3 more plugin chips".to_string()));
        assert!((1..20).all(|more| !folded_words(more).0.contains('+')));
    }

    #[test]
    fn a_narrow_window_folds_the_chips_before_anything_else_gives_way() {
        assert_eq!([500.0, 800.0, 1000.0, 1400.0].map(|width| chips_that_fit(4, width)), [0, 1, 2, 4]);
        assert_eq!(chips_that_fit(1, 1400.0), 1);
        assert_eq!(chips_that_fit(0, 1400.0), 0);
    }

    #[test]
    fn a_plugin_is_let_say_three_messages_in_ten_seconds_and_three_stand_at_once() {
        let mut toasts = Toasts::default();
        let t0 = Instant::now();
        for ix in 0..3 {
            assert!(toasts.offer("a", "A", Level::Info, &format!("m{ix}"), None, None, t0 + Duration::from_millis(ix * 100)).is_some());
        }
        // The fourth in ten seconds is dropped, and the three stand.
        assert_eq!(toasts.offer("a", "A", Level::Info, "m3", None, None, t0 + Duration::from_secs(5)), None);
        assert_eq!(toasts.shown().iter().map(|toast| toast.title.as_str()).collect::<Vec<_>>(), ["m0", "m1", "m2"]);
        // Another plugin has its own count, and a fourth message on the stack takes the oldest away.
        assert!(toasts.offer("b", "B", Level::Ok, "from b", None, None, t0 + Duration::from_secs(5)).is_some());
        assert_eq!(toasts.shown().iter().map(|toast| toast.title.as_str()).collect::<Vec<_>>(), ["m1", "m2", "from b"]);
        // Ten seconds on, the plugin may speak again.
        assert!(toasts.offer("a", "A", Level::Info, "later", None, None, t0 + Duration::from_secs(11)).is_some());
    }

    /// b5261 mends this pin to the new fact: an error had six seconds and went whether it was read or not; it has no time now and stays until it is put away.
    #[test]
    fn a_message_stays_four_seconds_and_an_error_stays_until_it_is_put_away() {
        let mut toasts = Toasts::default();
        let t0 = Instant::now();
        let info = toasts.offer("a", "A", Level::Info, "fine", None, None, t0).unwrap();
        let bad = toasts.offer("b", "B", Level::Error, "bad", Some("why"), None, t0).unwrap();
        assert_eq!(toasts.next_due(), Some(t0 + Duration::from_secs(4)));
        assert!(!toasts.expire(t0 + Duration::from_secs(3)));
        assert!(toasts.expire(t0 + Duration::from_secs(5)));
        assert_eq!(toasts.shown().len(), 1);
        assert_eq!(toasts.shown()[0].sub.as_deref(), Some("why"));
        assert!(!toasts.expire(t0 + Duration::from_secs(3600)) && toasts.next_due().is_none(), "no time ends an error");
        assert!(toasts.dismiss(bad) && toasts.shown().is_empty());
        let again = toasts.offer("a", "A", Level::Warn, "again", None, None, t0 + Duration::from_secs(20)).unwrap();
        assert!(again > info);
        assert!(toasts.dismiss(again) && !toasts.dismiss(again));
        assert_eq!([Level::of("ok"), Level::of("warn"), Level::of("error"), Level::of("info"), Level::of("whatever")], [Level::Ok, Level::Warn, Level::Error, Level::Info, Level::Info]);
        // The host's own words for a message are its tones (`good`, `bad`, `accent` ...): they are told apart as well.
        assert_eq!([Level::of("good"), Level::of("bad"), Level::of("accent"), Level::of("neutral")], [Level::Ok, Level::Error, Level::Info, Level::Info]);
    }

    #[test]
    fn a_message_that_goes_by_itself_stays_while_the_pointer_is_on_it_and_goes_two_seconds_after_it_leaves() {
        let mut toasts = Toasts::default();
        let t0 = Instant::now();
        let id = toasts.offer("a", "A", Level::Info, "fine", None, None, t0).unwrap();
        assert!(toasts.pointed(id, true, t0 + Duration::from_secs(1)));
        assert!(!toasts.expire(t0 + Duration::from_secs(5)), "its time is up under the pointer, and it stays");
        assert!(toasts.shown()[0].hold.due && toasts.next_due().is_none(), "the pointer is its timer now");
        let left = t0 + Duration::from_secs(9);
        assert!(toasts.pointed(id, false, left));
        assert_eq!(toasts.next_due(), Some(left + AFTER_POINTER));
        assert!(!toasts.expire(left + Duration::from_secs(1)));
        assert!(toasts.expire(left + AFTER_POINTER) && toasts.shown().is_empty());
        // A pointer that leaves before the time is up changes no time, and an error, which has none, is not held at all.
        let warn = toasts.offer("a", "A", Level::Warn, "warn", None, None, t0).unwrap();
        toasts.pointed(warn, true, t0);
        toasts.pointed(warn, false, t0 + Duration::from_secs(1));
        assert_eq!(toasts.next_due(), Some(t0 + Duration::from_secs(4)));
        let bad = toasts.offer("a", "A", Level::Error, "bad", None, None, t0).unwrap();
        assert!(!toasts.pointed(bad, true, t0), "an error stays whatever the pointer does");
    }

    #[test]
    fn a_message_that_is_cut_short_keeps_its_whole_for_the_card_that_opens_it_and_is_held_while_it_is_open() {
        let mut toasts = Toasts::default();
        let t0 = Instant::now();
        let fits = toasts.offer("a", "A", Level::Info, "Ready", Some("all of it fits"), None, t0).unwrap();
        assert_eq!(toasts.shown().iter().find(|toast| toast.id == fits).and_then(|toast| toast.full.as_deref()), None, "what fits has no more to open");
        let long_line = "word ".repeat(60);
        let cut_one = toasts.offer("b", "B", Level::Warn, "Install failed", Some(&long_line), None, t0).unwrap();
        let toast = toasts.shown().iter().find(|toast| toast.id == cut_one).unwrap();
        assert!(toast.sub.as_deref().is_some_and(|sub| sub.chars().count() <= SUB_SHOWN && sub.ends_with('\u{2026}')), "the card shows one line of it, cut where it was cut");
        let whole = format!("Install failed\n{}", long_line.trim());
        assert_eq!(toast.full.as_deref(), Some(whole.as_str()), "and the whole is kept to be read");
        let two_lines = toasts.offer("c", "C", Level::Info, "Done", Some("first\nsecond"), None, t0).unwrap();
        assert_eq!(toasts.shown().iter().find(|toast| toast.id == two_lines).and_then(|toast| toast.full.as_deref()), Some("Done\nfirst\nsecond"), "a second line that has a break is more than one line");
        // Open, it stays past its time while what fits goes; closed with its time past, it goes `AFTER_POINTER` later.
        assert!(toasts.opened(cut_one, true, t0));
        assert!(!toasts.opened(cut_one, true, t0), "told again, nothing changes");
        assert!(toasts.expire(t0 + Duration::from_secs(10)), "the other two went");
        assert_eq!(toasts.shown().iter().map(|toast| toast.id).collect::<Vec<_>>(), [cut_one]);
        assert!(toasts.shown()[0].hold.due && toasts.next_due().is_none(), "open: its message is its timer now");
        let closed = t0 + Duration::from_secs(12);
        assert!(toasts.opened(cut_one, false, closed));
        assert_eq!(toasts.next_due(), Some(closed + AFTER_POINTER));
        assert!(toasts.expire(closed + AFTER_POINTER) && toasts.shown().is_empty());
        // An error has no time, and the message of one opens and closes all the same.
        let bad = toasts.offer("a", "A", Level::Error, "Could not start", Some("line one\nline two"), None, t0).unwrap();
        assert!(toasts.opened(bad, true, t0) && toasts.opened(bad, false, t0));
        assert!(toasts.next_due().is_none() && toasts.shown().len() == 1);
    }

    #[test]
    fn what_goes_wrong_with_a_command_is_said_in_plain_words_and_never_by_its_code() {
        for (message, want) in [
            ("refused: not allowed", "Cursio did not allow"),
            ("busy_typing: the pane is being typed in", "You are typing in that pane"),
            ("timeout: command `review` timed out", "did not answer in time"),
            ("not_yours: pane 3", "belongs to someone else"),
            ("no plugin is called `gone`", "not there any more"),
            ("plugin `reviewer` is not running (status: Off)", "is not running"),
            ("plugin stopped", "stopped while it was doing it"),
        ] {
            let words = failure_words("Reviewer", "Review", message);
            assert!(words.starts_with("\u{201c}Review\u{201d} did not run. "), "{words}");
            assert!(words.contains(want), "{words}");
            for code in ["refused", "busy_typing", "not_yours", "timeout:", "cap_reached", "bad_params", "unknown_method"] {
                assert!(!words.contains(code), "{words} shows `{code}`");
            }
        }
        // What is not known is the plugin's own sentence, without its code.
        assert_eq!(failure_words("R", "Go", "weird: it broke"), "\u{201c}Go\u{201d} did not run. It broke.");
    }

    #[test]
    fn an_error_is_the_ask_that_its_words_name_or_else_the_oldest_ask() {
        let mut state = State::default();
        let now = Instant::now();
        state.remember("a", "one", now);
        state.remember("b", "two", now);
        assert_eq!(state.whose("timeout: command `two` timed out", now), Some(("b".to_string(), "two".to_string())));
        assert_eq!(state.whose("refused: nope", now), Some(("a".to_string(), "one".to_string())));
        assert_eq!(state.whose("refused: nope", now), None);
        // An ask that was answered long ago is not blamed.
        state.remember("a", "one", now);
        assert_eq!(state.whose("refused: nope", now + ASKED_FOR + Duration::from_secs(1)), None);
    }

    #[test]
    fn only_running_plugins_have_commands_in_the_one_search() {
        let spec = |id: &str, title: &str| PluginCommandSpec {
            id: id.to_string(),
            title: title.to_string(),
            keywords: vec!["diff".into()],
            description: Some("Starts a reader".into()),
        };
        let mut on = running("reviewer", &[]);
        on.commands = vec![spec("review", "Review This Pane's Changes")];
        let mut off = PluginSummary { status: PluginStatus::Off, ..running("sleeper", &[]) };
        off.commands = vec![spec("nap", "Take a Nap")];
        let rows = command_entries(&[on, off]);
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.title, "Review This Pane's Changes");
        assert_eq!(row.detail.as_deref(), Some("Plugin \u{b7} REVIEWER"));
        assert_eq!(row.choice, Choice::PluginCommand { plugin: "reviewer".into(), command: "review".into() });
        assert_eq!(row.choice.key().as_deref(), Some("plugin:reviewer:review"));
        assert_eq!(row.copy, None);
        assert!(row.keywords.contains("diff") && row.keywords.contains("reader"));
    }

    fn with_pane_actions(id: &str, actions: &[(&str, &str, PaneWhen)]) -> PluginSummary {
        PluginSummary {
            pane_actions: actions
                .iter()
                .map(|(action, title, when)| PluginPaneActionSpec { id: action.to_string(), title: title.to_string(), icon: "reload".into(), when: *when })
                .collect(),
            ..running(id, &[])
        }
    }

    #[test]
    fn a_pane_gets_the_buttons_of_the_running_plugins_whose_when_holds_for_it_in_the_order_of_the_plugins() {
        let plugins = vec![
            with_pane_actions("a", &[("any", "Any", PaneWhen::Any), ("chat", "Chat", PaneWhen::Chat), ("shell", "Shell", PaneWhen::Terminal)]),
            PluginSummary { status: PluginStatus::Off, ..with_pane_actions("off", &[("never", "Never", PaneWhen::Any)]) },
            PluginSummary { status: PluginStatus::Failed("exited with code 1".into()), ..with_pane_actions("failed", &[("never", "Never", PaneWhen::Any)]) },
            PluginSummary { status: PluginStatus::NeedsApproval, ..with_pane_actions("new", &[("never", "Never", PaneWhen::Any)]) },
            with_pane_actions("b", &[("agent", "Agent", PaneWhen::Agent), ("blank", "  ", PaneWhen::Any)]),
        ];
        let names = |chat: bool, agent: bool| pane_buttons_of(&plugins, chat, agent).iter().map(|button| button.menu_key()).collect::<Vec<_>>();
        assert_eq!(names(true, true), ["plugin-a-any", "plugin-a-chat", "plugin-b-agent"], "a chat is an agent's");
        assert_eq!(names(false, true), ["plugin-a-any", "plugin-a-shell", "plugin-b-agent"], "an agent in its own screen");
        assert_eq!(names(false, false), ["plugin-a-any", "plugin-a-shell"], "a plain shell");
        // A plugin that is off, failed, or not yet approved has no buttons; one that is running has them with its name beside them.
        let first = &pane_buttons_of(&plugins, true, true)[0];
        assert_eq!((first.plugin.as_str(), first.plugin_name.as_str(), first.title.as_str(), first.icon.as_str()), ("a", "A", "Any", "reload"));
        assert_eq!(first.pane_probe(), "pane-plugin-a-any");
        assert!(pane_buttons_of(&[], true, true).is_empty());
    }

    #[test]
    fn twelve_buttons_are_shown_of_all_the_plugins_together_and_those_of_other_panes_take_none_of_the_twelve() {
        let many = |id: &str, count: usize, when: PaneWhen| {
            let actions: Vec<(String, String, PaneWhen)> = (0..count).map(|at| (format!("{id}{at}"), format!("{id} {at}"), when)).collect();
            let actions: Vec<(&str, &str, PaneWhen)> = actions.iter().map(|(a, t, w)| (a.as_str(), t.as_str(), *w)).collect();
            with_pane_actions(id, &actions)
        };
        // Three plugins of four, and one of four for a screen only: a chat sees the first twelve, a screen sees the first twelve of its own.
        let plugins = vec![many("a", 4, PaneWhen::Any), many("s", 4, PaneWhen::Terminal), many("b", 4, PaneWhen::Any), many("c", 4, PaneWhen::Any), many("d", 4, PaneWhen::Any)];
        let chat = pane_buttons_of(&plugins, true, true);
        assert_eq!(chat.len(), 12);
        assert_eq!((chat[0].menu_key().as_str(), chat[11].menu_key().as_str()), ("plugin-a-a0", "plugin-c-c3"), "the first twelve, by plugin and then by manifest");
        assert!(chat.iter().all(|button| button.plugin != "d" && button.plugin != "s"));
        let screen = pane_buttons_of(&plugins, false, false);
        assert_eq!(screen.len(), 12);
        assert!(screen.iter().any(|button| button.plugin == "s") && screen.iter().all(|button| button.plugin != "d"), "the screen's own come in their turn");
        assert_eq!(crate::plugin_proto::MAX_SHOWN_CONTROLS, 12);
    }

    fn with_composer_actions(id: &str, actions: &[(&str, &str)]) -> PluginSummary {
        PluginSummary {
            composer_actions: actions
                .iter()
                .map(|(action, title)| PluginComposerActionSpec { id: action.to_string(), title: title.to_string(), icon: "send".into() })
                .collect(),
            ..running(id, &[])
        }
    }

    #[test]
    fn the_footer_of_a_composer_has_the_buttons_of_the_running_plugins_in_order_and_twelve_in_all() {
        let plugins = vec![
            with_composer_actions("a", &[("one", "One"), ("do it", "Do it"), ("blank", "  ")]),
            PluginSummary { status: PluginStatus::Off, ..with_composer_actions("off", &[("never", "Never")]) },
            PluginSummary { status: PluginStatus::Failed("exited with code 1".into()), ..with_composer_actions("failed", &[("never", "Never")]) },
            // A plugin that has pane buttons only has none in the footer, and the other way round.
            with_pane_actions("head", &[("only", "Only", PaneWhen::Any)]),
            with_composer_actions("b", &[("go", "Go")]),
        ];
        let shown = composer_actions_of(&plugins);
        let probes: Vec<&str> = shown.iter().map(|action| action.probe.as_str()).collect();
        assert_eq!(probes, ["composer-plugin-a-one", "composer-plugin-a-do-it", "composer-plugin-b-go"], "no space in a name, nothing blank, nothing of a plugin that is not running");
        let first = &shown[0];
        assert_eq!((first.plugin.as_str(), first.plugin_name.as_str(), first.action.as_str(), first.title.as_str(), first.icon), ("a", "A", "one", "One", assets::SEND));
        assert!(composer_actions_of(&[with_pane_actions("head", &[("only", "Only", PaneWhen::Any)])]).is_empty());
        assert!(pane_buttons_of(&[with_composer_actions("foot", &[("only", "Only")])], true, true).is_empty(), "and the head has none of the footer's");
        assert!(composer_actions_of(&[]).is_empty());
        // Four plugins of four: the footer has the first twelve, by plugin and then by manifest.
        let many: Vec<PluginSummary> = ["a", "b", "c", "d"]
            .iter()
            .map(|id| {
                let actions: Vec<(String, String)> = (0..4).map(|at| (format!("{id}{at}"), format!("{id} {at}"))).collect();
                let actions: Vec<(&str, &str)> = actions.iter().map(|(a, t)| (a.as_str(), t.as_str())).collect();
                with_composer_actions(id, &actions)
            })
            .collect();
        let twelve = composer_actions_of(&many);
        assert_eq!(twelve.len(), crate::plugin_proto::MAX_SHOWN_CONTROLS);
        assert_eq!((twelve[0].probe.as_str(), twelve[11].probe.as_str()), ("composer-plugin-a-a0", "composer-plugin-c-c3"));
        assert!(twelve.iter().all(|action| action.plugin != "d"));
    }

    fn with_openers(id: &str, openers: &[(&str, &str, &[&str])]) -> PluginSummary {
        PluginSummary {
            openers: openers
                .iter()
                .map(|(opener, title, globs)| PluginOpenerSpec { id: opener.to_string(), title: title.to_string(), glob: globs.iter().map(|glob| glob.to_string()).collect() })
                .collect(),
            ..running(id, &[])
        }
    }

    #[test]
    fn a_file_is_offered_to_the_running_plugins_whose_globs_name_it_in_the_order_of_the_plugins() {
        let plugins = vec![
            with_openers("tables", &[("sqlite", "Tables", &["*.sqlite", "*.db"]), ("csv", "CSV", &["*.csv"])]),
            PluginSummary { status: PluginStatus::Off, ..with_openers("off", &[("any", "Never", &["*"])]) },
            PluginSummary { status: PluginStatus::Failed("exited with code 1".into()), ..with_openers("failed", &[("any", "Never", &["*"])]) },
            PluginSummary { status: PluginStatus::NeedsApproval, ..with_openers("new", &[("any", "Never", &["*"])]) },
            with_openers("viewer", &[("all", "Viewer", &["*.SQLite", "**/data/*.csv"]), ("blank", "  ", &["*"]), ("none", "No glob", &[])]),
        ];
        let probes = |path: &str| openers_for(&plugins, path).iter().map(OpenerView::probe).collect::<Vec<_>>();
        // A path with spaces, and a capital in the ending, are named by `*.sqlite` all the same.
        assert_eq!(probes("/p/data/Orders 2024.SQLite"), ["files-open-with-tables-sqlite", "files-open-with-viewer-all"]);
        assert_eq!(probes("/p/my data/a.db"), ["files-open-with-tables-sqlite"], "the other plugin's globs do not name it");
        assert_eq!(probes("/p/data/x.csv"), ["files-open-with-tables-csv", "files-open-with-viewer-all"], "one plugin's glob may name a folder");
        assert_eq!(probes("/p/mydata/x.csv"), ["files-open-with-tables-csv"], "and a folder is a whole name, not the end of one");
        assert!(probes("/p/notes.txt").is_empty(), "a plugin that is off, failed or new offers nothing, and a blank title or no glob is no opener");
        let first = &openers_for(&plugins, "/p/a.db")[0];
        assert_eq!((first.plugin.as_str(), first.plugin_name.as_str(), first.opener.as_str(), first.title.as_str()), ("tables", "TABLES", "sqlite", "Tables"));
        assert!(openers_for(&[], "/p/a.db").is_empty());
    }

    #[test]
    fn twelve_openers_are_listed_in_all_and_those_for_other_kinds_of_files_take_none_of_the_twelve() {
        let many = |id: &str, count: usize, glob: &'static str| {
            let openers: Vec<(String, String)> = (0..count).map(|at| (format!("{id}{at}"), format!("{id} {at}"))).collect();
            let openers: Vec<(&str, &str, &[&str])> = openers.iter().map(|(o, t)| (o.as_str(), t.as_str(), std::slice::from_ref(&glob))).collect();
            with_openers(id, &openers)
        };
        let plugins = vec![many("a", 8, "*.log"), many("b", 8, "*.md"), many("c", 8, "*.md")];
        let notes = openers_for(&plugins, "/p/README.md");
        assert_eq!(notes.len(), 12);
        assert_eq!((notes[0].opener.as_str(), notes[11].opener.as_str()), ("b0", "c3"), "the first twelve, by plugin and then by manifest, and the log's are none of them");
        assert_eq!(openers_for(&plugins, "/p/x.log").len(), 8);
        assert_eq!(crate::plugin_proto::MAX_SHOWN_CONTROLS, 12);
    }

    #[test]
    fn a_line_says_open_with_its_title_and_the_name_of_the_plugin_only_where_two_lines_carry_one_title() {
        let opener = |plugin: &str, name: &str, id: &str, title: &str| OpenerView { plugin: plugin.into(), plugin_name: name.into(), opener: id.into(), title: title.into() };
        let alone = [opener("a", "Alpha", "t", "Tables"), opener("b", "Beta", "m", "Markdown")];
        assert_eq!(open_with_label(&alone[0], &alone), "Open with Tables");
        let twins = [opener("a", "Alpha", "t", "Table"), opener("b", "Beta", "t", "table"), opener("c", "Gamma", "x", "Other")];
        assert_eq!(open_with_label(&twins[0], &twins), "Open with Table \u{b7} Alpha");
        assert_eq!(open_with_label(&twins[1], &twins), "Open with table \u{b7} Beta");
        assert_eq!(open_with_label(&twins[2], &twins), "Open with Other");
        // An opener whose id has a space stands in a probe with none.
        assert_eq!(opener("a", "Alpha", "my table", "T").probe(), "files-open-with-a-my-table");
    }

    #[test]
    fn what_goes_wrong_with_a_file_is_said_in_one_plain_line_and_never_by_its_code() {
        for (message, want) in [
            ("timeout: the plugin did not answer in time", "Tables did not answer in time."),
            ("refused: not allowed", "Cursio did not allow"),
            ("unknown_method: no open", "does not know how to open files"),
            ("plugin stopped", "stopped while it was opening the file."),
            ("no plugin is called `gone`", "not there any more."),
            ("`tables` is not running", "Tables is not running. Turn it on in Settings, Plugins."),
            ("plugin `tables` is not running (status: Off)", "Tables is not running."),
            ("`tables` does not open that kind of file", "Tables does not open this file."),
            ("`tables` has no way to open files called `x`", "Tables does not open this file."),
            ("bad_params: not a database", "Tables could not open it: not a database."),
            ("12000 nodes, and a panel may have 10000", "Tables could not open it: 12000 nodes, and a panel may have 10000."),
            ("", "Tables could not open it."),
        ] {
            let words = open_failure_words("Tables", message);
            assert!(words.contains(want), "{message:?} -> {words}");
            for code in ["timeout:", "refused:", "bad_params", "unknown_method"] {
                assert!(!words.contains(code), "{words} shows `{code}`");
            }
            assert!(!words.contains('\n'), "one line: {words:?}");
        }
        // A reason that runs on is cut.
        let long = open_failure_words("Tables", &format!("bad_params: {}", "x".repeat(300)));
        assert!(long.chars().count() < 160 && long.contains('\u{2026}'), "{long}");
    }

    #[test]
    fn a_name_of_a_picture_is_one_the_pictures_know_and_any_other_is_a_bolt() {
        assert_eq!(icon_of("reload"), assets::RELOAD);
        assert_eq!(icon_of(" Refresh "), assets::RELOAD, "the case and the margins of a name do not matter");
        assert_eq!(icon_of("git"), assets::GIT_BRANCH);
        assert_eq!(icon_of("check"), assets::CHECK);
        assert_eq!(icon_of("bolt"), assets::ZAP);
        assert_eq!(icon_of("git-pull-request"), assets::ZAP, "a name that is not known is the bolt");
        assert_eq!(icon_of(""), assets::ZAP);
    }

    #[test]
    fn a_probe_has_no_space_in_its_name_and_a_title_is_cut_at_sixty_letters() {
        let button = ButtonView { plugin: "demo".into(), plugin_name: "Demo".into(), action: "do it".into(), title: "T".into(), icon: String::new() };
        assert_eq!((button.pane_probe().as_str(), button.menu_key().as_str()), ("pane-plugin-demo-do-it", "plugin-demo-do-it"));
        let long = with_pane_actions("a", &[("go", &"w".repeat(100), PaneWhen::Any)]);
        let shown = &pane_buttons_of(&[long], true, true)[0];
        assert_eq!(shown.title.chars().count(), 60);
        assert!(shown.title.ends_with('\u{2026}'));
    }
}
